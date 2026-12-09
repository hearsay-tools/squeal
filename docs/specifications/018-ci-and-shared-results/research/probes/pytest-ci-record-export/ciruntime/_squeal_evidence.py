"""Throwaway probe (topic pytest-ci-record-export, question 4). Not product code.

Read-time input evidence for Python processes through `sys.addaudithook`,
written in the line format `src/runners/ci-runtime/evidence.cjs` writes and
`src/core/ci/inputs.ts` `readRecorded` reads:

- `open` for reading: the file's git blob id now (`null`: no file).
- `open` for writing (mode `w`, `a`, `x`, `+`, or write flags): `w` the path,
  and its directory's listing path.
- `os.listdir` / `os.scandir`: the directory's names hash now (`namesHash`).
- `os.remove`, `os.rmdir`, `os.rename`, `os.mkdir`, `os.truncate`,
  `os.symlink`, `os.link`, `os.utime`, `os.chmod`, `shutil.copyfile`,
  `shutil.rmtree` (as `t`), `shutil.move`: `w` (or `t`) the paths named.
- `subprocess.Popen` with an `env` that lacks `SQUEAL_PROBE_CI`: `t` the root
  (the child withholds its reads, as `children.cjs` treats a Node child).
- With `SQUEAL_PROBE_CANDIDATES=1`: on every import statement (a wrapped
  `builtins.__import__`, cached modules included), the content or absence of
  `<location>/<name>.py` and `<location>/<name>/__init__.py` in each search
  location of each dotted prefix, as spec 007 D4's candidates; once per path
  per process.

Only paths under `SQUEAL_PYTEST_ROOT` are written, relative with `/`; a
listing path ends in `/` (`./` the root). One line per event, appended with
one `os.write`. Counts and time spent inside the hook go to a final `o` line.
"""

import hashlib
import os
import sys
import threading
import time

_local = threading.local()


def install(ci_dir):
    root = os.path.realpath(os.environ.get("SQUEAL_PYTEST_ROOT", os.getcwd()))
    inside = os.path.join(root, "")
    out_dir = os.path.join(ci_dir, "evidence")
    os.makedirs(out_dir, exist_ok=True)
    out = os.path.join(out_dir, f"{os.getpid()}-py.ndjson")
    fd = os.open(out, os.O_WRONLY | os.O_APPEND | os.O_CREAT, 0o600)
    stats = {"ms": 0.0, "events": 0}
    hashed = {}
    import json

    def rel(path):
        try:
            if isinstance(path, int):
                return None
            p = os.fsdecode(os.fspath(path))
            real = os.path.realpath(p)
        except Exception:
            return None
        if real == root:
            return ""
        if not real.startswith(inside):
            return None
        r = real[len(inside):]
        if r == ".git" or r.startswith(".git/") or "/.venv/" in f"/{r}/":
            return None
        return r

    def blob(real):
        try:
            st = os.stat(real)
        except FileNotFoundError:
            return None
        except NotADirectoryError:
            return None
        except OSError:
            return "?"
        if not os.path.isfile(real):
            return None
        sig = (st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns)
        known = hashed.get(real)
        if known and known[0] == sig and time.time() - st.st_mtime > 2:
            return known[1]
        with open(real, "rb") as f:  # the guard keeps this open out of the hook
            data = f.read()
        h = hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest()
        hashed[real] = (sig, h)
        return h

    def names_hash(real):
        try:
            names = sorted(os.listdir(real))
        except OSError:
            return hashlib.sha1(b"\0absent").hexdigest()
        return hashlib.sha1("\0".join(names).encode("utf-8", "surrogateescape")).hexdigest()

    def emit(record):
        os.write(fd, (json.dumps(record) + "\n").encode())

    def listing(r):
        return "./" if r == "" else r + "/"

    def written(*paths, tree=False):
        rs = [r for r in (rel(p) for p in paths) if r is not None]
        if not rs:
            return
        lines = {"t" if tree else "w": rs}
        parents = sorted({listing(os.path.dirname(r)) for r in rs})
        lines.setdefault("w", [])
        lines["w"] = [*lines["w"], *parents]
        emit(lines)

    WRITE_FLAGS = os.O_WRONLY | os.O_RDWR | os.O_CREAT | os.O_TRUNC | os.O_APPEND

    def hook(event, args):
        if getattr(_local, "busy", False):
            return
        if event not in HANDLED:
            return
        _local.busy = True
        start = time.perf_counter()
        try:
            stats["events"] += 1
            if event == "open":
                path, mode, flags = args
                r = rel(path) if path is not None else None
                if r is None:
                    return
                writes = (mode is not None and any(c in str(mode) for c in "wax+")) or (
                    mode is None and isinstance(flags, int) and flags & WRITE_FLAGS
                )
                if writes:
                    written(path)
                else:
                    value = blob(os.path.realpath(os.fsdecode(os.fspath(path))))
                    if value != "?":
                        emit({"e": {r: value}})
            elif event in ("os.listdir", "os.scandir"):
                path = args[0] if args else "."
                if path is None or isinstance(path, int):
                    return
                r = rel(path)
                if r is None:
                    return
                emit({"e": {listing(r): names_hash(os.path.realpath(os.fsdecode(os.fspath(path))))}})
            elif event in ("os.remove", "os.rmdir", "os.mkdir", "os.truncate", "os.utime", "os.chmod"):
                written(args[0])
            elif event in ("os.rename", "os.link", "os.symlink", "shutil.copyfile", "shutil.move", "shutil.copytree"):
                written(args[0] if event in ("os.rename", "shutil.move") else None, args[1])
            elif event == "shutil.rmtree":
                written(args[0], tree=True)
            elif event == "subprocess.Popen":
                env = args[3] if len(args) > 3 else None
                if env is not None and "SQUEAL_PROBE_CI" not in env and b"SQUEAL_PROBE_CI" not in env:
                    emit({"t": [""]})
        except Exception:
            pass
        finally:
            stats["ms"] += (time.perf_counter() - start) * 1000
            _local.busy = False

    HANDLED = {
        "open", "os.listdir", "os.scandir", "os.remove", "os.rmdir", "os.mkdir", "os.truncate",
        "os.utime", "os.chmod", "os.rename", "os.link", "os.symlink", "shutil.copyfile",
        "shutil.move", "shutil.copytree", "shutil.rmtree", "subprocess.Popen",
    }

    if os.environ.get("SQUEAL_PROBE_CANDIDATES") == "1":
        _probe_candidates(rel, blob, emit)

    import atexit

    def last():
        _local.busy = True
        emit({"o": round(stats["ms"], 3), "n": stats["events"]})

    atexit.register(last)
    sys.addaudithook(hook)


def _probe_candidates(rel, blob, emit):
    import builtins
    import importlib

    original = builtins.__import__
    probed = set()

    def probe(path):
        if path in probed:
            return
        probed.add(path)
        r = rel(path)
        if r is None:
            return
        value = blob(path)
        if value != "?":
            emit({"e": {r: value}})

    def names(name, globals, fromlist, level):
        if level:
            package = (globals or {}).get("__package__") or ""
            try:
                name = importlib._bootstrap._resolve_name(name, package, level) if name else package
            except Exception:
                return []
        out = [name] if name else []
        for item in fromlist or ():
            if isinstance(item, str) and item != "*" and name:
                out.append(name + "." + item)
        return out

    def candidates(fullname):
        parts = fullname.split(".")
        for i, tail in enumerate(parts):
            if i == 0:
                locations = list(sys.path)
            else:
                parent = sys.modules.get(".".join(parts[:i]))
                locations = list(getattr(parent, "__path__", None) or [])
            for location in locations:
                if not isinstance(location, str):
                    continue
                location = location or os.getcwd()
                probe(os.path.join(location, tail + ".py"))
                probe(os.path.join(location, tail, "__init__.py"))

    def wrapped(name, globals=None, locals=None, fromlist=(), level=0):
        try:
            return original(name, globals, locals, fromlist, level)
        finally:
            # Also when the import fails: `try: import x_fast except ImportError`.
            if not getattr(_local, "busy", False):
                _local.busy = True
                try:
                    for full in names(name, globals, fromlist, level):
                        candidates(full)
                except Exception:
                    pass
                finally:
                    _local.busy = False

    builtins.__import__ = wrapped
