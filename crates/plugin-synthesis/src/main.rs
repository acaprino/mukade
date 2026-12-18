use mukade_plugin_factory::command;
use mukade_synthesis::{ACTIONS, HELP, request};

fn main() {
    std::process::exit(command::program(
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION"),
        |args| {
            if let [prefix, rest @ ..] = args
                && prefix == "factory"
            {
                return mukade_synthesis::factory(true, rest);
            }
            command::run(args, "projects", HELP, ACTIONS, request, std::io::stdout())?;
            Ok(0)
        },
    ));
}
