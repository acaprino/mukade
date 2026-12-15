//! `mukade-ask`: one prompt to a harness or a remote endpoint, as its own command line.
//! `mukade-ask <harness> …` is `mukade ask <harness> …`, and `mukade-ask models …` is
//! `mukade models …`.

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // Already whole: `models`, and what `mukade` hands over.
        Some("ask" | "models" | "--identity") => {}
        _ => args.insert(0, "ask".to_owned()),
    }
    mukade::cli::program(&args);
}
