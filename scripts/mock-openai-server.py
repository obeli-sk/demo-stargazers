#!/usr/bin/env python3
"""Mock OpenAI API server for testing.

Returns canned responses for the Chat Completions, Responses (streamed) and Anthropic Messages
APIs and a fixed model list.
"""

import json
import sys
from http.server import HTTPServer, BaseHTTPRequestHandler

DEFAULT_PORT = 18080


def read_body(handler):
    content_length = handler.headers.get("Content-Length")
    if content_length is not None:
        return handler.rfile.read(int(content_length))
    if handler.headers.get("Transfer-Encoding", "").lower() != "chunked":
        return b""

    body = bytearray()
    while chunk_size := int(handler.rfile.readline().split(b";", 1)[0], 16):
        body.extend(handler.rfile.read(chunk_size))
        handler.rfile.read(2)
    while handler.rfile.readline().strip():
        pass
    return bytes(body)


# The workflow uses the first model, over its first supported API, the Responses API.
MODELS = [{"id": "mock-model", "object": "model", "obelisk_apis": ["future_api", "openai_responses", "openai_chat"]},
          {"id": "mock-model-2", "object": "model", "obelisk_apis": ["anthropic_messages"]}]


def last_user_text(messages):
    user_messages = [m for m in messages if m.get("role") == "user"]
    return str(user_messages[-1].get("content", "")) if user_messages else "unknown"


def mock_reply(api, request_data, messages):
    return (f"This is a mock {api} response for testing, model {request_data.get('model')}. "
            f"User asked about: {last_user_text(messages)[:100]}")


class MockOpenAIHandler(BaseHTTPRequestHandler):
    def send_json(self, value, content_type="application/json"):
        body = value.encode() if isinstance(value, str) else json.dumps(value).encode()
        self.send_response(200)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path == "/v1/models":
            self.send_json({"object": "list", "data": MODELS})
        else:
            self.send_response(404)
            self.end_headers()

    def do_POST(self):
        try:
            request_data = json.loads(read_body(self))
        except json.JSONDecodeError:
            request_data = {}
        if self.path == "/v1/chat/completions":
            text = mock_reply("chat completions", request_data, request_data.get("messages", []))
            self.send_json({
                "id": "chatcmpl-mock-12345",
                "object": "chat.completion",
                "created": 1234567890,
                "model": request_data.get("model"),
                "choices": [{"index": 0, "message": {"role": "assistant", "content": text},
                             "finish_reason": "stop"}],
                "usage": {"prompt_tokens": 10, "completion_tokens": 20, "total_tokens": 30},
            })
        elif self.path == "/v1/responses":
            text = mock_reply("responses", request_data, request_data.get("input", []))
            if request_data.get("instructions"):
                text += " (with instructions)"
            item = {"type": "message", "role": "assistant",
                    "content": [{"type": "output_text", "text": text}]}
            events = [
                {"type": "response.created", "response": {"status": "in_progress", "output": []}},
                {"type": "response.output_item.done", "output_index": 0, "item": item},
                # Some gateways send an empty output on the terminal event.
                {"type": "response.completed", "response": {"status": "completed", "output": []}},
            ]
            self.send_json("".join(f"event: {e['type']}\ndata: {json.dumps(e)}\n\n" for e in events),
                           "text/event-stream")
        elif self.path == "/v1/messages":
            text = mock_reply("messages", request_data, request_data.get("messages", []))
            if request_data.get("system"):
                text += " (with system)"
            if self.headers.get("x-api-key"):
                text += " (with x-api-key)"
            self.send_json({
                "id": "msg_mock",
                "type": "message",
                "role": "assistant",
                "model": request_data.get("model"),
                "content": [{"type": "text", "text": text}],
                "stop_reason": "end_turn",
            })
        else:
            self.send_response(404)
            self.end_headers()

    def log_message(self, format, *args):
        print(f"[MockOpenAI] {args[0]}")

def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_PORT
    server = HTTPServer(('127.0.0.1', port), MockOpenAIHandler)
    port = server.server_address[1]
    print(f"Mock OpenAI server running on http://127.0.0.1:{port}")
    print(f"Use LLM_BASE_URL=http://127.0.0.1:{port}/v1 for testing")
    sys.stdout.flush()
    server.serve_forever()

if __name__ == '__main__':
    main()
