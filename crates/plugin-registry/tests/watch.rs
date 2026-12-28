use serde_json::json;
use std::fs;
#[test]
fn continuous_watcher_fingerprint_detects_local_harness_and_project_changes_and_ignores_locks() {
    use mukade_plugin_registry::watch;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("harness");
    let plugins = root.join("plugins");
    fs::create_dir_all(&plugins).unwrap();
    let config = root.join("opencode.json");
    fs::write(&config, r#"{"plugins":[]}"#).unwrap();
    let archive = temp.path().join("demo.mp");
    fs::write(&archive, b"v1").unwrap();

    let reg = json!({
        "targets": [
            {"id": "oc", "enabled": true, "root": root},
            {"id": "paused", "enabled": false, "root": temp.path().join("ignored")}
        ],
        "projects": [],
        "plugins": [
            {"id":"demo","source":archive},
            {"id":"remote","source":"owner/store#stored.mp","upstream_revision":"commit",
                "resolved_project":{"path":temp.path().join("stored.mp"),"digest":"archive-digest"}}
        ]
    });
    let fingerprint = || watch::Fingerprint::from_registry(&reg);
    let before = fingerprint();
    fs::write(root.join(".mukade-plugin-writer.lock"), b"").unwrap();
    fs::create_dir(plugins.join(".install-123")).unwrap();
    fs::write(temp.path().join("stored.mp"), b"remote checkout").unwrap();
    for session in [
        "state_5.sqlite",
        "state_5.sqlite-wal",
        "thread_history_1.sqlite-shm",
    ] {
        fs::write(root.join(session), b"new session activity").unwrap();
    }
    assert_eq!(
        fingerprint(),
        before,
        "ignore lock, staging, remote checkout and session databases"
    );

    // Adding a plugin file in a watched subdirectory changes the fingerprint.
    fs::write(plugins.join("rogue.json"), b"{}").unwrap();
    let after_plugin = fingerprint();
    assert_ne!(after_plugin.harnesses, before.harnesses);
    assert!(after_plugin.changed_projects(&before).is_empty());

    // Updating the tracked .mp file changes the fingerprint.
    fs::write(&archive, b"v2-longer").unwrap();
    let mut after_mp = fingerprint();
    assert_eq!(after_mp.changed_projects(&after_plugin), ["demo"]);
    assert_eq!(after_mp.harnesses, after_plugin.harnesses);
    assert!(after_mp.acknowledge(Some(&after_plugin), &json!([{"plugin_id":"demo"}])));
    assert_eq!(fingerprint().changed_projects(&after_mp), ["demo"]);
}

#[test]
fn claude_session_writes_do_not_trigger_plugin_sync() {
    use mukade_plugin_registry::watch::Fingerprint;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let plugins = root.join("plugins");
    fs::create_dir(&plugins).unwrap();
    let registry = json!({"targets":[{"harness":"claude-code","enabled":true,"root":root}]});
    let fingerprint = || Fingerprint::from_registry(&registry).harnesses;
    let before = fingerprint();
    for folder in ["projects", "backups", "cache"] {
        fs::create_dir(root.join(folder)).unwrap();
    }
    fs::write(root.join("history.jsonl"), b"new session activity").unwrap();
    fs::write(root.join("cache/model-catalog"), b"model metadata").unwrap();
    assert_eq!(fingerprint(), before);

    fs::write(plugins.join("installed_plugins.json"), b"{}").unwrap();
    let installed = fingerprint();
    assert_ne!(installed, before);
    fs::write(root.join("settings.json"), b"{}").unwrap();
    let configured = fingerprint();
    assert_ne!(configured, installed);

    let cached_skill = plugins.join("cache/mukade-demo/demo/1.0.0");
    fs::create_dir_all(&cached_skill).unwrap();
    fs::write(cached_skill.join("SKILL.md"), b"v1").unwrap();
    let cached = fingerprint();
    fs::write(cached_skill.join("SKILL.md"), b"v2-modified").unwrap();
    assert_ne!(
        fingerprint(),
        cached,
        "in-place edit under Claude plugins/cache must trigger sync"
    );
}

#[test]
fn codex_session_writes_do_not_trigger_plugin_sync() {
    use mukade_plugin_registry::watch::Fingerprint;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let plugins = root.join("plugins");
    let cached_version = plugins.join("cache/mukade-demo/demo/1.0.0");
    let skill_dir = root.join("skills/demo");
    fs::create_dir_all(&cached_version).unwrap();
    fs::create_dir_all(&skill_dir).unwrap();
    fs::create_dir_all(plugins.join("data/agent-plugins")).unwrap();
    fs::write(cached_version.join("SKILL.md"), b"v1").unwrap();
    fs::write(skill_dir.join("SKILL.md"), b"skill-v1").unwrap();
    fs::write(root.join("config.toml"), "model = \"test\"\n").unwrap();
    fs::write(root.join("AGENTS.md"), "# rules\n").unwrap();
    let registry = json!({"targets":[{"harness":"codex","enabled":true,"root":root}]});
    let fingerprint = || Fingerprint::from_registry(&registry).harnesses;
    let before = fingerprint();

    // Runtime/session writes and Codex remote staging/plugin data must not trigger sync.
    for folder in [
        "sessions",
        "archived_sessions",
        "thread-writer-locks",
        "app-server-daemon",
    ] {
        fs::create_dir(root.join(folder)).unwrap();
    }
    for file in [
        "history.jsonl",
        "session_index.jsonl",
        "models_cache.json",
        "auth.json",
        "slash_command_usage.json",
    ] {
        fs::write(root.join(file), b"runtime activity").unwrap();
    }
    fs::create_dir_all(plugins.join(".remote-plugin-install-staging")).unwrap();
    fs::write(
        plugins.join(".remote-plugin-install-staging/pending.json"),
        b"{}",
    )
    .unwrap();
    fs::write(plugins.join("data/agent-plugins/state.json"), b"chat state").unwrap();
    assert_eq!(fingerprint(), before);

    // Nested plugin cache edits, skill edits, config.toml, and AGENTS.md must trigger sync.
    fs::write(cached_version.join("SKILL.md"), b"v2-changed").unwrap();
    let after_cache = fingerprint();
    assert_ne!(
        after_cache, before,
        "nested plugins/cache change must trigger sync"
    );

    fs::write(skill_dir.join("SKILL.md"), b"skill-v2-changed").unwrap();
    let after_skill = fingerprint();
    assert_ne!(
        after_skill, after_cache,
        "nested skills change must trigger sync"
    );

    fs::write(
        root.join("config.toml"),
        "model = \"test\"\n[plugins.\"demo@mukade-demo\"]\nenabled = true\n",
    )
    .unwrap();
    let after_config = fingerprint();
    assert_ne!(after_config, after_skill);

    fs::write(root.join("AGENTS.md"), "# updated rules\n").unwrap();
    assert_ne!(
        fingerprint(),
        after_config,
        "Codex AGENTS.md edit must trigger sync"
    );
}

#[test]
fn sessions_are_not_plugin_changes_but_the_installed_configuration_is() {
    use mukade_plugin_registry::watch;
    for (harness, session, config) in [
        ("pi", "sessions/repo/session.jsonl", "settings.json"),
        (
            "deepseek",
            "sessions/id/session.v1.jsonl.zstd",
            "profiles/tui/package.json",
        ),
        ("hermes", "state.db", "config.yaml"),
    ] {
        let home = tempfile::tempdir().unwrap();
        let reg = json!({"targets":[{"harness":harness,"enabled":true,"root":home.path()}]});
        let read = || watch::Fingerprint::from_registry(&reg);
        let before = read();
        let session = home.path().join(session);
        fs::create_dir_all(session.parent().unwrap()).unwrap();
        fs::write(&session, "one").unwrap();
        assert_eq!(before, read(), "{harness} create");
        fs::write(&session, "two messages").unwrap();
        assert_eq!(before, read(), "{harness} append");
        let config = home.path().join(config);
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(config, "{}").unwrap();
        assert_ne!(before, read(), "{harness} configuration");
    }
}
