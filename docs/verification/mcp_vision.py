"""Opt-in MCP Vision exercise. Requires Python 3.10+ and Pillow. No payload logs."""
import argparse
import base64
import http.client
import io
import json
import re
import secrets
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit

from PIL import Image, ImageDraw, ImageFont


def png_payload(uri):
    prefix = "data:image/png;base64,"
    return uri[len(prefix):] if uri.startswith(prefix) else None


def image_parts(request, protocol):
    """Return user image payloads. Invalid roles or encodings count as invalid parts."""
    collection = "input" if protocol == "openai-responses" else "messages"
    messages = request.get(collection) if isinstance(request, dict) else None
    if not isinstance(messages, list):
        return
    for msg in messages:
        parts = msg.get("content") if isinstance(msg, dict) else None
        if not isinstance(parts, list):
            continue
        for part in parts:
            if not isinstance(part, dict) or part.get("type") not in ("image", "input_image", "image_url"):
                continue
            data = None
            if msg.get("role") == "user" and msg is messages[-1]:
                match protocol, part:
                    case ("openai-chat", {"type": "image_url", "image_url": {"url": str(uri)}}) | \
                         ("openai-responses", {"type": "input_image", "image_url": str(uri)}):
                        data = png_payload(uri)
                    case "anthropic", {"type": "image", "source": {
                            "type": "base64", "media_type": "image/png", "data": str(payload)}}:
                        data = payload
            yield data


class Trial:
    def __init__(self, case):
        self.case = case
        self.protocol = "openai-chat"
        self.limit = {"C": 4, "D": 40}.get(case, 1)
        self.step = self.correct = self.errors = 0
        self.requests = []
        self.pending = None
        self.delivered = self.missing = self.replayed = 0
        self.sizes = []
        self.expected = None
        self.button = None

    def prompt(self):
        if self.case == "A":
            return "Call screen once. Read the four digits in the image. Answer with those digits only."
        if self.case == "B":
            return ("Call screen once. Locate the blue button. Give its center as [x,y], "
                    "each coordinate normalized to 0..1000 from top left. No explanation.")
        return ("Call screen with digit 0 to start. Each screen displays one digit. "
                "For NEXT call screen with the digit you see in the latest image. "
                "Repeat until LAST. For LAST answer with just the visible digit.")

    def tool(self):
        schema = {"type": "object", "properties": {}, "additionalProperties": False}
        if self.limit > 1:
            schema.update(properties={"digit": {"type": "integer"}}, required=["digit"])
        return {"name": "screen", "description": "Open the next screen.", "inputSchema": schema}

    def rpc(self, msg):
        if "id" not in msg:
            return None
        response = {"jsonrpc": "2.0", "id": msg["id"]}
        method = msg["method"]
        if method == "initialize":
            result = {"protocolVersion": "2025-11-25", "capabilities": {"tools": {}},
                      "serverInfo": {"name": "screens", "version": "1"}}
        elif method == "tools/list":
            result = {"tools": [self.tool()]}
        elif method == "tools/call" and msg["params"]["name"] == "screen":
            result = self.call(msg["params"].get("arguments", {}))
        elif method == "ping":
            result = {}
        else:
            return dict(response, error={"code": -32601, "message": "Method not found"})
        return dict(response, result=result)

    def call(self, args):
        if self.step >= self.limit:
            self.errors += 1
            return {"content": [{"type": "text", "text": "End of sequence"}], "isError": True}
        if self.limit > 1:
            if str(args.get("digit")) != (self.expected or "0"):
                self.errors += 1
                if self.case == "C":
                    return {"content": [{"type": "text", "text": "Wrong action"}], "isError": True}
            elif self.step:
                self.correct += 1
        self.step += 1
        image = Image.new("RGB", (320, 192), "white")
        draw = ImageDraw.Draw(image)
        if self.case == "B":
            x, y = secrets.randbelow(221), secrets.randbelow(129)
            draw.rounded_rectangle((x, y, x + 96, y + 60), radius=10, fill="#1452db")
            self.button = image
        else:
            digits = "123456789"
            self.expected = (str(1000 + secrets.randbelow(9000)) if self.case == "A"
                             else secrets.choice(digits.replace(self.expected or "", "")))
            font = ImageFont.truetype("DejaVuSans-Bold.ttf", 94 if self.case == "A" else 140)
            draw.text((160, 94), self.expected, fill="black", font=font, anchor="mm")
        buf = io.BytesIO()
        image.save(buf, format="PNG")
        self.sizes.append(buf.tell())
        if self.pending is not None:
            self.missing += 1
        self.pending = base64.b64encode(buf.getvalue())
        return {"content": [{"type": "text", "text": "LAST" if self.step == self.limit else "NEXT"},
                            {"type": "image", "mimeType": "image/png", "data": self.pending.decode()}]}

    def observe(self, raw):
        self.requests.append(len(raw))
        request = json.loads(raw)
        frames = list(image_parts(request, self.protocol))
        # Also catch duplicates in text, tool outputs or reasoning, including JSON escapes.
        copies = json.dumps(request).count("iVBORw0KGgo")
        fresh = self.pending is not None and frames == [self.pending.decode()] and copies == 1
        if fresh:
            self.delivered += 1
        elif self.pending is not None:
            self.missing += 1
        self.replayed += max(0, max(copies, len(frames)) - int(self.pending is not None))
        self.pending = None

    def grade(self, reply, exit_code=0):
        text = reply.get("text", "").strip()
        good = text == self.expected
        if self.button:
            points = re.findall(r"-?\d+(?:\.\d+)?", text)
            good = len(points) == 2 and all(0 <= float(p) < 1000 for p in points)
            if good:
                pixel = tuple(int(float(p) * size / 1000) for p, size in zip(points, self.button.size))
                good = self.button.getpixel(pixel) == (20, 82, 219)
        complete = exit_code == 0 and reply.get("ok") is True and not reply.get("truncated")
        if good and self.step == self.limit and complete:
            self.correct += 1
        else:
            self.errors += 1
        return (self.delivered == self.limit == self.correct
                and not (self.errors or self.missing or self.replayed))


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def send(self, code, body=b""):
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        self.send(405)

    def do_POST(self):
        raw = self.rfile.read(int(self.headers["Content-Length"]))
        trial = self.server.trial
        if self.path == "/mcp":
            response = trial.rpc(json.loads(raw))
            if response is None:
                return self.send(202)
            return self.send(200, json.dumps(response).encode())
        if self.path not in ("/v1/chat/completions", "/v1/responses", "/v1/messages"):
            return self.send(404)
        trial.observe(raw)
        url = self.server.target
        headers = {k: v for k, v in self.headers.items()
                   if k.lower() in ("authorization", "x-api-key", "anthropic-version", "content-type")}
        client = http.client.HTTPSConnection if url.scheme == "https" else http.client.HTTPConnection
        conn = client(url.hostname, url.port, timeout=180)
        try:
            conn.request("POST", url.path.rstrip("/") + self.path[3:], raw, headers)
            response = conn.getresponse()
            self.send(response.status, response.read())
        except (OSError, http.client.HTTPException):
            self.send(502)
        finally:
            conn.close()


def measure(command):
    """Sample CLI RSS on Linux, keeping all payloads out of benchmark output."""
    start = time.monotonic()
    proc = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    peak = 0
    while True:
        try:
            with open(f"/proc/{proc.pid}/status") as status:
                for line in status:
                    if line.startswith("VmHWM:"):
                        peak = max(peak, int(line.split()[1]))
        except OSError:
            pass
        try:
            output, _ = proc.communicate(timeout=.01)
            break
        except subprocess.TimeoutExpired:
            pass
    return proc.returncode, output, peak or None, round(time.monotonic() - start, 2)


def run(args, server, case):
    server.trial = trial = Trial(case)
    trial.protocol = args.protocol
    local = f"http://127.0.0.1:{server.server_port}"
    command = [args.mukade, "ask", "remote", "--base-url", local + "/v1",
               "--protocol", args.protocol, "--model", args.model, "--max-tokens", "160",
               "--timeout", "1200", "--vision", "--mcp", local + "/mcp",
               "--max-tool-rounds", str(trial.limit), "--json", trial.prompt()]
    if args.key_env:
        command.extend(["--key-env", args.key_env])
    code, output, peak, elapsed = measure(command)
    reply = json.loads(output or b"{}")
    # Counterfactual base64 bytes for the same sequence. Excludes message framing.
    history = {str(n): sum(4 * ((size + 2) // 3) * min(n, trial.step - i)
                           for i, size in enumerate(trial.sizes)) for n in (1, 4, 40)}
    passed = trial.grade(reply, code)
    print(json.dumps(dict(case=case, provider=server.target.hostname, protocol=args.protocol,
                          model=args.model, passed=passed, exit=code,
                          failure=reply.get("error", {}).get("kind"), rounds=reply.get("tool_rounds"),
                          correct=trial.correct, errors=trial.errors, delivered=trial.delivered,
                          missing=trial.missing, replayed=trial.replayed, usage=reply.get("usage"),
                          requests=len(trial.requests), bytes=sum(trial.requests),
                          peak_request=max(trial.requests, default=0), png_bytes=sum(trial.sizes), base64_bytes=history,
                          peak_kib=peak, seconds=elapsed)), flush=True)
    return passed


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stdio", choices=list("ABCD"), help="only serve one trial over stdio")
    parser.add_argument("--mukade", default="target/debug/mukade")
    parser.add_argument("--base-url", help="provider base URL including API prefix")
    parser.add_argument("--protocol", default="openai-chat", choices=["openai-chat", "openai-responses", "anthropic"])
    parser.add_argument("--model")
    parser.add_argument("--key-env")
    parser.add_argument("--cases", nargs="+", choices=list("ABCD"), default=["A", "B", "C"])
    args = parser.parse_args()
    if args.stdio:
        trial = Trial(args.stdio)
        for line in sys.stdin:
            response = trial.rpc(json.loads(line))
            if response is not None:
                print(json.dumps(response), flush=True)
        sys.exit(0)
    if not args.model or not args.base_url:
        parser.error("Provide --base-url and --model to run the benchmark")
    target = urlsplit(args.base_url)
    if (target.username or target.password or target.query or target.fragment or not target.hostname
            or not (target.scheme == "https" or (target.scheme == "http" and target.hostname in ("localhost", "127.0.0.1", "::1")))):
        parser.error("Use an HTTPS or loopback base URL without credentials, query or fragment")
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.target = target
        threading.Thread(target=server.serve_forever, daemon=True).start()
        results = [run(args, server, case) for case in args.cases]
        server.shutdown()
    sys.exit(0 if all(results) else 1)
