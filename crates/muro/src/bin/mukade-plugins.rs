//! `mukade-plugins`, the command of 0.1.13: `muro`'s profile and sync actions.
use muro_core::factory::command;
use muro_core::management::{ACTIONS, HELP, request};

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
