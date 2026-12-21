"""Windows: run a command on a pseudoconsole, as in a person's terminal, until a control file appears; then press
Ctrl+C there, again every `again` seconds (10) while it runs, and wait up to `grace` seconds for it to end. chat_member.py runs this inside the test's Job Object, so whatever the
command leaves behind is found afterwards.

Usage: python chat_console.py '{"argv": [...], "cwd": "...", "log": "...", "control": "...", "grace": 30}'
(needs pywinpty). Prints one JSON line: whether the command ended after Ctrl+C, and how long it took.
"""

import ctypes
import json
import os
from pathlib import Path
import subprocess
import sys
import time

from winpty import PTY, Backend


def tree(root):
    """The command's process and its descendants that still run: pid, name, parent, command line."""
    rows = subprocess.run(
        ["powershell", "-NoProfile", "-Command",
         "Get-CimInstance Win32_Process | ForEach-Object { '{0}|{1}|{2}|{3}' -f $_.ProcessId, $_.ParentProcessId, $_.Name, $_.CommandLine }"],
        capture_output=True, text=True, timeout=60,
    ).stdout.splitlines()
    procs = [r.split("|", 3) for r in rows if r.count("|") >= 3]
    found, frontier = [], {str(root)}
    while frontier:
        level = [p for p in procs if p[1] in frontier or (p[0] in frontier and p[0] == str(root))]
        frontier = {p[0] for p in level if p not in found and p[0] != p[1]}
        found += [p for p in level if p not in found]
    return [f"{pid} {name} parent={parent} {cmd[:160]}" for pid, parent, name, cmd in found]


def main(spec):
    argv = spec["argv"]
    # A process started in a new process group (as a test runner starts its children) ignores Ctrl+C, and its
    # children inherit that: the command would never get the Ctrl+C a person presses. Turn it back on first.
    ctypes.windll.kernel32.SetConsoleCtrlHandler(None, False)
    env = {**os.environ, "TERM": "xterm-256color"}
    pty = PTY(120, 40, backend=Backend.ConPTY)
    pty.spawn(argv[0], " " + subprocess.list2cmdline(argv[1:]), spec["cwd"], "\0".join(f"{k}={v}" for k, v in env.items()) + "\0")
    control, log = Path(spec["control"]), Path(spec["log"])
    pressed, presses = None, []
    with log.open("a", encoding="utf-8", errors="replace") as out:
        while pty.isalive():
            chunk = pty.read(blocking=False)
            if chunk:
                out.write(chunk)
                out.flush()
                # Terminals ask for the cursor and the device attributes before they draw.
                if "\x1b[6n" in chunk:
                    pty.write("\x1b[1;1R")
                if "\x1b[c" in chunk:
                    pty.write("\x1b[?1;2c")
            # Ctrl+C, and again every `again` seconds while the command runs, as a person presses it again.
            if control.exists() and (pressed is None or time.monotonic() - presses[-1] > spec.get("again", 10)):
                pty.write("\x03")
                now = time.monotonic()
                pressed = pressed or now
                presses.append(now)
            if pressed is not None and time.monotonic() - pressed > spec.get("grace", 30):
                break
            time.sleep(0.05)
    ended = not pty.isalive()
    alive = [] if ended else tree(pty.pid)
    print(json.dumps({
        "alive": alive,
        "pressed": pressed is not None,
        "presses": len(presses),
        "ended": ended,
        "seconds": None if pressed is None else round(time.monotonic() - pressed, 2),
        "exit": pty.get_exitstatus() if ended else None,
    }), flush=True)
    del pty
    return 0 if ended else 1


if __name__ == "__main__":
    sys.exit(main(json.loads(sys.argv[1])))
