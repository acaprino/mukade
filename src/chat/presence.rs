//! A launch owns a native lock until its child exits. Only an abandoned lock, never
//! the age of a message or a PID, lets the service finish a missed leave.
use super::{adapter, security};
use crate::{
    HarnessId,
    bus::{Bus, ChatError},
    roots::StoreRoots,
    sha256::sha256_hex,
};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
    process::ExitStatus,
};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
struct Running {
    harness: HarnessId,
    launch: [u8; 16],
    handle_hash: String,
    phase: String,
}

fn storage(_: io::Error) -> ChatError {
    ChatError::new(
        "storage_failure",
        "Cannot track the chat launch in private storage",
    )
}

fn running(bus: &Path) -> PathBuf {
    bus.join("adapters/running")
}

fn ended(bus: &Path, id: &str, generation: u64) -> PathBuf {
    bus.join("adapters/ended")
        .join(format!("{id}-{generation}"))
}

pub(crate) fn own(bus: &Path, folder: &Path) -> Result<File, ChatError> {
    for path in [folder, &running(bus), &bus.join("adapters/ended")] {
        security::create_private_directory(path).map_err(storage)?;
    }
    let file = security::open_lock(&folder.join("owner.lock"), true).map_err(storage)?;
    file.try_lock()
        .map_err(|_| ChatError::new("storage_failure", "Cannot lock the chat launch"))?;
    Ok(file)
}

pub(crate) fn update(
    bus: &Path,
    harness: &str,
    launch: Uuid,
    member: &adapter::State,
    phase: &str,
) -> Result<(), ChatError> {
    let id = Uuid::parse_str(&member.member_id)
        .map_err(|_| ChatError::new("invalid_arguments", "Invalid member ID"))?;
    let record = Running {
        harness: harness
            .parse()
            .map_err(|_| ChatError::new("invalid_arguments", "Unknown harness"))?,
        launch: launch.into_bytes(),
        handle_hash: sha256_hex(member.member_handle.as_bytes()),
        phase: phase.into(),
    };
    let bytes = serde_json::to_vec(&record)
        .map_err(io::Error::other)
        .map_err(storage)?;
    security::atomic_write(&running(bus).join(id.simple().to_string()), &bytes).map_err(storage)
}

pub(crate) fn outcome(status: &Result<Option<ExitStatus>, ChatError>) -> &'static str {
    match status {
        Ok(Some(s)) if s.success() => "exited",
        Ok(None) => "interrupted",
        // Unix signals, shell conventions and Windows STATUS_CONTROL_C_EXIT.
        Ok(Some(s)) if matches!(s.code(), None | Some(130 | 137 | 143 | -1073741510)) => {
            "interrupted"
        }
        _ => "failed",
    }
}

pub(crate) fn finish(
    bus: &Path,
    id: &str,
    generation: Option<u64>,
    phase: &str,
) -> Result<(), ChatError> {
    if let Some(generation) = generation {
        security::atomic_write(&ended(bus, id, generation), phase.as_bytes()).map_err(storage)?;
    }
    match fs::remove_file(running(bus).join(id)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(storage(e)),
        _ => Ok(()),
    }
}

fn read(path: &Path) -> io::Result<Running> {
    serde_json::from_slice(&security::read_private(path)?).map_err(io::Error::other)
}

/// Only the window gets the phase. No launch identifiers or credentials go into the ledger.
pub(crate) fn annotate(bus: &Path, reply: &mut Value) {
    let Some(items) = reply["items"].as_array_mut() else {
        return;
    };
    for member in items {
        let Some(id) = member["member_id"]
            .as_str()
            .filter(|id| Uuid::parse_str(id).is_ok())
        else {
            continue;
        };
        let phase = if member["left_at"].is_null() {
            read(&running(bus).join(id)).ok().map(|record| record.phase)
        } else if let Some(generation) = member["binding_generation"].as_u64() {
            security::read_private(&ended(bus, id, generation))
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
        } else {
            None
        };
        if let Some(phase) = phase {
            member["launch_state"] = json!(phase);
        }
    }
}

fn abandoned(bus: &Path, record: &Running) -> io::Result<bool> {
    let folder = adapter::launch_folder(
        bus,
        record.harness.as_str(),
        Uuid::from_bytes(record.launch),
    );
    match security::open_lock(&folder.join("owner.lock"), false) {
        Ok(file) => match file.try_lock() {
            Ok(()) => Ok(true),
            Err(TryLockError::WouldBlock) => Ok(false),
            Err(TryLockError::Error(e)) => Err(e),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(e) => Err(e),
    }
}

/// The service may have been offline when a launcher exited. A rejoin rotates the
/// handle, so an old launch can never evict a recovered member.
pub(crate) fn reap(bus: &mut Bus, roots: &StoreRoots) -> Result<bool, ChatError> {
    let dir = bus.path().parent().expect("bus directory").to_owned();
    let entries = match fs::read_dir(running(&dir)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(storage(e)),
    };
    let mut changed = false;
    for entry in entries {
        let entry = entry.map_err(storage)?;
        let id = entry.file_name().to_string_lossy().into_owned();
        if Uuid::parse_str(&id).is_err() {
            continue;
        }
        let record = match read(&entry.path()) {
            Ok(record) => record,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => {
                eprintln!("chat launch cleanup: unreadable launch record for {id}");
                continue;
            }
        };
        if !abandoned(&dir, &record).map_err(storage)? {
            continue;
        }
        let active: Option<(String, String)> = bus
            .conn
            .query_row(
                "SELECT r.chat_id,m.chat_handle FROM members m JOIN rooms r ON r.name=m.room
             WHERE m.chat_id=?1 AND m.host=0 AND m.left_at IS NULL AND m.chat_handle IS NOT NULL",
                [&id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((room, handle)) = active
            && sha256_hex(handle.as_bytes()) == record.handle_hash
        {
            let left = bus.chat_call(
                "leave",
                json!({"request_id":Uuid::new_v4().to_string(),
                "room_id":room, "member_handle":handle}),
                roots,
            )?;
            changed = true;
            finish(
                &dir,
                &id,
                left["binding_generation"].as_u64(),
                "interrupted",
            )?;
        } else {
            finish(&dir, &id, None, "interrupted")?;
        }
    }
    Ok(changed)
}
