//! `mukade-chat`: the swarm chat as its own command line. `mukade-chat <operation>` is
//! `mukade chat <operation>` (rooms, members, messages, the local service, remote members and
//! endpoints). `mukade-chat --serve` answers the desktop window's requests, the chat's included.
//! It also runs what `mukade` hands over for want of an HTTP stack: `ask remote`, `models remote`.

use std::io::Write;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Its own name, so that a check tells it from `mukade` (with an argument, `mukade` refuses it).
    if args == ["--identity"] {
        let _ = writeln!(
            std::io::stdout(),
            "{}",
            mukade::cli::identity("mukade-chat")
        );
        return;
    }
    match args.first().map(String::as_str) {
        // The window's requests (JSON lines): `chat serve` is the chat service itself.
        Some("--serve") => args[0] = "serve".to_owned(),
        // Already whole: what this program starts itself with (`chat serve`, a launched agent's
        // `chat …`, a terminal's console child) and what `mukade` hands over.
        Some("chat" | "endpoints" | "ask" | "models" | "--identity" | "--internal-console") => {}
        _ => args.insert(0, "chat".to_owned()),
    }
    mukade::cli::program(&args);
}
