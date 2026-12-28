//! `mukade-chat`: the swarm chat as its own command line. `mukade-chat <operation>` is
//! `mukade chat <operation>` (rooms, members, messages, the local service, remote members and
//! endpoints). `mukade-chat --serve` answers the desktop window's requests, the chat's included.
//! It also runs what `mukade` hands over for want of an HTTP stack: `ask remote`, `models remote`.

/// What `mukade-chat --help` says before the operations, which are `mukade chat`'s.
const HEADER: &str = "\
mukade-chat: the chat of Mukade as its own command line

  mukade-chat <operation> [options]   is `mukade chat <operation> [options]`, below
  mukade-chat --serve                 the desktop window's requests, as JSON lines (`serve`,
                                      without dashes, is `chat serve`: the service itself)
  mukade-chat --identity              {\"name\",\"version\",\"commit\",\"target\"} as JSON
  mukade-chat --version               its name and version

";

fn main() {
    // Before any thread: no harness, MCP server or service it starts inherits the passphrase.
    mukade::passphrase::take_from_env();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // The window's requests (JSON lines): `chat serve` is the chat service itself.
        Some("--serve") => args[0] = "serve".to_owned(),
        Some("-h" | "--help" | "help") if args.len() == 1 => {
            let _ = std::io::Write::write_all(&mut mukade::output::Stdout, HEADER.as_bytes());
            args = vec!["chat".to_owned(), "--help".to_owned()];
        }
        // Already whole: what this program starts itself with (`chat serve`, a launched agent's
        // `chat …`, a terminal's console child) and what `mukade` hands over.
        Some(
            "chat" | "endpoints" | "ask" | "models" | "--identity" | "--version" | "-V"
            | "--internal-console",
        ) => {}
        _ => args.insert(0, "chat".to_owned()),
    }
    mukade::cli::program("mukade-chat", &args);
}
