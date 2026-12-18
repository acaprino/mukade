//! `mukade-synthesis`, the command of 0.1.13: `muro`'s project actions and its package factory.
use muro_core::factory::command;
use muro_core::synthesis::{ACTIONS, HELP, request};

fn main() {
    std::process::exit(command::program(
        "mukade-synthesis",
        env!("CARGO_PKG_VERSION"),
        |args| {
            if let [prefix, rest @ ..] = args
                && prefix == "factory"
            {
                return muro_core::synthesis::factory("synthesis", rest);
            }
            command::run(args, "projects", HELP, ACTIONS, request, std::io::stdout())?;
            Ok(0)
        },
    ));
}
