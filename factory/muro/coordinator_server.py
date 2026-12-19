"""Structured transport for the packaged coordinator. The CLI owns action semantics."""
import json
from pathlib import Path
import sys

from .jsonrpc import capture_command, serve_tools


ACTIONS = ("plan", "resume", "inputs", "step", "record", "check", "complete", "unlock")
TEXT_FIELDS = ("task", "capability", "map_id", "token")
FLAGS = ("confirm", "new", "amend", "brief", "direct", "verify_files")
LIST_FIELDS = ("focus", "stack", "preserve_completed")
PAYLOAD = {"plan": "classification-json", "step": "step-json", "record": "outputs-json", "check": "result-json"}


def serve(package: Path) -> int:
    from .runtime import runtime_main

    for stream in (sys.stdin, sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    plugin = json.loads((package / "sources.json").read_text(encoding="utf-8"))["plugin"]
    name = "coordinate"
    properties = {
        "action": {"type": "string", "enum": list(ACTIONS),
                   "description": "plan (read the catalog, then decide with payload), step (hand a mapped step over), "
                                  "record (outputs alone; with direct for work without a map), check, complete, resume, unlock"},
        "project": {"type": "string", "description": "Absolute project directory. Every call needs it."},
        "task": {"type": "string", "description": "plan: the user's task; the same text when the decision is passed"},
        "capability": {"type": "string", "description": "step, record, check: the capability or step_id returned with the step"},
        "map_id": {"type": "string", "description": "step, record, check, complete: the map_id returned with the step"},
        "token": {"type": "string", "description": "unlock: the recovery token of the lock"},
        "confirm": {"type": "boolean", "description": "plan with a decision: start the plan now, the user asked for the work"},
        "new": {"type": "boolean", "description": "plan: replace the previous map with a fresh one on confirmation"},
        "amend": {"type": "boolean", "description": "plan: replan the refined request of the active map"},
        "brief": {"type": "boolean", "description": "plan: the index of every capability, none in full"},
        "direct": {"type": "boolean", "description": "record: outputs of work done without a map"},
        "verify_files": {"type": "boolean", "description": "step, record: check that path outputs exist on disk"},
        "focus": {"type": "array", "items": {"type": "string"},
                  "description": "plan: skill names or capability ids to read in full"},
        "stack": {"type": "array", "items": {"type": "string"}, "description": "plan: stack:* constraint tokens"},
        "preserve_completed": {"type": "array", "items": {"type": "string"},
                               "description": "plan with new or amend: completed step ids whose outputs still hold"},
        "payload": {"description": "A JSON object, not text. plan: the decision. step: {outputs: {name: text}, checks: "
                                   "[{name, status, evidence}]}. record: {name: text}. check: one {name, status, "
                                   "evidence} or a list of them.",
                    "anyOf": [{"type": "object"}, {"type": "array", "items": {"type": "object"}}]},
    }
    definition = {"name": name,
                  "description": f"Plan, advance or resume work with {plugin['name']}. Start with action plan, the task and "
                                 "focus; each answer says what to call next.",
                  "inputSchema": {"type": "object", "properties": properties, "required": ["action", "project"],
                                  "additionalProperties": False}}

    def dispatch(tool, arguments):
        if tool != name or not isinstance(arguments, dict):
            raise ValueError("Unknown coordinator tool")
        unknown = sorted(set(arguments) - properties.keys())
        if unknown:
            raise ValueError(f"Unknown argument {', '.join(unknown)}. coordinate takes: {', '.join(properties)}")
        action = arguments.get("action")
        if action not in ACTIONS:
            raise ValueError(f"action must be one of {', '.join(ACTIONS)}")
        # A missing project is the first mistake of a host that calls before it has read the schema: say what to pass.
        project = arguments.get("project")
        if not isinstance(project, str) or not Path(project).is_absolute() or not Path(project).is_dir():
            raise ValueError("project is required: the absolute path of the project directory "
                             f"(the directory the session works in); got {project!r}. Repeat the call with it.")
        argv = [action, "--package", str(package), "--project", project, "--compact"]
        if action == "plan" and "focus" not in arguments and "brief" not in arguments:
            argv.append("--brief")
        for key in TEXT_FIELDS:
            if key in arguments:
                if not isinstance(arguments[key], str):
                    raise ValueError(f"{key} must be a string")
                argv.append("--" + key.replace("_", "-") + "=" + arguments[key])
        for key in FLAGS:
            if not isinstance(arguments.get(key, False), bool):
                raise ValueError(f"{key} must be boolean")
            if arguments.get(key):
                argv.append("--" + key.replace("_", "-"))
        for key in LIST_FIELDS:
            if key in arguments:
                values = arguments[key]
                if not isinstance(values, list) or not all(isinstance(value, str) for value in values):
                    raise ValueError(f"{key} must be a list of strings")
                if key == "stack":
                    argv.extend("--stack=" + value for value in values)
                else:
                    argv.append("--" + key.replace("_", "-") + "=" + ",".join(values))
        if "payload" in arguments:
            payload = arguments["payload"]
            if action not in PAYLOAD:
                raise ValueError(f"{action} takes no payload")
            if isinstance(payload, str):
                # The same object sent as its JSON text: one meaning, so it is read, not refused.
                try:
                    payload = json.loads(payload)
                except ValueError:
                    payload = None
            if not isinstance(payload, (dict, list)):
                raise ValueError(f"payload for {action} must be a JSON object, passed as an object and not as text")
            argv.append("--" + PAYLOAD[action] + "=" + json.dumps(payload))
        return capture_command(lambda: runtime_main(argv))

    return serve_tools(plugin["slug"], [definition], dispatch, title=plugin["name"])
