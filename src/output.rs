//! The program's standard output, written only through [`Stdout`] (`out!`, `outln!`).
//!
//! A reader that closes it early (`mukade list claude_code | head -1`, a window that went away)
//! has taken what it wanted. The write that finds it closed fails like any other write, and is
//! remembered; the command stops there, and the program ends quietly, with no message and exit 0
//! ([`fail`]), on every platform (a closed pipe is [`io::ErrorKind::BrokenPipe`] on Windows too).
//! A failure of the command itself is still reported with its own code: a closed output never
//! hides one, such as a resume that failed or a manifest that was not saved.
//!
//! `print!` and `println!` are not used: they panic on a closed output (`tests/architecture.rs`).

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

/// Set once a write to standard output found it closed.
static CLOSED: AtomicBool = AtomicBool::new(false);

/// Standard output. A write that fails because its reader closed it is remembered ([`closed`]);
/// every write returns its error, never panics.
#[derive(Debug, Default, Clone, Copy)]
pub struct Stdout;

impl Write for Stdout {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        noted(io::stdout().write(buf))
    }

    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        noted(io::stdout().write_all(buf))
    }

    fn write_fmt(&mut self, args: std::fmt::Arguments<'_>) -> io::Result<()> {
        noted(io::stdout().write_fmt(args))
    }

    fn flush(&mut self) -> io::Result<()> {
        noted(io::stdout().flush())
    }
}

/// `result`, with a closed output remembered.
fn noted<T>(result: io::Result<T>) -> io::Result<T> {
    if let Err(error) = &result
        && error.kind() == io::ErrorKind::BrokenPipe
    {
        CLOSED.store(true, Ordering::Relaxed);
    }
    result
}

/// Whether a write to standard output found it closed by its reader.
pub fn closed() -> bool {
    CLOSED.load(Ordering::Relaxed)
}

/// Whether `error` is the closed output itself: it was found closed, and the failure is a closed
/// pipe, as a write returns it or as JSON written straight to it carries it.
pub fn ends_quietly(error: &anyhow::Error) -> bool {
    closed()
        && (error
            .downcast_ref::<io::Error>()
            .is_some_and(|io| io.kind() == io::ErrorKind::BrokenPipe)
            || error
                .downcast_ref::<serde_json::Error>()
                .and_then(serde_json::Error::io_error_kind)
                == Some(io::ErrorKind::BrokenPipe))
}

/// End the program after `error`: its message on standard error and exit `code`, or nothing and
/// exit 0 when the failure is the closed output ([`ends_quietly`]).
pub fn fail(error: &anyhow::Error, code: i32) -> ! {
    if ends_quietly(error) {
        std::process::exit(0);
    }
    eprintln!("{error}");
    std::process::exit(code)
}

/// `print!` to [`Stdout`]: the write's `io::Result`, never a panic.
macro_rules! out {
    ($($arg:tt)*) => {
        ::std::io::Write::write_fmt(&mut $crate::output::Stdout, ::std::format_args!($($arg)*))
    };
}

/// `println!` to [`Stdout`]: the write's `io::Result`, never a panic. The line is written whole.
macro_rules! outln {
    () => {
        ::std::io::Write::write_all(&mut $crate::output::Stdout, b"\n")
    };
    ($($arg:tt)*) => {
        ::std::io::Write::write_fmt(
            &mut $crate::output::Stdout,
            ::std::format_args!("{}\n", ::std::format_args!($($arg)*)),
        )
    };
}

pub(crate) use {out, outln};

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a closed pipe is the closed output, and only once a write found the output closed: a
    /// closed pipe before that (a child's input) and any other failure are reported.
    #[test]
    fn only_a_closed_output_ends_quietly() {
        let pipe = || io::Error::from(io::ErrorKind::BrokenPipe);
        let other = anyhow::Error::new(io::Error::from(io::ErrorKind::PermissionDenied));
        assert!(!ends_quietly(&anyhow::Error::new(pipe())));
        assert!(noted::<()>(Err(io::Error::from(io::ErrorKind::NotFound))).is_err());
        assert!(!closed());
        assert!(noted::<()>(Err(pipe())).is_err());
        assert!(closed());
        assert!(ends_quietly(&anyhow::Error::new(pipe())));
        assert!(ends_quietly(&anyhow::Error::new(pipe()).context("write")));
        let json = serde_json::to_writer(Failing, &1).unwrap_err();
        assert!(ends_quietly(&anyhow::Error::new(json)));
        assert!(!ends_quietly(&anyhow::Error::new(ManifestFailure(pipe()))));
        assert!(!ends_quietly(&other));
        assert!(!ends_quietly(&anyhow::anyhow!("not found: x")));
    }

    struct Failing;

    #[derive(Debug)]
    struct ManifestFailure(io::Error);

    impl std::fmt::Display for ManifestFailure {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("the session was written but its manifest could not be saved")
        }
    }

    impl std::error::Error for ManifestFailure {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(&self.0)
        }
    }

    impl Write for Failing {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}
