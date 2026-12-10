"""Linux live acceptance test for the suite. Run with --help for checkout and binary inputs."""

import argparse
from datetime import date
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
import uuid

HERE = Path(__file__).resolve().parent
HARNESS = {h["id"]: h for h in json.loads((HERE / "harnesses.json").read_text())["harnesses"]}
HARNESS["antigravity"] = {"id": "antigravity", "display": "Antigravity CLI", "bin": "agy"}
MARKER = "SUITE_LIVE_COMMAND"


def survivors(token):
    """The inherited marker follows descendants even after setsid or reparenting."""
    value = f"{MARKER}={token}".encode()
    found = []
    for proc in Path("/proc").glob("[0-9]*"):
        try:
            if value in (proc / "environ").read_bytes().split(b"\0"):
                found.append(int(proc.name))
        except (FileNotFoundError, PermissionError, ProcessLookupError):
            pass
    return found


def run(argv, env, cwd, timeout=90, stdin=None):
    token = uuid.uuid4().hex
    with tempfile.TemporaryFile() as output:
        p = subprocess.Popen(
            [str(a) for a in argv],
            cwd=cwd,
            env={**env, MARKER: token},
            stdin=subprocess.PIPE,
            stdout=output,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        try:
            p.communicate(stdin, timeout=timeout)
            deadline = time.monotonic() + 5
            while (remaining := survivors(token)) and time.monotonic() < deadline:
                time.sleep(0.05)
            output.seek(0)
            result = output.read().decode(errors="replace")
            if remaining:
                raise RuntimeError(
                    f"{Path(argv[0]).name} left live processes {[(pid, Path(f'/proc/{pid}/comm').read_text().strip()) for pid in remaining]}"
                )
            if p.returncode:
                raise RuntimeError(f"{Path(argv[0]).name} exited {p.returncode}: {result[-1200:]}")
            return result
        finally:
            # Never signal a process solely because its executable has a familiar name.
            if p.poll() is None:
                os.killpg(p.pid, signal.SIGKILL)
                p.wait(timeout=5)
            for pid in survivors(token):
                try:
                    os.kill(pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass


def environment(root):
    env = {
        k: v
        for k, v in os.environ.items()
        if k.lower()
        in {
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


def install(h, root, env, latest):
    prefix = root / "install"
    if h["id"] == "antigravity":
        arch = {"x86_64": "amd64", "aarch64": "arm64"}[os.uname().machine]
        origin = "https://antigravity-cli-auto-updater-974169037036.us-central1.run.app"
        with urllib.request.urlopen(f"{origin}/manifests/linux_{arch}.json", timeout=30) as f:
            manifest = json.load(f)
        archive = root / "download"
        if not manifest["url"].startswith("https://"):
            raise ValueError("Invalid download URL")
        with urllib.request.urlopen(manifest["url"], timeout=90) as f, archive.open("wb") as dest:
            shutil.copyfileobj(f, dest)
        with archive.open("rb") as f:
            if hashlib.file_digest(f, "sha512").hexdigest().lower() != manifest["sha512"].lower():
                raise ValueError("Antigravity checksum mismatch")
        exe = root / "agy"
        if tarfile.is_tarfile(archive):
            with tarfile.open(archive) as tar:
                (member,) = [m for m in tar if m.isfile() and Path(m.name).name in ("agy", "antigravity")]
                with tar.extractfile(member) as src, exe.open("wb") as out:
                    shutil.copyfileobj(src, out)
        else:
            archive.rename(exe)
        exe.chmod(0o700)
        return exe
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
        return prefix / ".venv/bin/hermes"
    packages = [spec["package"] + "@" + ("latest" if latest else spec["version"])]
    if h["id"] == "deepseek_harness":
        packages.append("pnpm@10.34.9")
    run(
        [
            "npm",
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
    return prefix / "node_modules/.bin" / h["bin"]


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def lifecycle(h, exe, market, root, env, steps):
    plugin = market / "plugins/sigrid"
    h_id = h["id"]

    def cli(*args):
        return run([exe, *args], env, root)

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
        cli("plugins", "install", market.as_uri() + "#plugins/sigrid", "--enable", "--yes-deps")

        def present():
            return any(
                p["name"] == "sigrid" and p["status"] == "enabled"
                for p in json.loads(cli("plugins", "list", "--json"))
            )

        remove = lambda: cli("plugins", "remove", "sigrid")
    elif h_id == "antigravity":
        cli("plugin", "validate", plugin)
        cli("plugin", "install", plugin)
        present = lambda: "sigrid" in cli("plugin", "list", "--json").lower()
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
    import selectors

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
        p = subprocess.Popen(
            [exe, *args],
            cwd=root,
            env={**env, MARKER: token},
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=errors,
            start_new_session=True,
        )
        try:
            p.stdin.write(req)
            p.stdin.flush()
            acknowledged = False
            received = bytearray()
            with selectors.DefaultSelector() as selector:
                selector.register(p.stdout, selectors.EVENT_READ)
                deadline = time.monotonic() + 35
                while time.monotonic() < deadline and selector.select(max(0, deadline - time.monotonic())):
                    block = os.read(p.stdout.fileno(), 65536)
                    if not block:
                        break
                    received.extend(block)
                    lines = received.split(b"\n")
                    received = bytearray(lines.pop())
                    if any(
                        line.startswith(b"{")
                        and (msg := json.loads(line)).get("id") == 9
                        and "protocolVersion" in msg.get("result", {})
                        for line in lines
                    ):
                        acknowledged = True
                        break
                else:
                    raise RuntimeError("Host did not acknowledge protocol initialization")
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
                os.killpg(p.pid, signal.SIGKILL)
                p.wait(timeout=5)
            for child in survivors(token):
                try:
                    os.kill(child, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            p.stdout.close()
            p.stdin.close()


def interrupted_session(h, exe, env, root):
    """Start an interactive host on a terminal. Interrupt its leader and check its descendants."""
    import fcntl
    import pty
    import select
    import struct
    import termios

    token = uuid.uuid4().hex
    args = {"opencode": ["--standalone"], "deepseek_harness": ["--profile", "tui"], "hermes": ["chat"]}.get(
        h["id"], []
    )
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
        for child in survivors(token):
            try:
                os.kill(child, signal.SIGKILL)
            except ProcessLookupError:
                pass
        os.close(tty)


def sync_muro(h, exe, ctl, plugin, env, root):
    """Apply a real Sync plan, prove convergence and let Sync remove its own artifact."""
    data = root / "registry"
    payload = root / "request.json"

    def request(action, **params):
        payload.write_text(json.dumps(params))
        return json.loads(run([ctl, "--data", data, "request", action, "--input", payload], env, root, 180))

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
    apply("remove")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sigrid", required=True, type=Path, help="Sigrid source checkout")
    parser.add_argument("--vago", required=True, type=lambda s: Path(s).resolve())
    parser.add_argument("--mukade", required=True, type=lambda s: Path(s).resolve())
    parser.add_argument("--muroctl", required=True, type=lambda s: Path(s).resolve())
    parser.add_argument("--update-docs", action="store_true", help="refresh the tracked compatibility record")
    parser.add_argument("--latest", action="store_true", help="install the current upstream release")
    parser.add_argument("--harness", choices=HARNESS, action="append")
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument(
        "--bin", action="append", default=[], metavar="ID=PATH", help="reuse a specific installation"
    )
    args = parser.parse_args()
    binaries = dict(x.split("=", 1) for x in args.bin)
    records = {}
    for hid in dict.fromkeys(args.harness or HARNESS):
        h = HARNESS[hid]
        record = {"steps": [], "status": "failed", "date": str(date.today())}
        records[hid] = record
        try:
            with tempfile.TemporaryDirectory(prefix="suite-live-") as tmp:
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
                    Path(binaries[hid]).absolute() if hid in binaries else install(h, root, env, args.latest)
                )
                record["steps"].append("reuse installation" if hid in binaries else "temporary installation")
                env["PATH"] = str(exe.parent) + os.pathsep + env["PATH"]
                version = run([exe, "--version"], env, root)
                found = re.search(r"(?<![\w.])v?(\d+\.\d+\.\d+(?:-[\w.-]+)?)", version)
                require(found, "Unrecognized --version output: " + version[:200])
                record["version"] = found.group(1)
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
                sync_muro(h, exe, args.muroctl, market / "plugins/sigrid", env, root)
                record["steps"].append("Muro Sync install, update, converge and remove")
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
        from support import atomic

        args.report.parent.mkdir(parents=True, exist_ok=True)
        atomic(args.report, json.dumps(records, indent=2) + "\n")
    if args.update_docs or args.latest:
        from support import update

        update(records, HARNESS, HERE.parents[1] / "docs/verification")
    return int(any(r["status"] != "passed" for r in records.values()))


if __name__ == "__main__":
    sys.exit(main())
