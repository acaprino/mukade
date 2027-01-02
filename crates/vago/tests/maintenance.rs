//! Exercise the real CLI and launcher against an isolated npm and profile.
//! No calls to real registries, package managers or account data.
#![cfg(unix)]
use serde_json::Value;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

struct Host(tempfile::TempDir);
fn script(path: &Path, text: &str) {
    fs::write(path, format!("#!/bin/sh\nset -eu\n{text}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}
impl Host {
    fn new() -> Self {
        let host = Self(tempfile::tempdir().unwrap());
        for sub in ["bin", "home/.codex", "data", "work"] {
            fs::create_dir_all(host.path(sub)).unwrap();
        }
        script(
            &host.path("bin/npm"),
            r#"
if [ "$1" = prefix ]; then echo "$PREFIX"; exit 0; fi
if [ "$2" = "--global" ]; then
  root="$4/lib"
  if [ "$1" = uninstall ]; then
    if [ -f "$PREFIX/skip-removal" ]; then exit 0; fi
    unlink "$PREFIX/bin/codex"
    unlink "$root/node_modules/@openai/codex/bin/codex.js"
    unlink "$root/node_modules/@openai/codex/package.json"
    rmdir "$root/node_modules/@openai/codex/bin" "$root/node_modules/@openai/codex"
    exit 0
  fi
else root="$3"; fi
for last in "$@"; do :; done
version="$(printf %s "$last" | cut -d@ -f3)"
if [ "$version" = "latest" ]; then version=1.0.0; fi
pkg="$root/node_modules/@openai/codex"
mkdir -p "$pkg/bin"
printf '{"name":"@openai/codex","version":"%s","bin":{"codex":"bin/codex.js"}}' "$version" > "$pkg/package.json"
printf '#!/bin/sh\necho "codex-cli %s"\n' "$version" > "$pkg/bin/codex.js"
if [ "$version" = "9.0.0" ]; then echo 'exit 1' >> "$pkg/bin/codex.js"; fi
chmod +x "$pkg/bin/codex.js"
if [ "$2" = "--global" ]; then ln -sf "$pkg/bin/codex.js" "$PREFIX/bin/codex"; fi
"#,
        );
        script(&host.path("bin/node"), "exec /bin/sh \"$@\"");
        host
    }
    fn path(&self, s: &str) -> PathBuf {
        self.0.path().join(s)
    }
    fn cmd(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_vago"));
        c.env_clear()
            .env("HOME", self.path("home"))
            .env("VAGO_USE_SYSTEM_NODE", "1")
            .env("PREFIX", self.0.path())
            .env("VAGO_PORTABLES_FILE", self.path("data/portables.json"))
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.path("bin").display()),
            )
            .current_dir(self.path("work"));
        c
    }
    fn ok(&self, args: &[&str]) -> Value {
        let out = self.cmd().args(args).arg("--json").output().unwrap();
        assert!(
            out.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }
    fn refused(&self, args: &[&str]) -> String {
        let out = self.cmd().args(args).arg("--json").output().unwrap();
        assert!(!out.status.success(), "{args:?} unexpectedly accepted");
        String::from_utf8(out.stderr).unwrap()
    }
    fn preview(&self, args: &[&str]) -> Value {
        self.ok(&[args, &["--dry-run"]].concat())
    }
    fn apply(&self, args: &[&str]) -> Value {
        let preview = self.preview(args);
        let id = preview["id"].as_str().unwrap();
        let result = self.ok(&[args, &["--confirm", id]].concat());
        assert_eq!(result["applied"], true);
        result
    }
    fn config(&self) -> PathBuf {
        let file = self.path("home/.codex/config.toml");
        fs::write(&file, "test").unwrap();
        file
    }
}

#[test]
fn reset_requires_the_exact_review_and_preserves_programs() {
    let h = Host::new();
    let config = h.config();
    let program = h.path("home/.codex/packages/standalone");
    fs::create_dir_all(&program).unwrap();
    fs::write(program.join("binary"), "keep").unwrap();
    let preview = h.preview(&["reset", "codex"]);
    assert!(config.is_file());
    h.refused(&["reset", "codex", "--yes"]);
    fs::write(&config, "changed").unwrap();
    assert!(
        h.refused(&[
            "reset",
            "codex",
            "--confirm",
            preview["id"].as_str().unwrap()
        ])
        .contains("changed")
    );
    h.apply(&["reset", "codex"]);
    assert!(!config.exists());
    assert!(program.join("binary").is_file());
    let history = h.ok(&["history"]);
    assert_eq!(history["entries"][0]["state"], "completed");
}

#[test]
fn clean_only_touches_verified_data_and_rejects_links() {
    let h = Host::new();
    let file = h.config();
    let log = h.path("home/.codex/log");
    std::os::unix::fs::symlink(h.path("work"), &log).unwrap();
    h.refused(&["clean", "codex", "--dry-run"]);
    fs::remove_file(&log).unwrap();
    fs::create_dir(&log).unwrap();
    fs::write(log.join("today"), "test").unwrap();
    h.apply(&["clean", "codex"]);
    assert!(file.exists() && !log.exists());
}

#[test]
fn empty_user_root_and_occupied_home_are_rejected() {
    let h = Host::new();
    h.refused(&["reset", "codex", "--dry-run"]);
    fs::write(h.path("home/config.toml"), "").unwrap();
    assert!(
        !h.cmd()
            .env("CODEX_HOME", h.path("home"))
            .args(["reset", "codex", "--dry-run"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let file = h.config();
    let _hold = fs::File::open(file).unwrap();
    h.refused(&["reset", "codex", "--dry-run"]);
}

#[test]
fn system_npm_install_update_repair_reset_and_uninstall() {
    let h = Host::new();
    let config = h.config();
    h.apply(&["install", "codex", "--method", "npm"]);
    h.apply(&["update", "codex", "--to-version", "2.0.0"]);
    h.refused(&["update", "codex", "--to-version", "1.0.0", "--yes"]);
    h.apply(&["repair", "codex"]);
    assert!(config.exists());
    h.apply(&["reset", "codex"]);
    assert!(!config.exists());
    h.config();
    fs::write(h.path("skip-removal"), "").unwrap();
    let preview = h.preview(&["uninstall", "codex"]);
    assert!(
        h.refused(&[
            "uninstall",
            "codex",
            "--confirm",
            preview["id"].as_str().unwrap()
        ])
        .contains("still present")
    );
    fs::remove_file(h.path("skip-removal")).unwrap();
    h.apply(&["uninstall", "codex"]);
    assert!(config.exists() && !h.path("bin/codex").exists());
}

#[test]
fn a_system_program_in_use_with_another_profile_is_not_replaced() {
    let h = Host::new();
    h.config();
    h.apply(&["install", "codex", "--method", "npm"]);
    let waiting = h.path("lib/node_modules/@openai/codex/bin/wait");
    fs::write(&waiting, "read -r line").unwrap();
    let mut running = Command::new("/bin/sh")
        .arg(&waiting)
        .env("CODEX_HOME", h.path("another profile"))
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    for action in ["update", "repair", "uninstall"] {
        let said = h.refused(&[action, "codex", "--dry-run"]);
        assert!(said.contains(&running.id().to_string()), "{action}: {said}");
    }
    // It does not hold the selected profile.
    h.preview(&["reset", "codex"]);
    drop(running.stdin.take());
    running.wait().unwrap();
    h.preview(&["uninstall", "codex"]);
}

#[test]
fn portable_launcher_updates_rolls_back_and_rejects_a_broken_build() {
    let h = Host::new();
    let system = h.config();
    let dir = h.path("portable with spaces");
    let folder = dir.to_str().unwrap();
    h.apply(&[
        "install",
        "codex",
        "--portable",
        folder,
        "--to-version",
        "1.0.0",
    ]);
    let version = || {
        let out = Command::new(dir.join("codex"))
            .arg("--version")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    assert!(version().contains("1.0.0"));
    h.apply(&["update", folder, "--to-version", "2.0.0"]);
    assert!(version().contains("2.0.0"));
    h.apply(&["repair", folder]);
    h.apply(&["rollback", folder]);
    assert!(version().contains("1.0.0"));
    h.refused(&["update", folder, "--to-version", "9.0.0", "--yes"]);
    assert!(version().contains("1.0.0"));
    h.apply(&["clean", folder]);
    h.apply(&["reset", folder]);
    h.apply(&["uninstall", folder]);
    assert!(!dir.exists() && system.exists());
}

#[test]
fn recover_each_interruption_in_a_reset_without_losing_the_program() {
    for step in 0..=5 {
        let h = Host::new();
        let config = h.config();
        let home = config.parent().unwrap();
        let nonce = "c".repeat(64);
        let fresh = home.with_file_name(format!(".vago-new-{nonce}"));
        let old = home.with_file_name(format!(".vago-deleting-{nonce}"));
        let file = h.path("data/locks/codex.lock");
        let binary = "packages/standalone";
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::create_dir_all(home.join(binary)).unwrap();
        fs::write(home.join(binary).join("binary"), "keep").unwrap();
        fs::write(&file,serde_json::json!({"pid":9999999,"operation":"reset","home":home,"keep":[binary],"extra":[],"nonce":nonce}).to_string()).unwrap();
        if step >= 1 {
            fs::create_dir(&fresh).unwrap();
        }
        if step >= 2 {
            fs::rename(home, &old).unwrap();
        }
        if step >= 3 {
            fs::create_dir(fresh.join("packages")).unwrap();
            fs::rename(old.join(binary), fresh.join(binary)).unwrap();
        }
        if step >= 4 {
            fs::rename(&fresh, home).unwrap();
        }
        if step >= 5 {
            fs::remove_dir_all(&old).unwrap();
        }
        h.apply(&["recover", "codex"]);
        assert_eq!(config.is_file(), step < 4);
        assert!(home.join(binary).join("binary").is_file());
        assert!(!old.exists() && !fresh.exists() && !file.exists());
        h.refused(&["recover", "codex", "--dry-run"]);
    }
}

#[test]
fn reset_refuses_indirect_conflicting_and_unreadable_homes() {
    let h = Host::new();
    let config = h.config();
    let link = h.path("link");
    std::os::unix::fs::symlink(config.parent().unwrap(), &link).unwrap();
    let reset = |c: &mut Command| {
        assert!(
            !c.args(["reset", "codex", "--dry-run"])
                .output()
                .unwrap()
                .status
                .success()
        )
    };
    reset(h.cmd().env("CODEX_HOME", link));
    let login = h.path("bin/login");
    script(&login, "echo CODEX_HOME=/another/profile");
    reset(
        h.cmd()
            .env("CODEX_HOME", config.parent().unwrap())
            .env("SHELL", &login),
    );
    script(&login, "exit 1");
    reset(h.cmd().env("SHELL", &login));
    assert!(config.is_file());
}

#[test]
fn reset_and_uninstall_of_a_standalone_codex_are_separate() {
    let h = Host::new();
    let config = h.config();
    let program = h.path("home/.codex/packages/standalone/releases/1-target");
    let bin = h.path("home/.local/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(program.join("bin")).unwrap();
    fs::write(program.join("codex-package.json"), "{}").unwrap();
    script(
        &program.join("bin/codex"),
        "echo codex-cli 1.0.0\ntouch \"$CODEX_HOME/changed-by-probe\"",
    );
    std::os::unix::fs::symlink(program.join("bin/codex"), bin.join("codex")).unwrap();
    h.apply(&["reset", "codex"]);
    assert!(!config.exists() && program.is_dir());
    h.config();
    h.apply(&["uninstall", "codex"]);
    assert!(config.exists() && !program.exists() && !bin.join("codex").is_symlink());
}

#[test]
fn native_claude_reset_keeps_local_code_and_removes_the_previewed_sidecar() {
    let h = Host::new();
    let home = h.path("home/.claude");
    fs::create_dir_all(home.join("local")).unwrap();
    fs::write(home.join("settings.json"), "{}").unwrap();
    fs::write(h.path("home/.claude.json"), "{}").unwrap();
    let result = h.apply(&["reset", "claude_code"]);
    assert_eq!(
        result["plan"]["remove"][0],
        h.path("home/.claude.json").to_str().unwrap()
    );
    assert!(home.join("local").is_dir() && !home.join("settings.json").exists());
    assert!(!h.path("home/.claude.json").exists());
}

#[test]
fn refuses_a_non_global_npm_program_and_untrusted_arguments() {
    let h = Host::new();
    let dir = h.path("work/node_modules/@openai/codex");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("package.json"),
        r#"{"bin":"cli.js","name":"@openai/codex","version":"1.0.0"}"#,
    )
    .unwrap();
    script(&dir.join("cli.js"), "echo codex-cli 1.0.0");
    std::os::unix::fs::symlink(dir.join("cli.js"), h.path("bin/codex")).unwrap();
    h.refused(&["uninstall", "codex", "--dry-run"]);
    h.refused(&["update", "codex", "--to-version", "../other", "--dry-run"]);
    h.refused(&["recover", "../other", "--dry-run"]);
    h.refused(&["reset", "codex", "--portable", "/other", "--dry-run"]);
    h.refused(&[
        "install",
        "codex",
        "--portable",
        h.path("home").to_str().unwrap(),
        "--dry-run",
    ]);
    assert!(dir.join("cli.js").is_file());
}

fn populate(h: &Host, entries: &[&str]) {
    for entry in entries {
        let path = h.path(entry);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "{}").unwrap();
    }
}

#[test]
fn opencode_clean_and_reset_respect_xdg_boundaries() {
    let h = Host::new();
    let files = [
        "home/.local/share/opencode/opencode.db",
        "home/.config/opencode/opencode.json",
        "home/.local/state/opencode/log",
        "home/.cache/opencode/index",
        "home/.config/another/profile",
        "home/.cache/another/data",
    ];
    populate(&h, &files);
    h.apply(&["clean", "opencode"]);
    for (i, path) in files.iter().enumerate() {
        assert_eq!(h.path(path).is_file(), i != 3, "{path}");
    }
    populate(&h, &files);
    h.apply(&["reset", "opencode"]);
    for (i, path) in files.iter().enumerate() {
        assert_eq!(h.path(path).is_file(), i >= 4, "{path}");
    }
}

#[test]
fn clean_keeps_plans_receipts_partial_downloads_and_offline_extensions() {
    let h = Host::new();
    let keep = [
        "home/.claude/settings.json",
        "home/.claude/plans/notes",
        "home/.hermes/config.yaml",
        "home/.hermes/cache/partials/ongoing",
        "home/.hermes/logs/update_receipts/last",
        "home/.pi/agent/settings.json",
        "home/.pi/agent/tmp/extensions/addon",
    ];
    let remove = [
        "home/.claude/debug/old",
        "home/.hermes/logs/old",
        "home/.hermes/cache/old",
        "home/.pi/agent/install/staging/old",
    ];
    populate(&h, &keep);
    populate(&h, &remove);
    h.apply(&["clean", "claude_code"]);
    h.apply(&["clean", "hermes"]);
    let pi = |args: &[&str]| {
        let r = h
            .cmd()
            .env("PI_OFFLINE", "1")
            .args(["clean", "pi", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        serde_json::from_slice::<Value>(&r.stdout).unwrap()
    };
    pi(&["--confirm", pi(&["--dry-run"])["id"].as_str().unwrap()]);
    for file in keep {
        assert!(h.path(file).is_file(), "{file}");
    }
    for file in remove {
        assert!(!h.path(file).exists(), "{file}");
    }
    h.refused(&["clean", "claude_code", "--deep", "--yes"]);
    h.apply(&["clean", "claude_code", "--deep"]);
    assert!(!h.path("home/.claude/plans/notes").exists());
    assert!(h.path("home/.claude/settings.json").is_file());
}

#[test]
fn moved_portable_runs_before_rescan_and_refuses_deleting_unrelated_files() {
    let h = Host::new();
    let original = h.path("original");
    let moved = h.path("new location");
    let target = moved.to_str().unwrap();
    h.apply(&["install", "codex", "--portable", original.to_str().unwrap()]);
    fs::rename(&original, &moved).unwrap();
    let registry = h.path("data/portables.json");
    let before = fs::read(&registry).unwrap();
    let result = Command::new(moved.join("codex"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(before, fs::read(registry).unwrap());
    h.ok(&["scan", target]);
    h.apply(&["repair", target]);
    fs::write(moved.join("notes"), "leave alone").unwrap();
    assert!(
        h.refused(&["uninstall", target, "--dry-run"])
            .contains("Unexpected entry")
    );
    assert!(moved.join("notes").is_file());
}

#[test]
fn launches_started_together_after_a_move_all_run() {
    let h = Host::new();
    let first = h.path("first");
    let second = h.path("second");
    h.apply(&["install", "codex", "--portable", first.to_str().unwrap()]);
    fs::rename(&first, &second).unwrap();
    let launches: Vec<_> = (0..4)
        .map(|_| {
            Command::new(second.join("codex"))
                .arg("--version")
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    for launch in launches {
        let output = launch.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn shared_user_folders_cannot_be_treated_as_a_profile() {
    let h = Host::new();
    populate(&h, &["home/Documents/config.toml", "home/Documents/notes"]);
    let result = h
        .cmd()
        .env("CODEX_HOME", h.path("home/Documents"))
        .args(["reset", "codex", "--dry-run"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(h.path("home/Documents/notes").is_file());
}

#[test]
fn an_active_plugin_write_prevents_reset_until_the_lock_is_released() {
    let h = Host::new();
    let config = h.config();
    let lock = fs::File::create(h.path("data/maintenance.lock")).unwrap();
    lock.lock_shared().unwrap();
    let plan = h.preview(&["reset", "codex"]);
    let args = ["reset", "codex", "--confirm", plan["id"].as_str().unwrap()];
    assert!(h.refused(&args).contains("in progress"));
    assert!(config.is_file());
    drop(lock);
    h.ok(&args);
    assert!(!config.exists());
}

#[test]
fn reset_refuses_an_unrelated_custom_profile_and_nested_portable() {
    let h = Host::new();
    populate(&h, &["home/.cargo/config.toml", "home/.cargo/precious"]);
    let result = h
        .cmd()
        .env("CODEX_HOME", h.path("home/.cargo"))
        .args(["reset", "codex", "--dry-run"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(h.path("home/.cargo/precious").is_file());
    populate(
        &h,
        &[
            "home/.claude/settings.json",
            "home/.claude/child/vago-portable.json",
        ],
    );
    assert!(
        h.refused(&["reset", "claude_code", "--dry-run"])
            .contains("Nested portable")
    );
}

#[test]
fn clean_and_uninstall_refuse_overlapping_homes() {
    let h = Host::new();
    populate(
        &h,
        &[
            "home/.local/share/opencode/opencode.db",
            "home/.cache/opencode/other/sessions/data",
        ],
    );
    let result = h
        .cmd()
        .env("CODEX_HOME", h.path("home/.cache/opencode/other"))
        .args(["clean", "opencode", "--dry-run"])
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("overlaps"),
        "{result:?}"
    );
    let root = h.path("home/.local/share/claude");
    populate(
        &h,
        &[
            "home/.local/share/claude/versions/1.2.3",
            "home/.local/share/claude/settings.json",
        ],
    );
    script(&root.join("versions/1.2.3"), "echo 1.2.3");
    fs::create_dir_all(h.path("home/.local/bin")).unwrap();
    std::os::unix::fs::symlink(
        root.join("versions/1.2.3"),
        h.path("home/.local/bin/claude"),
    )
    .unwrap();
    let result = h
        .cmd()
        .env("CLAUDE_CONFIG_DIR", &root)
        .args(["uninstall", "claude_code", "--dry-run"])
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("overlaps"),
        "{result:?}"
    );
    assert!(root.join("settings.json").is_file());
}

#[test]
fn stale_installer_and_failed_staging_do_not_change_live_profile() {
    let h = Host::new();
    let preview = h.preview(&["install", "codex", "--method", "npm"]);
    let npm = h.path("bin/npm");
    let changed = fs::read_to_string(&npm).unwrap().replace(
        "echo 'exit 1'",
        r#"echo 'echo corrupted > "$CODEX_HOME/config.toml"; exit 1'"#,
    );
    fs::write(npm, changed).unwrap();
    assert!(
        h.refused(&[
            "install",
            "codex",
            "--method",
            "npm",
            "--confirm",
            preview["id"].as_str().unwrap()
        ])
        .contains("changed")
    );
    let folder = h.path("portable");
    let target = folder.to_str().unwrap();
    h.apply(&["install", "codex", "--portable", target]);
    let config = folder.join("home/.codex/config.toml");
    let before = fs::read(&config).unwrap();
    h.refused(&["update", target, "--to-version", "9.0.0", "--yes"]);
    assert_eq!(before, fs::read(config).unwrap());
}

#[test]
fn portable_move_rebases_internal_paths_and_preserves_outside_projects() {
    let h = Host::new();
    let first = h.path("a (È) 日本語");
    let second = h.path("new location");
    h.apply(&["install", "codex", "--portable", first.to_str().unwrap()]);
    let home = first.join("home/.codex");
    let external = h.path("a (È) 日本語-extra/project");
    let internal = home.join("sessions/one.jsonl");
    let config = format!(
        "# preserve\n[marketplaces.test]\nsource = '{}'\n[projects.'{}']\ntrust_level = 'trusted'\n",
        first.join("home/local").display(),
        external.display()
    );
    fs::write(home.join("config.toml"), config).unwrap();
    let db = rusqlite::Connection::open(home.join("state_5.sqlite")).unwrap();
    db.execute_batch("CREATE TABLE threads(rollout_path TEXT,cwd TEXT);")
        .unwrap();
    db.execute(
        "INSERT INTO threads VALUES(?1,?2)",
        [internal.to_str().unwrap(), external.to_str().unwrap()],
    )
    .unwrap();
    drop(db);
    fs::rename(&first, &second).unwrap();
    let output = Command::new(second.join("codex"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!first.exists());
    let moved = second.join("home/.codex");
    let text = fs::read_to_string(moved.join("config.toml")).unwrap();
    assert!(
        text.contains("# preserve")
            && text.contains(second.join("home/local").to_str().unwrap())
            && text.contains(external.to_str().unwrap())
    );
    let db = rusqlite::Connection::open(moved.join("state_5.sqlite")).unwrap();
    let paths: (String, String) = db
        .query_row("SELECT * FROM threads", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap();
    assert_eq!(paths.0, moved.join("sessions/one.jsonl").to_str().unwrap());
    assert_eq!(paths.1, external.to_str().unwrap());
    drop(db);
    h.ok(&["scan", second.to_str().unwrap()]);
    h.apply(&["install", "codex", "--portable", first.to_str().unwrap()]);
    h.apply(&["repair", second.to_str().unwrap()]);
}

#[test]
fn portable_on_path_is_never_a_system_copy_and_recovery_initializes_it() {
    let h = Host::new();
    let root = h.path("box");
    let target = root.to_str().unwrap();
    h.apply(&["install", "codex", "--portable", target]);
    let result = h
        .cmd()
        .env("PATH", format!("{target}:/usr/bin:/bin"))
        .args(["list", "codex", "--json"])
        .output()
        .unwrap();
    let list: Value = serde_json::from_slice(&result.stdout).unwrap();
    let copies = list["installations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| !r["executable"].is_null())
        .collect::<Vec<_>>();
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0]["kind"], "portable");
    let home = root.join("home/.codex");
    let nonce = "f".repeat(64);
    let old = home.with_file_name(format!(".vago-deleting-{nonce}"));
    fs::rename(&home, &old).unwrap();
    fs::create_dir(&home).unwrap();
    fs::create_dir_all(h.path("data/locks")).unwrap();
    fs::write(h.path("data/locks/codex.lock"),serde_json::json!({"pid":9999999,"operation":"reset","home":home,"keep":[],"folder":root,"nonce":nonce}).to_string()).unwrap();
    assert!(h.ok(&["describe", target])["installation"]["interrupted_operation"].is_string());
    h.refused(&["run", target, "--dry-run"]);
    h.apply(&["recover", "codex"]);
    assert!(home.join("config.toml").is_file() && !old.exists());
}

#[test]
fn listing_an_interrupted_reset_does_not_recreate_the_home() {
    let h = Host::new();
    let home = h.path("home/.local/share/opencode");
    fs::create_dir_all(h.path("data/locks")).unwrap();
    let nonce = "d".repeat(64);
    fs::write(
        h.path("data/locks/opencode.lock"),
        serde_json::json!({"pid":9999999,"operation":"reset","home":home,"keep":[],"nonce":nonce})
            .to_string(),
    )
    .unwrap();
    script(
        &h.path("bin/opencode"),
        r#"mkdir -p "$HOME/.local/share/opencode"; echo 2.5.1"#,
    );
    let list = h.ok(&["list", "opencode"]);
    assert!(list["installations"][0]["interrupted_operation"].is_string());
    assert!(!home.exists());
}

#[test]
fn service_stop_cannot_expand_a_confirmed_removal() {
    let h = Host::new();
    populate(
        &h,
        &[
            "home/.local/share/opencode/opencode.db",
            "home/.local/share/opencode/log/old",
            "home/.local/state/opencode/service.json",
        ],
    );
    fs::write(
        h.path("home/.local/state/opencode/service.json"),
        serde_json::json!({"pid":std::process::id()}).to_string(),
    )
    .unwrap();
    script(
        &h.path("bin/opencode"),
        r#"
if [ "$1" = service ]; then
 mv "$HOME/.local/state/opencode/service.json" "$HOME/stopped"
 echo new > "$HOME/.local/share/opencode/log/new"
fi
echo 2.5.1"#,
    );
    let args = ["clean", "opencode"];
    let preview = h.preview(&args);
    let err = h.refused(&[
        "clean",
        "opencode",
        "--confirm",
        preview["id"].as_str().unwrap(),
    ]);
    assert!(err.contains("changed"), "{err}");
    assert!(h.path("home/.local/share/opencode/log/new").exists());
    assert!(h.path("home/.local/share/opencode/log/old").exists());
}

#[test]
fn a_broken_standalone_can_be_repaired_without_resetting_its_data() {
    let h = Host::new();
    h.config();
    let release = h.path("home/.codex/packages/standalone/releases/0.172.0-target");
    let bin = h.path("home/.local/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(release.join("bin")).unwrap();
    fs::write(
        release.join("codex-package.json"),
        r#"{"version":"0.172.0"}"#,
    )
    .unwrap();
    script(&release.join("bin/codex"), "exit 1");
    std::os::unix::fs::symlink(release.join("bin/codex"), bin.join("codex")).unwrap();
    assert_eq!(
        h.preview(&["repair", "codex"])["plan"]["requested_version"],
        "0.172.0"
    );
    assert_eq!(
        h.preview(&["update", "codex", "--to-version", "0.178.0"])["plan"]["requested_version"],
        "0.178.0"
    );
    let reset = h.preview(&["reset", "codex"]);
    assert!(
        h.refused(&["reset", "codex", "--confirm", reset["id"].as_str().unwrap()])
            .contains("version check")
    );
    assert!(h.path("home/.codex/config.toml").is_file());
    assert!(!h.path("data/locks/codex.lock").exists());
}

#[test]
fn script_opencode_removes_only_the_program() {
    let h = Host::new();
    let path = h.path("home/.opencode/bin/opencode");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    script(&path, "exit 1");
    populate(
        &h,
        &[
            "home/.cache/opencode/keep",
            "home/.local/share/opencode/keep",
            "home/.config/opencode/keep",
        ],
    );
    h.apply(&["uninstall", "opencode"]);
    assert!(!path.exists());
    for name in [".cache", ".local/share", ".config"] {
        assert!(h.path(&format!("home/{name}/opencode/keep")).exists());
    }
}

#[test]
fn old_launcher_move_keeps_repair_visible_and_retires_the_missing_location() {
    let h = Host::new();
    let a = h.path("First");
    let b = h.path("Second");
    h.apply(&["install", "codex", "--portable", a.to_str().unwrap()]);
    let old = a.join("home/cache");
    fs::write(
        a.join("home/.codex/config.toml"),
        format!("log_dir = '{}'\n", old.display()),
    )
    .unwrap();
    fs::rename(&a, &b).unwrap();
    let path = b.join("vago-portable.json");
    let mut marker: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    // What the 0.1.8 launcher did before the first scan.
    marker["last_location"] = serde_json::json!(b);
    fs::write(&path, marker.to_string()).unwrap();
    let folder = b.to_str().unwrap();
    let scanned = h.ok(&["scan", folder]);
    assert_eq!(scanned["found"][0]["moved"], true, "{scanned}");
    let list = h.ok(&["list", "codex"]);
    let copies: Vec<_> = list["installations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "portable")
        .collect();
    assert_eq!(copies.len(), 1, "{list}");
    assert_eq!(copies[0]["folder"], folder);
    let desc = h.ok(&["describe", folder]);
    assert!(desc["moved_recovery"].as_str().unwrap().contains("Repair"));
    h.apply(&["repair", folder]);
    let fixed = fs::read_to_string(b.join("home/.codex/config.toml")).unwrap();
    assert!(fixed.contains(b.join("home/cache").to_str().unwrap()));
    assert_eq!(h.ok(&["scan", folder])["found"][0]["moved"], false);
}

#[test]
fn hermes_uninstall_confirms_only_the_reviewed_keep_data_plan() {
    let h = Host::new();
    let home = h.path("home/.hermes");
    let launcher = h.path("home/.local/bin/hermes");
    let calls = home.join("uninstall.calls");
    fs::create_dir_all(home.join("hermes-agent/.git")).unwrap();
    fs::create_dir_all(launcher.parent().unwrap()).unwrap();
    let saved = [
        "config.yaml",
        ".env",
        "state.db",
        "sessions/qa.json",
        "logs/qa.log",
        "cron/jobs.json",
        "profiles/second/state.db",
    ];
    for name in saved {
        let path = home.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, name).unwrap();
    }
    // Like Hermes without a terminal, a cancelled prompt can exit successfully.
    // Only the exact keep-data command is allowed to remove this fake launcher.
    script(
        &launcher,
        r#"
[ "$1" = uninstall ] || exit 91
printf '%s\n' "$*" >> "$HERMES_HOME/uninstall.calls"
if [ "$#" = 1 ]; then
  echo 'Select option [1/2/3]: Cancelled.'
  exit 0
fi
[ "$#" = 2 ] && [ "$2" = --yes ] || exit 92
[ "$0" = "$HOME/.local/bin/hermes" ] && [ "$HERMES_HOME" = "$HOME/.hermes" ] || exit 93
unlink "$0"
"#,
    );
    let args = ["uninstall", "hermes"];
    let preview = h.preview(&args);
    assert_eq!(preview["plan"]["explicit"], true);
    assert_eq!(preview["plan"]["method"], "script");
    h.refused(&["uninstall", "hermes", "--yes"]);
    h.refused(&["uninstall", "hermes", "--confirm", "obsolete"]);
    assert!(!calls.exists() && launcher.is_file());
    h.ok(&[
        "uninstall",
        "hermes",
        "--confirm",
        preview["id"].as_str().unwrap(),
    ]);
    assert_eq!(fs::read_to_string(calls).unwrap(), "uninstall --yes\n");
    assert!(!launcher.exists());
    assert_eq!(h.ok(&["history"])["entries"][0]["state"], "completed");
    for name in saved {
        assert_eq!(fs::read_to_string(home.join(name)).unwrap(), name);
    }
}

#[test]
fn launch_sets_only_the_child_folder_and_the_selected_native_arguments() {
    let h = Host::new();
    script(
        &h.path("bin/codex"),
        r#"printf '%s\n' "$PWD" "$CODEX_HOME" "$@""#,
    );
    let folder = h.path("project & $(echo unexpected)");
    fs::create_dir(&folder).unwrap();
    let cwd = folder.to_str().unwrap();
    let args = [
        "run",
        "--cwd",
        cwd,
        "--flag",
        "no-alt-screen",
        "--flag",
        "read-only",
    ];
    let preview = h.preview(&[args.as_slice(), &["codex"]].concat());
    assert_eq!(
        preview["plan"]["steps"][0],
        format!("Working folder: {cwd}")
    );
    assert!(
        preview["plan"]["steps"][1]
            .as_str()
            .unwrap()
            .ends_with("codex --sandbox read-only --no-alt-screen")
    );
    let out = h.cmd().args(args).args(["--", "codex"]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!(
            "{cwd}\n{}\n--sandbox\nread-only\n--no-alt-screen\n",
            h.path("home/.codex").display()
        )
    );
    h.refused(&["run", "codex", "--cwd", "relative"]);
    h.refused(&[
        "run",
        "codex",
        "--cwd",
        h.path("bin/codex").to_str().unwrap(),
    ]);
    h.refused(&["run", "codex", "--cwd", h.path("gone").to_str().unwrap()]);
    h.refused(&["run", "codex", "--flag", "dangerously-skip-permissions"]);
    h.refused(&["run", "codex", "--flag", "yolo", "--flag", "read-only"]);
    h.refused(&["run", "codex", "--flag", "--yes"]);
    h.refused(&["reset", "codex", "--flag", "yolo", "--dry-run"]);
}

#[test]
fn a_launch_that_does_not_wait_leaves_the_harness_running() {
    let h = Host::new();
    let ended = h.path("ended");
    script(
        &h.path("bin/codex"),
        r#"for _ in $(seq 200); do [ -e "$PREFIX/go" ] && break; sleep 0.05; done; touch "$PREFIX/ended""#,
    );
    let status = h
        .cmd()
        .args(["run", "--no-wait", "codex"])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(!ended.exists(), "vago waited for the harness");
    fs::write(h.path("go"), "").unwrap();
    assert!((0..200).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        ended.exists()
    }));
}
