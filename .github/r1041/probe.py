"""Independent probes for 032-1034. One project at a time, base beside head."""
import json, os, random, shutil, signal, sqlite3, subprocess as sp, sys, threading, time, traceback
from collections import Counter
from pathlib import Path

HERE = Path(os.environ["GITHUB_WORKSPACE"])
OUT = HERE / "evidence"; OUT.mkdir(exist_ok=True)
WORK = Path(os.environ.get("RUNNER_TEMP", "/tmp")) / "p"; WORK.mkdir(exist_ok=True)
TOOLS = HERE / "tools"; NODE = shutil.which("node"); PY = str(TOOLS / "venv/bin/python")
MODE, RUNNER, SHARD, REPS = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]); COVER = "cov" in sys.argv[5:]
EXT = {"pytest": "py", "vitest": "mjs", "node": "mjs", "jest": "cjs"}[RUNNER]
GIT = {f"GIT_{a}_{b}": v for a in ("AUTHOR", "COMMITTER") for b, v in (("NAME", "r"), ("EMAIL", "r@example.test"))}


def lines(p):
    try:
        text = p.read_text()
    except OSError:
        return []
    return [json.loads(s) for s in text[: text.rfind("\n") + 1].splitlines() if s]


class Tail:
    """Only the new rows of the trace, cheap enough to ask every 2 ms."""
    def __init__(self, p): self.p, self.at, self.rows, self.rest = p, 0, [], ""
    def more(self):
        try:
            with open(self.p) as f:
                f.seek(self.at); text = f.read(); self.at = f.tell()
        except OSError:
            return []
        text = self.rest + text; cut = text.rfind("\n") + 1; self.rest = text[cut:]
        new = [json.loads(s) for s in text[:cut].splitlines() if s]
        self.rows += new
        return new


class P:
    def __init__(self, version, name, seed, count=240, copy=None, long=True, dep=0, big=0):
        self.v, self.n, self.name = version, count, name
        if "-" not in name: P.last = self
        self.d = WORK / version / name; shutil.rmtree(self.d, ignore_errors=True)
        self.w = self.d / "w"; self.d.mkdir(parents=True); (self.d / "tmp").mkdir()
        self.bin = HERE / "binaries" / version / "squeal"; self.trace = self.d / "trace.jsonl"
        self.env = {**os.environ, **GIT, "SQUEAL_RUNNER_HOST": str(HERE / "binaries" / version / "dist/cli/squeal.mjs"),
                    "PROBE_TRACE": str(self.trace), "PROBE_CONFIG": "1", "PYTHONDONTWRITEBYTECODE": "1", "TMPDIR": str(self.d / "tmp")}
        rng = random.Random(seed)
        self.ms = [rng.choice([2, 5, 10, 20, 40, 80, 150, 300]) if long else 3 for _ in range(count)]
        self.dep, self.big = dep, big
        if copy:
            shutil.copytree(copy.w, self.w, ignore=shutil.ignore_patterns(".git", "node_modules", "__pycache__", ".pytest_cache", ".scratch"))
            self.ms, self.dep = copy.ms, copy.dep
        else:
            for f in ("src", "tests", "data", "box"):
                (self.w / f).mkdir(parents=True)
            (self.w / "package.json").write_text(json.dumps({"name": "x", "version": "1.0.0", "private": True}))
            (self.w / ".gitignore").write_text("node_modules\n.scratch/\n__pycache__/\n.pytest_cache/\n")
            for n in range(count):
                self.module(n, 1); self.data(n, 1); (self.w / f"box/{n}").mkdir(); (self.w / f"box/{n}/keep").write_text("k")
                self.test(n)
            self.config(1)
        (self.w / ".scratch").mkdir(exist_ok=True)
        self.packages()

    def packages(self):
        nm = self.w / "node_modules"
        if not self.dep:
            nm.symlink_to(TOOLS / "node_modules"); return
        nm.mkdir()
        for e in (TOOLS / "node_modules").iterdir():
            if e.name not in ("dep", ".package-lock.json", ".modules.yaml", ".pnpm-workspace-state-v1.json"): (nm / e.name).symlink_to(e)
        self.install(1)

    def install(self, v, root=False):
        nm = self.w / "node_modules"; new = nm / ".dep-new"; shutil.rmtree(new, ignore_errors=True); new.mkdir()
        (new / "package.json").write_text(json.dumps({"name": "dep", "version": f"{v}.0.0", "main": "index.js"}))
        (new / "index.js").write_text(f"module.exports={v};\n")
        if (nm / "dep").exists(): (nm / "dep").rename(nm / f".dep-old")
        new.rename(nm / "dep"); shutil.rmtree(nm / ".dep-old", ignore_errors=True)
        lock = {"name": "x", "lockfileVersion": 3, "packages": {"node_modules/dep": {"version": f"{v}.0.0", "integrity": f"sha512-{v}"}}}
        (nm / ".package-lock.json").write_text(json.dumps(lock))
        if root: (self.w / "package-lock.json").write_text(json.dumps(lock))

    def path(self, n): return f"tests/test_{n:03}.py" if RUNNER == "pytest" else f"tests/t{n:03}.test.{EXT}"
    def module(self, n, v):
        text = {"py": f"N = {v}\n", "mjs": f"export const N={v};\n", "cjs": f"exports.N={v};\n"}[EXT]
        (self.w / f"src/mod_{n:03}.{EXT}").write_text(text)
    def data(self, n, v): (self.w / f"data/d{n}.json").write_text(str(v))
    def spoil(self, n, v):
        self.module(n, v) if RUNNER in ("node", "pytest") else self.data(n, v)
    def new(self, n, on):
        f = self.w / f"box/{n}/new"
        f.write_text("x") if on else f.unlink(missing_ok=True)
    def config(self, v):
        """`v` other than 1 fails every test that looks at it (a tenth of them)."""
        c = {"vitest": {"exclude": ["**/*"]}, "runner": {"tierSize": 4}, "baseline": {"onStart": "lookup-then-run-missing"}, "coverage": {"enabled": COVER}}
        if RUNNER == "vitest":
            c["vitest"] = {}
            (self.w / "vitest.config.mjs").write_text(f"export default {{define:{{CFG:'{v}'}},test:{{cache:false,include:['tests/*.test.mjs'],minWorkers:1,maxWorkers:4}}}};\n")
        if RUNNER == "node":
            c["nodeTest"] = [{"name": "app", "node": NODE, "include": ["tests/*.test.mjs"], "env": {"CFG": str(v)}}]
        if RUNNER == "jest":
            c["jest"] = [{"name": "app", "config": "jest.config.cjs", "include": ["tests/*.test.cjs"]}]
            (self.w / "jest.config.cjs").write_text(f"module.exports={{testEnvironment:'node',testMatch:['<rootDir>/tests/*.test.cjs'],globals:{{CFG:{v}}},cache:false}};\n")
        if RUNNER == "pytest":
            c["pytest"] = [{"name": "app", "python": PY, "include": ["tests/test_*.py"], "batchSize": 1}]
            (self.w / "pytest.ini").write_text(f"[pytest]\ncfg = {v}\n")
            (self.w / "conftest.py").write_text("def pytest_addoption(parser):\n    parser.addini('cfg', 'x', default='1')\n")
        (self.w / "squeal.config.json").write_text(json.dumps(c))
    def test(self, n, want=1):
        ms, cfg, own = self.ms[n], n % 10 == 3, n % 7 == 0 and not os.environ.get("NO_OWN")
        dep = self.dep and n % 5 == 0
        if RUNNER == "pytest":
            text = f"""import json, os, time
from src.mod_{n:03} import N
def tell(phase, ok=None):
    with open(os.environ['PROBE_TRACE'], 'a') as f: f.write(json.dumps(dict(id={n}, phase=phase, at=time.time_ns() // 1000, ok=ok)) + '\\n')
def test_it(request):
    tell('start')
    time.sleep({ms / 1000})
    ok = N == {want} and open('data/d{n}.json').read() == '1' and sorted(os.listdir('box/{n}')) == ['keep']
    ok = ok and not os.path.exists('src/maybe-{n}.json'){" and request.config.getini('cfg') == '1'" if cfg else ""}
    open('.scratch/own-{n}', 'w').write('x')
    {f"open('own-{n}.tmp', 'w').write('x'); os.unlink('own-{n}.tmp')" if own else "pass"}
    {f"ok = ok != os.path.exists('.scratch/flip-{n}')" if MODE == "guard" else "pass"}
    tell('end', ok)
    assert ok
"""
        else:
            esm = EXT == "mjs"
            head = {"vitest": "import {it as test} from 'vitest';import fs from 'node:fs';", "node": "import test from 'node:test';import fs from 'node:fs';", "jest": "const fs=require('node:fs');"}[RUNNER]
            head += f"import {{N}} from '../src/mod_{n:03}.mjs';" if esm else f"const {{N}}=require('../src/mod_{n:03}.cjs');"
            if dep: head += "import dep from 'dep';" if esm else "const dep=require('dep');"
            look = {"node": "process.env.CFG==='1'", "vitest": "CFG===1", "jest": "CFG===1"}[RUNNER]
            text = head + f"""
const tell=(phase,ok=null)=>fs.appendFileSync(process.env.PROBE_TRACE,JSON.stringify({{id:{n},phase,at:Math.round((performance.timeOrigin+performance.now())*1000),ok}})+'\\n');
test('t{n}',async()=>{{tell('start');await new Promise(r=>setTimeout(r,{ms}));
{f"for(let i=0;i<{self.big};i++)await new Promise(r=>process.stdout.write('X'.repeat(1<<20)+String.fromCharCode(10),r));" if self.big else ""}
let ok=N==={want}&&fs.readFileSync('data/d{n}.json','utf8')==='1'&&fs.readdirSync('box/{n}').join()==='keep'&&!fs.existsSync('src/maybe-{n}.json'){'&&' + look if cfg else ''}{'&&dep===2' if dep else ''};
fs.writeFileSync('.scratch/own-{n}','x');{f"fs.writeFileSync('own-{n}.tmp','x');fs.unlinkSync('own-{n}.tmp');" if own else ""}
{f"if(fs.existsSync('.scratch/flip-{n}'))ok=!ok;" if MODE=="guard" and RUNNER=="node" else ""}
tell('end',ok);if(!ok)throw Error('wrong {n}');}});
"""
        (self.w / self.path(n)).write_text(text)

    def sh(self, *a, timeout=120, input=None):
        t = time.time_ns() // 1000
        r = sp.run([str(x) for x in a], cwd=self.w, env=self.env, capture_output=True, text=True, timeout=timeout, input=input)
        return {"exit": r.returncode, "out": r.stdout, "err": r.stderr, "begin": t, "end": time.time_ns() // 1000}
    def git(self, *a):
        r = self.sh("git", *a); assert r["exit"] == 0, (a, r); return r
    def init(self): self.git("init", "-q", "-b", "main"); self.git("add", "-A"); self.git("commit", "-qm", "f")
    def cli(self, *a, **k): return self.sh(self.bin, *a, **k)
    def start(self):
        r = self.cli("start"); assert r["exit"] == 0, r
    def stop(self): return self.cli("stop", timeout=60)
    def hook(self, event):
        name = {"SessionStart": "session-start", "UserPromptSubmit": "user-prompt-submit", "PostToolUse": "post-tool-batch"}[event]
        return self.cli("hook", "claude-code", name, timeout=60, input=json.dumps({"cwd": str(self.w), "session_id": self.name, "hook_event_name": event, "source": "startup", "prompt": "go"}))
    def q(self, sql):
        db = self.w / ".git/squeal/store.sqlite"
        if not db.exists(): return []
        c = sqlite3.connect(f"file:{db}?mode=ro", uri=True, timeout=2)
        try: return c.execute(sql).fetchall()
        except sqlite3.Error: return []
        finally: c.close()
    def rows(self): return self.q("select c.test_path,k.outcome,k.validity from known_states k join checks c on c.id=k.check_id where c.kind='test'")
    def settled(self, end, quiet=1.5, idle=1e9):
        """The results once all are there; None at the end, or when nothing at all has moved for `idle` seconds."""
        last, since = None, time.monotonic()
        while time.monotonic() < end:
            rows = sorted(self.rows()); ends = self.trace.stat().st_size if self.trace.exists() else 0
            if (rows, ends) != last: last, since = (rows, ends), time.monotonic()
            if len(rows) == self.n and time.monotonic() - since > quiet and all(r[2] == "current" for r in rows):
                s = self.cli("status", "--wait", "60000", "--json", "--full", timeout=90)
                try: counts = json.loads(s["out"])
                except ValueError: counts = {}
                phases = counts.get("testFilesByPhase", {})
                if counts.get("testFileCounts", {}).get("current") == self.n and not phases.get("running") and not phases.get("queued") and sorted(self.rows()) == rows:
                    return {r[0]: r[1] for r in rows}
            if time.monotonic() - since > idle: return None
            time.sleep(0.05)
        return None
    def settle(self, limit=300, quiet=1.5):
        got = self.settled(time.monotonic() + limit, quiet, 75)
        if got is not None: return got
        rows = self.rows(); have = {r[0] for r in rows}; lost = [self.path(n) for n in range(self.n) if self.path(n) not in have] + [r[0] for r in rows if r[2] != "current"]
        db = self.w / ".git/squeal"; logs = sorted(db.rglob("daemon-*.log")) + sorted(self.d.rglob("daemon-*.log")); keep = OUT / f"stuck-{RUNNER}-{self.v}-{self.name}"; shutil.rmtree(keep, ignore_errors=True); keep.mkdir()
        for i, f in enumerate(dict.fromkeys(logs)): shutil.copy(f, keep / f"{i}-{f.name}")
        shutil.copy(self.trace, keep / "trace.jsonl")
        try:
            a = sqlite3.connect(f"file:{db / 'store.sqlite'}?mode=ro", uri=True); b = sqlite3.connect(keep / "store.sqlite"); a.backup(b); a.close(); b.close()
        except sqlite3.Error as e: (keep / "store.error").write_text(repr(e))
        (keep / "processes").write_text(sp.run(["ps", "-eo", "pid,ppid,etimes,time,stat,wchan:20,args"], capture_output=True, text=True).stdout)
        self.diag = {"lost": lost[:20], "count": len(lost), "logs": [str(f.name) for f in logs], "now": time.time_ns() // 1000,
            "log": [f.read_text(errors="replace")[-2500:] for f in dict.fromkeys(logs)][:2], "ran": {l: [[x["phase"], x["at"], x["ok"]] for x in lines(self.trace) if self.path(x["id"]) == l][-6:] for l in lost[:3]}}
        t = time.monotonic(); late = self.settled(t + 180); self.diag["by_itself_s"] = round(time.monotonic() - t) if late is not None else None
        # Only now a command, since it could move something itself.
        s = self.cli("status", "--json", "--full"); (keep / "status.json").write_text(s["out"]); (keep / "status.txt").write_text(self.cli("status", "--full")["out"]); j = json.loads(s["out"]) if s["out"].startswith("{") else {}
        for l in lost[:3]: (keep / f"why-{Path(l).name}.txt").write_text(self.cli("why", l)["out"])
        self.diag.update(phases=j.get("testFilesByPhase"), counts=j.get("testFileCounts"))
        if late is None and lost:
            w = self.cli("status", "--wait", "20000", lost[0], timeout=60); self.diag["named"] = [w["exit"], w["out"][-700:]]; self.diag["after_named"] = self.settled(time.monotonic() + 20) is not None
            if not self.diag["after_named"]: self.stop(); self.start(); self.diag["after_restart"] = self.settled(time.monotonic() + 90) is not None
        raise TimeoutError(f"not settled: {len(rows)} rows, {len(lost)} lost, {Counter(r[1:] for r in rows)}")
    def plain(self):
        """The runner itself, on a copy of the tree, without Squeal."""
        c = P(self.v, self.name + "-plain", 0, self.n, copy=self); c.init()
        if self.dep: pass
        if RUNNER == "node":
            c.env["CFG"] = json.loads((c.w / "squeal.config.json").read_text())["nodeTest"][0]["env"]["CFG"]
            cmd = [NODE, "--test", "--test-concurrency=4", *sorted(c.w.glob("tests/*.mjs"))]
        if RUNNER == "vitest": cmd = [NODE, TOOLS / "node_modules/vitest/vitest.mjs", "run"]
        if RUNNER == "jest": cmd = [NODE, TOOLS / "node_modules/jest/bin/jest.js", "--no-cache", "-w", "4"]
        if RUNNER == "pytest": cmd = [PY, "-m", "pytest", "-q"]
        r = c.sh(*cmd, timeout=280)
        got = {c.path(x["id"]): "pass" if x["ok"] else "fail" for x in lines(c.trace) if x["phase"] == "end"}
        assert len(got) == self.n and (r["exit"] == 0) == all(x == "pass" for x in got.values()), (len(got), r["out"][-1500:], r["err"][-800:])
        shutil.rmtree(c.d, ignore_errors=True)
        return got
    def daemon(self):
        for proc in Path("/proc").glob("[0-9]*"):
            try:
                if os.readlink(proc / "exe") == str(self.bin) and b"--serve-live" in (proc / "cmdline").read_bytes(): return int(proc.name)
            except OSError: pass
        return None
    def left(self):
        """Processes that still belong to this project, and what is in its temp folder."""
        found = []
        for proc in Path("/proc").glob("[0-9]*"):
            try:
                cwd = os.readlink(proc / "cwd"); cmd = (proc / "cmdline").read_bytes().replace(b"\0", b" ").decode(errors="replace")
            except OSError: continue
            if int(proc.name) != os.getpid() and (cwd.startswith(str(self.w)) or str(self.w) in cmd): found.append(cmd[:200])
        return {"processes": found, "tmp": sorted(x.name for x in (self.d / "tmp").iterdir())[:20]}
    def close(self):
        try: self.stop()
        except Exception: pass
        pid = self.daemon()
        if pid: os.kill(pid, signal.SIGKILL)
        shutil.rmtree(self.d, ignore_errors=True)


def differ(got, want): return {k: [got.get(k), v] for k, v in want.items() if got.get(k) != v}
def runs(p): return Counter(x["id"] for x in lines(p.trace) if x["phase"] == "end")


def edits(v, seed):
    """Edits through the whole pass. A seventh of the tests is wrong from the start: a
    short repair of these gives passes, and only passes wait for others."""
    rng = random.Random(seed); p = P(v, f"e{seed}", seed); r = {"kind": "edits", "v": v, "seed": seed, "acts": Counter(), "near": 0}
    kinds = {"node": ["module"], "pytest": ["module", "module", "shadow"]}.get(RUNNER, ["module", "data", "new", "maybe"])
    def put(n, kind, good):
        if kind == "module": p.module(n, 1 if good else 0)
        if kind == "data": p.data(n, 1 if good else 0)
        if kind == "new": p.new(n, not good)
        if kind == "shadow":
            d = p.w / f"src/mod_{n:03}"; shutil.rmtree(d, ignore_errors=True)
            if not good: d.mkdir(); (d / "__init__.py").write_text("N = 0\n")
        if kind == "maybe":
            f = p.w / f"src/maybe-{n}.json"; f.unlink(missing_ok=True) if good else f.write_text("{}")
    bad = {n: rng.choice(kinds) for n in rng.sample(range(p.n), p.n // 7)}
    for n in bad: p.ms[n] = max(p.ms[n], 60); p.test(n); put(n, bad[n], False)
    try:
        p.init(); p.start(); tail = Tail(p.trace); began = time.monotonic(); due = []; ended = 0; next_act = 0; cfg = False
        attacks, stop = [], time.monotonic()
        while time.monotonic() - began < (80 if RUNNER == "pytest" else 60):
            now = time.monotonic()
            for x in tail.more():
                n = x["id"]
                if x["phase"] == "start" and n in bad and rng.random() < .75 and len(attacks) < 60:
                    # Right for as long as it reads, wrong again soon after its end.
                    put(n, bad[n], True); attacks.append(n); r["acts"]["repair-" + bad[n]] += 1
                    due.append([None, n, lambda n=n: put(n, bad[n], False) if n in bad else None])
                if x["phase"] == "end":
                    ended += 1
                    for d in due:
                        if d[1] == n and d[0] is None: d[0] = now + rng.choice([0, .005, .02, .05, .1, .3, 1.0])
                    if rng.random() < .10: next_act = min(next_act, now + rng.uniform(0, .05)); r["near"] += 1
            if RUNNER != "vitest" and rng.random() < .02 and len(attacks) < 60:
                # Imported before the test says that it starts: repair some that have not run.
                ran = {x["id"] for x in tail.rows}; wait = [n for n in bad if n not in ran and bad[n] in ("module", "shadow") and n not in attacks]
                for n in wait[:3]:
                    put(n, bad[n], True); attacks.append(n); r["acts"]["repair-ahead"] += 1; due.append([None, n, lambda n=n: put(n, bad[n], False) if n in bad else None])
            for d in [d for d in due if d[0] is not None and d[0] <= now]: d[2](); due.remove(d)
            if ended and now >= next_act:
                n = rng.randrange(p.n); act = rng.choice(["break", "break", "flash", "flash", "repair", "test", "package", "stash", "cfg"])
                next_act = now + rng.uniform(.15, 1.2)
                if n in attacks and act != "repair": continue
                kind = rng.choice(kinds); r["acts"][act] += 1
                if act == "break" and n not in bad: bad[n] = kind; put(n, kind, False)
                elif act == "repair" and bad: 
                    n = rng.choice(list(bad)); put(n, bad.pop(n), True); due = [d for d in due if d[1] != n]
                elif act == "flash" and n not in bad:
                    put(n, kind, False); due.append([now + rng.choice([.002, .02, .1, .4]), n, lambda n=n, kind=kind: None if n in bad else put(n, kind, True)])
                elif act == "test": p.test(n, rng.choice([1, 2])); 
                elif act == "package": (p.w / "package.json").write_text(json.dumps({"name": "x", "version": f"1.0.{ended}", "private": True}))
                elif act == "stash" and not any(d[1] in bad for d in due):
                    (p.w / "note.txt").write_text(str(ended)); p.git("stash", "push", "-qu"); time.sleep(rng.choice([0, .05, .3])); p.git("stash", "pop", "-q")
                elif act == "cfg" and not cfg:
                    cfg = True; p.config(0); due.append([now + rng.choice([.05, .5]), -1, lambda: p.config(1)])
            done = len({x["id"] for x in tail.rows if x["phase"] == "end"})
            if done >= p.n and not due: break
            if ended and done < p.n: stop = now
            if now - stop > 25: 
                break
            time.sleep(.002)
        [d[2]() for d in due]; r["pass_s"] = round(time.monotonic() - began, 1); r["attacks"] = len(attacks)
        one = p.settle(); r["runs"] = sum(runs(p).values()); want = p.plain(); r["wrong"] = differ(one, want); r["fails"] = sum(x == "fail" for x in want.values())
        f = P(v, f"e{seed}-fresh", seed, copy=p); 
        # Saved results of states in between: back to the first commit, and to here again.
        p.git("add", "-A"); p.git("commit", "-qm", "edited", "--allow-empty"); p.git("branch", "edited"); p.git("switch", "-q", "--detach", "HEAD~1")
        two = p.settle(); r["wrong_first"] = differ(two, p.plain()); p.git("switch", "-q", "edited"); r["wrong_again"] = differ(p.settle(), want)
        r["stop"] = p.stop()["exit"]; time.sleep(1); r["left"] = p.left()
        try: f.init(); f.start(); r["wrong_fresh"] = differ(f.settle(), want)
        finally: f.close()
    finally:
        r["store"] = [list(x) for x in p.q("select end_state,count(*) from runs group by end_state")]
        p.close()
    return r


def latency(v, seed, how):
    rng = random.Random(seed); p = P(v, f"l{how}{seed}", seed, count=200); bad = rng.sample(range(p.n), 6); r = {"kind": "latency", "how": how, "v": v, "seed": seed, "ms": []}
    for n in bad: p.spoil(n, 0)
    try:
        p.init(); p.hook("SessionStart"); p.hook("UserPromptSubmit"); p.start(); tail = Tail(p.trace); first, told = {}, {}; end = time.monotonic() + 150
        def look():
            for x in tail.more():
                if x["phase"] == "end" and x["ok"] is False: first.setdefault(x["id"], x["at"])
        if how == "wait":
            for n in bad:
                time.sleep(rng.uniform(.1, 1)); w = p.cli("status", "--wait", "60000", p.path(n), timeout=90); look()
                r.setdefault("waits", []).append({"n": n, "begin": w["begin"], "end": w["end"], "out": w["out"][:300] if (w["end"] - w["begin"]) > 3e6 else ""})
                if n in first: r["ms"].append((w["end"] - max(first[n], w["begin"])) / 1000)
                else: r.setdefault("odd", []).append(w["out"][:600])
        while how != "wait" and len(told) < len(bad) and time.monotonic() < end:
            if how == "hook":
                h = p.hook("PostToolUse"); look()
                for n in bad:
                    if n not in told and p.path(n) in h["out"] and "FAIL" in h["out"]: told[n] = h["end"]; r.setdefault("sample", h["out"][:700])
                time.sleep(rng.uniform(.1, .5))
            else:
                states = {x[0]: x[1] for x in p.rows()}; now = time.time_ns() // 1000; look()
                for n in bad:
                    if n not in told and states.get(p.path(n)) == "fail": told[n] = now
                time.sleep(.005)
        look(); r["ms"] += [(told[n] - first[n]) / 1000 for n in bad if n in told and n in first]; r["untold"] = [n for n in bad if how != "wait" and n not in told]
        p.settle(); xs = lines(p.trace)
        for w in r.get("waits", []): w["runs"] = [[x["phase"], x["at"]] for x in xs if x["id"] == w["n"]]
        r["last_first"] = max({x["id"]: x["at"] for x in reversed(xs) if x["phase"] == "end"}.values()); r["pass_s"] = (max(x["at"] for x in xs) - min(x["at"] for x in xs)) / 1e6; r["runs"] = sum(runs(p).values())
    finally: p.close()
    return r


def longwait(v, seed, count, how="status"):
    """Named waits one after another in a long pass: how long after the end of its own runs does each return?"""
    rng = random.Random(seed); p = P(v, f"w{seed}", seed, count=count); bad = rng.sample(range(p.n), 30); r = {"kind": "longwait", "by": how, "how": str(count), "v": v, "seed": seed, "waits": []}
    for n in bad[:15]: p.spoil(n, 0)
    try:
        p.init(); p.start(); tail = Tail(p.trace); t = time.monotonic()
        for n in rng.sample(bad, 30):
            time.sleep(rng.uniform(.1, 1)); w = p.cli(*(["status", "--wait", "120000", p.path(n)] if how == "status" else ["run", "tests", p.path(n), "--wait", "120000"]), timeout=150); tail.more()
            done = len({x["id"] for x in tail.rows if x["phase"] == "end"}); mine = [x["at"] for x in tail.rows if x["id"] == n and x["phase"] == "end" and x["at"] < w["end"]]
            r["waits"].append({"n": n, "bad": n in bad[:15], "took": round((w["end"] - w["begin"]) / 1e6, 2), "after_first": round((w["end"] - max(mine[0], w["begin"])) / 1e6, 2) if mine else None,
                "after_last": round((w["end"] - max(mine[-1], w["begin"])) / 1e6, 2) if mine else None, "done": done, "exit": w["exit"]})
            if done >= p.n or time.monotonic() - t > 150: break
        while len({x["id"] for x in tail.rows if x["phase"] == "end"}) < p.n and time.monotonic() - t < 170: time.sleep(.1); tail.more()
        r["pass_s"] = round((max(x["at"] for x in tail.rows) - min(x["at"] for x in tail.rows)) / 1e6, 1); r["done"] = len({x["id"] for x in tail.rows if x["phase"] == "end"})
    finally: p.close()
    return r


def guard(v, seed):
    """Every single answer against the truth of its own moment, while runs that ended wait for their save."""
    rng = random.Random(seed); p = P(v, f"g{seed}", seed, count=150 if RUNNER == "pytest" else 400); mu = threading.Lock(); stop = threading.Event(); flips = RUNNER in ("node", "pytest")
    r = {"kind": "guard", "v": v, "seed": seed, "wrong": [], "asked": Counter(), "exits": Counter(), "late": Counter(), "polls": Counter()}
    now = lambda: time.time_ns() // 1000
    good = {n: True for n in range(p.n)}; when = {n: [(0, True)] for n in range(p.n)}; busy = Counter(); asks = []; ended = {}; whole = [None]
    def put(n, g):
        """The state of the file between the two times can be either."""
        with mu: when[n].append((now(), None))
        p.spoil(n, 1 if g else 0); good[n] = g
        with mu: when[n].append((now(), g))
    def was(n, g, a, b):
        with mu: t = list(when[n])
        return any(x[1] in (None, g) and x[0] <= b and (i + 1 == len(t) or t[i + 1][0] >= a) for i, x in enumerate(t))
    def wrong(what, **k): r["wrong"].append({"what": what, **k}) if len(r["wrong"]) < 12 else None
    def ask():
        me = random.Random(rng.random())
        while not stop.is_set():
            with mu: item = asks.pop(0) if asks else None
            if not item: time.sleep(.003); continue
            n, why = item; how = me.choice(["wait", "wait", "wait", "look", "run"]); a = p.path(n)
            args = {"wait": ("status", "--wait", "20000", a), "look": ("status", a), "run": ("run", "tests", a, "--wait", "20000")}[how]
            try: w = p.cli(*args, timeout=60)
            except Exception as e: wrong("no answer", n=n, why=why, how=how, e=repr(e)[:200]); w = None
            if w:
                r["asked"][why + "/" + how] += 1; r["exits"][f"{how}/{w['exit']}"] += 1
                if w["exit"] in (0, 1) and not was(n, w["exit"] == 0, w["begin"], w["end"]):
                    wrong("verdict", n=n, why=why, how=how, exit=w["exit"], begin=w["begin"], end=w["end"], states=when[n][-6:], runs=[[x["phase"], x["at"], x["ok"]] for x in lines(p.trace) if x["id"] == n][-6:], out=w["out"][-700:])
            busy[n] -= 1
    def poll():
        """Counts of the whole project, and what it calls a current failure."""
        while not stop.is_set():
            s = p.cli("status", "--json", "--full", *(["--wait", "400"] if rng.random() < .3 else []), timeout=60)
            try: j = json.loads(s["out"])
            except ValueError: r["polls"]["none"] += 1; continue
            r["polls"]["all"] += 1; done = {x["id"] for x in lines(p.trace) if x["phase"] == "end" and x["at"] <= s["end"]}; c = j.get("testFileCounts", {}).get("current", 0)
            if c > len(done): wrong("more current files than have run", current=c, done=len(done))
            if j.get("wait", {}).get("outcome") == "quiet" and len(done) < p.n: wrong("quiet before the pass has ended", done=len(done))
            for f in j.get("knownFailures", []):
                a = (f.get("check") or {}).get("testPath"); n = next((n for n in range(p.n) if p.path(n) == a), None)
                if n is not None and f.get("validity") == "current" and not was(n, False, s["begin"] - 3000000, s["end"]): wrong("an old failure is called current", n=n, states=when[n][-4:], begin=s["begin"])
            time.sleep(.1)
    def hook():
        while not stop.is_set():
            h = p.hook(rng.choice(["PostToolUse", "PostToolUse", "UserPromptSubmit"])); r["polls"]["hooks"] += 1
            for line in h["out"].replace("\\n", "\n").splitlines():
                for word, g in (("RESOLVED", True), ("FAIL", False)):
                    if word not in line: continue
                    for n in range(p.n):
                        if p.path(n) in line:
                            r["polls"][word] += 1
                            if not was(n, g, h["begin"] - 5000000, h["end"]): wrong("hook " + word, n=n, line=line[:300], states=when[n][-4:], begin=h["begin"])
            time.sleep(.3)
    for n in rng.sample(range(p.n), p.n // 6): put(n, False)
    crew = [threading.Thread(target=f, daemon=True) for f in (ask, ask, ask, poll, hook)]
    try:
        p.init(); p.hook("SessionStart"); p.hook("UserPromptSubmit"); p.start(); tail = Tail(p.trace); t = time.monotonic(); due = []; [c.start() for c in crew]
        def want(n, why):
            with mu:
                if len(asks) < 3: asks.append((n, why)); return True
            busy[n] -= 1; return False
        while time.monotonic() - t < 120:
            for x in tail.more():
                n = x["id"]
                if x["phase"] != "end" or busy[n]: continue
                ended[n] = x["ok"]; k = rng.random()
                if k < .12: busy[n] += 1; want(n, "ended " + ("green" if x["ok"] else "red"))
                elif k < .45: busy[n] += 1; due.append([time.monotonic() + rng.choice([0, 0, .005, .02, .05, .2]), n])
            for d in [d for d in due if d[0] <= time.monotonic()]:
                due.remove(d); n = d[1]; put(n, not good[n]); want(n, "broken while held" if not good[n] else "repaired after red")
            if rng.random() < .004:
                n = rng.randrange(p.n)
                if n not in ended and not busy[n]: busy[n] += 1; want(n, "queued")
            if len({x["id"] for x in tail.rows if x["phase"] == "end"}) >= p.n: break
            time.sleep(.002)
        r["first_s"] = round(time.monotonic() - t, 1); t = time.monotonic()
        while (asks or +busy) and time.monotonic() - t < 60: time.sleep(.05)
        first = p.settle(); r["wrong_first"] = {k: x for k, x in first.items() if (x == "pass") != good[int("".join(c for c in k.split("/")[1][:8] if c.isdigit())[:3])]}
        if flips:
            # The same keys, other results: what a look at the old result would tell.
            some = rng.sample(range(p.n), p.n // 5); [(p.w / f".scratch/flip-{n}").write_text("x") for n in some]
            at = now(); asked = p.cli("run", "--all", "--force", timeout=60); r["force"] = [asked["exit"], asked["out"][-200:]]; tail.more(); t = time.monotonic(); again = set()
            stop.set(); [c.join(70) for c in crew]
            while time.monotonic() - t < 200 and len(again) < p.n:
                fresh = [x for x in tail.more() if x["phase"] == "end" and x["at"] > at]; again |= {x["id"] for x in fresh}
                for x in [x for x in fresh if x["id"] in some][:1]:
                    n = x["id"]; w = p.cli("status", "--wait", "3000", p.path(n), timeout=30); r["asked"]["flipped"] += 1; r["exits"][f"flipped/{w['exit']}"] += 1
                    if w["exit"] in (0, 1) and (w["exit"] == 0) != x["ok"]: r["late"]["old result after the new run"] += 1; r.setdefault("late_ms", []).append([(w["begin"] - x["at"]) // 1000, (w["end"] - x["at"]) // 1000, x["ok"]])
                time.sleep(.002)
            r["again"] = len(again); last = {}
            for x in lines(p.trace):
                if x["phase"] == "end": last[p.path(x["id"])] = "pass" if x["ok"] else "fail"
            r["wrong_forced"] = dict(list(differ(p.settle(), last).items())[:10]) if len(again) == p.n else {}
        else: r["wrong_plain"] = differ(p.settle(), p.plain())
    finally: stop.set(); [c.join(70) for c in crew if c.ident]; p.close()
    return r


def cost(v, seed, how):
    """What does the entry that stays cost? The last file fails, and the daemon is stopped in the pass.
    Odd seeds: three files are edited before the next start. Even ones, to compare: none."""
    p = P(v, f"cost{how}{seed}", seed, count=40); end = p.n - 1; r = {"kind": "cost", "how": how, "v": v, "seed": seed, "edited": seed % 2 == 1}
    c = json.loads((p.w / "squeal.config.json").read_text())
    if how == "rest": c["daemon"] = {"idleExitMinutes": 3, "unusedExitMinutes": 3}
    if how == "stop": c["checks"] = [{"name": "end", "runner": RUNNER if RUNNER != "node" else "node-test", "tests": [p.path(10)], "at": "stop"}]
    (p.w / "squeal.config.json").write_text(json.dumps(c)); p.spoil(end, 0); p.spoil(5, 0)
    def used(pid):
        try: x = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split(); return (int(x[11]) + int(x[12])) / os.sysconf("SC_CLK_TCK")
        except OSError: return None
    def state():
        pid = p.daemon(); return {"daemon": bool(pid), "cpu_s": used(pid) if pid else None, "others": len([x for x in p.left()["processes"] if "--serve-live" not in x])}
    def phases():
        j = json.loads(p.cli("status", "--json", "--full")["out"]); return [j.get("testFilesByPhase"), [f["path"] for o in j.get("outstanding") or [] for f in o["files"]]]
    def ask(name, *a, tell=1):
        w = p.cli(*a, timeout=150); r[name] = [w["exit"], round((w["end"] - w["begin"]) / 1e6, 1), (w["out"].strip().splitlines() or [""])[-tell:], w["err"][-200:]]
    try:
        p.init()
        if how != "rest": p.hook("SessionStart"); p.hook("UserPromptSubmit")
        p.start(); t = time.monotonic(); seen = None
        while sum(runs(p).values()) < 15 and time.monotonic() - t < 60: time.sleep(.01)
        p.stop(); some = [n for n in sorted(runs(p)) if n not in (5, 10)][:3]
        if r["edited"]: [p.spoil(n, n % 2) for n in some]; (p.w / f"src/mod_{some[0]:03}.{EXT}").open("a").write("\n")
        p.start(); t = time.monotonic()
        while time.monotonic() - t < 150:
            now = p.trace.stat().st_size if p.trace.exists() else 0
            if now != seen: seen, quiet = now, time.monotonic()
            if len(runs(p)) >= p.n - (how == "stop") and time.monotonic() - quiet > 10: break
            time.sleep(.2)
        if how == "rest":
            r["row"] = p.q("select path,revision,pending from test_file_keys where pending is not null"); r["rest"] = []
            for at in (0, 100, 140, 170, 230, 300, 360, 420): time.sleep(max(0, quiet + 10 + at - time.monotonic())); r["rest"].append([at, state()])
        if how == "ask":
            r["row"] = p.q("select path,revision,pending from test_file_keys where pending is not null"); r["before"] = phases(); ask("wait_all", "status", "--wait", "20000"); ask("wait_file", "status", "--wait", "10000", p.path(end)); ask("plain_file", "status", p.path(end))
            ask("run_all", "run", "--all", "--wait", "20000", tell=3); ask("run_check", "run", "tests", "--wait", "20000", tell=2); r["after"] = phases()
        if how == "stop": r["row"] = p.q("select path,revision,pending from test_file_keys where pending is not null"); r["before"] = phases()
        if how in ("ask", "stop"):
            for n in (1, 2):
                h = p.sh(p.bin, "hook", "claude-code", "stop", timeout=200, input=json.dumps({"cwd": str(p.w), "session_id": p.name, "hook_event_name": "Stop", "stop_hook_active": n == 2})); r[f"stop{n}"] = [h["exit"], round((h["end"] - h["begin"]) / 1e6, 1), h["out"][:900], h["err"][:300]]
            r["end"] = phases(); p.stop(); p.start(); time.sleep(12); r["after_restart"] = phases(); p.test(20); (p.w / p.path(20)).open("a").write("\n"); time.sleep(12); r["after_edit"] = phases()
    finally: p.close()
    return r


def last(v, seed):
    """The file that runs last fails. Is anything still queued long after its second run?"""
    p = P(v, f"last{seed}", seed, count=40); r = {"kind": "last", "v": v, "seed": seed, "stop": seed % 2 == 0}
    def queued():
        j = json.loads(p.cli("status", "--json", "--full")["out"]); return [j.get("testFilesByPhase"), [f["path"] for o in j.get("outstanding") or [] for f in o["files"]]]
    try:
        for n in (p.n - 1, 5): p.spoil(n, 0)
        p.init(); p.start()
        if r["stop"]:
            t = time.monotonic() + 60
            while sum(runs(p).values()) < 15 and time.monotonic() < t: time.sleep(.01)
            p.stop(); p.start()
        r["settled"] = p.settled(time.monotonic() + 240, idle=135) is not None; xs = lines(p.trace); bad = p.path(p.n - 1)
        r["last_runs"] = [[x["id"], x["phase"], x["ok"]] for x in xs[-6:]]; r["ran"] = {n: c for n, c in runs(p).items() if c > 1}; r["row"] = [x for x in p.rows() if x[0] == bad]; r["queue"] = queued()
        w = p.cli("status", "--wait", "10000", bad, timeout=40); r["named"] = [w["exit"], w["out"].splitlines()[-1][:300]]
        w = p.cli("status", "--wait", "5000", timeout=40); r["wait_all"] = w["out"].splitlines()[-1][:200]
        if r["queue"][1]:
            p.module(7, 1); (p.w / f"src/mod_007.{EXT}").open("a").write("\n"); time.sleep(12); r["after_edit_elsewhere"] = queued()
            p.stop(); p.start(); time.sleep(15); r["after_restart"] = queued()
    finally: p.close()
    return r


def cut(v, seed, how):
    """The daemon ends at a random moment, and one file changes before the next one."""
    rng = random.Random(seed); p = P(v, f"c{how}{seed}", seed, count=200); r = {"kind": how, "v": v, "seed": seed}
    try:
        for n in rng.sample(range(p.n), 15): p.spoil(n, 0)
        p.init(); p.start(); tail = Tail(p.trace); goal = rng.randrange(1, 190); t = time.monotonic() + 150
        while sum(x["phase"] == "end" for x in tail.rows) < goal and time.monotonic() < t: tail.more(); time.sleep(.002)
        time.sleep(rng.uniform(0, .08)); tail.more(); ended = {x["id"] for x in tail.rows if x["phase"] == "end"}
        if how == "kill": os.kill(p.daemon(), signal.SIGKILL)
        if how == "stop": s = p.stop(); r["stop"] = [s["exit"], (s["end"] - s["begin"]) / 1000]
        saved = {x[0] for x in p.rows() if x[2] == "current"}; r["at"] = len(ended); r["unsaved"] = len([n for n in ended if p.path(n) not in saved])
        time.sleep(.4); 
        if how != "branch": r["left_then"] = p.left()
        some = rng.sample(sorted(ended), min(3, len(ended)))
        if how == "branch": p.git("switch", "-qc", "other")
        for n in some: p.spoil(n, rng.choice([0, 1]) if n % 2 else 0)
        if how == "branch":
            p.git("commit", "-qam", "o", "--allow-empty"); time.sleep(rng.uniform(0, .5)); p.git("switch", "-q", "main"); time.sleep(rng.uniform(0, .5)); p.git("switch", "-q", "other")
        before = runs(p); p.start(); got = p.settle(); r["wrong"] = differ(got, p.plain()); after = runs(p)
        r["twice"] = sum(c > 1 for n, c in after.items() if n not in some); r["more"] = sum(after.values()) - p.n
        if how == "branch": p.git("switch", "-q", "main"); r["wrong_main"] = differ(p.settle(), p.plain())
        p.stop(); time.sleep(1); r["left"] = p.left()
    finally: p.close()
    return r


def install(v, seed):
    """Another version of a package for a short time, in node_modules only or with the lockfile."""
    rng = random.Random(seed); p = P(v, f"i{seed}", seed, count=200, dep=1); r = {"kind": "install", "v": v, "seed": seed, "swaps": 0, "root": bool(seed % 2)}
    try:
        p.init(); p.start(); tail = Tail(p.trace); t = time.monotonic() + 100
        while time.monotonic() < t:
            tail.more(); done = len({x["id"] for x in tail.rows if x["phase"] == "end"})
            if done >= p.n: break
            if done > 3:
                p.install(2, r["root"]); time.sleep(rng.uniform(.3, 1.5)); p.install(1, r["root"]); r["swaps"] += 1
            time.sleep(rng.uniform(.3, 2))
        p.install(1, r["root"]); got = p.settle(); f = P(v, f"i{seed}-plain", 0, p.n, copy=p); f.close()
        want = p.plain(); r["wrong"] = differ(got, want); r["passed_on_2"] = sum(1 for x in tail.rows if x["phase"] == "end" and x["ok"] and x["id"] % 5 == 0)
    finally: p.close()
    return r


def large(v, seed):
    mb, count = [(6, 40), (2, 120)][seed % 2]
    p = P(v, f"b{seed}", seed, count=count, long=False, big=mb); r = {"kind": "large", "v": v, "mb": mb, "count": count, "most_unsaved": 0, "rss_mb": 0, "disk_mb": 0}
    try:
        p.init(); p.start(); tail = Tail(p.trace); t = time.monotonic(); pid = None
        while time.monotonic() - t < 150:
            tail.more(); done = {x["id"] for x in tail.rows if x["phase"] == "end"}; saved = {x[0] for x in p.rows()}
            r["most_unsaved"] = max(r["most_unsaved"], sum(p.path(n) not in saved for n in done)); pid = pid or p.daemon()
            try: r["rss_mb"] = max(r["rss_mb"], int(next(s for s in open(f"/proc/{pid}/status") if s.startswith("VmRSS")).split()[1]) // 1024)
            except (OSError, StopIteration): pass
            if len(saved) >= count: break
            time.sleep(.01)
        r["pass_s"] = round(time.monotonic() - t, 1); r["why"] = [str(x)[:300] for x in p.q("select summary from known_states where outcome='fail' limit 2")]; r["wrong"] = differ(p.settle(), {p.path(n): "pass" for n in range(count)}); r["runs"] = sum(runs(p).values())
    finally: p.close()
    return r


def main():
    bad = 0; log = open(OUT / f"{MODE}-{RUNNER}-{SHARD}.jsonl", "w")
    jobs = {"edits": [(edits,)], "latency": [(latency, "hook"), (latency, "store"), (latency, "wait")], "waits": [(latency, "wait")], "hooks": [(latency, "hook")], "w200": [(longwait, 200)], "w800": [(longwait, 800)], "w1600": [(longwait, 1600)], "r800": [(longwait, 800, "run")], "guard": [(guard,)], "last": [(last,)], "ask": [(cost, "ask")], "atstop": [(cost, "stop")], "rest": [(cost, "rest")], "kill": [(cut, "kill")], "stop": [(cut, "stop"), (cut, "branch")], "stops": [(cut, "stop")], "install": [(install,)], "large": [(large,)]}[MODE]
    for rep in range(REPS):
        seed = 1000 * SHARD + rep + 1
        for fn, *more in jobs:
            for v in (("head", "base") if seed % 2 else ("base", "head")):
                try: r = fn(v, seed, *more)
                except Exception: bad += 1; r = {"kind": MODE, "v": v, "seed": seed, "how": more, "error": traceback.format_exc()[-1500:], "stuck": "not settled" in traceback.format_exc(), "diag": getattr(P.last, "diag", None)}
                r["runner"] = RUNNER; text = json.dumps(r); print("ROW " + text, flush=True); log.write(text + "\n"); log.flush()
    print("END", MODE, RUNNER, SHARD, "errors", bad, flush=True)


main()
