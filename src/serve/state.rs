//! What `mukade serve` keeps between requests: the installations it lists and what each one listed,
//! and the session the reader has open. A window that asks again finds them here, so a large
//! session is read once for its transcript, its turn limits and its raw pages.

use crate::model::Session;
use crate::reader::SessionInfo;
use crate::roots::StoreRoots;
use crate::serve::error::{CmdError, CmdResult};
use crate::serve::locations::{self, Location};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

pub struct Cached {
    pub installation: String,
    pub id: String,
    pub session: Arc<Session>,
}

#[derive(Default)]
struct TranscriptCache {
    generation: u64,
    opened: Option<Cached>,
}

pub struct Inner {
    pub standard: StoreRoots,
    locations: Mutex<Vec<Location>>,
    /// What each installation's reader listed last, by key: the hop, the resume and the export
    /// need a session's folder, parent and readability without listing the store again.
    listed: Mutex<HashMap<String, Vec<SessionInfo>>>,
    /// Held for a whole scan-and-list, so two listings never interleave their results.
    inventory: Mutex<()>,
    cached: Mutex<TranscriptCache>,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl AppState {
    pub fn new(standard: StoreRoots) -> Self {
        let locations = locations::standard_locations(&standard);
        Self(Arc::new(Inner {
            standard,
            locations: Mutex::new(locations),
            listed: Mutex::new(HashMap::new()),
            inventory: Mutex::new(()),
            cached: Mutex::new(TranscriptCache::default()),
        }))
    }

    pub fn standard(&self) -> &StoreRoots {
        &self.0.standard
    }

    fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn set_locations(&self, locations: Vec<Location>) {
        *Self::locked(&self.0.locations) = locations;
    }

    pub fn locations(&self) -> Vec<Location> {
        Self::locked(&self.0.locations).clone()
    }

    pub fn location(&self, key: &str) -> CmdResult<Location> {
        Self::locked(&self.0.locations)
            .iter()
            .find(|location| location.key() == key)
            .cloned()
            .ok_or_else(|| CmdError::not_found(format!("no installation {key}: reload the list")))
    }

    /// One scan-and-list at a time; the guard ends it.
    pub fn begin_inventory(&self) -> MutexGuard<'_, ()> {
        Self::locked(&self.0.inventory)
    }

    pub fn set_listed(&self, key: &str, sessions: Vec<SessionInfo>) {
        Self::locked(&self.0.listed).insert(key.to_string(), sessions);
    }

    pub fn listed(&self, key: &str) -> Option<Vec<SessionInfo>> {
        Self::locked(&self.0.listed).get(key).cloned()
    }

    /// One listed session of `key`.
    pub fn listed_session(&self, key: &str, id: &str) -> CmdResult<SessionInfo> {
        Self::locked(&self.0.listed)
            .get(key)
            .and_then(|sessions| sessions.iter().find(|info| info.id == id))
            .cloned()
            .ok_or_else(|| {
                CmdError::not_found(format!("{id} is not listed in {key}: reload the list"))
            })
    }

    pub fn cache_generation(&self) -> u64 {
        Self::locked(&self.0.cached).generation
    }

    pub fn invalidate_transcript(&self) {
        let mut cached = Self::locked(&self.0.cached);
        cached.generation += 1;
        cached.opened = None;
    }

    pub fn cache_session(
        &self,
        installation: &str,
        id: &str,
        generation: u64,
        session: Session,
    ) -> Arc<Session> {
        let session = Arc::new(session);
        let mut cached = Self::locked(&self.0.cached);
        if cached.generation == generation {
            cached.opened = Some(Cached {
                installation: installation.to_string(),
                id: id.to_string(),
                session: session.clone(),
            });
        }
        session
    }

    pub fn cached_session(&self, installation: &str, id: &str) -> Option<Arc<Session>> {
        Self::locked(&self.0.cached)
            .opened
            .as_ref()
            .filter(|cached| cached.installation == installation && cached.id == id)
            .map(|cached| cached.session.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_installation_is_found_by_its_key_and_an_unknown_one_is_refused() {
        let state = AppState::new(StoreRoots::default());
        let first = state.locations()[0].key();
        assert!(state.location(&first).is_ok());
        let error = state.location("nope").unwrap_err();
        assert_eq!(error.kind, "not_found");
    }

    #[test]
    fn the_open_session_is_cached_for_the_installation_and_id_it_was_read_for() {
        use crate::scratch::Scratch;
        let state = AppState::new(StoreRoots::default());
        let scratch = Scratch::new("cache");
        let roots = crate::serve::testing::claude_store(&scratch);
        let location = crate::serve::locations::standard_locations(&roots).remove(0);
        let session =
            crate::serve::sessions::read(&location, crate::serve::testing::CLAUDE_FIXTURE).unwrap();
        state.cache_session("claude_code", "x", state.cache_generation(), session);
        assert!(state.cached_session("claude_code", "x").is_some());
        assert!(state.cached_session("claude_code", "y").is_none());
        assert!(state.cached_session("codex", "x").is_none());
    }
}
