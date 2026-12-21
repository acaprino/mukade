//! `mukade-plugins`, the command of 0.1.13: `mukade-plugin-cli`'s profile and sync actions.
use mukade_plugin_core::factory::command;
use mukade_plugin_core::management::{ACTIONS, HELP, request};

fn main() {
    std::process::exit(command::program(
        "mukade-plugins",
        env!("CARGO_PKG_VERSION"),
        |args| {
            command::run(args, "list", HELP, ACTIONS, request, std::io::stdout())?;
            Ok(0)
        },
    ));
}
