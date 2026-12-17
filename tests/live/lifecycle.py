"""Live acceptance test for the suite, on Linux and on Windows. Run with --help for checkout and binary inputs."""

import argparse
import contextlib
from datetime import date
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import uuid

import antigravity
from processes import MARKER, WINDOWS, cleanup, kill, popen, supervise_orphans, survivors
from support import atomic, update

HERE = Path(__file__).resolve().parent
HARNESS = {h["id"]: h for h in json.loads((HERE / "harnesses.json").read_text())["harnesses"]}
HARNESS["antigravity"] = {"id": "antigravity", "display": "Antigravity CLI", "bin": "agy"}


def run(argv, env, cwd, timeout=90, stdin=None):
    token = uuid.uuid4().hex
    with tempfile.TemporaryFile() as output:
        p = popen(
            [str(a) for a in argv],
            token,
            env,
            cwd=cwd,
            stdin=subprocess.PIPE,
            stdout=output,
            stderr=subprocess.STDOUT,
        )
        try:
            try:
                p.communicate(stdin, timeout=timeout)
            except subprocess.TimeoutExpired:
                output.seek(0)
                said = output.read().decode(errors="replace")
                raise RuntimeError(f"{Path(argv[0]).name} {' '.join(map(str, argv[1:3]))} timed out after {timeout} s: {said[-1200:]}")
            deadline = time.monotonic() + 5
            while (remaining := survivors(token)) and time.monotonic() < deadline:
                time.sleep(0.05)
            output.seek(0)
            result = output.read().decode(errors="replace")
            if remaining:
                raise RuntimeError(f"{Path(argv[0]).name} left live processes {remaining}")
            if p.returncode:
                raise RuntimeError(f"{Path(argv[0]).name} exited {p.returncode}: {result[-1200:]}")
            return result
        finally:
            # Never signal a process solely because its executable has a familiar name.
            if p.poll() is None:
                kill(p, token)
            cleanup(token)


# What a Windows program needs to start at all; nothing here names the person's own folders.
WINDOWS_SYSTEM = {
    "systemroot",
    "systemdrive",
    "windir",
    "comspec",
    "pathext",
    "os",
    "processor_architecture",
    "processor_architew6432",
    "processor_identifier",
    "number_of_processors",
    "programfiles",
    "programfiles(x86)",
    "programw6432",
    "commonprogramfiles",
    "commonprogramfiles(x86)",
    "programdata",
    "allusersprofile",
    "public",
    "computername",
    "username",
    "userdomain",
}


def environment(root):
    env = {
        k: v
        for k, v in os.environ.items()
        if k.lower()
        in (WINDOWS_SYSTEM if WINDOWS else set())
        | {
            "path",
            "lang",
            "https_proxy",
            "http_proxy",
            "all_proxy",
            "no_proxy",
            "ssl_cert_file",
            "requests_ca_bundle",
            "node_extra_ca_certs",
            "curl_ca_bundle",
        }
    }
    for key, sub in {
        "HOME": "home",
        "USERPROFILE": "home",
        "TMPDIR": "tmp",
        "XDG_DATA_HOME": "data",
        "XDG_CACHE_HOME": "cache",
        "XDG_STATE_HOME": "state",
        "XDG_CONFIG_HOME": "config",
        "CLAUDE_CONFIG_DIR": "claude",
        "CODEX_HOME": "codex",
        "PI_CODING_AGENT_DIR": "pi",
        "HERMES_HOME": "hermes",
        "DSH_HOME": "dsh",
        "UV_CACHE_DIR": "uv-cache",
        "UV_PYTHON_INSTALL_DIR": "pythons",
        "npm_config_cache": "npm-cache",
    }.items():
        folder = root / sub
        folder.mkdir(exist_ok=True)
        env[key] = str(folder)
    if WINDOWS:
        # The person's profile is replaced folder by folder, and no folder of it stays on PATH: the harnesses the
        # person installed (npm's global folder, WinGet's links, ~/.local/bin) cannot answer for the temporary ones.
        for key, sub in {
            "APPDATA": "home/AppData/Roaming",
            "LOCALAPPDATA": "home/AppData/Local",
            "TEMP": "tmp",
            "TMP": "tmp",
            "HOMEDRIVE": None,
            "HOMEPATH": None,
        }.items():
            if sub:
                (root / sub).mkdir(parents=True, exist_ok=True)
                env[key] = str(root / sub)
            else:
                env.pop(key, None)
        profile = Path(os.environ["USERPROFILE"]).resolve()
        tools = [shutil.which(t) for t in ("node", "npm", "git", "uv", "python", "powershell")]
        kept = [
            p
            for p in os.environ.get("PATH", "").split(os.pathsep)
            if p and not Path(p).resolve().is_relative_to(profile)
        ]
        env.pop(next(k for k in env if k.lower() == "path"), None)
        env["PATH"] = os.pathsep.join(dict.fromkeys([*(str(Path(t).parent) for t in tools if t), *kept]))
    (Path(env["HERMES_HOME"]) / "config.yaml").write_text("updates:\n  check: false\n")
    env.update(
        CI="1",
        GIT_TERMINAL_PROMPT="0",
        DISABLE_AUTOUPDATER="1",
        PI_OFFLINE="1",
        DBUS_SESSION_BUS_ADDRESS="unix:path=" + str(root / "no-desktop-bus"),
        HERMES_DISABLE_LAZY_INSTALLS="1",
        AGY_CLI_DISABLE_AUTO_UPDATE="true",
        OPENCODE_DISABLE_AUTOUPDATE="1",
    )
    return env


def install(h, root, env, latest, record, pinned=None):
    prefix = root / "install"
    if h["id"] == "antigravity":
        if WINDOWS:
            return antigravity.install_windows(root, record.setdefault("archive", {}), None if latest else pinned)
        return antigravity.install(root, record.setdefault("archive", {}))
    spec = h["install"].copy()
    if latest and spec["kind"] == "uv-git":
        tags = run(["git", "ls-remote", "--tags", "--refs", spec["repository"]], env, root)
        candidates = [line.rsplit("refs/tags/", 1)[-1] for line in tags.splitlines()]
        versions = [tag for tag in candidates if re.fullmatch(spec["tag_pattern"], tag)]
        require(versions, "No Hermes release tag matched the supported version format")
        spec["tag"] = max(versions, key=lambda tag: tuple(map(int, tag.removeprefix("v").split("."))))
    if spec["kind"] == "uv-git":
        run(
            ["git", "clone", "-q", "--depth", "1", "--branch", spec["tag"], spec["repository"], prefix],
            env,
            root,
            240,
        )
        run(
            ["uv", "sync", "--project", prefix, "--frozen", "--no-dev", "--python", spec["python"]],
            env,
            root,
            600,
        )
        return prefix / (".venv/Scripts/hermes.exe" if WINDOWS else ".venv/bin/hermes")
    packages = [spec["package"] + "@" + ("latest" if latest else spec["version"])]
    if h["id"] == "deepseek_harness":
        packages.append("pnpm@10.34.9")
    run(
        [
            # Windows starts npm.cmd only when it is named in full.
            shutil.which("npm", path=env["PATH"]) or "npm",
            "install",
            "--prefix",
            prefix,
            "--no-audit",
            "--no-fund",
            *(["--ignore-scripts"] if spec["ignore_scripts"] else []),
            *packages,
        ],
        env,
        root,
        600,
    )
    if WINDOWS:
        # Mukade runs no .cmd launcher: where the package ships the harness's own executable, that is the one tested.
        native = sorted(
            (p for p in (prefix / "node_modules").rglob(h["bin"] + ".exe") if ".bin" not in p.parts),
            key=lambda p: len(p.parts),
        )
        if native:
            return native[0]
    return prefix / "node_modules/.bin" / (h["bin"] + (".cmd" if WINDOWS else ""))


@contextlib.contextmanager
def scratch(record):
    """A temporary folder, removed afterwards. Windows may hold a just-ended executable open for a moment (an
    antivirus scan), so the removal is tried again for 30 seconds; what still stays is recorded, not hidden."""
    folder = Path(tempfile.mkdtemp(prefix="suite-live-"))
    try:
        yield folder
    finally:
        for _ in range(30):
            shutil.rmtree(folder, ignore_errors=True)
            if not folder.exists():
                break
            time.sleep(1)
        else:
            record["leftover"] = str(folder)


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def lifecycle(h, exe, market, root, env, steps):
    plugin = market / "plugins/sigrid"
    h_id = h["id"]

    def cli(*args, timeout=90):
        return run([exe, *args], env, root, timeout)

    if h_id in ("claude_code", "codex"):
        cli("plugin", "marketplace", "add", str(market))
        cli("plugin", "install" if h_id == "claude_code" else "add", "sigrid@sigrid")
        listing = lambda: cli("plugin", "list", "--json")
        remove = lambda: cli("plugin", "uninstall" if h_id == "claude_code" else "remove", "sigrid@sigrid")

        def present():
            doc = json.loads(listing())
            records = doc if isinstance(doc, list) else doc["installed"]
            return any(
                row.get("pluginId", row.get("id")) == "sigrid@sigrid" and row.get("enabled", True)
                for row in records
            )
    elif h_id == "pi":
        cli("install", plugin)
        present = lambda: str(plugin) in cli("list")
        remove = lambda: cli("remove", plugin)
    elif h_id == "opencode":
        # Local plugin sources use the native JSON configuration. The add command accepts registry and Git specs.
        config = Path(env["XDG_CONFIG_HOME"]) / "opencode/opencode.json"
        config.parent.mkdir(parents=True, exist_ok=True)
        config.write_text(json.dumps({"plugins": [plugin.as_uri()]}))

        def present():
            sources = json.loads(cli("debug", "config", "--standalone"))
            return any(plugin.as_uri() in src.get("info", {}).get("plugins", []) for src in sources)

        remove = lambda: config.write_text(json.dumps({"plugins": []}))
    elif h_id == "hermes":
        # Hermes 1.0 builds an isolated runtime for a plugin from an unreviewed source on its first install.
        cli("plugins", "install", market.as_uri() + "#plugins/sigrid", "--enable", "--yes-deps", timeout=900)

        def present():
            return any(
                p["name"] == "sigrid" and p["status"] == "enabled"
                for p in json.loads(cli("plugins", "list", "--json"))
            )

        remove = lambda: cli("plugins", "remove", "sigrid")
    elif h_id == "antigravity":
        cli("plugin", "validate", plugin)
        cli("plugin", "install", plugin)
        def installed():
            return [row for row in json.loads(cli("plugin", "list", "--json") or "[]") if row["name"] == "sigrid"]

        (row,) = installed()
        require(row["enabled"] and "sigrid" in row["skills"], "Antigravity did not enable the Sigrid skill")
        present = lambda: bool(installed())
        remove = lambda: cli("plugin", "uninstall", "sigrid")
    else:
        cli("plugin", "--profile", "tui", "add", "file:" + str(plugin))
        present = lambda: "@acaprino/sigrid-plugin/deepseek" in cli("--profile", "tui", "--dump-config")
        remove = lambda: cli("plugin", "--profile", "tui", "remove", "@acaprino/sigrid-plugin")
    steps.append("install plugin")
    require(present(), "Fresh host did not report the installed Sigrid plugin")
    steps.append("reopen and read back")
    remove()
    require(not present(), "Sigrid is still active after removal")
    steps.append("remove and reopen")


def protocol_session(h, exe, env, root):
    """Wait for the real ACP/MCP initialization response, then close the client."""
    import queue
    import threading

    claude = h["id"] == "claude_code"
    args = ["mcp", "serve"] if claude else ["--profile", "acp"]
    params = (
        {
            "protocolVersion": "2025-03-26",
            "capabilities": {},
            "clientInfo": {"name": "suite-test", "version": "1"},
        }
        if claude
        else {"protocolVersion": 1, "clientCapabilities": {}}
    )
    req = json.dumps({"jsonrpc": "2.0", "id": 9, "method": "initialize", "params": params}).encode() + b"\n"
    token = uuid.uuid4().hex
    with tempfile.TemporaryFile() as errors:
        p = popen(
            [str(exe), *args],
            token,
            env,
            cwd=root,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=errors,
        )
        # A thread reads the stream: Windows can wait on no pipe with select.
        lines = queue.Queue()

        def read():
            for line in p.stdout:
                lines.put(line)
            lines.put(None)

        threading.Thread(target=read, daemon=True).start()
        try:
            p.stdin.write(req)
            p.stdin.flush()
            acknowledged = False
            deadline = time.monotonic() + 35
            while not acknowledged:
                try:
                    line = lines.get(timeout=max(0.01, deadline - time.monotonic()))
                except queue.Empty:
                    raise RuntimeError("Host did not acknowledge protocol initialization") from None
                if line is None:
                    break
                line = line.strip()
                acknowledged = (
                    line.startswith(b"{")
                    and (msg := json.loads(line)).get("id") == 9
                    and "protocolVersion" in msg.get("result", {})
                )
            require(acknowledged, "Host closed the protocol stream without initializing")
            require(p.poll() is None, "Protocol host exited before client disconnected")
            p.stdin.close()
            p.wait(timeout=12)
            require(p.returncode == 0, "Protocol host failed on client disconnect")
            end = time.monotonic() + 3
            while survivors(token) and time.monotonic() < end:
                time.sleep(0.05)
            require(not survivors(token), "Protocol host left processes after disconnect")
        finally:
            if p.poll() is None:
                kill(p, token)
            cleanup(token)
            p.stdout.close()
            p.stdin.close()


def interrupted_session(h, exe, env, root):
    """Start an interactive host on a terminal. Interrupt its leader and check its descendants."""
    args = {"opencode": ["--standalone"], "deepseek_harness": ["--profile", "tui"], "hermes": ["chat"]}.get(
        h["id"], []
    )
    if WINDOWS:
        return interrupted_console(exe, args, env, root)
    import fcntl
    import pty
    import select
    import struct
    import termios

    token = uuid.uuid4().hex
    pid, tty = pty.fork()
    if pid == 0:
        try:
            os.chdir(root)
            os.execve(exe, [str(exe), *args], {**env, MARKER: token, "TERM": "xterm-256color"})
        finally:
            os._exit(127)
    reaped = False
    try:
        fcntl.ioctl(tty, termios.TIOCSWINSZ, struct.pack("HHHH", 32, 110, 0, 0))
        first = time.monotonic()
        output = bytearray()
        drawn = False
        while time.monotonic() - first < 20:
            done, status = os.waitpid(pid, os.WNOHANG)
            if done:
                reaped = True
                raise RuntimeError(
                    f"Interactive host exited during startup ({status}): {bytes(output[-240:])!r}"
                )
            if select.select([tty], [], [], 0.1)[0]:
                try:
                    chunk = os.read(tty, 8192)
                    output.extend(chunk)
                    # These terminals query the cursor and device attributes before rendering.
                    if b"\x1b[6n" in chunk:
                        os.write(tty, b"\x1b[1;1R")
                    if b"\x1b[c" in chunk:
                        os.write(tty, b"\x1b[?1;2c")
                except OSError:
                    continue
            visible = re.sub(rb"\x1b\][^\x07]*(?:\x07|\x1b\\)|\x1b\[[0-?]*[ -/]*[@-~]", b"", output)
            if re.search(rb"[A-Za-z]{3}", visible) and time.monotonic() - first > 1:
                drawn = True
                break
        require(drawn, "Interactive host did not display readable text within 20 seconds")
        os.kill(pid, signal.SIGTERM)
        end = time.monotonic() + 8
        while time.monotonic() < end:
            if not reaped:
                reaped = bool(os.waitpid(pid, os.WNOHANG)[0])
            if reaped and not survivors(token):
                return
            time.sleep(0.05)
        raise RuntimeError("Interactive session left processes after cancellation")
    finally:
        if not reaped:
            os.killpg(pid, signal.SIGKILL)
            os.waitpid(pid, 0)
        cleanup(token)
        os.close(tty)


def interrupted_console(exe, args, env, root):
    """Windows: the host on a ConPTY until it draws text, then the console closed. Nothing of the job may survive."""
    token = uuid.uuid4().hex
    spec = json.dumps({"argv": [str(exe), *args], "cwd": str(root)})
    p = popen(
        [sys.executable, HERE / "conpty_session.py", spec],
        token,
        env,
        cwd=root,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    try:
        out = p.communicate(timeout=45)[0].decode(errors="replace")
        require(p.returncode == 0, "Interactive host did not display readable text within 20 seconds: " + out[-300:])
        end = time.monotonic() + 8
        while survivors(token) and time.monotonic() < end:
            time.sleep(0.05)
        require(not survivors(token), f"Interactive session left processes after the console closed: {survivors(token)}")
    finally:
        if p.poll() is None:
            kill(p, token)
        cleanup(token)


def sync_plugins(h, exe, ctl, plugin, env, root):
    """Apply a real Sync plan, prove convergence and let Sync remove its own artifact."""
    data = root / "registry"
    payload = root / "request.json"

    def request(action, **params):
        payload.write_text(json.dumps(params))
        return json.loads(run([ctl, "plugins", action, "--input", payload], {**env, "MUKADE_DATA_DIR": str(data)}, root, 180))

    def revision():
        return request("registry")["revision"]

    host = {"claude_code": "claude-code", "deepseek_harness": "deepseek"}.get(h["id"], h["id"])
    config = {
        "opencode": Path(env["XDG_CONFIG_HOME"]) / "opencode",
        "antigravity": Path(env["HOME"]) / ".gemini/config",
        "claude-code": env["CLAUDE_CONFIG_DIR"],
        "codex": env["CODEX_HOME"],
        "pi": env["PI_CODING_AGENT_DIR"],
        "hermes": env["HERMES_HOME"],
        "deepseek": env["DSH_HOME"],
    }[host]
    Path(config).mkdir(parents=True, exist_ok=True)
    request(
        "save_target",
        revision=revision(),
        target={
            "id": "test",
            "name": "Live",
            "harness": host,
            "root": str(config),
            "executable": str(exe),
            "enabled": True,
            "exclusive": True,
        },
    )
    version = json.loads((plugin / "package.json").read_text())["version"]
    entry = {
        "id": "sigrid",
        "name": "Sigrid",
        "source": str(plugin),
        "policy": "pinned",
        "pinned_version": version,
        "targets": ["test"],
        "distributions": [{"harness": host, "path": str(plugin), "version": version}],
    }
    request("save_plugin", revision=revision(), plugin=entry)

    def apply(kind):
        plan = request("plan")
        require(
            not plan["blockers"] and any(op["kind"] == kind for op in plan["operations"]),
            f"Expected {kind}, blockers={plan['blockers']}, operations={[op['kind'] for op in plan['operations']]}",
        )
        request(
            "apply",
            plan_id=plan["id"],
            confirm_removals=sum(op["kind"] == "remove" for op in plan["operations"]),
        )
        after = request("plan")
        require(not after["blockers"] and not after["operations"], "Sync failed to converge")

    apply("install")
    # Change the source only inside the temporary marketplace. The registry must
    # prepare a new artifact, replace the installed copy, then produce an empty plan.
    if host == "deepseek":
        manifest = Path(config) / "profiles/tui/package.json"
        profile = json.loads(manifest.read_text())
        profile["dsh"]["profile"]["bundles"].remove(json.loads((plugin / "package.json").read_text())["name"])
        profile["description"] = "User profile setting"
        manifest.write_text(json.dumps(profile))
    parts = version.split(".")
    parts[-1] = str(int(parts[-1]) + 1)
    upgraded = ".".join(parts)
    for name in ("package.json", "plugin.json", ".claude-plugin/plugin.json", "plugin.yaml"):
        path = plugin / name
        contents = json.loads(path.read_text())
        contents["version"] = upgraded
        path.write_text(json.dumps(contents, indent=2) + "\n")
    entry["distributions"][0]["version"] = upgraded
    entry["pinned_version"] = upgraded
    request("save_plugin", revision=revision(), plugin=entry)
    apply("update")
    if host == "deepseek":
        profile = json.loads(manifest.read_text())
        require(
            json.loads((plugin / "package.json").read_text())["name"]
            not in profile["dsh"]["profile"]["bundles"],
            "Sync re-enabled a disabled DeepSeek bundle",
        )
        require(
            profile.get("description") == "User profile setting",
            "Sync discarded an unrelated profile setting",
        )
    entry["targets"] = []
    request("save_plugin", revision=revision(), plugin=entry)
    request("set_removal_policy", revision=revision(), mode="remove")
    apply("remove")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sigrid", required=True, type=Path, help="Sigrid source checkout")
    parser.add_argument("--vago", required=True, type=lambda s: Path(s).resolve())
    parser.add_argument("--mukade", required=True, type=lambda s: Path(s).resolve())
    parser.add_argument("--update-docs", action="store_true", help="refresh the tracked compatibility record")
    parser.add_argument("--latest", action="store_true", help="install the current upstream release")
    parser.add_argument("--harness", choices=HARNESS, action="append")
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument(
        "--bin", action="append", default=[], metavar="ID=PATH", help="reuse a specific installation"
    )
    parser.add_argument(
        "--antigravity", metavar="VERSION", help="Windows: install this Antigravity version instead of Google's current one"
    )
    args = parser.parse_args()
    supervise_orphans()
    binaries = dict(x.split("=", 1) for x in args.bin)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    records = {}
    for hid in dict.fromkeys(args.harness or HARNESS):
        h = HARNESS[hid]
        record = {"steps": [], "status": "failed", "date": str(date.today())}
        records[hid] = record
        try:
            with scratch(record) as tmp:
                root = Path(tmp)
                env = environment(root)
                market = root / "market"
                for folder in ("plugins/sigrid", ".claude-plugin", ".agents/plugins"):
                    shutil.copytree(args.sigrid / folder, market / folder)
                for git in (
                    ["init", "-q"],
                    ["add", "."],
                    ["-c", "user.name=Suite", "-c", "user.email=suite@localhost", "commit", "-qm", "fixture"],
                ):
                    run(["git", *git], env, market)
                exe = (
                    Path(binaries[hid]).absolute()
                    if hid in binaries
                    else install(h, root, env, args.latest, record, args.antigravity)
                )
                record["steps"].append("reuse installation" if hid in binaries else "temporary installation")
                env["PATH"] = str(exe.parent) + os.pathsep + env["PATH"]
                version = run([exe, "--version"], env, root)
                found = re.search(r"(?<![\w.])v?(\d+\.\d+\.\d+(?:-[\w.-]+)?)", version)
                require(found, "Unrecognized --version output: " + version[:200])
                record["version"] = found.group(1)
                expected = record.get("archive", {}).get("version")
                require(not expected or expected == record["version"], "Executable version differs from cask")
                for name, argv, key in [
                    ("Vago", [args.vago, "list", hid, "--json"], "installations"),
                    ("Mukade", [args.mukade, "harnesses", hid, "--json"], "harnesses"),
                ]:
                    rows = json.loads(run(argv, env, root))[key]
                    require(
                        any(
                            r["harness"] == hid
                            and r.get("executable")
                            and Path(r["executable"]["path"]).samefile(exe)
                            for r in rows
                        ),
                        name + " did not find the installed binary",
                    )
                    record["steps"].append(name + " discovery")
                lifecycle(h, exe, market, root, env, record["steps"])
                sync_plugins(h, exe, args.mukade, market / "plugins/sigrid", env, root)
                record["steps"].append("Mukade Sync install, update, converge and remove")
                if hid in ("deepseek_harness", "claude_code"):
                    protocol_session(h, exe, env, market)
                    record["steps"].append("protocol startup, initialization, disconnect and descendant exit")
                else:
                    interrupted_session(h, exe, env, market)
                    record["steps"].append("interactive startup, cancellation and descendant exit")
                record["status"] = "passed"
        except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as error:
            record["error"] = str(error)
        print(hid, record.get("version", ""), record["status"], record.get("error", ""), flush=True)
        atomic(args.report, json.dumps(records, indent=2) + "\n")
        if args.update_docs or args.latest:
            update(
                {hid: record},
                HARNESS,
                HERE.parents[1] / "docs/verification",
                "Windows" if WINDOWS else "Linux",
            )
    return int(any(r["status"] != "passed" for r in records.values()))


if __name__ == "__main__":
    sys.exit(main())
