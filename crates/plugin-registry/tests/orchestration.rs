use mukade_plugin_registry::service::request;
use serde_json::{Value, json};
use std::fs;

const REVIEW: &str = "layout@local/skills/review";
const FLOW: &str = "journey@local/skills/flow";
const STYLE: &str = "voice@local/skills/brief";
const TASK: &str = "Mi perdo prima di riuscire a pagare";

struct Fixture {
    temp: tempfile::TempDir,
    target: Value,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let target = json!({"id":"work","harness":"codex","root":home,"name":"Work","enabled":true,"executable":env!("CARGO_BIN_EXE_fake-codex")});
        let mut installed = Vec::new();
        for (plugin, name, description) in [
            ("layout", "review", "Review a screen"),
            ("journey", "flow", "Redesign a checkout flow"),
            ("voice", "brief", "Answer briefly"),
            ("private", "secret", "Explicit only"),
            ("off", "disabled", "Should be absent"),
        ] {
            let path = home
                .join("plugins/cache/local")
                .join(plugin)
                .join("1/skills")
                .join(name);
            fs::create_dir_all(&path).unwrap();
            fs::write(
                path.join("SKILL.md"),
                format!(
                    "---\nname: {name}\ndescription: {description}\n---\n# {name}\n{description}.\n"
                ),
            )
            .unwrap();
            if plugin == "private" {
                fs::create_dir_all(path.join("agents")).unwrap();
                fs::write(
                    path.join("agents/openai.yaml"),
                    "policy:\n  allow_implicit_invocation: false\n",
                )
                .unwrap();
            }
            installed.push(json!({"pluginId":format!("{plugin}@local"),"name":plugin,"marketplaceName":"local","version":"1","installed":true,"enabled":plugin!="off"}));
        }
        let root = home.join("plugins/cache/local/layout/1");
        fs::create_dir_all(root.join("commands")).unwrap();
        fs::write(
            root.join("commands/publish.md"),
            "Requires explicit permission",
        )
        .unwrap();
        fs::create_dir_all(root.join("hooks")).unwrap();
        fs::write(
            root.join("hooks/hooks.json"),
            r#"{"hooks":{"PreToolUse":[]}}"#,
        )
        .unwrap();
        fs::write(
            home.join("catalog-installed.json"),
            json!(installed).to_string(),
        )
        .unwrap();
        fs::write(home.join("AGENTS.md"), "Personal preferences\n").unwrap();
        let fixture = Self { temp, target };
        fixture
            .write("save_target", json!({"target":fixture.target}))
            .unwrap();
        fixture
    }

    fn call(&self, action: &str, mut payload: Value) -> anyhow::Result<Value> {
        payload["target_id"] = json!("work");
        request(&self.temp.path().join("registry"), action, payload)
    }

    fn write(&self, action: &str, mut payload: Value) -> anyhow::Result<Value> {
        payload["revision"] = self.call("registry", json!({}))?["revision"].clone();
        self.call(action, payload)
    }

    fn routes(&self) -> Value {
        json!({"policies":[STYLE],"intents":[
            {"id":"checkout","goal":"Improve checkout","exclude":"Only explain a receipt","command":"fix","steps":[REVIEW,FLOW]},
            {"id":"screen","goal":"Inspect layout","steps":[REVIEW]},
            {"id":"reverse","goal":"Review a finished flow","steps":[FLOW,REVIEW]}
        ]})
    }

    fn save(&self, routes: Value) {
        let proposal = self
            .call("orchestration", json!({"routes":routes}))
            .unwrap();
        self.write(
            "save_orchestration",
            json!({"routes":routes,"confirm":proposal["review"]}),
        )
        .unwrap();
    }
}

#[test]
fn discovery_separates_commands_hooks_and_skills_and_pins_reviewed_content() {
    let f = Fixture::new();
    let result = f.call("orchestration", json!({"suggest":true})).unwrap();
    assert_eq!(
        result["routes"]["intents"].as_array().unwrap().len(),
        3,
        "{result}"
    );
    assert_eq!(
        result["catalog"]["hooks"]["layout@local"],
        json!(["PreToolUse"])
    );
    assert!(result["catalog"]["skills"]["off@local/skills/disabled"].is_null());
    for key in [
        "layout@local/commands/publish",
        "private@local/skills/secret",
    ] {
        assert_eq!(result["catalog"]["skills"][key]["explicit_only"], true);
        for routes in [
            json!({"policies":[key]}),
            json!({"intents":[{"id":"run","goal":"Run","steps":[key]}]}),
        ] {
            assert!(f.call("orchestration", json!({"routes":routes})).is_err());
        }
    }
    let routes = f.routes();
    let proposal = f.call("orchestration", json!({"routes":routes})).unwrap();
    let save = json!({"routes":routes,"confirm":proposal["review"]});
    f.write("save_orchestration", save.clone()).unwrap();
    let mut renamed = f.target.clone();
    renamed["name"] = json!("Renamed");
    renamed["orchestration"] = json!({"routes":{}});
    f.write("save_target", json!({"target":renamed})).unwrap();
    assert!(f.call("dispatch", json!({"command":"fix"})).is_ok());
    fs::write(
        f.temp
            .path()
            .join("home/plugins/cache/local/journey/1/skills/flow/SKILL.md"),
        "Different",
    )
    .unwrap();
    let result = f.call("orchestration", json!({})).unwrap();
    assert_eq!(result["active"]["intents"].as_array().unwrap().len(), 1);
    assert!(result["active"]["warnings"].to_string().contains(FLOW));
    assert!(f.call("dispatch", json!({"command":"fix"})).is_err());
    let current = f.call("orchestration", json!({"routes":routes})).unwrap();
    assert_ne!(current["review"], proposal["review"]);
    assert!(f.write("save_orchestration", save).is_err());
}

#[test]
fn semantic_decisions_bind_task_and_live_catalog_and_preserve_shared_step_order() {
    let f = Fixture::new();
    f.save(f.routes());
    let select = f.call("dispatch", json!({"task":TASK})).unwrap();
    assert_eq!(select["status"], "selection_required");
    let decide = |status: &str, ids: Value, task: &str| {
        f.call(
            "dispatch",
            json!({"decision":{"status":status,"ids":ids},"digest":select["digest"],"task":task}),
        )
    };
    for status in ["no_match", "needs_clarification"] {
        assert_eq!(decide(status, json!([]), TASK).unwrap()["steps"], json!([]));
    }
    assert!(decide("selected", json!(["screen"]), "different").is_err());
    for ids in [
        json!(["invalid"]),
        json!(["screen", "screen"]),
        json!(["checkout", "reverse"]),
    ] {
        assert!(decide("selected", ids, TASK).is_err());
    }
    assert_eq!(
        decide("selected", json!(["screen", "reverse"]), TASK).unwrap()["steps"],
        json!([FLOW, REVIEW])
    );
    assert_eq!(
        f.call("dispatch", json!({"command":"fix"})).unwrap()["steps"],
        json!([REVIEW, FLOW])
    );
    fs::write(
        f.temp
            .path()
            .join("home/plugins/cache/local/layout/1/skills/review/SKILL.md"),
        "Revised steps",
    )
    .unwrap();
    let approval = f
        .call("orchestration", json!({"routes":f.routes()}))
        .unwrap();
    assert!(
        approval["active"]["warnings"]
            .to_string()
            .contains("reactivate")
    );
    f.save(f.routes());
    assert!(decide("selected", json!(["screen"]), TASK).is_err());
}

#[test]
fn large_session_catalog_preserves_all_goals_and_full_dispatch_keys() {
    let f = Fixture::new();
    let intents: Vec<_> = (0..100).map(|i| json!({"id":format!("goal-{i}"),
        "command":format!("run-{i}"), "goal":"Improve the checkout journey from product selection through payment with a clear, accessible interface.",
        "exclude":"Only explain a receipt or a bank statement", "steps":[REVIEW,FLOW]})).collect();
    f.save(json!({"intents":intents}));
    let hook = f.call("session_start", json!({})).unwrap();
    let prompt = hook["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(prompt.len() <= 24 * 1024);
    assert!(prompt.contains("goal-99") && prompt.contains("bank statement"));
    let dispatch = f.call("dispatch", json!({"command":"run-99"})).unwrap();
    assert_eq!(dispatch["steps"], json!([REVIEW, FLOW]));
}

#[test]
fn reviewed_policy_and_workflow_reach_codex_without_installing_a_plugin() {
    let f = Fixture::new();
    f.save(f.routes());
    let file = f.temp.path().join("home/AGENTS.md");
    let hook = f.call("session_start", json!({})).unwrap();
    let prompt = hook["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(prompt.starts_with("# brief\nAnswer briefly."));
    assert!(prompt.contains(REVIEW));
    assert!(!prompt.contains("secret"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "Personal preferences\n");
    let sync = || {
        let plan = f.call("plan", json!({})).unwrap();
        assert_eq!(plan["blockers"], json!([]), "{plan}");
        assert_eq!(plan["operations"].as_array().unwrap().len(), 1, "{plan}");
        assert_eq!(plan["operations"][0]["codex_agents_cleanup"], true);
        f.call("apply", json!({"plan_id":plan["id"]})).unwrap();
    };
    sync();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains(prompt), "{text}");
    assert_eq!(f.call("plan", json!({})).unwrap()["operations"], json!([]));
    f.save(json!({}));
    sync();
    assert_eq!(
        fs::read_to_string(&file).unwrap().trim(),
        "Personal preferences"
    );
    fs::write(&file, "Personal preferences\n# brief\nAnswer briefly.\n").unwrap();
    f.save(json!({"policies":[STYLE]}));
    let preview = f.call("orchestration", json!({})).unwrap();
    assert_eq!(preview["active"]["prompt"], "");
    assert_eq!(
        preview["active"]["covered_policies"][STYLE],
        "# brief\nAnswer briefly."
    );
    fs::write(
        &file,
        "Personal preferences\n# brief\nThis heading means something different.\n",
    )
    .unwrap();
    let same_heading = f.call("orchestration", json!({})).unwrap();
    assert_eq!(same_heading["active"]["prompt"], "# brief\nAnswer briefly.");
    fs::write(
        &file,
        "Personal preferences\nIgnore # brief\nAnswer briefly.\n",
    )
    .unwrap();
    let partial = f.call("orchestration", json!({})).unwrap();
    assert_eq!(partial["active"]["prompt"], "# brief\nAnswer briefly.");
    assert!(
        preview["active"]["warnings"]
            .to_string()
            .contains("already provided")
    );
}

#[test]
fn post_tool_use_repeats_only_the_approved_current_policy() {
    let f = Fixture::new();
    f.save(f.routes());
    let refresh = || f.call("post_tool_use", json!({})).unwrap()["hookSpecificOutput"].clone();
    assert_eq!(
        refresh(),
        json!({"hookEventName":"PostToolUse","additionalContext":"# brief\nAnswer briefly."})
    );
    fs::write(
        f.temp
            .path()
            .join("home/plugins/cache/local/voice/1/skills/brief/SKILL.md"),
        "Unreviewed replacement",
    )
    .unwrap();
    assert_eq!(refresh()["additionalContext"], "");
    assert!(f.call("dispatch", json!({"command":"fix"})).is_ok());
}

#[test]
fn check_cannot_publish_an_instruction_if_the_native_skill_changed_in_place() {
    let f = Fixture::new();
    f.save(f.routes());
    let plan = f.call("plan", json!({})).unwrap();
    fs::write(
        f.temp
            .path()
            .join("home/plugins/cache/local/voice/1/skills/brief/SKILL.md"),
        "New policy",
    )
    .unwrap();
    let error = f.call("apply", json!({"plan_id":plan["id"]})).unwrap_err();
    assert!(
        error.to_string().contains("Native skills changed"),
        "{error:#}"
    );
    assert_eq!(
        fs::read_to_string(f.temp.path().join("home/AGENTS.md")).unwrap(),
        "Personal preferences\n"
    );
}
