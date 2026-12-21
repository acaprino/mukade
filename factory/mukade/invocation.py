"""Command prefix to show in help and error messages."""
from __future__ import annotations

import os
from pathlib import Path
import sys

_NAMES = {"1": "mukade factory", "synthesis": "mukade-synthesis factory",
          "plugin-cli": "mukade-plugin-cli factory", "muro": "muro factory"}


def command() -> str:
    invoked = Path(sys.argv[0]).stem if sys.argv else ""
    if __package__ == "muro" or invoked in ("muro", "muro_build"):
        return "muro"
    default = invoked if invoked == "mukade-factory" else "mukade factory"
    return _NAMES.get(os.environ.get("MUKADE_FACTORY_CLI", ""), default)
