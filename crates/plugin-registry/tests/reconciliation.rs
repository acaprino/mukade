//! Exercise the same public request path as desktop and CLI, with real profile files.
use mukade_plugin_registry::request;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn write(path: &Path, value: Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, value.to_string()).unwrap();
}
fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}
fn package(dir: &Path, name: &str, version: &str) {
    write(
        &dir.join("package.json"),
        json!({"name":name,"version":version,"pi":{}}),
    );
}

struct List {
    _tmp: tempfile::TempDir,
    data: PathBuf,
    source: PathBuf,
    profile: PathBuf,
}
impl List {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("registry");
        let source = tmp.path().join("source");
        let profile = tmp.path().join("profile");
        fs::create_dir(&profile).unwrap();
        let list = Self {
            _tmp: tmp,
            data,
            source,
            profile,
        };
        list.edit("settings", json!({"auto_sync":true}));
        list
    }
    fn call(&self, action: &str, args: Value) -> Value {
        request(&self.data, action, args).unwrap()
    }
    fn edit(&self, action: &str, mut args: Value) -> Value {
        args["revision"] = self.call("registry", json!({}))["revision"].clone();
        self.call(action, args)
    }
    fn target(&self, id: &str, kind: &str, path: &Path) -> Value {
        self.edit("save_target",json!({"target":{"id":id,"name":id,"harness":kind,"root":path,"enabled":true,"executable":""}}))
    }
    fn add(&self, extra: Value, adopt: Value) {
        let mut plugin = json!({"id":"row","name":"Row","policy":"head","source":self.source,"targets":["a"],"distributions":[]});
        plugin
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        self.edit("save_plugin", json!({"plugin":plugin,"adopt":adopt}));
    }
    fn sync(&self) -> Value {
        self.call("sync_now", json!({"automatic":true}))
    }
    fn pi(&self) {
        self.target("a", "pi", &self.profile);
    }
    fn installed(&self) -> PathBuf {
        PathBuf::from(
            read(&self.profile.join("settings.json"))["packages"][0]
                .as_str()
                .unwrap(),
        )
    }
}

#[test]
fn missing_pi_registrations_need_resource_review_even_for_an_old_receipt() {
    for observation in ["legacy", "legacy-empty", "check", "snapshot"] {
        let legacy = observation.starts_with("legacy");
        let list = List::new();
        list.pi();
        package(&list.source, "alpha", "1");
        list.add(json!({}), Value::Null);
        assert_eq!(list.sync()["applied"], 1);
        let original = list.installed();
        let cfg = list.profile.join("settings.json");
        let entry = json!({"source":original,"extensions":[],"prompts":["keep.md"]});
        write(&cfg, json!({"packages":[entry],"theme":"dark"}));
        if legacy {
            let file = list.data.join("receipts.json");
            let mut receipts = read(&file);
            for record in receipts.as_object_mut().unwrap().values_mut() {
                if observation == "legacy-empty" {
                    record.as_object_mut().unwrap().remove("pi_autoload_known");
                } else {
                    record.as_object_mut().unwrap().remove("pi_filters");
                }
            }
            write(&file, receipts);
        } else if observation == "snapshot" {
            list.call("snapshot", json!({}));
        } else {
            let checked = list.call("check", json!({}));
            assert_eq!(checked["plan"]["operations"], json!([]));
        }
        let empty = json!({"packages":[],"theme":"dark"});
        write(&cfg, empty.clone());
        list.sync();
        assert_eq!(read(&cfg), empty);
        let plan = list.call("plan", json!({}));
        let op = &plan["operations"][0];
        let filters = json!({"extensions":[],"prompts":["keep.md"]});
        assert_eq!(op["replaces_existing"], true);
        assert_eq!(
            op["pi_review"]["filters"],
            if legacy { Value::Null } else { filters.clone() }
        );
        let mut approval = json!({"plan_id":plan["id"],"confirm_replacements":1});
        assert!(request(&list.data, "apply", approval.clone()).is_err());
        approval["pi_restores"] =
            json!([{"target_id":"a","plugin_id":"row","filters":{"source":"elsewhere"}}]);
        assert!(request(&list.data, "apply", approval.clone()).is_err());
        approval["pi_restores"][0]["filters"] = filters;
        write(&cfg, json!({"packages":[entry],"theme":"light"}));
        assert!(request(&list.data, "apply", approval.clone()).is_err());
        assert_eq!(read(&cfg)["theme"], "light");
        write(&cfg, empty);
        approval["plan_id"] = list.call("plan", json!({}))["id"].clone();
        assert_eq!(list.call("apply", approval)["applied"], 1);
        assert_eq!(read(&cfg), json!({"packages":[entry],"theme":"dark"}));
        package(&list.source, "alpha", "2");
        assert_eq!(list.sync()["applied"], 1);
        assert_eq!(read(&cfg)["packages"][0]["extensions"], json!([]));
        write(&cfg, json!({"packages":[]}));
        list.sync();
        assert_eq!(read(&cfg)["packages"], json!([]));
    }
}

#[test]
fn disabled_pi_autoload_survives_observation_review_and_update() {
    for filters in [
        json!({"autoload":false}),
        json!({"autoload":false,"skills":["+turni"]}),
    ] {
        let list = List::new();
        list.pi();
        package(&list.source, "alpha", "1");
        list.add(json!({}), Value::Null);
        list.sync();
        let cfg = list.profile.join("settings.json");
        let mut entry = filters.clone();
        entry["source"] = json!(list.installed());
        write(&cfg, json!({"packages":[entry]}));
        let observed = list.call("check", json!({}));
        assert_eq!(
            observed["snapshot"]["inventory"][0]["plugins"][0]["filtered_skills"],
            true
        );
        write(&cfg, json!({"packages":[]}));
        assert_eq!(list.sync()["applied"], 0);
        let plan = list.call("plan", json!({}));
        assert_eq!(plan["operations"][0]["pi_review"]["filters"], filters);
        let mut approval = json!({"plan_id":plan["id"],"confirm_replacements":1,
            "pi_restores":[{"target_id":"a","plugin_id":"row","filters":{"autoload":true}}]});
        assert!(request(&list.data, "apply", approval.clone()).is_err());
        assert_eq!(read(&cfg)["packages"], json!([]));
        approval["pi_restores"][0]["filters"] = filters;
        assert_eq!(list.call("apply", approval)["applied"], 1);
        assert_eq!(read(&cfg)["packages"], json!([entry]));
        package(&list.source, "alpha", "2");
        assert_eq!(list.sync()["applied"], 1);
        assert_eq!(read(&cfg)["packages"][0]["autoload"], false);
    }
}

#[test]
fn pi_specifiers_never_fall_through_to_local_folders_or_github_shorthand() {
    let list = List::new();
    list.pi();
    for source in [
        "npm:alpha",
        "npm:@qa/orari@latest",
        "npm:../orari@1.2.3",
        "git:github.com/org/repo@main",
        "git:user@github.com/org/repo@1111111111111111111111111111111111111111",
    ] {
        let plugin = json!({"id":"row","name":"Row","policy":"stable","source":source,"targets":["a"],"distributions":[]});
        let revision = list.call("registry", json!({}))["revision"].clone();
        assert!(
            request(
                &list.data,
                "save_plugin",
                json!({"revision":revision,"plugin":plugin})
            )
            .is_err(),
            "{source}"
        );
    }
    for source in [
        "npm:@qa/orari@1.0.0",
        "git:github.com/qa/orari@1111111111111111111111111111111111111111",
    ] {
        list.add(json!({"source":source}), Value::Null);
        assert_eq!(
            list.call("registry", json!({}))["plugins"][0]["source"],
            source
        );
    }
}

#[test]
fn an_unfiltered_pi_registration_follows_the_automatic_restore_setting() {
    let list = List::new();
    list.pi();
    package(&list.source, "orari", "1");
    list.add(json!({}), Value::Null);
    list.sync();
    let cfg = list.profile.join("settings.json");
    let original = read(&cfg);
    write(&cfg, json!({"packages":[]}));
    list.edit(
        "settings",
        json!({"auto_sync":true,"auto_restore":false,"auto_install_update":true}),
    );
    list.sync();
    assert_eq!(read(&cfg)["packages"], json!([]));
    list.edit(
        "settings",
        json!({"auto_sync":true,"auto_restore":true,"auto_install_update":false}),
    );
    list.sync();
    assert_eq!(read(&cfg), original);
}

#[test]
fn restoring_a_different_pi_build_requires_both_automatic_permissions() {
    let list = List::new();
    list.pi();
    package(&list.source, "orari", "1");
    list.add(json!({}), Value::Null);
    list.sync();
    let cfg = list.profile.join("settings.json");
    write(&cfg, json!({"packages":[]}));
    // Even a repack under the same version changes the code Pi would run.
    fs::write(list.source.join("new.js"), "export default 2").unwrap();
    for (version, restore, update) in [("1", true, false), ("2", true, false), ("2", false, true)] {
        package(&list.source, "orari", version);
        list.edit(
            "settings",
            json!({"auto_sync":true,"auto_restore":restore,"auto_install_update":update}),
        );
        assert_eq!(list.sync()["applied"], 0);
        assert_eq!(read(&cfg)["packages"], json!([]));
    }
    list.edit(
        "settings",
        json!({"auto_sync":true,"auto_restore":true,"auto_install_update":true}),
    );
    assert_eq!(list.sync()["applied"], 1);
    assert_eq!(read(&list.installed().join("package.json"))["version"], "2");
}

#[test]
fn a_refused_pi_plan_remembers_external_filters_and_never_chooses_between_duplicates() {
    let list = List::new();
    list.pi();
    package(&list.source, "orari", "1");
    list.add(json!({}), Value::Null);
    list.sync();
    let cfg = list.profile.join("settings.json");
    let original = list.installed();
    package(&list.source, "orari", "2");
    let plan = list.call("check", json!({}))["plan"].clone();
    let filtered = json!({"source":original,"extensions":[]});
    write(&cfg, json!({"packages":[filtered]}));
    assert!(request(&list.data, "apply", json!({"plan_id":plan["id"]})).is_err());
    let duplicate = json!({"packages":[filtered,original]});
    write(&cfg, duplicate.clone());
    list.sync();
    assert_eq!(read(&cfg), duplicate);
    write(&cfg, json!({"packages":[]}));
    list.sync();
    assert_eq!(read(&cfg)["packages"], json!([]));
    assert_eq!(
        list.call("plan", json!({}))["operations"][0]["pi_review"]["filters"],
        json!({"extensions":[]})
    );
}

#[test]
fn a_manual_build_cannot_impersonate_a_pinned_pi_source() {
    let list = List::new();
    list.pi();
    package(&list.source, "unrelated", "1.0.0");
    list.add(json!({"source":"npm:@qa/orari@1.0.0","distributions":[{"harness":"pi","path":list.source,"version":"1.0.0"}]}), Value::Null);
    let plan = list.call("plan", json!({}));
    assert_eq!(plan["operations"], json!([]));
    assert!(!plan["blockers"].as_array().unwrap().is_empty());
}

#[test]
fn a_pinned_pi_package_requires_adopting_an_existing_declaration_and_keeps_its_filters() {
    for existing in ["npm:@qa/orari@latest", "./orari", "orari"] {
        let list = List::new();
        list.pi();
        package(&list.source, "@qa/orari", "2.0.0");
        package(&list.profile.join("orari"), "@qa/orari", "1.0.0");
        let cfg = list.profile.join("settings.json");
        write(
            &cfg,
            json!({"packages":[{"source":existing,"extensions":[],"autoload":false}]}),
        );
        let digest = mukade_plugin_registry::artifact_digest(&list.source).unwrap();
        let cached = list.data.join("sources/npm").join(&digest);
        package(&cached, "@qa/orari", "2.0.0");
        let source = json!({"source":"npm:@qa/orari@2.0.0","policy":"pinned","pinned_version":"2.0.0",
            "upstream_revision":digest,"upstream_version":"2.0.0","resolved_source":cached,
            "distributions":[{"harness":"pi","origin":"native","path":cached,"name":"@qa/orari",
                "version":"2.0.0","source_revision":digest,"source_digest":digest}]});
        list.add(source.clone(), Value::Null);
        if existing == "orari" {
            let manifest = list.profile.join("orari/package.json");
            fs::write(&manifest, "{").unwrap();
            let invalid = list.call("plan", json!({}));
            assert_eq!(invalid["operations"], json!([]));
            assert!(invalid["blockers"].to_string().contains("package.json"));
            package(&list.profile.join("orari"), "@qa/orari", "1.0.0");
        }
        let blocked = list.call("plan", json!({}));
        assert_eq!(blocked["operations"], json!([]));
        assert_eq!(blocked["blocked"][0]["native_id"], existing);
        list.add(source, json!({"target_id":"a","native_id":existing}));
        let plan = list.call("plan", json!({}));
        assert_eq!(plan["operations"][0]["pi_source"]["pin"], "2.0.0");
        assert_eq!(
            list.call("apply", json!({"plan_id":plan["id"]}))["applied"],
            1
        );
        let items = read(&cfg)["packages"].clone();
        assert_eq!(items.as_array().unwrap().len(), 1);
        assert_eq!(items[0]["extensions"], json!([]));
        assert_eq!(items[0]["autoload"], false);
        assert_ne!(items[0]["source"], existing);
        assert_eq!(list.call("plan", json!({}))["operations"], json!([]));
        list.add(json!({"source":"npm:@qa/orari@3.0.0"}), Value::Null);
        let reinstall = list.call("plan", json!({"reinstall":"row","plugin_id":"row"}));
        assert_eq!(
            reinstall["operations"][0]["pi_source"]["source"],
            "npm:@qa/orari@2.0.0"
        );
    }
}

#[test]
fn nested_listing_cannot_supply_a_variant_or_files_to_its_parent() {
    let list = List::new();
    list.pi();
    write(
        &list.source.join(".claude-plugin/marketplace.json"),
        json!({"plugins":[
            {"name":"alpha","source":"./"},{"name":"beta","source":"./beta"}
        ]}),
    );
    write(
        &list.source.join(".claude-plugin/plugin.json"),
        json!({"name":"alpha","version":"1"}),
    );
    package(&list.source.join("beta/adapters/pi"), "beta", "1");
    list.add(json!({"store_plugin":"alpha"}), Value::Null);
    let first = list.sync();
    assert_eq!(
        first["registry"]["plugins"][0]["distributions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(!list.profile.join("settings.json").exists());
    package(&list.source, "alpha", "1");
    assert_eq!(list.sync()["applied"], 1);
    assert!(!list.installed().join("beta").exists());
    assert_eq!(
        read(&list.installed().join("package.json"))["name"],
        "alpha"
    );
}

#[test]
fn direct_plugin_stays_direct_when_a_catalog_appears() {
    let list = List::new();
    list.pi();
    package(&list.source, "alpha", "1");
    list.add(json!({}), Value::Null);
    assert_eq!(list.sync()["applied"], 1);
    package(&list.source.join("beta"), "beta", "2");
    write(
        &list.source.join(".claude-plugin/marketplace.json"),
        json!({"plugins":[{"name":"beta","source":"./beta"}]}),
    );
    package(&list.source, "alpha", "3");
    let next = list.sync();
    let row = &next["registry"]["plugins"][0];
    assert_eq!(row["selection"], "direct");
    assert!(row["store_plugin"].is_null());
    let manifest = read(&list.installed().join("package.json"));
    assert_eq!(manifest["name"], "alpha");
    assert_eq!(manifest["version"], "3");
    package(&list.source, "unexpected", "4");
    let refused = list.sync();
    assert!(refused["registry"]["plugins"][0]["source_error"].is_string());
    assert_eq!(read(&list.installed().join("package.json")), manifest);
}

#[test]
fn full_and_scoped_plans_protect_the_same_unowned_installation() {
    let list = List::new();
    list.pi();
    package(&list.source, "alpha", "1");
    list.add(json!({}), Value::Null);
    assert_eq!(list.sync()["applied"], 1);
    list.edit("remove_plugin", json!({"id":"row"}));
    list.add(json!({"id":"different"}), Value::Null);
    let full = list.call("check", json!({}));
    let single = list.call("plan", json!({"plugin_id":"different","target_id":"a"}));
    assert_eq!(full["plan"]["operations"], json!([]));
    assert_eq!(single["blockers"], full["plan"]["blockers"]);
    assert!(!single["blockers"].as_array().unwrap().is_empty());
    assert_eq!(list.sync()["inventory"][0]["plugins"][0]["managed"], false);
}

#[test]
fn unowned_disabled_bundle_is_never_passed_to_the_native_installer() {
    let list = List::new();
    list.target("a", "deepseek", &list.profile);
    let profile = list.profile.join("profiles/tui");
    write(
        &profile.join("package.json"),
        json!({"dependencies":{"demo":"1"},"dsh":{"profile":{"bundles":[]}}}),
    );
    for (dir, version) in [
        (profile.join("node_modules/demo"), "1"),
        (list.source.clone(), "2"),
    ] {
        write(
            &dir.join("package.json"),
            json!({"name":"demo","version":version,"dsh":{"bundle":{"patch":"./layer.yml"}}}),
        );
    }
    list.add(json!({}), Value::Null);
    let answer = list.sync();
    assert_eq!(answer["sync"]["plan"]["operations"], json!([]));
    assert_eq!(answer["sync"]["plan"]["blocked"][0]["plugin_id"], "row");
    assert!(answer["failures"].is_null());
}

#[test]
fn editing_the_profile_root_does_not_transfer_an_adoption() {
    let list = List::new();
    let second = list.profile.with_file_name("second");
    for (p, name) in [(&list.profile, "alpha"), (&second, "unrelated")] {
        write(&p.join("settings.json"), json!({"packages":["./local"]}));
        package(&p.join("local"), name, "1");
    }
    list.pi();
    let local = list.profile.join("local");
    list.add(
        json!({"source":local}),
        json!({"target_id":"a","native_id":"./local"}),
    );
    package(&local, "alpha", "2");
    let next = list.target("a", "pi", &second);
    assert_eq!(next["inventory"][0]["plugins"][0]["managed"], false);
    list.sync();
    assert_eq!(
        read(&second.join("settings.json"))["packages"][0],
        "./local"
    );
    assert_eq!(
        read(&second.join("local/package.json"))["name"],
        "unrelated"
    );
}

#[test]
fn changed_files_are_detected_and_repaired_without_touching_other_profiles() {
    let list = List::new();
    list.pi();
    let second = list.profile.with_file_name("second");
    fs::create_dir(&second).unwrap();
    list.target("b", "pi", &second);
    package(&list.source, "alpha", "1");
    fs::write(list.source.join("tool.js"), "original").unwrap();
    list.add(json!({"targets":["a","b"]}), Value::Null);
    assert_eq!(list.sync()["applied"], 2);
    let old = list.installed();
    let other = PathBuf::from(
        read(&second.join("settings.json"))["packages"][0]
            .as_str()
            .unwrap(),
    );
    assert_ne!(old, other);
    fs::write(old.join("tool.js"), "changed").unwrap();
    assert_eq!(
        fs::read_to_string(other.join("tool.js")).unwrap(),
        "original"
    );
    let plan = list.call("check", json!({}))["plan"].clone();
    assert_eq!(plan["operations"].as_array().unwrap().len(), 1);
    assert_eq!(plan["operations"][0]["target_id"], "a");
    assert_eq!(plan["operations"][0]["kind"], "update");
    // Even the repair copy can be rebuilt from a verified source.
    let cached = Path::new(plan["operations"][0]["artifact"]["path"].as_str().unwrap());
    fs::write(cached.join("runtime.json"), "{}").unwrap();
    let repair = list.call(
        "plan",
        json!({"plugin_id":"row","target_id":"a","reinstall":"row"}),
    );
    assert_eq!(repair["operations"][0]["kind"], "reinstall", "{repair}");
    assert_eq!(
        list.call("apply", json!({"plan_id":repair["id"]}))["applied"],
        1
    );
    assert_eq!(
        fs::read_to_string(list.installed().join("tool.js")).unwrap(),
        "original"
    );
    assert!(!list.installed().join("runtime.json").exists());
    assert_eq!(
        list.call("check", json!({}))["plan"]["operations"],
        json!([])
    );
}

#[test]
fn opencode_updates_preserve_options_without_copying_private_configuration() {
    let list = List::new();
    list.target("a", "opencode", &list.profile);
    let config = list.profile.join("opencode.json");
    write(
        &config,
        json!({"plugins":[{"source":"./local","options":{"color":"cyan"}}],"provider":{"token":"private-marker"}}),
    );
    write(
        &list.profile.join("local/package.json"),
        json!({"name":"alpha","version":"1","opencode":{}}),
    );
    write(
        &list.source.join("package.json"),
        json!({"name":"alpha","version":"2","opencode":{}}),
    );
    list.add(json!({}), json!({"target_id":"a","native_id":"./local"}));
    assert_eq!(list.sync()["applied"], 1);
    let cfg = read(&config);
    assert_eq!(cfg["plugins"][0]["options"]["color"], "cyan");
    assert!(
        cfg["plugins"][0]["source"]
            .as_str()
            .unwrap()
            .starts_with("file:")
    );
    assert_eq!(cfg["provider"]["token"], "private-marker");
    assert!(!list.data.join("recovery").exists());
}

#[test]
fn an_offline_profile_does_not_prevent_registering_a_different_one() {
    let list = List::new();
    list.pi();
    let second = list.profile.with_file_name("new");
    fs::rename(&list.profile, &second).unwrap();
    assert_eq!(
        list.target("b", "pi", &second)["registry"]["targets"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[cfg(unix)]
#[test]
fn unrelated_symlinks_are_ignored_and_executable_changes_are_applied() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let list = List::new();
    list.pi();
    let selected = list.source.join("alpha");
    package(&selected, "alpha", "1");
    package(&list.source.join("beta"), "beta", "1");
    write(
        &list.source.join(".claude-plugin/marketplace.json"),
        json!({"plugins":[{"name":"alpha","source":"./alpha"},{"name":"beta","source":"./beta"}]}),
    );
    symlink("package.json", list.source.join("beta/link")).unwrap();
    let script = selected.join("hook");
    fs::write(&script, "hook").unwrap();
    list.add(json!({"store_plugin":"alpha"}), Value::Null);
    assert_eq!(list.sync()["applied"], 1);
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(list.sync()["applied"], 1);
    assert_eq!(
        fs::metadata(list.installed().join("hook"))
            .unwrap()
            .permissions()
            .mode()
            & 0o111,
        0o111
    );
    symlink("hook", selected.join("link")).unwrap();
    assert!(list.sync()["registry"]["plugins"][0]["source_error"].is_string());
}

#[test]
fn legacy_pi_profile_moves_off_the_shared_cache_on_the_next_sync() {
    let list = List::new();
    list.pi();
    package(&list.source, "alpha", "1");
    list.add(json!({}), Value::Null);
    assert_eq!(list.sync()["applied"], 1);
    let path = list.data.join("receipts.json");
    let mut receipts = read(&path);
    let receipt = receipts
        .as_object_mut()
        .unwrap()
        .values_mut()
        .next()
        .unwrap();
    let cache = receipt["path"].clone();
    receipt["native_id"] = cache.clone();
    receipt.as_object_mut().unwrap().remove("profile");
    write(&path, receipts);
    write(
        &list.profile.join("settings.json"),
        json!({"packages":[cache]}),
    );
    assert_eq!(list.sync()["applied"], 1);
    assert!(list.installed().starts_with(list.data.join("installed")));
    assert_eq!(list.sync()["sync"]["plan"]["operations"], json!([]));
}

#[test]
fn legacy_relative_local_source_keeps_its_resolved_folder() {
    let list = List::new();
    list.pi();
    package(&list.source, "alpha", "1");
    list.add(json!({}), Value::Null);
    let mut registry = list.sync()["registry"].clone();
    registry["plugins"][0]["source"] = json!("account/plugin");
    write(&list.data.join("registry.json"), registry);
    package(&list.source, "alpha", "2");
    let updated = list.sync();
    assert_eq!(updated["applied"], 1);
    assert_eq!(
        updated["registry"]["plugins"][0]["source"],
        json!(list.source.canonicalize().unwrap())
    );
}

#[test]
fn a_tray_request_needs_both_settings_at_the_time_of_the_write() {
    let list = List::new();
    list.pi();
    package(&list.source, "test-tray", "1.0.0");
    list.add(json!({}), Value::Null);
    let background = || list.call("sync_now", json!({"automatic":true,"background":true}));
    background();
    assert!(!list.profile.join("settings.json").exists());
    list.edit(
        "settings",
        json!({"auto_sync":false,"background_sync":true}),
    );
    background();
    assert!(!list.profile.join("settings.json").exists());
    list.edit("settings", json!({"auto_sync":true,"background_sync":true}));
    background();
    assert!(list.installed().is_dir());
}

#[test]
fn consecutive_codex_adoptions_verify_local_copies_without_restarting_the_cli() {
    let list = List::new();
    let home = &list.profile;
    let mut catalog = vec![];
    for name in ["pdf", "documents", "slides"] {
        let folder = home.join("plugins/cache/catalog").join(name).join("1");
        write(
            &folder.join(".codex-plugin/plugin.json"),
            json!({"name":name,"version":"1"}),
        );
        catalog.push(json!({"pluginId":format!("{name}@catalog"), "name":name,
            "marketplaceName":"catalog", "version":"1", "enabled":true}));
    }
    let installed = home.join("catalog-installed.json");
    write(&installed, json!(catalog));
    list.edit(
        "save_target",
        json!({"target":{"id":"a","name":"Codex","harness":"codex",
        "enabled":true,"root":home,"executable":env!("CARGO_BIN_EXE_fake-codex")}}),
    );
    let scan = list.call("scan", json!({}));
    let add = |index: usize, id: &str| {
        let shown = &scan["inventory"][0]["plugins"][index];
        request(
            &list.data,
            "save_plugin",
            json!({
                "revision":list.call("registry", json!({}))["revision"],
                "plugin":{"id":id,"name":id,"policy":"pinned","pinned_version":"1",
                    "source":shown["path"],"targets":["a"],
                    "distributions":[{"harness":"codex","version":"1","path":shown["path"]}]},
                "adopt":{"target_id":"a","native_id":shown["id"],"path":shown["path"],"version":"1"}
            }),
        )
    };

    // A native list would now fail. The same complete inventory serves both
    // saves, but ownership must reflect the receipts written between them.
    let failure = home.join("fail-list");
    fs::write(&failure, "unexpected listing").unwrap();
    let first = add(0, "pdf").unwrap();
    assert_eq!(first["inventory"][0]["plugins"][0]["registry_id"], "pdf");
    assert!(
        add(0, "other")
            .unwrap_err()
            .to_string()
            .contains("already belongs")
    );
    let second = add(1, "documents").unwrap();
    assert_eq!(
        second["inventory"][0]["plugins"][1]["registry_id"],
        "documents"
    );
    let receipts = read(&list.data.join("receipts.json"));
    assert_eq!(receipts.as_object().unwrap().len(), 2);
    let path = Path::new(
        first["inventory"][0]["plugins"][0]["path"]
            .as_str()
            .unwrap(),
    );
    assert_eq!(
        receipts[r#"["a","pdf"]"#]["digest"],
        mukade_plugin_registry::artifact_digest(path).unwrap()
    );

    // An external profile change invalidates the shortcut even if all the
    // version folders still exist. A failed scan must not confer ownership.
    fs::write(
        home.join("config.toml"),
        "[plugins.\"slides@catalog\"]\nenabled = false\n",
    )
    .unwrap();
    assert!(
        add(2, "slides")
            .unwrap_err()
            .to_string()
            .contains("unexpected listing")
    );
    fs::remove_file(failure).unwrap();
    list.call("scan", json!({}));
    let copies = home.join("plugins/cache/catalog/slides");
    fs::rename(copies.join("1"), copies.join("2")).unwrap();
    catalog[2]["version"] = json!("2");
    write(&installed, json!(catalog));
    assert!(
        add(2, "slides")
            .unwrap_err()
            .to_string()
            .contains("changed")
    );
    assert_eq!(
        list.call("registry", json!({}))["plugins"],
        second["registry"]["plugins"]
    );
    assert_eq!(read(&list.data.join("receipts.json")), receipts);
}

#[test]
fn a_second_adoption_preserves_the_original_profile_and_row() {
    let list = List::new();
    let b = list.profile.with_file_name("b");
    for folder in [&list.profile, &b] {
        package(&folder.join("local"), "alpha", "1");
        write(
            &folder.join("settings.json"),
            json!({"packages":["./local"]}),
        );
    }
    list.pi();
    list.target("b", "pi", &b);
    list.add(json!({}), json!({"target_id":"a","native_id":"./local"}));
    list.add(
        json!({"source":b,"targets":["b"]}),
        json!({"target_id":"b","native_id":"./local"}),
    );
    let state = list.call("scan", json!({}));
    let rows = state["registry"]["plugins"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["targets"], json!(["a", "b"]));
    assert_eq!(rows[0]["source"], json!(list.source));
    assert!(
        state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["plugins"][0]["registry_id"] == "row")
    );
    let receipts = read(&list.data.join("receipts.json"));
    assert_eq!(receipts.as_object().unwrap().len(), 2);
}

#[test]
fn unsupported_shims_are_refused_before_saving_any_profile() {
    let list = List::new();
    for (h, name) in [("codex", "codex"), ("claude-code", "claude")] {
        let shim = list.profile.join(format!("{name}.cmd"));
        fs::write(&shim, "echo invalid").unwrap();
        let err=request(&list.data,"save_target",json!({"revision":1,"target":{"id":"a","name":"A","harness":h,"root":list.profile,"executable":shim,"enabled":true}})).unwrap_err();
        assert!(
            format!("{err:#}").contains(&format!("{name}.exe")),
            "{err:#}"
        );
        assert_eq!(list.call("registry", json!({}))["targets"], json!([]));
    }
}

#[test]
fn a_chosen_program_must_exist_and_its_profile_is_turned_off_after_it_is_uninstalled() {
    let list = List::new();
    let target = |h: &str, program: &Path, enabled: bool| json!({"target":{"id":"a","name":"A","harness":h,"root":list.profile,"executable":program,"enabled":enabled}});
    let npm = list.profile.with_file_name("npm");
    for h in ["codex", "claude-code", "pi", "opencode"] {
        for chosen in [&npm.join("program.exe"), &list.profile] {
            let mut args = target(h, chosen, true);
            args["revision"] = json!(1);
            let err = request(&list.data, "save_target", args).unwrap_err();
            assert!(format!("{err:#}").contains("no program at"), "{err:#}");
        }
    }
    assert_eq!(list.call("registry", json!({}))["targets"], json!([]));
    let package = npm.join("node_modules/@openai/codex");
    write(
        &package.join("package.json"),
        json!({"name":"@openai/codex","bin":{"codex":"bin/codex.js"}}),
    );
    write(&package.join("bin/codex.js"), json!(""));
    let shim = npm.join("codex.cmd");
    fs::write(
        &shim,
        r#""%dp0%\node_modules\@openai\codex\bin\codex.js" %*"#,
    )
    .unwrap();
    list.edit("save_target", target("codex", &shim, true));
    fs::remove_dir_all(&npm).unwrap();
    let off = list.edit("save_target", target("codex", &shim, false));
    assert_eq!(off["registry"]["targets"][0]["enabled"], false);
}

#[test]
fn a_profile_whose_folder_is_away_is_turned_off_without_losing_its_plugins() {
    let list = List::new();
    list.pi();
    package(&list.source, "alpha", "1");
    list.add(json!({}), Value::Null);
    assert_eq!(list.sync()["applied"], 1);
    let receipts = read(&list.data.join("receipts.json"));
    let away = list.profile.with_file_name("away");
    let target = |program: &str, enabled: bool| json!({"target":{"id":"a","name":"Renamed","harness":"pi","root":list.profile,"executable":program,"enabled":enabled}});
    fs::rename(&list.profile, &away).unwrap();
    let off = list.edit("save_target", target("", false));
    assert_eq!(off["registry"]["targets"][0]["name"], "Renamed");
    let mut other = target("pi", false);
    other["revision"] = off["registry"]["revision"].clone();
    let err = request(&list.data, "save_target", other).unwrap_err();
    assert!(format!("{err:#}").contains("existing absolute"), "{err:#}");
    fs::rename(&away, &list.profile).unwrap();
    list.edit("save_target", target("", true));
    assert_eq!(read(&list.data.join("receipts.json")), receipts);
    assert_eq!(list.sync()["sync"]["plan"]["operations"], json!([]));
}

#[test]
fn a_copy_left_by_an_earlier_row_or_folder_is_adopted_and_never_doubled() {
    let list = List::new();
    list.pi();
    package(&list.source, "alpha", "1");
    list.add(json!({}), Value::Null);
    assert_eq!(list.sync()["applied"], 1);
    let packages = |profile: &Path| read(&profile.join("settings.json"))["packages"].clone();
    let adopt_left = |profile: &Path, version: &str| {
        let left = packages(profile);
        let held = list.sync();
        assert!(held["applied"].is_null(), "{held}");
        assert_eq!(packages(profile), left);
        let blocked = &held["sync"]["plan"]["blocked"][0];
        assert_eq!(blocked["native_id"], left[0], "{held}");
        assert!(blocked["reason"].as_str().unwrap().contains("Adopt it"));
        list.add(
            json!({"id":"again"}),
            json!({"target_id":"a","native_id":left[0]}),
        );
        assert_eq!(list.sync()["applied"], 1);
        let now = packages(profile);
        assert_eq!(now.as_array().unwrap().len(), 1);
        let copy = Path::new(now[0].as_str().unwrap()).join("package.json");
        assert_eq!(read(&copy)["version"], version);
    };
    // The plugin leaves the list and comes back, with a new id, when its source has a new version.
    list.edit("remove_plugin", json!({"id":"row"}));
    package(&list.source, "alpha", "2");
    list.add(json!({"id":"again"}), Value::Null);
    adopt_left(&list.profile, "2");
    // The profile is moved by hand and its new folder is saved.
    let moved = list.profile.with_file_name("moved");
    fs::rename(&list.profile, &moved).unwrap();
    list.target("a", "pi", &moved);
    package(&list.source, "alpha", "3");
    adopt_left(&moved, "3");
}

#[test]
fn a_second_copy_of_a_plugin_from_elsewhere_waits_for_review() {
    let list = List::new();
    list.pi();
    package(&list.profile.join("own"), "alpha", "1");
    let settings = list.profile.join("settings.json");
    write(&settings, json!({"packages":["./own"]}));
    package(&list.source, "alpha", "2");
    list.add(json!({}), Value::Null);
    assert!(list.sync()["applied"].is_null());
    assert_eq!(read(&settings)["packages"], json!(["./own"]));
    let plan = list.call("check", json!({}))["plan"].clone();
    assert_eq!(plan["overlaps"][0]["kind"], "duplicate_plugin", "{plan}");
    assert_eq!(plan["overlaps"][0]["plugin_name"], "alpha");
    assert_eq!(plan["warnings"].as_array().unwrap().len(), 1);
    assert_eq!(
        list.call("apply", json!({"plan_id":plan["id"]}))["applied"],
        1
    );
}

/// A Claude Code whose record, marketplace and installed files are where the real one keeps them. It
/// refuses to install version `n` while a file `refuse-n` is in its folder and to uninstall while a file
/// `busy` is there, and lists its plugin as switched off while a file `off` is there, until it installs it.
#[cfg(unix)]
fn claude(home: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let program = home.join("claude");
    let script = r#"#!/bin/sh
set -eu
cd "$CLAUDE_CONFIG_DIR"
id=alpha@mukade-row
record() { printf '{"plugins":{%s}}' "$1" > plugins/installed_plugins.json; }
field() { sed -n "s/.*\"$1\": *\"\([^\"]*\)\".*/\1/p" "$2"; }
case "$2" in
list)
    if grep -q "$id" plugins/installed_plugins.json; then
        if [ -f off ]; then enabled=false; else enabled=true; fi
        printf '[{"id":"%s","scope":"user","enabled":%s}]' "$id" "$enabled"
    else
        echo '[]'
    fi ;;
marketplace)
    case "$3" in
    list)
        if [ -f market ]; then
            printf '[{"name":"mukade-row","path":"%s"}]' "$(cat market)"
        else
            echo '[]'
        fi ;;
    add) printf %s "$4" > market ;;
    remove)
        rm -rf market installed
        record '' ;;
    esac ;;
uninstall)
    if [ -f busy ] || ! grep -q "$id" plugins/installed_plugins.json; then
        echo "Failed to uninstall plugin" >&2
        exit 1
    fi
    rm -rf installed
    record '' ;;
install)
    market="$(cat market)"
    release="$market/$(field source "$market/.claude-plugin/marketplace.json")"
    version="$(field version "$release/.claude-plugin/plugin.json")"
    if [ -f "refuse-$version" ]; then
        echo "refused" >&2
        exit 1
    fi
    rm -f off
    cp -r "$release" installed
    record "\"$id\":[{\"scope\":\"user\",\"installPath\":\"$PWD/installed\",\"version\":\"$version\"}]" ;;
esac
"#;
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    program
}

/// The version a session of the profile `home` gets: Claude Code runs a plugin from its marketplace's folder.
#[cfg(unix)]
fn served(home: &Path) -> Value {
    let market = PathBuf::from(fs::read_to_string(home.join("market")).unwrap());
    let catalog = read(&market.join(".claude-plugin/marketplace.json"));
    let source = catalog["plugins"][0]["source"].as_str().unwrap();
    read(&market.join(source).join(".claude-plugin/plugin.json"))["version"].clone()
}

#[cfg(unix)]
#[test]
fn an_update_of_one_claude_profile_never_changes_what_another_runs() {
    let list = List::new();
    let manifest = |dir: &Path, version: &str| {
        write(
            &dir.join(".claude-plugin/plugin.json"),
            json!({"name":"alpha","version":version}),
        );
    };
    let [a, b] = ["a", "b"].map(|id| {
        let home = list.profile.join(id);
        write(
            &home.join("plugins/installed_plugins.json"),
            json!({"plugins":{}}),
        );
        let program = claude(&home);
        list.edit("save_target",json!({"target":{"id":id,"name":id,"harness":"claude-code","enabled":true,"root":home,"executable":program}}));
        home
    });
    manifest(&list.source, "1");
    list.add(json!({"targets":["a","b"]}), Value::Null);
    assert_eq!(list.sync()["applied"], 2);
    assert_eq!([served(&a), served(&b)], ["1", "1"]);

    manifest(&list.source, "2");
    list.add(json!({"targets":["a"]}), Value::Null);
    assert_eq!(list.sync()["applied"], 1);
    assert_eq!([served(&a), served(&b)], ["2", "1"]);

    // An update that stops before it replaces the copy puts the marketplace back too.
    manifest(&list.source, "3");
    let busy = a.join("busy");
    fs::write(&busy, "").unwrap();
    let failed = list.sync();
    assert!(
        failed["failures"].to_string().contains("was restored"),
        "{failed}"
    );
    assert_eq!(served(&a), "2");
    fs::remove_file(busy).unwrap();

    // 0.1.9 kept one folder for every profile: the next update gives this one its own.
    let shared = list.data.join("native-markets/claude-code/row");
    let catalog = shared.join(".claude-plugin/marketplace.json");
    write(
        &catalog,
        json!({"name":"mukade-row","plugins":[{"name":"alpha","source":"./old","version":"1"}]}),
    );
    manifest(&shared.join("old"), "1");
    fs::write(b.join("market"), shared.to_str().unwrap()).unwrap();
    list.add(json!({"targets":["a","b"]}), Value::Null);
    let synced = list.sync();
    assert_eq!(synced["applied"], 2, "{synced}");
    assert_eq!([served(&a), served(&b)], ["3", "3"]);
    assert_eq!(read(&catalog)["plugins"][0]["version"], "1");
    assert_eq!(list.sync()["sync"]["plan"]["operations"], json!([]));
}

#[cfg(unix)]
#[test]
fn claude_adoption_rechecks_the_user_record_and_files_before_reusing_a_scan() {
    let list = List::new();
    let copy = list.profile.join("installed");
    let record = list.profile.join("plugins/installed_plugins.json");
    let program = claude(&list.profile);
    let native = "alpha@mukade-row";
    fs::create_dir(&copy).unwrap();
    write(
        &record,
        json!({"plugins":{(native):[{"scope":"user","installPath":copy,"version":"1"}]}}),
    );
    list.edit(
        "save_target",
        json!({"target":{"id":"a","name":"Claude","harness":"claude-code",
        "enabled":true,"root":list.profile,"executable":program}}),
    );
    list.call("scan", json!({}));
    fs::write(
        &program,
        "#!/bin/sh\necho 'unexpected listing' >&2\nexit 1\n",
    )
    .unwrap();
    let adopt = json!({"target_id":"a","native_id":native,"version":"1","path":copy});
    list.add(json!({}), adopt.clone());
    list.edit("remove_plugin", json!({"id":"row"}));

    // The directory still exists, but Claude has dropped the user installation.
    write(&record, json!({"plugins":{}}));
    let result = request(
        &list.data,
        "save_plugin",
        json!({
            "revision":list.call("registry", json!({}))["revision"],
            "plugin":{"id":"row","name":"Row","policy":"head","source":list.source,"targets":["a"],"distributions":[]},
            "adopt":adopt
        }),
    );
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("unexpected listing")
    );
    assert_eq!(read(&list.data.join("receipts.json")), json!({}));
}

#[cfg(unix)]
#[test]
fn an_adopted_claude_copy_stays_off_is_updated_comes_back_on_failure_and_follows_a_moved_profile() {
    let list = List::new();
    let native = "alpha@mukade-row";
    let manifest = |dir: &Path, version: &str| {
        write(
            &dir.join(".claude-plugin/plugin.json"),
            json!({"name":"alpha","version":version}),
        );
    };
    let version =
        |home: &Path| read(&home.join("installed/.claude-plugin/plugin.json"))["version"].clone();
    let target = |home: &Path, program: &Path| {
        list.edit("save_target",json!({"target":{"id":"a","name":"a","harness":"claude-code","enabled":true,"root":home,"executable":program}}));
    };
    let copy = list.profile.join("installed");
    manifest(&copy, "1");
    fs::write(copy.join("notes.md"), "mine").unwrap();
    manifest(&list.source, "2");
    write(
        &list.profile.join("plugins/installed_plugins.json"),
        json!({"plugins":{(native):[{"scope":"user","installPath":copy,"version":"1"}]}}),
    );
    target(&list.profile, &claude(&list.profile));
    list.add(json!({}), json!({"target_id":"a","native_id":native}));

    // The person switched it off: an update would switch it on.
    let off = list.profile.join("off");
    fs::write(&off, "").unwrap();
    assert_eq!(list.sync()["sync"]["plan"]["operations"], json!([]));
    assert_eq!(version(&list.profile), "1");
    fs::remove_file(off).unwrap();

    let refusal = list.profile.join("refuse-2");
    fs::write(&refusal, "").unwrap();
    let failed = list.sync();
    assert!(
        failed["failures"].to_string().contains("was restored"),
        "{failed}"
    );
    assert_eq!(version(&list.profile), "1");
    assert_eq!(fs::read_to_string(copy.join("notes.md")).unwrap(), "mine");

    fs::remove_file(refusal).unwrap();
    assert_eq!(list.sync()["applied"], 1);
    assert_eq!(version(&list.profile), "2");
    assert!(!copy.join("notes.md").exists());
    assert_eq!(list.sync()["sync"]["plan"]["operations"], json!([]));

    // The record of a moved profile points to files that are gone: there is nothing to adopt.
    let moved = list.profile.with_file_name("moved");
    fs::rename(&list.profile, &moved).unwrap();
    target(&moved, &moved.join("claude"));
    manifest(&list.source, "3");
    let synced = list.sync();
    assert_eq!(synced["applied"], 1, "{synced}");
    assert_eq!(version(&moved), "3");
    assert_eq!(list.sync()["sync"]["plan"]["operations"], json!([]));
}

#[cfg(unix)]
#[test]
fn an_unowned_native_copy_can_be_adopted_on_codex_then_claude_without_replacing_the_row() {
    use std::os::unix::fs::PermissionsExt;
    let list = List::new();
    let native = "alpha@mukade-row";
    for (h, reply) in [
        (
            "codex",
            json!({"installed":[{"pluginId":native,"version":"1","name":"alpha","enabled":true}]}),
        ),
        (
            "claude-code",
            json!([{"id":native,"scope":"user","enabled":true}]),
        ),
    ] {
        let home = list.profile.join(h);
        fs::create_dir_all(&home).unwrap();
        let program = home.join("inventory");
        fs::write(&program, format!("#!/bin/sh\necho '{reply}'\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        if h == "claude-code" {
            let path = home.join("copy");
            fs::create_dir(&path).unwrap();
            write(
                &home.join("plugins/installed_plugins.json"),
                json!({"plugins":{(native):[{"scope":"user","installPath":path,"version":"1"}]}}),
            );
        }
        let manifest = if h == "codex" {
            ".codex-plugin"
        } else {
            ".claude-plugin"
        };
        write(
            &list.source.join(manifest).join("plugin.json"),
            json!({"name":"alpha","version":"2"}),
        );
        list.edit("save_target",json!({"target":{"id":h,"name":h,"harness":h,"enabled":true,"root":home,"executable":program}}));
    }
    let selection = json!({"targets":["codex","claude-code"]});
    list.add(selection.clone(), Value::Null);
    let checked = list.call("check", json!({}));
    let reason = checked["plan"]["blockers"].to_string();
    assert!(
        reason.contains("Adopt") && !reason.contains("another plugin"),
        "{checked}"
    );
    for id in ["codex", "claude-code"] {
        list.add(
            selection.clone(),
            json!({"target_id":id,"native_id":native}),
        );
    }
    let plan = list.call("check", json!({}))["plan"].clone();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    let operations = plan["operations"].as_array().unwrap();
    assert_eq!(operations.len(), 2, "{plan}");
    assert!(
        operations
            .iter()
            .all(|op| op["kind"] == "update" && op["previous_id"] == native),
        "{plan}"
    );
}

#[test]
fn local_monitoring_checks_consent_and_restores_without_refreshing_other_sources() {
    let list = List::new();
    list.pi();
    package(&list.source, "test-watch", "1.0.0");
    list.add(json!({}), Value::Null);
    list.sync();
    let poll = || list.call("watch_status", json!({}));
    assert!(poll().is_null());
    list.edit("settings", json!({"auto_sync":true,"watch_local":true}));
    let before = poll();
    assert!(before.is_object());
    write(&list.profile.join("settings.json"), json!({"packages":[]}));
    assert_ne!(before, poll());
    let observe = || list.call("sync_now", json!({"automatic":true,"local_before":before}));
    list.edit("settings", json!({"auto_sync":true,"watch_local":false}));
    assert!(observe()["watch_ack"].is_null());
    assert_eq!(
        read(&list.profile.join("settings.json"))["packages"],
        json!([])
    );
    list.edit("settings", json!({"auto_sync":true,"watch_local":true}));
    let observed = observe();
    assert_eq!(observed["watch_ack"], poll());
    assert_eq!(observed["watch_retry"], false);
    assert_eq!(observed["applied"], 1, "{observed}");
    package(&list.source, "test-watch", "2.0.0");
    let later = observe();
    assert_eq!(
        later["registry"]["plugins"],
        observed["registry"]["plugins"]
    );
    assert_eq!(
        read(&list.installed().join("package.json"))["version"],
        "1.0.0"
    );
}

#[test]
fn explicit_scan_does_not_run_or_read_a_paused_profile() {
    let list = List::new();
    list.pi();
    list.edit("save_target", json!({"target":{"id":"a","name":"Paused","harness":"pi","root":list.profile,"executable":"","enabled":false}}));
    fs::write(list.profile.join("settings.json"), "invalid").unwrap();
    let scanned = list.call("scan", json!({}));
    let inventory = &scanned["inventory"][0];
    assert_eq!(inventory["unscanned"], true);
    assert_eq!(inventory["complete"], false);
    assert!(inventory["error"].is_null());
}
