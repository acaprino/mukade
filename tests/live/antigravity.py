"""Install the current Linux CLI from a checksum-verified archive."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import tarfile
from urllib.error import URLError
from urllib.request import urlopen

UPDATER = "https://antigravity-cli-auto-updater-974169037036.us-central1.run.app"
STORE = "https://storage.googleapis.com/antigravity-public/antigravity-cli"
CASK = "https://raw.githubusercontent.com/Homebrew/homebrew-cask/HEAD/Casks/a/antigravity-cli.rb"
MIRROR = "youbai1995/ai-agent-mirrors"


def download(url, archive):
    with urlopen(url, timeout=90) as src, archive.open("wb") as dest:
        shutil.copyfileobj(src, dest)


def verify(archive, algorithm, expected):
    with archive.open("rb") as src:
        actual = hashlib.file_digest(src, algorithm).hexdigest()
    if actual != expected.lower():
        raise ValueError(f"Antigravity {algorithm} mismatch")
    return actual


def from_cask(arch, archive, provenance):
    with urlopen(CASK, timeout=30) as src:
        cask = src.read().decode()
    version = re.search(r'^\s*version "(\d+\.\d+\.\d+),(\d+)"$', cask, re.M)
    checksum = re.search(rf'\b{arch}_linux:\s*"([0-9a-f]{{64}})"', cask)
    if not version or not checksum:
        raise ValueError(f"Missing Antigravity version or {arch} checksum in the Homebrew cask")
    release, build = version.groups()
    package_arch, folder = ("x64", "x64") if arch == "x86_64" else ("arm64", "arm")
    name = f"cli_linux_{package_arch}.tar.gz"
    url = f"{STORE}/{release}-{build}/linux-{folder}/{name}"
    try:
        download(url, archive)
    except (URLError, TimeoutError):
        with urlopen(f"https://api.github.com/repos/{MIRROR}/releases?per_page=30", timeout=30) as src:
            releases = json.load(src)
        asset_name = "agy_" + name
        for item in releases:
            tag = item.get("tag_name", "")
            if re.fullmatch(r"[a-zA-Z0-9._-]+", tag) and tag.endswith("-" + release) and any(
                asset.get("name") == asset_name for asset in item.get("assets", [])
            ):
                url = f"https://github.com/{MIRROR}/releases/download/{tag}/{asset_name}"
                download(url, archive)
                break
        else:
            raise ValueError(f"No mirror archive for Antigravity {release} on {arch}")
    digest = verify(archive, "sha256", checksum[1])
    provenance.update(url=url, checksum_source=CASK, sha256=digest, version=release, build=build)


def install(root, provenance):
    arch = {"x86_64": "x86_64", "aarch64": "arm64"}[os.uname().machine]
    updater_arch = "amd64" if arch == "x86_64" else "arm64"
    manifest_url = f"{UPDATER}/manifests/linux_{updater_arch}.json"
    archive = root / "download"
    manifest = None
    try:
        with urlopen(manifest_url, timeout=30) as src:
            manifest = json.load(src)
        if not manifest["url"].startswith("https://"):
            raise ValueError("Invalid Antigravity download URL")
        download(manifest["url"], archive)
    except (URLError, TimeoutError):
        from_cask(arch, archive, provenance)
    # When Google supplies a digest, require it even if another server supplied the bytes.
    if manifest is not None:
        digest = verify(archive, "sha512", manifest["sha512"])
        provenance.setdefault("url", manifest["url"])
        provenance.update(sha512=digest, manifest=manifest_url)
    exe = root / "agy"
    if tarfile.is_tarfile(archive):
        with tarfile.open(archive) as tar:
            (member,) = [m for m in tar if m.isfile() and Path(m.name).name in ("agy", "antigravity")]
            with tar.extractfile(member) as src, exe.open("wb") as dest:
                shutil.copyfileobj(src, dest)
    else:
        archive.rename(exe)
    exe.chmod(0o700)
    return exe
