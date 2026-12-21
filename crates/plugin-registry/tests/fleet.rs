use mukade_plugin_registry::service::request;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn snapshot(root: &Path) -> Value {
    request(root, "snapshot", json!({})).unwrap()
}
fn fixture() -> (
    tempfile::TempDir,
    std::path::PathBuf,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("registry");
    let profile = temp.path().join("profile");
    let artifact = temp.path().join("artifact");
    fs::create_dir_all(&profile).unwrap();
    fs::create_dir_all(&artifact).unwrap();
    fs::write(
        artifact.join("package.json"),
        r#"{"name":"example","version":"1.0.0","type":"module","main":"index.js"}"#,
    )
    .unwrap();
    fs::write(artifact.join("index.js"), "export default async () => ({})").unwrap();
    (temp, root, profile, artifact)
}

fn removal_count(plan: &Value) -> usize {
    plan["operations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == "remove")
        .count()
}
/// The payload that applies `plan` and confirms the removals it holds.
fn confirmed(plan: &Value) -> Value {
    json!({"plan_id":plan["id"],"confirm_removals":removal_count(plan)})
}
fn antigravity_fixture() -> (
    tempfile::TempDir,
    std::path::PathBuf,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("registry");
    let config = temp.path().join("home").join(".gemini").join("config");
    let adapter = temp.path().join("adapter");
    fs::create_dir_all(&config).unwrap();
    adapter_at(&adapter, "demo", "1.0.0");
    (temp, root, config, adapter)
}

fn adapter_at(folder: &Path, name: &str, version: &str) {
    fs::create_dir_all(folder.join("skills").join("demo")).unwrap();
    fs::write(
        folder.join("plugin.json"),
        json!({"name":name,"version":version}).to_string(),
    )
    .unwrap();
    fs::write(
        folder.join("skills").join("demo").join("SKILL.md"),
        format!("---\nname: demo\ndescription: demo\n---\n{name} {version}\n"),
    )
    .unwrap();
}

fn revision_of(root: &Path) -> Value {
    request(root, "registry", json!({})).unwrap()["revision"].clone()
}

fn antigravity_target(root: &Path, config: &Path, exclusive: bool) {
    request(root, "save_target", json!({"revision":revision_of(root),"target":{"id":"agy","harness":"antigravity",
        "name":"Antigravity CLI","root":config,"executable":env!("CARGO_BIN_EXE_fake-agy"),"exclusive":exclusive,"enabled":true}})).unwrap();
}
mod fleet_surface_sync {
    use super::*;
    use mukade_plugin_registry::artifact_digest;

    struct MukadeFixtureSpec<'a> {
        slug: &'a str,
        name: &'a str,
        version: &'a str,
        description: &'a str,
        entry_count: usize,
        replaces: Vec<String>,
        always_on: &'a str,
        user_command: Option<&'a str>,
        extra_codex_hook: Option<&'a str>,
    }

    fn write_mukade_adapter(dir: &Path, harness: &str, spec: &MukadeFixtureSpec<'_>) {
        let cmd_dir = dir.join("skills").join(spec.slug);
        fs::create_dir_all(cmd_dir.join("capabilities")).unwrap();
        fs::create_dir_all(cmd_dir.join("prompts")).unwrap();
        fs::write(cmd_dir.join("mukade.py"), "# stub launcher\n").unwrap();
        fs::write(
            cmd_dir.join("prompts").join("classify.md"),
            include_str!("../../../factory/prompts/classify.md"),
        )
        .unwrap();

        let cap_count = spec.entry_count.max(1);
        let mut entry_objs = Vec::new();
        for idx in 0..cap_count {
            let cap_id = format!("{}-cap-{idx}", spec.slug);
            let cap_title = format!("{} Capability {idx}", spec.name);
            let intent_id = format!("{}.cap-{idx}", spec.slug);
            fs::write(
                cmd_dir.join("capabilities").join(format!("{cap_id}.md")),
                format!(
                    "---\nid: {cap_id}\nrole: role-{idx}\nwhen: —\nafter: []\noutputs: [\"out_{idx}\"]\nchecks: [\"ok\"]\nintents: [{{\"id\": \"{intent_id}\", \"description\": \"Run {cap_title}.\", \"excludes\": [\"Other.\"]}}]\ntools: []\nhooks: []\nconflicts: []\n---\n\n# {cap_title}\n\nBody.\n"
                ),
            )
            .unwrap();
            if spec.entry_count > 0 {
                let entry_name = format!("{}-{idx}", spec.slug);
                let entry_dir = dir.join("skills").join(&entry_name);
                fs::create_dir_all(&entry_dir).unwrap();
                fs::write(
                    entry_dir.join("SKILL.md"),
                    format!(
                        "---\nname: {entry_name}\ndescription: \"Use when running {cap_title}.\"\n---\n\n# {}\n\nFor one authorized, independent operation, choose the matching procedure.\n",
                        spec.name
                    ),
                )
                .unwrap();
                entry_objs.push(json!({
                    "name": entry_name,
                    "description": format!("Use when running {cap_title}."),
                    "capabilities": [cap_id],
                }));
            }
        }

        if !entry_objs.is_empty() {
            fs::write(
                cmd_dir.join("entries.json"),
                serde_json::to_string_pretty(&json!({"entries": entry_objs})).unwrap(),
            )
            .unwrap();
        }
        fs::write(
            cmd_dir.join("sources.json"),
            serde_json::to_string_pretty(&json!({
                "plugin": {
                    "slug": spec.slug,
                    "name": spec.name,
                    "command": spec.slug,
                    "version": spec.version,
                    "description": spec.description,
                    "replaces": spec.replaces,
                },
                "sources": []
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(
            cmd_dir.join("delivery.json"),
            serde_json::to_string_pretty(&json!({
                "decisions": [],
                "always_on": spec.always_on,
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(
            cmd_dir.join("SKILL.md"),
            format!(
                "---\nname: {}\ndescription: \"{} multi-area coordinator; for one area invoke that {}-* skill instead.\"\n---\n\n# {}\n\nRun `--focus <{}- skill>`.\n",
                spec.slug, spec.name, spec.slug, spec.name, spec.slug
            ),
        )
        .unwrap();

        if let Some(cmd_name) = spec.user_command {
            let user_dir = dir.join("skills").join(cmd_name);
            fs::create_dir_all(&user_dir).unwrap();
            if harness == "codex" {
                fs::create_dir_all(user_dir.join("agents")).unwrap();
                fs::write(
                    user_dir.join("agents").join("openai.yaml"),
                    "policy:\n  allow_implicit_invocation: false\n",
                )
                .unwrap();
                fs::write(
                    user_dir.join("SKILL.md"),
                    format!(
                        "---\nname: {cmd_name}\ndescription: \"Explicit command\"\n---\n\nBody.\n"
                    ),
                )
                .unwrap();
            } else {
                fs::write(
                    user_dir.join("SKILL.md"),
                    format!(
                        "---\nname: {cmd_name}\ndescription: \"Explicit command\"\ndisable-model-invocation: true\n---\n\nBody.\n"
                    ),
                )
                .unwrap();
            }
        }

        let initial_policy = format!(
            "# Mukade system: {}\n\n1. Standalone.\n\n{}",
            spec.name, spec.always_on
        );
        fs::write(dir.join("policy.md"), &initial_policy).unwrap();

        let encode_b64 = |bytes: &[u8]| -> String {
            const TABLE: &[u8; 64] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
            for chunk in bytes.chunks(3) {
                let b0 = u32::from(chunk[0]);
                let b1 = if chunk.len() > 1 {
                    u32::from(chunk[1])
                } else {
                    0
                };
                let b2 = if chunk.len() > 2 {
                    u32::from(chunk[2])
                } else {
                    0
                };
                let triple = (b0 << 16) | (b1 << 8) | b2;
                out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
                out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
                if chunk.len() > 1 {
                    out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
                } else {
                    out.push('=');
                }
                if chunk.len() > 2 {
                    out.push(TABLE[(triple & 0x3F) as usize] as char);
                } else {
                    out.push('=');
                }
            }
            out
        };
        let codex_trampoline = |hook_event: &str| -> String {
            let payload = serde_json::to_vec(&json!({
                "root": "CODEX_PLUGIN_ROOT",
                "run": [
                    format!("skills/{}/mukade.py", spec.slug),
                    "session-context",
                    "--hook-event",
                    hook_event,
                ],
            }))
            .unwrap();
            let b64 = encode_b64(&payload);
            format!(
                "python -c \"import base64,json,sys;p=json.loads(base64.b64decode('{b64}'));sys.exit(0)\""
            )
        };

        match harness {
            "codex" => {
                fs::write(
                    dir.join("plugin.json"),
                    serde_json::to_string_pretty(&json!({
                        "$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
                        "name": spec.slug,
                        "version": spec.version,
                        "description": spec.name,
                        // As mukade/adapters.py writes it beside a hooks.json.
                        "extensions": {"com.openai": {"hooks": "./hooks/hooks.json"}},
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::create_dir_all(dir.join(".codex-plugin")).unwrap();
                fs::write(
                    dir.join(".codex-plugin").join("plugin.json"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "version": spec.version,
                        "description": spec.name,
                        "skills": "./skills/"
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::create_dir_all(dir.join("hooks")).unwrap();
                let mut session_hooks = vec![json!({
                    "type": "command",
                    "command": codex_trampoline("SessionStart"),
                })];
                if let Some(extra) = spec.extra_codex_hook {
                    session_hooks.push(json!({"type": "command", "command": extra}));
                }
                fs::write(
                    dir.join("hooks").join("hooks.json"),
                    serde_json::to_string_pretty(&json!({
                        "description": format!("{}: declared delivery", spec.name),
                        "hooks": {
                            "SessionStart": [{"matcher": "startup|resume|clear|compact|fork", "hooks": session_hooks}],
                            "SubagentStart": [{"hooks": [{
                                "type": "command",
                                "command": codex_trampoline("SubagentStart"),
                            }]}]
                        }
                    }))
                    .unwrap(),
                )
                .unwrap();
            }
            "claude-code" => {
                fs::create_dir_all(dir.join(".claude-plugin")).unwrap();
                fs::write(
                    dir.join(".claude-plugin").join("plugin.json"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "version": spec.version,
                        "description": spec.name,
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::create_dir_all(dir.join("hooks")).unwrap();
                fs::write(
                    dir.join("hooks").join("policy.mjs"),
                    "// Initial standalone Claude policy module\nexport function register() {}\n",
                )
                .unwrap();
                fs::write(
                    dir.join("hooks").join("hooks.json"),
                    serde_json::to_string_pretty(&json!({"modules": ["./policy.mjs"]})).unwrap(),
                )
                .unwrap();
            }
            "pi" => {
                fs::write(
                    dir.join("package.json"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "version": spec.version,
                        "type": "module",
                        "pi": {
                            "skills": ["./skills"],
                            "extensions": ["./extensions/policy.js"]
                        }
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::create_dir_all(dir.join("extensions")).unwrap();
                fs::write(
                    dir.join("extensions").join("policy.js"),
                    format!(
                        "import {{ readFileSync }} from \"node:fs\";\n\nconst policy = readFileSync(new URL(\"../policy.md\", import.meta.url), \"utf8\");\nexport default function packagePolicy(pi) {{\n  pi.on(\"before_agent_start\", (event) => {{\n    event.systemPromptOptions.sections[\"mukade_policy_{}\"] = policy;\n  }});\n}}\n",
                        spec.slug
                    ),
                )
                .unwrap();
            }
            "hermes" => {
                fs::write(
                    dir.join("plugin.yaml"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "version": spec.version,
                        "description": spec.name,
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::write(
                    dir.join("reminder.md"),
                    format!(
                        "Mukade reminder ({}): invoke matching skill(s) before covered work.",
                        spec.name
                    ),
                )
                .unwrap();
                fs::write(
                    dir.join("__init__.py"),
                    format!(
                        "\"\"\"Generated native Hermes registration. No work runs until the host loads it.\"\"\"\nfrom pathlib import Path\n\n\ndef register(ctx):\n    root = Path(__file__).resolve().parent\n    for skill in sorted((root / \"skills\").glob(\"*/SKILL.md\")):\n        ctx.register_skill(skill.parent.name, skill)\n\n    register_section = getattr(ctx, \"register_system_prompt_section\", None)\n    if callable(register_section):\n        policy = (root / \"policy.md\").read_text(encoding=\"utf-8\")\n        register_section(\"{}.always-on\", policy, position=\"after_memory\", max_chars=4000)\n\n    reminder = (root / \"reminder.md\").read_text(encoding=\"utf-8\").strip()\n",
                        spec.slug
                    ),
                )
                .unwrap();
            }
            "antigravity" => {
                fs::write(
                    dir.join("plugin.json"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "displayName": spec.name,
                        "version": spec.version,
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::create_dir_all(dir.join("rules")).unwrap();
                fs::write(dir.join("rules").join("AGENTS.md"), &initial_policy).unwrap();
            }
            "opencode" => {
                fs::write(
                    dir.join("package.json"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "version": spec.version,
                        "type": "module",
                        "exports": {".": "./index.js"}
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::write(
                    dir.join("reminder.md"),
                    format!(
                        "Mukade reminder ({}): invoke matching skill(s) before covered work.",
                        spec.name
                    ),
                )
                .unwrap();
                let mut skills_arr = Vec::new();
                for entry in fs::read_dir(dir.join("skills")).unwrap() {
                    let entry = entry.unwrap();
                    let name = entry.file_name().to_string_lossy().to_string();
                    skills_arr.push(json!({
                        "id": name,
                        "name": name,
                        "description": "Initial description",
                        "path": format!("skills/{name}/SKILL.md"),
                        "content": "Initial body",
                    }));
                }
                fs::write(
                    dir.join("skills.json"),
                    serde_json::to_string_pretty(&Value::Array(skills_arr)).unwrap(),
                )
                .unwrap();
                fs::write(
                    dir.join("index.js"),
                    format!(
                        "import {{ readFileSync }} from \"node:fs\";\nimport {{ fileURLToPath }} from \"node:url\";\n\nconst skills = JSON.parse(readFileSync(new URL(\"./skills.json\", import.meta.url), \"utf8\"));\nconst policy = readFileSync(new URL(\"./policy.md\", import.meta.url), \"utf8\");\n\nexport default {{\n  id: \"{}\",\n  async setup(ctx) {{\n    await ctx.skill.transform((editor) => {{\n      for (const skill of skills) {{\n        editor.add({{...skill, path: fileURLToPath(new URL(skill.path, import.meta.url))}});\n      }}\n    }});\n    const appendPolicy = (event) => {{\n      if (!event.system.some((part) => part.type === \"text\" && part.text === policy)) {{\n        event.system.push({{type: \"text\", text: policy}});\n      }}\n    }};\n    for (const kind of [\"context\", \"compaction\", \"generate\", \"title\"]) {{\n      await ctx.session.hook(kind, appendPolicy);\n    }}\n  }},\n}};\n",
                        spec.slug
                    ),
                )
                .unwrap();
            }
            _ => unreachable!("unsupported fixture harness: {harness}"),
        }
    }

    #[test]
    fn codex_sync_maintains_delimited_fleet_agents_md_strips_session_hooks_and_cleans_up_on_removal()
     {
        let exe = env!("CARGO_BIN_EXE_fake-codex");
        let (temp, root, codex_home, _) = fixture();
        let personal = "# Personal Codex rules\n\nAlways reply concisely.\n";
        fs::write(codex_home.join("AGENTS.md"), personal).unwrap();

        request(
            &root,
            "save_target",
            json!({
                "revision": 0,
                "target": {
                    "id": "codex",
                    "harness": "codex",
                    "name": "Codex",
                    "root": codex_home,
                    "executable": exe,
                    "exclusive": true,
                    "enabled": true
                }
            }),
        )
        .unwrap();

        let alpha_src = temp.path().join("alpha-codex");
        write_mukade_adapter(
            &alpha_src,
            "codex",
            &MukadeFixtureSpec {
                slug: "alpha",
                name: "Alpha",
                version: "1.0.0",
                description: "Use when diagnosing software failures.",
                entry_count: 2,
                replaces: vec!["orig-debug".into()],
                always_on: "# Alpha policy\n\nVerify root cause first.",
                user_command: Some("alpha-cmd"),
                extra_codex_hook: None,
            },
        );
        let beta_src = temp.path().join("beta-codex");
        write_mukade_adapter(
            &beta_src,
            "codex",
            &MukadeFixtureSpec {
                slug: "beta",
                name: "Beta",
                version: "1.0.0",
                description: "Use when fixing missing immediate feedback or UI motion.",
                entry_count: 2,
                replaces: vec!["orig-motion".into()],
                always_on: "# Beta policy\n\nHonor reduced-motion preferences.",
                user_command: None,
                extra_codex_hook: Some("python custom-codex-audit.py"),
            },
        );
        let alpha_src_hash = artifact_digest(&alpha_src).unwrap();
        let beta_src_hash = artifact_digest(&beta_src).unwrap();

        for (id, name, dir) in [("beta", "Beta", &beta_src), ("alpha", "Alpha", &alpha_src)] {
            request(
                &root,
                "save_plugin",
                json!({
                    "revision": revision_of(&root),
                    "plugin": {
                        "id": id,
                        "name": name,
                        "source": dir,
                        "policy": "pinned",
                        "pinned_version": "1.0.0",
                        "targets": ["codex"],
                        "distributions": [{"harness": "codex", "path": dir, "version": "1.0.0"}]
                    }
                }),
            )
            .unwrap();
        }

        let plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(plan["blockers"], json!([]), "{plan}");
        assert_eq!(plan["fleet_folding"]["codex"]["folded"], false, "{plan}");
        request(&root, "apply", json!({"plan_id": plan["id"]})).unwrap();

        // Source folders remain byte-for-byte immutable.
        assert_eq!(artifact_digest(&alpha_src).unwrap(), alpha_src_hash);
        assert_eq!(artifact_digest(&beta_src).unwrap(), beta_src_hash);

        // Codex AGENTS.md holds personal text + one delimited Fleet System Block + both always_on policies.
        let agents_md = fs::read_to_string(codex_home.join("AGENTS.md")).unwrap();
        assert!(agents_md.starts_with(personal), "{agents_md}");
        assert_eq!(
            agents_md.matches("<!-- mukade:system:begin -->").count(),
            1,
            "{agents_md}"
        );
        assert_eq!(
            agents_md.matches("<!-- mukade:system:end -->").count(),
            1,
            "{agents_md}"
        );
        assert_eq!(
            agents_md.matches("# Mukade system").count(),
            1,
            "{agents_md}"
        );
        assert!(
            agents_md.contains("invoke every matching skill across plugins together"),
            "{agents_md}"
        );
        assert!(
            agents_md.contains("orig-debug") && agents_md.contains("orig-motion"),
            "{agents_md}"
        );
        let alpha_pos = agents_md.find("# Alpha policy").unwrap();
        let beta_pos = agents_md.find("# Beta policy").unwrap();
        assert!(
            alpha_pos < beta_pos,
            "always_on policies must follow canonical slug order"
        );

        // Installed Codex artifacts strip session-context hooks while keeping declared custom hooks.
        let installed_alpha = codex_home.join("plugins/cache/mukade-alpha/alpha/1.0.0");
        let installed_beta = codex_home.join("plugins/cache/mukade-beta/beta/1.0.0");
        assert!(!installed_alpha.join("hooks/hooks.json").exists());
        assert!(!installed_alpha.join("policy.md").exists());
        // The root manifest no longer names the removed hooks file; beta's still names its kept one.
        let alpha_manifest: Value =
            serde_json::from_slice(&fs::read(installed_alpha.join("plugin.json")).unwrap())
                .unwrap();
        assert!(
            alpha_manifest.get("extensions").is_none(),
            "{alpha_manifest}"
        );
        assert_eq!(alpha_manifest["name"], "alpha", "{alpha_manifest}");
        let beta_manifest: Value =
            serde_json::from_slice(&fs::read(installed_beta.join("plugin.json")).unwrap()).unwrap();
        assert_eq!(
            beta_manifest["extensions"]["com.openai"]["hooks"],
            "./hooks/hooks.json"
        );
        let beta_hooks = fs::read_to_string(installed_beta.join("hooks/hooks.json")).unwrap();
        assert!(!beta_hooks.contains("session-context"), "{beta_hooks}");
        assert!(!beta_hooks.contains("b64decode"), "{beta_hooks}");
        assert!(beta_hooks.contains("custom-codex-audit.py"), "{beta_hooks}");

        // Zero post-apply drift.
        nothing_planned(&root);

        // Deleting AGENTS.md triggers automatic restoration without broken plugin state.
        fs::remove_file(codex_home.join("AGENTS.md")).unwrap();
        let restore = request(&root, "plan", json!({})).unwrap();
        assert_eq!(kinds_of(&restore), ["update"], "{restore}");
        request(&root, "apply", json!({"plan_id": restore["id"]})).unwrap();
        assert!(
            fs::read_to_string(codex_home.join("AGENTS.md"))
                .unwrap()
                .contains("# Mukade system")
        );
        nothing_planned(&root);

        // Restoring personal text and removing all Mukade plugins strips the managed block and leaves personal text intact.
        let with_personal = format!(
            "{personal}\n{}",
            fs::read_to_string(codex_home.join("AGENTS.md")).unwrap()
        );
        fs::write(codex_home.join("AGENTS.md"), with_personal).unwrap();
        for id in ["alpha", "beta"] {
            request(
                &root,
                "remove_plugin",
                json!({"revision": revision_of(&root), "id": id}),
            )
            .unwrap();
        }
        request(
            &root,
            "set_removal_policy",
            json!({"revision":revision_of(&root), "mode":"remove"}),
        )
        .unwrap();
        let uninstall = request(&root, "plan", json!({})).unwrap();
        assert_eq!(removal_count(&uninstall), 2, "{uninstall}");
        request(&root, "apply", confirmed(&uninstall)).unwrap();
        assert_eq!(
            fs::read_to_string(codex_home.join("AGENTS.md")).unwrap(),
            personal
        );
        nothing_planned(&root);
    }

    #[test]
    fn non_codex_harnesses_assign_fleet_system_block_to_first_canonical_slug_and_reconcile_on_fleet_change()
     {
        let (temp, root, config, _) = antigravity_fixture();
        antigravity_target(&root, &config, false);

        let alpha_src = temp.path().join("alpha-agy");
        write_mukade_adapter(
            &alpha_src,
            "antigravity",
            &MukadeFixtureSpec {
                slug: "alpha",
                name: "Alpha",
                version: "1.0.0",
                description: "Use when diagnosing software failures.",
                entry_count: 2,
                replaces: vec!["orig-debug".into()],
                always_on: "# Alpha policy\n\nState root cause.",
                user_command: None,
                extra_codex_hook: None,
            },
        );
        let beta_src = temp.path().join("beta-agy");
        write_mukade_adapter(
            &beta_src,
            "antigravity",
            &MukadeFixtureSpec {
                slug: "beta",
                name: "Beta",
                version: "1.0.0",
                description: "Use when fixing missing immediate feedback.",
                entry_count: 2,
                replaces: vec!["orig-motion".into()],
                always_on: "# Beta policy\n\nRespect reduced motion.",
                user_command: None,
                extra_codex_hook: None,
            },
        );
        let gamma_src = temp.path().join("gamma-agy");
        write_mukade_adapter(
            &gamma_src,
            "antigravity",
            &MukadeFixtureSpec {
                slug: "gamma",
                name: "Gamma",
                version: "1.0.0",
                description: "Use when checking compliance.",
                entry_count: 1,
                replaces: vec!["orig-gdpr".into()],
                always_on: "",
                user_command: None,
                extra_codex_hook: None,
            },
        );

        for (id, name, dir) in [
            ("beta", "Beta", &beta_src),
            ("gamma", "Gamma", &gamma_src),
            ("alpha", "Alpha", &alpha_src),
        ] {
            request(
                &root,
                "save_plugin",
                json!({
                    "revision": revision_of(&root),
                    "plugin": {
                        "id": id,
                        "name": name,
                        "source": dir,
                        "policy": "pinned",
                        "pinned_version": "1.0.0",
                        "targets": ["agy"],
                        "distributions": [{"harness": "antigravity", "path": dir, "version": "1.0.0"}]
                    }
                }),
            )
            .unwrap();
        }

        // Single-plugin install of `beta` alone: `beta` is the only active Mukade plugin on `agy`, so it carries `# Mukade system`.
        let only_beta = request(
            &root,
            "plan",
            json!({"target_id": "agy", "plugin_id": "beta"}),
        )
        .unwrap();
        assert_eq!(
            only_beta["operations"].as_array().unwrap().len(),
            1,
            "{only_beta}"
        );
        request(&root, "apply", json!({"plan_id": only_beta["id"]})).unwrap();
        let beta_rules_initial =
            fs::read_to_string(config.join("plugins/beta/rules/AGENTS.md")).unwrap();
        assert!(
            beta_rules_initial.contains("# Mukade system"),
            "{beta_rules_initial}"
        );

        // Single-plugin install of `alpha` ("alpha" < "beta"): `alpha` takes over `# Mukade system` and reconciles `beta` in lockstep.
        let add_alpha = request(
            &root,
            "plan",
            json!({"target_id": "agy", "plugin_id": "alpha"}),
        )
        .unwrap();
        assert_eq!(
            add_alpha["operations"].as_array().unwrap().len(),
            2,
            "{add_alpha}"
        );
        request(&root, "apply", json!({"plan_id": add_alpha["id"]})).unwrap();

        // Full sync adds `gamma` (empty always_on) and leaves zero duplicate `# Mukade system` headers.
        let full = request(&root, "plan", json!({})).unwrap();
        request(&root, "apply", json!({"plan_id": full["id"]})).unwrap();

        let alpha_rules = fs::read_to_string(config.join("plugins/alpha/rules/AGENTS.md")).unwrap();
        let beta_rules = fs::read_to_string(config.join("plugins/beta/rules/AGENTS.md")).unwrap();
        assert_eq!(
            alpha_rules.matches("# Mukade system").count(),
            1,
            "{alpha_rules}"
        );
        assert!(alpha_rules.contains("# Alpha policy"), "{alpha_rules}");
        assert!(
            alpha_rules.contains("`beta-0` (Beta)") && alpha_rules.contains("`gamma-0` (Gamma)"),
            "{alpha_rules}"
        );
        assert!(!beta_rules.contains("# Mukade system"), "{beta_rules}");
        assert_eq!(
            beta_rules.trim(),
            "# Beta policy\n\nRespect reduced motion."
        );
        // `gamma` has no always_on and is not first slug -> no empty `rules/AGENTS.md` file left behind.
        assert!(!config.join("plugins/gamma/rules/AGENTS.md").exists());
        nothing_planned(&root);
    }

    #[test]
    fn uniform_umbrella_folding_triggers_above_15_skills_preserves_user_commands_and_suppresses_resolved_warnings()
     {
        let (temp, root, profile, _) = fixture();
        let state = snapshot(&root);
        request(
            &root,
            "save_target",
            json!({
                "revision": state["registry"]["revision"],
                "target": {
                    "id": "oc",
                    "harness": "opencode",
                    "name": "OpenCode",
                    "root": profile,
                    "executable": "",
                    "exclusive": false,
                    "enabled": true
                }
            }),
        )
        .unwrap();

        // Alpha: 7 entries + 1 umbrella = 8 model-visible skills (+ 1 user-only command skill on Antigravity/Claude; on OpenCode commands live in commands.json, so let's also test Antigravity user-only skill preservation!).
        let agy_config = temp.path().join("home").join(".gemini").join("config");
        fs::create_dir_all(&agy_config).unwrap();
        antigravity_target(&root, &agy_config, false);

        let alpha_oc = temp.path().join("alpha-oc");
        let alpha_agy = temp.path().join("alpha-agy");
        let alpha_spec = MukadeFixtureSpec {
            slug: "alpha",
            name: "Alpha",
            version: "1.0.0",
            description: "Use when diagnosing software failures or coordinating engineering work maps.",
            entry_count: 7,
            replaces: vec!["orig-alpha".into()],
            always_on: "# Alpha policy",
            user_command: Some("alpha-manual"),
            extra_codex_hook: None,
        };
        write_mukade_adapter(&alpha_oc, "opencode", &alpha_spec);
        write_mukade_adapter(&alpha_agy, "antigravity", &alpha_spec);
        // Remove `alpha-manual` from OpenCode fixture (OpenCode uses `commands.json`, not `disable-model-invocation` skills).
        fs::remove_dir_all(alpha_oc.join("skills/alpha-manual")).unwrap();

        let beta_oc = temp.path().join("beta-oc");
        let beta_agy = temp.path().join("beta-agy");
        let beta_spec = MukadeFixtureSpec {
            slug: "beta",
            name: "Beta",
            version: "1.0.0",
            description: "Use when designing UX flows, wireframes, or UI prototypes.",
            entry_count: 6,
            replaces: vec!["orig-beta".into()],
            always_on: "",
            user_command: None,
            extra_codex_hook: None,
        };
        write_mukade_adapter(&beta_oc, "opencode", &beta_spec);
        write_mukade_adapter(&beta_agy, "antigravity", &beta_spec);

        for (id, name, oc_dir, agy_dir) in [
            ("alpha", "Alpha", &alpha_oc, &alpha_agy),
            ("beta", "Beta", &beta_oc, &beta_agy),
        ] {
            request(
                &root,
                "save_plugin",
                json!({
                    "revision": revision_of(&root),
                    "plugin": {
                        "id": id,
                        "name": name,
                        "source": oc_dir,
                        "policy": "pinned",
                        "pinned_version": "1.0.0",
                        "targets": ["oc", "agy"],
                        "distributions": [
                            {"harness": "opencode", "path": oc_dir, "version": "1.0.0"},
                            {"harness": "antigravity", "path": agy_dir, "version": "1.0.0"}
                        ]
                    }
                }),
            )
            .unwrap();
        }

        // 8 + 7 = 15 model-visible skills (<= 15): remains unfolded on both targets, zero warnings.
        let unfolded_plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(unfolded_plan["blockers"], json!([]), "{unfolded_plan}");
        assert_eq!(
            unfolded_plan["surface_warnings"],
            json!([]),
            "{unfolded_plan}"
        );
        assert_eq!(
            unfolded_plan["fleet_folding"]["oc"]["folded"], false,
            "{unfolded_plan}"
        );
        assert_eq!(
            unfolded_plan["fleet_folding"]["agy"]["folded"], false,
            "{unfolded_plan}"
        );
        request(&root, "apply", json!({"plan_id": unfolded_plan["id"]})).unwrap();
        assert!(
            agy_config
                .join("plugins/alpha/skills/alpha-0/SKILL.md")
                .is_file()
        );
        assert!(
            agy_config
                .join("plugins/alpha/skills/alpha-manual/SKILL.md")
                .is_file()
        );

        // Add Gamma (2 entries + 1 umbrella = 3 skills, 46 absorbed names -> 8 + 7 + 3 = 18 > 15): uniform Umbrella Folding triggers!
        let many_replaces: Vec<String> = (0..46)
            .map(|i| format!("absorbed-design-skill-{i:02}"))
            .collect();
        let gamma_oc = temp.path().join("gamma-oc");
        let gamma_agy = temp.path().join("gamma-agy");
        let gamma_spec = MukadeFixtureSpec {
            slug: "gamma",
            name: "Gamma",
            version: "1.0.0",
            description: "Use when fixing frustrating UX, missing immediate listening feedback, perceived latency, or UI motion.",
            entry_count: 2,
            replaces: many_replaces.clone(),
            always_on: "",
            user_command: None,
            extra_codex_hook: None,
        };
        write_mukade_adapter(&gamma_oc, "opencode", &gamma_spec);
        write_mukade_adapter(&gamma_agy, "antigravity", &gamma_spec);
        let alpha_agy_hash = artifact_digest(&alpha_agy).unwrap();

        request(
            &root,
            "save_plugin",
            json!({
                "revision": revision_of(&root),
                "plugin": {
                    "id": "gamma",
                    "name": "Gamma",
                    "source": gamma_oc,
                    "policy": "pinned",
                    "pinned_version": "1.0.0",
                    "targets": ["oc", "agy"],
                    "distributions": [
                        {"harness": "opencode", "path": gamma_oc, "version": "1.0.0"},
                        {"harness": "antigravity", "path": gamma_agy, "version": "1.0.0"}
                    ]
                }
            }),
        )
        .unwrap();

        let folded_plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(folded_plan["blockers"], json!([]), "{folded_plan}");
        assert_eq!(
            folded_plan["fleet_folding"]["agy"]["folded"], true,
            "{folded_plan}"
        );
        assert_eq!(
            folded_plan["fleet_folding"]["agy"]["unfolded_mukade_skills"], 18,
            "{folded_plan}"
        );
        assert_eq!(
            folded_plan["fleet_folding"]["agy"]["exposed_mukade_skills"], 3,
            "{folded_plan}"
        );
        // Because Umbrella Folding reduced exposed skills from 18 to 3 (<= 15), no surface warning is emitted!
        assert_eq!(folded_plan["surface_warnings"], json!([]), "{folded_plan}");
        assert_eq!(folded_plan["warnings"], json!([]), "{folded_plan}");
        request(&root, "apply", json!({"plan_id": folded_plan["id"]})).unwrap();

        // Base source folders stay completely unmodified.
        assert_eq!(artifact_digest(&alpha_agy).unwrap(), alpha_agy_hash);

        // Every multi-entry Mukade plugin on Antigravity folded to `<command>` while keeping user-only `alpha-manual`.
        assert!(
            agy_config
                .join("plugins/alpha/skills/alpha/SKILL.md")
                .is_file()
        );
        assert!(!agy_config.join("plugins/alpha/skills/alpha-0").exists());
        assert!(
            agy_config
                .join("plugins/alpha/skills/alpha-manual/SKILL.md")
                .is_file()
        );
        assert!(
            agy_config
                .join("plugins/beta/skills/beta/SKILL.md")
                .is_file()
        );
        assert!(!agy_config.join("plugins/beta/skills/beta-0").exists());
        let gamma_skill_md =
            fs::read_to_string(agy_config.join("plugins/gamma/skills/gamma/SKILL.md")).unwrap();
        assert!(
            gamma_skill_md
                .contains("missing immediate listening feedback, perceived latency, or UI motion")
        );
        assert!(gamma_skill_md.contains("--brief"));
        assert!(!gamma_skill_md.contains("`gamma-…`"));

        // OpenCode's compiled `skills.json` and `reminder.md` also reflect the folded single-skill state.
        let oc_inv = snapshot(&root)["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["target_id"] == "oc")
            .unwrap()
            .clone();
        for row in oc_inv["plugins"].as_array().unwrap() {
            let dir = Path::new(row["path"].as_str().unwrap());
            let skills_json: Value =
                serde_json::from_slice(&fs::read(dir.join("skills.json")).unwrap()).unwrap();
            assert_eq!(skills_json.as_array().unwrap().len(), 1, "{skills_json}");
            let reminder = fs::read_to_string(dir.join("reminder.md")).unwrap();
            assert!(!reminder.contains("-0"), "{reminder}");
        }
        nothing_planned(&root);

        // If unmanaged third-party skills alone push the post-folding total above 15 (3 folded Mukade + 14 unmanaged = 17),
        // Umbrella Folding stays active AND the non-blocking surface warning is retained for the remaining excess.
        let unmanaged = agy_config.join("plugins/third-party-suite");
        adapter_at(&unmanaged, "third-party-suite", "1.0.0");
        for idx in 0..13 {
            let s = unmanaged.join("skills").join(format!("ext-{idx}"));
            fs::create_dir_all(&s).unwrap();
            fs::write(s.join("SKILL.md"), "---\nname: ext\n---\n").unwrap();
        }
        // Trigger a fresh scan + plan with a new unmanaged plugin pushing total from 3 -> 17 (> 15, and Wait: installed_skills is now 17 because unmanaged is already installed! Adding delta plugin `delta` with 1 skill makes installed=17 -> exposed=18 > 17!).
        let delta_agy = temp.path().join("delta-agy");
        write_mukade_adapter(
            &delta_agy,
            "antigravity",
            &MukadeFixtureSpec {
                slug: "delta",
                name: "Delta",
                version: "1.0.0",
                description: "Use when writing prose.",
                entry_count: 2,
                replaces: vec![],
                always_on: "",
                user_command: None,
                extra_codex_hook: None,
            },
        );
        request(
            &root,
            "save_plugin",
            json!({
                "revision": revision_of(&root),
                "plugin": {
                    "id": "delta",
                    "name": "Delta",
                    "source": delta_agy,
                    "policy": "pinned",
                    "pinned_version": "1.0.0",
                    "targets": ["agy"],
                    "distributions": [{"harness": "antigravity", "path": delta_agy, "version": "1.0.0"}]
                }
            }),
        )
        .unwrap();
        let still_over = request(&root, "plan", json!({"target_id": "agy"})).unwrap();
        assert_eq!(
            still_over["fleet_folding"]["agy"]["folded"], true,
            "{still_over}"
        );
        assert_eq!(
            still_over["surface_warnings"].as_array().unwrap().len(),
            1,
            "{still_over}"
        );
        assert_eq!(
            still_over["surface_warnings"][0]["exposed_skills"], 18,
            "{still_over}"
        );
        assert_eq!(
            still_over["surface_warnings"][0]["unmanaged_skills"], 14,
            "{still_over}"
        );
    }

    #[test]
    fn umbrella_folding_unfolds_back_to_discovery_entries_when_fleet_drops_to_15_or_fewer_skills() {
        let (temp, root, _, _) = fixture();
        let agy_config = temp.path().join("home").join(".gemini").join("config");
        fs::create_dir_all(&agy_config).unwrap();
        antigravity_target(&root, &agy_config, true);

        for (id, name, entries) in [
            ("alpha", "Alpha", 7usize),
            ("beta", "Beta", 6),
            ("gamma", "Gamma", 2),
        ] {
            let src = temp.path().join(format!("{id}-agy"));
            write_mukade_adapter(
                &src,
                "antigravity",
                &MukadeFixtureSpec {
                    slug: id,
                    name,
                    version: "1.0.0",
                    description: "Use when handling multi-entry requests.",
                    entry_count: entries,
                    replaces: vec![],
                    always_on: "",
                    user_command: None,
                    extra_codex_hook: None,
                },
            );
            request(
                &root,
                "save_plugin",
                json!({
                    "revision": revision_of(&root),
                    "plugin": {
                        "id": id,
                        "name": name,
                        "source": src,
                        "policy": "pinned",
                        "pinned_version": "1.0.0",
                        "targets": ["agy"],
                        "distributions": [{"harness": "antigravity", "path": src, "version": "1.0.0"}]
                    }
                }),
            )
            .unwrap();
        }

        // 8 + 7 + 3 = 18 > 15 -> folded on disk.
        let fold_plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(
            fold_plan["fleet_folding"]["agy"]["folded"], true,
            "{fold_plan}"
        );
        request(&root, "apply", json!({"plan_id": fold_plan["id"]})).unwrap();
        assert!(!agy_config.join("plugins/alpha/skills/alpha-0").exists());
        assert!(!agy_config.join("plugins/beta/skills/beta-0").exists());

        // Remove `gamma` on exclusive Antigravity -> 8 + 7 = 15 <= 15 -> unfolds back to discovery entries from `source_path`!
        request(
            &root,
            "remove_plugin",
            json!({"revision": revision_of(&root), "id": "gamma"}),
        )
        .unwrap();
        request(
            &root,
            "set_removal_policy",
            json!({"revision":revision_of(&root), "mode":"remove"}),
        )
        .unwrap();
        let unfold_plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(
            unfold_plan["fleet_folding"]["agy"]["folded"], false,
            "{unfold_plan}"
        );
        assert_eq!(
            unfold_plan["fleet_folding"]["agy"]["exposed_mukade_skills"], 15,
            "{unfold_plan}"
        );
        // Skipping removals when unfolding back to 15 skills would leave `gamma` on disk (18 > 15) and is refused cleanly.
        let skipped_err = request(
            &root,
            "apply",
            json!({"plan_id": unfold_plan["id"], "skip_removals": true}),
        )
        .unwrap_err()
        .to_string();
        assert!(
            skipped_err.contains("Confirm plugin removals"),
            "{skipped_err}"
        );

        request(&root, "apply", confirmed(&unfold_plan)).unwrap();
        assert!(
            agy_config
                .join("plugins/alpha/skills/alpha-0/SKILL.md")
                .is_file()
        );
        assert!(
            agy_config
                .join("plugins/beta/skills/beta-0/SKILL.md")
                .is_file()
        );
        assert!(!agy_config.join("plugins/gamma").exists());
        nothing_planned(&root);
    }

    #[test]
    fn pi_hermes_and_oversized_antigravity_policies_reconcile_cleanly() {
        let (temp, root, pi_profile, _) = fixture();
        let agy_config = temp.path().join("home").join(".gemini").join("config");
        let hermes_home = temp.path().join("hermes-home");
        fs::create_dir_all(&agy_config).unwrap();
        fs::create_dir_all(&hermes_home).unwrap();

        request(
            &root,
            "save_target",
            json!({
                "revision": revision_of(&root),
                "target": {
                    "id": "pi",
                    "harness": "pi",
                    "name": "Pi",
                    "root": pi_profile,
                    "executable": "",
                    "exclusive": false,
                    "enabled": true
                }
            }),
        )
        .unwrap();
        request(
            &root,
            "save_target",
            json!({
                "revision": revision_of(&root),
                "target": {
                    "id": "hermes",
                    "harness": "hermes",
                    "name": "Hermes",
                    "root": hermes_home,
                    "executable": env!("CARGO_BIN_EXE_fake-hermes"),
                    "exclusive": false,
                    "enabled": true
                }
            }),
        )
        .unwrap();
        antigravity_target(&root, &agy_config, false);

        // > 24,000 bytes promotes Antigravity to `hooks/policy.py` + `hooks.json` and Hermes (> 4,000 chars) to `pre_llm_call` chunking.
        let large_policy = format!(
            "# Alpha oversized policy\n\n{}",
            "Detailed domain guidance paragraph.\n\n".repeat(700)
        );
        assert!(large_policy.len() > 24_500);

        let alpha_spec = MukadeFixtureSpec {
            slug: "alpha",
            name: "Alpha",
            version: "1.0.0",
            description: "Use when handling primary requests.",
            entry_count: 1,
            replaces: vec!["orig-alpha".into()],
            always_on: &large_policy,
            user_command: None,
            extra_codex_hook: None,
        };
        let beta_spec = MukadeFixtureSpec {
            slug: "beta",
            name: "Beta",
            version: "1.0.0",
            description: "Use when handling secondary requests.",
            entry_count: 1,
            replaces: vec![],
            always_on: "",
            user_command: None,
            extra_codex_hook: None,
        };

        for (id, name, spec) in [
            ("alpha", "Alpha", &alpha_spec),
            ("beta", "Beta", &beta_spec),
        ] {
            let pi_src = temp.path().join(format!("{id}-pi"));
            let hermes_src = temp.path().join(format!("{id}-hermes"));
            let agy_src = temp.path().join(format!("{id}-agy"));
            write_mukade_adapter(&pi_src, "pi", spec);
            write_mukade_adapter(&hermes_src, "hermes", spec);
            write_mukade_adapter(&agy_src, "antigravity", spec);
            request(
                &root,
                "save_plugin",
                json!({
                    "revision": revision_of(&root),
                    "plugin": {
                        "id": id,
                        "name": name,
                        "source": pi_src,
                        "policy": "pinned",
                        "pinned_version": "1.0.0",
                        "targets": ["pi", "hermes", "agy"],
                        "distributions": [
                            {"harness": "pi", "path": pi_src, "version": "1.0.0"},
                            {"harness": "hermes", "path": hermes_src, "version": "1.0.0"},
                            {"harness": "antigravity", "path": agy_src, "version": "1.0.0"}
                        ]
                    }
                }),
            )
            .unwrap();
        }

        let plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(plan["blockers"], json!([]), "{plan}");
        request(&root, "apply", json!({"plan_id": plan["id"]})).unwrap();

        // Antigravity: `alpha` (> 24,000 bytes) uses `hooks/policy.py` + `hooks.json` instead of `rules/AGENTS.md`; `beta` has neither.
        assert!(!agy_config.join("plugins/alpha/rules/AGENTS.md").exists());
        assert!(agy_config.join("plugins/alpha/hooks/policy.py").is_file());
        assert!(agy_config.join("plugins/alpha/hooks.json").is_file());
        assert!(
            fs::read_to_string(agy_config.join("plugins/alpha/policy.md"))
                .unwrap()
                .contains("# Mukade system")
        );
        assert!(!agy_config.join("plugins/beta/policy.md").exists());
        assert!(!agy_config.join("plugins/beta/rules/AGENTS.md").exists());

        // Hermes: `alpha` (> 4,000 chars) registers `pre_llm_call` chunks; `beta` (empty desired_policy) removes policy registration & false RuntimeWarning.
        let hermes_alpha_init =
            fs::read_to_string(hermes_home.join("plugins/alpha/__init__.py")).unwrap();
        let hermes_beta_init =
            fs::read_to_string(hermes_home.join("plugins/beta/__init__.py")).unwrap();
        assert!(
            hermes_alpha_init.contains("pre_llm_call"),
            "{hermes_alpha_init}"
        );
        assert!(
            !hermes_beta_init.contains("RuntimeWarning"),
            "{hermes_beta_init}"
        );
        assert!(
            !hermes_beta_init.contains("register_system_prompt_section"),
            "{hermes_beta_init}"
        );
        assert!(!hermes_home.join("plugins/beta/policy.md").exists());

        // Pi: `alpha` carries `# Mukade system`, `beta` guards empty `policy.md` with `if (policy.trim())`.
        let inv = snapshot(&root);
        let pi_inv = inv["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["target_id"] == "pi")
            .unwrap();
        for row in pi_inv["plugins"].as_array().unwrap() {
            let dir = Path::new(row["path"].as_str().unwrap());
            let ext_js = fs::read_to_string(dir.join("extensions/policy.js")).unwrap();
            assert!(ext_js.contains("if (policy.trim())"), "{ext_js}");
            let pol = fs::read_to_string(dir.join("policy.md")).unwrap();
            if row["registry_id"] == "alpha" {
                assert!(pol.contains("# Mukade system"));
            } else {
                assert!(pol.trim().is_empty(), "{pol}");
            }
        }
        nothing_planned(&root);
    }
}
fn kinds_of(plan: &Value) -> Vec<String> {
    plan["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["kind"].as_str().unwrap().to_owned())
        .collect()
}
fn nothing_planned(root: &Path) {
    let plan = request(root, "plan", json!({})).unwrap();
    assert_eq!(
        (&plan["operations"], &plan["blockers"]),
        (&json!([]), &json!([])),
        "{plan}"
    );
}
