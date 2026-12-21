"""Run the public factory installer against isolated real harnesses when available."""

import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from mukade.hermes_adapter import write_hermes_adapter
from mukade.release import build_release


@pytest.mark.parametrize(
    ("host", "binary", "setting"),
    [
        ("hermes", "hermes", "MUKADE_LIVE_HERMES"),
        ("deepseek", "dsh", "MUKADE_LIVE_DSH"),
    ],
)
def test_factory_install_cli(portable_project, tmp_path, host, binary, setting):
    if not os.environ.get(setting):
        pytest.skip(f"Set {setting} to an installed {binary}")
    exe = Path(os.environ[setting]).absolute()
    if host == "hermes":
        adapter = tmp_path / "hermes-adapter"
        skill = adapter / "skills/demo"
        skill.mkdir(parents=True)
        (skill / "SKILL.md").write_text(
            "---\nname: demo\ndescription: Report the current date.\n---\nRead the date."
        )
        write_hermes_adapter(adapter, {"slug": "demo", "name": "Demo", "version": "0.1.0"}, has_policy=False)
        (adapter / "INSTALL.md").write_text("Install with Mukade.")
    else:
        dist = build_release(portable_project / "sources.json", portable_project, tmp_path / "dist")
        adapter = dist / "adapters" / host
    home = tmp_path / "host"
    env = {
        **os.environ,
        "HOME": str(tmp_path),
        "XDG_CACHE_HOME": str(tmp_path / "cache"),
        "PATH": str(exe.parent) + os.pathsep + os.environ["PATH"],
        "HERMES_DISABLE_LAZY_INSTALLS": "1",
        "HERMES_HOME": str(home),
        "DSH_HOME": str(home),
    }
    install = [sys.executable, "-m", "mukade", "install", adapter, "--harness", host, "--home", home]
    for _ in range(2):
        result = subprocess.run(install, env=env, capture_output=True, text=True, timeout=120)
        assert result.returncode == 0, result.stderr + result.stdout
    if host == "hermes":
        listed = subprocess.check_output([exe, "plugins", "list", "--user", "--json"], env=env, timeout=45)
        assert any(p["name"] == "demo" and p["status"] == "enabled" for p in json.loads(listed))
    else:
        config = subprocess.check_output([exe, "--profile", "tui", "--dump-config"], env=env, timeout=45)
        assert b"mukade-mukade" in config
