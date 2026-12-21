// Plugin management and synthesis share this entry point with the compatibility binary.
// `mukade-plugin-cli ACTION` manages plugins and projects, `mukade-plugin-cli factory …` runs the package factory and
// `mukade-plugin-cli --serve` answers the desktop window. `mukade plugins …` and `mukade factory …` hand their
// whole command line here, so a leading `plugins` is dropped.
use mukade_plugin_core::factory::command;

fn main() {
    std::process::exit(command::program(
        env!("CARGO_BIN_NAME"),
        env!("CARGO_PKG_VERSION"),
        |args| {
            let args = match args {
                [prefix, rest @ ..] if prefix == "plugins" => rest,
                _ => args,
            };
            match args {
                [prefix, rest @ ..] if prefix == "factory" => {
                    // `mukade factory …` says so (`MUKADE_FACTORY_CLI=1`), and its help keeps its name.
                    let mukade = std::env::var("MUKADE_FACTORY_CLI").is_ok_and(|v| v == "1");
                    let caller = if mukade {
                        "1"
                    } else if env!("CARGO_BIN_NAME") == "muro" {
                        "muro"
                    } else {
                        "plugin-cli"
                    };
                    mukade_plugin_core::synthesis::factory(caller, rest)
                }
                [serve] if serve == "--serve" => mukade_plugin_core::serve::run().map(|()| 0),
                _ => {
                    let actions = mukade_plugin_core::actions();
                    let out = std::io::stdout();
                    command::run(
                        args,
                        "list",
                        mukade_plugin_core::HELP,
                        &actions,
                        mukade_plugin_core::request,
                        out,
                    )?;
                    Ok(0)
                }
            }
        },
    ));
}
