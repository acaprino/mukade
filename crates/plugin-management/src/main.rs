use mukade_plugin_factory::command;
use mukade_plugins::{ACTIONS, HELP, request};

fn main() {
    std::process::exit(command::program(
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION"),
        |args| {
            command::run(args, "list", HELP, ACTIONS, request, std::io::stdout())?;
            Ok(0)
        },
    ));
}
