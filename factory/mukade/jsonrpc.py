"""Line-delimited JSON-RPC 2.0 messages, as the MCP stdio transport writes and reads them.

One message is one line of JSON on a stream. Every MCP server and client of the factory uses
these helpers, so a reply has one shape and one byte layout wherever it is made.
"""
from __future__ import annotations

import contextlib
import io
import json
import sys
import threading
from typing import Any, Callable, Iterator, TextIO

from . import __version__

PARSE_ERROR = -32700
INVALID_REQUEST = -32600
METHOD_NOT_FOUND = -32601
INVALID_PARAMS = -32602
INTERNAL_ERROR = -32603
PROTOCOL_VERSION = "2024-11-05"


def write_message(message: dict[str, Any], stream: TextIO | None = None,
                  lock: threading.Lock | None = None) -> None:
    """Write one message as one flushed line; `lock` is held for the write and the flush."""
    line = json.dumps(message, ensure_ascii=False) + "\n"
    out = stream if stream is not None else sys.stdout
    with lock or contextlib.nullcontext():
        out.write(line)
        out.flush()


def read_messages(stream: TextIO) -> Iterator[dict[str, Any] | None]:
    """One item per nonblank line of `stream`: the message, or None for a line that is not a JSON object."""
    for line in stream:
        line = line.strip()
        if not line:
            continue
        try:
            message = json.loads(line)
        except json.JSONDecodeError:
            yield None
            continue
        yield message if isinstance(message, dict) else None


def result(msg_id: Any, payload: dict[str, Any]) -> dict[str, Any]:
    return {"jsonrpc": "2.0", "id": msg_id, "result": payload}


def error(msg_id: Any, code: int, message: str) -> dict[str, Any]:
    return {"jsonrpc": "2.0", "id": msg_id, "error": {"code": code, "message": message}}


def tool_result(text: str, is_error: bool = False) -> dict[str, Any]:
    return {"content": [{"type": "text", "text": text}], "isError": is_error}


def capture_command(run: Callable[[], int]) -> tuple[int, str]:
    """Capture a command's report and turn input errors into text the host can use."""
    buffer = io.StringIO()
    with contextlib.redirect_stdout(buffer), contextlib.redirect_stderr(buffer):
        try:
            code = run()
        except (OSError, ValueError) as exc:
            print(exc, file=sys.stderr)
            code = 1
    return code, buffer.getvalue().strip()


def serve_tools(server_name: str, definitions: list[dict],
                dispatch: Callable[[str, dict], tuple[int, str]], *, title: str | None = None) -> int:
    if hasattr(sys.stdin, "reconfigure"):
        sys.stdin.reconfigure(encoding="utf-8", errors="replace")
    server_info = {"name": server_name, "version": __version__}
    if title:
        server_info["title"] = title
    for message in read_messages(sys.stdin):
        if message is None:
            write_message(error(None, PARSE_ERROR, "Parse error"))
            continue
        method = message.get("method")
        msg_id = message.get("id")
        if method and method.startswith("notifications/"):
            continue
        if method == "initialize":
            params = message.get("params") or {}
            write_message(result(msg_id, {
                "protocolVersion": params.get("protocolVersion") or PROTOCOL_VERSION,
                "capabilities": {"tools": {}},
                "serverInfo": server_info,
            }))
            continue
        if method == "ping":
            write_message(result(msg_id, {}))
            continue
        if method == "tools/list":
            write_message(result(msg_id, {"tools": definitions}))
            continue
        if method == "tools/call":
            params = message.get("params") or {}
            name = params.get("name", "")
            arguments = params.get("arguments") or {}
            try:
                code, text = dispatch(name, arguments)
            except Exception as exc:  # a tool bug must not kill the server
                code, text = 1, f"{type(exc).__name__}: {exc}"
            write_message(result(msg_id, tool_result(text or f"exit {code}", code != 0)))
            continue
        if msg_id is not None:
            write_message(error(msg_id, METHOD_NOT_FOUND, f"Method not found: {method}"))
    return 0
