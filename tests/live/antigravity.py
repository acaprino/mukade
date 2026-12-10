"""Install the Antigravity CLI from a checksum-verified download: Linux archive, or signed Windows executable."""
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


WINGET = (
    "https://raw.githubusercontent.com/microsoft/winget-pkgs/master/manifests/g/Google/AntigravityCLI/"
    "{version}/Google.AntigravityCLI.installer.yaml"
)
SIGNER = "CN=Google LLC,"


def windows_arch():
    # An x64 Python emulated on ARM64 reads the real machine in PROCESSOR_ARCHITEW6432.
    machine = (os.environ.get("PROCESSOR_ARCHITEW6432") or os.environ.get("PROCESSOR_ARCHITECTURE", "")).upper()
    return {"AMD64": ("x64", "amd64"), "ARM64": ("arm64", "arm64")}[machine]


def from_winget(version, arch):
    """The installer URL and SHA-256 that the WinGet community manifest records for this version and architecture."""
    with urlopen(WINGET.format(version=version), timeout=30) as src:
        text = src.read().decode()
    for block in re.split(r"\n\s*- ", text):
        if re.search(rf"^Architecture:\s*{arch}\s*$", block.strip().splitlines()[0]):
            return re.search(r"InstallerUrl:\s*(\S+)", block)[1], re.search(r"InstallerSha256:\s*([0-9A-Fa-f]{64})", block)[1]
    raise ValueError(f"The WinGet manifest of Antigravity {version} has no {arch} installer")


def signer(path):
    """The Authenticode signer of `path`, refused unless Windows reports it valid and issued to Google LLC."""
    import subprocess

    # The path goes in the environment: words after -Command are joined into the script, not given as $args.
    script = "$s = Get-AuthenticodeSignature -LiteralPath $env:SUITE_SIGNED_FILE; $s.Status.ToString(); $s.SignerCertificate.Subject"
    out = subprocess.run(
        ["powershell", "-NoProfile", "-NonInteractive", "-Command", script],
        capture_output=True,
        text=True,
        check=True,
        env={**os.environ, "SUITE_SIGNED_FILE": str(path)},
    ).stdout.splitlines()
    if len(out) < 2 or out[0] != "Valid" or not out[1].startswith(SIGNER):
        raise ValueError(f"Antigravity is not validly signed by Google LLC: {out}")
    return out[1]


def install_windows(root, provenance, version=None):
    """The Windows CLI for this machine's architecture: the current one from Google's manifest, or `version`.

    Nothing runs before two checks pass: a digest that does not come from the server that sent the bytes (Google's
    SHA-512 from its updater manifest, or the SHA-256 of the WinGet community manifest), and a valid Authenticode
    signature of Google LLC."""
    arch, updater_arch = windows_arch()
    manifest_url = f"{UPDATER}/manifests/windows_{updater_arch}.json"
    manifest = None
    try:
        with urlopen(manifest_url, timeout=30) as src:
            manifest = json.load(src)
    except (URLError, TimeoutError):
        pass
    google = manifest is not None and version in (None, manifest["version"])
    if not google and version is None:
        raise ValueError("Google's Windows manifest is unavailable: name the version to install")
    version = manifest["version"] if google else version
    winget = None
    try:
        winget = from_winget(version, arch)
    except (URLError, TimeoutError, ValueError):
        if not google:
            raise
    url = manifest["url"] if google else winget[0]
    if not url.startswith("https://storage.googleapis.com/antigravity-public/"):
        raise ValueError("Invalid Antigravity download URL")
    build = re.search(r"/(\d+\.\d+\.\d+)-(\d+)/", url)
    exe = root / "agy.exe"
    try:
        download(url, exe)
    except (URLError, TimeoutError):
        # Google refused (HTTP 403 has been seen): the same file from the mirror, held to the same two checks.
        name = "agy_" + url.rsplit("/", 1)[-1]
        with urlopen(f"https://api.github.com/repos/{MIRROR}/releases?per_page=30", timeout=30) as src:
            releases = json.load(src)
        found = [
            f"https://github.com/{MIRROR}/releases/download/{r['tag_name']}/{name}"
            for r in releases
            if re.fullmatch(r"[a-zA-Z0-9._-]+", r.get("tag_name", ""))
            and r["tag_name"].endswith("-" + version)
            and any(a.get("name") == name for a in r.get("assets", []))
        ]
        if not found:
            raise ValueError(f"No mirror of Antigravity {version} for Windows {arch}")
        url = found[0]
        download(url, exe)
    if google:
        provenance.update(sha512=verify(exe, "sha512", manifest["sha512"]), manifest=manifest_url)
    if winget:
        provenance.update(sha256=verify(exe, "sha256", winget[1]), checksum_source=WINGET.format(version=version))
    provenance.update(
        url=url,
        version=version,
        build=build[2] if build else None,
        platform=f"windows-{arch}",
        signer=signer(exe),
    )
    return exe
