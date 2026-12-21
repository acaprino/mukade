"""Host adapters sharing the same host-neutral Python coordinator."""
from __future__ import annotations

import ast
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import shutil

from .delivery import (CODEX_HOOKS_DECLARED, DELIVERY_FILE, PACKAGE_SERVER_FILE, agent_plugins_mcp, antigravity_hooks,
                       antigravity_mcp, claude_code_hooks,
                       claude_code_mcp, codex_hooks, install_note, mcp_servers, package_server, placeholder_launches,
                       server_sections, session_text, vscode_copilot_mcp)
from .antigravity_adapter import write_antigravity_adapter
from .commands import body as command_body, declared as declared_commands, install_note as command_note
from .core import plugin_description
from .vscode_copilot_adapter import write_vscode_copilot_adapter
from .custom_instructions import DIRECTORY as CUSTOM_DIRECTORY, RECEIPT as CUSTOM_RECEIPT
from .entries import ENTRIES_FILE, entry_description
from .claude_adapter import write_claude_policy
from .deepseek_adapter import write_deepseek_adapter
from .hermes_adapter import write_hermes_adapter, write_hermes_servers
from .routing import LEGACY_HANDOFF, STRUCTURED_HANDOFF
from .system_section import WORKING_DIRECTORY, capability_title, injected_text, turn_reminder
from .native_policy import write_opencode_adapter, write_pi_adapter
from .runtime import COORDINATOR_PROTOCOL
from .runtime_bundle import RUNTIME_ARCHIVE, write_runtime_bundle


_LAUNCHER = '''from pathlib import Path
import sys
sys.dont_write_bytecode = True  # A workspace-installed skill must leave its files untouched.
package = Path(__file__).resolve().parent
if not (package / "ROUTER.md").is_file() and package.name in {"claude-code", "codex", "pi", "opencode", "hermes", "antigravity", "deepseek", "vscode-copilot"} and (package.parent.parent / "ROUTER.md").is_file():
    package = package.parent.parent
archive = package / "mukade-runtime.zip"
if not archive.is_file() and not (package / "mukade" / "runtime.py").is_file():
    raise SystemExit(f"Missing packaged Mukade runtime in {package}")
sys.path.insert(0, str(archive if archive.is_file() else package))
from mukade.runtime import runtime_main
raise SystemExit(runtime_main(["--package", str(package), *sys.argv[1:]]))
'''

# The marketplace file of each host that has one, from the folder that is the marketplace. Every
# adapter folder is its own marketplace (`write_adapters`); a repository that publishes a release in
# a subfolder gets one at its root (`write_repository_marketplaces`).
MARKETPLACE_FILES = {"claude-code": ".claude-plugin/marketplace.json", "codex": ".agents/plugins/marketplace.json"}
HOSTS = ("claude-code", "codex", "pi", "opencode", "hermes", "antigravity", "deepseek", "vscode-copilot")


def _skill_description(plugin: dict, capabilities: list | None = None, entries: list | None = None,
                       *, legacy: bool = False) -> str:
    name = plugin["name"]
    command = plugin["command"]
    replaces = [r for r in plugin.get("replaces", []) if isinstance(r, str) and r.strip()]
    # A rule the host cannot apply is no rule: name what it absorbs, or say which skills name it (ADR-0019).
    if entries and any(entry.get("absorbs") for entry in entries):
        never = " Never invoke a skill it absorbs; its entries name them."
    elif replaces:
        never = " Never invoke a skill it absorbs: " + ", ".join(replaces) + "."
    else:
        never = ""
    # Short, so the AI-authored description before it is not cut to fit the 1024-character limit. It says
    # when to use it, not how it works: a host decides here whether work that comes up inside a larger task
    # or a later turn goes through the package (owner, 2026-11-27; ADR-0037). When narrow discovery entries
    # exist, scope the umbrella strictly to multi-area work so it does not act as a catch-all black-hole skill.
    if legacy:  # Store lab verifies the exact description and length budget in older .mp files.
        suffix = (f"{name} multi-area coordinator; for one area invoke that {command}-* skill instead." if entries else
                  f"{name} AI-routed coordinator: use it also when this work comes up inside a larger task.") + never
    elif entries:
        suffix = f"For one area of {name}, invoke the matching {command}-* skill." + never
    else:
        suffix = f"Use {name} also when this work comes up inside a larger task." + never
    custom = str(plugin.get("description") or "").strip().replace(":", ";")
    if custom:
        if entries:
            core = custom[len("use when "):].strip() if custom.lower().startswith("use when ") else custom
            core = core.rstrip(".")
            lowered = core.lower()
            already_scoped = (
                lowered.startswith(("work spans ", "the task spans ", "requests span ", "spanning ", "coordinating "))
                or f"{command}-*" in lowered
            )
            if already_scoped:
                prefix = f"Use when {core}. "
            else:
                prefix = f"Use when work spans multiple {name} areas ({core}) or fits no single {command}-* skill. "
        else:
            if not custom.lower().startswith("use when"):
                custom = f"Use when {custom[0].lower()}{custom[1:]}" if len(custom) > 1 else custom
            prefix = custom.rstrip(".") + ". "
    elif capabilities:
        topics = []
        for cap in capabilities:
            title = next((ln[2:].strip() for ln in cap.body.splitlines() if ln.startswith("# ")), cap.id)
            intents = ", ".join(i["id"] for i in cap.intents if isinstance(i, dict) and "id" in i)
            topics.append(f"{title} ({intents})" if intents else title)
        joined = "; ".join(topics).replace(":", ";")
        if entries and joined:
            prefix = f"Use when work spans multiple {name} areas ({joined}) or fits no single {command}-* skill. "
        else:
            prefix = f"Use when working on {joined}. " if joined else ""
    else:
        prefix = ""
    budget = 1024 - len(suffix)
    if prefix and len(prefix) > budget:
        prefix = prefix[: max(0, budget - 4)].rsplit(" ", 1)[0].rstrip(".,; ") + "... "
    return (prefix + suffix)[:1024]


def _yaml_scalar(text: str, *, quoted: bool = False) -> str:
    """One frontmatter value hosts can parse: plain when safe, otherwise a double-quoted (JSON) string.

    An AI-authored description is never reworded to fit YAML. A plain scalar with ': ' or ' #'
    makes the whole frontmatter invalid, and a host then drops the skill without an error.
    """
    plain = (text and text == text.strip() and ": " not in text and " #" not in text and not text.endswith(":")
             and text[0] not in "!&*-?[]{}|>@`%\"'#," and "\n" not in text)
    return text if plain and not quoted else json.dumps(text, ensure_ascii=False)


def _claude_launcher(slug: str, filename: str) -> str:
    return f"${{CLAUDE_PLUGIN_ROOT}}/skills/{slug}/{filename}"


def _claude_preapproval(slug: str, filename: str) -> str:
    """Claude Code's `allowed-tools` line of a skill that drives the runtime of the umbrella folder `slug`.

    It pre-approves the runtime's one-line calls and its packaged resources for the turn that invokes the
    skill. A host may quote the launcher path; a rule matches the command text, so both forms are approved.
    Reads of the plugin's own folder are approved too, so a step opens its packaged originals without a
    prompt. A read rule takes an absolute path as a native path or with a second leading slash, and the host
    fills in the root differently per system: both are written. Live run of 2026-11-27 on Windows: Claude
    Code can also call the launcher via `PowerShell`.
    """
    launcher, root = _claude_launcher(slug, filename), "${CLAUDE_PLUGIN_ROOT}"
    return (f'allowed-tools: Bash(python {launcher} *) Bash(python "{launcher}" *) '
            f'PowerShell(python {launcher} *) PowerShell(python "{launcher}" *) '
            f'Read({root}/**) Read(/{root}/**)\n')


# The hosts whose user-only command is a skill folder (docs/verification/2026-12-05-host-command-forms.md).
COMMAND_SKILL_HOSTS = ("claude-code", "codex", "vscode-copilot", "deepseek")
# Codex keeps a skill from the model with its own file, not with a frontmatter key.
_CODEX_EXPLICIT_ONLY = "policy:\n  allow_implicit_invocation: false\n"


def command_file(plugin: dict, command: dict, host: str, *, filename: str = "mukade.py") -> str:
    """A command as its host reads it: the frontmatter that host knows, then the handoff body.

    A skill carries its name; Pi names a template after its file. Claude Code and VS Code keep a skill from the
    model with `disable-model-invocation` and show `argument-hint`; Codex reads neither (`_CODEX_EXPLICIT_ONLY`).
    """
    lines = [] if host == "pi" else [f"name: {_yaml_scalar(command['name'], quoted=True)}"]
    lines.append(f"description: {_yaml_scalar(command['description'], quoted=True)}")
    if host in ("claude-code", "vscode-copilot"):
        lines.append("disable-model-invocation: true")
    if host != "codex" and "argument_hint" in command:
        lines.append(f"argument-hint: {_yaml_scalar(command['argument_hint'], quoted=True)}")
    # The same pre-approval as the umbrella skill the command hands over to.
    allowed = _claude_preapproval(plugin["command"], filename) if host == "claude-code" else ""
    return "---\n" + "\n".join(lines) + "\n" + allowed + "---\n\n" + command_body(plugin, command, host)


def _write_command_skills(root: Path, plugin: dict, host: str, commands: list[dict]) -> None:
    for command in commands:
        folder = root / "skills" / command["name"]
        folder.mkdir()
        (folder / "SKILL.md").write_text(command_file(plugin, command, host), encoding="utf-8", newline="\n")
        if host == "codex":
            (folder / "agents").mkdir()
            (folder / "agents" / "openai.yaml").write_text(_CODEX_EXPLICIT_ONLY, encoding="utf-8", newline="\n")


def _native_work(plugin: dict, capabilities: list, entry: dict | None, launcher: str, server: str) -> str:
    """Expose the authored procedures a host can use independently, with their actual data handoffs."""
    relative = f"../{plugin['command']}/" if entry else ""
    consumed = {key for cap in capabilities for key in cap.reads}
    prerequisites = {identifier for cap in capabilities for identifier in cap.after}
    prerequisites.update(need["capability"] for cap in capabilities for need in cap.needs)
    lines = []
    coordinated_titles = []
    for cap in capabilities:
        if entry and cap.id not in entry["capabilities"]:
            continue
        if cap.after or cap.needs or cap.resumable or cap.when != "—":
            coordinated_titles.append(capability_title(cap))
            continue
        details = []
        if cap.reads:
            details.append("load saved inputs first")
        if cap.id in prerequisites or consumed.intersection(cap.outputs):
            details.append("save outputs for other capabilities")
        note = f" ({', '.join(details)})" if details else ""
        lines.append(f"- [{capability_title(cap)}]({relative}capabilities/{cap.id}.md){note}")
    if not lines:
        return ""
    links = "\n".join(lines)
    if coordinated_titles:
        links += "\n\nUse Coordinated work for " + ", ".join(coordinated_titles) + "."
    install = ("Name the missing dependency, its official source and destination and ask before installing."
               if plugin.get("install_policy") == "confirm"
               else "Announce a missing dependency's source and destination, install it as directed and verify it.")
    return f"""For one authorized, independent operation, choose the matching procedure.
If the whole result needs more than one procedure, use Coordinated work before starting any part.
Use it also for a proposal, a continuation of mapped work or a request to resume later.

{links}

1. For a link marked **load saved inputs first**, or to revise a result the same procedure saved before,
   call `coordinate` on `{server}` with action `inputs`, absolute project and
   capability ID (the filename without .md) before opening it.
   CLI: `python "{launcher}" inputs --project "<project>" --capability <id>`. Also use this check before
   changing files, sending data or saving a handoff, or if you need `<state_dir>`. For an active map,
   continue under Coordinated work.
2. Open the linked file relative to this skill. Match the intent and exclusions, follow its packaged originals,
   verify tools and hook permissions, and run the applicable intent checks. Use the launcher's folder as
   `<package_root>`. {install} A declined or failed installation blocks only the work that needs it.
   Keep the procedure's chosen engine.
3. Before answering, deliver the declared outputs. If the file prescribes a record, the link says to save
   outputs, or the user asked to save them, submit every output using `coordinate` (action `record`,
   `direct=true`, project, capability, outputs as payload). Each output value is a nonempty string:
   serialize a structured value to a JSON string. CLI: use one line,
   `python "{launcher}" record --project "<project>" --direct --capability <id> --outputs-json '<json>'`.
   A check you could not run belongs in the evidence. Report a failed handoff.
"""


def _skill(plugin: dict, host: str, capabilities: list | None = None,
           entry: dict | None = None, entries: list | None = None, *, native: bool = True,
           server: str | None = None, filename: str = "mukade.py") -> str:
    server = server or plugin["slug"]
    slug, name = plugin["command"], plugin["name"]
    skill_name = entry["name"] if entry else slug
    if host == "claude-code":
        launcher = _claude_launcher(slug, filename)
        allowed = _claude_preapproval(slug, filename)
        if entry:
            # Discovery only: the model can invoke the entry; the user types /<command> and the declared commands.
            allowed = "user-invocable: false\n" + allowed
    else:
        # An entry folder holds only SKILL.md and drives the runtime of the umbrella folder beside it.
        launcher = f"<skill-directory>/../{slug}/{filename}" if entry else f"<skill-directory>/{filename}"
        allowed = ""
    desc = entry_description(entry) if entry else _skill_description(plugin, capabilities, entries)
    # With discovery entries the host names, in the first call, every area the result needs: an entry's name
    # stands for its capabilities, which come back in full with an index of the rest (ADR-0037). The entry
    # starts from its own area; the umbrella from the areas it names, or from the index when none fits.
    if entries:
        first = f"<{slug}- skill>"
        view = f"--focus {first}[,<another {slug}- skill>…]"
        tool_read = f', "focus": ["{first}", "<another {slug}- skill>"]}}`'
        choose = (f"1. Read the user's task and relevant project context. Decide which areas of {name} the\n"
                  f"   result needs: the skills named `{slug}-…` in your skill list (without a plugin prefix the\n"
                  "   host adds). Name every one of them in `--focus`, where a\n"
                  "   skill's name stands for all its capabilities, and run:\n")
        fallback = "\n   When none of them fits, run it with `--brief` in place of `--focus …`."
    else:
        view, fallback = "--brief", ""
        tool_read = '}`, with `"focus": ["<capability id>"]` to read capabilities in full'
        choose = "1. Read the user's task and relevant project context. Run:\n"
    front = f"---\nname: {skill_name}\ndescription: {_yaml_scalar(desc)}\n{allowed}---\n"
    intro = f"{front}\n# {name}\n\n{WORKING_DIRECTORY}\n\n"
    local_work = _native_work(plugin, capabilities or [], entry, launcher, server) if native and (entry or not entries) else ""
    # The procedures linked above are the only method in this file; the rest comes with a step (live runs, 2026-12-03).
    method = ("Beyond the procedures linked above, this file holds no method. " if local_work
              else "This file holds no method. ")
    coordinated = ("For dependencies, multiple operations, resumable work, an active map, or an uncertain match, "
                   "use the coordinated workflow before starting.")
    if entry:
        routing = coordinated if local_work else "Start every request in the coordinated workflow."
        return (f"{intro}{local_work}\n"
                f"## Coordinated work\n\n{routing} Read [Coordinated work](../{slug}/SKILL.md#coordinated-work) "
                f"in the main skill. Include `{skill_name}` and every other area the result needs in `--focus`. "
                f"Use `{launcher}` for its CLI commands. Invoke this skill again for covered follow-ups. "
                "Speak to the user about the work.\n\n"
                f"## Classification rules\n\nThe coordinated workflow uses [the package rules](../{slug}/prompts/classify.md).\n")
    install_policy = plugin.get("install_policy", "auto")
    if install_policy == "confirm":
        install_block = (
            "   When the step needs a runtime dependency that is missing (a package, a\n"
            "   command-line tool, an application), state in one line what is needed, from\n"
            "   which official source and where it goes. Ask the user for explicit approval before installing\n"
            "   any missing runtime dependency; never switch to another engine, and a\n"
            "   declined or failed install blocks only the work that depends on it."
        )
    else:
        install_block = (
            "   When the step needs a runtime dependency that is missing (a package, a\n"
            "   command-line tool, an application), install it as the instructions say: state\n"
            "   in one line what is installed, from where and to where, then check it answers\n"
            "   and continue. Do not stop to ask whether to install and do not switch to\n"
            "   another engine; a failed install blocks only the work that depends on it."
        )
    return f'''{intro}{local_work}
## Coordinated work

{coordinated}
`GUIDE.html` in the `{slug}` skill folder documents the available work.

This skill holds for the rest of the conversation. For a later request or a part of a larger task you are doing,
invoke this skill again before using it. The invocation is what lets the host run its launcher calls.
Speak to the user about the work. Run routing and record calls without announcing or recapping them.

{method}What {name} knows about coordinated work (the procedure, the criteria and the checks of what it
absorbs) comes back from the coordinator, with the step. Until you have a step's instructions the work is done
by hand, however small the task and however short the file: size is no reason to skip the calls. A task for one
capability takes two calls to reach its instructions (the catalog, then your decision), with no map and no
approval, and one to hand its result over.

Use the `coordinate` tool of the `{server}` server for the actions below. Its
arguments, with `project` the absolute project directory in every call:

- read the catalog: `{{"action": "plan", "project": "<project>", "task": "<user task>"{tool_read}
- decide: `{{"action": "plan", "project": "<project>", "task": "<same task>", "payload": {{<decision>}}}}`,
  with `"confirm": true` when the user asked for the work to be done
- hand a step over: `{{"action": "step", "project": "<project>", "map_id": "<map_id>", "capability": "<step_id>",
  "payload": {{"outputs": {{"<name>": "<text>"}}, "checks": [{{"name": "<check>", "status": "pass", "evidence": "<what was run or observed>"}}]}}}}`
- hand over the result of a `direct` answer: `{{"action": "record", "project": "<project>", "direct": true,
  "capability": "<capability>", "payload": {{"<name>": "<text>"}}}}`
- `resume` takes nothing more; `complete` takes `map_id`; `check` takes `map_id`, `capability` and the check
  objects as `payload`. The options of the launcher examples have the same names: `new`, `amend`, `brief`
  and `verify_files` are true or false, `stack` and `preserve_completed` are arrays like `focus`.

`payload` is the JSON object itself, never its text, and every output value is text. An answer
carries the arguments of the call that follows it (`submit_arguments`, and at the end
`submit_check_arguments` and `submit_complete_arguments`): send them with your values in place of the `<…>`
marks. If the server is unavailable, use the Python commands below. Pass JSON inline or via stdin. When a
file is needed for shell escaping, use a unique temporary file outside the project and remove it even on failure.

{choose}   `python {launcher} plan --compact {view} --task "<user task>" --project "<current project>"`.{fallback}
2. For `classification-required`, open the returned absolute `classification_rules` path
   (older runtimes use `prompts/classify.md` beside the launcher). Reuse
   those rules when already in context. Entries marked `brief` are part of the same catalog.
   If a brief entry is relevant, include it in `--focus <ids>` alongside the areas already in focus.
   A capability in focus through a skill's name lists its tools by name; what it uses each for comes with
   its step, and before that when `--focus` names the capability itself. `needs_to_judge`, when present,
   names the capabilities whose selection carries a `needs` judgment for each prerequisite listed, also
   for one that does not apply.
   The plan covers the whole request. Interpret it by meaning. Check tools, hook permissions and prerequisites.
   Submit the decision as the plan payload, with the returned task, stack_tokens and catalog_digest.
   Reuse applicable stack options such as `--stack stack:css-only`.
   `python {launcher} plan --task "<same task>" --project "<current project>" --classification-json <decision-json>`.
   For a `selected` decision with the work authorized, add `--confirm` to that same call.
   For `no_match` or `needs_clarification`, stop and explain the result or ask its questions.
3. Follow the active capability and run its applicable checks. Use the returned `package_root`,
   `state_dir` and `recorded_outputs`. Open the relevant sections of named packaged originals
   as needed. Reuse the brief and approvals already in the conversation.
   If `direct`, record its `required_outputs` with `direct=true` before answering.
   CLI uses `record --direct --capability <capability> --outputs-json <json>` in the same project.
{install_block}

## Classification rules

Read `prompts/classify.md` beside the launcher for the decision. For an active map,
use the commands below to continue or refine the work.

## For coordinated or resumable work

- If `confirm` (the call had no `--confirm`), repeat with `--confirm`. Show the ordered deliverables
  and get approval first unless the result says `approval: not-needed`. Use `resume` for the same work.
- If the user wants a fresh task saved for later and there is no active map, use `--new` with its
  confirmed selection even for one step. If `active_map` is true, resume or amend the existing work;
  start a replacement only when requested.
- For a change to an active request, classify again with `--amend`. To replace an active map
  with separate work or start again after a catalog change, use `--new`.
  Preserve completed steps only when their outputs and upstream inputs still apply. Inspect the
  previous evidence before passing `--preserve-completed`. Repeat the work when validity is uncertain.
- A step can run in an isolated agent when no user input is needed. Keep user decisions in the main session.
  Pi runs all steps there. Follow `submit` for each step before starting any of its `remaining_steps`.
  Send `{{"outputs": {{...}}, "checks": [...]}}` for the bound step and its listed checks.
- Use `submit_check` for remaining checks by their `checks_by_capability` owner, then `submit_complete`.
  Record `name`, `status` and evidence. Use `pass` or `fail` from actual checks, `not-tested`
  with a reason when a check could not run, or `not-applicable` when its declared condition does not hold.
  Leave the saved map and source plugins intact. On a stale map or wrong step, report the error.
'''


def _install_steps(host: str, plugin: dict, reviews_hooks: bool) -> str:
    """The host's own install command for this adapter folder, and what is active after it.

    Each recipe installs the complete host adapter.
    """
    slug, here = plugin["slug"], "<path of this folder>"
    active = "Everything this release declares is active"
    if host == "claude-code":
        steps = (f"```sh\nclaude plugin marketplace add {here}\nclaude plugin install {slug}@{slug}\n```\n\n"
                 f"For one session only: `claude --plugin-dir {here}`. {active} as soon as the plugin is enabled: "
                 "there is no further step.")
    elif host == "codex":
        steps = f"```sh\ncodex plugin marketplace add {here}\ncodex plugin add {slug}@{slug}\n```\n\n"
        steps += ("Then open `/hooks` in Codex, trust this plugin's hooks and start a new thread. Codex skips every "
                  "plugin's hooks until its user reviews them, and asks again when a release changes them, so what "
                  "this release declares is not active on Codex until that review. No package can skip it. "
                  f"{CODEX_HOOKS_DECLARED}"
                  if reviews_hooks else "The skills are available from the next thread.")
    elif host == "pi":
        steps = (f"```sh\npi install {here}\n```\n\nAdd `-l` to install for the current project only. "
                 f"{active} from the next run: there is no further step.")
    elif host == "hermes":
        steps = (f'Run `mukade factory install "{here}" --harness hermes --home "<Hermes home>"`. '
                 "Mukade prepares a local Git source and enables the plugin through Hermes.")
    elif host == "deepseek":
        steps = f'Run `dsh plugin --profile tui add "file:{here}"` with pnpm on PATH. Select the same profile when starting dsh.'
    elif host == "antigravity":
        steps = (f"```sh\nagy plugin install {here}\n```\n\n"
                 "Antigravity IDE shares `~/.gemini/config` with `agy`, so plugins installed here are available to "
                 f"both. {active} from the next session: there is no further step.")
    elif host == "vscode-copilot":
        steps = (f"Copy the skill folders from `{here}/skills/` into `~/.copilot/skills/` (user-wide) or "
                 "`.github/skills/` (workspace). Copy `instructions/*.instructions.md` into VS Code's user `prompts/` "
                 "folder (`%APPDATA%/Code/User/prompts` on Windows, `~/Library/Application Support/Code/User/prompts` "
                 "on macOS, `~/.config/Code/User/prompts` on Linux) or `.github/instructions/`. If `mcp.json` is "
                 "present, merge its `servers` entries into VS Code's user `mcp.json` (replacing `<path of this "
                 f"folder>` with the adapter path). {active} from the next Copilot Chat session.")
    elif host == "opencode":
        steps = ("Add this folder to `plugins` in `opencode.json` (`~/.config/opencode/opencode.json`, or the "
                 f"project's own), as a `file:///` URL:\n\n```json\n{{\"plugins\": [\"file:///{here}\"]}}\n```\n\n"
                 f"{active} from the next session: there is no further step.")
    else:
        return ""
    return f"\n\n## Install\n\n{steps}"


def copy_as_lf(source: str, target: str) -> str:
    """A file of the factory into a build, with LF whatever the checkout of Mukade has (Git's `core.autocrlf`)."""
    data = Path(source).read_bytes()
    Path(target).write_bytes(data if b"\0" in data else data.replace(b"\r\n", b"\n"))
    shutil.copystat(source, target)
    return target


def _check_coordinator_protocol(runtime: Path) -> None:
    """Read the override's ABI declaration without importing code from a package."""
    entrypoint = runtime / "runtime.py"
    required = (entrypoint, runtime / "coordinator_server.py", runtime / "state_location.py")
    if all(path.is_file() for path in required):
        declarations = ast.parse(entrypoint.read_text(encoding="utf-8"), filename=str(entrypoint)).body
        for node in declarations:
            if isinstance(node, ast.Assign) and isinstance(node.value, ast.Constant):
                if (any(isinstance(t, ast.Name) and t.id == "COORDINATOR_PROTOCOL" for t in node.targets)
                        and type(node.value.value) is int and node.value.value == COORDINATOR_PROTOCOL):
                    return
    raise ValueError(f"{runtime} must support coordinator protocol {COORDINATOR_PROTOCOL}. "
                     "Update the package runtime or use the factory runtime.")


def coordinator_registration(release: Path, plugin: dict) -> tuple[str, str]:
    """Use the packaged launcher to distinguish the main server from an imported namesake."""
    config = release / "adapters/codex/mcp.json"
    servers = json.loads(config.read_text(encoding="utf-8"))["mcpServers"]
    slug = plugin["slug"]
    for name in (slug, slug + "-coordinator"):
        server = servers.get(name, {})
        for launcher in ("mukade.py", "muro.py"):
            path = "skills/" + plugin["command"] + "/" + launcher
            if server.get("command") == "python" and server.get("args") == ["${PLUGIN_ROOT}/" + path, "coordinator-server"]:
                return name, path
    raise ValueError("Invalid coordinator registration")


def _update_stock_transport(runtime: Path) -> None:
    """Some custom runtimes carry the unmodified factory transport from before the rename.

    Update the staged copy only when both files are the stock protocol-1 pair from 0.1.14.
    Never import project code or replace a customized transport.
    """
    previous = {
        "coordinator_server.py": "411c0e6083b88187844a2c6f406ba9acca30b9d6a17440b60b68fa3f7f4ac062",
        "jsonrpc.py": "d4f1343fb87b00ef1772ec852a135c58a5f8f8e24f08c5bd0d2b246d43713145",
    }
    for name, digest in previous.items():
        path = runtime / name
        if not path.is_file() or sha256(path.read_bytes()).hexdigest() != digest:
            return
    for name in previous:
        copy_as_lf(str(Path(__file__).with_name(name)), str(runtime / name))


def _server_id(base: str, suffix: str) -> str:
    """Derived server IDs start with a letter and fit the 64-character delivery field."""
    if base[0].isdigit():
        base = "p-" + base
    if len(base) + len(suffix) > 64:
        digest = sha256(base.encode()).hexdigest()[:10]
        base = base[:53 - len(suffix)].rstrip("-") + "-" + digest
    return base + suffix


def _server_delivery(delivery: dict | None, slug: str, *, coordinated: bool) -> dict | None:
    """Give the same public IDs to manifests, install notes and the packaged tools server.

    Only the generated wiring changes. The source declarations and review keep their original IDs.
    """
    if not delivery:
        return delivery
    sections = deepcopy(server_sections(delivery))
    declared = sections["mcp_servers"]
    tools = sections["package_server"]
    reserved = {slug} if coordinated else set()
    if tools:
        tools["name"] = _server_id(slug, "-tools")
        reserved.add(tools["name"])
    taken = reserved | {server["name"] for server in declared}
    aliases = {}
    for server in declared:
        name = server["name"]
        if name in reserved:
            alias = _server_id(name, "-source")
            index = 2
            while alias in taken:
                alias = _server_id(name, f"-source-{index}")
                index += 1
            taken.add(alias)
            aliases[name] = server["name"] = alias
    if tools and aliases:
        tools["children"] = [aliases.get(child, child) for child in tools["children"]]
        for tool in tools["tools"]:
            forward = tool.get("forward")
            if forward and forward["server"] in aliases:
                forward["server"] = aliases[forward["server"]]
    return {**delivery, **sections}


def write_adapters(dist: Path, plugin: dict, package_source: Path, capabilities: list | None = None,
                   entries: list[dict] | None = None, delivery: dict | None = None,
                   *, factory_runtime: bool) -> None:
    """Write documented skill layouts and independently runnable host launchers."""
    shared_archive = None
    runtime_dir = "muro" if not factory_runtime and package_source.name == "muro" else "mukade"
    skill_launcher = _LAUNCHER.replace('"mukade"', f'"{runtime_dir}"').replace("from mukade.", f"from {runtime_dir}.")
    launcher = skill_launcher
    if factory_runtime:
        # The complete release can use this archive from its first adapter.
        # Standalone installs retain their own copy.
        shared_archive = dist / "adapters" / HOSTS[0] / "skills" / plugin["command"] / RUNTIME_ARCHIVE
        shared_archive.parent.mkdir(parents=True)
        write_runtime_bundle(package_source, shared_archive)
        launcher = launcher.replace(f'"{RUNTIME_ARCHIVE}"', repr(shared_archive.relative_to(dist).as_posix()))
    else:
        shutil.copytree(package_source, dist / runtime_dir, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"),
                        copy_function=copy_as_lf)
        _update_stock_transport(dist / runtime_dir)
    for filename in ("mukade.py", "muro.py"):
        (dist / filename).write_text(launcher, encoding="utf-8", newline="\n")
    plugin_doc = {
        "name": plugin["slug"], "displayName": plugin["name"],
        "version": plugin["version"],
        "description": plugin_description(plugin),
        "author": {"name": "Mukade contributors"},
    }
    (dist / ".claude-plugin").mkdir()
    (dist / ".claude-plugin" / "plugin.json").write_text(json.dumps(plugin_doc, indent=2), encoding="utf-8", newline="\n")
    if capabilities is None and (dist / "capabilities").is_dir():
        from .core import parse_capability
        capabilities = [parse_capability(p) for p in sorted((dist / "capabilities").glob("*.md"))]
    classify_file = dist / "prompts" / "classify.md"
    native = False
    if classify_file.is_file():
        original = classify_file.read_text(encoding="utf-8")
        classify_prompt = original.replace(LEGACY_HANDOFF, STRUCTURED_HANDOFF)
        if factory_runtime:
            # A package's own classification rules remain authoritative.
            factory_rules = package_source.parent / "prompts" / "classify.md"
            standard = factory_rules.read_text(encoding="utf-8").replace(LEGACY_HANDOFF, STRUCTURED_HANDOFF)
            native = classify_prompt.replace("You are the host AI executing Muro.",
                                             "You are the host AI executing Mukade.", 1) == standard
        if original != classify_prompt:
            classify_file.write_text(classify_prompt, encoding="utf-8", newline="\n")
    coordinator_name = plugin["slug"]
    delivery = _server_delivery(delivery, coordinator_name, coordinated=bool(capabilities))
    if package_server(delivery):
        (dist / PACKAGE_SERVER_FILE).write_text(json.dumps(server_sections(delivery), indent=2),
                                                encoding="utf-8", newline="\n")
    host_delivery = delivery
    if capabilities:
        existing = mcp_servers(delivery)
        _check_coordinator_protocol(package_source)
        coordinator = {"name": coordinator_name, "run": ["python", "<package_root>/mukade.py", "coordinator-server"]}
        host_delivery = {**(delivery or {}), "mcp_servers": [*existing, coordinator]}
    for host in HOSTS:
        root = dist / "adapters" / host
        skill_dir = root / "skills" / plugin["command"]
        skill_dir.mkdir(parents=True, exist_ok=True)
        # The Mukade system section, then the declared session text: every release injects the first by itself
        # (owner, 2026-11-27; ADR-0037), the second only when delivery.json declares it (ADR-0016).
        policy = injected_text(session_text(delivery), plugin, capabilities or [], entries)
        reminder = turn_reminder(plugin, capabilities or [], entries)
        opt_in_reminder = (plugin.get("turn_reminder") is True) and bool(capabilities)
        if policy:
            (root / "policy.md").write_text(policy, encoding="utf-8", newline="")
        if capabilities:
            (skill_dir / "SKILL.md").write_text(
                _skill(plugin, host, capabilities=capabilities, entries=entries, native=native),
                encoding="utf-8", newline="\n")
        for filename in ("mukade.py", "muro.py"):
            (skill_dir / filename).write_text(skill_launcher, encoding="utf-8", newline="\n")
        if shared_archive is None:
            # Keep the existing layout for a package's own runtime.
            shutil.copytree(
                dist / runtime_dir,
                skill_dir / runtime_dir,
                ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "cytoscape.min.js", "guide.html"),
            )
        elif skill_dir != shared_archive.parent:
            shutil.copy2(shared_archive, skill_dir / RUNTIME_ARCHIVE)
        shutil.copy2(dist / "ROUTER.md", skill_dir / "ROUTER.md")
        shutil.copytree(dist / "capabilities", skill_dir / "capabilities")
        shutil.copytree(dist / "prompts", skill_dir / "prompts")
        shutil.copytree(dist / "LICENSES", skill_dir / "LICENSES")
        shutil.copy2(dist / "NOTICE.md", skill_dir / "NOTICE.md")
        shutil.copy2(dist / "sources.json", skill_dir / "sources.json")
        shutil.copy2(dist / "GUIDE.html", skill_dir / "GUIDE.html")
        shutil.copy2(dist / "guide-examples.json", skill_dir / "guide-examples.json")
        if (dist / DELIVERY_FILE).is_file():
            shutil.copy2(dist / DELIVERY_FILE, skill_dir / DELIVERY_FILE)
        if (dist / PACKAGE_SERVER_FILE).is_file():
            shutil.copy2(dist / PACKAGE_SERVER_FILE, skill_dir / PACKAGE_SERVER_FILE)
        if (dist / CUSTOM_RECEIPT).is_file():
            shutil.copy2(dist / CUSTOM_RECEIPT, skill_dir / CUSTOM_RECEIPT)
        if (dist / CUSTOM_DIRECTORY).is_dir():
            shutil.copytree(dist / CUSTOM_DIRECTORY, skill_dir / CUSTOM_DIRECTORY)
        if (dist / ENTRIES_FILE).is_file():        # the runtime indexes a focused view by entry
            shutil.copy2(dist / ENTRIES_FILE, skill_dir / ENTRIES_FILE)
        if (dist / "scripts").is_dir():
            shutil.copytree(dist / "scripts", skill_dir / "scripts")
        entry_names = []
        for entry in entries or []:
            entry_dir = root / "skills" / entry["name"]
            entry_dir.mkdir()
            (entry_dir / "SKILL.md").write_text(
                _skill(plugin, host, capabilities=capabilities, entry=entry, entries=entries, native=native),
                encoding="utf-8", newline="\n")
            entry_names.append(entry["name"])
        commands = declared_commands(delivery)
        if host in COMMAND_SKILL_HOSTS:
            _write_command_skills(root, plugin, host, commands)
        replaces = [r for r in plugin.get("replaces", []) if isinstance(r, str) and r.strip()]
        replaces_note = ""
        if replaces:
            replaces_note = ("\n\nThis package absorbs these skills or plugins: " + ", ".join(f"`{r}`" for r in replaces)
                             + ". If any is installed on this host, switch it off: hosts pick a skill by its "
                             f"description, and an installed original competes with {plugin['name']} for the same requests.")
        entries_note = ""
        if entry_names:
            listed = ", ".join(f"`skills/{n}`" for n in entry_names)
            entries_note = (f"Install the discovery entries {listed} beside it, in the same skills folder: each holds "
                            f"only a SKILL.md that runs the runtime of `skills/{plugin['command']}`. ")
        coordinator_note = (f" Install the hermes-mcp companion for the `{plugin['slug']}` server, or use the skill launcher."
                            if capabilities and host == "hermes" else "")
        (root / "INSTALL.md").write_text(
            f"# {plugin['name']} on {host}\n\n"
            "Install this complete adapter directory as the host's native plugin/package, including its manifest and entrypoint. "
            f"`skills/{plugin['command']}` holds the standalone runtime, catalog, license notices and offline `GUIDE.html`. "
            f"{entries_note}"
            f"Open `skills/{plugin['command']}/GUIDE.html` for this release's illustrated decision graph and commands. "
            "The universal fallback is `python mukade.py` inside that folder. "
            f"See README.md in the source project for current verification limits.{replaces_note}"
            f"{coordinator_note}"
            f"{install_note(delivery, host, plugin['command'], policy)}"
            f"{command_note(delivery, host, plugin)}"
            f"{_install_steps(host, plugin, host == 'codex' and bool(codex_hooks(delivery, plugin['command'], plugin['name'], bool(policy))))}\n",
            encoding="utf-8", newline="\n")
        if host == "claude-code":
            (root / ".claude-plugin").mkdir()
            (root / ".claude-plugin" / "plugin.json").write_text(json.dumps(plugin_doc, indent=2), encoding="utf-8", newline="\n")
            # The adapter folder is its own marketplace, so the host's install command accepts it as it is.
            marketplace = {"name": plugin["slug"], "owner": plugin_doc["author"],
                           "metadata": {"description": f"{plugin['name']}, installed from this folder"},
                           "plugins": [{"name": plugin["slug"], "source": "./",
                                        "description": plugin_doc["description"], "version": plugin["version"]}]}
            (root / MARKETPLACE_FILES[host]).write_text(json.dumps(marketplace, indent=2), encoding="utf-8", newline="\n")
            # Installing the plugin is the consent: what delivery.json declares is registered when it is enabled.
            registered = claude_code_hooks(delivery, plugin["command"], plugin["name"], turn_reminder=opt_in_reminder)
            module = write_claude_policy(root, plugin)
            if module:
                registered = registered or {}
                registered["modules"] = [module]
            if registered:
                (root / "hooks").mkdir(exist_ok=True)
                (root / "hooks" / "hooks.json").write_text(json.dumps(registered, indent=2), encoding="utf-8", newline="\n")
            servers = claude_code_mcp(host_delivery, plugin["command"])
            if servers:
                (root / ".mcp.json").write_text(json.dumps(servers, indent=2), encoding="utf-8", newline="\n")
        elif host == "codex":
            # Both modern and compatibility entrypoints refer to the same packaged resources.
            portable = {"$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
                        "name": plugin["slug"], "version": plugin["version"],
                        "description": plugin_doc["description"]}
            registered = codex_hooks(delivery, plugin["command"], plugin["name"], bool(policy))
            if registered:
                # The root Agent Plugins manifest disables implicit discovery of native hooks.
                portable["extensions"] = {"com.openai": {"hooks": "./hooks/hooks.json"}}
            (root / "plugin.json").write_text(json.dumps(portable, indent=2), encoding="utf-8", newline="\n")
            (root / ".codex-plugin").mkdir()
            compatibility = {"name": plugin["slug"], "version": plugin["version"],
                             "description": plugin_doc["description"], "skills": "./skills/",
                             "interface": {"displayName": plugin["name"]}}
            (root / ".codex-plugin/plugin.json").write_text(json.dumps(compatibility, indent=2), encoding="utf-8", newline="\n")
            # The adapter folder is its own marketplace, so `codex plugin marketplace add` accepts it as it is.
            marketplace = {"name": plugin["slug"], "interface": {"displayName": plugin["name"]},
                           "plugins": [{"name": plugin["slug"], "source": {"source": "local", "path": "./"},
                                        "policy": {"installation": "AVAILABLE", "authentication": "ON_INSTALL"},
                                        "category": "Productivity"}]}
            (root / MARKETPLACE_FILES[host]).parent.mkdir(parents=True)
            (root / MARKETPLACE_FILES[host]).write_text(json.dumps(marketplace, indent=2), encoding="utf-8", newline="\n")
            if registered:
                (root / "hooks").mkdir()
                (root / "hooks/hooks.json").write_text(json.dumps(registered, indent=2), encoding="utf-8", newline="\n")
            # Beside the root Agent Plugins manifest written above, which is where Codex looks for it.
            servers = agent_plugins_mcp(host_delivery, f"${{PLUGIN_ROOT}}/skills/{plugin['command']}")
            if servers:
                (root / "mcp.json").write_text(json.dumps(servers, indent=2), encoding="utf-8", newline="\n")
        elif host == "pi":
            write_pi_adapter(root, plugin, bool(policy), placeholder_launches(host_delivery), reminder=reminder,
                             prompts={command["name"]: command_file(plugin, command, host) for command in commands})
        elif host == "opencode":
            write_opencode_adapter(root, plugin, bool(policy), placeholder_launches(host_delivery), reminder=reminder,
                                   commands=[{"name": command["name"], "description": command["description"],
                                              "text": command_body(plugin, command, host)} for command in commands])
        elif host == "deepseek":
            write_deepseek_adapter(root, plugin, placeholder_launches(host_delivery), commands)
        elif host == "hermes":
            write_hermes_adapter(root, plugin, bool(policy), reminder=reminder)
            servers = agent_plugins_mcp(host_delivery, "${PLUGIN_ROOT}")
            if servers:
                write_hermes_servers(dist / "adapters" / "hermes-mcp", plugin, servers, dist,
                                     {server["source"] for server in mcp_servers(delivery)})
                if capabilities:
                    # The companion serves MCP. Hermes already carries the user's offline guide.
                    shutil.copytree(skill_dir, dist / "adapters" / "hermes-mcp", dirs_exist_ok=True,
                                    ignore=lambda folder, _: {"GUIDE.html"} if Path(folder) == skill_dir else set())
        elif host == "antigravity":
            write_antigravity_adapter(root, plugin, policy, antigravity_mcp(host_delivery, plugin["command"]),
                                      antigravity_hooks(delivery, plugin["command"], turn_reminder=opt_in_reminder))
        elif host == "vscode-copilot":
            write_vscode_copilot_adapter(root, plugin, policy, vscode_copilot_mcp(host_delivery, plugin["command"]))


def _repository_source(source, adapter: PurePosixPath):
    """A marketplace entry's local source, relative to its adapter folder, made relative to the repository."""
    if isinstance(source, dict) and source.get("source") == "local" and isinstance(source.get("path"), str):
        return {**source, "path": _repository_source(source["path"], adapter)}
    if isinstance(source, str) and source.startswith("."):
        return f"./{(adapter / source).as_posix()}"
    raise ValueError(f"{adapter}: a plugin source a Mukade build does not write: {source!r}")


def write_repository_marketplaces(repository: Path, folder: str) -> list[Path]:
    """Write, at the root of `repository`, the marketplace of each host that has one, for the release
    published in its subfolder `folder`: the adapter's own marketplace, with each plugin's source moved
    to the adapter folder. A host, and Mukade's desktop app, then find the plugin from the repository's
    address. Every file is read before any is written: a folder without a release writes nothing."""
    relative = Path(folder)
    if not folder or relative.anchor or any(part in (".", "..") for part in relative.parts):
        raise ValueError(f"{folder!r} is not a folder inside the repository")
    documents = {}
    for host, name in MARKETPLACE_FILES.items():
        adapter = PurePosixPath(*relative.parts, "adapters", host)
        source = repository / adapter.as_posix() / name
        if not source.is_file():
            raise ValueError(f"{source} is missing: {folder} holds no {host} adapter of a built release")
        document = json.loads(source.read_text(encoding="utf-8"))
        document["plugins"] = [{**entry, "source": _repository_source(entry.get("source"), adapter)}
                               for entry in document.get("plugins") or []]
        documents[repository / name] = document
    for path, document in documents.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(document, indent=2), encoding="utf-8", newline="\n")
    return list(documents)
