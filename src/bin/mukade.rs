//! `mukade list|dump|write|hop` — see [`mukade::cli`].

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    mukade::cli::program("mukade", &args);
}
