"""Windows: start a host on a pseudoconsole, wait until it draws text, then close the console as a person closes
the terminal. lifecycle.py runs this inside the test's Job Object and then requires that nothing of it survives.

Usage: python conpty_session.py '{"argv": [...], "cwd": "..."}'  (needs pywinpty)
"""

import json
import os
import re
import subprocess
import sys
import time

from winpty import PTY, Backend


def main(spec):
    argv = spec["argv"]
    if argv[0].lower().endswith((".cmd", ".bat")):
        # A batch file runs in cmd.exe, as a person's terminal would start it.
        app, cmdline = os.environ["COMSPEC"], ' /d /s /c "' + subprocess.list2cmdline(argv) + '"'
    else:
        app, cmdline = argv[0], " " + subprocess.list2cmdline(argv[1:])
    env = {**os.environ, "TERM": "xterm-256color"}
    pty = PTY(110, 32, backend=Backend.ConPTY)
    pty.spawn(app, cmdline, spec["cwd"], "\0".join(f"{k}={v}" for k, v in env.items()) + "\0")
    output, visible, drawn = "", "", False
    first = time.monotonic()
    while time.monotonic() - first < 20:
        chunk = pty.read(blocking=False)
        if chunk:
            output += chunk
            # These terminals query the cursor and device attributes before rendering.
            if "\x1b[6n" in chunk:
                pty.write("\x1b[1;1R")
            if "\x1b[c" in chunk:
                pty.write("\x1b[?1;2c")
        elif not pty.isalive():
            break
        visible = re.sub(r"\x1b\][^\x07]*(?:\x07|\x1b\\)|\x1b\[[0-?]*[ -/]*[@-~]", "", output)
        if re.search(r"[A-Za-z]{3}", visible) and time.monotonic() - first > 1:
            drawn = True
            break
        time.sleep(0.05)
    alive = pty.isalive()
    print(json.dumps({"drawn": drawn, "alive": alive, "pid": pty.pid, "tail": visible[-240:]}), flush=True)
    # Dropping the object closes the pseudoconsole: its processes get CTRL_CLOSE_EVENT, as when a window is closed.
    del pty
    return 0 if drawn and alive else 1


if __name__ == "__main__":
    sys.exit(main(json.loads(sys.argv[1])))
