use anyhow::{Context, Result};
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};
use vago_core::finder::{FinderContext, find_installations};

/// Use the active installation in Mukade's own inventory.
pub fn resolve_executable(_data: &Path, harness: &str) -> Result<String> {
    let id = match harness {
        "claude-code" => "claude_code",
        other => other,
    };
    let copies = find_installations(&FinderContext::for_executable_lookup(), Some(id));
    copies
        .installations
        .into_iter()
        .filter(|c| {
            !c.bundled
                && c.active
                && c.interrupted_operation.is_none()
                && !matches!(c.status.as_str(), "missing" | "broken" | "not_found")
        })
        .find_map(|c| c.executable.map(|e| e.path))
        .with_context(|| format!("Mukade found no active {harness} on this computer"))
}

/// Whether the registry refused a request because another writer held it. It refuses before it
/// does anything, so the same request can be sent again.
pub fn is_busy(error: &anyhow::Error) -> bool {
    format!("{error:#}").contains(mukade_plugin_registry::service::BUSY)
}
/// Runs `attempt` again, every `step`, while it fails because the registry is busy, for `limit`
/// at most; then the error is returned as it is. Any other result is returned at once.
pub fn retry_while_busy<T>(
    limit: Duration,
    step: Duration,
    mut attempt: impl FnMut() -> Result<T>,
) -> Result<T> {
    let end = Instant::now() + limit;
    loop {
        match attempt() {
            Err(error) if is_busy(&error) && Instant::now() < end => thread::sleep(step),
            result => return result,
        }
    }
}
