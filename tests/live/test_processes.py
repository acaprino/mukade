"""Exercise the Linux runner with an actual detached, unmarked child."""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


class DescendantCleanup(unittest.TestCase):
    def test_detached_child_fails_the_test_and_is_reaped(self):
        with tempfile.TemporaryDirectory() as tmp:
            pidfile = Path(tmp) / "child"
            parent = (
                "import os, subprocess, sys\n"
                "from pathlib import Path\n"
                "child = subprocess.Popen(['/bin/sleep', '60'], env={}, start_new_session=True)\n"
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
            self.assertFalse(Path("/proc", pidfile.read_text()).exists())
