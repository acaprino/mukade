"""Run the 40-screen transport check for all three protocols without a model or API key."""
import argparse
import base64
import io
import json
import os
import threading
from http.server import ThreadingHTTPServer
from urllib.parse import urlsplit

from PIL import Image, ImageDraw, ImageFont

from mcp_vision import Handler, image_parts, run


def templates():
    """Recognize the fixture's nine possible glyphs from RGB pixels alone."""
    font = ImageFont.truetype("DejaVuSans-Bold.ttf", 140)
    glyphs = {}
    for digit in range(1, 10):
        image = Image.new("RGB", (320, 192), "white")
        ImageDraw.Draw(image).text((160, 94), str(digit), fill="black", font=font, anchor="mm")
        glyphs[image.tobytes()] = digit
    return glyphs


def response(protocol, turn, digit):
    """Minimal protocol fixtures. The first 40 requests ask for a screen."""
    call_id = f"step_{turn}"
    args = {"digit": digit}
    done = turn == 40
    if protocol == "openai-chat":
        message = {"role": "assistant", "content": str(digit) if done else None}
        if not done:
            message["tool_calls"] = [{"id": call_id, "type": "function",
                                      "function": {"name": "screen", "arguments": json.dumps(args)}}]
        return {"object": "chat.completion", "id": call_id, "model": "control", "created": 0,
                "choices": [{"index": 0, "message": message,
                             "finish_reason": "stop" if done else "tool_calls"}]}
    if protocol == "openai-responses":
        if done:
            item = {"type": "message", "id": "msg", "role": "assistant", "status": "completed",
                    "content": [{"type": "output_text", "text": str(digit), "annotations": []}]}
        else:
            item = {"type": "function_call", "id": f"fc_{turn}", "call_id": call_id,
                    "name": "screen", "arguments": json.dumps(args)}
        return {"object": "response", "id": f"resp_{turn}", "model": "control",
                "status": "completed", "output": [item]}
    item = ({"type": "text", "text": str(digit)} if done else
            {"type": "tool_use", "id": call_id, "name": "screen", "input": args})
    return {"type": "message", "id": call_id, "role": "assistant", "model": "control",
            "content": [item], "stop_reason": "end_turn" if done else "tool_use"}


class PixelReader(Handler):
    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        turn = self.server.turn
        frames = list(image_parts(request, self.server.protocol))
        if len(frames) != int(turn > 0) or (turn and not frames[0]):
            return self.send(400)
        digit = 0
        if turn:
            with Image.open(io.BytesIO(base64.b64decode(frames[0], validate=True))) as image:
                digit = self.server.glyphs.get(image.convert("RGB").tobytes())
            if digit is None:
                return self.send(400)
        self.server.turn += 1
        self.send(200, json.dumps(response(self.server.protocol, turn, digit)).encode())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mukade", default="target/debug/mukade")
    args = parser.parse_args()
    args.model = "control"
    os.environ["MUKADE_CONTROL_DUMMY"] = "dummy-local"
    loopback = ("127.0.0.1", 0)
    with ThreadingHTTPServer(loopback, Handler) as relay, ThreadingHTTPServer(loopback, PixelReader) as reader:
        relay.target = urlsplit(f"http://127.0.0.1:{reader.server_port}/v1")
        reader.glyphs = templates()
        for server in (reader, relay):
            threading.Thread(target=server.serve_forever, daemon=True).start()
        results = []
        for protocol in ("openai-chat", "openai-responses", "anthropic"):
            args.protocol = reader.protocol = protocol
            args.key_env = "MUKADE_CONTROL_DUMMY" if protocol == "anthropic" else None
            reader.turn = 0
            results.append(run(args, relay, "D") and reader.turn == 41)
        reader.shutdown()
        relay.shutdown()
    raise SystemExit(0 if all(results) else 1)
