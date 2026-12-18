//! `mukade list|dump|write|hop` — see [`mukade::cli`].

fn main() {
    // Before any thread: no program mukade starts inherits the vault's passphrase.
    #[cfg(feature = "remote")]
    mukade::chat::remote::vault::take_passphrase_from_env();
    let args: Vec<String> = std::env::args().skip(1).collect();
    mukade::cli::program("mukade", &args);
}
