"""A stdio MCP server exposing the factory's operations to a host agent.

The host AI (Claude Code, Codex, or any MCP client) keeps the judgment
(ADR-0008): the prepare_* tools stage PROMPT.md and evidence on disk for the
host to read, the host writes the resulting artifacts into the package with
its own file tools, and validate/check_sources/build verify and package them.
No tool here calls an LLM. Transport: newline-delimited JSON-RPC 2.0 on
stdin/stdout, one message per line.
"""
from __future__ import annotations

from pathlib import Path
from typing import Any, Callable

from .jsonrpc import capture_command as _captured, serve_tools

_PREPARED = ("Read PROMPT.md and the evidence it names in the returned directory, do the "
             "judgment yourself, write the resulting files into the package directory with "
             "your own file tools, then call validate.")


def _tool(name: str, description: str, properties: dict[str, Any], required: list[str]) -> dict[str, Any]:
    return {"name": name, "description": description,
            "inputSchema": {"type": "object", "properties": properties, "required": required}}


_MANIFEST = {"manifest": {"type": "string", "description": "Path to the package's sources.json"}}
_PROJECT = {"project": {"type": "string", "description": "Path to a .mp project file, instead of a manifest"}, **_MANIFEST}


def tool_definitions(allowed: frozenset[str] | set[str] | list[str] | None = None) -> list[dict[str, Any]]:
    """The tools the server lists: all of them, or only the named ones (`mukade factory mcp --tools`)."""
    return [tool for tool in _all_definitions() if allowed is None or tool["name"] in allowed]


def parse_tools(text: str) -> frozenset[str]:
    """The tools `--tools` names: a comma-separated list of names this server has, none empty.

    A host agent is given the server for one job (the desktop's simulator gives it two tools), and the
    text it works from may come from anyone: a tool it was not given must not be there to call.
    """
    names = [name.strip() for name in text.split(",")]
    if not text.strip() or not all(names):
        raise ValueError("--tools takes a comma-separated list of tool names, none of them empty")
    known = [tool["name"] for tool in _all_definitions()]
    unknown = [name for name in names if name not in known]
    if unknown:
        raise ValueError(f"--tools names {', '.join(unknown)}, which this server does not have (it has {', '.join(known)})")
    return frozenset(names)


def _all_definitions() -> list[dict[str, Any]]:
    return [
        _tool("validate", "Validate the package's capabilities, ROUTER.md, entries and delivery.", _MANIFEST, []),
        _tool("check_sources", "Verify pinned sources, licenses and plugin identity (contacts the pinned remotes).",
              {**_MANIFEST, "offline_pins": {"type": "boolean"}}, []),
        _tool("build", "Build a release of the package.",
              {**_MANIFEST, "out": {"type": "string", "description": "Stage under this folder instead of dist/"}}, []),
        _tool("baseline", "Report, read-only, how each source pin stands against its upstream (JSON).", _MANIFEST, []),
        _tool("prepare_intake", f"Stage a source's intake workbench. {_PREPARED}",
              {**_MANIFEST, "source_id": {"type": "string"}}, ["source_id"]),
        _tool("prepare_harmonize", f"Stage the harmonization prompt. {_PREPARED}", _MANIFEST, []),
        _tool("prepare_review", f"Stage the decisions-review prompt; write REVIEW.md into the staged directory. {_PREPARED}",
              {**_MANIFEST, "adversarial": {"type": "boolean", "description": "Withhold gold during baseline prediction"}}, []),
        _tool("eval_design", f"Stage the source-backed test designer and coverage inventory. {_PREPARED}",
              _MANIFEST, []),
        _tool("eval_check", "Check authored intent, activation and context coverage offline.", _MANIFEST, []),
        _tool("eval_prepare", "Stage blind routing, Jump-1 activation or multi-turn session cases.",
              {**_MANIFEST, "context": {"type": "boolean"}, "trigger": {"type": "boolean", "description": "Prepare Jump-1 trigger-eval-cases.json"},
               "runs": {"type": "integer", "minimum": 1, "description": "Independent run count (requires trigger=true)"}}, []),
        _tool("eval_score", "Score routing or trigger decisions, or reviewed multi-turn traces with context=true.",
              {**_MANIFEST, "decisions": {"type": "string"}, "context": {"type": "boolean"},
               "trigger": {"type": "boolean", "description": "Score Jump-1 trigger-eval-cases.json"}}, ["decisions"]),
        _tool("simulate_prepare",
              "Prepare the simulation of one request against a project's catalog. Returns {context, prompt}: "
              "classify the request yourself with the prompt (the decision is yours; Python never classifies), "
              "then call simulate_check with your answer. Name a .mp `project` or a `manifest`.",
              {**_PROJECT, "task": {"type": "string", "description": "The request to simulate"},
               "stack": {"type": "array", "items": {"type": "string"},
                         "description": "stack:* constraint tokens the request carries"}},
              ["task"]),
        _tool("simulate_check",
              "Validate your classification of a simulated request with the runtime's own rules. Returns the "
              "ordered steps, or why the answer is invalid (nothing is repaired). Pass the context "
              "simulate_prepare returned and your answer, a JSON object.",
              {**_PROJECT, "context": {"type": "object"}, "answer": {"type": "object"}},
              ["context", "answer"]),
        _tool("init_package",
              "Scaffold a new single-source package from a repository link: resolves the pin "
              "(newest non-prerelease tag; for an upstream without releases, static holds the commit that is "
              "there now and head follows every commit), verifies the license gate, writes sources.json. "
              "The goal and the curated selection are yours to supply.",
              {"directory": {"type": "string"}, "repo_url": {"type": "string"},
               "license": {"type": "string", "description": "MIT or Apache-2.0. Omit only for a source with no declared license"},
               "goal": {"type": "string", "description": "The source-specific intake goal"},
               "select": {"type": "array", "items": {"type": "string"}, "description": "Selected paths/patterns"},
               "slug": {"type": "string"}, "release": {"type": "string"}, "static": {"type": "boolean"},
               "head": {"type": "boolean"}},
              ["directory", "repo_url", "goal", "select"]),
        _tool("install_adapter",
              "Install a built host adapter into a harness home, with the host's own command "
              "(Claude Code, Codex, Pi, Hermes, DeepSeek or Antigravity) or config edit (OpenCode). The home path is the caller's.",
              {"adapter_dir": {"type": "string"}, "harness": {"type": "string"}, "home": {"type": "string"}},
              ["adapter_dir", "harness", "home"]),
    ]


def call_tool(name: str, arguments: dict[str, Any], default_manifest: Path,
              allowed: frozenset[str] | None = None) -> tuple[int, str]:
    """Run one tool. With `allowed` (the server's `--tools`) a tool outside it is refused before anything runs."""
    from . import cli

    if allowed is not None and name not in allowed:
        return 1, f"This server does not serve the tool {name}"
    manifest_arg = Path(arguments.get("manifest") or default_manifest)

    def with_manifest(run: Callable[[dict, Path, Path], int]) -> tuple[int, str]:
        def body() -> int:
            loaded = cli._read_manifest(manifest_arg)
            if loaded is None:
                return 1
            manifest, manifest_path, project_root = loaded
            return run(manifest, manifest_path, project_root)
        return _captured(body)

    if name == "validate":
        return with_manifest(lambda m, _p, root: cli._run_validate(m, root))
    if name == "check_sources":
        return with_manifest(lambda m, _p, root: cli._run_check_sources(m, root, bool(arguments.get("offline_pins"))))
    if name == "build":
        out = Path(arguments["out"]) if arguments.get("out") else None
        return with_manifest(lambda _m, path, root: cli._run_build(path, root, out, []))
    if name == "baseline":
        return with_manifest(lambda m, _p, root: cli._run_baseline(m, root, as_json=True))
    if name == "prepare_intake":
        return with_manifest(lambda m, _p, root: cli._run_intake(m, root, str(arguments["source_id"])))
    if name == "prepare_harmonize":
        return with_manifest(lambda _m, _p, root: cli._run_harmonize(root))
    if name == "prepare_review":
        return with_manifest(lambda _m, _p, root: cli._run_review(root, adversarial=bool(arguments.get("adversarial"))))
    if name in ("eval_design", "eval_check"):
        return with_manifest(lambda _m, _p, root: cli._run_suite(root, name.removeprefix("eval_")))
    if name in ("eval_prepare", "eval_score") and arguments.get("context"):
        if arguments.get("trigger") or arguments.get("runs", 1) != 1:
            return 1, "context cannot be combined with trigger or runs"
        decisions = Path(arguments["decisions"]) if name == "eval_score" else None
        return with_manifest(lambda _m, _p, root: cli._run_suite(root, name.removeprefix("eval_"), decisions=decisions))
    if name == "eval_prepare":
        trigger = bool(arguments.get("trigger"))
        raw_runs = arguments.get("runs", 1)
        if type(raw_runs) is not int or raw_runs < 1:
            return 1, "runs must be a positive integer"
        if raw_runs != 1 and not trigger:
            return 1, "runs requires trigger=true"
        return with_manifest(lambda _m, _p, root: cli._run_eval(root, True, None, trigger=trigger, runs=raw_runs))
    if name == "eval_score":
        trigger = bool(arguments.get("trigger"))
        return with_manifest(lambda _m, _p, root: cli._run_eval(root, False, Path(arguments["decisions"]), trigger=trigger))
    if name in ("simulate_prepare", "simulate_check"):
        mp = Path(arguments["project"]) if arguments.get("project") else None
        # A project file replaces the server's default manifest; naming both is refused.
        where = (mp, Path(arguments["manifest"]) if arguments.get("manifest") else (None if mp else default_manifest), None)
        if name == "simulate_prepare":
            return _captured(lambda: cli._run_simulate_prepare(*where, arguments.get("task"), arguments.get("stack") or []))
        return _captured(lambda: cli._run_simulate_check(*where, arguments.get("context"), arguments.get("answer")))
    if name == "init_package":
        def init_body() -> int:
            from .scaffold import scaffold_package
            path = scaffold_package(
                Path(arguments["directory"]), str(arguments["repo_url"]),
                slug=arguments.get("slug"), license_name=arguments.get("license"),
                goal=str(arguments["goal"]), selected=[str(s) for s in arguments["select"]],
                release=arguments.get("release"), head=bool(arguments.get("head")),
                static=bool(arguments.get("static")))
            print(path)
            return 0
        return _captured(init_body)
    if name == "install_adapter":
        def install_body() -> int:
            from .installer import install_adapter
            for line in install_adapter(Path(arguments["adapter_dir"]),
                                        str(arguments["harness"]), Path(arguments["home"])):
                print(line)
            return 0
        return _captured(install_body)
    return 1, f"Unknown tool: {name}"


def serve(default_manifest: Path, tools: frozenset[str] | None = None) -> int:
    """Serve MCP on stdio until stdin closes: every tool, or only `tools` (listed and callable alike)."""
    return serve_tools("mukade-factory", tool_definitions(tools),
                       lambda name, arguments: call_tool(name, arguments, default_manifest, tools))
