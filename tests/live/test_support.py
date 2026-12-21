"""Regression tests for publishing independent live results in the same checkout."""

import json
from concurrent.futures import ProcessPoolExecutor
from tempfile import TemporaryDirectory
from pathlib import Path
import unittest

from support import update


def publish(directory, key, version="1.0.0", status="passed", fresh=True):
    stage = "temporary installation" if fresh else "reuse installation"
    record = {"version": version, "date": "2026-12-10", "status": status, "steps": [stage]}
    hosts = {str(i): {"display": str(i)} for i in range(8)}
    update({key: record}, hosts, Path(directory))


class CompatibilityRecord(unittest.TestCase):
    def test_concurrent_hosts_and_failed_or_reused_upgrades(self):
        with TemporaryDirectory() as directory:
            with ProcessPoolExecutor(4) as pool:
                tasks = [pool.submit(publish, directory, str(i)) for i in range(8)]
                for task in tasks:
                    task.result()
            publish(directory, "0", "2.0.0-rc.3")
            publish(directory, "0", "2.0.0-rc.12")
            publish(directory, "0", "2.0.0", fresh=False)
            publish(directory, "0", "3.0.0", status="failed")
            records = json.loads((Path(directory) / "harness-support.json").read_text())
            self.assertEqual(len(records), 8)
            self.assertEqual(records["0"]["verified"]["version"], "2.0.0-rc.12")
            self.assertEqual(records["0"]["attempt"]["status"], "failed")
