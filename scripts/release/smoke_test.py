#!/usr/bin/env python3
"""Start a crustly binary the way a new user would, against mock model servers.

Usage: python3 scripts/release/smoke_test.py <path to crustly>

Checks `--version`, `ollama --help`, then one prompt through the native Ollama
provider and one through an OpenAI-compatible server. Needs only the standard
library, no network and no model.
"""

import json
import os
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

REPLY = "Smoke test passed."
TIMEOUT = 120


class MockModel(BaseHTTPRequestHandler):
    """Answers every chat request with REPLY, in Ollama's or OpenAI's format."""

    chats: list = []

    def do_GET(self):
        self.send_error(404)

    def do_POST(self):
        size = int(self.headers.get("content-length", 0))
        body = json.loads(self.rfile.read(size) or b"{}")
        path = self.path.rstrip("/")
        if path == "/api/chat":
            self.chats.append(path)
            message = {"role": "assistant", "content": REPLY}
            answer = {
                "model": body.get("model", "mock"),
                "created_at": "2026-01-01T00:00:00Z",
                "message": message,
                "done": True,
                "done_reason": "stop",
                "total_duration": 1,
                "load_duration": 1,
                "prompt_eval_count": 10,
                "prompt_eval_duration": 1,
                "eval_count": 4,
                "eval_duration": 1,
            }
            self.answer("application/x-ndjson", json.dumps(answer) + "\n")
        elif path.endswith("/chat/completions"):
            self.chats.append(path)
            head = {"id": "1", "created": 1, "model": body.get("model", "mock")}
            if body.get("stream"):
                delta = {"role": "assistant", "content": REPLY}
                chunks = [
                    {"index": 0, "delta": delta, "finish_reason": None},
                    {"index": 0, "delta": {}, "finish_reason": "stop"},
                ]
                events = [
                    {**head, "object": "chat.completion.chunk", "choices": [c]}
                    for c in chunks
                ]
                text = "".join(f"data: {json.dumps(e)}\n\n" for e in events)
                self.answer("text/event-stream", text + "data: [DONE]\n\n")
            else:
                choice = {
                    "index": 0,
                    "finish_reason": "stop",
                    "message": {"role": "assistant", "content": REPLY},
                }
                usage = {"prompt_tokens": 10, "completion_tokens": 4, "total_tokens": 14}
                answer = {**head, "object": "chat.completion", "choices": [choice], "usage": usage}
                self.answer("application/json", json.dumps(answer))
        else:
            self.send_error(404)

    def answer(self, content_type, text):
        data = text.encode()
        self.send_response(200)
        self.send_header("content-type", content_type)
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *_):
        pass


def crustly(binary, home, *args, **variables):
    # Nothing of the machine's own configuration, keys or proxy may answer.
    drop = ("OLLAMA_", "OPENAI_", "ANTHROPIC_", "GEMINI_", "GOOGLE_", "AZURE_", "QWEN_", "DASHSCOPE_")
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith(drop)}
    env.update(
        HOME=str(home),
        USERPROFILE=str(home),
        APPDATA=str(home),
        LOCALAPPDATA=str(home),
        XDG_CONFIG_HOME=str(home),
        XDG_DATA_HOME=str(home),
        CRUSTLY_NO_KEYRING="1",
        NO_PROXY="127.0.0.1",
        no_proxy="127.0.0.1",
        **variables,
    )
    result = subprocess.run(
        [str(binary), *args],
        cwd=home,
        env=env,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        encoding="utf-8",
        errors="replace",
        timeout=TIMEOUT,
    )
    if result.returncode != 0:
        sys.exit(
            f"FAILED: crustly {' '.join(args)} exited with {result.returncode}\n"
            f"--- stdout\n{result.stdout}\n--- stderr\n{result.stderr}"
        )
    return result.stdout


def prompt(binary, name, provider, expected_path, **variables):
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as directory:
        home = Path(directory)
        config = home / "smoke.toml"
        config.write_text(
            f"[database]\npath = '{home / 'crustly.db'}'\n"
            "[memory]\nlong_term = false\n"
            f"[verification]\nenabled = false\n{provider}",
            encoding="utf-8",
        )
        MockModel.chats.clear()
        output = crustly(binary, home, "--config", str(config), "run", "Say hello", **variables)
        if REPLY not in output:
            sys.exit(f"FAILED: {name}: the reply is not in the output:\n{output}")
        if expected_path not in MockModel.chats:
            sys.exit(f"FAILED: {name}: {expected_path} was not called, only {MockModel.chats}")
        print(f"ok: a prompt through {name}")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    binary = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as directory:
        print("ok:", crustly(binary, Path(directory), "--version").strip())
        crustly(binary, Path(directory), "ollama", "--help")
        print("ok: ollama --help")

    server = ThreadingHTTPServer(("127.0.0.1", 0), MockModel)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{server.server_port}"
    ollama = f'[providers.ollama]\nenabled = true\nhost = "{url}"\ndefault_model = "mock"\n'
    prompt(binary, "the native Ollama provider", ollama, "/api/chat")
    if sys.platform == "linux":
        # A minimal container has no root certificate, and a local model needs none.
        prompt(
            binary,
            "the native Ollama provider, without system certificates",
            ollama,
            "/api/chat",
            SSL_CERT_FILE="/dev/null",
            SSL_CERT_DIR="/nonexistent",
        )
    prompt(
        binary,
        "an OpenAI-compatible server",
        '[providers]\nprimary = "mock"\n[providers.openai_compatible.mock]\n'
        f'endpoint = "{url}"\ndefault_model = "mock"\ncontext_window = 65536\n',
        "/v1/chat/completions",
    )
    server.shutdown()


if __name__ == "__main__":
    main()
