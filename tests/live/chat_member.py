"""A harness launched into a Mukade chat room, end to end, against the local mock model: it receives what the room
said, answers in the room, listens for a message addressed to it and wakes for it, and ends with nothing left when a
person presses Ctrl+C while it listens. Every folder the test makes has spaces in its name, Mukade's own too.

    uv run --no-project --with pywinpty python tests/live/chat_member.py --harness deepseek_harness|hermes \
        --mukade <mukade.exe> --bin <folder of the harness's executable> --report <file.json>

Hermes Agent first takes mukade's plugin with `mukade chat trust hermes` (checked again: a second trust writes nothing),
and its turn runs on the gateway Hermes starts for its tools, which ends by itself once idle.

Windows and Linux; the Ctrl+C step needs a pseudoconsole (Windows: pywinpty) and is skipped without it. No key, no
real model: the mock answers on 127.0.0.1 and calls Mukade's send tool once per turn (`--answer-in-room`).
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

from lifecycle import environment
from processes import WINDOWS, cleanup, kill, popen, survivors

HERE = Path(__file__).resolve().parent
PROMPT = "LIVE-CHAT-PROMPT say hello to the room"


def call(argv, env, cwd, timeout=120, left_ok=False, settle=8):
    """Run argv in a job of its own; its output, and an error if it fails or leaves processes it should not."""
    token = uuid.uuid4().hex
    with tempfile.TemporaryFile() as output:
        p = popen([str(a) for a in argv], token, env, cwd=cwd, stdin=subprocess.DEVNULL, stdout=output, stderr=subprocess.STDOUT)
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--harness", required=True, choices=["deepseek_harness", "hermes"])
    parser.add_argument("--mukade", required=True, type=Path)
    parser.add_argument("--bin", required=True, type=Path, help="folder that holds the harness's executable")
    parser.add_argument("--report", required=True, type=Path)
    parser.add_argument("--listen", type=int, default=180)
    args = parser.parse_args()
    report = {"harness": args.harness, "platform": "Windows" if WINDOWS else "Linux", "steps": [], "status": "failed"}
    root = Path(tempfile.mkdtemp(prefix="suite chat "))
    homes = {name: root / name for name in ("home dir", "harness home", "chat data", "work dir", "Mukade app")}
    for folder in homes.values():
        folder.mkdir()
    # Mukade itself runs from a folder with a space too.
    shutil.copytree(args.mukade.parent, homes["Mukade app"], dirs_exist_ok=True)
    mukade = homes["Mukade app"] / args.mukade.name
    log = root / "mock requests.jsonl"
    log.touch()
    # The lifecycle suite's temporary profile: no folder of the person's, no key, no harness of theirs on PATH.
    env = environment(homes["home dir"])
    env.update({
        "PATH": os.pathsep.join([str(args.bin), env["PATH"]]),
        "DSH_HOME": str(homes["harness home"]), "HERMES_HOME": str(homes["harness home"]),
        "MUKADE_DATA_DIR": str(homes["chat data"]),
        "MOCK_API_KEY": "mock-key", "NO_COLOR": "1",
    })
    mock_token, service_token, console_token = uuid.uuid4().hex, None, uuid.uuid4().hex
    mock = popen(["node", str(HERE / "mock-model.mjs"), str(log), "--answer-in-room"], mock_token, env,
                 cwd=root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)

    def step(name, **detail):
        report["steps"].append({"step": name, **detail})
        print("PASS ", name, json.dumps(detail) if detail else "", flush=True)

    def requests_since(offset):
        lines = log.read_text(encoding="utf-8").splitlines()[offset:]
        return [json.loads(line) for line in lines if line.strip()]

    def mk(*argv, timeout=120, **kw):
        return call([mukade, "chat", *argv], env, homes["work dir"], timeout, **kw)[0]

    def answers(room):
        """The room's messages that carry the mock's answer (a room of this test fits in one page of 100)."""
        doc = last_json(mk("export", "--room-id", room, "--limit", "100"))
        return [i for i in doc.get("items", []) if i.get("type") not in ("room", "member") and "MOCK-ANSWER" in json.dumps(i)]

    try:
        port = mock.stdout.readline().decode().strip()
        require(port.isdigit(), "the mock did not start: " + port)
        url = f"http://127.0.0.1:{port}"
        hermes = args.harness == "hermes"
        # Hermes keeps its tools' gateway running after a turn until it has been idle this long.
        settle = 40 if hermes else 8
        if hermes:
            (homes["harness home"] / "config.yaml").write_text("\n".join([
                "updates:", "  check: false", "telemetry:", "  shared_metrics:", "    enabled: false", "    send: false",
                "gateway:", "  unmanaged_idle_exit_seconds: 15",
                "model:", "  default: mock-model", "  provider: custom", f"  base_url: {url}/v1", "  api_key: mock", ""]),
                encoding="utf-8")
            turn = ["chat", "-Q", "--yolo", "-q", PROMPT]
            # On a terminal `-q` seeds the first turn of the interactive session, which then stays.
            listening_turn = ["chat", "--cli", "--yolo", "-q", PROMPT]
        else:
            patch = homes["harness home"] / "live patch.yml"
            patch.write_text("\n".join([
                "- id: llm-pi-ai", "  config:", "    providers:", "      mock:", "        apiKeyEnv: MOCK_API_KEY",
                "        api: anthropic-messages", f"        baseURL: {url}", "        models:", "          - id: mock-model",
                "- id: agent-default-model", "  config:", "    provider: mock", "    model: mock-model", ""]), encoding="utf-8")
            turn = ["--profile", "headless", "--patch", str(patch), PROMPT]
            listening_turn = turn

        _, service_token = call([mukade, "chat", "start"], env, homes["work dir"], 60, left_ok=True)
        room = last_json(mk("open", "--name", "live-dsh"))["room_id"]
        host = last_json(mk("join", "--room-id", room, "--harness", "host", "--role", "peer", "--host"))["member_handle"]
        ping = "LIVE-PING-from-the-host"
        mk("send", "--room-id", room, "--member-handle", host, "--text", ping)
        step("paths with spaces", root=str(root), mukade=str(mukade), harness_bin=str(args.bin))

        if hermes:
            planned = last_json(mk("trust", "hermes", "--dry-run", timeout=120))
            plugin = homes["harness home"] / "plugins" / "mukade_chat"
            require(planned.get("status") == "dry_run" and not plugin.exists(), f"the dry run wrote something: {planned}")
            trusted = last_json(mk("trust", "hermes", timeout=900, settle=settle))
            require(trusted.get("status") == "trusted", f"chat trust hermes: {trusted}")
            installed = sorted(f.name for f in plugin.iterdir())
            require(installed == ["__init__.py", "mukade.json", "plugin.yaml"], f"plugin files: {installed}")
            config = json.loads((plugin / "mukade.json").read_text(encoding="utf-8"))
            require(Path(config["exe"]) == mukade, f"the plugin names {config['exe']}, not {mukade}")
            again = last_json(mk("trust", "hermes", timeout=300, settle=settle))
            require(again.get("written") == [] and again.get("passthrough_added") == [] and again.get("enabled"),
                    f"a second trust changed something: {again}")
            step("trust: mukade's plugin installed and enabled with Hermes's own commands", report=trusted,
                 second=again)

        # 1. One turn: what the room said reaches the model, and the model's answer reaches the room.
        offset = len(log.read_text(encoding="utf-8").splitlines())
        call([mukade, "chat", "launch", args.harness, "--room", "live-dsh", "--", *turn], env, homes["work dir"], 300,
             settle=settle)
        sent = requests_since(offset)
        told = [r for r in sent if ping in json.dumps(r.get("body")) and PROMPT in json.dumps(r.get("body"))]
        require(told, f"the room's message never reached the model ({len(sent)} requests)")
        # A harness may also ask the model for a title, without tools: the turn's tools are those of all its requests.
        # Hermes lists further tools in a deferred catalog (`- <name>: ...` in a tool's description), run by `tool_call`.
        offered = [t for r in sent for t in (r.get("body") or {}).get("tools", [])]
        tools = sorted({t.get("name") or t.get("function", {}).get("name") for t in offered} - {None})
        catalog = "\n".join(t.get("description") or t.get("function", {}).get("description") or "" for t in offered)
        mukade_tools = sorted({t for t in tools if "mukade" in t.lower()}
                              | set(re.findall(r"^- (\S*mukade\S*?):", catalog, re.I | re.M)))
        require(mukade_tools, f"no request of the turn offered the room's tools: {tools}")
        step("receive: the host's message and the prompt reached the model", requests=len(sent), mukade_tools=len(mukade_tools))
        members = last_json(mk("members", "--room-id", room))
        members = members if isinstance(members, list) else members.get("items", [])
        kind = "hermes" if hermes else "deepseek"
        first = next((m for m in members if not m.get("host") and kind in (m.get("harness") or "")), None)
        require(first, f"the instance is not a member of the room: {members}")
        said = answers(room)
        require(said, "the model's answer never reached the room")
        step("send: the model's answer is a message of the room", member=first.get("name"), message=json.dumps(said[0])[:300])

        # 2. Listening: the turn ends, the instance waits; a message addressed to it wakes it; Ctrl+C ends it.
        if not WINDOWS:
            step("listen and Ctrl+C skipped: the pseudoconsole step is Windows only")
        else:
            control = root / "press ctrl-c"
            console_log = root / "console.log"
            spec = {"argv": [str(mukade), "chat", "launch", args.harness, "--room", "live-dsh", "--listen", str(args.listen), "--",
                             *listening_turn],
                    "cwd": str(homes["work dir"]), "log": str(console_log), "control": str(control), "grace": 30}
            before = {m.get("member_id") for m in members}
            offset = len(log.read_text(encoding="utf-8").splitlines())
            console = popen([sys.executable, str(HERE / "chat_console.py"), json.dumps(spec)], console_token, env,
                            cwd=root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            second = None
            deadline = time.monotonic() + 240
            while time.monotonic() < deadline and second is None:
                time.sleep(2)
                listed = last_json(mk("members", "--room-id", room))
                listed = listed if isinstance(listed, list) else listed.get("items", [])
                fresh = [m for m in listed if m.get("member_id") not in before and not m.get("host")]
                if fresh and len(answers(room)) >= 2:
                    second = fresh[0]
            require(second, "the listening instance never answered its first turn: " + console_log.read_text(errors="replace")[-600:])
            time.sleep(3)
            require(console.poll() is None, "the instance ended its turn instead of listening")
            step("listen: after its turn the instance stays, waiting", member=second.get("name"))
            wake = "LIVE-WAKE-for-the-listener"
            woke_at = time.monotonic()
            mk("send", "--room-id", room, "--member-handle", host, "--text", f"@{second.get('name')} {wake}")
            deadline = time.monotonic() + 120
            woke = []
            while time.monotonic() < deadline and not woke:
                time.sleep(1)
                woke = [r for r in requests_since(offset) if wake in json.dumps(r.get("body"))]
            require(woke, "the message addressed to the listener never reached the model")
            step("wake: a message addressed to it starts a new turn with it", seconds=round(time.monotonic() - woke_at, 1))
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline and len(answers(room)) < 3:
                time.sleep(1)
            require(len(answers(room)) >= 3, "the woken turn's answer never reached the room")
            time.sleep(3)
            require(console.poll() is None, "the instance ended after the woken turn instead of listening again")
            control.touch()
            out = console.communicate(timeout=60)[0].decode(errors="replace")
            result = last_json(out)
            report["console_tail"] = console_log.read_text(encoding="utf-8", errors="replace")[-1500:]
            report["alive_after_ctrl_c"] = result.get("alive", [])
            require(result.get("ended"), f"Ctrl+C did not end the listening instance within 30 s: {json.dumps(result, indent=1)}")
            deadline = time.monotonic() + settle + 2
            while survivors(console_token) and time.monotonic() < deadline:
                time.sleep(0.1)
            left = survivors(console_token)
            require(not left, f"processes left after Ctrl+C: {left}")
            step("cancel: Ctrl+C while it listens ends it with nothing left", presses=result.get("presses"),
                 seconds=result.get("seconds"), exit=result.get("exit"))
            # The member's stream is free again: the host's own wait answers at once.
            after = last_json(mk("members", "--room-id", room))
            step("the service still answers after the cancel", members=len(after if isinstance(after, list) else after.get("items", [])))
        report["status"] = "passed"
    except (RuntimeError, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        report["error"] = str(error)
        print("FAIL ", error, flush=True)
    finally:
        try:
            call([mukade, "chat", "stop"], env, homes["work dir"], 60)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            report.setdefault("cleanup", []).append(str(error))
        for token, process in ((service_token, None), (console_token, None), (mock_token, mock)):
            if not token:
                continue
            if process is not None and process.poll() is None:
                kill(process, token)
            cleanup(token)
        args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        shutil.rmtree(root, ignore_errors=True)
    print(json.dumps({"status": report["status"]}))
    return 0 if report["status"] == "passed" else 1


if __name__ == "__main__":
    sys.exit(main())
