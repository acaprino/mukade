//! F9: a resume opens a new terminal window running the harness's interactive command, in the
//! session's folder, with the store variables its installation needs.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};

/// The variables `apply` sets (or removes, `None`) on a command, collected so they can be put on
/// whatever process actually starts the harness.
pub fn store_env(apply: impl FnOnce(&mut Command)) -> Vec<(OsString, Option<OsString>)> {
    let mut probe = Command::new("probe");
    apply(&mut probe);
    probe
        .get_envs()
        .map(|(key, value)| (key.to_owned(), value.map(ToOwned::to_owned)))
        .collect()
}

fn with_env(command: &mut Command, env: &[(OsString, Option<OsString>)]) {
    for (key, value) in env {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
}

/// Whether `program` is a file in one of the `PATH` folders.
#[cfg_attr(not(windows), allow(dead_code))]
fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|folder| folder.join(program).is_file())
    })
}

/// Start `argv` in a new terminal window. Answers once the terminal has started, not when the
/// harness exits.
pub fn launch(
    argv: &[String],
    cwd: Option<&Path>,
    env: &[(OsString, Option<OsString>)],
) -> Result<(), String> {
    let Some((program, args)) = argv.split_first() else {
        return Err("no command to run".to_string());
    };
    launch_in_terminal(program, args, cwd, env)
}

#[cfg(unix)]
fn launch_in_terminal(
    program: &str,
    args: &[String],
    cwd: Option<&Path>,
    env: &[(OsString, Option<OsString>)],
) -> Result<(), String> {
    let mut command = terminal_command(program, args, cwd, env)?;
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    with_env(&mut command, env);
    spawn_terminal_client(command)
}

/// A terminal client opens or attaches to its own terminal. It never uses the serve pipes.
fn spawn_terminal_client(mut command: Command) -> Result<(), String> {
    detached_stdio(&mut command)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("{}: {error}", command.get_program().to_string_lossy()))
}

fn detached_stdio(command: &mut Command) -> &mut Command {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

/// Windows Terminal when it is installed and nothing has to be set in the environment (a
/// running `wt` opens the tab in its own process, which never sees this one's variables); else a
/// new console window of its own, which inherits them.
#[cfg(windows)]
fn launch_in_terminal(
    program: &str,
    args: &[String],
    cwd: Option<&Path>,
    env: &[(OsString, Option<OsString>)],
) -> Result<(), String> {
    if env.is_empty() && on_path("wt.exe") {
        let mut command = Command::new("wt");
        command.arg("new-tab");
        if let Some(cwd) = cwd {
            command.current_dir(cwd);
            command.arg("-d").arg(cwd);
        }
        command.arg("--").arg(program).args(args);
        return spawn_terminal_client(command);
    }
    ConsoleLaunch::new(program, args, cwd, env)
        .start()
        .map_err(|error| format!("{program}: {error:#}"))
}

#[cfg(windows)]
type ConsoleEnv = Vec<(Vec<u16>, Option<Vec<u16>>)>;

#[cfg(windows)]
#[derive(serde::Serialize, serde::Deserialize)]
struct ConsoleLaunch {
    program: String,
    args: Vec<String>,
    cwd: Option<Vec<u16>>,
    env: ConsoleEnv,
    ready_id: String,
}

#[cfg(windows)]
impl ConsoleLaunch {
    fn new(
        program: &str,
        args: &[String],
        cwd: Option<&Path>,
        env: &[(OsString, Option<OsString>)],
    ) -> Self {
        use std::os::windows::ffi::OsStrExt;

        Self {
            program: program.to_string(),
            args: args.to_vec(),
            cwd: cwd.map(|path| path.as_os_str().encode_wide().collect()),
            env: env
                .iter()
                .map(|(key, value)| {
                    (
                        key.encode_wide().collect(),
                        value.as_ref().map(|value| value.encode_wide().collect()),
                    )
                })
                .collect(),
            ready_id: uuid::Uuid::new_v4().simple().to_string(),
        }
    }

    fn ready_event_name(&self) -> anyhow::Result<Vec<u16>> {
        let id = uuid::Uuid::parse_str(&self.ready_id)?;
        Ok(format!(r"Local\mukade-terminal-{}", id.simple())
            .encode_utf16()
            .chain([0])
            .collect())
    }

    fn payload(&self) -> anyhow::Result<String> {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        Ok(serde_json::to_vec(self)?
            .into_iter()
            .flat_map(|byte| [HEX[usize::from(byte >> 4)], HEX[usize::from(byte & 15)]])
            .map(char::from)
            .collect())
    }

    fn from_payload(payload: &str) -> anyhow::Result<Self> {
        use anyhow::Context;

        let pairs = payload.as_bytes().chunks_exact(2);
        anyhow::ensure!(pairs.remainder().is_empty(), "invalid terminal request");
        let digit = |byte: u8| char::from(byte).to_digit(16).map(|value| value as u8);
        let bytes: Vec<u8> = pairs
            .map(|pair| Some(digit(pair[0])? * 16 + digit(pair[1])?))
            .collect::<Option<_>>()
            .context("invalid terminal request")?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    fn start(&self) -> anyhow::Result<()> {
        use std::os::windows::ffi::OsStrExt;
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::{WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::{
            CREATE_NEW_CONSOLE, CreateEventW, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW,
            WaitForMultipleObjects,
        };

        let ready_name = self.ready_event_name()?;
        // SAFETY: The event name is a NUL-terminated UUID-derived name and is live for the call.
        let ready = unsafe { CreateEventW(null(), 0, 0, ready_name.as_ptr()) };
        if ready.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        // SAFETY: CreateEventW returned a new owned handle.
        let ready = unsafe { OwnedHandle::from_raw_handle(ready) };
        let exe: Vec<u16> = std::env::current_exe()?
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect();
        let mut command_line: Vec<u16> = format!("mukade --internal-console {}", self.payload()?)
            .encode_utf16()
            .chain([0])
            .collect();
        let startup = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut child = PROCESS_INFORMATION::default();
        // SAFETY: Both strings are NUL-terminated and the command line buffer is mutable. All
        // structures live through the call. Handle inheritance is disabled and STARTF_USESTDHANDLES
        // is clear, so Windows sets the child's standard handles to the new console.
        let started = unsafe {
            CreateProcessW(
                exe.as_ptr(),
                command_line.as_mut_ptr(),
                null(),
                null(),
                0,
                CREATE_NEW_CONSOLE,
                null(),
                null(),
                &startup,
                &mut child,
            )
        };
        if started == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        // SAFETY: CreateProcessW succeeded and returned two distinct owned handles.
        let (process, _thread) = unsafe {
            (
                OwnedHandle::from_raw_handle(child.hProcess),
                OwnedHandle::from_raw_handle(child.hThread),
            )
        };
        let waiting = [ready.as_raw_handle(), process.as_raw_handle()];
        // SAFETY: The array contains two live waitable handles and is valid for this call.
        let outcome = unsafe { WaitForMultipleObjects(2, waiting.as_ptr(), 0, 10_000) };
        match outcome {
            WAIT_OBJECT_0 => Ok(()),
            WAIT_TIMEOUT => anyhow::bail!("could not confirm terminal startup within 10 seconds"),
            WAIT_FAILED => Err(std::io::Error::last_os_error().into()),
            _ => anyhow::bail!("the harness could not start in its terminal"),
        }
    }
}

/// Runs the requested harness from the fresh console created for this invocation.
#[cfg(windows)]
pub fn run_console_child(payload: &str) -> anyhow::Result<()> {
    use anyhow::Context;
    use std::io::IsTerminal;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};

    anyhow::ensure!(
        std::io::stdin().is_terminal()
            && std::io::stdout().is_terminal()
            && std::io::stderr().is_terminal(),
        "no interactive terminal for this launch"
    );
    let launch = ConsoleLaunch::from_payload(payload)?;
    let ready_name = launch.ready_event_name()?;
    // SAFETY: The event name is NUL-terminated and the buffer is live through the call.
    let ready = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, ready_name.as_ptr()) };
    if ready.is_null() {
        return Err(std::io::Error::last_os_error()).context("terminal request expired");
    }
    // SAFETY: OpenEventW returned a new owned handle, closed by OwnedHandle on drop.
    let ready = unsafe { OwnedHandle::from_raw_handle(ready) };
    let mut command = Command::new(&launch.program);
    command.args(&launch.args);
    if let Some(cwd) = launch.cwd {
        command.current_dir(OsString::from_wide(&cwd));
    }
    let env = launch.env.into_iter().map(|(key, value)| {
        (
            OsString::from_wide(&key),
            value.map(|value| OsString::from_wide(&value)),
        )
    });
    with_env(&mut command, &env.collect::<Vec<_>>());
    // Rust preserves the actual console handles and handles .cmd launchers with its own quoting.
    let mut child = command
        .spawn()
        .with_context(|| format!("{} did not start", launch.program))?;
    // SAFETY: The event handle is live and was opened with EVENT_MODIFY_STATE.
    if unsafe { SetEvent(ready.as_raw_handle()) } == 0 {
        return Err(std::io::Error::last_os_error()).context("report terminal startup");
    }
    child.wait()?;
    Ok(())
}

/// Terminal.app runs a `.command` script: the only way to hand it a folder and variables.
#[cfg(target_os = "macos")]
fn terminal_command(
    program: &str,
    args: &[String],
    cwd: Option<&Path>,
    env: &[(OsString, Option<OsString>)],
) -> Result<Command, String> {
    use std::os::unix::fs::PermissionsExt;
    let quote = |text: &str| format!("'{}'", text.replace('\'', r"'\''"));
    let mut script = String::from("#!/bin/sh\n");
    if let Some(cwd) = cwd {
        script.push_str(&format!("cd {} || exit 1\n", quote(&cwd.to_string_lossy())));
    }
    for (key, value) in env {
        let key = key.to_string_lossy();
        match value {
            Some(value) => script.push_str(&format!(
                "export {key}={}\n",
                quote(&value.to_string_lossy())
            )),
            None => script.push_str(&format!("unset {key}\n")),
        }
    }
    script.push_str("exec");
    for part in std::iter::once(program).chain(args.iter().map(String::as_str)) {
        script.push(' ');
        script.push_str(&quote(part));
    }
    script.push('\n');
    let path = std::env::temp_dir().join(format!(
        "mukade-resume-{}-{}.command",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_millis())
    ));
    std::fs::write(&path, script).map_err(|error| format!("{}: {error}", path.display()))?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let mut command = Command::new("open");
    command.arg("-a").arg("Terminal").arg(path);
    Ok(command)
}

/// `$TERMINAL`, else the Debian alternative every desktop installs. Terminals disagree on how a
/// command is handed over: [`linux_terminal_args`] knows the common ones.
#[cfg(all(unix, not(target_os = "macos")))]
fn terminal_command(
    program: &str,
    args: &[String],
    cwd: Option<&Path>,
    _env: &[(OsString, Option<OsString>)],
) -> Result<Command, String> {
    let terminal = std::env::var("TERMINAL")
        .ok()
        .filter(|terminal| !terminal.trim().is_empty())
        .unwrap_or_else(|| "x-terminal-emulator".to_string());
    if !terminal.contains('/') && !on_path(&terminal) {
        return Err(format!(
            "no terminal to open: set TERMINAL, or install {terminal}"
        ));
    }
    let mut command = Command::new(&terminal);
    command.args(linux_terminal_args(&terminal, program, args, cwd));
    Ok(command)
}

/// The arguments that make `terminal` run `program args` (in `cwd` where the terminal is a
/// server that ignores its own working folder). `-e` with the command's words after it, as
/// Debian's `x-terminal-emulator` policy states, for any other.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn linux_terminal_args(
    terminal: &str,
    program: &str,
    args: &[String],
    cwd: Option<&Path>,
) -> Vec<OsString> {
    let name = Path::new(terminal)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let command = std::iter::once(OsString::from(program)).chain(args.iter().map(OsString::from));
    let mut out: Vec<OsString> = Vec::new();
    match name.as_str() {
        // GNOME's terminals take the command after `--`; their server keeps its own folder.
        "gnome-terminal" | "kgx" | "ptyxis" | "mate-terminal" | "tilix" => {
            if let Some(cwd) = cwd {
                out.push(format!("--working-directory={}", cwd.display()).into());
            }
            out.push("--".into());
        }
        "wezterm" => {
            out.push("start".into());
            if let Some(cwd) = cwd {
                out.push("--cwd".into());
                out.push(cwd.into());
            }
            out.push("--".into());
        }
        // kitty and foot take the command itself.
        "kitty" | "foot" => {}
        _ => out.push("-e".into()),
    }
    out.extend(command);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_variables_are_collected_with_their_removals() {
        let env = store_env(|command| {
            command.env("CODEX_HOME", "/stores/codex");
            command.env_remove("CLAUDE_CONFIG_DIR");
        });
        assert!(env.contains(&("CODEX_HOME".into(), Some("/stores/codex".into()))));
        assert!(env.contains(&("CLAUDE_CONFIG_DIR".into(), None)));
    }

    #[test]
    fn each_terminal_gets_the_command_its_own_way() {
        let args = ["--resume".to_string(), "id".to_string()];
        let words = |terminal: &str| {
            linux_terminal_args(terminal, "claude", &args, Some(Path::new("/w")))
                .into_iter()
                .map(|word| word.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            words("/usr/bin/gnome-terminal"),
            ["--working-directory=/w", "--", "claude", "--resume", "id"]
        );
        assert_eq!(
            words("x-terminal-emulator"),
            ["-e", "claude", "--resume", "id"]
        );
        assert_eq!(words("kitty"), ["claude", "--resume", "id"]);
        assert_eq!(
            words("wezterm"),
            ["start", "--cwd", "/w", "--", "claude", "--resume", "id"]
        );
    }

    #[test]
    fn nothing_to_run_is_refused() {
        assert!(launch(&[], None, &[]).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn terminal_clients_are_detached_from_all_three_streams() {
        let mut command = Command::new("sh");
        command.args([
            "-c",
            "test /proc/self/fd/0 -ef /dev/null && \
             test /proc/self/fd/1 -ef /dev/null && \
             test /proc/self/fd/2 -ef /dev/null",
        ]);
        assert!(detached_stdio(&mut command).status().unwrap().success());
    }

    #[cfg(windows)]
    #[test]
    fn console_payload_keeps_windows_paths_arguments_and_store_overrides() {
        let program = r"C:\Código CLI\harness.cmd";
        let args = vec![
            "--resume".to_string(),
            r#"the user's "session""#.to_string(),
        ];
        let cwd = Some(Path::new(r"D:\work folders\session"));
        let env = vec![
            (
                "CLAUDE_CONFIG_DIR".into(),
                Some(r"D:\sesión\.claude".into()),
            ),
            ("CODEX_HOME".into(), None),
        ];
        let launch = ConsoleLaunch::new(program, &args, cwd, &env);
        let restored = ConsoleLaunch::from_payload(&launch.payload().unwrap()).unwrap();
        assert_eq!(restored.program, launch.program);
        assert_eq!(restored.args, launch.args);
        assert_eq!(restored.cwd, launch.cwd);
        assert_eq!(restored.env, launch.env);
        assert_eq!(
            restored.ready_event_name().unwrap(),
            launch.ready_event_name().unwrap()
        );
    }
}
