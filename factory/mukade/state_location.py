"""Location of a plugin's state across hosts using the same project."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import stat
import tempfile


def _git_marker(project: Path) -> Path | None:
    for parent in (project, *project.parents):
        marker = parent / ".git"
        if marker.is_dir() or marker.is_file():
            return marker
    return None


def _git_directory(marker: Path | None) -> Path | None:
    if marker is None:
        return None
    if marker.is_file():
        key, _, value = marker.read_text(encoding="utf-8", errors="replace").partition(":")
        if key != "gitdir" or not value.strip():
            return None
        marker = marker.parent / value.strip()
    directory = marker.resolve()
    has_objects = (directory / "objects").is_dir() or (directory / "commondir").is_file()
    return directory if has_objects and (directory / "HEAD").is_file() else None


def _checkout_identity(project: Path, marker: Path | None) -> str:
    # Keep the JS in-process reminders in native_policy.py on the same wire format.
    # Windows libuv and CPython expose different device numbers for the same volume.
    def file_id(path: Path) -> str:
        info = path.stat()
        if os.name == "nt":
            birth = getattr(info, "st_birthtime_ns", info.st_ctime_ns)
            return f"{info.st_ino & ((1 << 64) - 1)}:{birth}"
        return f"{info.st_dev}:{info.st_ino}"

    try:
        folder = file_id(project)
    except FileNotFoundError:
        return "missing"
    if marker is not None and marker.is_dir():
        # A filesystem may recycle an inode after deletion. Clone URLs distinguish
        # unrelated remotes even in that case, without depending on the current HEAD.
        config = marker / "config"
        urls = re.findall(rb"^[ \t]*url[ \t]*=[^\r\n]*", config.read_bytes(), re.I | re.M) if config.is_file() else []
        origins = hashlib.sha256(b"\n".join(urls)).hexdigest()
        return f"{folder}:git:{file_id(marker)}:{origins}"
    if marker is not None:
        return f"{folder}:gitfile:{file_id(marker)}:{hashlib.sha256(marker.read_bytes()).hexdigest()}"
    return folder


def _project_key(project: Path, marker: Path | None) -> str:
    identity = str(project).lower() if os.name == "nt" else str(project)
    return hashlib.sha256((identity + "\0" + _checkout_identity(project, marker)).encode("utf-8")).hexdigest()


def _temporary_state_root() -> Path:
    scope = f"workflow-state-{os.getuid()}" if hasattr(os, "getuid") else "workflow-state"
    return Path(tempfile.gettempdir()) / scope


def _check_temporary_state_root(root: Path) -> None:
    if not hasattr(os, "getuid"):
        return
    try:
        info = root.lstat()
    except FileNotFoundError:
        return
    if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o077:
        raise ValueError(f"Temporary workflow state directory must be private: {root}")


def state_directory(project: Path, slug: str) -> Path:
    if not isinstance(slug, str) or not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", slug):
        raise ValueError(f"Invalid plugin slug: {slug}")
    project = project.resolve()
    marker = _git_marker(project)
    key = _project_key(project, marker)
    override = os.environ.get("MUKADE_STATE_HOME") or os.environ.get("MURO_STATE_HOME")
    if override:
        directory = Path(override) / "projects" / key / slug
        if not directory.is_absolute() or directory.resolve().is_relative_to(project):
            raise ValueError("The workflow state override must name an absolute directory outside the project")
        return directory
    git_dir = _git_directory(marker)
    if git_dir is None:
        parent = _temporary_state_root()
        _check_temporary_state_root(parent)
        directory = parent / key / slug
    else:
        parent = git_dir
        directory = parent / "workflow-state" / key / slug
    if not directory.resolve().is_relative_to(parent.resolve()):
        raise ValueError("Workflow state path points outside its storage directory")
    return directory


def prepare_state_parent(directory: Path) -> None:
    root = directory.parent.parent
    if hasattr(os, "getuid") and root.name == f"workflow-state-{os.getuid()}" and root == _temporary_state_root():
        root.mkdir(mode=0o700, exist_ok=True)
        _check_temporary_state_root(root)
    directory.parent.mkdir(mode=0o700, parents=True, exist_ok=True)


_STATE_FILES = ("state.json", "map.md", "context-outputs.json")


def legacy_directory(project: Path, slug: str) -> Path:
    project = project.resolve()
    legacy = project / f".{slug}"
    if not (os.environ.get("MUKADE_STATE_HOME") or os.environ.get("MURO_STATE_HOME")):
        base = os.environ.get("LOCALAPPDATA" if os.name == "nt" else "XDG_STATE_HOME")
        old_root = Path(base) if base else Path.home() / ".local" / "state"
        previous = old_root / "muro" / "projects" / _project_key(project, _git_marker(project)) / slug
        if any((previous / name).is_file() for name in (*_STATE_FILES, ".write-lock")):
            legacy = previous
    linked = legacy.is_symlink() or getattr(legacy, "is_junction", lambda: False)()
    if linked and any((legacy / name).exists() for name in (*_STATE_FILES, ".write-lock")):
        raise ValueError(f"Legacy state directory is a link: {legacy}")
    return legacy


def import_legacy_state(project: Path, slug: str, target: Path) -> None:
    if target.exists():
        return
    legacy = legacy_directory(project, slug)
    lock = legacy / ".write-lock"

    def generations():
        tracked = {}
        for name in _STATE_FILES:
            source = legacy / name
            try:
                info = source.lstat()
            except FileNotFoundError:
                continue
            if not stat.S_ISREG(info.st_mode):
                raise ValueError(f"Legacy workflow state must be a regular file: {source}")
            tracked[name] = (info.st_ino, info.st_size, info.st_mtime_ns)
        return tracked

    before = generations()
    if lock.exists() or lock.is_symlink():
        raise ValueError(f"Legacy state is locked in {legacy}. After verifying the writer exited, "
                         "run unlock --token with the token from .write-lock")
    if not before.keys() & {"state.json", "context-outputs.json"}:
        return

    prepare_state_parent(target)
    with tempfile.TemporaryDirectory(dir=target.parent, prefix=".import-") as stage:
        snapshot = Path(stage) / "state"
        snapshot.mkdir(mode=0o700)
        for name in before:
            shutil.copyfile(legacy / name, snapshot / name)
        if lock.exists() or lock.is_symlink() or generations() != before:
            raise ValueError("Legacy state is being written; retry after the operation finishes")
        try:
            snapshot.rename(target)
        except OSError:
            if not target.is_dir():
                raise
