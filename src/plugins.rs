//! Compatibility entry points shared by the desktop JSON host and the original CLI.
use anyhow::Result;
use serde_json::Value;

pub(crate) fn run(args: &[String]) -> Result<()> {
    let help = "mukade plugins [list | ACTION] [--input FILE]
Use --input - for JSON on stdin. One-shot jobs wait for completion.
list returns the saved list and last observed installations.
discover lists profile folders. scan refreshes installed plugins.
check proposes changes. apply requires the reviewed plan_id.
sync_now checks the whole list and applies safe changes on selected profiles.
watch_status reports local file observations only when monitoring is enabled.
mukade-plugins handles profiles and sync. mukade-synthesis handles projects.
Use mukade factory --help for the package CLI.";
    let mut actions = mukade_plugins::ACTIONS.to_vec();
    actions.extend(
        mukade_synthesis::ACTIONS
            .iter()
            .copied()
            .filter(|a| !mukade_plugins::ACTIONS.contains(a)),
    );
    mukade_plugin_factory::command::run(
        args,
        "list",
        help,
        &actions,
        request,
        crate::output::Stdout,
    )
}

pub(crate) fn request(action: &str, payload: Value) -> Result<Value> {
    if mukade_plugins::ACTIONS.contains(&action) {
        mukade_plugins::request(action, payload)
    } else {
        mukade_synthesis::request(action, payload)
    }
}
