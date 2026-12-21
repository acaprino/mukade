#!/usr/bin/env python3
"""Mukade factory build script — entry point."""
from mukade.cli import main as _main
from mukade import (validate_plugin_identity, check_sources, parse_capability,
                    validate_capabilities_and_router, resolve_plan, build_release)


def main(argv: list[str] | None = None) -> int:
    import os
    from pathlib import Path
    if os.name == "nt" and Path(__file__).resolve().parent.parent.name == "resources":
        tools = Path(__file__).resolve().parent.parent / "tools"
        folders = [tools / "git/cmd", tools / "curl/bin"]
        if all(folder.is_dir() for folder in folders):
            os.environ["PATH"] = os.pathsep.join([*map(str, folders), os.environ.get("PATH", "")])
    return _main(argv)


if __name__ == "__main__":
    raise SystemExit(main())
