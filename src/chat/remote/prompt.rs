//! A secret typed in the terminal without showing it: an API key for `--key-stdin`, a new vault
//! passphrase. The terminal's echo is turned off while the line is read and put back after, with
//! the platform's own calls (termios on Unix, the console mode on Windows): no dependency.

use std::io::{self, BufRead, Write};

/// Ask `question` on standard error and read one line from the terminal without echoing it.
/// The line is returned without its line break; the caller trims and checks it.
pub fn hidden(question: &str) -> io::Result<String> {
    let mut err = io::stderr();
    write!(err, "{question}")?;
    err.flush()?;
    let mut line = {
        let _echo = EchoOff::new()?;
        // Room enough that reading never moves the text and leaves a copy behind.
        let mut line = String::with_capacity(4096);
        io::stdin().lock().read_line(&mut line)?;
        line
    };
    // The Enter the person typed was not shown.
    writeln!(err)?;
    if line.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "the terminal closed before a line was typed",
        ));
    }
    // Cut in place, so that the caller wipes the one buffer the secret was ever in.
    let end = line.trim_end_matches(['\n', '\r']).len();
    line.truncate(end);
    Ok(line)
}

/// The terminal's echo, off until this is dropped.
// shortcut: Ctrl-C ends the process without the drop, so a shell without line editing keeps the
// echo off (`stty echo` brings it back); catch the signal if that is ever reported.
struct EchoOff {
    #[cfg(unix)]
    saved: libc::termios,
    #[cfg(windows)]
    saved: (windows_sys::Win32::Foundation::HANDLE, u32),
}

#[cfg(unix)]
impl EchoOff {
    fn new() -> io::Result<Self> {
        // SAFETY: termios is plain data, filled by tcgetattr before it is read.
        let mut saved: libc::termios = unsafe { std::mem::zeroed() };
        // SAFETY: standard input is a valid descriptor for the life of the process.
        if unsafe { libc::tcgetattr(libc::STDIN_FILENO, &mut saved) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let mut quiet = saved;
        quiet.c_lflag &= !libc::ECHO;
        // SAFETY: as above, with a termios read from this terminal.
        if unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &quiet) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(EchoOff { saved })
    }
}

#[cfg(unix)]
impl Drop for EchoOff {
    fn drop(&mut self) {
        // SAFETY: puts back the settings read in `new`.
        unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &self.saved) };
    }
}

#[cfg(windows)]
impl EchoOff {
    fn new() -> io::Result<Self> {
        use windows_sys::Win32::System::Console::{
            ENABLE_ECHO_INPUT, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE, SetConsoleMode,
        };
        // SAFETY: the standard input handle is owned by the process; the mode is plain data.
        unsafe {
            let handle = GetStdHandle(STD_INPUT_HANDLE);
            let mut mode = 0u32;
            if GetConsoleMode(handle, &mut mode) == 0 {
                return Err(io::Error::last_os_error());
            }
            if SetConsoleMode(handle, mode & !ENABLE_ECHO_INPUT) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(EchoOff {
                saved: (handle, mode),
            })
        }
    }
}

#[cfg(windows)]
impl Drop for EchoOff {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Console::SetConsoleMode;
        // SAFETY: puts back the mode read in `new`, on the same handle.
        unsafe { SetConsoleMode(self.saved.0, self.saved.1) };
    }
}

#[cfg(not(any(unix, windows)))]
impl EchoOff {
    fn new() -> io::Result<Self> {
        Err(io::Error::other(
            "this platform cannot hide what is typed: give the secret through a pipe or a file",
        ))
    }
}
