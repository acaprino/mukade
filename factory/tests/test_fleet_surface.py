"""Tests for Fleet Surface compilation, uniform Umbrella Folding, and multi-plugin `--fleet` trigger evaluation."""
from __future__ import annotations

import json
from pathlib import Path

import pytest

from mukade import project
from mukade.cli import main as cli_main
from mukade.fleet import compile_fleet_surface, folded_umbrella_skill_md
from mukade.evals import prepare_fleet_trigger_eval, score_fleet_trigger_eval
from test_regressions import MIT


def _make_fleet_package(
    root: Path,
    *,
    slug: str,
    name: str,
    description: str,
    entries: list[tuple[str, str, list[str]]],
    replaces: list[str],
    always_on: str = "",
    trigger_cases: list[dict] | None = None,
) -> Path:
    pkg = root / slug
    (pkg / "capabilities").mkdir(parents=True)
    all_caps: list[str] = []
    for _, _, cap_ids in entries:
        for cid in cap_ids:
            if cid not in all_caps:
                all_caps.append(cid)
    if not all_caps:
        all_caps = [f"{slug}-core"]

    router_lines = [
        f"# {name} router",
        "",
        "| id | role | when | after | outputs | intents |",
        "|---|---|---|---|---|---|",
    ]
    for cid in all_caps:
        title = cid.replace("-", " ").title()
        intent_id = f"{slug}.{cid}"
        router_lines.append(f"| {cid} | {cid}-role | — | — | {cid}_out | {intent_id} |")
        (pkg / "capabilities" / f"{cid}.md").write_text(
            "---\n"
            f"id: {cid}\n"
            f"role: {cid}-role\n"
            "when: —\n"
            "after: []\n"
            f'outputs: ["{cid}_out"]\n'
            'checks: ["done_ok"]\n'
            f'intents: [{{"id": "{intent_id}", "description": "Run {title}.", "excludes": ["Unrelated work."]}}]\n'
            'tools: [{"name": "file-access", "purpose": "Read files.", "required": true}]\n'
            "hooks: []\n"
            "conflicts: []\n"
            "---\n\n"
            f"# {title}\n\nDo {title}.\n\n## Output handoff\n\nReturn `{cid}_out` as JSON `{{\"ok\": true}}`.\n\n"
            "## Checks\n\n- **done_ok**: verified.\n\n"
            f"## Sources\n\nSource: {slug}-src (MIT).\n",
            encoding="utf-8",
        )
    (pkg / "ROUTER.md").write_text("\n".join(router_lines) + "\n", encoding="utf-8")

    manifest = {
        "plugin": {
            "slug": slug,
            "name": name,
            "command": slug,
            "version": "0.1.0",
            "description": description,
            "replaces": replaces,
        },
        "sources": [
            {
                "id": f"{slug}-src",
                "repo_url": f"https://example.com/{slug}.git",
                "commit": "a" * 40,
                "pin": "static",
                "license": "MIT",
                "selected_paths": ["SKILL.md"],
            }
        ],
    }
    (pkg / "sources.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")

    decisions = [
        {
            "source": f"{slug}-src",
            "content": "SKILL.md procedures",
            "form": "capability",
            "targets": all_caps,
            "reason": "On-demand procedures.",
        }
    ]
    delivery: dict = {"decisions": decisions}
    if always_on:
        decisions.append(
            {
                "source": f"{slug}-src",
                "content": "session policy",
                "form": "always-on",
                "targets": [],
                "reason": "Standing policy.",
            }
        )
        delivery["always_on"] = always_on
    (pkg / "delivery.json").write_text(json.dumps(delivery, indent=2), encoding="utf-8")

    if entries:
        per_entry_abs = max(1, len(replaces) // len(entries)) if replaces else 0
        cursor = 0
        entry_objs = []
        for idx, (ename, edesc, cap_ids) in enumerate(entries):
            chunk = (
                replaces[cursor:]
                if idx == len(entries) - 1
                else replaces[cursor : cursor + per_entry_abs]
            )
            cursor += per_entry_abs
            obj: dict = {"name": f"{slug}-{ename}", "description": edesc, "capabilities": cap_ids}
            if chunk:
                obj["absorbs"] = chunk
            entry_objs.append(obj)
        (pkg / "entries.json").write_text(json.dumps({"entries": entry_objs}, indent=2), encoding="utf-8")

    if trigger_cases is not None:
        (pkg / "trigger-eval-cases.json").write_text(
            json.dumps({"cases": trigger_cases}, indent=2),
            encoding="utf-8",
        )
    return pkg


def test_compile_fleet_surface_unfolded_deduplicates_mukade_system_and_adds_co_invocation(tmp_path):
    alpha = _make_fleet_package(
        tmp_path,
        slug="alpha",
        name="Alpha",
        description="Use when diagnosing software failures or coordinating engineering maps.",
        entries=[
            ("eng", "Use when diagnosing bugs. Not for docs.", ["eng-debug"]),
            ("docs", "Use when drafting specs. Not for bugs.", ["doc-draft"]),
        ],
        replaces=["orig-debug", "orig-docs"],
        always_on="# Alpha policy\n\nAlways state root cause before fix.\n",
    )
    beta = _make_fleet_package(
        tmp_path,
        slug="beta",
        name="Beta",
        description="Use when designing UX flows, interaction feedback, perceived latency, or UI motion.",
        entries=[
            ("motion", "Use when fixing missing immediate feedback or UI motion. Not for static flows.", ["ui-motion"]),
            ("ux", "Use when designing UX flows. Not for motion.", ["ux-flow"]),
        ],
        replaces=["orig-motion", "orig-ux"],
    )

    # 3 skills (alpha) + 3 skills (beta) = 6 <= 15 -> stays unfolded.
    surface = compile_fleet_surface([beta, alpha], budget=15)
    assert surface.folded is False
    assert [s["name"] for s in surface.skills] == [
        "alpha-eng",
        "alpha-docs",
        "alpha",
        "beta-motion",
        "beta-ux",
        "beta",
    ]
    assert surface.system_prompt.count("# Mukade system") == 1
    assert "# Mukade system: Alpha" not in surface.system_prompt
    assert "# Mukade system: Beta" not in surface.system_prompt
    assert surface.system_prompt.count("Work in the current checkout.") == 1
    assert "touches more than one domain" in surface.system_prompt
    assert "invoke every matching skill across plugins together" in surface.system_prompt
    assert "# Alpha policy" in surface.system_prompt
    for orig in ("orig-debug", "orig-docs", "orig-motion", "orig-ux"):
        assert orig in surface.system_prompt


def test_compile_fleet_surface_uniform_umbrella_folding_preserves_semantic_description_with_many_replaces(tmp_path):
    alpha = _make_fleet_package(
        tmp_path,
        slug="alpha",
        name="Alpha",
        description="Use when diagnosing software failures or coordinating engineering maps.",
        entries=[
            ("eng", "Use when diagnosing bugs. Not for docs.", ["eng-debug"]),
            ("docs", "Use when drafting specs. Not for bugs.", ["doc-draft"]),
        ],
        replaces=["orig-debug", "orig-docs"],
    )
    many_replaces = [f"absorbed-design-skill-number-{i:02d}" for i in range(46)]
    beta = _make_fleet_package(
        tmp_path,
        slug="beta",
        name="Beta",
        description=(
            "Use when designing UX flows and wireframes; building landing pages; "
            "auditing accessibility, layout, interaction feedback, perceived latency, and UI motion."
        ),
        entries=[
            ("motion", "Use when fixing missing immediate feedback or UI motion. Not for static flows.", ["ui-motion"]),
            ("ux", "Use when designing UX flows. Not for motion.", ["ux-flow"]),
            ("web", "Use when building landing pages. Not for app flows.", ["web-page"]),
        ],
        replaces=many_replaces,
    )

    # Unfolded is 3 + 4 = 7 skills; with budget=5 (or unmanaged_skills=10 at budget=15), uniform folding triggers.
    surface = compile_fleet_surface([beta, alpha], budget=15, unmanaged_skills=10)
    assert surface.folded is True
    assert [s["name"] for s in surface.skills] == ["alpha", "beta"]

    by_name = {s["name"]: s["description"] for s in surface.skills}
    assert len(by_name["beta"]) <= 1024
    # Semantic triggers must never be truncated away by 46 absorbed skill names.
    assert "interaction feedback, perceived latency, and UI motion" in by_name["beta"]
    assert "for one area invoke that beta-*" not in by_name["beta"]
    # All 46 absorbed names remain present in the Fleet System Block so absorbed-name lookup still works.
    for orig in many_replaces:
        assert orig in surface.system_prompt

    # Folded SKILL.md uses single-coordinator --brief workflow with no dangling `<beta- skill>` references.
    folded_md = folded_umbrella_skill_md(beta, host="codex")
    assert "`beta-…`" not in folded_md
    assert "--brief" in folded_md
    assert "tool of the `beta` server" in folded_md


@pytest.mark.parametrize("server", ["beta", "beta-coordinator"])
@pytest.mark.parametrize("filename", ["mukade.py", "muro.py"])
def test_folding_preserves_the_packaged_server_even_with_an_imported_namesake(tmp_path, server, filename):
    beta = _make_fleet_package(tmp_path, slug="beta", name="Beta", description="Use when checking files.",
                               entries=[("files", "Use when checking files.", ["check-files"])], replaces=[])
    config = beta / "release/beta/adapters/codex/mcp.json"
    config.parent.mkdir(parents=True)
    servers = {"beta": {"command": "other", "args": []}}
    servers[server] = {"command": "python", "args": ["${PLUGIN_ROOT}/skills/beta/" + filename, "coordinator-server"]}
    config.write_text(json.dumps({"mcpServers": servers}), encoding="utf-8")
    folded = folded_umbrella_skill_md(beta, host="claude-code")
    assert f"/skills/beta/{filename}" in folded
    assert f"call `coordinate` on `{server}`" in folded
    assert f"tool of the `{server}` server" in folded
    umbrella = compile_fleet_surface([beta]).skills[-1]
    assert ("multi-area coordinator" in umbrella["description"]) == (server == "beta-coordinator")


def test_cli_fleet_trigger_eval_projects_per_package_cases_and_supports_mp_and_fleet_cases(tmp_path, capsys):
    alpha_dir = _make_fleet_package(
        tmp_path,
        slug="alpha",
        name="Alpha",
        description="Use when diagnosing software failures or coordinating engineering maps.",
        entries=[
            ("eng", "Use when diagnosing bugs. Not for docs.", ["eng-debug"]),
            ("docs", "Use when drafting specs. Not for bugs.", ["doc-draft"]),
        ],
        replaces=["orig-debug", "orig-docs"],
        trigger_cases=[
            {
                "id": "fix-bug",
                "task": "Indaga perché il calcolo del carrello restituisce zero.",
                "expect": {"action": "invoke", "skills": ["alpha-eng"]},
            },
            {
                "id": "abstain-ui-motion",
                "task": "Aggiungi una transizione fluida al drawer mobile.",
                "expect": {"action": "abstain", "skills": []},
            },
        ],
    )
    beta_dir = _make_fleet_package(
        tmp_path,
        slug="beta",
        name="Beta",
        description="Use when fixing frustrating UX, missing immediate feedback, perceived latency, or UI motion.",
        entries=[
            ("motion", "Use when fixing missing immediate feedback or UI motion. Not for static flows.", ["ui-motion"]),
            ("ux", "Use when designing UX flows. Not for motion.", ["ux-flow"]),
        ],
        replaces=["orig-motion", "orig-ux"],
        trigger_cases=[
            {
                "id": "dictation-feedback",
                "task": "Mentre detto su mobile non ho feedback immediato che stia ascoltando e non appare nulla subito.",
                "expect": {"action": "invoke", "skills": ["beta-motion"]},
            },
            {
                "id": "abstain-weather",
                "task": "Che tempo fa a Roma domani?",
                "expect": {"action": "abstain", "skills": []},
            },
        ],
    )

    # Pack alpha into a real .mp archive to verify --fleet accepts both .mp files and directories.
    sources_cache = tmp_path / "src-cache"
    src_entry = sources_cache / "alpha-src" / ("a" * 40)
    src_entry.mkdir(parents=True)
    (src_entry / "SKILL.md").write_text("# Stub\n", encoding="utf-8")
    (src_entry / "LICENSE").write_text(MIT, encoding="utf-8")
    project._seal(sources_cache, json.loads((alpha_dir / "sources.json").read_text(encoding="utf-8"))["sources"][0])
    (alpha_dir / "project.json").write_text(
        json.dumps(
            {
                "schema": 1,
                "name": "Alpha",
                "slug": "alpha",
                "version": "0.1.0",
                "author": "tester",
                "created": "2026-12-09T00:00:00Z",
                "changed": "2026-12-09T00:00:00Z",
                "repository": None,
                "builtin": False,
            }
        ),
        encoding="utf-8",
    )
    (alpha_dir / "records.json").write_text(json.dumps({"records": []}), encoding="utf-8")
    (alpha_dir / "history.json").write_text(json.dumps({"runs": []}), encoding="utf-8")
    (alpha_dir / "CHANGELOG.md").write_text("# Alpha 0.1.0\n", encoding="utf-8")
    alpha_mp = tmp_path / "alpha.mp"
    project.pack(alpha_dir, alpha_mp, sources_cache=sources_cache)

    # 1. Folded fleet (3 + 3 = 6 > budget 4): projected per-package scoring.
    mp_cache = tmp_path / "mp-cache"
    out_dir = tmp_path / "fleet-prep"
    assert (
        cli_main(
            [
                "eval",
                "prepare",
                "--trigger",
                "--fleet",
                str(alpha_mp),
                str(beta_dir),
                "--budget",
                "4",
                "--cache",
                str(mp_cache),
                "--out",
                str(out_dir),
            ]
        )
        == 0
    )
    capsys.readouterr()
    ctx_doc = json.loads((out_dir / "contexts.json").read_text(encoding="utf-8"))
    assert ctx_doc["folded"] is True
    by_task = {val["task"]: (cid, val) for cid, val in ctx_doc["cases"].items()}

    def dec(task: str, action: str, skills: list[str]) -> tuple[str, dict]:
        cid, ctx = by_task[task]
        return cid, {**ctx, "action": action, "skills": skills, "reason": "Fleet test."}

    decisions = dict(
        [
            dec("Indaga perché il calcolo del carrello restituisce zero.", "invoke", ["alpha"]),
            # Beta triggers on alpha's abstain-ui-motion case -> alpha abstained, so alpha:abstain-ui-motion PASSES!
            dec("Aggiungi una transizione fluida al drawer mobile.", "invoke", ["beta"]),
            # Co-invocation of alpha + beta on mobile dictation symptom -> beta:dictation-feedback PASSES!
            dec(
                "Mentre detto su mobile non ho feedback immediato che stia ascoltando e non appare nulla subito.",
                "invoke",
                ["alpha", "beta"],
            ),
            dec("Che tempo fa a Roma domani?", "abstain", []),
        ]
    )
    dec_file = tmp_path / "fleet-decisions.json"
    dec_file.write_text(json.dumps({"decisions": decisions}), encoding="utf-8")
    assert (
        cli_main(
            [
                "eval",
                "score",
                "--trigger",
                "--fleet",
                str(alpha_mp),
                str(beta_dir),
                "--budget",
                "4",
                "--cache",
                str(mp_cache),
                str(dec_file),
            ]
        )
        == 0
    )
    scored = json.loads(capsys.readouterr().out)
    assert scored["folded"] is True
    assert scored["passed"] == scored["total"] == 4
    assert scored["over_trigger_count"] == 0 and scored["zero_load_count"] == 0

    # 2. Explicit --cases fleet-wide file requiring co-invocation ["alpha", "beta"].
    fleet_cases = tmp_path / "fleet-cases.json"
    fleet_cases.write_text(
        json.dumps(
            {
                "cases": [
                    {
                        "id": "co-invoke-dictation-ux-bug",
                        "task": "La dettatura mobile non mostra feedback immediato e non appare nulla mentre parlo.",
                        "expect": {"action": "invoke", "skills": ["alpha", "beta"]},
                    },
                    {
                        "id": "global-abstain-weather",
                        "task": "Qual è la capitale del Portogallo?",
                        "expect": {"action": "abstain", "skills": []},
                    },
                ]
            }
        ),
        encoding="utf-8",
    )
    exact_prep = prepare_fleet_trigger_eval(
        [alpha_mp, beta_dir], tmp_path / "exact-prep", budget=4, cases_path=fleet_cases, cache_root=mp_cache
    )
    exact_ctx = json.loads((exact_prep / "contexts.json").read_text(encoding="utf-8"))
    exact_by_task = {val["task"]: (cid, val) for cid, val in exact_ctx["cases"].items()}
    only_alpha_decisions = {
        exact_by_task["La dettatura mobile non mostra feedback immediato e non appare nulla mentre parlo."][0]: {
            **exact_by_task["La dettatura mobile non mostra feedback immediato e non appare nulla mentre parlo."][1],
            "action": "invoke",
            "skills": ["alpha"],
            "reason": "Missed beta co-invocation.",
        },
        exact_by_task["Qual è la capitale del Portogallo?"][0]: {
            **exact_by_task["Qual è la capitale del Portogallo?"][1],
            "action": "abstain",
            "skills": [],
            "reason": "General trivia.",
        },
    }
    only_alpha_path = tmp_path / "only-alpha.json"
    only_alpha_path.write_text(json.dumps({"decisions": only_alpha_decisions}), encoding="utf-8")
    exact_report = score_fleet_trigger_eval(
        [alpha_mp, beta_dir], only_alpha_path, budget=4, cases_path=fleet_cases, cache_root=mp_cache
    )
    assert exact_report["total"] == 2 and exact_report["passed"] == 1
    assert exact_report["failures"][0]["id"] == "co-invoke-dictation-ux-bug"


def test_unfolded_fleet_scoring_separates_sibling_capture_from_zero_load_and_umbrella_hijack(tmp_path):
    alpha_dir = _make_fleet_package(
        tmp_path,
        slug="alpha",
        name="Alpha",
        description="Use when diagnosing software failures.",
        entries=[
            ("eng", "Use when diagnosing bugs. Not for docs.", ["eng-debug"]),
            ("docs", "Use when drafting specs. Not for bugs.", ["doc-draft"]),
        ],
        replaces=["orig-debug", "orig-docs"],
        trigger_cases=[
            {
                "id": "fix-bug",
                "task": "Indaga perché il calcolo del carrello restituisce zero.",
                "expect": {"action": "invoke", "skills": ["alpha-eng"]},
            },
            {
                "id": "abstain-ui",
                "task": "Aggiungi una transizione fluida al drawer mobile.",
                "expect": {"action": "abstain", "skills": []},
            },
        ],
    )
    beta_dir = _make_fleet_package(
        tmp_path,
        slug="beta",
        name="Beta",
        description="Use when fixing frustrating UX or UI motion.",
        entries=[
            ("motion", "Use when fixing missing immediate feedback or UI motion. Not for static flows.", ["ui-motion"]),
            ("ux", "Use when designing UX flows. Not for motion.", ["ux-flow"]),
        ],
        replaces=["orig-motion", "orig-ux"],
        trigger_cases=[
            {
                "id": "dictation-feedback",
                "task": "Mentre detto su mobile non ho feedback immediato che stia ascoltando.",
                "expect": {"action": "invoke", "skills": ["beta-motion"]},
            },
        ],
    )

    prep = prepare_fleet_trigger_eval([alpha_dir, beta_dir], tmp_path / "unfolded-prep", budget=15)
    ctx_doc = json.loads((prep / "contexts.json").read_text(encoding="utf-8"))
    assert ctx_doc["folded"] is False
    by_task = {val["task"]: (cid, val) for cid, val in ctx_doc["cases"].items()}

    def dec(task: str, action: str, skills: list[str]) -> tuple[str, dict]:
        cid, ctx = by_task[task]
        return cid, {**ctx, "action": action, "skills": skills, "reason": "Test."}

    decisions = dict(
        [
            # Unfolded umbrella hijack on alpha:fix-bug (picked "alpha" instead of "alpha-eng").
            dec("Indaga perché il calcolo del carrello restituisce zero.", "invoke", ["alpha"]),
            # Over-trigger on alpha:abstain-ui (alpha-eng triggered when alpha should abstain).
            dec("Aggiungi una transizione fluida al drawer mobile.", "invoke", ["alpha-eng", "beta-motion"]),
            # Sibling capture on beta:dictation-feedback: alpha-eng triggered alone, so the host did load a skill,
            # but none of beta's. It is not a zero load.
            dec("Mentre detto su mobile non ho feedback immediato che stia ascoltando.", "invoke", ["alpha-eng"]),
        ]
    )
    dec_path = tmp_path / "unfolded-decisions.json"
    dec_path.write_text(json.dumps({"decisions": decisions}), encoding="utf-8")
    report = score_fleet_trigger_eval([alpha_dir, beta_dir], dec_path, budget=15)
    assert report["folded"] is False
    assert report["passed"] == 0 and report["total"] == 3
    assert report["umbrella_hijack_count"] == 1
    assert report["wrong_skill_count"] == 1
    assert report["over_trigger_count"] == 1
    assert report["sibling_capture_count"] == 1
    assert report["zero_load_count"] == 0
    # alpha:fix-bug loaded a skill of alpha (the wrong one); beta:dictation-feedback loaded none of beta's.
    assert report["in_scope_any_trigger_rate"] == 0.5
    assert report["unscored_decision_count"] == 0

    # The same case answered with a real abstention is a zero load, not a capture.
    abstained = dict(decisions)
    abstained.update([dec("Mentre detto su mobile non ho feedback immediato che stia ascoltando.", "abstain", [])])
    dec_path.write_text(json.dumps({"decisions": abstained}), encoding="utf-8")
    report = score_fleet_trigger_eval([alpha_dir, beta_dir], dec_path, budget=15)
    assert report["zero_load_count"] == 1 and report["sibling_capture_count"] == 0

    # A missing decision is unscored: it is not counted as a skill that loaded.
    dec_path.write_text(json.dumps({"decisions": {}}), encoding="utf-8")
    report = score_fleet_trigger_eval([alpha_dir, beta_dir], dec_path, budget=15)
    assert report["passed"] == 0 and report["unscored_decision_count"] == 3
    assert report["in_scope_any_trigger_rate"] == 0.0 and report["zero_load_count"] == 0

    # Duplicate slug in fleet must fail cleanly.
    with pytest.raises(ValueError, match="duplicate plugin slug"):
        compile_fleet_surface([alpha_dir, alpha_dir])

    # --fleet without --trigger must be rejected by argparse.
    with pytest.raises(SystemExit):
        cli_main(["eval", "prepare", "--fleet", str(alpha_dir)])


def test_runtime_turn_reminder_omits_folded_entries_when_sibling_skill_folders_are_absent(tmp_path, capsys):
    from mukade.runtime import runtime_main

    skills_root = tmp_path / "adapter" / "skills"
    pkg_dir = _make_fleet_package(
        skills_root,
        slug="alpha",
        name="Alpha",
        description="Use when diagnosing software failures.",
        entries=[
            ("eng", "Use when diagnosing bugs. Not for docs.", ["eng-debug"]),
            ("docs", "Use when drafting specs. Not for bugs.", ["doc-draft"]),
        ],
        replaces=["orig-debug"],
    )
    # Folded tree: `skills/alpha/entries.json` exists for Jump-2 `--focus`, while `skills/alpha-eng` is absent.
    assert runtime_main(["turn-reminder", "--package", str(pkg_dir), "--project", str(tmp_path)]) == 0
    folded_out = capsys.readouterr().out.strip()
    assert "alpha-eng" not in folded_out and "alpha-docs" not in folded_out
    assert "invoke `alpha` before covered work" in folded_out

    # Unfolded tree: once a sibling `skills/alpha-eng/SKILL.md` exists, entries are listed normally.
    (skills_root / "alpha-eng").mkdir()
    (skills_root / "alpha-eng" / "SKILL.md").write_text("---\nname: alpha-eng\n---\n", encoding="utf-8")
    assert runtime_main(["turn-reminder", "--package", str(pkg_dir), "--project", str(tmp_path)]) == 0
    unfolded_out = capsys.readouterr().out.strip()
    assert "alpha-eng" in unfolded_out and "alpha-docs" in unfolded_out
