"""Linux descendant tracking for one sequential acceptance test process."""

import ctypes
import os
from pathlib import Path
import signal
import subprocess
import sys
import time
import uuid

MARKER = "SUITE_LIVE_COMMAND"


def supervise_orphans():
    """Adopt grandchildren on Linux even when they detach or clear their environment."""
    libc = ctypes.CDLL(None, use_errno=True)
    if libc.prctl(36, 1, 0, 0, 0) != 0:  # PR_SET_CHILD_SUBREAPER
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error))


def survivors(token):
    """The inherited marker follows descendants even after setsid or reparenting."""
    value = f"{MARKER}={token}".encode()
    # The leader has already been waited for. Any remaining direct children
    # were adopted by this runner. Reap exited descendants before looking for live ones.
    while True:
        try:
            if os.waitpid(-1, os.WNOHANG)[0] == 0:
                break
        except ChildProcessError:
            return []
    pid = os.getpid()
    found = set()
    for proc in Path("/proc").glob("[0-9]*"):
        try:
            # /proc/PID/task/TID/children depends on the kernel build. stat always
            # carries PPid after the process name (which itself can contain spaces).
            stat = (proc / "stat").read_text()
            parent = int(stat[stat.rfind(")") + 1 :].split()[1])
            if parent == pid or value in (proc / "environ").read_bytes().split(b"\0"):
                found.add(int(proc.name))
        except (FileNotFoundError, PermissionError, ProcessLookupError):
            pass
    return sorted(found)


def cleanup(token):
    deadline = time.monotonic() + 5
    while remaining := survivors(token):
        for pid in remaining:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        if time.monotonic() > deadline:
            raise RuntimeError(f"Could not retire descendants: {remaining}")
        time.sleep(0.05)


def main(argv):
    """Run a complete GUI test under the same descendant checks as a harness."""
    if not argv:
        raise SystemExit("Pass the test command and its arguments.")
    supervise_orphans()
    token = uuid.uuid4().hex
    p = subprocess.Popen(argv, env={**os.environ, MARKER: token}, start_new_session=True)
    try:
        code = p.wait(timeout=180)
        deadline = time.monotonic() + 5
        while (remaining := survivors(token)) and time.monotonic() < deadline:
            time.sleep(0.05)
        if remaining:
            raise RuntimeError(f"Test left living descendants: {remaining}")
        return code
    finally:
        if p.poll() is None:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait(timeout=5)
        cleanup(token)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
