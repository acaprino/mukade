"""Install a built host adapter into a harness home, with the host's own command.

Each recipe is the adapter's own `INSTALL.md` made executable: the host's
command run with the home the caller names, or the host's config file edited
the way that document says. Nothing is invented here, and no recipe decides
*whether* to install: the caller already did.
"""
from __future__ import annotations

import json
import os
import subprocess
import tempfile
from pathlib import Path
from typing import Any

from .adapters import MARKETPLACE_FILES
from .argv_template import is_batch_program
from .core import SLUG_PATTERN
from .mcp_client import resolve_program

HARNESSES = ("claude-code", "codex", "opencode", "pi", "antigravity", "deepseek", "hermes")

# The variables that point each host at a home. agy has none of its own: it reads its user home from
# USERPROFILE on Windows and HOME elsewhere (live run of agy 1.5.19, 2026-11-28).
_HOME_ENV = {"hermes": ("HERMES_HOME",), "deepseek": ("DSH_HOME",), "claude-code": ("CLAUDE_CONFIG_DIR",), "codex": ("CODEX_HOME",), "pi": ("PI_CODING_AGENT_DIR",),
             "antigravity": ("USERPROFILE", "HOME")}


def _marketplace_names(adapter: Path, harness: str) -> tuple[str, str]:
    """(marketplace name, plugin name) from the adapter's own manifest."""
    path = adapter / MARKETPLACE_FILES[harness]
    document = json.loads(path.read_text(encoding="utf-8"))
    plugins = document.get("plugins") or []
    plugin = plugins[0].get("name") if plugins and isinstance(plugins[0], dict) else None
    market = document.get("name")
    if (not isinstance(market, str) or not SLUG_PATTERN.fullmatch(market)
            or not isinstance(plugin, str) or not SLUG_PATTERN.fullmatch(plugin)):
        raise ValueError(f"{path} does not name a valid kebab-case marketplace and plugin")
    return market, plugin


def _run_host(command: list[str], harness: str, home: Path, tolerate_existing: bool = False) -> str | None:
    env = os.environ.copy()
    for name in _HOME_ENV[harness]:
        env[name] = str(home)
    program = resolve_program(command[0])
    if program is None:
        raise ValueError(f"{command[0]} is not on PATH; install the {harness} CLI or run the adapter's INSTALL.md yourself")
    argv = [program, *command[1:]]
    # Windows resolves npm launchers to .cmd and reparses their arguments in cmd.exe.
    if is_batch_program(program) and any(set('&|<>^()%!"\r\n').intersection(arg) for arg in argv):
        raise ValueError(f"Unsafe characters for the {harness} batch launcher")
    result = subprocess.run(
        argv, env=env, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=300,
    )
    if result.returncode:
        detail = (result.stderr or result.stdout).strip()
        # Re-running an install must not fail on its own earlier work ("design for
        # the second time"): a marketplace that is already registered is kept.
        if tolerate_existing and "already" in detail.lower():
            return f"already present, kept: {' '.join(command)}"
        raise ValueError(f"{' '.join(command)} failed: {detail}")
    return None


def _opencode_config(home: Path) -> Path:
    """An existing config wins; a fresh home gets the user-level path the
    adapter's INSTALL.md names (`.config/opencode/opencode.json`): a bare
    `opencode.json` is the project-config form and OpenCode may never read it
    in a home directory."""
    named = home / "opencode.json"
    nested = home / ".config" / "opencode" / "opencode.json"
    if named.is_file():
        return named
    return nested


def _install_hermes(adapter: Path, home: Path) -> list[str]:
    """Hermes clones Git URLs. Keep the exact local source available for its provenance."""
    cache = home / ".mukade-sources"
    cache.mkdir(exist_ok=True)
    if cache.resolve().is_relative_to(adapter):
        raise ValueError("The Hermes home must be outside the adapter being installed")
    with tempfile.TemporaryDirectory(dir=cache) as tmp:
        repo = Path(tmp) / "source.git"
        def git(*args: str) -> str:
            result = subprocess.run(
                ["git", *args], cwd=adapter, capture_output=True, text=True,
                encoding="utf-8", errors="replace", timeout=90,
            )
            if result.returncode:
                raise ValueError(f"Could not prepare Hermes source: {result.stderr.strip()}")
            return result.stdout.strip()
        git("init", "--bare", str(repo))
        args = ("--git-dir", str(repo), "--work-tree", str(adapter), "-c", "core.autocrlf=false")
        git(*args, "add", "--all", "--force", ".")
        tree = git(*args, "write-tree")
        source = cache / (tree + ".git")
        if not source.exists():
            git(*args, "-c", "user.name=Mukade", "-c", "user.email=mukade@localhost",
                "-c", "commit.gpgsign=false", "commit", "-m", "Built adapter")
            try:
                repo.rename(source)
            except OSError:
                if not source.is_dir():
                    raise
        installed = home / "plugins"
        metadata = installed / ".install-metadata.json"
        if metadata.is_file():
            revision = git("--git-dir", str(source), "rev-parse", "HEAD")
            for name, info in json.loads(metadata.read_text(encoding="utf-8")).items():
                if (Path(name).name == name and isinstance(info, dict) and info.get("source") == source.as_uri()
                        and info.get("revision") == revision and (installed / name / "plugin.yaml").is_file()):
                    return [f"Already installed {adapter} into {home}"]
    _run_host(["hermes", "plugins", "install", source.as_uri(), "--enable", "--yes-deps"], "hermes", home)
    return [f"Installed {adapter} into {home}"]


def install_adapter(adapter_dir: Path, harness: str, home: Path) -> list[str]:
    """Install one built adapter into one harness home. Returns what was done."""
    adapter = adapter_dir.resolve()
    if harness not in HARNESSES:
        raise ValueError(f"harness must be one of {', '.join(HARNESSES)}")
    if not (adapter / "INSTALL.md").is_file():
        raise ValueError(f"{adapter} is not a built adapter (no INSTALL.md); build the release first")
    home = home.resolve()
    home.mkdir(parents=True, exist_ok=True)
    done: list[str] = []

    if harness == "claude-code":
        market, plugin = _marketplace_names(adapter, harness)
        kept = _run_host(["claude", "plugin", "marketplace", "add", str(adapter)], harness, home,
                         tolerate_existing=True)
        done.append(kept or f"claude plugin marketplace add {adapter} (CLAUDE_CONFIG_DIR={home})")
        _run_host(["claude", "plugin", "install", f"{plugin}@{market}"], harness, home)
        done.append(f"claude plugin install {plugin}@{market}")
        return done

    if harness == "codex":
        market, plugin = _marketplace_names(adapter, harness)
        kept = _run_host(["codex", "plugin", "marketplace", "add", str(adapter)], harness, home,
                         tolerate_existing=True)
        done.append(kept or f"codex plugin marketplace add {adapter} (CODEX_HOME={home})")
        _run_host(["codex", "plugin", "add", f"{plugin}@{market}"], harness, home)
        done.append(f"codex plugin add {plugin}@{market}")
        return done

    if harness == "hermes":
        return _install_hermes(adapter, home)

    if harness == "deepseek":
        _run_host(["dsh", "plugin", "--profile", "tui", "add", f"file:{adapter}"], harness, home)
        return [f"Installed {adapter} into the tui profile under {home}"]

    if harness == "pi":
        _run_host(["pi", "install", str(adapter)], harness, home)
        done.append(f"pi install {adapter} (PI_CODING_AGENT_DIR={home})")
        return done

    if harness == "antigravity":
        # agy replaces an earlier install of the same plugin, so a second run needs no tolerance.
        _run_host(["agy", "plugin", "install", str(adapter)], harness, home)
        name = json.loads((adapter / "plugin.json").read_text(encoding="utf-8")).get("name", adapter.name)
        if not isinstance(name, str) or not SLUG_PATTERN.fullmatch(name):
            raise ValueError(f"{adapter / 'plugin.json'} does not declare a valid kebab-case plugin name")
        if not (home / ".gemini" / "config" / "plugins" / name / "plugin.json").is_file():
            raise ValueError(f"agy reported an install, but {home} has no .gemini/config/plugins/{name}: for "
                             "antigravity --home is the user home that holds .gemini, not the .gemini folder")
        done.append(f"agy plugin install {adapter} (USERPROFILE and HOME={home})")
        return done

    # opencode: its INSTALL.md is a config edit, not a command.
    config_path = _opencode_config(home)
    document: dict[str, Any] = {}
    if config_path.is_file():
        document = json.loads(config_path.read_text(encoding="utf-8"))
        if not isinstance(document, dict):
            raise ValueError(f"{config_path} is not a JSON object; not touching it")
    plugins = document.get("plugins")
    if plugins is None:
        plugins = []
    if not isinstance(plugins, list):
        raise ValueError(f"{config_path} has a non-list `plugins`; not touching it")
    url = adapter.as_uri()
    if url not in plugins:
        plugins.append(url)
    document["plugins"] = plugins
    config_path.parent.mkdir(parents=True, exist_ok=True)
    config_path.write_text(json.dumps(document, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    done.append(f"added {url} to plugins in {config_path}")
    return done
