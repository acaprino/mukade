//! What the window keeps between commands: the command line it asks (`cli`), and the current hop or
//! import, including its outcome until dismissed. What the stores hold, and the session the reader
//! has open, are the command line's (`mukade serve`).

use crate::cli::Cli;
use crate::error::{CmdError, CmdResult, RequestError};
use serde::Serialize;
use serde_json::Value;
use std::sync::{Arc, Mutex, MutexGuard};

pub struct Inner {
    cli: Cli,
    /// `mukade-chat --serve`: the chat's requests (`chat_*`) are its own.
    chat: Cli,
    /// `mukade-plugin-cli --serve`: the plugin requests (`plugins`) are Mukade's.
    plugins: Cli,
    /// `vago`, the harness finder, run once per request.
    finder: crate::vago::Cli,
    writes: Mutex<Writes>,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl AppState {
    pub fn new(cli: Cli, chat: Cli, plugins: Cli) -> Self {
        Self(Arc::new(Inner {
            cli,
            chat,
            plugins,
            finder: crate::vago::Cli::beside_this_program(),
            writes: Mutex::new(Writes::default()),
        }))
    }

    /// Start the command line, if it is not running, and wait until it names its protocol (`Cli::start`).
    pub fn start_cli(&self) -> CmdResult<()> {
        self.0.cli.start(crate::cli::START_WAIT)
    }

    /// Ask the command line; it blocks until the answer.
    pub fn ask(&self, op: &str, args: Value) -> CmdResult<Value> {
        self.command_line(op).request(op, args)
    }

    /// The harness finder (`vago`), a handle of its own for a blocking task.
    pub fn finder(&self) -> crate::vago::Cli {
        self.0.finder.clone()
    }

    /// The command line that answers `op`: the chat's for `chat_*`, Mukade's for `plugins`,
    /// Mukade's for the rest.
    fn command_line(&self, op: &str) -> &Cli {
        if op.starts_with("chat_") {
            &self.0.chat
        } else if op == "plugins" {
            &self.0.plugins
        } else {
            &self.0.cli
        }
    }

    /// Ask without treating loss of the reply as a confirmed failure of the write.
    pub fn ask_for_write(&self, op: &str, args: Value) -> Result<Value, RequestError> {
        self.0.cli.exchange(op, args)
    }

    fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Reserve the slot before scheduling disk work. Retransmissions attach to the same
    /// operation even when it finished before the replacement window connected.
    pub fn start_write(
        &self,
        kind: WriteKind,
        destination: Option<String>,
        schedule: impl FnOnce(u64),
    ) -> CmdResult<WriteOperation> {
        let mut writes = Self::locked(&self.0.writes);
        if writes.maintenance {
            return Err(CmdError::refused("Wait for harness maintenance to finish"));
        }
        if let Some(current) = &writes.current {
            return Ok(current.clone());
        }
        writes.sequence += 1;
        let operation = WriteOperation {
            id: writes.sequence,
            kind,
            destination,
            outcome: WriteOutcome::Running,
        };
        writes.current = Some(operation.clone());
        drop(writes);
        schedule(operation.id);
        Ok(operation)
    }

    /// The receipt of the write (`mukade serve`'s answer to `hop` or `import`), or its error.
    pub fn finish_write(&self, id: u64, result: Result<Value, RequestError>) {
        let mut writes = Self::locked(&self.0.writes);
        if let Some(operation) = &mut writes.current
            && operation.id == id
            && matches!(operation.outcome, WriteOutcome::Running)
        {
            operation.outcome = match result {
                Ok(receipt) => WriteOutcome::Completed {
                    receipt: Box::new(receipt),
                },
                Err(RequestError::BeforeSend(error) | RequestError::Rejected(error)) => {
                    WriteOutcome::Failed { error }
                }
                Err(RequestError::Unknown(error)) => WriteOutcome::Unknown { error },
            };
        }
    }

    pub fn write_status(&self) -> Option<WriteOperation> {
        Self::locked(&self.0.writes).current.clone()
    }

    pub fn acknowledge_write(&self, id: u64, checked_destination: bool) -> CmdResult<()> {
        let mut writes = Self::locked(&self.0.writes);
        if let Some(operation) = writes.current.as_ref().filter(|op| op.id == id) {
            match operation.outcome {
                WriteOutcome::Running => {}
                WriteOutcome::Unknown { .. } if !checked_destination => {
                    return Err(CmdError::refused(
                        "check the destination for the session before dismissing this write",
                    ));
                }
                _ => writes.current = None,
            }
        }
        Ok(())
    }

    pub fn plugin_review(&self, open: bool) -> CmdResult<()> {
        let mut writes = Self::locked(&self.0.writes);
        if open && writes.maintenance {
            return Err(CmdError::refused(
                "Wait for the current operation before reviewing plugin changes",
            ));
        }
        writes.plugin_review = open;
        Ok(())
    }

    pub fn background_sync<T>(&self, work: impl FnOnce() -> CmdResult<T>) -> CmdResult<Option<T>> {
        // Reserve maintenance first. Opening a review uses the same mutex,
        // so neither side can slip between the check and the write.
        self.maintain(|| {
            {
                let mut writes = Self::locked(&self.0.writes);
                if writes.plugin_review {
                    return Ok(None);
                }
                writes.plugin_sync = true;
            }
            work().map(Some)
        })
    }

    pub fn maintain<T>(&self, work: impl FnOnce() -> CmdResult<T>) -> CmdResult<T> {
        {
            let mut writes = Self::locked(&self.0.writes);
            if writes.running() {
                return Err(CmdError::refused(
                    "Wait for the current operation to finish",
                ));
            }
            writes.maintenance = true;
        }
        struct Guard<'a>(&'a Inner);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                let mut writes = AppState::locked(&self.0.writes);
                writes.maintenance = false;
                writes.plugin_sync = false;
            }
        }
        let _guard = Guard(&self.0);
        work()
    }
    /// Maintenance the window must not quit through. A background plugin sync is not: the command
    /// line finishes it after the window has gone, as its input ends.
    pub fn maintaining(&self) -> bool {
        Self::locked(&self.0.writes).holds_quit()
    }

    /// What a quit waits for: that maintenance, or a hop or import that runs.
    pub fn writes_running(&self) -> usize {
        let writes = Self::locked(&self.0.writes);
        usize::from(writes.holds_quit() || writes.writing())
    }
}

#[derive(Default)]
struct Writes {
    sequence: u64,
    current: Option<WriteOperation>,
    maintenance: bool,
    /// The maintenance is a background plugin sync.
    plugin_sync: bool,
    plugin_review: bool,
}

impl Writes {
    fn running(&self) -> bool {
        self.maintenance || self.writing()
    }

    fn writing(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|op| matches!(op.outcome, WriteOutcome::Running))
    }

    fn holds_quit(&self) -> bool {
        self.maintenance && !self.plugin_sync
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WriteKind {
    Hop,
    Import,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WriteOperation {
    pub id: u64,
    pub kind: WriteKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(flatten)]
    pub outcome: WriteOutcome,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum WriteOutcome {
    Running,
    Completed { receipt: Box<Value> },
    Failed { error: CmdError },
    Unknown { error: CmdError },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Launcher;

    fn state() -> AppState {
        let none = || {
            Cli::new(|| -> CmdResult<Launcher> {
                Err(CmdError::failed("no command line in these tests"))
            })
        };
        AppState::new(none(), none(), none())
    }

    #[test]
    fn the_chat_and_plugin_requests_go_to_their_command_lines_and_the_rest_to_mukade() {
        let refusing = |name: &'static str| {
            Cli::new(move || -> CmdResult<Launcher> { Err(CmdError::failed(name)) })
        };
        let state = AppState::new(
            refusing("mukade"),
            refusing("mukade-chat"),
            refusing("mukade-plugin-cli"),
        );
        let asked = |op: &str| state.ask(op, serde_json::json!({})).unwrap_err().message;
        assert_eq!(asked("chat_status"), "mukade-chat");
        assert_eq!(asked("chat_write"), "mukade-chat");
        assert_eq!(asked("sessions"), "mukade");
        assert_eq!(asked("plugins"), "mukade-plugin-cli");
        // `harness_inventory` names no chat: it is Mukade's, though both programs could answer it.
        assert_eq!(asked("harness_inventory"), "mukade");
        let Err(RequestError::BeforeSend(error)) =
            state.ask_for_write("hop", serde_json::json!({}))
        else {
            panic!("a write that could not start is refused before it is sent");
        };
        assert_eq!(error.message, "mukade");
    }

    #[test]
    fn native_timer_respects_a_manual_review_and_excludes_a_concurrent_review() {
        let state = state();
        state.plugin_review(true).unwrap();
        let skipped: Option<()> = state
            .background_sync(|| panic!("applied while reviewing"))
            .unwrap();
        assert_eq!(skipped, None);
        state.plugin_review(false).unwrap();
        assert_eq!(
            state
                .background_sync(|| {
                    assert!(state.plugin_review(true).is_err());
                    Ok(1)
                })
                .unwrap(),
            Some(1)
        );
        assert!(state.plugin_review(true).is_ok());
    }

    #[test]
    fn a_background_sync_excludes_other_work_but_not_a_quit() {
        let state = state();
        state
            .background_sync(|| {
                assert!(!state.maintaining(), "the window may quit");
                assert_eq!(state.writes_running(), 0, "the tray may quit");
                assert!(state.maintain(|| Ok(())).is_err(), "no harness maintenance");
                assert!(
                    state
                        .start_write(WriteKind::Hop, None, |_| panic!("concurrent hop"))
                        .is_err()
                );
                Ok(())
            })
            .unwrap();
        // Other maintenance still holds the quit.
        state
            .maintain(|| {
                assert!(state.maintaining());
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn maintenance_and_session_writes_exclude_each_other_even_after_a_failure() {
        let state = state();
        let result: CmdResult<()> = state.maintain(|| {
            assert!(state.maintaining());
            assert_eq!(state.writes_running(), 1);
            assert!(state.maintain(|| Ok(())).is_err());
            assert!(
                state
                    .start_write(WriteKind::Import, None, |_| panic!("concurrent import"))
                    .is_err()
            );
            Err(CmdError::failed("simulated failure"))
        });
        assert!(result.is_err());
        assert_eq!(state.writes_running(), 0);
        let write = state.start_write(WriteKind::Hop, None, |_| {}).unwrap();
        assert!(state.maintain(|| Ok(())).is_err());
        state.finish_write(write.id, Ok(serde_json::json!({})));
        state.maintain(|| Ok(())).unwrap();
    }

    #[test]
    fn a_reconnected_renderer_attaches_until_the_result_is_dismissed() {
        let state = state();
        let write = state.start_write(WriteKind::Import, None, |_| {}).unwrap();
        state.acknowledge_write(write.id, false).unwrap();
        assert_eq!(state.writes_running(), 1);
        let another = state.clone();
        assert_eq!(
            another
                .start_write(WriteKind::Hop, None, |_| panic!("second writer"))
                .unwrap(),
            write
        );

        state.finish_write(
            write.id,
            Err(RequestError::Rejected(CmdError::failed("disk full"))),
        );
        let finished = another.write_status().unwrap();
        assert_eq!(
            serde_json::to_value(&finished).unwrap(),
            serde_json::json!({
                "id": write.id, "kind": "import", "status": "failed",
                "error": {"kind": "failed", "message": "disk full"}
            })
        );
        assert_eq!(
            another
                .start_write(WriteKind::Import, None, |_| panic!("lost outcome"))
                .unwrap(),
            finished
        );
        assert_eq!(state.writes_running(), 0);
        another.acknowledge_write(write.id, false).unwrap();
        assert!(state.write_status().is_none());
        let next = state.start_write(WriteKind::Hop, None, |_| {}).unwrap();
        assert_ne!(write.id, next.id);
        state.acknowledge_write(write.id, false).unwrap();
        assert_eq!(state.write_status(), Some(next));
    }

    #[test]
    fn a_completed_write_carries_the_receipt_the_command_line_answered() {
        let state = state();
        let write = state.start_write(WriteKind::Hop, None, |_| {}).unwrap();
        let receipt = serde_json::json!({"dest_id": "new", "dest_key": "pi"});
        state.finish_write(write.id, Ok(receipt.clone()));
        assert_eq!(
            serde_json::to_value(state.write_status().unwrap()).unwrap(),
            serde_json::json!({"id": write.id, "kind": "hop", "status": "completed", "receipt": receipt})
        );
    }

    #[test]
    fn a_lost_reply_keeps_the_destination_and_blocks_resubmitting_until_checked() {
        let state = state();
        let write = state
            .start_write(WriteKind::Import, Some("pi".into()), |_| {})
            .unwrap();
        state.finish_write(
            write.id,
            Err(RequestError::Unknown(CmdError::failed(
                "the command line ended",
            ))),
        );
        let reconnected = state.clone();
        let unknown = reconnected.write_status().unwrap();
        assert_eq!(
            serde_json::to_value(&unknown).unwrap(),
            serde_json::json!({
                "id": write.id, "kind": "import", "destination": "pi", "status": "unknown",
                "error": {"kind": "failed", "message": "the command line ended"}
            })
        );
        assert!(reconnected.acknowledge_write(write.id, false).is_err());
        assert_eq!(
            reconnected
                .start_write(WriteKind::Import, None, |_| panic!("blind retry"))
                .unwrap(),
            unknown
        );
        reconnected.acknowledge_write(write.id, true).unwrap();
        assert!(reconnected.write_status().is_none());
    }
}
