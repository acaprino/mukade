//! `mukade list|dump|write|hop` — see [`mukade::cli`].

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let started = std::time::Instant::now();
    #[cfg(windows)]
    let result = match args.as_slice() {
        [mode, payload] if mode == "--internal-console" => {
            mukade::serve::run_console_child(payload)
        }
        _ => mukade::cli::run(&args),
    };
    #[cfg(not(windows))]
    let result = mukade::cli::run(&args);
    let phases = mukade::timing::report();
    if !phases.is_empty() {
        eprint!("{phases}");
        eprintln!(
            "{:<28} {:>9.1} ms",
            "total",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    if let Err(error) = result {
        // A closed standard output ends the program quietly, exit 0; any other failure is said,
        // with its code (`mukade::cli::exit_code`).
        mukade::output::fail(&error, mukade::cli::exit_code(&error));
    }
}
