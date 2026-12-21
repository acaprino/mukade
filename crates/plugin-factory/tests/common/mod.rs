//! A stand-in for the bundled factory, for the tests of what the runtime does around it: which command
//! line it builds, what it does with the JSON and the exit code that come back. It is a Python script
//! named `mukade_build.py` in a folder, run by the same Python the runtime runs the real one with, and it
//! answers `project info [--summary]` and `project simulate` from a descriptor held in the `.mp` file
//! (a JSON file here, not a zip), so a test says what a project "holds" in one line.
//!
//! The descriptor: `{"plugin":{"name","slug","version"}, "error": "...", "unpacks": true, "build":
//! {"<harness>": "<version>"}, "mismatch": true, "result": {...}}`. `error` is what `info` answers for an
//! invalid project (with `unpacks`, after leaving an unpack of it in the cache); `build` is the release the
//! unpack gets; `mismatch` makes `verify` refuse; `result` is what `project simulate` prints. The stand-in
//! also prepares a request (`simulate-prepare`) and validates an answer against a context (`simulate-check`)
//! in the one way a test needs: the answer must copy the context. Every call is recorded as `{"args": [...]}`
//! in a file of its own in the folder `calls` beside the script (`RECORD`), numbered in the order the calls began:
//! the runtime runs several at once, and appends of several processes to one file can lose a line on Windows.
//!
//! For the runs that make and change projects it also answers `project new` (a folder with a `project.json`
//! naming what it was asked), `project unpack` (a folder with the descriptor's `instructions`, `{path: text}`,
//! under `custom-instructions/`) and `project commit`: refused when `--expect-digest` is not the file's, or when
//! the work folder holds `commit-fails`; waiting for a `go-commit` file beside the work folder when it holds
//! `commit-waits`; else the file written as a descriptor with what the commit was asked under `committed`.
//!
//! With a descriptor's `baseline` (the rows `mukade factory baseline --json` prints) and `repin` (`{input: row}`), the unpack
//! holds a `sources.json`, and `baseline` and `repin` on it answer those rows; `repin` of an input not named is
//! `current`, and one `moved` leaves `moved-<input>` beside the manifest, holding the `--to` it was given. With
//! `baseline_sleeps`, `baseline` sleeps a minute first, for a run to be cancelled while it checks its inputs.
//!
//! `project extract` answers from the descriptor's `build`: refused for a harness it does not name; else it writes
//! `<out>/<harness>/INSTALL.md` and prints `{"harness", "folders"}`.
//!
//! `project release` answers from the descriptor too, and reaches no repository: refused when `--expect-digest` is
//! not the file's, when the descriptor has no `repository` (`{"url","branch","tag_prefix"}`) or when its `release`
//! says `{"refused": "<sentence>"}`; nothing to push when `release` says `{"held": true}`; else the document the
//! real command prints, with `--init` and `--dry-run` shown in it. A repository without the caller workflow
//! (`release` without `"caller": true`, and no `--init`) adds a `Warning:` line on stderr, as the real command does.
#![allow(dead_code)]
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The start of every fake factory: it records the call in a file of its own under `calls`, beside the script.
/// The file is created exclusively, so two processes that start at once never take the same number and none
/// is lost; a call that starts after another has ended always gets a higher number.
pub const RECORD: &str = r#"
import json, sys
from pathlib import Path


def record_call(arguments):
    log = Path(__file__).resolve().parent / "calls"
    log.mkdir(exist_ok=True)
    number = len(list(log.iterdir()))
    while True:
        try:
            with open(log / f"{number:06d}.json", "x", encoding="utf-8") as kept:
                kept.write(json.dumps({"args": arguments}, ensure_ascii=False))
            return
        except FileExistsError:
            number += 1


record_call(sys.argv[1:])
"#;

pub const BODY: &str = r#"
import hashlib, json, os, sys, time
from pathlib import Path

here = Path(__file__).resolve().parent
args = sys.argv[1:]


def option(name, default=None):
    for item in args:
        if item.startswith(name + "="):
            return item[len(name) + 1:]
    if name in args:
        return args[args.index(name) + 1]
    return default


def check_build(held):
    if held.get("mismatch"):
        print("Project verify failed: The plugin inside this project does not match the project: it was not built from it (it is version 9.9.9, the project's is 1.0.0)", file=sys.stderr)
        sys.exit(1)


if args[:2] == ["project", "info"] or args[:2] == ["project", "verify"] and "--build-info" in args:
    mp = Path(args[2])
    cache = Path(option("--cache"))
    try:
        data = mp.read_bytes()
        held = json.loads(data)
    except OSError as exc:
        if "--summary" in args:
            print(json.dumps({"error": str(exc)}))
            sys.exit(0)
        print(str(exc), file=sys.stderr)
        sys.exit(1)
    if held.get("error"):
        if held.get("unpacks"):
            # a file the factory unpacked and then refused: the unpack stays behind until the runtime removes it
            (cache / hashlib.sha256(data).hexdigest()).mkdir(parents=True, exist_ok=True)
            (cache / hashlib.sha256(data).hexdigest() / "sources.json").write_text("{}", encoding="utf-8")
        if "--summary" in args:
            print(json.dumps({"error": held["error"]}))
            sys.exit(0)
        print(held["error"], file=sys.stderr)
        sys.exit(1)
    if held.get("crash"):
        print("this is not JSON")
        sys.exit(0)
    digest = hashlib.sha256(data).hexdigest()
    folder = cache / digest
    (folder / "release" / held["plugin"]["slug"]).mkdir(parents=True, exist_ok=True)
    (folder / "sources.json").write_text("{}", encoding="utf-8")
    for harness, version in held.get("build", {}).items():
        adapter = folder / "release" / held["plugin"]["slug"] / "adapters" / harness
        adapter.mkdir(parents=True, exist_ok=True)
        (adapter / "INSTALL.md").write_text(f"Install on {harness}")
        if harness == "claude-code":
            (adapter / ".claude-plugin").mkdir(exist_ok=True)
            (adapter / ".claude-plugin" / "plugin.json").write_text(json.dumps({"name": held["plugin"]["slug"], "version": version}))
        elif harness == "codex":
            (adapter / ".codex-plugin").mkdir(exist_ok=True)
            (adapter / ".codex-plugin" / "plugin.json").write_text(json.dumps({"name": held["plugin"]["slug"], "version": version}))
        elif harness == "antigravity":
            (adapter / "plugin.json").write_text(json.dumps({"name": held["plugin"]["slug"], "version": version}))
        elif harness == "hermes":
            (adapter / "plugin.yaml").write_text(json.dumps({"name": held["plugin"]["slug"], "version": version}))
        else:
            (adapter / "package.json").write_text(json.dumps({"name": held["plugin"]["slug"], "version": version}))
            (adapter / "index.js").write_text("export default async () => ({})")
    if "--build-info" in args:
        check_build(held)
        print(json.dumps({"verified": True, "digest": digest, "slug": held["plugin"]["slug"], "version": held["plugin"]["version"]}))
        sys.exit(0)
    shown = {"project": {"schema": 1, **({"builtin": True} if held.get("builtin") else {})}, "plugin": held["plugin"], "digest": digest}
    if "--summary" in args:
        shown.update(inputs=1, capabilities=2, entries=3, examples=4, records=5, runs=6)
    else:
        shown.update(inputs=held.get("inputs", []), decisions=[], records=[], history=[], changelog="", prompts=[], graph={}, files=[])
    print(json.dumps(shown, ensure_ascii=False))
elif args[:2] == ["project", "verify"]:
    held = json.loads(Path(args[2]).read_text(encoding="utf-8"))
    check_build(held)
    print(json.dumps({"verified": True}))
elif args[:2] == ["project", "simulate-prepare"]:
    # what the real factory prepares: the request's context (stack tokens sorted) and the prompt that carries it
    tokens = sorted(item[len("--stack="):] for item in args if item.startswith("--stack="))
    print(json.dumps({"context": {"task": option("--task"), "stack_tokens": tokens, "catalog_digest": "d" * 64}, "prompt": "the prompt"}))
elif args[:2] == ["project", "simulate-check"]:
    # a minimal stand-in for the validation: the answer must copy the context; a selected one gets its steps
    context = json.loads(Path(option("--context")).read_text(encoding="utf-8"))
    answer = json.loads(Path(option("--answer")).read_text(encoding="utf-8"))
    if not all(answer.get(key) == context[key] for key in ("task", "stack_tokens", "catalog_digest")):
        print(json.dumps({"valid": False, "errors": ["the answer must copy the context exactly"]}))
    elif answer.get("status") != "selected":
        print(json.dumps({"valid": True, "status": answer.get("status"), "steps": []}))
    else:
        steps = [{"step_id": s["capability"], "capability": s["capability"]} for s in answer["selections"]]
        print(json.dumps({"valid": True, "status": "selected", "steps": steps}))
elif args[:2] == ["project", "simulate"]:
    held = json.loads(Path(args[2]).read_text(encoding="utf-8"))
    if option("--task") == "sleep":
        time.sleep(60)
    if held.get("simulate_error"):
        print(held["simulate_error"], file=sys.stderr)
        sys.exit(1)
    print(json.dumps(held.get("result", {"valid": True, "steps": []})))
elif args[:2] == ["project", "edit"]:
    # the descriptor takes the edit: a test reads back what the runtime asked for
    mp = Path(args[2])
    if option("--expect-digest") != hashlib.sha256(mp.read_bytes()).hexdigest():
        print("Project edit failed: The project file changed since it was opened: open it again and repeat the change", file=sys.stderr)
        sys.exit(1)
    held = json.loads(mp.read_text(encoding="utf-8"))
    edited = held.setdefault("edited", {})
    for key in ("--name", "--author", "--repository", "--branch", "--tag-prefix"):
        if option(key) is not None:
            edited[key] = option(key)
    if "--no-repository" in args:
        edited["--no-repository"] = True
    if option("--records") is not None:
        edited["records"] = json.loads(Path(option("--records")).read_text(encoding="utf-8"))["records"]
    if option("--changelog") is not None:
        edited["changelog"] = Path(option("--changelog")).read_text(encoding="utf-8")
    mp.write_text(json.dumps(held), encoding="utf-8")
    print(json.dumps({"path": str(mp), "digest": hashlib.sha256(mp.read_bytes()).hexdigest()}))
elif args[:2] == ["project", "new"]:
    folder = Path(args[2])
    folder.mkdir(parents=True)
    asked = {"name": option("--name"), "slug": option("--slug"), "author": option("--author")}
    (folder / "project.json").write_text(json.dumps(asked), encoding="utf-8")
    print(folder)
elif args[:2] == ["project", "unpack"]:
    held = json.loads(Path(args[2]).read_text(encoding="utf-8"))
    out = Path(option("--out"))
    out.mkdir(parents=True)
    (out / "project.json").write_text(json.dumps(held.get("plugin", {})), encoding="utf-8")
    if held.get("commit_waits"):
        (out / "commit-waits").write_text("wait", encoding="utf-8")
    for relative, text in held.get("instructions", {}).items():
        target = out / "custom-instructions" / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8")
    if "baseline" in held:
        # what the upstreams say of each input, and what a mechanical move of each answers: read by the stand-ins
        # of `baseline` and `repin` beside the package's sources.json
        (out / "sources.json").write_text("{}", encoding="utf-8")
        (out / "baseline.json").write_text(json.dumps(held["baseline"]), encoding="utf-8")
        (out / "repin.json").write_text(json.dumps(held.get("repin", {})), encoding="utf-8")
        if held.get("baseline_sleeps"):
            (out / "baseline-sleeps").write_text("sleep", encoding="utf-8")
    print(out)
elif args[:2] == ["project", "commit"]:
    work, out = Path(args[2]), Path(option("--out"))
    if (work / "commit-waits").exists():
        started = time.time()
        while not (work.parent / "go-commit").exists() and time.time() - started < 60:
            time.sleep(0.05)
    if (work / "commit-fails").exists():
        print("Project commit failed: the build failed", file=sys.stderr)
        sys.exit(1)
    if "--create" in args:
        held = {"plugin": {"name": option("--name"), "slug": option("--slug"), "version": "0.1.0"}}
    else:
        if option("--expect-digest") != hashlib.sha256(out.read_bytes()).hexdigest():
            print("Project commit failed: The project file changed since it was opened: open it again and repeat the change", file=sys.stderr)
            sys.exit(1)
        held = json.loads(out.read_text(encoding="utf-8"))
    summary = option("--summary")
    held["committed"] = {"operation": option("--operation"), "step": option("--step"),
                         "summary": Path(summary).read_text(encoding="utf-8") if summary else None}
    out.write_text(json.dumps(held), encoding="utf-8")
    print(json.dumps({"path": str(out), "digest": hashlib.sha256(out.read_bytes()).hexdigest()}))
elif args[:2] == ["project", "extract"]:
    held = json.loads(Path(args[2]).read_text(encoding="utf-8"))
    harness, offered = option("--harness"), sorted(held.get("build", {}))
    if harness not in offered:
        print(f"Project extract failed: This project's build has no adapter for {harness}: it has {', '.join(offered)}", file=sys.stderr)
        sys.exit(1)
    target = Path(option("--out")) / harness
    target.mkdir(parents=True)
    (target / "INSTALL.md").write_text("Install\n", encoding="utf-8")
    print(json.dumps({"harness": harness, "folders": [str(target)]}))
elif args[:2] == ["project", "release"]:
    # what a repository would answer is in the descriptor: nothing is fetched or pushed
    data = Path(args[2]).read_bytes()
    held = json.loads(data)

    def refuse(sentence):
        print("Project release failed: " + sentence, file=sys.stderr)
        sys.exit(1)

    if option("--expect-digest") not in (None, hashlib.sha256(data).hexdigest()):
        refuse("The project file changed since it was opened: open it again and repeat the change")
    repo = held.get("repository")
    if not repo:
        refuse("This project names no repository: give it one with `mukade factory project edit --repository`")
    knobs = held.get("release", {})
    if knobs.get("refused"):
        refuse(knobs["refused"])
    plugin, branch = held["plugin"], repo.get("branch", "main")
    name, tag = plugin["slug"] + ".mp", repo.get("tag_prefix", "") + plugin["version"]
    init = "--init" in args and not knobs.get("caller")
    shown = {"repository": repo["url"], "branch": branch, "file": name, "version": plugin["version"], "tag": tag,
             "pushed": False, "commit": None, "initialized": init, "reason": ""}
    if knobs.get("held") and not init:
        shown["reason"] = "The repository already holds this file as " + name + ": nothing to push."
    elif "--dry-run" in args:
        shown["reason"] = "Dry run: nothing was pushed. It would push " + name + " to " + branch + "."
    else:
        shown.update(pushed=True, commit="c" * 40)
        shown["reason"] = "Pushed " + name + " to " + branch + "."
    if not init and not knobs.get("caller"):
        # a warning is a line on stderr and the end of the reason; stdout stays the one JSON object
        warning = "No workflow of the repository calls Mukade's store workflow."
        print("Warning: " + warning, file=sys.stderr)
        shown["reason"] += " " + warning
    print(json.dumps(shown))
elif args[:1] == ["repin"]:
    manifest = Path(option("--manifest"))
    source = args[args.index("--manifest") + 2]
    rows = json.loads((manifest.parent / "repin.json").read_text(encoding="utf-8")) if (manifest.parent / "repin.json").exists() else {}
    row = {"id": source, "from": "a" * 40, "to": "b" * 40, "release": None, "reasons": [], "status": "current", **rows.get(source, {})}
    if row["status"] == "moved":
        (manifest.parent / f"moved-{source}").write_text(option("--to", ""), encoding="utf-8")
    print(json.dumps(row))
    sys.exit(2 if row["status"] == "needs-ai" else 0)
elif args[:1] == ["baseline"] and (Path(option("--manifest")).parent / "baseline.json").exists():
    if (Path(option("--manifest")).parent / "baseline-sleeps").exists():
        time.sleep(60)
    print(json.dumps({"baseline": json.loads((Path(option("--manifest")).parent / "baseline.json").read_text(encoding="utf-8"))}))
    sys.exit(1)
elif args[:1] == ["baseline"]:
    # exit 1: something moved, and the JSON is the report all the same
    print(json.dumps({"baseline": [{"id": "alpha", "pin": "release", "pinned": "v1.0.0", "upstream": "v2.0.0", "status": "behind", "note": ""},
                                   {"id": "beta", "pin": "head", "pinned": "abc", "upstream": "abc", "status": "current", "note": ""}]}))
    sys.exit(1)
else:
    print("unknown command", file=sys.stderr)
    sys.exit(2)
"#;

pub fn python() -> &'static str {
    if cfg!(windows) { "python" } else { "python3" }
}

/// A folder holding the fake factory; the settings that name it.
pub fn install(root: &Path) -> (PathBuf, Value) {
    let folder = root.join("factory");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("mukade_build.py"), format!("{RECORD}{BODY}")).unwrap();
    let settings = json!({"python": python(), "factory_path": folder});
    (folder, settings)
}

/// The calls the fake factory has answered, each one's arguments.
pub fn calls(folder: &Path) -> Vec<Vec<String>> {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(folder.join("calls")) {
        Ok(entries) => entries.map(|entry| entry.unwrap().path()).collect(),
        Err(_) => Vec::new(),
    };
    files.sort();
    files
        .iter()
        .map(|file| {
            serde_json::from_str::<Value>(&std::fs::read_to_string(file).unwrap()).unwrap()["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap().to_owned())
                .collect()
        })
        .collect()
}

/// A project file that holds `descriptor`.
pub fn project_file(path: &Path, descriptor: Value) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, descriptor.to_string()).unwrap();
    path.to_owned()
}

pub fn plugin(name: &str, slug: &str) -> Value {
    json!({"name": name, "slug": slug, "version": "1.0.0"})
}
