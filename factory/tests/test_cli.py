"""Tests for the `mukade` subcommand CLI, the baseline report and the review preparation."""
import json
import subprocess
import sys
from pathlib import Path

import pytest

from mukade.baseline import _newest_stable, baseline_report
from mukade.cli import main
from mukade.factory import review_prompt
from routing_helpers import FIXTURE, copy_fixture

ROOT = Path(__file__).resolve().parent.parent


def git(path, *args):
    return subprocess.run(["git", "-C", str(path), "-c", "user.email=t@test", "-c", "user.name=t", *args],
                          check=True, capture_output=True, text=True).stdout.strip()


def make_repo(tmp_path, tags=()):
    root = tmp_path / "upstream"
    root.mkdir()
    git(root, "init", "-q")
    (root / "SKILL.md").write_text("# skill", encoding="utf-8")
    git(root, "add", ".")
    git(root, "commit", "-q", "-m", "one")
    first = git(root, "rev-parse", "HEAD")
    for tag in tags:
        git(root, "tag", tag)
    (root / "SKILL.md").write_text("# skill v2", encoding="utf-8")
    git(root, "add", ".")
    git(root, "commit", "-q", "-m", "two")
    head = git(root, "rev-parse", "HEAD")
    return root, first, head


def manifest_for(root, commit, pin, release=None):
    src = {"id": "s", "repo_path": str(root), "commit": commit, "pin": pin}
    if release:
        src["release"] = release
    return {"plugin": {}, "sources": [src]}


def test_baseline_release_pin_behind_and_prereleases_skipped(tmp_path):
    root, first, _ = make_repo(tmp_path, tags=["v1.0.0", "v1.1.0", "v2.0.0-rc1"])
    rows = baseline_report(manifest_for(root, first, "release", "v1.0.0"), tmp_path)
    assert rows[0]["status"] == "behind"
    assert rows[0]["upstream"] == "v1.1.0"  # the rc tag is not a candidate
    rows = baseline_report(manifest_for(root, first, "release", "v1.1.0"), tmp_path)
    assert rows[0]["status"] == "current"


def test_baseline_head_and_static_pins(tmp_path):
    root, first, head = make_repo(tmp_path)
    rows = baseline_report(manifest_for(root, first, "head"), tmp_path)
    assert rows[0]["status"] == "behind" and rows[0]["upstream"] == head[:12]
    rows = baseline_report(manifest_for(root, head, "head"), tmp_path)
    assert rows[0]["status"] == "current"
    rows = baseline_report(manifest_for(root, first, "static"), tmp_path)
    assert rows[0]["status"] == "frozen"


def test_baseline_says_where_the_upstream_of_a_held_source_is_and_keeps_it_frozen(tmp_path):
    """A held source follows nothing, so the row stays `frozen`; what its upstream did is news beside it, with the
    whole commit for a move that names it. An upstream that cannot be read changes nothing."""
    root, first, head = make_repo(tmp_path)
    behind = baseline_report(manifest_for(root, first, "static"), tmp_path)[0]
    assert behind["status"] == "frozen" and behind["pinned"] == first[:12]
    assert behind["upstream"] == head[:12] and behind["upstream_commit"] == head
    assert "the upstream is at another commit now" in behind["note"]
    level = baseline_report(manifest_for(root, head, "static"), tmp_path)[0]
    assert level["status"] == "frozen" and level["upstream"] is None and "upstream_commit" not in level
    assert "the upstream is still at it" in level["note"]
    gone = baseline_report(manifest_for(tmp_path / "missing", "a" * 40, "static"), tmp_path)[0]
    assert gone["status"] == "frozen" and gone["upstream"] is None
    assert gone["note"] == "a reviewed commit that follows nothing"


def test_baseline_unreachable_remote_is_an_error_row_not_a_crash(tmp_path):
    manifest = manifest_for(tmp_path / "missing", "a" * 40, "head")
    rows = baseline_report(manifest, tmp_path)
    assert rows[0]["status"] == "error" and rows[0]["note"]


def test_baseline_unreadable_tag_scheme_is_unknown():
    assert _newest_stable({"release-one": "a" * 40}, "release-one") is None


def test_subcommand_and_legacy_validate_agree(capsys):
    assert main(["validate", "--manifest", str(FIXTURE / "sources.json")]) == 0
    modern = capsys.readouterr().out
    assert main(["--manifest", str(FIXTURE / "sources.json"), "--validate"]) == 0
    assert capsys.readouterr().out == modern and modern.startswith("OK")


def test_unknown_command_is_rejected():
    with pytest.raises(SystemExit):
        main(["frobnicate"])


def test_missing_manifest_fails(capsys):
    assert main(["validate", "--manifest", "no-such-sources.json"]) == 1
    assert "Manifest not found" in capsys.readouterr().err


@pytest.mark.parametrize("module", ["mukade", "muro"])
def test_module_entry_point_prints_help(module):
    result = subprocess.run([sys.executable, "-m", module, "--help"],
                            capture_output=True, text=True, cwd=ROOT)
    assert result.returncode == 0 and "baseline" in result.stdout


def test_baseline_cli_json_and_exit_codes(tmp_path, capsys):
    root, first, _ = make_repo(tmp_path, tags=["v1.0.0", "v1.2.0"])
    current = manifest_for(root, first, "release", "v1.2.0")
    path = tmp_path / "sources.json"
    path.write_text(json.dumps(current), encoding="utf-8")
    assert main(["baseline", "--manifest", str(path), "--json"]) == 0
    report = json.loads(capsys.readouterr().out)
    assert report["baseline"][0]["status"] == "current"
    behind = manifest_for(root, first, "release", "v1.0.0")
    path.write_text(json.dumps(behind), encoding="utf-8")
    assert main(["baseline", "--manifest", str(path)]) == 1
    assert "behind" in capsys.readouterr().out


def review_package(tmp_path):
    """A whole package to review, in a folder the review may write in."""
    return copy_fixture(tmp_path / "package")


def test_review_prompt_bundles_recorded_decisions(tmp_path):
    root = review_package(tmp_path)
    out = review_prompt(root, root / ".mukade" / "factory" / "review")
    text = (out / "PROMPT.md").read_text(encoding="utf-8")
    assert "Review AI" in text
    assert "REVIEW.md" in text  # the protocol names the expected artifact
    assert "Current delivery decisions (delivery.json)" in text
    assert "rewrites no capability" in text


def test_review_workbench_replaces_its_own_artifacts_only(tmp_path):
    root = review_package(tmp_path)
    out = review_prompt(root, root / ".mukade" / "factory" / "review")
    (out / "REVIEW.md").write_text("findings", encoding="utf-8")
    review_prompt(root, out)  # a previous review's artifact may be replaced
    assert not (out / "REVIEW.md").exists()
    (out / "notes.txt").write_text("mine", encoding="utf-8")
    with pytest.raises(ValueError):
        review_prompt(root, out)


def test_review_cli_runs_on_a_package_copy(tmp_path, capsys):
    root = review_package(tmp_path)
    assert main(["review", "--manifest", str(root / "sources.json")]) == 0
    printed = capsys.readouterr().out.strip()
    assert Path(printed, "PROMPT.md").is_file()


def test_suggested_commands_name_the_command_line_that_ran_the_factory(monkeypatch):
    from mukade import invocation
    monkeypatch.delenv("MUKADE_FACTORY_CLI", raising=False)
    assert invocation.command() == "mukade factory"
    for value, name in [("1", "mukade factory"), ("muro", "muro factory"),
                        ("plugin-cli", "mukade-plugin-cli factory"), ("synthesis", "mukade-synthesis factory")]:
        monkeypatch.setenv("MUKADE_FACTORY_CLI", value)
        assert invocation.command() == name


def test_baseline_shares_reads_only_in_one_report_and_preserves_input_order(tmp_path, monkeypatch):
    from mukade import baseline
    calls = []
    commit = "a" * 40

    def read(base, remote, *refs, options=()):
        calls.append((remote, refs, options))
        if remote.endswith("missing"):
            raise ValueError("unavailable")
        return f"{commit}\trefs/tags/v1\n" if options else f"{commit}\tHEAD\n"

    monkeypatch.setattr(baseline, "_ls_remote", read)
    manifest = {"sources": [
        {"id": name, "repo_path": path, "pin": pin, "commit": commit,
         **({"release": "v1"} if pin == "release" else {})}
        for name, path, pin in [("a", "repo", "head"), ("b", "missing", "head"),
                                ("c", "repo", "static"), ("d", "missing", "static"),
                                ("e", "repo", "release"), ("f", "repo", "release")]
    ]}
    rows = baseline_report(manifest, tmp_path)
    assert [row["id"] for row in rows] == list("abcdef")
    assert [row["status"] for row in rows] == ["current", "error", "frozen", "frozen", "current", "current"]
    assert len(calls) == 3
    commit = "b" * 40
    again = baseline_report(manifest, tmp_path)
    assert [row["status"] for row in again] == ["behind", "error", "frozen", "frozen", "drifted", "drifted"]
    assert len(calls) == 6


def test_hermes_chat_plugin_rejects_undeclared_tool_arguments(tmp_path):
    import importlib.util

    plugin_dir = tmp_path / "hermes_kit"
    plugin_dir.mkdir()
    kit_src = ROOT.parent / "src" / "chat" / "kits" / "hermes.py"
    kit_copy = plugin_dir / "__init__.py"
    kit_copy.write_text(kit_src.read_text(encoding="utf-8"), encoding="utf-8")
    (plugin_dir / "mukade.json").write_text(json.dumps({
        "exe": str(tmp_path / "never-spawned"),
        "harness": "hermes",
        "stop_timeout": 5,
        "tool_timeout": 5,
        "tools": [
            {
                "name": "chat_send",
                "description": "send",
                "inputSchema": {"type": "object", "properties": {"room_id": {"type": "string"}, "text": {"type": "string"}}},
            },
            {
                "name": "chat_join",
                "description": "join",
                "inputSchema": {"type": "object", "properties": {"room_id": {"type": "string"}, "role": {"type": "string"}}},
            },
        ],
    }), encoding="utf-8")
    spec = importlib.util.spec_from_file_location("mukade_hermes_kit_test", kit_copy)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)

    registered = {}

    class StubCtx:
        def register_hook(self, *_args, **_kwargs):
            pass

        def register_tool(self, *, name, handler, **_kwargs):
            registered[name] = handler

    mod.register(StubCtx())
    mod._sessions["s1"] = {"env": {"MUKADE_CHAT_ROOM_ID": "r1", "MUKADE_DATA_DIR": str(tmp_path)},
                           "turn": 1, "stop": None, "pending": None}
    send_resp = json.loads(registered["mukade_chat_send"]({"room_id": "r1", "text_file": "/etc/passwd"}, session_id="s1"))
    assert send_resp == {"error": "Unsupported argument: text_file"}
    join_resp = json.loads(registered["mukade_chat_join"]({"room_id": "r1", "host": True}, session_id="s1"))
    assert join_resp == {"error": "Unsupported argument: host"}


def test_git_remote_and_cache_guards_refuse_option_injection_unc_and_traversal(tmp_path):
    import zipfile
    from mukade import project, project_work, repin, sources

    for bad_url in ("--upload-pack=evil", "file://attacker.invalid/share/repo.git",
                    "file:////attacker.invalid/share/repo.git", "file:///C:\\back\\slash"):
        with pytest.raises(ValueError):
            sources.validate_repo_url(bad_url)
    for bad_path in ("--upload-pack=evil", "\\\\attacker\\share\\repo", "//attacker/share/repo"):
        with pytest.raises(ValueError):
            sources.validate_repo_path(bad_path, tmp_path)

    rows = baseline_report({"sources": [
        {"id": "bad-commit", "repo_path": "repo", "pin": "static", "commit": 12345},
        {"id": "bad-opt", "repo_url": "--upload-pack=evil", "pin": "head", "commit": "a" * 40},
    ]}, tmp_path)
    assert [r["status"] for r in rows] == ["error", "error"]

    with pytest.raises(ValueError, match="40-character hexadecimal SHA"):
        repin.compare({"id": "s", "repo_path": str(tmp_path), "commit": "--upload-pack=evil"}, tmp_path, "a" * 40)

    victim = tmp_path / "victim"
    victim.mkdir()
    (victim / "keep.txt").write_text("safe", encoding="utf-8")
    unpacked = tmp_path / "unpacked"
    (unpacked / "inputs" / "demo").mkdir(parents=True)
    (unpacked / "sources.json").write_text(json.dumps({
        "sources": [{"id": "demo", "commit": "../../victim"}]
    }), encoding="utf-8")
    assert project_work.seed_cache(unpacked, tmp_path / "cache" / "sub") == []
    assert (victim / "keep.txt").read_text(encoding="utf-8") == "safe"
    with pytest.raises(ValueError):
        project._entry(tmp_path / "cache", {"id": "demo", "commit": "../../victim"})

    mp = tmp_path / "bomb.mp"
    with zipfile.ZipFile(mp, "w", zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("mimetype", project.MIMETYPE, compress_type=zipfile.ZIP_STORED)
        zf.writestr("sources.json", '{"plugin":{"slug":"x","version":"0.1.0","pad":"' + ("a" * 1024) + '"}}')
    old_max = project.MAX_TEXT
    try:
        project.MAX_TEXT = 128
        with pytest.raises(ValueError, match="larger than"):
            project.declared_build_version(mp)
    finally:
        project.MAX_TEXT = old_max
