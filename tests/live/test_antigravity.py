"""Verification failure must never select or execute an unverified replacement."""
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from urllib.error import URLError

import antigravity


class AntigravityInstaller(unittest.TestCase):
    @unittest.skipUnless(hasattr(os, "uname"), "the Linux installer")
    def test_bad_official_checksum_is_terminal(self):
        manifest = {"url": "https://example.test/agy", "sha512": "0" * 128}
        with tempfile.TemporaryDirectory() as tmp, patch.object(
            antigravity, "urlopen", side_effect=[io.BytesIO(json.dumps(manifest).encode()), io.BytesIO(b"bad")]
        ), patch.object(antigravity, "from_cask") as mirror:
            with self.assertRaisesRegex(ValueError, "sha512 mismatch"):
                antigravity.install(Path(tmp), {})
            mirror.assert_not_called()
            self.assertFalse((Path(tmp) / "agy").exists())

    def test_mirror_must_match_independent_linux_digest(self):
        cask = b'version "1.5.27,123"\n sha256 x86_64_linux: "' + b'0' * 64 + b'"'
        releases = [{"tag_name": "sync-1.5.27", "assets": [{"name": "agy_cli_linux_x64.tar.gz"}]}]
        responses = [io.BytesIO(cask), URLError("403"), io.BytesIO(json.dumps(releases).encode()), io.BytesIO(b"bad")]
        with tempfile.TemporaryDirectory() as tmp, patch.object(antigravity, "urlopen", side_effect=responses):
            with self.assertRaisesRegex(ValueError, "sha256 mismatch"):
                antigravity.from_cask("x86_64", Path(tmp) / "archive", {})

    def test_windows_bad_google_digest_is_terminal_before_signature(self):
        manifest = {"version": "1.5.28", "url": "https://storage.googleapis.com/antigravity-public/x/1.5.28-1/windows-x64/cli_windows_x64.exe", "sha512": "0" * 128}
        responses = [io.BytesIO(json.dumps(manifest).encode()), URLError("404"), io.BytesIO(b"bad")]
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {"PROCESSOR_ARCHITECTURE": "AMD64"}), patch.object(
            antigravity, "urlopen", side_effect=responses
        ), patch.object(antigravity, "signer") as signer:
            with self.assertRaisesRegex(ValueError, "sha512 mismatch"):
                antigravity.install_windows(Path(tmp), {})
            signer.assert_not_called()

    def test_windows_pinned_version_needs_matching_winget_digest(self):
        manifest = {"version": "1.5.28", "url": "https://storage.googleapis.com/antigravity-public/x", "sha512": "0" * 128}
        winget = (
            "Installers:\n- Architecture: arm64\n  InstallerUrl: https://storage.googleapis.com/antigravity-public/a/arm.exe\n"
            "  InstallerSha256: " + "1" * 64 + "\n- Architecture: x64\n"
            "  InstallerUrl: https://storage.googleapis.com/antigravity-public/antigravity-cli/1.5.27-6/windows-x64/cli_windows_x64.exe\n"
            "  InstallerSha256: " + "0" * 64 + "\n"
        )
        responses = [io.BytesIO(json.dumps(manifest).encode()), io.BytesIO(winget.encode()), io.BytesIO(b"bad")]
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {"PROCESSOR_ARCHITECTURE": "AMD64"}), patch.object(
            antigravity, "urlopen", side_effect=responses
        ) as fetch, patch.object(antigravity, "signer") as signer:
            with self.assertRaisesRegex(ValueError, "sha256 mismatch"):
                antigravity.install_windows(Path(tmp), {}, "1.5.27")
            self.assertIn("windows-x64", fetch.call_args_list[-1].args[0])
            signer.assert_not_called()
