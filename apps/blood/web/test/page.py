"""Talks to the page where it runs: in the app's WebView (a debug build), over its debug socket.

Nothing but Python's own library. `Page(port)` is the first page behind `http://127.0.0.1:port`, as
`adb forward tcp:PORT localabstract:webview_devtools_remote_PID` gives it.
"""
import base64, json, os, socket, struct, urllib.request


class Page:
    def __init__(self, port):
        pages = json.load(urllib.request.urlopen(f'http://127.0.0.1:{port}/json'))
        path = '/' + pages[0]['webSocketDebuggerUrl'].split('/', 3)[3]
        self.s = socket.create_connection(('127.0.0.1', port))
        key = base64.b64encode(os.urandom(16)).decode()
        self.s.sendall(f'GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n'.encode())
        self.buf = b''
        while b'\r\n\r\n' not in self.buf: self.buf += self.s.recv(4096)
        self.buf = self.buf.split(b'\r\n\r\n', 1)[1]
        self.n = 0

    def _need(self, n):
        while len(self.buf) < n: self.buf += self.s.recv(65536)
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def _read(self):
        whole = b''
        while True:
            a, b = self._need(2)
            n = b & 127
            if n == 126: n = struct.unpack('>H', self._need(2))[0]
            elif n == 127: n = struct.unpack('>Q', self._need(8))[0]
            whole += self._need(n)
            if a & 128: return whole

    def _send(self, obj):
        d = json.dumps(obj).encode()
        mask = os.urandom(4)
        head = bytes([0x81]) + (bytes([128 | len(d)]) if len(d) < 126 else bytes([254]) + struct.pack('>H', len(d)) if len(d) < 65536 else bytes([255]) + struct.pack('>Q', len(d)))
        self.s.sendall(head + mask + bytes(c ^ mask[i % 4] for i, c in enumerate(d)))

    def call(self, method, **params):
        self.n += 1
        self._send({'id': self.n, 'method': method, 'params': params})
        while True:
            got = json.loads(self._read())
            if got.get('id') == self.n: return got.get('result', got)

    def js(self, code):
        return self.call('Runtime.evaluate', expression=code, awaitPromise=True, returnByValue=True).get('result', {}).get('value')
