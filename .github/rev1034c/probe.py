"""Independent probes for 032-1034. One project at a time, base beside head."""
import json, os, random, shutil, signal, sqlite3, subprocess as sp, sys, threading, time, traceback
from collections import Counter
from pathlib import Path

HERE = Path(os.environ["GITHUB_WORKSPACE"])
OUT = HERE / "evidence"; OUT.mkdir(exist_ok=True)
WORK = Path(os.environ.get("RUNNER_TEMP", "/tmp")) / "p"; WORK.mkdir(exist_ok=True)
TOOLS = HERE / "tools"; NODE = shutil.which("node"); PY = str(TOOLS / "venv/bin/python")
MODE, RUNNER, SHARD, REPS = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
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
        c = {"vitest": {"exclude": ["**/*"]}, "runner": {"tierSize": 4}, "baseline": {"onStart": "lookup-then-run-missing"}, "coverage": {"enabled": False}}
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
        ms, cfg, own = self.ms[n], n % 10 == 3, n % 7 == 0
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
const ok=N==={want}&&fs.readFileSync('data/d{n}.json','utf8')==='1'&&fs.readdirSync('box/{n}').join()==='keep'&&!fs.existsSync('src/maybe-{n}.json'){'&&' + look if cfg else ''}{'&&dep===2' if dep else ''};
fs.writeFileSync('.scratch/own-{n}','x');{f"fs.writeFileSync('own-{n}.tmp','x');fs.unlinkSync('own-{n}.tmp');" if own else ""}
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
    def settle(self, limit=300, quiet=1.5):
        end, last, since = time.monotonic() + limit, None, time.monotonic(); counts = {}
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
            time.sleep(0.05)
        rows = self.rows()
        raise TimeoutError(f"not settled: {len(rows)} rows, {Counter(r[1:] for r in rows)}, {self.cli('status')['out'][:1500]}")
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
        p.settle(); xs = lines(p.trace); r["pass_s"] = (max(x["at"] for x in xs) - min(x["at"] for x in xs)) / 1e6; r["runs"] = sum(runs(p).values())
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
    jobs = {"edits": [(edits,)], "latency": [(latency, "hook"), (latency, "store"), (latency, "wait")], "kill": [(cut, "kill")], "stop": [(cut, "stop"), (cut, "branch")], "install": [(install,)], "large": [(large,)]}[MODE]
    for rep in range(REPS):
        seed = 1000 * SHARD + rep + 1
        for fn, *more in jobs:
            for v in (("head", "base") if seed % 2 else ("base", "head")):
                try: r = fn(v, seed, *more)
                except Exception: bad += 1; r = {"kind": MODE, "v": v, "seed": seed, "how": more, "error": traceback.format_exc()[-3000:]}
                r["runner"] = RUNNER; text = json.dumps(r); print("ROW " + text, flush=True); log.write(text + "\n"); log.flush()
    print("END", MODE, RUNNER, SHARD, "errors", bad, flush=True)


main()
