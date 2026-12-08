# a stand-in sway IPC socket (argv[1]): GET_OUTPUTS (3) answers a pretty-printed list of an
# external and a built-in output, RUN_COMMAND (0) is appended to /tmp/fakesway.log and
# answered success
import os, socket, struct, sys, threading
p = sys.argv[1]
if os.path.exists(p): os.unlink(p)
s = socket.socket(socket.AF_UNIX); s.bind(p); s.listen(5)
OUT = b'[\n  {\n    "name": "HDMI-A-1",\n    "active": true\n  },\n  {\n    "name": "eDP-1",\n    "active": true\n  }\n]\n'
def reply(c, body):
    c.sendall(b"i3-ipc" + struct.pack("<II", len(body), 0) + body)
def serve(c):
    while True:
        h = c.recv(14, socket.MSG_WAITALL)
        if len(h) < 14: return
        n, t = struct.unpack("<II", h[6:14])
        pl = c.recv(n, socket.MSG_WAITALL) if n else b""
        if t == 3: reply(c, OUT)
        elif t == 0:
            open("/tmp/fakesway.log", "ab").write(pl + b"\n")
            reply(c, b'[\n  {\n    "success": true\n  }\n]\n')
while True:
    c, _ = s.accept()
    threading.Thread(target=serve, args=(c,), daemon=True).start()
