//! `muro`: Muro, now in Mukade, as its own command line, as `vago` is the harness finder's.
//! `muro ACTION` manages plugins and projects, `muro factory …` runs the package factory and
//! `muro --serve` answers the desktop window. `mukade plugins …` and `mukade factory …` hand their
//! whole command line here, so a leading `plugins` is dropped.
use muro_core::factory::command;

fn main() {
    std::process::exit(command::program(
        env!("CARGO_PKG_NAME"),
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
                    muro_core::synthesis::factory(if mukade { "1" } else { "muro" }, rest)
                }
                [serve] if serve == "--serve" => muro_core::serve::run().map(|()| 0),
                _ => {
                    let actions = muro_core::actions();
                    let out = std::io::stdout();
                    command::run(
                        args,
                        "list",
                        muro_core::HELP,
                        &actions,
                        muro_core::request,
                        out,
                    )?;
                    Ok(0)
                }
            }
        },
    ));
}
