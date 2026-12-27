"""mukade chat for Hermes Agent: a session that `mukade chat launch hermes` started joins its room.

`mukade chat trust hermes` puts this file in Hermes's plugins folder with `mukade.json` beside it
(the mukade executable, the harness name, the hooks' time and the room tools) and enables it. The
room, the role and the data folder come with each session's own environment, which Hermes hands to
plugins only for the names in `terminal.client_env_passthrough`; nothing secret is in either file.
A session started without them is in no room, and this plugin does nothing in it.

At each turn (`pre_llm_call`) it runs `mukade chat hook <harness> prompt`: the first call joins the
room and introduces it, every call hands over what was written to the room. After a turn
(`post_llm_call`) it runs the `stop` hook in a thread: with listening on, that call waits for a
message addressed to the member and the answer starts a new turn (`inject_message`). The next turn
stops a wait still running; what it had already taken comes with that turn. The tools
(`mukade_chat_send` and the others) call `mukade chat <operation>` with the session's environment.
"""

import atexit
import contextvars
import json
import os
import subprocess
import threading
from pathlib import Path

CONFIG = json.loads(Path(__file__).with_name("mukade.json").read_text(encoding="utf-8"))
ROOM = "MUKADE_CHAT_ROOM_ID"
DATA = "MUKADE_DATA_DIR"
NAMES = (DATA, ROOM, "MUKADE_CHAT_ROLE", "MUKADE_CHAT_LISTEN", "MUKADE_CHAT_MAX_WAKES", "MUKADE_CHAT_LAUNCH_ID")
HIDDEN = getattr(subprocess, "CREATE_NO_WINDOW", 0)

_lock = threading.Lock()
_sessions = {}  # session id -> {"env", "turn", "stop": (child, done) or None, "pending": text or None}
_plugin = {"ctx": None}


def _room_env():
    """This session's room, data folder and settings, or None when it is in no room."""
    try:
        from agent.session_client_env import bound_client_env

        bound = bound_client_env()
    except Exception:
        bound = None
    if bound is not None:
        source = bound
    elif os.environ.get("_HERMES_GATEWAY") == "1":
        # The shared gateway's own environment is no session's: a session of no launch.
        return None
    else:
        source = os.environ
    env = {name: source[name] for name in NAMES if source.get(name)}
    return env if env.get(ROOM) and env.get(DATA) else None


def _child_env(room):
    env = {key: value for key, value in os.environ.items() if not key.upper().startswith("MUKADE_")}
    env.update(room)
    return env


def _run(argv, room, stdin, timeout, started=None):
    """Run mukade; its standard output, or None when it could not run or did not end in time."""
    try:
        child = subprocess.Popen(
            argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            env=_child_env(room), text=True, encoding="utf-8", errors="replace", creationflags=HIDDEN,
        )
    except OSError:
        return None, ""
    if started is not None:
        started(child)
    try:
        out, err = child.communicate(stdin, timeout=timeout)
    except subprocess.TimeoutExpired:
        child.kill()
        out, err = child.communicate()
    return out, err


def _hook(event, session_id, room, started=None):
    """One hook call: `{context}`, `{continue}` or None. A failure is never Hermes's problem."""
    argv = [CONFIG["exe"], "chat", "hook", CONFIG["harness"], event]
    out, _ = _run(argv, room, json.dumps({"session_id": session_id}), CONFIG["stop_timeout"], started)
    lines = [line for line in (out or "").splitlines() if line.strip()]
    try:
        answer = json.loads(lines[-1]) if lines else None
    except ValueError:
        return None
    return answer if isinstance(answer, dict) else None


def _end_wait(session):
    """Stop the session's wait, if one runs, and keep what it had already taken."""
    stop, session["stop"] = session["stop"], None
    if stop is None:
        return
    child, done = stop
    try:
        child.kill()
    except OSError:
        pass
    _lock.release()
    try:
        done.wait(10)
    finally:
        _lock.acquire()


def _pre_llm_call(session_id=None, **_):
    session_id = str(session_id or "")
    room = _room_env()
    if not session_id or room is None:
        return None
    with _lock:
        session = _sessions.setdefault(session_id, {"turn": 0, "stop": None, "pending": None})
        session["env"] = room
        session["turn"] += 1
        _end_wait(session)
        pending, session["pending"] = session["pending"], None
    answer = _hook("prompt", session_id, room) or {}
    parts = [text for text in (pending, answer.get("context")) if text]
    return {"context": "\n\n".join(parts)} if parts else None


def _listen(session_id, turn, room):
    done = threading.Event()

    def started(child):
        with _lock:
            session = _sessions.get(session_id)
            if session is not None and session["turn"] == turn and session["stop"] is None:
                session["stop"] = (child, done)
                return
        child.kill()  # a new turn began first

    try:
        answer = _hook("stop", session_id, room, started) or {}
    finally:
        with _lock:
            session = _sessions.get(session_id)
            if session is not None and session["stop"] is not None and session["stop"][1] is done:
                session["stop"] = None
        done.set()
    text = answer.get("continue")
    if not text:
        return
    with _lock:
        session = _sessions.get(session_id)
        if session is None:
            return  # the session ended: what it took stays unacknowledged, and is not lost
        if session["turn"] != turn:
            # The turn that stopped this wait hands it over (`_end_wait` waited for it).
            session["pending"] = text
            return
    accepted = False
    try:
        accepted = _plugin["ctx"].inject_message(text)
    except Exception:
        accepted = False
    if accepted is False:
        with _lock:
            session = _sessions.get(session_id)
            if session is not None:
                session["pending"] = "\n\n".join(t for t in (session["pending"], text) if t)


def _post_llm_call(session_id=None, **_):
    session_id = str(session_id or "")
    with _lock:
        session = _sessions.get(session_id)
        if session is None:
            return None
        turn, room = session["turn"], session["env"]
    # The copied context keeps the turn's session, which inject_message addresses.
    context = contextvars.copy_context()
    threading.Thread(target=context.run, args=(_listen, session_id, turn, room), daemon=True,
                     name="mukade-chat-listen").start()
    return None


def _finalize(session_id=None, **_):
    with _lock:
        session = _sessions.pop(str(session_id or ""), None)
        if session is not None:
            _end_wait(session)


def _end_all():
    with _lock:
        for session in list(_sessions.values()):
            _end_wait(session)


def _tool(name, allowed):
    operation = name.removeprefix("chat_")

    def handle(args, session_id=None, **_):
        with _lock:
            session = _sessions.get(str(session_id or ""))
            room = session and session["env"]
        if not room:
            return json.dumps({"error": "This Hermes session is not in a mukade chat room."})
        if args is not None and not isinstance(args, dict):
            return json.dumps({"error": "Tool arguments must be a JSON object."})
        argv, text = [CONFIG["exe"], "chat", operation, "--json"], ""
        for key, value in (args or {}).items():
            if key not in allowed:
                return json.dumps({"error": f"Unsupported argument: {key}"})
            if value is None:
                continue
            if key == "text":
                argv += ["--text-file", "-"]
                text = str(value)
                continue
            if isinstance(value, bool):
                value = "true" if value else "false"
            elif isinstance(value, list):
                value = ",".join(str(item) for item in value)
            argv += ["--" + key.replace("_", "-"), str(value)]
        out, err = _run(argv, room, text, CONFIG["tool_timeout"])
        if out and out.strip():
            return out.strip()
        return json.dumps({"error": (err or "").strip()[-2000:] or "mukade did not answer"})

    return handle


def register(ctx):
    _plugin["ctx"] = ctx
    ctx.register_hook("pre_llm_call", _pre_llm_call)
    ctx.register_hook("post_llm_call", _post_llm_call)
    ctx.register_hook("on_session_finalize", _finalize)
    atexit.register(_end_all)
    # As an MCP server's tools are named in other harnesses (mcp__mukade__chat_send), so that no
    # other plugin's chat_send is taken for mukade's.
    for tool in CONFIG["tools"]:
        name = "mukade_" + tool["name"]
        allowed = frozenset((tool.get("inputSchema") or {}).get("properties") or {})
        ctx.register_tool(
            name=name, toolset="mukade_chat", handler=_tool(tool["name"], allowed),
            schema={"name": name, "description": tool["description"], "parameters": tool["inputSchema"]},
            description=tool["description"],
        )
