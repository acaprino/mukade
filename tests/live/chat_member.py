"""A harness launched into a Mukade chat room against the local mock model. One launch starts immediately.
Another joins before its first prompt, starts on a mention, wakes on the next and ends with nothing left when a
person presses Ctrl+C while it listens. A third is killed while waiting. The desktop's chat_members reports each
launch's state. Every folder the test makes has spaces in its name, Mukade's own too.

    uv run --no-project --with pywinpty python tests/live/chat_member.py --harness <id> \
        --mukade <mukade.exe> --bin <folder of the harness's executable> --report <file.json>

Hermes Agent first takes mukade's plugin with `mukade chat trust hermes` (checked again: a second trust writes nothing),
and its turn runs on the gateway Hermes starts for its tools, which ends by itself once idle.

Windows and Linux. Listening and Ctrl+C require Windows and pywinpty. The loopback mock calls Mukade's send tool
once per turn. For Antigravity only the adapter runs, with a stand-in for agy, never the personal Google profile.
"""

import argparse
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import uuid

from lifecycle import HARNESS, environment
from processes import WINDOWS, cleanup, kill, popen, survivors

HERE = Path(__file__).resolve().parent
PROMPT = "LIVE-CHAT-PROMPT say hello to the room"
TERMINAL_STATES = {"exited", "interrupted", "failed"}


def call(argv, env, cwd, timeout=120, left_ok=False, settle=8, stdin=subprocess.DEVNULL):
    """Run argv in a job of its own; its output, and an error if it fails or leaves processes it should not."""
    token = uuid.uuid4().hex
    with tempfile.TemporaryFile() as output:
        p = popen([str(a) for a in argv], token, env, cwd=cwd, stdin=stdin, stdout=output, stderr=subprocess.STDOUT)
        try:
            p.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            kill(p, token)
            cleanup(token)
            output.seek(0)
            raise RuntimeError(f"{Path(argv[0]).name} {argv[1:3]} timed out: {output.read().decode(errors='replace')[-800:]}")
        output.seek(0)
        text = output.read().decode(errors="replace")
        if left_ok:
            return text, token
        deadline = time.monotonic() + settle
        while survivors(token) and time.monotonic() < deadline:
            time.sleep(0.1)
        left = survivors(token)
        cleanup(token)
        if left:
            raise RuntimeError(f"{Path(argv[0]).name} {argv[1:3]} left processes {left}")
        if p.returncode:
            raise RuntimeError(f"{Path(argv[0]).name} {argv[1:3]} exited {p.returncode}: {text[-1200:]}")
        return text, None


def last_json(text):
    """The JSON a mukade command printed: one document, pretty or on one line, after any notes."""
    lines = text.splitlines()
    for start, line in enumerate(lines):
        if line.startswith(("{", "[")):
            try:
                return json.loads("\n".join(lines[start:]))
            except json.JSONDecodeError:
                pass
    for line in reversed(lines):
        line = line.strip()
        if line.startswith(("{", "[")):
            try:
                return json.loads(line)
            except json.JSONDecodeError:
                continue
    raise RuntimeError("no JSON in: " + text[-400:])


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def replies(events, member, host, after):
    return [e["event_id"] for e in events if e["kind"] == "message" and int(e["event_id"]) > int(after)
            and e["actor"].get("member_id") == member and e["recipient_ids"] == [host]
            and e["payload"]["text"].startswith("@pm MOCK-ANSWER ")]


def is_model_request(request):
    return (request["method"] == "POST"
            and request["path"].endswith(("/messages", "/responses", "/chat/completions")))


def is_turn(request):
    """Exclude catalog, token-count and title requests from delivery evidence."""
    return is_model_request(request) and bool(request["body"].get("tools"))


def in_launch_state(member, expected):
    """A terminal state must have a departure time, and an active member must have none."""
    state = member.get("launch_state")
    if state not in expected:
        return False
    return bool(member["left_at"]) if state in TERMINAL_STATES else member["left_at"] is None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--harness", required=True, choices=HARNESS)
    parser.add_argument("--mukade", required=True, type=Path)
    parser.add_argument("--bin", required=True, type=Path, help="folder that holds the harness's executable")
    parser.add_argument("--report", required=True, type=Path)
    parser.add_argument("--listen", type=int, default=300)
    parser.add_argument("--hermes-enabled", action="store_true", help="diagnose chat separately from first plugin activation")
    args = parser.parse_args()
    if args.hermes_enabled and args.harness != "hermes":
        parser.error("--hermes-enabled applies only to Hermes")
    adapter_only = args.harness == "antigravity"
    report = {"harness": args.harness, "platform": "Windows" if WINDOWS else "Linux", "steps": [], "status": "failed",
              "adapter_only": adapter_only}
    root = Path(tempfile.mkdtemp(prefix="suite chat "))
    homes = {name: root / name for name in ("home dir", "harness home", "chat data", "work dir", "Mukade app")}
    for folder in homes.values():
        folder.mkdir()
    # Never copy a portable installation's personal mukade-data into the lab.
    mukade = homes["Mukade app"] / args.mukade.name
    shutil.copy2(args.mukade, mukade)
    chat = mukade.with_name("mukade-chat" + mukade.suffix)
    if args.mukade.with_name(chat.name).exists():
        shutil.copy2(args.mukade.with_name(chat.name), chat)
    log = root / "mock requests.jsonl"
    log.touch()
    # The lifecycle suite's temporary profile: no folder of the person's, no key, no harness of theirs on PATH.
    env = environment(homes["home dir"])
    env.update({
        "PATH": os.pathsep.join([str(args.bin), env["PATH"]]),
        "DSH_HOME": str(homes["harness home"]), "HERMES_HOME": str(homes["harness home"]),
        "MUKADE_DATA_DIR": str(homes["chat data"]),
        "MOCK_API_KEY": "mock-key", "NO_COLOR": "1", "DISABLE_TELEMETRY": "1",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "PI_SKIP_VERSION_CHECK": "1",
        "PI_TELEMETRY": "0", "DO_NOT_TRACK": "1", "NO_UPDATE_NOTIFIER": "1",
    })
    mock_token, service_token, console_token = uuid.uuid4().hex, None, uuid.uuid4().hex
    mock = popen(["node", str(HERE / "mock-model.mjs"), str(log), "--answer-in-room"], mock_token, env,
                 cwd=root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)

    def step(name, **detail):
        report["steps"].append({"step": name, **detail})
        print("PASS ", name, json.dumps(detail) if detail else "", flush=True)

    def requests_since(offset, match=is_turn):
        lines = log.read_text(encoding="utf-8").splitlines()[offset:]
        return [r for line in lines if line.strip() and match(r := json.loads(line))]

    def mk(*argv, timeout=120, **kw):
        return call([mukade, "chat", *argv], env, homes["work dir"], timeout, **kw)[0]

    def desktop(op, params, timeout=12):
        # Releases put the desktop chat operations in a separate executable.
        command = [chat, "--serve"] if chat.exists() else [mukade, "serve"]
        request = {"id": 1, "op": op, "args": params}
        with tempfile.TemporaryFile() as stream:
            stream.write((json.dumps(request) + "\n").encode())
            stream.seek(0)
            text, _ = call(command, env, homes["work dir"], timeout, stdin=stream)
        reply = last_json(text)
        require(reply.get("id") == 1 and reply.get("ok") is True, f"{op} failed: {reply.get('error')}")
        return reply["result"]

    def desktop_members(timeout):
        return desktop("chat_members", {"room_id": room}, timeout)["items"]

    def desktop_state(expected, member=None, *, before=(), process=None, started=None):
        """Find the one new launch, or follow its exact member ID to a subsequent state."""
        deadline = (time.monotonic() if started is None else started) + 12
        current = None
        while time.monotonic() < deadline:
            if process is not None:
                require(process.poll() is None, "the launcher exited before reaching the expected state")
            listed = desktop_members(max(0.1, deadline - time.monotonic()))
            require(any(m["member_id"] == owner["member_id"] and m["left_at"] is None for m in listed),
                    "the host disappeared from chat_members")
            matches = [m for m in listed if m["member_id"] not in before and not m.get("host")]
            if member is not None:
                matches = [m for m in matches if m["member_id"] == member["member_id"]]
            require(len(matches) <= 1, "one launch joined more than once")
            current = matches[0] if matches else None
            if current and in_launch_state(current, expected) and time.monotonic() <= deadline:
                require(current["harness"] == args.harness and current["role"] == "lead" and current["name"],
                        "wrong harness, role or name in chat_members")
                return current
            time.sleep(0.2)
        state = current and (current.get("launch_state"), current.get("left_at"))
        raise RuntimeError(f"chat_members expected {sorted(expected)} within 12 seconds, got {state}")

    def answers(member, after):
        events = last_json(mk("ledger", "--room-id", room, "--limit", "100"))["items"]
        return replies(events, member["member_id"], owner["member_id"], after)

    def send(text):
        return last_json(mk("send", "--room-id", room, "--member-handle", owner["member_handle"], "--text", text))["event"]

    try:
        port = mock.stdout.readline().decode().strip()
        require(port.isdigit(), "the mock did not start: " + port)
        url = f"http://127.0.0.1:{port}"
        hermes = args.harness == "hermes"
        # Hermes keeps its tools' gateway running after a turn until it has been idle this long.
        settle = 40 if hermes or args.harness == "codex" else 8
        if adapter_only:
            env["MUKADE_AGY_EXE"] = sys.executable
            env["MUKADE_AGY_HOME"] = str(homes["harness home"])
            turn = [str(HERE / "agy_chat_adapter.py"), str(chat)]
        elif args.harness == "codex":
            (Path(env["CODEX_HOME"]) / "config.toml").write_text(
                'model = "mock-model"\nmodel_provider = "mock"\nfeatures.code_mode = false\n'
                '[model_providers.mock]\nname = "mock"\n'
                f'base_url = "{url}/v1"\nwire_api = "responses"\nenv_key = "MOCK_API_KEY"\n', encoding="utf-8")
            turn = ["exec", "--skip-git-repo-check", PROMPT]
        elif args.harness == "claude_code":
            env.update(ANTHROPIC_BASE_URL=url, ANTHROPIC_API_KEY="mock-key", ENABLE_TOOL_SEARCH="false")
            turn = ["-p", PROMPT, "--allowedTools", "mcp__plugin_mukade_mukade__chat_send"]
        elif args.harness == "pi":
            store = Path(env["PI_CODING_AGENT_DIR"])
            (store / "models.json").write_text(json.dumps({"providers": {"mock": {
                "baseUrl": url, "api": "anthropic-messages", "apiKey": "mock-key", "models": [{"id": "mock-model"}]
            }}}), encoding="utf-8")
            turn = ["--provider", "mock", "--model", "mock-model", "-p", PROMPT]
        elif args.harness == "opencode":
            env.update(OPENCODE_DISABLE_PROJECT_CONFIG="1", OPENCODE_CONFIG_PROJECT_DISABLE="1",
                       OPENCODE_DISABLE_CLAUDE_CODE="1", OPENCODE_TEST_HOME=env["HOME"],
                       OPENCODE_DB=str(homes["harness home"] / "opencode.db"))
            config = Path(env["XDG_CONFIG_HOME"]) / "opencode"
            config.mkdir(exist_ok=True)
            (config / "opencode.json").write_text(json.dumps({
                "model": "mock/mock-model", "autoupdate": False, "share": "disabled",
                "provider": {"mock": {"npm": "@ai-sdk/openai-compatible", "name": "mock",
                                      "options": {"baseURL": f"{url}/v1", "apiKey": "mock-key"},
                                      "models": {"mock-model": {"name": "mock-model"}}}}
            }), encoding="utf-8")
            turn = ["run", PROMPT]
        elif hermes:
            runtime = homes["harness home"] / "tools"
            runtime.mkdir()
            env.update(HERMES_RUNTIME_DIR=str(runtime), PYTHONDONTWRITEBYTECODE="1")
            if args.hermes_enabled:
                # The installed Hermes PM starts a new dependency sync on first activation.
                env["PYTHONWARNINGS"] = "ignore::Warning:requests"
                report["skipped"] = ["Hermes first plugin activation"]
            (homes["harness home"] / "config.yaml").write_text("\n".join([
                "updates:", "  check: false", "telemetry:", "  shared_metrics:", "    enabled: false", "    send: false",
                "gateway:", "  unmanaged_idle_exit_seconds: 15",
                *(["plugins:", "  enabled:", "    - mukade_chat"] if args.hermes_enabled else []),
                "model:", "  default: mock-model", "  provider: custom", f"  base_url: {url}/v1", "  api_key: mock", ""]),
                encoding="utf-8")
            turn = ["chat", "-Q", "--yolo", "-q", PROMPT]
        else:
            patch = homes["harness home"] / "live patch.yml"
            patch.write_text("\n".join([
                "- id: llm-pi-ai", "  config:", "    providers:", "      mock:", "        apiKeyEnv: MOCK_API_KEY",
                "        api: anthropic-messages", f"        baseURL: {url}", "        models:", "          - id: mock-model",
                "- id: agent-default-model", "  config:", "    provider: mock", "    model: mock-model", ""]), encoding="utf-8")
            turn = ["--profile", "headless", "--patch", str(patch), PROMPT]
        listening_turn = ["chat", "--cli", "--yolo", "-q", PROMPT] if hermes else turn

        _, service_token = call([mukade, "chat", "start"], env, homes["work dir"], 60, left_ok=True)
        room = last_json(mk("open", "--name", "live-chat"))["room_id"]
        owner = last_json(mk("join", "--room-id", room, "--harness", "host", "--role", "lead", "--name", "pm", "--host"))
        ping = "LIVE-PING-from-the-host"
        first_event = send(ping)
        step("paths with spaces", root=str(root), mukade=str(mukade), harness_bin=str(args.bin))

        if args.harness == "codex":
            trusted = last_json(mk("trust", "codex"))
            require(trusted.get("status") == "trusted" and len(trusted["hooks"]) == 3, "Codex hooks not trusted")
            step("trust: three Codex hooks in the isolated profile")

        if hermes:
            planned = last_json(mk("trust", "hermes", "--dry-run", timeout=120))
            plugin = homes["harness home"] / "plugins" / "mukade_chat"
            require(planned.get("status") == "dry_run" and not plugin.exists(), f"the dry run wrote something: {planned}")
            trusted = last_json(mk("trust", "hermes", timeout=900, settle=settle))
            require(trusted.get("status") == "trusted", f"chat trust hermes: {trusted}")
            installed = sorted(f.name for f in plugin.iterdir())
            require(installed == ["__init__.py", "mukade.json", "plugin.yaml"], f"plugin files: {installed}")
            config = json.loads((plugin / "mukade.json").read_text(encoding="utf-8"))
            require(Path(config["exe"]).samefile(chat if chat.exists() else mukade), "the plugin names another program")
            again = last_json(mk("trust", "hermes", timeout=300, settle=settle))
            require(again.get("written") == [] and again.get("passthrough_added") == [] and again.get("enabled"),
                    f"a second trust changed something: {again}")
            step("trust: Hermes reports the installed plugin enabled", report=trusted,
                 second=again)

        # 1. One turn: what the room said reaches the model, and the model's answer reaches the room.
        offset = len(log.read_text(encoding="utf-8").splitlines())
        launch = [str(mukade), "chat", "launch", args.harness, "--room", "live-chat", "--role", "lead"]
        call([*launch, "--start-now", "--", *turn], env, homes["work dir"], 300, settle=settle)
        sent = requests_since(offset)
        told = [r for r in sent if ping in json.dumps(r.get("body")) and PROMPT in json.dumps(r.get("body"))]
        require(adapter_only or told, f"the room's message never reached the model ({len(sent)} requests)")
        # A harness may also ask the model for a title, without tools: the turn's tools are those of all its requests.
        # Hermes lists further tools in a deferred catalog (`- <name>: ...` in a tool's description), run by `tool_call`.
        offered = [t for r in sent for t in (r.get("body") or {}).get("tools", [])]
        tools = sorted({t.get("name") or t.get("function", {}).get("name") for t in offered} - {None})
        catalog = "\n".join(t.get("description") or t.get("function", {}).get("description") or "" for t in offered)
        mukade_tools = sorted({t for t in tools if "mukade" in t.lower()}
                              | set(re.findall(r"^- (\S*mukade\S*?):", catalog, re.I | re.M)))
        if adapter_only:
            step("Antigravity hooks only: the stand-in received the host's message")
        else:
            require(mukade_tools, f"no request of the turn offered the room's tools: {tools}")
            step("receive: the host's message and the prompt reached the model", requests=len(sent), mukade_tools=len(mukade_tools))
        members = last_json(mk("members", "--room-id", room))
        members = members if isinstance(members, list) else members.get("items", [])
        agents = [m for m in members if not m.get("host")]
        require(len(agents) == 1 and agents[0]["harness"] == args.harness, "expected exactly one agent of this harness")
        first = agents[0]
        require(first.get("left_at"), "the first member stayed active after its harness exited")
        finished = desktop_state({"exited"}, first)
        step("start-now: one member after the first prompt", member=first["name"], state=finished["launch_state"])
        said = answers(first, first_event["event_id"])
        require(len(said) == 1, f"expected one reply to @pm in the ledger, got {len(said)}")
        step("send: one reply to @pm in the room", member=first["name"], event=said[0])

        # 2. The listener joins before its first turn and keeps that identity through both mentions.
        if not WINDOWS:
            report.setdefault("skipped", []).append("Windows-only listener and Ctrl+C")
        else:
            control = root / "press ctrl-c"
            console_log = root / "console.log"
            spec = {"argv": [*launch, "--listen", str(args.listen), "--wait-for-mention", "--", *listening_turn],
                    "cwd": str(homes["work dir"]), "log": str(console_log), "control": str(control), "grace": 30}
            before = {m.get("member_id") for m in members}
            offset = len(log.read_text(encoding="utf-8").splitlines())
            started = time.monotonic()
            console = popen([sys.executable, str(HERE / "chat_console.py"), json.dumps(spec)], console_token, env,
                            cwd=root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            second = desktop_state({"waiting"}, before=before, process=console, started=started)
            joined = time.monotonic() - started
            require(not requests_since(offset, is_model_request), "the model ran before the listener joined")
            step("wait-for-mention: joined before the first prompt", member=second["name"],
                 state=second["launch_state"], seconds=round(joined, 1))

            plain = send("LIVE-START-PLAIN")
            self_ping = send("@pm LIVE-START-SELF")
            require(not plain["recipient_ids"] and self_ping["recipient_ids"] == [owner["member_id"]], "wrong recipients")
            time.sleep(3)
            require(console.poll() is None and not answers(second, said[0]), "early reply or listener exited before mention")
            desktop_state({"waiting"}, second, process=console)
            require(not requests_since(offset, is_model_request), "the model ran before the first mention")
            step("wait-for-mention: no start for a plain message or a mention of the host")

            start = f"@{second['name']} LIVE-START-for-the-listener"
            initial = send(start)
            require(initial["recipient_ids"] == [second["member_id"]], "the first mention missed the listener")
            deadline = time.monotonic() + 240
            while time.monotonic() < deadline and console.poll() is None and not answers(second, initial["event_id"]):
                time.sleep(1)
            time.sleep(3)
            require(len(answers(second, initial["event_id"])) == 1, "expected one reply to @pm after the first mention")
            if not adapter_only:
                expected = (PROMPT, "LIVE-START-PLAIN", "LIVE-START-SELF", f"#{initial['event_id']} pm (to you): {start}")
                bodies = (json.dumps(r["body"]) for r in requests_since(offset))
                require(any(all(part in body for part in expected) for body in bodies),
                        "the first mention, pending messages and explicit prompt did not reach the model together")
            step("start: first mention led to one reply to @pm from the waiting member", member=second["name"])
            require(console.poll() is None, "the instance ended its turn instead of listening")
            listening = desktop_state({"listening"}, second, process=console)
            step("listen: after its turn the instance stays, waiting", member=second["name"], state=listening["launch_state"])
            plain = send("LIVE-PLAIN")
            self_ping = send("@pm LIVE-SELF")
            require(not plain["recipient_ids"] and self_ping["recipient_ids"] == [owner["member_id"]], "wrong recipients")
            time.sleep(3)
            require(console.poll() is None and not answers(second, plain["event_id"]), "early reply or listener exited")
            require(not any("LIVE-PLAIN" in json.dumps(r["body"]) or "LIVE-SELF" in json.dumps(r["body"])
                            for r in requests_since(offset)), "an unaddressed line woke the listener")
            step("quiet: no wake for a plain message or a mention of the host")
            wake = "LIVE-WAKE-for-the-listener"
            woke_at = time.monotonic()
            directed = send(f"@{second['name']} {wake}")
            require(directed["recipient_ids"] == [second["member_id"]], "the mention missed the listener")
            deadline = time.monotonic() + 120
            while time.monotonic() < deadline and console.poll() is None and not answers(second, directed["event_id"]):
                time.sleep(1)
            woke = [json.dumps(r["body"]) for r in requests_since(offset) if wake in json.dumps(r["body"])]
            require(adapter_only or (woke and "LIVE-PLAIN" in woke[0] and "LIVE-SELF" in woke[0]),
                    "the listener did not receive the addressed message with both pending lines")
            elapsed = round(time.monotonic() - woke_at, 1)
            time.sleep(3)
            require(len(answers(second, directed["event_id"])) == 1, "expected one new reply to @pm after the wake")
            require(console.poll() is None, "the instance ended after the woken turn instead of listening again")
            listening = desktop_state({"listening"}, second, process=console)
            step("wake: pending messages delivered and one reply to @pm", seconds=elapsed, state=listening["launch_state"])
            replay = {"events": last_json(mk("ledger", "--room-id", room, "--limit", "100"))["items"],
                      "members": desktop_members(12), "target": second["member_id"], "request": directed["event_id"]}
            with tempfile.TemporaryFile() as stream:
                stream.write(json.dumps(replay).encode())
                stream.seek(0)
                call(["node", str(HERE / "chat_reply.mjs")], env, root, 12, stdin=stream)
            step("reply status: replay shows the warning at 60 seconds and clears it on the reply")
            control.touch()
            out = console.communicate(timeout=60)[0].decode(errors="replace")
            result = last_json(out)
            require(result.get("pressed") and result.get("ended"), "Ctrl+C did not end the listener within 30 s")
            deadline = time.monotonic() + settle + 2
            while survivors(console_token) and time.monotonic() < deadline:
                time.sleep(0.1)
            left = survivors(console_token)
            require(not left, f"processes left after Ctrl+C: {left}")
            cancelled = desktop_state(TERMINAL_STATES, second)
            step("cancel: Ctrl+C while it listens ends it with nothing left", presses=result.get("presses"),
                 seconds=result.get("seconds"), exit=result.get("exit"), state=cancelled["launch_state"])
            after = last_json(mk("members", "--room-id", room))["items"]
            require({m["member_id"] for m in after} == before | {second["member_id"]}, "unexpected change of membership")
            require(all(m.get("left_at") for m in after if not m.get("host")), "agent still active after Ctrl+C")
            require(len(answers(second, said[0])) == 2, "expected exactly two replies from the same listener")
            step("the service still answers after the cancel", members=len(after))

            # 3. Only this launcher belongs to the new Windows job. The service and host must survive it.
            crash_token = uuid.uuid4().hex
            started = time.monotonic()
            launcher = popen(spec["argv"], crash_token, env, cwd=homes["work dir"], stdin=subprocess.DEVNULL,
                             stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
            try:
                third = desktop_state({"waiting"}, before={m["member_id"] for m in after},
                                      process=launcher, started=started)
                require(launcher.poll() is None, "the launcher exited before the forced termination")
                killed = time.monotonic()
                kill(launcher, crash_token)
            finally:
                cleanup(crash_token)
            interrupted = desktop_state({"interrupted"}, third, started=killed)
            elapsed = round(time.monotonic() - killed, 1)
            final = last_json(mk("members", "--room-id", room))["items"]
            require(any(m["member_id"] == third["member_id"] and m.get("left_at") for m in final),
                    "the service still lists the interrupted launcher as active")
            step("forced termination: the waiting member left and the host stayed", member=third["name"],
                 state=interrupted["launch_state"], seconds=elapsed)

            # 4. Retiring a waiting agent revokes only its handle and never starts a model turn.
            retire_token = uuid.uuid4().hex
            offset = len(log.read_text(encoding="utf-8").splitlines())
            launcher = popen(spec["argv"], retire_token, env, cwd=homes["work dir"], stdin=subprocess.DEVNULL,
                             stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
            try:
                fourth = desktop_state({"waiting"}, before={m["member_id"] for m in final}, process=launcher)
                retired = desktop("chat_write", {"operation": "retire", "args": {
                    "request_id": str(uuid.uuid4()), "room_id": room, "member_id": fourth["member_id"],
                    "member_handle": owner["member_handle"]}})
                require(retired["member_id"] == fourth["member_id"], "retired the wrong member")
                launcher.wait(timeout=12)
            finally:
                if launcher.poll() is None:
                    kill(launcher, retire_token)
                cleanup(retire_token)
            roster = {m["member_id"]: m for m in desktop_members(12)}
            require(roster[fourth["member_id"]]["left_at"] and not roster[owner["member_id"]]["left_at"],
                    "retire did not leave the host alone")
            require(not requests_since(offset, is_model_request), "retiring a waiting launch started the model")
            step("retire: only the selected waiting member left and no turn started")
        report["status"] = "partial" if adapter_only or report.get("skipped") else "passed"
    except (RuntimeError, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        report["error"] = str(error)
        print("FAIL ", error, flush=True)
    finally:
        try:
            call([mukade, "chat", "stop"], env, homes["work dir"], 60)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            report.setdefault("cleanup", []).append(str(error))
            report["status"] = "failed"
        for token, process in ((service_token, None), (console_token, None), (mock_token, mock)):
            if not token:
                continue
            if process is not None and process.poll() is None:
                kill(process, token)
            cleanup(token)
        args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        shutil.rmtree(root, ignore_errors=True)
    print(json.dumps({"status": report["status"]}))
    return 1 if report["status"] == "failed" else 0


if __name__ == "__main__":
    sys.exit(main())
