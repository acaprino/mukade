//! `mukade-chat`: the swarm chat as its own command line. `mukade-chat <operation>` is
//! `mukade chat <operation>` (rooms, members, messages, the local service, remote members and
//! endpoints). `mukade-chat --serve` answers the desktop window's requests, the chat's included.

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // The window's requests (JSON lines): `chat serve` is the chat service itself.
        Some("--serve") => args[0] = "serve".to_owned(),
        // Already whole: what this program starts itself with (`chat serve`, a launched agent's
        // `chat …`, a terminal's console child) and what `mukade` hands over.
        Some("chat" | "endpoints" | "--identity" | "--internal-console") => {}
        _ => args.insert(0, "chat".to_owned()),
    }
    mukade::cli::program(&args);
}
