//! The profile vault: `<data dir>/endpoints.vault`, endpoint profiles and their keys sealed with a
//! passphrase (ADR-0009).
//!
//! The file is portable: nothing in it is bound to a computer or an account, so a portable folder
//! copied to another computer takes its profiles with it and they open there with the passphrase
//! alone. Like the rest of the data folder, it is opened from a private folder on a local disk
//! that keeps permissions (not FAT32 or exFAT) and owned by the account that runs Mukade. The passphrase is stretched with Argon2id into a 256-bit key
//! that seals the profiles with XChaCha20-Poly1305; the header (format, KDF and its parameters,
//! cipher) is the associated data, so a header changed by hand fails to open as a wrong passphrase
//! would. A save draws a new salt and a new nonce.
//!
//! The passphrase comes from `MUKADE_VAULT_PASSPHRASE`. `mukade` and `mukade-chat` take it out of
//! their environment when they start ([`crate::passphrase`]), so no harness, MCP server or other
//! program they start inherits it.

use super::profile::{Endpoint, Endpoints, Secret};
use crate::bus::ChatError;
use crate::chat::security;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

/// The vault's file, beside `endpoints.json`.
pub const FILE: &str = "endpoints.vault";
/// The environment variable that holds the passphrase.
pub const PASSPHRASE_ENV: &str = crate::passphrase::ENV;
/// The shortest passphrase a new vault takes.
pub const MIN_PASSPHRASE: usize = 12;
const FORMAT: &str = "mukade.endpoints-vault/1";
const KDF: &str = "argon2id";
const CIPHER: &str = "xchacha20poly1305";
/// What a save uses: 64 MiB and three passes, as RFC 9106's second recommended option, with one
/// lane instead of four.
const MEMORY_KIB: u32 = if cfg!(test) { 8 } else { 64 * 1024 };
const ITERATIONS: u32 = if cfg!(test) { 1 } else { 3 };
/// What an open accepts: a file never asks for less than OWASP's floor or more than 1 GiB, 16
/// passes and 8 lanes, so a file edited by hand cannot make an open free or endless.
const MIN_MEMORY_KIB: u32 = if cfg!(test) { 8 } else { 19 * 1024 };
const MAX_MEMORY_KIB: u32 = 1024 * 1024;
const MAX_ITERATIONS: u32 = 16;
const MAX_PARALLELISM: u32 = 8;

/// The passphrase, as [`crate::passphrase`] took it at start. `None`: not set, empty, or not
/// valid UTF-8 ([`why_sealed`] says which).
pub fn passphrase() -> Option<Secret> {
    crate::passphrase::get()
        .and_then(|value| value.into_string().ok())
        .and_then(Secret::new)
}

/// What to do about a sealed vault.
pub fn why_sealed() -> String {
    if crate::passphrase::get().is_some() {
        format!(
            "{PASSPHRASE_ENV} is set but empty or not valid UTF-8; set it to the vault's passphrase"
        )
    } else {
        format!("set {PASSPHRASE_ENV} to its passphrase")
    }
}

fn invalid(code: &str, message: impl Into<String>) -> ChatError {
    ChatError::new(code, message)
}

fn locked() -> ChatError {
    invalid(
        "vault_locked",
        format!("{FILE} is sealed: {}", why_sealed()),
    )
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kdf {
    algorithm: String,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
    salt: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealed {
    format: String,
    kdf: Kdf,
    cipher: String,
    nonce: String,
    sealed: String,
}

/// One profile in the vault: the profile as `endpoints.json` would hold it, and its key.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    profile: Endpoint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<SealedKey>,
}

/// A key as the opened vault holds it, wiped when dropped.
#[derive(Serialize, Deserialize)]
#[serde(transparent)]
struct SealedKey(String);

impl Drop for SealedKey {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.0);
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Opened {
    endpoints: BTreeMap<String, Entry>,
}

/// The associated data: every header field but the salt's and the nonce's bytes, which the
/// key and the cipher already depend on.
fn header(kdf: &Kdf) -> Vec<u8> {
    format!(
        "{FORMAT}\n{}\n{}\n{}\n{}\n{CIPHER}",
        kdf.algorithm, kdf.memory_kib, kdf.iterations, kdf.parallelism
    )
    .into_bytes()
}

fn derive(passphrase: &Secret, kdf: &Kdf, salt: &[u8]) -> Result<XChaCha20Poly1305, ChatError> {
    let damaged = |why: &str| invalid("vault_unreadable", format!("{FILE} cannot be used: {why}"));
    let params = argon2::Params::new(kdf.memory_kib, kdf.iterations, kdf.parallelism, Some(32))
        .map_err(|_| damaged("its key parameters are not Argon2id's"))?;
    let argon = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    // Composed form: a passphrase typed on macOS, Windows or Linux opens the same vault.
    let composed: Zeroizing<String> = Zeroizing::new(
        unicode_normalization::UnicodeNormalization::nfc(passphrase.expose()).collect(),
    );
    let mut key = Zeroizing::new([0u8; 32]);
    argon
        .hash_password_into(composed.as_bytes(), salt, key.as_mut())
        .map_err(|_| damaged("its salt is not usable"))?;
    XChaCha20Poly1305::new_from_slice(key.as_ref())
        .map_err(|_| damaged("the derived key has the wrong length"))
}

fn random<const N: usize>() -> Result<[u8; N], ChatError> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|error| {
        invalid(
            "storage_failure",
            format!("no randomness to seal {FILE}: {error}"),
        )
    })?;
    Ok(bytes)
}

/// Seal `profiles` (with their keys) under `passphrase`, as the file's bytes.
fn seal(profiles: &Endpoints, passphrase: &Secret) -> Result<Vec<u8>, ChatError> {
    let opened = Opened {
        endpoints: profiles
            .endpoints
            .iter()
            .map(|(name, endpoint)| {
                let key = endpoint
                    .key
                    .as_ref()
                    .map(|k| SealedKey(k.expose().to_string()));
                let mut profile = endpoint.clone();
                profile.key = None;
                (name.clone(), Entry { profile, key })
            })
            .collect(),
    };
    let salt = random::<16>()?;
    let nonce = random::<24>()?;
    let kdf = Kdf {
        algorithm: KDF.into(),
        memory_kib: MEMORY_KIB,
        iterations: ITERATIONS,
        parallelism: 1,
        salt: STANDARD.encode(salt),
    };
    // Sized once, so that no copy of the keys is left behind by a growing buffer.
    let mut plain = Zeroizing::new(Vec::with_capacity(4096 + 2048 * opened.endpoints.len()));
    serde_json::to_writer(&mut *plain, &opened)
        .map_err(|error| invalid("storage_failure", error.to_string()))?;
    let cipher = derive(passphrase, &kdf, &salt)?;
    let sealed = cipher.encrypt(
        &XNonce::from(nonce),
        Payload {
            msg: &plain,
            aad: &header(&kdf),
        },
    );
    drop(plain);
    let sealed =
        sealed.map_err(|_| invalid("storage_failure", format!("{FILE} cannot be sealed")))?;
    let file = Sealed {
        format: FORMAT.into(),
        kdf,
        cipher: CIPHER.into(),
        nonce: STANDARD.encode(nonce),
        sealed: STANDARD.encode(sealed),
    };
    let mut bytes = serde_json::to_vec_pretty(&file)
        .map_err(|error| invalid("storage_failure", error.to_string()))?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Open the file's bytes with `passphrase`; with `strict`, every profile is checked as
/// `endpoints.json`'s are.
fn unseal(bytes: &[u8], passphrase: &Secret, strict: bool) -> Result<Endpoints, ChatError> {
    let damaged =
        |why: String| invalid("vault_unreadable", format!("{FILE} cannot be used: {why}"));
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let file: Sealed = serde_json::from_slice(text)
        .map_err(|error| damaged(format!("it is not a vault ({error})")))?;
    if file.format != FORMAT || file.kdf.algorithm != KDF || file.cipher != CIPHER {
        return Err(damaged(format!(
            "it is not a {FORMAT} file sealed with {KDF} and {CIPHER}"
        )));
    }
    if !(MIN_MEMORY_KIB..=MAX_MEMORY_KIB).contains(&file.kdf.memory_kib)
        || !(1..=MAX_ITERATIONS).contains(&file.kdf.iterations)
        || !(1..=MAX_PARALLELISM).contains(&file.kdf.parallelism)
    {
        return Err(damaged("its key parameters are out of bounds".into()));
    }
    let decode = |field: &str, what: &str| {
        STANDARD
            .decode(field)
            .map_err(|_| damaged(format!("its {what} is not base64")))
    };
    let salt = decode(&file.kdf.salt, "salt")?;
    let nonce: [u8; 24] = decode(&file.nonce, "nonce")?
        .try_into()
        .map_err(|_| damaged("its nonce is not 24 bytes".into()))?;
    let sealed = decode(&file.sealed, "content")?;
    let cipher = derive(passphrase, &file.kdf, &salt)?;
    let plain = cipher
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: &sealed,
                aad: &header(&file.kdf),
            },
        )
        .map_err(|_| {
            invalid(
                "vault_locked",
                format!(
                    "{FILE} does not open: wrong passphrase in {PASSPHRASE_ENV}, or a damaged file"
                ),
            )
        })
        .map(Zeroizing::new)?;
    let opened: Result<Opened, _> = serde_json::from_slice(&plain);
    drop(plain);
    let opened = opened.map_err(|error| damaged(format!("its profiles do not parse ({error})")))?;
    let mut profiles = Endpoints::default();
    for (name, entry) in opened.endpoints {
        let mut endpoint = entry.profile;
        endpoint.key = match entry.key {
            Some(mut key) => Some(
                Secret::new(std::mem::take(&mut key.0))
                    .ok_or_else(|| damaged(format!("{name}: its key is empty")))?,
            ),
            None => None,
        };
        let endpoint = if strict {
            super::profile::checked_named(&name, endpoint)
                .map_err(|error| damaged(error.message))?
        } else {
            endpoint
        };
        profiles.endpoints.insert(name, endpoint);
    }
    Ok(profiles)
}

pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
}

pub fn exists(data_dir: &Path) -> bool {
    std::fs::symlink_metadata(path(data_dir)).is_ok()
}

/// The vault's profiles, with their keys, each checked. `Ok(None)`: there is no vault.
pub fn open(data_dir: &Path, passphrase: Option<&Secret>) -> Result<Option<Endpoints>, ChatError> {
    read(data_dir, passphrase, true)
}

/// The vault's profiles to change one of: a profile that no longer checks (written by a Mukade
/// with other rules) is kept as it is, so that it can be replaced or removed. What is written back
/// is never used before [`open`] checks it again.
pub fn open_to_change(
    data_dir: &Path,
    passphrase: &Secret,
) -> Result<Option<Endpoints>, ChatError> {
    read(data_dir, Some(passphrase), false)
}

fn read(
    data_dir: &Path,
    passphrase: Option<&Secret>,
    strict: bool,
) -> Result<Option<Endpoints>, ChatError> {
    let path = path(data_dir);
    let unreadable = |error: io::Error| {
        invalid(
            "vault_unreadable",
            format!("{} cannot be used: {error}", path.display()),
        )
    };
    match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unreadable(error)),
        Ok(_) => {}
    }
    let passphrase = passphrase.ok_or_else(locked)?;
    security::protect_file(&path).map_err(unreadable)?;
    let bytes = security::read_private(&path).map_err(unreadable)?;
    unseal(&bytes, passphrase, strict).map(Some)
}

/// Seal `profiles` into the vault, replacing the file atomically. A new vault takes a passphrase
/// of at least [`MIN_PASSPHRASE`] characters.
pub fn save(data_dir: &Path, passphrase: &Secret, profiles: &Endpoints) -> Result<(), ChatError> {
    let path = path(data_dir);
    if !exists(data_dir) && passphrase.expose().chars().count() < MIN_PASSPHRASE {
        return Err(invalid(
            "invalid_endpoint",
            format!(
                "a new vault needs a passphrase of at least {MIN_PASSPHRASE} characters in {PASSPHRASE_ENV}"
            ),
        ));
    }
    let failed = |error: io::Error| {
        invalid(
            "storage_failure",
            format!("{} could not be written: {error}", path.display()),
        )
    };
    let bytes = seal(profiles, passphrase)?;
    // A vault past the read limit would never open again: the old file stays as it is.
    if bytes.len() > security::MAX_PRIVATE_FILE {
        return Err(invalid(
            "invalid_endpoint",
            format!(
                "{FILE} would be {} bytes, over its limit of {}: remove a profile or shorten an extra_body",
                bytes.len(),
                security::MAX_PRIVATE_FILE
            ),
        ));
    }
    security::create_private_directory(data_dir).map_err(failed)?;
    security::atomic_write(&path, &bytes).map_err(failed)
}

/// Seal the vault again under `next`, which then is the only passphrase that opens this file;
/// copies of the vault made before keep the old one. Returns how many profiles it holds.
pub fn rekey(data_dir: &Path, current: &Secret, next: &Secret) -> Result<usize, ChatError> {
    check_new(next)?;
    let profiles = open_to_change(data_dir, current)?
        .ok_or_else(|| invalid("unknown_endpoint", format!("there is no {FILE} to change")))?;
    let bytes = seal(&profiles, next)?;
    // The size does not change with the passphrase: the old file was readable, so this one is.
    security::atomic_write(&path(data_dir), &bytes).map_err(|error| {
        invalid(
            "storage_failure",
            format!("{} could not be written: {error}", path(data_dir).display()),
        )
    })?;
    Ok(profiles.endpoints.len())
}

/// Whether `passphrase` is long enough for a vault sealed now.
pub fn check_new(passphrase: &Secret) -> Result<(), ChatError> {
    if passphrase.expose().chars().count() < MIN_PASSPHRASE {
        return Err(invalid(
            "invalid_endpoint",
            format!("a vault passphrase has at least {MIN_PASSPHRASE} characters"),
        ));
    }
    Ok(())
}

/// The passphrase, or why the vault cannot be changed without it.
pub fn required_passphrase() -> Result<Secret, ChatError> {
    passphrase().ok_or_else(|| {
        invalid(
            "vault_locked",
            format!("{} (a new vault takes the one you set)", why_sealed()),
        )
    })
}

/// A profile with a key held in the vault, for tests and callers that build one.
pub fn keyed(endpoint: Endpoint, key: &str) -> Option<Endpoint> {
    Some(Endpoint {
        key: Some(Secret::new(key.to_string())?),
        ..endpoint
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::remote::Protocol;

    fn endpoint(key_env: Option<&str>) -> Endpoint {
        Endpoint {
            protocol: Protocol::OpenaiChat,
            base_url: "https://openrouter.ai/api/v1/".into(),
            model: "some-model".into(),
            key_env: key_env.map(str::to_string),
            key: None,
            context_window: 32_000,
            max_output: 1024,
            output_field: None,
            registry: None,
            schema_mode: None,
            extra_body: None,
            system_mode: None,
        }
    }

    fn pass(text: &str) -> Secret {
        Secret::new(text.into()).unwrap()
    }

    const KEY: &str = "sk-or-v1-0123456789abcdef0123456789abcdef";

    /// A profile and its key come back from the file, which holds neither in clear.
    #[test]
    fn a_sealed_vault_opens_with_its_passphrase_only() {
        let mut profiles = Endpoints::default();
        profiles
            .endpoints
            .insert("openrouter-1".into(), keyed(endpoint(None), KEY).unwrap());
        profiles
            .endpoints
            .insert("env".into(), endpoint(Some("OPENAI_API_KEY")));
        let bytes = seal(&profiles, &pass("correct horse battery")).unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(
            !text.contains(KEY) && !text.contains("openrouter") && !text.contains("some-model")
        );
        let opened = unseal(&bytes, &pass("correct horse battery"), true).unwrap();
        assert_eq!(opened.endpoints, profiles.endpoints);
        let wrong = unseal(&bytes, &pass("wrong horse battery"), true).unwrap_err();
        assert_eq!(wrong.code, "vault_locked");
        assert!(
            !format!("{opened:?}").contains(KEY),
            "a key is never in Debug"
        );
    }

    /// The header is bound to the content: a parameter changed by hand does not open.
    #[test]
    fn a_header_changed_by_hand_does_not_open() {
        let bytes = seal(&Endpoints::default(), &pass("correct horse battery")).unwrap();
        let mut file: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        file["kdf"]["iterations"] = 2.into();
        let changed = serde_json::to_vec(&file).unwrap();
        assert_eq!(
            unseal(&changed, &pass("correct horse battery"), true)
                .unwrap_err()
                .code,
            "vault_locked"
        );
        file["kdf"]["iterations"] = 99.into();
        let endless = serde_json::to_vec(&file).unwrap();
        assert_eq!(
            unseal(&endless, &pass("correct horse battery"), true)
                .unwrap_err()
                .code,
            "vault_unreadable"
        );
    }

    /// Two saves of the same profiles never share a salt or a nonce.
    #[test]
    fn every_save_draws_a_new_salt_and_nonce() {
        let a = seal(&Endpoints::default(), &pass("correct horse battery")).unwrap();
        let b = seal(&Endpoints::default(), &pass("correct horse battery")).unwrap();
        let (a, b): (Sealed, Sealed) = (
            serde_json::from_slice(&a).unwrap(),
            serde_json::from_slice(&b).unwrap(),
        );
        assert_ne!(a.kdf.salt, b.kdf.salt);
        assert_ne!(a.nonce, b.nonce);
    }

    /// A save past the read limit is refused and leaves the vault as it was; a profile that no
    /// longer checks blocks the vault's use, never its own removal.
    #[test]
    fn a_vault_stays_openable_and_changeable() {
        let dir = std::env::temp_dir().join(format!("mukade-vault-{}", uuid::Uuid::new_v4()));
        let pass = pass("correct horse battery");
        let mut profiles = Endpoints::default();
        profiles
            .endpoints
            .insert("openrouter-1".into(), keyed(endpoint(None), KEY).unwrap());
        save(&dir, &pass, &profiles).unwrap();
        let mut big = profiles.clone();
        let body = serde_json::json!({"provider": {"order": ["x".repeat(15_000)]}});
        for n in 0..5 {
            let mut endpoint = endpoint(None);
            endpoint.extra_body = Some(body.as_object().unwrap().clone());
            big.endpoints.insert(format!("big-{n}"), endpoint);
        }
        assert_eq!(
            save(&dir, &pass, &big).unwrap_err().code,
            "invalid_endpoint"
        );
        assert_eq!(open(&dir, Some(&pass)).unwrap().unwrap().endpoints.len(), 1);

        let mut stale = endpoint(None);
        stale.max_output = 20_000;
        profiles.endpoints.insert("stale".into(), stale);
        save(&dir, &pass, &profiles).unwrap();
        assert_eq!(
            open(&dir, Some(&pass)).unwrap_err().code,
            "vault_unreadable"
        );
        let mut changing = open_to_change(&dir, &pass).unwrap().unwrap();
        changing.endpoints.remove("stale");
        save(&dir, &pass, &changing).unwrap();
        let opened = open(&dir, Some(&pass)).unwrap().unwrap();
        let key = opened.endpoints["openrouter-1"].key(|_| panic!("no variable is read"));
        assert_eq!(key.unwrap().as_deref(), Some(KEY));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `endpoints.json` never takes a key, nor the profiles of an opened vault.
    #[test]
    fn the_plain_file_never_takes_a_key() {
        let dir = std::env::temp_dir().join(format!("mukade-vault-{}", uuid::Uuid::new_v4()));
        let mut keyed_set = Endpoints::default();
        keyed_set
            .endpoints
            .insert("k".into(), keyed(endpoint(None), KEY).unwrap());
        assert_eq!(keyed_set.save(&dir).unwrap_err().code, "storage_failure");
        let merged = Endpoints {
            vault: super::super::profile::Vault::Open(Default::default()),
            ..Endpoints::default()
        };
        assert_eq!(merged.save(&dir).unwrap_err().code, "storage_failure");
        assert!(!Endpoints::path(&dir).exists());
        // A key from a file a Windows editor saved, and one that is not a key.
        assert_eq!(
            Secret::new(format!("\u{FEFF}{KEY}\r\n")).unwrap().expose(),
            KEY
        );
        assert!(keyed(endpoint(None), "sk key").unwrap().checked().is_err());
        assert!(keyed(endpoint(None), "sk-é").unwrap().checked().is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The file on disk is copied as it is: it opens from another folder.
    #[test]
    fn a_vault_copied_to_another_folder_opens() {
        let root = std::env::temp_dir().join(format!("mukade-vault-{}", uuid::Uuid::new_v4()));
        let (one, two) = (root.join("one"), root.join("two"));
        assert!(
            open(&one, None).unwrap().is_none(),
            "no vault, nothing to open"
        );
        let mut profiles = Endpoints::default();
        profiles
            .endpoints
            .insert("openrouter-1".into(), keyed(endpoint(None), KEY).unwrap());
        assert_eq!(
            save(&one, &pass("short"), &profiles).unwrap_err().code,
            "invalid_endpoint",
            "a new vault takes a long passphrase"
        );
        save(&one, &pass("correct horse battery"), &profiles).unwrap();
        std::fs::create_dir_all(&two).unwrap();
        std::fs::copy(path(&one), path(&two)).unwrap();
        let opened = open(&two, Some(&pass("correct horse battery")))
            .unwrap()
            .unwrap();
        assert_eq!(
            opened.endpoints["openrouter-1"]
                .key
                .as_ref()
                .unwrap()
                .expose(),
            KEY
        );
        assert_eq!(open(&two, None).unwrap_err().code, "vault_locked");

        // A new passphrase: this file opens with it alone, the copy made before keeps the old.
        let (old, new) = (pass("correct horse battery"), pass("Ångström staple 42"));
        assert_eq!(
            rekey(&two, &old, &pass("too short")).unwrap_err().code,
            "invalid_endpoint"
        );
        assert_eq!(
            rekey(&two, &pass("not the passphrase"), &new)
                .unwrap_err()
                .code,
            "vault_locked"
        );
        assert_eq!(rekey(&two, &old, &new).unwrap(), 1);
        assert_eq!(open(&two, Some(&old)).unwrap_err().code, "vault_locked");
        // The same passphrase typed in decomposed form (as macOS may) opens it.
        let decomposed = pass("A\u{30A}ngstro\u{308}m staple 42");
        let reopened = open(&two, Some(&decomposed)).unwrap().unwrap();
        assert_eq!(
            reopened.endpoints["openrouter-1"]
                .key
                .as_ref()
                .unwrap()
                .expose(),
            KEY
        );
        assert!(open(&one, Some(&old)).unwrap().is_some());
        assert_eq!(
            rekey(&root.join("three"), &old, &new).unwrap_err().code,
            "unknown_endpoint"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
