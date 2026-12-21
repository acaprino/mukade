//! The live runner's table (`tests/live/harnesses.json`) says how `tests/live/run.mjs` keeps each
//! harness inside a folder of its own. It must match Mukade's store catalog and Vago's program
//! catalog (`store.env`, `bin`, `exe_flag`, npm package name, and home isolation variables). A
//! change to either side that is not made to the other fails here, so the runner cannot test a
//! store the harness no longer uses.

use mukade::model::HarnessId;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn table() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/live/harnesses.json");
    let text = std::fs::read_to_string(path).expect("read tests/live/harnesses.json");
    serde_json::from_str(&text).expect("tests/live/harnesses.json is JSON")
}

fn entries(table: &Value) -> &Vec<Value> {
    table["harnesses"].as_array().expect("a harnesses array")
}

fn text<'a>(value: &'a Value, what: &str) -> &'a str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("{what} is a string"))
}

fn env_of(entry: &Value) -> BTreeMap<String, String> {
    entry["env"]
        .as_object()
        .expect("an env object")
        .iter()
        .map(|(name, path)| (name.clone(), text(path, "an env path").to_string()))
        .collect()
}

#[test]
fn the_runner_covers_every_harness_once() {
    let table = table();
    let ids: Vec<&str> = entries(&table)
        .iter()
        .map(|entry| text(&entry["id"], "id"))
        .collect();
    let unique: BTreeSet<&str> = ids.iter().copied().collect();
    assert_eq!(
        unique.len(),
        ids.len(),
        "a harness is listed twice: {ids:?}"
    );
    // A harness whose store cannot be isolated (Antigravity CLI, Antigravity IDE and VS Code
    // Copilot have no variable that moves their stores, and their catalog variables are mukade's
    // own) stays out: the runner would write its real store.
    let isolable: Vec<HarnessId> = HarnessId::ALL
        .into_iter()
        .filter(|id| !mukade::catalog::entry(*id).store.env_is_mukades_own)
        .collect();
    assert_eq!(isolable.len(), HarnessId::ALL.len() - 3, "{isolable:?}");
    let all: BTreeSet<&str> = isolable.iter().map(|id| id.as_str()).collect();
    assert_eq!(unique, all);
    for id in isolable {
        assert!(
            table["real_models"][id.as_str()].is_object(),
            "real_models has no entry for {id}"
        );
    }
}

#[test]
fn the_runner_matches_mukade_store_catalog_and_vago_program_catalog() {
    let table = table();
    for entry in entries(&table) {
        let id: HarnessId = text(&entry["id"], "id").parse().expect("a harness id");
        let store = &entry["store"];
        let env = env_of(entry);
        let store_env = text(&store["env"], "store.env");
        assert_eq!(
            store_env,
            mukade::catalog::store_env(id),
            "{id}: the store variable differs from catalog/harnesses.json"
        );
        assert_eq!(
            text(&entry["bin"], "bin"),
            mukade::exe::binary_name(id),
            "{id}: binary name differs from vago-core catalog"
        );
        assert_eq!(
            text(&entry["exe_flag"], "exe_flag"),
            mukade::catalog::binary_flag(id),
            "{id}: exe flag differs from catalog/harnesses.json"
        );
        let install = &entry["install"];
        let vago_entry = mukade::vago::catalog::entry(id.as_str())
            .expect("every isolable live-runner harness is in vago-core");
        if text(&install["kind"], "install.kind") == "npm" {
            assert_eq!(
                Some(text(&install["package"], "install.package")),
                vago_entry.npm_package.as_deref(),
                "{id}: npm package differs from vago-core catalog"
            );
        } else {
            assert_eq!(
                vago_entry.npm_package.as_deref(),
                None,
                "{id}: non-npm harness unexpectedly has npm_package in vago-core"
            );
        }
        let store_path = text(&store["path"], "store.path");
        assert!(!store_path.is_empty(), "{id}: store.path is empty");
        assert!(
            store["folders"].is_array(),
            "{id}: store.folders must be an array"
        );
        if mukade::catalog::store_is_file(id) {
            let expected_envs: BTreeSet<&str> = vago_entry
                .home
                .extra_envs
                .iter()
                .map(String::as_str)
                .collect();
            let actual_envs: BTreeSet<&str> = env.keys().map(String::as_str).collect();
            assert_eq!(
                actual_envs, expected_envs,
                "{id}: isolation env keys differ from vago-core home.extra_envs"
            );
        } else {
            assert_eq!(
                env,
                BTreeMap::from([(store_env.to_string(), store_path.to_string())]),
                "{id}: isolation env must point store.env at store.path"
            );
        }
    }
}

#[test]
fn every_pinned_version_is_exact() {
    let table = table();
    for entry in entries(&table) {
        let version = text(&entry["install"]["version"], "install.version");
        assert!(
            version.chars().next().is_some_and(|c| c.is_ascii_digit())
                && !version.contains(['^', '~', '*', '>', '<', ' ']),
            "{}: {version:?} is not an exact version",
            entry["id"]
        );
    }
}
