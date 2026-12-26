"""Facts of the file system and sockets that the Rust code relies on."""
import os, platform, select, socket, tempfile
print(platform.platform())
base = os.path.realpath(tempfile.mkdtemp())
d = base + "/d"; os.mkdir(d); fd = os.open(d, os.O_RDONLY)
print("links of an open folder:", os.fstat(fd).st_nlink)
os.rmdir(d); print("after its deletion:", os.fstat(fd).st_nlink)
os.mkdir(d); os.mkdir(d + "/e"); fd = os.open(d, os.O_RDONLY)
os.rmdir(d + "/e"); os.rmdir(d); print("after deletion, it had a folder:", os.fstat(fd).st_nlink)
f = base + "/f"; fd = os.open(f, os.O_CREAT | os.O_RDWR); os.unlink(f)
print("a deleted file:", os.fstat(fd).st_nlink)
a, b = socket.socketpair(); b.sendall(b"x"); b.close()
p = select.poll(); p.register(a, select.POLLIN)
print("poll of a socket whose peer closed after it wrote:", p.poll(0), "POLLHUP is", select.POLLHUP)
import time
for ms in (5, 25, 100):
    t = time.monotonic()
    for _ in range(20): time.sleep(ms / 1000)
    print(f"a sleep of {ms} ms takes", round((time.monotonic() - t) * 50, 1), "ms")
a, b = socket.socketpair(); b.sendall(b"x"); b.close()
p = select.poll(); p.register(a, 0); print("the same poll with no events asked for:", p.poll(0))
import subprocess
t = time.monotonic()
for _ in range(20): subprocess.run(["/bin/sh", "-c", ":"])
print("start of /bin/sh", round((time.monotonic() - t) * 50, 1), "ms")
t = time.monotonic()
for _ in range(20): subprocess.run(["git", "--version"], capture_output=True)
print("start of git", round((time.monotonic() - t) * 50, 1), "ms")
import fcntl
def tried(name, f):
    try: print(" ", name, "->", f())
    except OSError as e: print(" ", name, "->", e)
for what in ("open", "deleted", "renamed", "deleted and made again"):
    d = base + "/g-" + what.replace(" ", "-"); os.mkdir(d); fd = os.open(d, os.O_RDONLY)
    if what.startswith("deleted"): os.rmdir(d)
    if what == "renamed": os.rename(d, d + "x")
    if what.endswith("again"): os.mkdir(d)
    print("a folder that is", what)
    tried("open .", lambda: os.close(os.open(".", os.O_RDONLY, dir_fd=fd)))
    tried("stat .", lambda: os.stat(".", dir_fd=fd).st_nlink)
    tried("stat ..", lambda: os.stat("..", dir_fd=fd).st_nlink)
    tried("list", lambda: os.listdir(fd))
    tried("make a file", lambda: os.close(os.open("x", os.O_CREAT | os.O_RDWR, dir_fd=fd)))
    if platform.system() == "Darwin": tried("F_GETPATH", lambda: fcntl.fcntl(fd, 50, b"\0" * 1024).split(b"\0")[0][-24:])
def ends(how):
    a, b = socket.socketpair(); b.sendall(b"x"); a.recv(1)
    if how == "close": b.close()
    if how == "half": b.shutdown(socket.SHUT_WR)
    out = []
    for ev in (0, select.POLLIN, select.POLLOUT, select.POLLHUP):
        p = select.poll(); p.register(a, ev); out.append((ev, [r for _, r in p.poll(0)]))
    print("peer", how, out); return b
keep = [ends(h) for h in ("stays", "half", "close")]
