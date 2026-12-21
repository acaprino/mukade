"""Packs a real, small `.mp` with the repository's own factory, for the runtime's integration test.

    python make_project.py <repository> <out dir> <variant>

It reuses the fixtures the factory's own tests pack with (`tests/test_project_file.py`: a local Git source, a
package that validates), so there is one copy of how a valid package is made. Those modules import pytest at
the top; only their fixtures are used here, so a stand-in for pytest is enough and none is required on the
machine. `variant` changes the CHANGELOG, so two variants are two different files of one project. The
release the file carries has OpenCode, Claude Code and Codex adapters.
"""
import json
import sys
from pathlib import Path


class _Pytest:
    """Anything `pytest.x.y(...)` used as a decorator is the identity."""

    def __getattr__(self, name):
        return self

    def __call__(self, *args, **kwargs):
        return args[0] if len(args) == 1 and not kwargs and callable(args[0]) else self


def main(repository: Path, out: Path, variant: str) -> None:
    sys.path[:0] = [str(repository), str(repository / "tests")]
    sys.modules["pytest"] = _Pytest()
    import test_project_file as fixtures
    from mukade import project

    work = out / "work"
    if not work.exists():
        work.mkdir(parents=True)
        fixtures.make_upstream(work / "upstream")
    upstream = work / "upstream"
    commit = fixtures.git(upstream, "rev-parse", "HEAD")
    package = work / f"package-{variant}"
    fixtures.make_package(package, upstream, commit)
    if variant == "native":
        (out / "native-sources.json").write_text(json.dumps({
            "demo": {"repository": str(upstream), "commit": commit, "skills": {"paint": "SKILL.md"}},
        }), encoding="utf-8")
        (out / "native-workflows.json").write_text(json.dumps({
            "intents": [{"id": "art", "goal": "Paint a landscape", "steps": ["demo/skills/paint"]}],
        }), encoding="utf-8")
    (package / "CHANGELOG.md").write_text(f"# Changelog\n\n{variant}\n", encoding="utf-8")
    if variant == "collection":
        from zipfile import ZipFile
        # Two pinned inputs and a cross-source workflow, without a legacy aggregate build.
        original = project.pack(package, out / "base.mp", sources_cache=work / "cache")
        with ZipFile(original) as src, ZipFile(out / "collection.mp", "w") as archive:
            manifest = json.loads(src.read("sources.json"))
            manifest["sources"].append({**manifest["sources"][0], "id": "second"})
            delivery = json.loads(src.read("delivery.json"))
            delivery["decisions"].append({
                "source": "second", "content": "Checkout review", "form": "capability",
                "targets": ["x"], "reason": "Second step of the checkout workflow.",
            })
            updated = {"sources.json": json.dumps(manifest), "delivery.json": json.dumps(delivery)}
            for name in src.namelist():
                archive.writestr(name, updated.get(name, src.read(name)))
                if name.startswith("inputs/demo/"):
                    archive.writestr(name.replace("inputs/demo/", "inputs/second/"), src.read(name))
            archive.writestr("native-workflows.json", json.dumps({
                "intents": [{"id": "pair", "command": "pair", "goal": "Review a checkout flow",
                             "steps": ["demo/skills/demo", "second/skills/second"]}],
            }))
        return
    staged = fixtures.build_release(work / f"release-{variant}")     # the build's sources.json and capabilities, as `pack` checks
    adapters = staged / fixtures.SLUG / "adapters"
    (adapters / "opencode").mkdir(parents=True)
    (adapters / "opencode" / "package.json").write_text(
        json.dumps({"name": fixtures.SLUG, "version": "0.1.0", "type": "module", "main": "index.js"}), encoding="utf-8")
    (adapters / "opencode" / "index.js").write_text(
        f"// {variant}\nexport default async () => ({{}})\n", encoding="utf-8")
    (adapters / "opencode" / "INSTALL.md").write_text(
        "# Install\nAdd this folder's file URL to `plugins` in `opencode.json`.\n", encoding="utf-8")
    (adapters / "claude-code" / ".claude-plugin").mkdir(parents=True)
    (adapters / "claude-code" / ".claude-plugin" / "plugin.json").write_text(
        json.dumps({"name": fixtures.SLUG, "version": "0.1.0"}), encoding="utf-8")
    codex = adapters / "codex"
    (codex / ".codex-plugin").mkdir(parents=True)
    (codex / ".codex-plugin" / "plugin.json").write_text(
        json.dumps({"name": fixtures.SLUG, "version": "0.1.0"}), encoding="utf-8")
    (codex / "INSTALL.md").write_text(f"# Codex\n{variant}\n", encoding="utf-8")
    copilot = adapters / "vscode-copilot"
    copilot.mkdir()
    (copilot / "INSTALL.md").write_text("VS Code Copilot\n", encoding="utf-8")
    (copilot / "plugin.json").write_text(json.dumps({"name": fixtures.SLUG, "version": "0.1.0"}), encoding="utf-8")
    print(project.pack(package, out / f"{variant}.mp", sources_cache=work / "cache", release_dir=staged))


main(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3])
