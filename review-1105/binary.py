#!/usr/bin/env python3
"""Review probe of row 032-1076, part 2. One generated repository per binary, same seed, own scratch HOME.

Each round ends with plain Vitest on the same files. Every value that is compared is printed.
"""
import argparse, collections, hashlib, json, os, random, re, signal, sqlite3, subprocess, tempfile, threading, time
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("--source", required=True)
ap.add_argument("--base", required=True)
ap.add_argument("--head", required=True)
ap.add_argument("--out", required=True)
ap.add_argument("--case", choices="AB", required=True)
ap.add_argument("--shard", type=int, default=0)
ap.add_argument("--rounds", type=int, default=3)
ap.add_argument("--files", type=int, default=420)
ap.add_argument("--readers", type=int, default=40)
ap.add_argument("--lookup", type=int, default=5, help="ms per walk in the listing")
ap.add_argument("--repeat", action="store_true")
ap.add_argument("--mode", required=True)
ap.add_argument("--settle", type=int, default=240)
O = ap.parse_args()
SRC, OUT = Path(O.source).resolve(), Path(O.out).resolve()
OUT.mkdir(parents=True, exist_ok=True)
N, H = O.files, O.readers
WIDE = N if O.repeat or O.shard % 3 == 2 else 120  # tests that load src/wide.mjs; more than 200 is the older rule
A_KINDS = ["back", "other", "newfile", "ownimport", "fixture", "folder", "again", "remove", "wide"]
B_KINDS = ["kill", "kill-first-part", "runner", "three", "aside"]


def name(i):
    return "test/helper.test.mjs" if i == 0 else f"test/t{i:03}.test.mjs"


class Side:
    def __init__(self, side):
        self.side, self.bin = side, str(Path(getattr(O, side)).resolve())
        self.tmp = Path(tempfile.mkdtemp(prefix="r1076-"))
        self.root = self.tmp / "repo"
        self.root.mkdir()
        self.env = dict(PATH=os.environ["PATH"], LANG="C.UTF-8", TZ="UTC", CI="true", GIT_CONFIG_NOSYSTEM="1",
                        GIT_TERMINAL_PROMPT="0", SQUEAL_RUNNER_HOST=str(SRC / "plugins/claude-code/dist/cli/squeal.mjs"))
        for k in ["HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR", "TMPDIR"]:
            p = self.tmp / k.lower()
            p.mkdir(mode=0o700)
            self.env[k] = str(p)
        self.rand = random.Random(7600 + O.shard)  # the same steps on both sides
        self.t0, self.samples, self.told, self.stop = time.monotonic(), [], [], threading.Event()
        self.files, self.n, self.rows = {}, 0, []

    def now(self):
        return round(time.monotonic() - self.t0, 3)

    def sh(self, *a, stdin=None, timeout=60, check=False):
        try:
            p = subprocess.run([str(x) for x in a], cwd=self.root, env=self.env, input=stdin, text=True, capture_output=True, timeout=timeout)
        except subprocess.TimeoutExpired:
            return subprocess.CompletedProcess(a, 124, "", "timeout")
        if check and p.returncode:
            raise SystemExit(f"{a}: {p.returncode} {p.stdout[-800:]} {p.stderr[-800:]}")
        return p

    def write(self, path, text):
        p = self.root / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)

    def rm(self, path):
        (self.root / path).unlink(missing_ok=True)

    # --- the fixture
    def helper(self, bad, stamp):
        self.write("src/helper.mjs", f"export const value = i => ({bad} && i < 3 ? 1 : 0); // {stamp}\n")

    def middle(self, bad, stamp):
        self.write("src/middle.mjs", f"import {{value}} from './helper.mjs'; export const second = i => ({bad} && i >= 9 && i < 12 ? 1 : value(i)); // {stamp}\n")

    def wide(self, stamp):
        self.write("src/wide.mjs", f"export const wide = 0; // {stamp}\n")

    def own(self, bad, stamp):
        load = "../src/own.mjs" if bad else "../src/middle.mjs"
        self.write(name(0), self.test(0, load) + f"// {stamp}\n")

    def test(self, i, load=None):
        mod = load or ("../src/middle.mjs" if i < H else f"../src/m/m{i}.mjs")
        extra, more = "", ""
        if H <= i < H + 8:  # reads a fixture that a person edits
            more = "expect(JSON.parse(readFileSync(new URL('../data/fixture.json',import.meta.url),'utf8')).bad).toBe(0);"
        elif H + 8 <= i < H + 20:  # lists a folder that other tests write into
            more = "expect(readdirSync(new URL('../shared/',import.meta.url)).filter(n=>n.startsWith('bad')).length).toBe(0);"
        elif O.shard % 2 and H + 20 <= i < H + 24:  # writes into that folder
            extra = f"const p=new URL('../shared/made-{i}.tmp',import.meta.url);writeFileSync(p,'x');rmSync(p);"
        load_wide = "import {wide} from '../src/wide.mjs';" if i < WIDE else "const wide=0;"
        return ("import {it,expect} from 'vitest';import {readFileSync,readdirSync,writeFileSync,rmSync} from 'node:fs';"
                f"{load_wide}import {{second}} from '{mod}';\n"
                f"it('probe-{i:03}',async()=>{{{extra}await new Promise(r=>setTimeout(r,process.env.PROBE_PLAIN?1:{1}));{more}expect(second({i})+wide).toBe(0);}});\n")

    def prepare(self):
        for a in (["init", "-q"], ["config", "user.name", "Probe"], ["config", "user.email", "probe@example.invalid"]):
            self.sh("git", *a, check=True)
        self.write(".gitignore", "node_modules/\n.vite/\n")
        self.write("package.json", json.dumps(dict(name="probe-1076", private=True, type="module")))
        (self.root / "node_modules").symlink_to(SRC / "node_modules", target_is_directory=True)
        self.write("vitest.config.mjs", "const ms=process.argv.includes('runner-host')?%d:0;const t=id=>id.includes('/test/')&&id.endsWith('.mjs');"
                   "export default {cacheDir:'.vite',test:{include:['test/*.test.mjs'],isolate:false,maxWorkers:2},plugins:[{name:'slow-listing',configureServer(s){"
                   "if(!ms)return;const g=s.environments.ssr.moduleGraph,get=g.getModuleById.bind(g),z=new Int32Array(new SharedArrayBuffer(4));"
                   "g.getModuleById=id=>{if(t(id))Atomics.wait(z,0,0,ms);return get(id);};}}]};\n" % O.lookup)
        self.write("squeal.config.json", json.dumps(dict(baseline=dict(onStart=O.mode), coverage=dict(enabled=False),
                   runner=dict(tierSize=4, backlogTierSize=210, nice=0), stop=dict(waitMs=0, blockOnKnownFailures=False, requireFullSuite=False))))
        self.write("data/fixture.json", '{"bad":0,"n":0}\n')
        self.write("shared/keep.txt", "keep\n")
        self.write("src/own.mjs", "export const second = i => 1;\n")
        for i in range(N):
            if i >= H:
                self.write(f"src/m/m{i}.mjs", "export const second = i => 0;\n")
            self.write(name(i), self.test(i))
        self.helper(0, 0), self.middle(0, 0), self.wide(0)
        self.sh("git", "add", ".", check=True)
        self.sh("git", "commit", "-qm", "fixture", check=True)
        self.hook("session-start", "SessionStart")
        self.sh(self.bin, "start")
        p = self.sh(self.bin, "run", "--all", "--wait", "170000", timeout=180)
        truth = self.truth()
        if len(truth) != N or set(truth.values()) != {"pass"} or not self.settle(truth):
            raise SystemExit(f"setup: {p.returncode} {p.stdout[-1500:]} {collections.Counter(truth.values())}")

    # --- what is compared
    def truth(self):
        out = self.tmp / "truth.json"
        out.unlink(missing_ok=True)
        p = self.sh("env", "PROBE_PLAIN=1", "node", SRC / "node_modules/vitest/vitest.mjs", "run", "--reporter=json", "--outputFile", out, timeout=120)
        rows = json.loads(out.read_text())["testResults"]
        assert rows and all(r["status"] in ("passed", "failed") for r in rows), p.stderr
        return {str(Path(r["name"]).relative_to(self.root)): r["status"][:4] for r in rows}

    def status(self):
        p = self.sh(self.bin, "status", "--json", ".", timeout=20)
        try:
            j = json.loads(p.stdout)
            rows = j["selection"]["testFiles"]
        except (ValueError, KeyError, TypeError):
            return None
        cur = {r["path"]: r.get("verdict") for r in rows if r["state"] == "current"}
        return dict(t=self.now(), cur=cur, rows=len(rows), part=j.get("runnerPartPending") is True, rev=j.get("revision"), running=(j.get("testFilesByPhase") or {}).get("running", 0), raw=j)

    def settle(self, truth):
        end = time.monotonic() + O.settle
        while time.monotonic() < end:
            s = self.status()
            if s and s["cur"] == truth and s["rows"] == len(truth) and not s["part"]:
                return True
            time.sleep(.15)
        return False

    def store(self):
        return next(p for p in self.tmp.rglob("store.sqlite"))

    def keys(self):
        """The key that Squeal names for each test file now, with the outcome stored under it."""
        db = sqlite3.connect(f"file:{self.store()}?mode=ro", uri=True, timeout=20)
        rows = db.execute("select k.path, k.key, k.pending, (select case when count(*)=0 then null when sum(r.outcome='fail')>0 then 'fail' else min(r.outcome) end from results r join checks c on c.id=r.check_id"
                          " where c.test_path=k.path and r.key=k.key) from test_file_keys k").fetchall()
        db.close()
        return rows

    def every_result(self):
        db = sqlite3.connect(f"file:{self.store()}?mode=ro", uri=True, timeout=20)
        rows = db.execute("select c.kind||':'||c.full_name||'@'||c.test_path, r.key, r.outcome from results r join checks c on c.id=r.check_id").fetchall()
        db.close()
        return {(p, k): o for p, k, o in rows}

    def hook(self, entry, event):
        self.n += 1
        c = dict(tool_name="Read", tool_input=dict(file_path=str(self.root / "src/helper.mjs")), tool_use_id=f"p{self.n}", tool_output="ok", tool_output_error=False)
        packet = dict(session_id=f"probe-{self.side}", cwd=str(self.root), permission_mode="default", hook_event_name=event, source="startup",
                      transcript_path=str(self.tmp / "t.jsonl"), stop_hook_active=False, tool_calls=[c], **{k: c[k] for k in ("tool_name", "tool_input", "tool_use_id")}, tool_response="ok")
        p = self.sh(self.bin, "hook", "claude-code", entry, stdin=json.dumps(packet), timeout=20)
        for v, i in re.findall(r"\b(FAIL|PASS)\b[^\n]*?probe-([0-9]+)", p.stdout.encode().decode("unicode_escape", "replace")):
            self.told.append((self.now(), v, int(i)))
        return p.stdout

    def poll(self):
        while not self.stop.wait(.1):
            s = self.status()
            if s:
                s.pop("raw")
                self.samples.append(s)

    def news(self):
        while not self.stop.wait(.4):
            self.hook("post-tool-batch", "PostToolBatch")

    def procs(self):
        daemons, runners = [], []
        for d in Path("/proc").iterdir():
            if d.name.isdigit():
                try:
                    a = (d / "cmdline").read_bytes()
                    exe = (d / "exe").resolve()
                    if str(self.root).encode() not in a:
                        continue
                    if "first" not in self.__dict__:
                        print("proc", exe.name, a[-300:], flush=True)
                    if str(exe) == self.bin and b"serve" in a:
                        daemons.append(int(d.name))
                    elif exe.name.startswith("node") and b"runner-host" in a:
                        runners.append(int(d.name))
                except OSError:
                    pass
        self.first = 1
        return daemons, runners

    # --- one round
    def round(self, k):
        r = self.rand
        kind = (A_KINDS if O.case == "A" else B_KINDS)[(O.shard + k) % (9 if O.case == "A" else 5)]
        if O.repeat:
            kind = "back"
        stamp = (O.shard + 1) * 1000 + (k + 1) * 10
        prelude, d0, d1 = (O.case == "B" or k % 2 == 1 or O.repeat), r.uniform(0.8, 2.6), r.uniform(3, 5.5) if O.repeat else r.uniform(0, 6)
        t_begin, log, wall = self.now(), [], time.time() * 1000
        self.samples.clear()

        def step(what, f, *a):
            f(*a)
            log.append((self.now(), what))
        if prelude:  # new keys for every test: a long background run is open
            step("wide", self.wide, stamp)
            end = time.monotonic() + 60  # until a background run of some files is open
            while time.monotonic() < end and not any(s["t"] > log[0][0] and s["running"] >= 8 for s in list(self.samples)):
                time.sleep(.02)
            time.sleep(d0)
        step("break-helper", self.helper, 1, stamp)
        t_break = self.now()
        extra = {}
        if O.case == "A":
            if k == 0 and not O.repeat:  # the second change comes while only the first part is listed
                end = time.monotonic() + 15
                while time.monotonic() < end and not self.acted(t_break, 1e9):
                    time.sleep(.02)
            else:
                time.sleep(d1)
            t_second = self.now()
            {"back": lambda: self.helper(0, 0), "other": lambda: self.write(f"src/m/m{N-1}.mjs", f"export const second = i => 1; // {stamp}\n"),
             "newfile": lambda: self.write("test/new.test.mjs", self.test(1).replace("probe-001", "probe-901")),
             "ownimport": lambda: self.own(1, stamp), "fixture": lambda: self.write("data/fixture.json", '{"bad":1,"n":%d}\n' % stamp),
             "folder": lambda: self.write("shared/bad.txt", f"{stamp}\n"), "again": lambda: self.middle(1, stamp),
             "remove": lambda: self.rm(name(H - 2)), "wide": lambda: self.wide(stamp + 1)}[kind]()
            log.append((self.now(), kind))
        else:
            if kind == "kill-first-part":  # as soon as the own test is told and the rest is not listed
                end = time.monotonic() + 12
                while time.monotonic() < end and not self.acted(t_break, 1e9):
                    time.sleep(.02)
            elif kind != "aside":
                time.sleep(d1)
            t_second = self.now()
            if kind.startswith("kill"):
                pids, _ = self.procs()
                for p in pids:
                    os.kill(p, signal.SIGKILL)
                extra["killed"] = len(pids)
                self.sh(self.bin, "start")
            elif kind == "runner":
                _, pids = self.procs()
                if pids:
                    os.kill(r.choice(sorted(pids)), signal.SIGKILL)
                extra["killed"] = min(1, len(pids))
            elif kind == "three":
                for n in range(3):
                    self.helper(n % 2, stamp + n + 1)
                    time.sleep(r.uniform(.1, 1.2))
                self.middle(1, stamp)
            else:  # the run set aside, then edits every few seconds while it waits
                for n in range(3):
                    time.sleep(r.uniform(.4, 3))
                    self.write(f"src/m/m{N-1-n}.mjs", f"export const second = i => 1; // {stamp}\n")
            log.append((self.now(), kind))
        t_last = self.now()
        truth = self.truth()
        settled = self.settle(truth)
        took = round(self.now() - t_last, 1)
        late = None if settled else self.wait_on(k, truth, wall, t_last)
        time.sleep(1.2)
        final = self.status() or dict(cur={}, rows=0, raw={})
        self.keep(k, final["raw"])
        res = dict(side=self.side, case=O.case, shard=O.shard, k=k, kind=kind, prelude=prelude, d1=round(d1, 2), settled=settled, tookS=took,
                   acted=self.acted(t_break, t_second), actedAnyTime=self.acted(t_break, 1e9),
                   files=len(truth), expect=dict(collections.Counter(truth.values())), got=dict(collections.Counter(final["cur"].values())),
                   wrong={p: [final["cur"].get(p, "not current"), v] for p, v in truth.items() if final["cur"].get(p) != v},
                   # a verdict called current 2 s or more after the last change that plain Vitest does not give
                   wrongMeanwhile=sorted({p for s in self.samples if s["t"] > t_last + 2 for p, v in s["cur"].items() if truth.get(p) != v}),
                   late=late, **extra)
        res["filesHash"], res["keys"] = self.content(), self.current_keys(truth)
        # the result that is stored under the present key is the one that plain Vitest gives
        res["keyWithoutResult"] = {p: res["keys"].get(p) for p, v in truth.items() if (res["keys"].get(p) or [0, 0])[1] != v}
        # back to the start, which is a fix for each test that failed
        self.sh("git", "checkout", "-q", "--", ".", check=True)
        self.rm("test/new.test.mjs"), self.rm("shared/bad.txt")
        clean = self.truth()
        res["fixed"] = self.settle(clean)
        time.sleep(1.2)
        self.hook("post-tool-batch", "PostToolBatch")
        seq = collections.defaultdict(str)
        for t, v, i in self.told:
            if t >= t_begin:
                seq[i] += v[0]
        res["told"] = {f"{i}": s for i, s in sorted(seq.items())}
        res["toldTwice"] = {i: s for i, s in res["told"].items() if "FF" in s or "PP" in s}
        res["panic"] = self.panics()
        res["runs"], res["cut"] = self.runs_since(wall)
        res["steps"] = log
        self.rows.append(res)
        with (OUT / f"{self.side}.jsonl").open("a") as f:
            f.write(json.dumps(res) + "\n")
        print(json.dumps({a: b for a, b in res.items() if a != "keys"}), flush=True)

    def acted(self, lo, hi):
        """The own test has its new result, and the rest is not listed yet."""
        return any(lo < s["t"] < hi and s["part"] and s["cur"].get(name(0)) == "fail" for s in list(self.samples))

    def content(self):
        h = hashlib.sha256()
        for d in ("src", "test", "data", "shared"):
            for p in sorted((self.root / d).rglob("*")):
                if p.is_file():
                    h.update(str(p.relative_to(self.root)).encode() + b"\0" + p.read_bytes() + b"\0")
        return h.hexdigest()[:16]

    def keep(self, k, raw):
        if k == 0:
            (OUT / f"status-{self.side}.json").write_text(json.dumps(raw))

    def current_keys(self, truth):
        return {p: [key, outcome, pending] for p, key, pending, outcome in sorted(self.keys()) if p in truth}

    def wait_on(self, k, truth, wall, t_last):
        """No edit and no request: does the missing test get its result after all, and what were its runs?"""
        def missing():
            s = self.status()
            return None if not s else [p for p, v in truth.items() if s["cur"].get(p) != v]
        first, end, seen = missing(), time.monotonic() + 720, []
        while time.monotonic() < end:
            m = missing()
            if m is not None and (not seen or seen[-1][1] != m[:20]):
                seen.append([round(self.now() - t_last, 1), m[:20]])
            if m == []:
                break
            time.sleep(1)
        db = sqlite3.connect(f"file:{self.store()}?mode=ro", uri=True, timeout=20)
        hist = {}
        for p in (first or [])[:4]:
            hist[p] = [[round((a - wall) / 1000, 1), round(((b or a) - wall) / 1000, 1), rev, len(json.loads(f)), n] for a, b, rev, f, n in db.execute(
                "select started_at, ended_at, revision, test_files, (select count(*) from results r join checks c on c.id=r.check_id where r.run_id=u.id and c.test_path=?) from runs u where started_at>=? order by 1", (p, wall)) if p in f]
        edits = [[n, round((a - wall) / 1000, 1)] for n, a in db.execute("select number, created_at from revisions where created_at>=?", (wall,))]
        back = sqlite3.connect(OUT / f"{self.side}-{k}.sqlite")
        db.backup(back)
        back.close(), db.close()
        return dict(first=first, seen=seen, history=hist, edits=edits)

    def runs_since(self, wall):
        """How this round's runs ended, and for each one that was cut: files, files with a result, results saved."""
        db = sqlite3.connect(f"file:{self.store()}?mode=ro", uri=True, timeout=20)
        rows = db.execute("select u.test_files, u.started_at, u.ended_at, (select count(distinct c.test_path) from results r join checks c on c.id=r.check_id where r.run_id=u.id)"
                          " from runs u where u.started_at>=? order by u.started_at", (wall,)).fetchall()
        edits = [a for a, in db.execute("select created_at from revisions where created_at>=?", (wall,))]
        db.close()
        # runs that were open at an edit and saved less than all: [files, saved]
        return len(rows), [[len(json.loads(f)), n] for f, a, b, n in rows if n < len(json.loads(f)) and any(a < e < (b or 9e15) for e in edits)]

    def panics(self):
        seen = []
        for p in self.logs():
            for line in p.read_bytes().decode("utf8", "replace").splitlines():
                if "panicked" in line or "exceeds this registration" in line:
                    seen.append(line[:300])
        return seen

    def logs(self):
        return sorted(p for p in (self.root / ".git/squeal/logs").rglob("*") if p.is_file())

    def go(self):
        self.prepare()
        ts = [threading.Thread(target=f, daemon=True) for f in (self.poll, self.news)]
        for t in ts:
            t.start()
        try:
            for k in range(O.rounds):
                self.round(k)
        finally:
            self.stop.set()
            for t in ts:
                t.join(30)
            for p in self.logs():
                (OUT / f"{self.side}-{p.name}").write_bytes(p.read_bytes()[-2000000:])
            self.results = self.every_result()
            db = sqlite3.connect(f"file:{self.store()}?mode=ro", uri=True, timeout=20)
            db.close()
            self.sh(self.bin, "stop")


TARGET=name(N-1)
def prepare(s):
    for a in (["init","-q"],["config","user.name","Probe"],["config","user.email","probe@example.invalid"]):s.sh("git",*a,check=True)
    s.write(".gitignore","node_modules/\n.vite/\n")
    s.write("package.json",json.dumps(dict(name="review-1105",private=True,type="module")))
    (s.root/"node_modules").symlink_to(SRC/"node_modules",target_is_directory=True)
    s.write("vitest.config.mjs","const ms=process.argv.includes('runner-host')?%d:0;const t=id=>id.includes('/test/')&&id.endsWith('.mjs');export default {cacheDir:'.vite',test:{include:['test/*.test.mjs'],isolate:false,maxWorkers:2},plugins:[{name:'slow-listing',configureServer(s){if(!ms)return;const g=s.environments.ssr.moduleGraph,get=g.getModuleById.bind(g),z=new Int32Array(new SharedArrayBuffer(4));g.getModuleById=id=>{if(t(id))Atomics.wait(z,0,0,ms);return get(id);};}}]};" % O.lookup)
    s.write("squeal.config.json",json.dumps(dict(baseline=dict(onStart=O.mode),coverage=dict(enabled=False),runner=dict(tierSize=2,backlogTierSize=210,nice=0),stop=dict(waitMs=0,blockOnKnownFailures=False,requireFullSuite=False))))
    s.write("src/wide.mjs","export const wide=0; // 0\n")
    s.write("src/shared.mjs","export const value=0;\n")
    s.write("src/via.mjs","export {wide} from './wide.mjs';\n")
    for i in range(N):
        s.write(f"src/t{i:03}.mjs","export default 0;\n")
        target=i==N-1
        imports="import {wide} from '../src/via.mjs';import {value} from '../src/shared.mjs';" if target else "import {wide} from '../src/wide.mjs';const value=0;"
        s.write(name(i),"import {it,expect} from 'vitest';"+imports+f"import '../src/t{i:03}.mjs';it('probe-{i:03}',async()=>{{await new Promise(r=>setTimeout(r,process.env.PROBE_PLAIN?1:{400 if target else 35}));expect(value+wide).toBe(0);}});\n")
    s.sh("git","add",".",check=True);s.sh("git","commit","-qm","fixture",check=True)
    s.hook("session-start","SessionStart");s.sh(s.bin,"start")
    s.sh(s.bin,"run","--all","--wait","90000",timeout=95)
    expected={name(i):"pass" for i in range(N)}
    if not s.settle(expected):raise RuntimeError("initial baseline did not settle")
    return expected

def run_count(s,wall):
    db=sqlite3.connect(f"file:{s.store()}?mode=ro",uri=True,timeout=20)
    rows=db.execute("select test_files from runs where started_at>=?",(wall,)).fetchall();db.close()
    return dict(collections.Counter(p["path"] if isinstance(p,dict) else p for (row,) in rows for p in json.loads(row)))

def go(s):
    poll=None
    try:
        expected=prepare(s)
        poll=threading.Thread(target=s.poll,daemon=True);poll.start()
        for k in range(O.rounds):
            round_id=O.shard*O.rounds+k
            s.samples.clear();wall=time.time()*1000;start=s.now()
            s.wide(round_id+1)
            deadline=time.monotonic()+15;prelude=False
            while time.monotonic()<deadline:
                q=s.status()
                if q and not q["part"] and q["running"]>=8 and TARGET not in q["cur"]:prelude=True;break
                time.sleep(.04)
            q=s.status();before=q
            s.write(f"notes-{round_id}.txt","new walks\n")
            s.write("src/shared.mjs","export const value=1;\n")
            broken=s.now()
            delay=[.1,.8,1.3,1.8,2.6][(k+O.shard)%5]
            time.sleep(delay)
            before_undo=s.status();undone=s.now()
            s.write("src/shared.mjs","export const value=0;\n")
            s.write("src/t005.mjs",f"export default {round_id+1};\n")
            s.write("src/t006.mjs",f"export default {round_id+1};\n")
            s.write(f"unrelated-{round_id}.txt","unrelated new file\n")
            deadline=time.monotonic()+60;finished=False
            while time.monotonic()<deadline:
                q=s.status()
                if q and s.now()-undone>.75 and not q["part"] and q["cur"]==expected and q["rev"]!=(before_undo or {}).get("rev"):
                    finished=True;break
                time.sleep(.06)
            q=s.status();samples=list(s.samples)
            first=[x for x in samples if broken<x["t"]<undone and x["part"] and x["cur"].get(TARGET)=="fail"]
            second=[x for x in samples if x["t"]>undone and x["part"] and x["rev"]!=(before_undo or {}).get("rev")]
            row=dict(side=s.side,mode=O.mode,shard=O.shard,round=round_id,delay=delay,prelude=prelude,undoBetweenFirstParts=bool(first and second),firstSamples=first,secondSamples=second,settled=finished,seconds=round(s.now()-undone,2),status=q,keys=s.keys(),runs=run_count(s,wall),missing=None if not q else sorted(set(expected)-set(q["cur"])),wrong=None if not q else {p:[v,expected[p]] for p,v in q["cur"].items() if v!=expected[p]})
            s.rows.append(row)
            with (OUT/f"{s.side}.jsonl").open("a") as f:f.write(json.dumps(row)+"\n")
            print(json.dumps({a:b for a,b in row.items() if a not in ("keys","status","firstSamples","secondSamples")}),flush=True)
            if not finished:
                s.sh(s.bin,"run","--all","--force","--wait","90000",timeout=95)
                if not s.settle(expected):raise RuntimeError(f"forced reset after round {round_id} failed")
        truth=s.truth()
        print(json.dumps(dict(side=s.side,plainTruth=collections.Counter(truth.values()),matches=truth==expected)),flush=True)
    except BaseException as e:print(json.dumps(dict(side=s.side,unfinished=repr(e))),flush=True)
    finally:
        s.stop.set()
        if poll:poll.join(20)
        for p in s.logs():(OUT/f"{s.side}-{p.name}").write_bytes(p.read_bytes()[-2000000:])
        s.sh(s.bin,"stop")
sides={x:Side(x) for x in ["base","head"]}
threads=[threading.Thread(target=go,args=(s,)) for s in sides.values()]
for t in threads:t.start()
for t in threads:t.join()
for a,b in zip(sides["base"].rows,sides["head"].rows):
    print(json.dumps(dict(compare=a["round"],mode=O.mode,missing=[a["missing"],b["missing"]],between=[a["undoBetweenFirstParts"],b["undoBetweenFirstParts"]],runs=[sum(a["runs"].values()),sum(b["runs"].values())])),flush=True)
