//! A stand-in for the `plugin` commands of Antigravity CLI (`agy`), for the tests of what Mukade does around
//! them (`tests/service.rs` runs it as a target's executable). It keeps its state where agy keeps it, in
//! `<home>/.gemini/config`, with the home taken from `USERPROFILE`, which it asks to equal `HOME` as Mukade
//! sets both.
//!
//! It behaves as agy 1.5.19 was seen to on 2026-11-29 in scratch homes: `plugin list --json` answers an
//! array of `{name, enabled, version?, source, path, skills}`, the version only when the manifest has one;
//! installing replaces a plugin of the same name without a word; a plugin turned off stays off after
//! another install; uninstall succeeds whether or not the plugin is there; a folder that is no plugin is
//! refused with exit code 1; and an `import_manifest.json` that is not JSON makes the list fail. The names
//! turned off are the lines of `config/disabled.txt`.
//!
//! Installing over an installed plugin first moves the installed copy aside, as agy does, and a refusal
//! of Windows is said in agy's words (seen on 2026-12-02): "failed to copy plugin: moving the installed
//! plugin <folder> aside: rename <folder> <plugins>/.install-<n>/previous: <reason>". `--hub` stands for a
//! session that Antigravity IDE starts (`agy --hub ... --add-dir=<project>`): it writes the file of
//! `--ready=<file>` and waits, 60 seconds at most, in the folder it was started in, as the MCP server of an
//! installed plugin did that day.
//!
//! One difference: agy names a plugin by its folder (a hand-made folder lists under the folder's name, agy
//! 1.5.20), while this stand-in lists the manifest's name, so that a name that is no folder name can be tried.
//! The two agree for every plugin agy installs itself.
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::exit,
};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if args.first() == Some(&"--hub") {
        // Its folder is held from its start: `--ready=<file>` tells the test it runs.
        if let Some(ready) = args.iter().find_map(|a| a.strip_prefix("--ready=")) {
            fs::write(ready, "").expect("ready file");
        }
        std::thread::sleep(std::time::Duration::from_secs(60));
        return;
    }
    let home = PathBuf::from(env::var_os("USERPROFILE").expect("USERPROFILE"));
    assert_eq!(
        env::var_os("HOME"),
        Some(home.clone().into_os_string()),
        "Mukade sets both variables"
    );
    let config = home.join(".gemini").join("config");
    let plugins = config.join("plugins");
    match args.as_slice() {
        ["plugin", "list", "--json"] => {
            if let Ok(text) = fs::read_to_string(config.join("import_manifest.json"))
                && let Err(error) = serde_json::from_str::<Value>(&text)
            {
                fail(&format!("error reading manifest: {error}"));
            }
            let off = fs::read_to_string(config.join("disabled.txt")).unwrap_or_default();
            let mut folders: Vec<PathBuf> = fs::read_dir(&plugins)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .filter(|folder| folder.is_dir())
                .collect();
            folders.sort();
            let listed: Vec<Value> = folders
                .iter()
                .map(|folder| {
                    let manifest: Value =
                        serde_json::from_slice(&fs::read(folder.join("plugin.json")).expect("plugin.json"))
                            .expect("plugin.json");
                    let name = manifest["name"].as_str().expect("name");
                    let mut entry = json!({"name":name,"enabled":!off.lines().any(|line| line == name),
                        "source":"antigravity","path":folder,"skills":[]});
                    if let Some(version) = manifest["version"].as_str() {
                        entry["version"] = json!(version);
                    }
                    entry
                })
                .collect();
            println!("{}", json!(listed));
        }
        ["plugin", "install", source] => {
            let source = Path::new(source);
            if !source.is_dir() {
                fail(&format!(
                    "install target must be a directory: {}",
                    source.display()
                ));
            }
            let Ok(text) = fs::read(source.join("plugin.json")) else {
                fail(&format!(
                    "could not detect plugin structure at {}",
                    source.display()
                ))
            };
            let manifest: Value = serde_json::from_slice(&text).expect("plugin.json");
            let Some(name) = manifest["name"].as_str() else {
                fail("plugin.json missing name")
            };
            let target = plugins.join(name);
            if !target.exists() {
                copy(source, &target);
                return;
            }
            let staging = plugins.join(format!(".install-{}", std::process::id()));
            fs::create_dir_all(&staging).expect("staging folder");
            let previous = staging.join("previous");
            if let Err(error) = fs::rename(&target, &previous) {
                let _ = fs::remove_dir_all(&staging);
                fail(&format!(
                    "failed to copy plugin: moving the installed plugin {} aside: rename {} {}: {error}",
                    target.display(),
                    target.display(),
                    previous.display()
                ));
            }
            copy(source, &target);
            let _ = fs::remove_dir_all(&staging);
        }
        ["plugin", "uninstall", name] => {
            let _ = fs::remove_dir_all(plugins.join(name));
        }
        other => panic!("unexpected agy call: {other:?}"),
    }
}

fn fail(message: &str) -> ! {
    eprintln!("Error: {message}");
    exit(1)
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("copy folder");
    for entry in fs::read_dir(from).expect("plugin folder") {
        let entry = entry.expect("plugin entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("plugin file");
        }
    }
}
