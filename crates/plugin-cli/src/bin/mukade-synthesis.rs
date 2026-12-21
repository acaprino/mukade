//! `mukade-synthesis`, the command of 0.1.13: `mukade-plugin-cli`'s project actions and its package factory.
use mukade_plugin_core::factory::command;
use mukade_plugin_core::synthesis::{ACTIONS, HELP, request};

fn main() {
    std::process::exit(command::program(
        "mukade-synthesis",
        env!("CARGO_PKG_VERSION"),
        |args| {
            if let [prefix, rest @ ..] = args
                && prefix == "factory"
            {
                return mukade_plugin_core::synthesis::factory("synthesis", rest);
            }
            command::run(args, "projects", HELP, ACTIONS, request, std::io::stdout())?;
            Ok(0)
        },
    ));
}
