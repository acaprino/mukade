"""Package the factory's execution code for a standalone plugin."""
from __future__ import annotations

import ast
from pathlib import Path
import stat
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from . import __version__


RUNTIME_ARCHIVE = "mukade-runtime.zip"


def write_runtime_bundle(source: Path, target: Path) -> None:
    """Follow the runtime's local imports without loading any of the bundled code."""
    modules = {"__init__": f"__version__ = {__version__!r}\n".encode()}
    pending = ["runtime"]
    while pending:
        name = pending.pop()
        if name in modules:
            continue
        path = source / f"{name}.py"
        code = path.read_bytes().replace(b"\r\n", b"\n")
        modules[name] = code
        tree = ast.parse(code, filename=str(path))
        pending.extend(
            node.module for node in ast.walk(tree)
            if isinstance(node, ast.ImportFrom) and node.level == 1 and node.module
        )

    with ZipFile(target, "x") as archive:
        for name, code in sorted(modules.items()):
            entry = ZipInfo(f"mukade/{name}.py")  # fixed timestamp
            entry.create_system = 3
            entry.external_attr = (stat.S_IFREG | 0o644) << 16
            archive.writestr(entry, code, compress_type=ZIP_DEFLATED)
