"""Model-free installation tests live in Mukade. This test observes the request of a real dsh turn."""

from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess

import pytest

from mukade.release import build_release


@pytest.mark.skipif(
    not all(os.environ.get(key) for key in ("MUKADE_LIVE_DSH", "MUKADE_LIVE_MOCK")),
    reason="set MUKADE_LIVE_DSH and MUKADE_LIVE_MOCK to run with the native harness and local model",
)
def test_generated_bundle_reaches_model_and_registers_coordinator(portable_project, tmp_path):
    exe = Path(os.environ["MUKADE_LIVE_DSH"]).resolve()
    mock = Path(os.environ["MUKADE_LIVE_MOCK"]).resolve()
    dist = build_release(portable_project / "sources.json", portable_project, tmp_path / "dist")
    adapter = dist / "adapters" / "deepseek"
    env = {
        k: os.environ[k]
        for k in (
            "PATH",
            "SystemRoot",
            "LANG",
            "HTTPS_PROXY",
            "HTTP_PROXY",
            "NO_PROXY",
            "SSL_CERT_FILE",
            "NODE_EXTRA_CA_CERTS",
        )
        if k in os.environ
    }
    env.update(
        HOME=str(tmp_path),
        DSH_HOME=str(tmp_path / ".dsh"),
        XDG_CACHE_HOME=str(tmp_path / "cache"),
        MOCK_API_KEY="fixture",
        CI="1",
    )

    def cli(*args):
        result = subprocess.run(
            [exe, *args],
            env=env,
            cwd=tmp_path,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            timeout=90,
            check=True,
        )
        return result.stdout

    cli("plugin", "--profile", "headless", "add", f"file:{adapter}")
    log = tmp_path / "requests.jsonl"
    server = subprocess.Popen(["node", mock, log], cwd=tmp_path, env=env, stdout=subprocess.PIPE, text=True)
    # Windows selectors cannot wait on a subprocess pipe.
    reader = ThreadPoolExecutor(max_workers=1)
    try:
        port = int(reader.submit(server.stdout.readline).result(timeout=10))
        patch = tmp_path / "model.yml"
        patch.write_text(
            json.dumps(
                [
                    {
                        "id": "llm-pi-ai",
                        "config": {
                            "providers": {
                                "mock": {
                                    "apiKeyEnv": "MOCK_API_KEY",
                                    "api": "anthropic-messages",
                                    "baseURL": f"http://127.0.0.1:{port}",
                                    "models": [{"id": "mock-model"}],
                                }
                            }
                        },
                    },
                    {"id": "agent-default-model", "config": {"provider": "mock", "model": "mock-model"}},
                ]
            )
        )
        assert "MOCK-REPLY" in cli("--profile", "headless", "--patch", patch, "List the available skills.")
        requests = [json.loads(line)["body"] for line in log.read_text().splitlines()]
        body = next(b for b in requests if b.get("messages"))
        system = body["system"]
        instruction = system if isinstance(system, str) else "\n".join(part["text"] for part in system)
        assert (adapter / "policy.md").read_text().strip() in instruction
        assert "mcp__mukade__coordinate" in {tool["name"] for tool in body["tools"]}
    finally:
        server.terminate()
        server.wait(timeout=10)
        reader.shutdown()
        server.stdout.close()
    cli("plugin", "--profile", "headless", "remove", "mukade")
    assert "mukade-mukade" not in cli("--profile", "headless", "--dump-config")
