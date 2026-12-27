# For the Mac's CI: stands where Anthropic would, on this machine, and suggests one thing. It
# writes down what it was asked, so the test can see what was sent and when.
#   python3 scripts/ci-editor.py PORT WAS OFFER WHY LOG
import http.server, json, sys
port, was, offer, why, log = int(sys.argv[1]), *sys.argv[2:6]

class Editor(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        asked = self.rfile.read(int(self.headers.get("Content-Length", 0))).decode()
        open(log, "a").write(asked + "\n")
        said = json.dumps({"suggestions": [{"sort": "word", "was": was, "offers": [offer], "why": why}]})
        body = json.dumps({"id": "msg_test", "type": "message", "role": "assistant", "model": json.loads(asked)["model"],
                           "content": [{"type": "text", "text": said}], "stop_reason": "end_turn", "stop_sequence": None,
                           "usage": {"input_tokens": 1, "output_tokens": 1}}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass

http.server.ThreadingHTTPServer(("127.0.0.1", port), Editor).serve_forever()
