# For the Mac's CI: a model on this machine that suggests what it was told to. It writes down what
# it was asked, so the test can see what was sent and when.
#   python3 scripts/ci-editor.py PORT KEY LOG WAS=OFFER...
import http.server, json, sys
port, key, log, pairs = int(sys.argv[1]), sys.argv[2], sys.argv[3], [p.split("=") for p in sys.argv[4:]]

class Editor(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))))
        text = asked["messages"][-1]["content"]
        known = self.headers.get("Authorization") == "Bearer " + key
        if known:
            open(log, "a").write(json.dumps(text) + "\n")
        said = json.dumps({"suggestions": [{"sort": "word", "was": was, "offers": [offer], "why": "Say it plainly"} for was, offer in pairs if was in text]})
        body = json.dumps({"choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": said}}]}).encode()
        self.send_response(200 if known else 401)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass

http.server.ThreadingHTTPServer(("127.0.0.1", port), Editor).serve_forever()
