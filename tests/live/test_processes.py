"""Exercise the runner with an actual detached, unmarked child, on Linux and on Windows."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest


def alive(pid):
    if os.name != "nt":
        return Path("/proc", str(pid)).exists()
    listed = subprocess.run(["tasklist", "/fi", f"PID eq {pid}", "/nh", "/fo", "csv"], capture_output=True, text=True)
    return f'"{pid}"' in listed.stdout


class DescendantCleanup(unittest.TestCase):
    def test_detached_child_fails_the_test_and_is_reaped(self):
        with tempfile.TemporaryDirectory() as tmp:
            pidfile = Path(tmp) / "child"
            if os.name == "nt":
                # A console of its own and an almost empty environment: the child leaves its parent's console and marker.
                spawn = (
                    "subprocess.Popen(['ping', '-n', '60', '127.0.0.1'], env={'SYSTEMROOT': os.environ['SYSTEMROOT']},"
                    " creationflags=subprocess.CREATE_NEW_CONSOLE)"
                )
            else:
                spawn = "subprocess.Popen(['/bin/sleep', '60'], env={}, start_new_session=True)"
            parent = (
                "import os, subprocess, sys\n"
                "from pathlib import Path\n"
                f"child = {spawn}\n"
                "Path(sys.argv[1]).write_text(str(child.pid))\n"
            )
            result = subprocess.run(
                [
                    sys.executable,
                    Path(__file__).with_name("processes.py"),
                    sys.executable,
                    "-c",
                    parent,
                    pidfile,
                ],
                text=True,
                capture_output=True,
                timeout=16,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("living descendants", result.stderr)
            time.sleep(0.5)
            self.assertFalse(alive(int(pidfile.read_text())))

    def test_clean_command_passes(self):
        result = subprocess.run(
            [sys.executable, Path(__file__).with_name("processes.py"), sys.executable, "-c", "print('ok')"],
            text=True,
            capture_output=True,
            timeout=16,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
