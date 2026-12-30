# Release mirror and logging proxy with switchable faults. argv: port dir modefile log
import http.server, os, sys, time
port, root, modefile, log = int(sys.argv[1]), *sys.argv[2:5]
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        mode = open(modefile).read().strip()
        name = self.path.split('/')[-1]
        open(log, 'a').write(f'{time.time():.2f} {mode} {self.path}\n')
        path = os.path.join(root, name)
        if mode == 'hang': time.sleep(400); return
        if mode == '404' or not name.startswith('squeal-') or not os.path.isfile(path):
            self.send_response(404); self.end_headers(); return
        data = open(path, 'rb').read()
        big = name.endswith('.tar.gz')
        if mode == 'corrupt' and big:
            data = bytearray(data); data[len(data)//2] ^= 1; data = bytes(data)
        self.send_response(200); self.send_header('Content-Length', str(len(data))); self.end_headers()
        if mode == 'cut' and big:
            self.wfile.write(data[:len(data)//3]); self.wfile.flush(); self.connection.close(); return
        rate = int(mode.split(':')[1]) if mode.startswith('slow') else 0
        if not rate: self.wfile.write(data); return
        step = rate // 20
        for i in range(0, len(data), step):
            self.wfile.write(data[i:i+step]); time.sleep(.05)
class S(http.server.ThreadingHTTPServer):
    def server_bind(self):  # HTTPServer looks up the host name, which takes many seconds on macOS runners.
        import socketserver; socketserver.TCPServer.server_bind(self); self.server_name, self.server_port = 'localhost', port
S(('127.0.0.1', port), H).serve_forever()
