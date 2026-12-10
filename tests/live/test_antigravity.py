"""Verification failure must never select or execute an unverified replacement."""
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from urllib.error import URLError

import antigravity


class AntigravityInstaller(unittest.TestCase):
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
