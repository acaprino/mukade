//! The released `mukade` is built without the chat and the remote endpoints, and hands their
//! commands to `mukade-chat` beside it. This drives that build (`--no-default-features`) with a
//! stand-in for its neighbour: the arguments, the input and the exit code must pass through whole.
//! `mukade plugins …` and `mukade factory …` go to `mukade-plugin-cli` the same way, in every build.
#![cfg(all(unix, not(feature = "chat")))]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// Runs the `mukade` copied into `folder` with `input` on its standard input.
fn mukade(folder: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(folder.join("mukade"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the copied mukade starts");
    // A command that fails before it reads leaves the pipe closed: that is not this test's failure.
    let _ = child
        .stdin
        .take()
        .expect("piped")
        .write_all(input.as_bytes());
    child.wait_with_output().expect("mukade ends")
}

// One test, in order: a second thread starting a program while the stand-in is being written would
// make its first run fail with "text file busy".
#[test]
fn the_chat_and_the_remote_commands_are_run_by_the_program_beside_mukade() {
    let folder = std::env::temp_dir().join(format!("mukade-forward-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_mukade"), folder.join("mukade")).unwrap();

    // Alone, it says which program is missing and where it looked, and names what was asked.
    for (args, asked) in [
        (&["chat", "status"][..], "`mukade chat`"),
        (&["endpoints", "list"][..], "`mukade endpoints`"),
        (&["ask", "remote", "hello"][..], "`mukade ask remote`"),
        (&["models", "remote"][..], "`mukade models remote`"),
    ] {
        let alone = mukade(&folder, args, "");
        let said = String::from_utf8_lossy(&alone.stderr);
        assert_eq!(alone.status.code(), Some(1), "{args:?}: {said}");
        assert!(said.contains(asked), "{args:?}: {said}");
        assert!(
            said.contains(&folder.join("mukade-chat").display().to_string()),
            "{args:?}: {said}"
        );
    }

    let stand_in = folder.join("mukade-chat");
    std::fs::write(
        &stand_in,
        "#!/bin/sh\nfor arg in \"$@\"; do printf '[%s]' \"$arg\"; done\nprintf '|'\ncat\nexit 7\n",
    )
    .unwrap();
    std::fs::set_permissions(&stand_in, std::fs::Permissions::from_mode(0o755)).unwrap();

    for (args, handed) in [
        (
            &["chat", "send", "a room", "--json"][..],
            "[chat][send][a room][--json]",
        ),
        (&["endpoints", "list"][..], "[endpoints][list]"),
        (&["endpoints", "protocols"][..], "[endpoints][protocols]"),
        (
            &["ask", "remote", "-", "--endpoint", "x"][..],
            "[ask][remote][-][--endpoint][x]",
        ),
        (
            &[
                "ask",
                "remote",
                "--mcp",
                "server.json",
                "--vision",
                "--max-vision-bytes",
                "123",
                "-",
            ][..],
            "[ask][remote][--mcp][server.json][--vision][--max-vision-bytes][123][-]",
        ),
        (&["models", "remote"][..], "[models][remote]"),
        (
            &["models", "sync", "--previous"][..],
            "[models][sync][--previous]",
        ),
        (
            &["models", "inspect", "provider/model", "--offline"][..],
            "[models][inspect][provider/model][--offline]",
        ),
        (
            &["models", "search", "gemini", "--json"][..],
            "[models][search][gemini][--json]",
        ),
        (&["models", "status"][..], "[models][status]"),
    ] {
        let out = mukade(&folder, args, "what was piped in");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            format!("{handed}|what was piped in"),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            out.status.code(),
            Some(7),
            "{args:?}: its exit code is ours"
        );
    }

    // Plugins and the package factory are Mukade's, in every build: alone, mukade names `mukade-plugin-cli`.
    let alone = mukade(&folder, &["plugins", "list"], "");
    let said = String::from_utf8_lossy(&alone.stderr);
    assert_eq!(alone.status.code(), Some(1), "{said}");
    assert!(said.contains("`mukade plugins`"), "{said}");
    assert!(
        said.contains(&folder.join("mukade-plugin-cli").display().to_string()),
        "{said}"
    );
    // This stand-in also says what the factory is told to call itself (`MUKADE_FACTORY_CLI`).
    let plugins = folder.join("mukade-plugin-cli");
    std::fs::write(
        &plugins,
        "#!/bin/sh\nfor arg in \"$@\"; do printf '[%s]' \"$arg\"; done\nprintf '{%s}|' \"$MUKADE_FACTORY_CLI\"\ncat\nexit 7\n",
    )
    .unwrap();
    std::fs::set_permissions(&plugins, std::fs::Permissions::from_mode(0o755)).unwrap();
    for (args, handed) in [
        (&["plugins", "sync_now"][..], "[plugins][sync_now]{}"),
        (
            &["plugins", "apply", "--input", "-"][..],
            "[plugins][apply][--input][-]{}",
        ),
        (&["factory", "--help"][..], "[factory][--help]{1}"),
    ] {
        let out = mukade(&folder, args, "plan");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            format!("{handed}|plan")
        );
        assert_eq!(out.status.code(), Some(7), "{args:?}");
    }

    // What `mukade` runs itself stays its own: the stand-in is not asked.
    let own = mukade(&folder, &["--identity"], "");
    assert!(own.status.success());
    assert!(
        String::from_utf8_lossy(&own.stdout).contains("\"name\":\"mukade\""),
        "{}",
        String::from_utf8_lossy(&own.stdout)
    );

    let _ = std::fs::remove_dir_all(&folder);
}
