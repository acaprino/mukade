"""How the person ran the factory, for the commands its messages suggest: `muro`, the Python console
script, or the Mukade command line that started it and said so in MUKADE_FACTORY_CLI."""
from __future__ import annotations

import os

_NAMES = {"1": "mukade factory", "synthesis": "mukade-synthesis factory", "muro": "muro factory"}


def command() -> str:
    """The prefix of a factory command as the person types it: `muro project edit`, or `muro factory
    project edit` from Mukade's `muro.exe`, or `mukade factory project edit`."""
    return _NAMES.get(os.environ.get("MUKADE_FACTORY_CLI", ""), "muro")
