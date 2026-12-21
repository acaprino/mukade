"""Stand in for agy to exercise Mukade's real Antigravity hooks and chat service, without Google or a model.

Set MUKADE_AGY_EXE to Python in a temporary project and pass this script and the absolute path
of the test's mukade-chat executable after the launch command's --.
"""

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import uuid


def main(exe):
    name = "mukade-chat.exe" if os.name == "nt" else "mukade-chat"
    if not exe.is_absolute() or exe.name.lower() != name or not exe.is_file():
        raise ValueError("Expected the absolute path of the test's mukade-chat executable")
    room = os.environ["MUKADE_CHAT_ROOM_ID"]
    listen = int(os.environ["MUKADE_CHAT_LISTEN"])
    assert listen >= 0
    hooks = json.loads(Path(".agents/hooks.json").read_text(encoding="utf-8"))["mukade"]
    events = {"SessionStart": "session-start", "PreInvocation": "prompt", "Stop": "stop"}
    assert hooks.keys() == events.keys()
    for event, action in events.items():
        entry, = hooks[event]
        assert entry["type"] == "command"
        assert entry["command"] == f'"{exe.as_posix()}" chat hook antigravity {action}'
        assert entry["timeout"] >= (listen if event == "Stop" else 30)

    conversation = str(uuid.uuid4())

    def hook(event):
        # Execute only the known CLI and arguments, never the command string in hooks.json.
        payload = {"conversationId": conversation, "hookEventName": event,
                   "transcriptPath": str(Path.cwd() / "transcript_full.jsonl")}
        result = subprocess.run(
            [exe, "chat", "hook", "antigravity", events[event]],
            input=json.dumps(payload).encode(), stdout=subprocess.PIPE, check=True,
            timeout=listen + 15 if event == "Stop" else 30,
        )
        return json.loads(result.stdout) if result.stdout.strip() else None

    context = hook("SessionStart")["injectSteps"][0]["systemMessage"]["systemMessage"]
    assert f"\nroom_id: {room}\n" in context
    assert "LIVE-PING-from-the-host" in context
    if listen:
        assert "LIVE-START-PLAIN" in context and "LIVE-START-SELF" in context
        assert any("(to you)" in line and "LIVE-START-for-the-listener" in line for line in context.splitlines())
    handle = re.search(r"^member_handle: (\S+)$", context, re.MULTILINE).group(1)

    def answer(turn):
        hook("PreInvocation")
        result = subprocess.run(
            [exe, "chat", "send", "--room-id", room, "--member-handle", handle,
             "--text", f"@pm MOCK-ANSWER {turn}"],
            stdout=subprocess.DEVNULL, timeout=30,
        )
        assert result.returncode == 0, f"Could not send simulated answer {turn}"

    answer(1)
    wake = hook("Stop")
    if not listen:
        assert wake is None, "Unexpected wake-up with listening disabled"
        return
    assert wake and wake["decision"] == "continue", "No addressed wake-up"
    reason = wake["reason"]
    assert any("(to you)" in line and "LIVE-WAKE-for-the-listener" in line for line in reason.splitlines())
    assert "LIVE-PLAIN" in reason and "LIVE-SELF" in reason
    answer(2)
    hook("Stop")
    raise AssertionError("The second listener ended before Ctrl+C")


if __name__ == "__main__":
    try:
        main(Path(sys.argv[1]))
    except KeyboardInterrupt:
        sys.exit(130)
