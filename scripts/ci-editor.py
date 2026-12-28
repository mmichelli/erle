# For CI: a model on this machine that suggests what it was told to. It writes down what
# it was asked, so the test can see what was sent and when.
#   python3 scripts/ci-editor.py PORT KEY LOG WAS=OFFER...
# It hears too: any recording says what the file SAID holds. change:WAS=OFFER and move:WAS=BEFORE are said only when the writer asks something.
import http.server, json, os, sys
port, key, log, pairs = int(sys.argv[1]), sys.argv[2], sys.argv[3], [p.split("=") for p in sys.argv[4:]]

# What was asked last to be answered without thinking. Asked again with it, it is the same question.
quick = None

class Editor(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        sent = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        if self.path.endswith("/transcriptions"):
            return self.answer(200, {"text": open(os.environ["SAID"]).read().strip()})
        asked = json.loads(sent)
        text = asked["messages"][-1]["content"]
        known = self.headers.get("Authorization") == "Bearer " + key
        global quick
        if known and text != quick:
            open(log, "a").write(json.dumps(text) + "\n")
        quick = text if asked.get("reasoning_effort") == "none" else None
        asks, all = "\nThis is the writer's request:" in text, []
        for was, offer in pairs:
            sort, _, words = was.rpartition(":")
            if words in text and asks == bool(sort):
                all.append({"sort": sort or "word", "was": words, "offers": [offer], "why": "Say it plainly"})
        said = json.dumps({"suggestions": all})
        self.answer(200 if known else 401, {"choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": said}}]})

    def answer(self, status, what):
        body = json.dumps(what).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass

http.server.ThreadingHTTPServer(("127.0.0.1", port), Editor).serve_forever()
