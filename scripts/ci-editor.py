# For the Mac's CI: a model on this machine that suggests what it was told to. It writes down what
# it was asked, so the test can see what was sent and when.
#   python3 scripts/ci-editor.py PORT KEY LOG WAS=OFFER...
# change:WAS=OFFER and move:WAS=BEFORE are said only when the writer asks something.
import http.server, json, sys
port, key, log, pairs = int(sys.argv[1]), sys.argv[2], sys.argv[3], [p.split("=") for p in sys.argv[4:]]

class Editor(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))))
        text = asked["messages"][-1]["content"]
        known = self.headers.get("Authorization") == "Bearer " + key
        if known:
            open(log, "a").write(json.dumps(text) + "\n")
        asks, all = "\nThis is the writer's request:" in text, []
        for was, offer in pairs:
            sort, _, words = was.rpartition(":")
            if words in text and asks == bool(sort):
                all.append({"sort": sort or "word", "was": words, "offers": [offer], "why": "Say it plainly"})
        said = json.dumps({"suggestions": all})
        body = json.dumps({"choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": said}}]}).encode()
        self.send_response(200 if known else 401)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass

http.server.ThreadingHTTPServer(("127.0.0.1", port), Editor).serve_forever()
