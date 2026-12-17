use mukade_plugin_factory::jobs;
use serde_json::json;
use std::fs;
use std::path::Path;
#[test]
fn a_batch_launcher_is_known_by_its_extension() {
    use mukade_plugin_factory::exec::is_batch;
    assert!(is_batch("C:/npm/pi.CMD") && is_batch("run.bat"));
    assert!(!is_batch("C:/bin/claude.exe") && !is_batch("claude") && !is_batch("C:/a.cmd/claude"));
}

#[test]
fn adaptation_prompt_preserves_ai_authority_and_validation_boundary() {
    let prompt = jobs::prompt(
        "https://example.com/source",
        "codex",
        "test-plugin",
        "/factory",
        "/job/package",
    );
    assert!(prompt.contains("harmonizer.md"));
    assert!(prompt.contains("test-designer.md"));
    assert!(prompt.contains("context-eval-cases.json"));
    assert!(prompt.contains("sources.json"));
    assert!(prompt.contains("Never install"));
    assert!(prompt.contains("AI"));
    assert!(prompt.contains("custom-instructions"));
    assert!(prompt.contains("never choose delivery by filename"));
}

#[test]
fn agent_command_rejects_unsupported_agent_and_invalid_budget() {
    assert!(jobs::agent_args("hermes", "task", 2.0, "").is_err());
    assert!(jobs::agent_args("claude-code", "task", -1.0, "").is_err());
    let args = jobs::agent_args("claude-code", "task", 2.0, "").unwrap();
    assert!(args.contains(&"--max-budget-usd".to_string()));
    assert!(!args.iter().any(|a| a.contains("dangerously")));
}

#[test]
fn invalid_job_id_never_traverses_data_directory() {
    let root = tempfile::tempdir().unwrap();
    assert!(jobs::cancel(root.path(), "../outside").is_err());
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn adapted_manifest_must_preserve_resolved_revision() {
    let revision = "a".repeat(40);
    let plugin = serde_json::json!({"upstream_revision":revision});
    let wrong = serde_json::json!({"sources":[{"commit":"b".repeat(40)}]});
    assert!(jobs::validate_source_binding(&plugin, &wrong).is_err());
    let matching = serde_json::json!({"sources":[{"commit":revision}]});
    assert!(jobs::validate_source_binding(&plugin, &matching).is_ok());
}

/// The repository of a source is the nearest folder with a `.git` entry, the source's own folder
/// included; `.git` may be a file, as in a worktree. Nothing here runs Git.
#[test]
fn the_repository_of_a_source_is_the_nearest_folder_that_holds_a_git_entry() {
    let temp = tempfile::tempdir().unwrap();
    let repository = temp.path().join("repository");
    let inside = repository.join("plugins").join("demo");
    fs::create_dir_all(repository.join(".git")).unwrap();
    fs::create_dir_all(&inside).unwrap();
    let root = |source: &Path| jobs::repository_root(&json!({"resolved_source":source}));
    assert_eq!(root(&repository).unwrap(), repository);
    assert_eq!(root(&inside).unwrap(), repository);
    let nested = inside.join("vendored");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join(".git"), "gitdir: ../../../.git").unwrap();
    assert_eq!(root(&nested).unwrap(), nested);
}

/// A folder in no repository has no root, and the plugin of a source that was never resolved has
/// no folder to look in. The system's temporary folder is in no repository on a runner; where it
/// is in one, there is no folder outside a repository to try.
#[test]
fn a_source_in_no_git_repository_has_no_repository_root() {
    let temp = tempfile::tempdir().unwrap();
    let alone = temp.path().join("plugin");
    fs::create_dir_all(&alone).unwrap();
    assert_eq!(
        jobs::repository_root(&json!({"source":alone}))
            .unwrap_err()
            .to_string(),
        "Resolved source missing"
    );
    if alone
        .canonicalize()
        .unwrap()
        .ancestors()
        .any(|folder| folder.join(".git").exists())
    {
        return;
    }
    let error = jobs::repository_root(&json!({"resolved_source":alone})).unwrap_err();
    assert_eq!(
        error.to_string(),
        "AI adaptation needs a Git repository: this source is a folder that is not in one"
    );
}

#[test]
fn adaptation_rejects_rewritten_input_and_external_edits_without_changing_originals() {
    let data = tempfile::tempdir().unwrap();
    let folder = data.path().join("custom-instructions/example");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("recap.md"), b"Original\r\n").unwrap();
    let plugin = serde_json::json!({"id":"example"});
    let snapshot = mukade_plugin_registry::instructions::read(data.path(), &plugin).unwrap();
    let package = tempfile::tempdir().unwrap();
    snapshot.write_to(package.path()).unwrap();
    assert!(jobs::validate_custom_binding(data.path(), &plugin, package.path(), &snapshot).is_ok());
    let copied = package.path().join("custom-instructions/recap.md");
    std::fs::write(&copied, b"AI rewrite").unwrap();
    assert!(
        jobs::validate_custom_binding(data.path(), &plugin, package.path(), &snapshot)
            .unwrap_err()
            .to_string()
            .contains("AI changed")
    );
    assert_eq!(
        std::fs::read(folder.join("recap.md")).unwrap(),
        b"Original\r\n"
    );
    std::fs::write(&copied, b"Original\r\n").unwrap();
    std::fs::remove_file(folder.join("recap.md")).unwrap();
    assert!(
        jobs::validate_custom_binding(data.path(), &plugin, package.path(), &snapshot)
            .unwrap_err()
            .to_string()
            .contains("changed during adaptation")
    );
}
