"""Descendant tracking for one sequential acceptance test process, on Linux and on Windows.

Linux: the runner becomes the subreaper and follows an inherited environment marker through /proc.
Windows: every command starts suspended inside a Job Object of its own, so each descendant belongs to that job
from its first instruction, whether it detaches, opens a console of its own or clears its environment. Survivors
are the job's live processes; nothing outside the job is ever signalled.
"""

import ctypes
import os
from pathlib import Path
import signal
import subprocess
import sys
import time
import uuid

MARKER = "SUITE_LIVE_COMMAND"
WINDOWS = os.name == "nt"

if WINDOWS:
    from ctypes import wintypes

    _kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    _ntdll = ctypes.WinDLL("ntdll")
    _kernel32.CreateJobObjectW.restype = wintypes.HANDLE
    _kernel32.CreateJobObjectW.argtypes = (wintypes.LPVOID, wintypes.LPCWSTR)
    _kernel32.SetInformationJobObject.argtypes = (wintypes.HANDLE, ctypes.c_int, wintypes.LPVOID, wintypes.DWORD)
    _kernel32.QueryInformationJobObject.argtypes = (
        wintypes.HANDLE,
        ctypes.c_int,
        wintypes.LPVOID,
        wintypes.DWORD,
        wintypes.LPVOID,
    )
    _kernel32.AssignProcessToJobObject.argtypes = (wintypes.HANDLE, wintypes.HANDLE)
    _kernel32.TerminateJobObject.argtypes = (wintypes.HANDLE, wintypes.UINT)
    _kernel32.CloseHandle.argtypes = (wintypes.HANDLE,)
    _ntdll.NtResumeProcess.argtypes = (wintypes.HANDLE,)

    class _Basic(ctypes.Structure):
        _fields_ = [
            ("PerProcessUserTimeLimit", ctypes.c_int64),
            ("PerJobUserTimeLimit", ctypes.c_int64),
            ("LimitFlags", wintypes.DWORD),
            ("MinimumWorkingSetSize", ctypes.c_size_t),
            ("MaximumWorkingSetSize", ctypes.c_size_t),
            ("ActiveProcessLimit", wintypes.DWORD),
            ("Affinity", ctypes.c_size_t),
            ("PriorityClass", wintypes.DWORD),
            ("SchedulingClass", wintypes.DWORD),
        ]

    class _Io(ctypes.Structure):
        _fields_ = [
            (name, ctypes.c_uint64)
            for name in (
                "ReadOperationCount",
                "WriteOperationCount",
                "OtherOperationCount",
                "ReadTransferCount",
                "WriteTransferCount",
                "OtherTransferCount",
            )
        ]

    class _Extended(ctypes.Structure):
        _fields_ = [
            ("BasicLimitInformation", _Basic),
            ("IoInfo", _Io),
            ("ProcessMemoryLimit", ctypes.c_size_t),
            ("JobMemoryLimit", ctypes.c_size_t),
            ("PeakProcessMemoryUsed", ctypes.c_size_t),
            ("PeakJobMemoryUsed", ctypes.c_size_t),
        ]

    class _List(ctypes.Structure):
        _fields_ = [("Assigned", wintypes.DWORD), ("Listed", wintypes.DWORD), ("Ids", ctypes.c_size_t * 4096)]

    _KILL_ON_JOB_CLOSE = 0x2000
    _CREATE_SUSPENDED = 0x4
    _CREATE_NEW_PROCESS_GROUP = 0x200
    _JOBS = {}

    def _check(ok, what):
        if not ok:
            raise ctypes.WinError(ctypes.get_last_error(), what)

    def _job():
        job = _kernel32.CreateJobObjectW(None, None)
        _check(job, "CreateJobObjectW")
        info = _Extended()
        # A runner that dies still takes its commands with it: its handle closes and the job is ended.
        info.BasicLimitInformation.LimitFlags = _KILL_ON_JOB_CLOSE
        _check(
            _kernel32.SetInformationJobObject(job, 9, ctypes.byref(info), ctypes.sizeof(info)),
            "SetInformationJobObject",
        )
        return job


def supervise_orphans():
    """Adopt grandchildren on Linux even when they detach or clear their environment. Windows uses jobs instead."""
    if WINDOWS:
        return
    libc = ctypes.CDLL(None, use_errno=True)
    if libc.prctl(36, 1, 0, 0, 0) != 0:  # PR_SET_CHILD_SUBREAPER
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error))


def popen(argv, token, env, **kwargs):
    """Start `argv` marked with `token`: in a new session (Linux), or suspended in a job of its own (Windows)."""
    env = {**env, MARKER: token}
    if not WINDOWS:
        return subprocess.Popen(argv, env=env, start_new_session=True, **kwargs)
    job = _job()
    flags = kwargs.pop("creationflags", 0) | _CREATE_SUSPENDED | _CREATE_NEW_PROCESS_GROUP
    try:
        p = subprocess.Popen(argv, env=env, creationflags=flags, **kwargs)
    except BaseException:
        _kernel32.CloseHandle(job)
        raise
    _JOBS[token] = job
    try:
        _check(_kernel32.AssignProcessToJobObject(job, int(p._handle)), "AssignProcessToJobObject")
    finally:
        # Resumed only once it is in the job, so no child can be created outside it.
        _ntdll.NtResumeProcess(int(p._handle))
    return p


def survivors(token):
    """The live descendants of the command started with `token`."""
    if WINDOWS:
        job = _JOBS.get(token)
        if not job:
            return []
        listing = _List()
        _check(
            _kernel32.QueryInformationJobObject(job, 3, ctypes.byref(listing), ctypes.sizeof(listing), None),
            "QueryInformationJobObject",
        )
        return sorted(listing.Ids[: listing.Listed])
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


def kill(p, token):
    """End a command and everything it started (a timeout, a failure), never anything outside it."""
    if WINDOWS:
        if job := _JOBS.get(token):
            _kernel32.TerminateJobObject(job, 1)
    else:
        os.killpg(p.pid, signal.SIGKILL)
    p.wait(timeout=5)


def cleanup(token):
    deadline = time.monotonic() + 5
    if WINDOWS:
        if token not in _JOBS:
            return
        try:
            while remaining := survivors(token):
                _kernel32.TerminateJobObject(_JOBS[token], 1)
                if time.monotonic() > deadline:
                    raise RuntimeError(f"Could not retire descendants: {remaining}")
                time.sleep(0.05)
        finally:
            _kernel32.CloseHandle(_JOBS.pop(token))
        return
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
    p = popen(argv, token, dict(os.environ))
    try:
        code = p.wait(timeout=float(os.environ.get("SUITE_LIVE_TIMEOUT", "180")))
        deadline = time.monotonic() + 5
        while (remaining := survivors(token)) and time.monotonic() < deadline:
            time.sleep(0.05)
        if remaining:
            raise RuntimeError(f"Test left living descendants: {remaining}")
        return code
    finally:
        if p.poll() is None:
            kill(p, token)
        cleanup(token)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
