"""Follows the stores from outside: every committed write-ahead-log frame, and who holds each write lock.

The daemon checks its schema at each transaction, so a trigger that counts rows would stop it. The log has every
committed page anyway, the same way for each version. Usage: recorder.py <store folder> <out folder> <stop file>"""
import json, os, struct, sys, time
from pathlib import Path

STORES = ('store', 'code', 'lint')
PAGE, FRAME, WRITER = 4096, 4096 + 24, 120      # byte 120 of the -shm file is SQLite's write lock
EVERY = .01
BLOCK = struct.Struct('<QBII')                  # time, store, generations not seen whole, frames


def head(raw):
    """(generation, committed frames) from the log's index, or None while it is being written."""
    if len(raw) < 96 or raw[:48] != raw[48:96] or not raw[12]:
        return None
    return raw[32:40], struct.unpack_from('=I', raw, 16)[0]


def signature(folder):
    """Changes with every commit to any store."""
    out = []
    for name in STORES:
        try:
            with open(folder / f'{name}.sqlite-shm', 'rb') as f:
                out.append(head(f.read(96)))
        except OSError:
            out.append(None)
    return out


def apart(old, new):
    """Pages committed from one signature to another. A log that began again counts as many."""
    return sum(b[1] - a[1] if a and b and a[0] == b[0] else 0 if a == b else 1000 for a, b in zip(old, new))


class Log:
    def __init__(self, folder, out, number, name):
        self.db, self.out, self.number, self.name = folder / f'{name}.sqlite', out, number, name
        self.wal = self.shm = None
        self.id = self.generation = None
        self.read = self.lost = 0
        self.based = False

    def open(self):
        paths = [Path(f'{self.db}{x}') for x in ('-wal', '-shm')]
        try:
            found = tuple(p.stat().st_ino for p in paths)
            if found == self.id:
                return True
            files = [open(p, 'rb', buffering=0) for p in paths]
        except OSError:
            return self.wal is not None         # the last connection closed; what is open still reads
        self.wal, self.shm = files
        self.id, self.generation, self.read = found, None, 0
        return True

    def frames(self, first, count, to):
        """Whole transactions of this generation from frame `first`, at most `count`."""
        raw = os.pread(self.wal.fileno(), count * FRAME, 32 + first * FRAME)
        good = 0
        for n in range(len(raw) // FRAME):
            at = n * FRAME
            if raw[at + 8:at + 16] != self.generation:
                break
            if raw[at + 4:at + 8] != b'\0\0\0\0':
                good = n + 1
        if good:
            to.write(BLOCK.pack(time.monotonic_ns(), self.number, self.lost, good))
            to.write(raw[:good * FRAME])
            self.lost = 0
        return good

    def follow(self, to):
        if not self.open():
            return
        now = head(os.pread(self.shm.fileno(), 96, 0))
        if now is None:
            return
        if not self.based:
            self.based = True
            (self.out / f'{self.name}.base').write_bytes(self.db.read_bytes())
        generation, last = now
        if generation != self.generation:
            if self.generation is not None:     # the end of the old log stays in the file until it is written over
                self.frames(self.read, 20000, to)
                step = int.from_bytes(generation[:4], 'big') - int.from_bytes(self.generation[:4], 'big')
                # The number goes up by one for each new log. A log that was deleted starts at any number.
                self.lost += step - 1 if 0 < step < 1000 else 0
            self.generation, self.read = generation, 0
        if last > self.read:
            self.read += self.frames(self.read, last - self.read, to)


def holders(text, stores):
    out = set()
    for line in text.splitlines():
        x = line.split()                        # 7: POSIX ADVISORY WRITE 4242 08:01:131075 120 120
        if len(x) == 8 and x[3] == 'WRITE' and x[1] in ('POSIX', 'OFDLCK') and int(x[6]) <= WRITER:
            store = stores.get(int(x[5].split(':')[-1]))
            if store and (x[7] == 'EOF' or int(x[7]) >= WRITER):
                out.add((store, int(x[4])))
    return out


def main(folder, out, stop):
    logs = [Log(folder, out, i, name) for i, name in enumerate(STORES)]
    held, holds = {}, []
    with open(out / 'frames.bin', 'wb', buffering=1 << 20) as to:
        while not stop.exists():
            for log in logs:
                log.follow(to)
            now = time.monotonic_ns()
            with open('/proc/locks') as f:
                writers = holders(f.read(), {log.id[1]: log.name for log in logs if log.id})
            for key in [k for k in held if k not in writers]:
                holds.append((key[0], *held.pop(key)))
            for key in writers:
                held[key] = (held.get(key, (now,))[0], now)
            time.sleep(EVERY)
    holds += [(k[0], *v) for k, v in held.items()]
    (out / 'locks.json').write_text(json.dumps(holds))


if __name__ == '__main__':
    main(*map(Path, sys.argv[1:4]))
