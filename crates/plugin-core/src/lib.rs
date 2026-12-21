//! Mukade plugin services: plugin sources, target profiles and sync ([`management`]), and plugin
//! projects with their package factory ([`synthesis`]). The `mukade-plugin-cli` command line and the desktop
//! window (through `mukade-plugin-cli --serve`, [`serve`]) take everything from here; `mukade` links none of it
//! and hands `mukade plugins …` and `mukade factory …` to the `mukade-plugin-cli` beside it.
use anyhow::Result;
use serde_json::Value;

pub mod management;
pub mod serve;
pub mod synthesis;

/// The plugin libraries, for a caller that needs more than its actions.
pub use mukade_plugin_factory as factory;
pub use mukade_plugin_registry as registry;

pub const HELP: &str = "mukade-plugin-cli [list | ACTION] [--input FILE]
mukade-plugin-cli factory COMMAND [OPTIONS]
mukade-plugin-cli --serve
Use --input - for JSON on stdin. One-shot jobs wait for completion. The default is list.
list returns the saved list and last observed installations.
discover lists profile folders. scan refreshes installed plugins.
orchestration previews native skills and session policies. save_orchestration accepts the reviewed plan.
dispatch resolves a command or host decision. session_start emits the approved session context.
post_tool_use repeats current approved session rules after a native skill runs.
check proposes changes. apply requires the reviewed plan_id.
sync_now checks the whole list and applies safe changes on selected profiles.
watch_status reports local file observations only when monitoring is enabled.
projects lists plugin projects. Run mukade-plugin-cli factory --help for the package CLI.
--serve answers the desktop window's plugin requests, one JSON line each.";

/// Every action: Plugin Management's, then Plugin Synthesis's that it does not have.
pub fn actions() -> Vec<&'static str> {
    let mut actions = management::ACTIONS.to_vec();
    actions.extend(
        synthesis::ACTIONS
            .iter()
            .copied()
            .filter(|a| !management::ACTIONS.contains(a)),
    );
    actions
}

/// Run `action` with its JSON `payload`, whichever half owns it.
pub fn request(action: &str, payload: Value) -> Result<Value> {
    if management::ACTIONS.contains(&action) {
        management::request(action, payload)
    } else {
        synthesis::request(action, payload)
    }
}
