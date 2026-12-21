"""Exercise file, pixel, round and transport bounds on loopback, without inference."""
import argparse
import base64
import io
import json
import random
import threading
from http.server import ThreadingHTTPServer

from PIL import Image

from mcp_vision import Handler, Trial, measure


class Raster(Trial):
    def __init__(self, data, mime, count):
        super().__init__("A")
        self.data, self.mime, self.count = data, mime, count

    def call(self, args):
        self.step += 1
        block = {"type": "image", "mimeType": self.mime, "data": self.data.decode()}
        return {"content": [block] * self.count}


class Loopback(Handler):
    def do_POST(self):
        if self.path == "/mcp":
            try:
                return super().do_POST()
            except (BrokenPipeError, ConnectionResetError):
                return  # The client may refuse an oversized Content-Length immediately.
        raw = self.rfile.read(int(self.headers["Content-Length"]))
        trial = self.server.trial
        trial.requests.append(len(raw))
        if trial.step:
            parts = json.loads(raw)["messages"][-1]
            assert parts["role"] == "user"
            urls = [p["image_url"]["url"] for p in parts["content"] if p["type"] == "image_url"]
            assert urls == [f"data:{trial.mime};base64,{trial.data.decode()}"] * trial.count
            assert raw.count(trial.data) == trial.count
            content = {"role": "assistant", "content": "done"}
            reason = "stop"
        else:
            assert trial.data not in raw
            call = {"id": "call_1", "type": "function", "function": {"name": "screen", "arguments": "{}"}}
            content = {"role": "assistant", "content": None, "tool_calls": [call]}
            reason = "tool_calls"
        answer = {"id": "r", "model": "test", "object": "chat.completion", "created": 1,
                  "choices": [{"index": 0, "message": content, "finish_reason": reason}]}
        self.send(200, json.dumps(answer).encode())


def check(server, label, image, fmt="png", copies=1, failure=None):
    blob = io.BytesIO()
    image.save(blob, format=fmt.upper())
    data = base64.b64encode(blob.getvalue())
    server.trial = trial = Raster(data, "image/" + fmt, copies)
    url = f"http://127.0.0.1:{server.server_port}"
    code, output, peak, elapsed = measure([
        server.mukade, "ask", "remote", "--base-url", url + "/v1", "--model", "test",
        "--vision", "--mcp", url + "/mcp", "--max-tool-rounds", "1",
        "--timeout", "60", "--json", "look"])
    assert data not in output
    response = json.loads(output)
    kind = response.get("error", {}).get("kind")
    print(json.dumps(dict(case=label, size=image.size, file_bytes=blob.tell(), copies=copies,
                          requests=trial.requests, peak_kib=peak, seconds=elapsed, failure=kind)), flush=True)
    assert kind == failure and code == (4 if failure else 0)
    assert trial.step == 1 and len(trial.requests) == (1 if failure else 2)


def noise(width, height):
    return Image.frombytes("L", (width, height), random.Random(1).randbytes(width * height))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mukade", default="target/debug/mukade")
    with ThreadingHTTPServer(("127.0.0.1", 0), Loopback) as server:
        server.mukade = parser.parse_args().mukade
        threading.Thread(target=server.serve_forever, daemon=True).start()
        for fmt in ("png", "jpeg"):
            check(server, "4k-" + fmt, Image.new("RGB", (3840, 2160), "white"), fmt)
        frame = noise(1920, 1080)
        check(server, "fhd-noise", frame)
        check(server, "fhd-four", frame, copies=4)
        check(server, "over-pixels", Image.new("RGB", (4096, 2160), "white"), failure="answer")
        check(server, "over-file", noise(2400, 1800), failure="answer")
        check(server, "over-round", noise(2000, 1100), copies=4, failure="answer")
        check(server, "over-transport", frame, copies=7, failure="failed")
        server.shutdown()
