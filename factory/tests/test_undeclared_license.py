"""Absence of license terms is recorded throughout intake, packaging and offline reuse."""
import json
import subprocess

import pytest

from mukade import mcp, project
from mukade.cli import main
from mukade.release import build_release
from mukade.repin import compare
from mukade.sources import fetch_license_text, inspect_packaged_source, inspect_source
from test_project_file import git, make_package
from test_regressions import MIT
from test_repin import commit


@pytest.fixture
def upstream(tmp_path):
    root = tmp_path / "upstream"
    root.mkdir()
    git(root, "init", "-q")
    revision = commit(root, {"SKILL.md": "# Skill\n", "references/guide.md": "Notes\n",
                             "package.json": '{"name":"demo"}', "NOTICE": "Upstream credit\n"}, "initial")
    source = {"id": "demo", "repo_path": str(root), "pin": "static", "commit": revision,
              "selected_paths": ["SKILL.md", "references"]}
    return root, source


@pytest.mark.parametrize("interface", ["cli", "mcp"])
def test_scaffold_records_noassertion_when_the_license_is_omitted(tmp_path, upstream, interface):
    root, _ = upstream
    directory = tmp_path / "package"
    manifest = directory / "sources.json"
    if interface == "cli":
        assert main(["init", str(root), str(directory), "--static", "--goal", "Learn", "--select", "SKILL.md"]) == 0
    else:
        tool = next(t for t in mcp.tool_definitions() if t["name"] == "init_package")
        assert "license" not in tool["inputSchema"]["required"]
        status, message = mcp.call_tool("init_package", {"repo_url": str(root), "directory": str(directory),
                                       "goal": "Learn", "static": True, "select": ["SKILL.md"]}, manifest)
        assert status == 0, message
    assert json.loads(manifest.read_text(encoding="utf-8"))["sources"][0]["license"] == "NOASSERTION"
    assert main(["intake", "upstream", "--manifest", str(manifest)]) == 0


@pytest.mark.parametrize("path, content", [
    ("LICENSE", MIT),
    ("LiCeNcE.txt", "Use only for research."),
    ("references/COPYING.md", "All rights reserved."),
    ("package.json", '{"license": "GPL-3.0-only"}'),
    (".claude-plugin/plugin.json", '{"license": "Proprietary"}'),
    ("SKILL.md", "---\nname: demo\nlicense: CC-BY-4.0\n---\n# Skill"),
    ("SKILL.md", "<!-- SPDX-License-Identifier: Apache-2.0 -->"),
])
def test_omitting_a_license_cannot_bypass_existing_terms(tmp_path, upstream, path, content):
    root, source = upstream
    source.update(license="NOASSERTION", commit=commit(root, {path: content}, "license"))
    with pytest.raises(ValueError, match="license"):
        inspect_source(source, tmp_path)
    with pytest.raises(ValueError, match="license"):
        inspect_packaged_source(source, root)


@pytest.mark.parametrize("fields, problem", [
    ({"license": "MIT"}, "root LICENSE missing"),
    ({"license": "GPL-3.0"}, "license must be"),
    ({"license_path": "MISSING"}, "require a declared license"),
    ({"license_section": {}}, "require a declared license"),
])
def test_declared_license_still_requires_verification(tmp_path, upstream, fields, problem):
    _, source = upstream
    with pytest.raises(ValueError, match=problem):
        inspect_source({**source, **fields}, tmp_path)


def test_repin_detects_license_changes_outside_the_selection(tmp_path, upstream):
    root, source = upstream
    source["excluded_paths"] = ["LICENCE.md", "package.json"]
    new = commit(root, {"LICENCE.md": "Terms", "package.json": '{"license":"MIT"}'}, "license")
    diff = compare(source, tmp_path, new)
    assert diff["appeared"] == ["LICENCE.md"]
    assert diff["changed"] == ["package.json"]


def test_project_round_trip_keeps_notice_without_inventing_a_license(tmp_path, upstream):
    root, source = upstream
    assert fetch_license_text(source, tmp_path) is None
    package = make_package(tmp_path / "pkg", root, source["commit"])
    manifest = package / "sources.json"
    doc = json.loads(manifest.read_text(encoding="utf-8"))
    del doc["sources"][0]["license"]
    manifest.write_text(json.dumps(doc), encoding="utf-8")
    built = build_release(manifest, package, tmp_path / "dist")
    mp = project.pack(package, tmp_path / "project.mp", release_dir=built.parent)
    project.verify(mp, tmp_path / "cache")
    assert project.info(mp, tmp_path / "cache")["inputs"][0]["license"] == "NOASSERTION"
    unpacked = project.unpack(mp, tmp_path / "out")
    inputs = unpacked / "inputs" / "demo"
    assert not (inputs / "LICENSE").exists()
    pinned = subprocess.check_output(["git", "-C", str(root), "show", f"{source['commit']}:NOTICE"])
    assert (inputs / "NOTICE").read_bytes() == pinned
    root.rename(tmp_path / "unavailable")
    offline = build_release(unpacked / "sources.json", unpacked, tmp_path / "offline", packaged_inputs={"demo": inputs})
    for folder in (built, offline):
        assert not (folder / "LICENSES" / "demo.txt").exists()
        notice = (folder / "NOTICE.md").read_text(encoding="utf-8")
        assert "No license declared" in notice and "Upstream credit" in notice
        assert "LICENSES/demo.txt" not in notice
