#!/usr/bin/env python3
"""Independent row 1076 black-box probe. Run only on a disposable CI runner.

No installed Squeal, host HOME, credentials, or live checkout is used. A shard
uses one generated Git repository and scratch HOME per binary. Results are
observations, never filled in for a round which did not complete.
"""
import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import random
import re
import signal
import subprocess
import tempfile
import threading
import time

N = 420
HALF = N // 2
BASE = "00878f54a5175dcb77517b87057e75b0b67608be"
HEAD = "d8b11f3e01a220b04ebb304a6d4e07456f47a51d"


class SetupError(Exception):
    pass


def command(argv, cwd, env, stdin=None, timeout=60):
    start = time.monotonic()
    try:
        p = subprocess.run(list(map(str, argv)), cwd=cwd, env=env, input=stdin,
                           text=True, capture_output=True, timeout=timeout)
        return dict(code=p.returncode, stdout=p.stdout, stderr=p.stderr,
                    ms=round(1000 * (time.monotonic() - start), 3))
    except subprocess.TimeoutExpired as e:
        return dict(code=None, stdout=str(e.stdout or ""), stderr=str(e.stderr or ""),
                    ms=round(1000 * (time.monotonic() - start), 3), timeout=True)


class Trial:
    def __init__(self, opt):
        self.opt = opt
        self.n = getattr(opt, "files", N)
        self.half = getattr(opt, "helper_readers", self.n // 2)
        self.source = Path(opt.source).resolve()
        self.binary = Path(opt.binary).resolve()
        self.out = Path(opt.out).resolve()
        self.out.mkdir(parents=True, exist_ok=False)
        self.scratch = Path(tempfile.mkdtemp(prefix="row1076-"))
        self.root = self.scratch / "repo"
        self.root.mkdir()
        self.env = dict(PATH=os.environ["PATH"], LANG="C.UTF-8", TZ="UTC",
                        GIT_CONFIG_NOSYSTEM="1", GIT_NO_REPLACE_OBJECTS="1",
                        GIT_TERMINAL_PROMPT="0", CI="true",
                        SQUEAL_RUNNER_HOST=str(self.source / "plugins/claude-code/dist/cli/squeal.mjs"))
        for key in ["HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME",
                    "XDG_STATE_HOME", "XDG_RUNTIME_DIR", "TMPDIR"]:
            path = self.scratch / key.lower()
            path.mkdir(mode=0o700)
            self.env[key] = str(path)
        self.session = "review-1076-" + self.scratch.name
        self.rand = random.Random(1076000 + opt.shard)
        self.lock = threading.Lock()
        self.phase = "setup"
        self.round = -1
        self.stop = threading.Event()
        self.packets = []
        self.snapshots = []
        self.current_sets = {}
        self.last_current = {}
        self.pending_raw = {}
        self.set_counter = 0
        self.last_edit = None
        self.listing_ms = opt.kill_window_ms
        self.results = []
        self.counter = 0
        self.start = time.monotonic()
        self.peer = None

    def record(self, kind, **data):
        row = dict(kind=kind, round=self.round, phase=self.phase,
                   t=round(time.monotonic() - self.start, 6), **data)
        text = json.dumps(row).replace(str(self.scratch), "<scratch>").replace(str(self.source), "<source>")
        with self.lock:
            with (self.out / "observations.jsonl").open("a") as f:
                f.write(text + "\n")
        if kind in ["driver-error", "round-result", "listing-calibration", "settle-timeout"]:
            print(json.dumps({k:v for k,v in row.items() if k not in ["missing", "result"]}), flush=True)
        return row

    def run(self, *args, root=None, stdin=None, timeout=60, log=True):
        result = command([self.binary, *args], root or self.root, self.env, stdin, timeout)
        if log:
            self.record("command", args=list(args), result=result, root=self.root_name(root))
        return result

    def root_name(self, root):
        return "peer" if root is not None and root == self.peer else "anchor"

    def git(self, *args, root=None):
        p = command(["git", *args], root or self.root, self.env)
        if p["code"] != 0:
            raise SetupError(f"git {args}: {p}")
        return p["stdout"].strip()

    def write(self, name, text, root=None):
        path = (root or self.root) / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        if self.phase != "setup":
            self.last_edit = time.monotonic() - self.start
        self.record("write", path=name, sha256=hashlib.sha256(text.encode()).hexdigest())

    def helper(self, mode, stamp):
        if self.opt.data_reads:
            self.write("src/helper.json", json.dumps(dict(mode=mode, stamp=stamp)))
            if not (self.root / "src/helper.mjs").exists():
                self.write("src/helper.mjs", "import {readFileSync} from 'node:fs';export const value=i=>{const {mode}=JSON.parse(readFileSync(new URL('./helper.json',import.meta.url),'utf8'));const first=(mode-1)*3;return mode&&i>=first&&i<first+3?1:0;};\n")
        else:
            self.write("src/helper.mjs", self.helper_text(mode, stamp))

    @staticmethod
    def helper_text(mode, stamp):
        first = (mode - 1) * 3
        return f"export const stamp={stamp}; export const value=i=>{mode}&&i>={first}&&i<{first + 3}?1:0;\n"

    def middle(self, offset, stamp):
        self.write("src/one.mjs", f"import {{value}} from './helper.mjs'; export const first=i=>{offset}?(i>=9&&i<12?1:0):value(i); // {stamp}\n")

    @staticmethod
    def testname(i):
        return "test/helper.test.mjs" if i == 0 else f"test/t{i:03}.test.mjs"

    def test(self, i):
        if i < self.half:
            load = "import {second} from '../src/two.mjs';"
            value = f"second({i})"
        else:
            load = f"import {{value}} from '../src/independent/m{i}.mjs';"
            value = "value"
        temporary = ""
        if i in [200, 201, *range(412, 420)]:
            load += "import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';import {tmpdir} from 'node:os';import {join} from 'node:path';import {createRequire} from 'node:module';"
            temporary = "const d=mkdtempSync(join(tmpdir(),'row1076-module-'));try{const p=join(d,'made.cjs');writeFileSync(p,'module.exports=1;');const m=createRequire(import.meta.url)(p);expect(m).toBe(1);}finally{rmSync(d,{recursive:true});}"
        return (f"import {{it,expect}} from 'vitest'; {load}\n"
                f"it('probe-{i:03}',async()=>{{{temporary}await new Promise(r=>setTimeout(r,{i % 7}));expect({value}).toBe(0);}});\n")

    def prepare(self):
        self.git("init", "-q")
        self.git("config", "user.name", "Squeal review probe")
        self.git("config", "user.email", "probe@example.invalid")
        self.write(".gitignore", "node_modules/\n")
        self.write("package.json", json.dumps(dict(name="review-1076", private=True, type="module")))
        (self.root / "node_modules").symlink_to(self.source / "node_modules", target_is_directory=True)
        controlled = self.opt.settings_group == "controlled"
        settings = "cache:false,isolate:false,maxWorkers:2,fileParallelism:true," if controlled else ""
        lookup_delay = getattr(self.opt, "lookup_delay_ms", 0)
        self.write("vitest.config.mjs", "const host=process.argv.includes('runner-host');const probeDelay=host?" + str(self.opt.load_delay_ms) + ":0;const lookupDelay=host?" + str(lookup_delay) + ":0;export default {test:{include:['test/*.test.mjs']," + settings + "},plugins:[{name:'probe-window',configureServer(server){if(!lookupDelay)return;const graph=server.environments.ssr.moduleGraph;const get=graph.getModuleById.bind(graph);const sleeper=new Int32Array(new SharedArrayBuffer(4));graph.getModuleById=id=>{if(id.includes('/test/')&&id.endsWith('.mjs'))Atomics.wait(sleeper,0,0,lookupDelay);return get(id);};},async load(id){if(id.includes('/test/')&&id.endsWith('.mjs'))await new Promise(r=>setTimeout(r,probeDelay));}}]};\n")
        policy = {} if not controlled else dict(
            baseline=dict(onStart="lookup-only"), coverage=dict(enabled=False),
            runner=dict(tierSize=1 if self.opt.load_delay_ms >= 100 else 4, backlogTierSize=210, timeoutMs=120000, nice=0),
            stop=dict(waitMs=0, blockOnKnownFailures=False, requireFullSuite=False))
        self.write("squeal.config.json", json.dumps(policy))
        self.record("settings", group="controlled" if controlled else "defaults", policy=policy)
        self.helper(0, 0)
        self.middle(0, 0)
        walk_depth = getattr(self.opt, "walk_depth", 0)
        for i in range(walk_depth):
            previous = "one.mjs" if i == 0 else f"walk{i-1}.mjs"
            self.write(f"src/walk{i}.mjs", f"export {{first}} from './{previous}';\n")
        previous = f"walk{walk_depth-1}.mjs" if walk_depth else "one.mjs"
        self.write("src/two.mjs", f"import {{first}} from './{previous}'; export const second=i=>first(i);\n")
        for i in range(self.n):
            if i >= self.half:
                self.write(f"src/independent/m{i}.mjs", "export const value=0;\n")
            self.write(self.testname(i), self.test(i))
        # Extra tracked directories ensure a production look crosses the 2,000-name
        # parallel threshold, without increasing the number of Vitest test files.
        for i in range(2100):
            self.write(f"tree/{i % 40}/{i}/item.txt", "fixture\n")
        self.git("add", ".")
        self.git("commit", "-qm", "generated fixture")
        self.clean = self.git("rev-parse", "HEAD")
        self.git("switch", "-c", "fixture-other")
        self.helper(2, 2)
        self.write("test/branch.test.mjs", self.test(300).replace("probe-300", "probe-998"))
        self.git("add", "src", "test/branch.test.mjs")
        self.git("commit", "-qm", "alternate helper and additional test")
        self.alternate = self.git("rev-parse", "HEAD")
        if self.opt.case == "B" and self.opt.kill_edit == "branch":
            self.branch_truth = self.truth("alternate-fixture-check")
        self.git("switch", "--detach", self.clean)
        self.baseline = self.truth("fixture-check")
        if len(self.baseline) != self.n or any(v != "pass" for v in self.baseline.values()):
            raise SetupError("generated fixture did not pass all files in plain Vitest")
        self.helper(1, -1)
        self.first_truth = self.truth("first-edit-oracle")
        if sum(v == "fail" for v in self.first_truth.values()) != 3:
            raise SetupError("first edit must fail exactly three named files")
        self.helper(0, 0)
        self.hook("session-start", "SessionStart")
        self.run("start")
        warm = self.run("run", "--all", "--wait", "120000", timeout=125)
        if warm["code"] != 0:
            raise SetupError("fixture warmup did not pass: " + str(warm))
        self.await_current(self.baseline)

    def truth(self, name):
        # The oracle is the runner's file outcomes, never the expected values
        # inferred from our generator. Keep its JSON and return code verbatim.
        output = self.out / f"truth-{self.round}-{name}.json"
        argv = ["node", self.source / "node_modules/vitest/vitest.mjs", "run",
                "--no-isolate", "--maxWorkers=2", "--reporter=json", "--outputFile", output]
        p = command(argv, self.root, self.env, timeout=90)
        self.record("plain-vitest", name=name, result=p)
        if p["code"] not in (0, 1) or not output.is_file():
            raise SetupError("plain Vitest unavailable")
        report = json.loads(output.read_text())
        rows = report.get("testResults", [])
        results = {}
        for row in rows:
            path = str(Path(row["name"]).relative_to(self.root))
            if row["status"] not in ("passed", "failed"):
                raise SetupError("plain Vitest file lacks a verdict: " + str(row))
            results[path] = "pass" if row["status"] == "passed" else "fail"
        if not results:
            raise SetupError("empty plain Vitest oracle")
        # JSON may contain scratch paths but contains no credentials.
        output.write_text(json.dumps(report).replace(str(self.scratch), "<scratch>").replace(str(self.source), "<source>"))
        return results

    def snapshot(self, root=None, wait=False):
        begun = (self.round, self.phase)
        args = ["status", "--json"]
        if wait:
            # A directory selects all files but never asks a missing file's run.
            args += ["--wait", "1"]
        p = self.run(*args, ".", root=root, timeout=5, log=False)
        if begun != (self.round, self.phase):
            self.record("crossed-edit-status", begun=begun)
            return None
        try:
            j = json.loads(p["stdout"])
            rows = j["selection"]["testFiles"]
        except (ValueError, KeyError, TypeError):
            self.record("invalid-status", result=p)
            return None
        label = self.root_name(root)
        current = {r["path"]: r.get("verdict") for r in rows if r["state"] == "current"}
        counts = dict(collections.Counter(r["state"] for r in rows))
        with self.lock:
            previous = self.last_current.get(label)
            if previous is None or self.current_sets[previous] != current:
                self.set_counter += 1
                cid = self.set_counter
                self.current_sets[cid] = current
                self.last_current[label] = cid
                changed = True
            else:
                cid = previous
                changed = False
            # Only the first full snapshot for a changed result set is retained,
            # until its plain oracle returns. The ring is bounded to 32 entries.
            key = (self.round, self.phase, label, cid)
            if key not in self.pending_raw:
                self.pending_raw[key] = j
                while len(self.pending_raw) > 32:
                    del self.pending_raw[next(iter(self.pending_raw))]
        if changed:
            self.record("current-set", id=cid, root=label, files=current)
        age = None if self.last_edit is None else round(1000 * (time.monotonic() - self.start - self.last_edit), 3)
        row = self.record("snapshot", revision=j.get("revision"), counts=counts,
                          notCurrent=len(rows)-len(current), currentSet=cid, root=label,
                          listed=j.get("testFilesListed"), refinedRevision=j.get("refinedRevision"),
                          runnerPartPending=j.get("runnerPartPending"),
                          listingOpen=j.get("testFilesListed") is False or j.get("runnerPartPending") is True,
                          ownCurrent=current.get(self.testname(0)),
                          otherReadersNotCurrent=sum(self.testname(i) not in current for i in range(1, self.half)),
                          ageSinceEditMs=age)
        with self.lock:
            self.snapshots.append(row)
        return rows

    def hook(self, entry, event, root=None):
        self.counter += 1
        cwd = root or self.root
        packet = dict(session_id=self.session + ("-peer" if root is not None and root == self.peer else ""),
                      cwd=str(cwd), permission_mode="default", hook_event_name=event,
                      transcript_path=str(self.scratch / "transcript.jsonl"), source="startup",
                      tool_name="Read", tool_input=dict(file_path=str(cwd / "src/helper.mjs")),
                      tool_use_id=f"probe-{self.counter}", tool_response="ok", stop_hook_active=False,
                      tool_calls=[dict(tool_name="Read", tool_input=dict(file_path=str(cwd / "src/helper.mjs")),
                                       tool_use_id=f"probe-{self.counter}", tool_output="ok", tool_output_error=False)])
        began = time.monotonic() - self.start
        p = self.run("hook", "claude-code", entry, root=root, stdin=json.dumps(packet), timeout=5, log=False)
        text = self.hook_text(p["stdout"])
        sentence = re.search(r"at least ([0-9]+) test files? that recent edits affect (?:is|are) still to be checked", text)
        lines = re.findall(r"(?m)^\s*(FAIL|PASS)\s+.*probe-([0-9]+)", text)
        row = self.record("hook-packet", event=event, response=p, began=began, root=self.root_name(root),
                          sentence=int(sentence.group(1)) if sentence else None, told=lines, hasMessage=bool(text.strip()))
        with self.lock:
            self.packets.append(row)
        return p

    def poll(self):
        i = 0
        while not self.stop.is_set():
            self.snapshot(wait=i % 5 == 4)
            if self.peer:
                self.snapshot(root=self.peer)
            i += 1
            self.stop.wait(.1)

    def hooks(self):
        i = 0
        entries = [("post-tool-use", "PostToolUse"), ("post-tool-batch", "PostToolBatch"), ("stop", "Stop")]
        while not self.stop.is_set():
            self.hook(*entries[i % len(entries)])
            i += 1
            self.stop.wait(.3)

    def await_current(self, truth, seconds=180):
        end = time.monotonic() + seconds
        matched = 0
        rows = None
        while time.monotonic() < end:
            rows = self.snapshot()
            if rows is not None:
                current = {r["path"]: r.get("verdict") for r in rows if r["state"] == "current"}
                matched = len(set(current) & set(truth))
                if current == truth:
                    # Read it again after hooks have had a chance to take news.
                    time.sleep(.5)
                    return True
            time.sleep(.15)
        states = {r["path"]: r for r in rows or []}
        missing = {p:states.get(p, {"state":"not-listed"}) for p,v in truth.items() if states.get(p,{}).get("state") != "current" or states.get(p,{}).get("verdict") != v}
        self.record("settle-timeout", expected=len(truth), matched=matched, missing=missing)
        return False

    def compare(self, truth, phase, start):
        with self.lock:
            snapshots = [s for s in self.snapshots if s["round"] == self.round and s["phase"] == phase and s["t"] >= start]
        wrong = []
        observations = 0
        saved = set()
        for s in snapshots:
            current = self.current_sets[s["currentSet"]]
            observations += len(current)
            for path, verdict in current.items():
                expected = truth.get(path)
                if verdict == expected:
                    continue
                wrong.append(dict(t=s["t"], path=path, got=verdict, expected=expected,
                                  root=s["root"], ageSinceEditMs=s["ageSinceEditMs"], revision=s["revision"]))
                key = (self.round, phase, s["root"], s["currentSet"])
                if key not in saved:
                    raw = self.pending_raw.get(key)
                    self.record("wrong-current-json", snapshot=s, status=raw, rawUnavailable=raw is None)
                    saved.add(key)
        return dict(currentObservations=observations, wrongCurrent=wrong, snapshots=len(snapshots))

    @staticmethod
    def hook_text(raw):
        try:
            j = json.loads(raw)
            return j.get("hookSpecificOutput", {}).get("additionalContext", j.get("reason", ""))
        except (ValueError, AttributeError):
            return raw

    def notifications(self, round_no):
        counts = collections.Counter()
        with self.lock:
            packets = [p for p in self.packets if p["round"] == round_no]
            samples = sorted(self.snapshots, key=lambda s:s["t"])
        checks = []
        for p in packets:
            for verdict, identifier in p["told"]:
                counts[f"{verdict}:{int(identifier):03}"] += 1
            before = [s for s in samples if s["root"] == p["root"] and s["t"] <= p["began"]]
            after = [s for s in samples if s["root"] == p["root"] and s["t"] >= p["t"]]
            a = before[-1] if before else None
            b = after[0] if after else None
            n = p["sentence"]
            item = dict(packetAt=p["t"], sentence=n,
                        before=None if a is None else {k:a[k] for k in ("t","revision","notCurrent","listed","listingOpen","refinedRevision")},
                        after=None if b is None else {k:b[k] for k in ("t","revision","notCurrent","listed","listingOpen","refinedRevision")},
                        told=p["told"], flags=[])
            if a and b:
                maximum = max(a["notCurrent"], b["notCurrent"])
                minimum = min(a["notCurrent"], b["notCurrent"])
                if n is not None and maximum == 0:
                    item["flags"].append("sentence-with-nothing-open")
                if n is not None and n > maximum:
                    item["flags"].append("sentence-exceeds-open")
                window = a["listingOpen"] and b["listingOpen"]
                if self.opt.version == "head" and p["hasMessage"] and window and minimum > len(p["told"]) and n is None:
                    item["flags"].append("missing-sentence-during-open-news")
            if p["hasMessage"]:
                checks.append(item)
                self.record("sentence-check", **item)
        return dict(counts=dict(counts), sentences=checks, baseHasNoSentence=self.opt.version == "base")

    def measure_listing(self):
        self.phase = "calibration"
        durations = []
        for stamp in [-10]:
            if self.opt.kill_edit == "branch":
                self.git("switch", "-f", "--detach", self.alternate)
            else:
                self.helper(1, stamp)
            began = time.monotonic()
            opened = None
            while time.monotonic() - began < 60:
                self.snapshot()
                with self.lock:
                    sample = self.snapshots[-1]
                if sample["listingOpen"]:
                    opened = opened or time.monotonic()
                elif opened is not None:
                    durations.append(1000 * (time.monotonic() - opened))
                    break
                time.sleep(.02)
            if self.opt.kill_edit == "branch":
                self.git("switch", "-f", "--detach", self.clean)
            else:
                self.helper(0, 0)
            self.await_current(self.baseline)
        if durations:
            self.listing_ms = sum(durations) / len(durations)
        self.record("listing-calibration", durationsMs=durations, selectedMs=self.listing_ms)
        if self.listing_ms <= 0:
            raise SetupError("no measurable full listing window")

    def mutate_second(self, variant, stamp):
        label = ["old-text", "second-helper-edit", "import-edit", "new-test", "delete-test",
                 "rename-test", "branch-switch", "cut-of-cut", "shared-worktrees"][variant]
        if variant == 0:
            self.helper(0, 0)
        elif variant == 1:
            self.helper(2, stamp)
        elif variant == 2:
            self.middle(1, stamp)
        elif variant == 3:
            self.write("test/new.test.mjs", self.test(1).replace("probe-001", "probe-999"))
        elif variant == 4:
            (self.root / self.testname(min(self.half-2, 208))).unlink()
        elif variant == 5:
            (self.root / self.testname(min(self.half-2, 208))).rename(self.root / "test/renamed.test.mjs")
        elif variant == 6:
            before = self.git("rev-parse", "HEAD")
            self.git("switch", "-f", "--detach", self.alternate)
            after = self.git("rev-parse", "HEAD")
            self.record("branch-switch", before=before, after=after)
            if before == after:
                raise SetupError("branch-switch probe did not move HEAD")
        elif variant == 7:
            self.helper(2, stamp)
            time.sleep(.15)
            self.helper(3, stamp + 1)
            time.sleep(.15)
            self.helper(1, stamp + 2)
        elif variant == 8:
            if self.peer is None:
                peer = self.scratch / f"peer-{self.round}"
                self.git("worktree", "add", "--no-checkout", "--detach", str(peer), self.clean)
                (peer / "node_modules").symlink_to(self.source / "node_modules", target_is_directory=True)
                self.git("restore", "--source", self.clean, "--staged", "--worktree", "--", ".", root=peer)
                self.peer = peer
                # The peer ends with the same tested files and can share keys.
                self.helper_peer(1, stamp)
                self.hook("session-start", "SessionStart", root=peer)
                self.run("start", root=peer)
            else:
                self.helper_peer(1, stamp)
        self.last_edit = time.monotonic() - self.start
        self.record("second-change", label=label, stamp=stamp)
        return label

    def helper_peer(self, mode, stamp):
        self.write("src/helper.mjs", self.helper_text(mode, stamp), root=self.peer)

    def kill_daemon(self):
        # Require both this exact binary and this scratch common directory in
        # argv. No unrelated process is signalled.
        found = []
        common = str(self.root / ".git")
        for proc in Path("/proc").iterdir():
            if not proc.name.isdigit():
                continue
            try:
                args = (proc / "cmdline").read_bytes().split(b"\0")
                if common.encode() in args and any(a in args for a in (b"--serve-live", b"--serve-live-inherited", b"daemon")):
                    if (proc / "exe").resolve() != self.binary:
                        continue
                    os.kill(int(proc.name), signal.SIGKILL)
                    found.append(int(proc.name))
            except (FileNotFoundError, ProcessLookupError, PermissionError):
                pass
        self.record("sigkill", pids=found)
        if len(found) != 1:
            raise SetupError(f"expected one owned daemon, found {found}")

    def rounds(self):
        self.prepare()
        pool = concurrent.futures.ThreadPoolExecutor(max_workers=2)
        threads = [pool.submit(self.poll), pool.submit(self.hooks)]
        try:
            if self.opt.case == "B" and self.listing_ms <= 0:
                self.measure_listing()
            for local in range(self.opt.rounds):
                if time.monotonic() - self.start > 510:
                    self.record("budget-exhausted", completed=len(self.results))
                    break
                self.round = self.opt.shard * 100 + local
                stamp = (self.round + 1) * 100
                # Restore explicit generated paths; no wildcard deletion or clean.
                self.phase = "reset"
                self.git("switch", "-f", "--detach", self.clean)
                self.git("restore", "--source", self.clean, "--", "src", "test")
                for extra in ["test/new.test.mjs", "test/renamed.test.mjs"]:
                    p = self.root / extra
                    if p.exists():
                        p.unlink()
                self.helper(0, 0)
                self.middle(0, 0)
                if self.peer:
                    self.helper_peer(0, 0)
                reset_settled = self.await_current(self.baseline)
                with self.lock:
                    before_edit = self.snapshots[-1] if self.snapshots else {}
                    self.snapshots = []
                    self.packets = []
                    self.pending_raw = {}
                first_start = time.monotonic() - self.start
                self.phase = "editing-first"
                if self.opt.case == "B" and self.opt.kill_edit == "branch":
                    self.git("switch", "-f", "--detach", self.alternate)
                    self.last_edit = time.monotonic() - self.start
                else:
                    self.helper(1, stamp + 1)
                self.phase = "first-edit"
                delay = self.rand.uniform(self.opt.first_delay_min, self.opt.first_delay_max) if self.opt.first_delay is None else self.opt.first_delay
                kill_window = None
                if self.opt.case == "B":
                    delay = self.rand.uniform(0, self.listing_ms / 1000 + 1)
                    time.sleep(delay)
                    with self.lock:
                        at_kill = self.snapshots[-1] if self.snapshots else before_edit
                        told_before_kill = [p for p in self.packets if p["began"] >= first_start and any(v == "FAIL" and identifier == "000" for v,identifier in p["told"])]
                    kill_window = dict(edit=self.opt.kill_edit, listingMs=self.listing_ms, delayMs=delay*1000,
                                       listedAtKill=at_kill.get("listed"), listingOpenAtKill=at_kill.get("listingOpen"),
                                       ownCurrent=at_kill.get("ownCurrent"), notCurrent=at_kill.get("notCurrent"),
                                       ownTestAlreadyTold=bool(told_before_kill), observationAt=at_kill.get("t"),
                                       observationAgeMs=1000*(time.monotonic()-self.start-at_kill["t"]) if at_kill else None)
                    self.record("kill-window", **kill_window)
                    second_began = time.monotonic() - self.start
                    self.kill_daemon()
                    self.phase = "final"
                    start = time.monotonic() - self.start
                    self.run("start")
                    label = "SIGKILL-restart"
                else:
                    time.sleep(delay)
                    second_began = time.monotonic() - self.start
                    self.phase = "changing"
                    variant = self.opt.variant if self.opt.variant is not None else (self.opt.shard * 10 + local) % 9
                    label = self.mutate_second(variant, stamp + 1)
                    self.phase = "final"
                    start = time.monotonic() - self.start
                first_truth = self.branch_truth if self.opt.case == "B" and self.opt.kill_edit == "branch" else self.first_truth
                first = self.compare(first_truth, "first-edit", first_start)
                truth = self.truth("final")
                settled = self.await_current(truth)
                if self.opt.drain_news:
                    time.sleep(2)
                    for _ in range(4):
                        self.hook("post-tool-batch", "PostToolBatch")
                    self.snapshot()
                final = self.compare(truth, "final", start)
                self.phase = "fixing"
                self.helper(0, 0)
                self.middle(0, 0)
                if self.peer:
                    self.helper_peer(0, 0)
                self.phase = "fixed"
                fixed_start = time.monotonic() - self.start
                fixed_truth = self.truth("fixed")
                fixed_settled = self.await_current(fixed_truth)
                if self.opt.drain_news:
                    time.sleep(2)
                # Four extra hooks check duplicate delivery after settlement.
                for _ in range(4):
                    self.hook("post-tool-batch", "PostToolBatch")
                self.snapshot()
                fixed = self.compare(fixed_truth, "fixed", fixed_start)
                result = dict(round=self.round, label=label, delay=delay, first=first, final=final, resetSettled=reset_settled, killWindow=kill_window,
                              fixed=fixed, settled=settled, fixedSettled=fixed_settled,
                              told=self.notifications(self.round),
                              expectedFinal=dict(files=len(truth),failures=[p for p,v in truth.items() if v=="fail"]),
                              expectedFixed=dict(files=len(fixed_truth),failures=[p for p,v in fixed_truth.items() if v=="fail"]))
                with self.lock:
                    before_second = [s for s in self.snapshots if s["t"] <= second_began]
                result["lastBeforeSecond"] = before_second[-1] if before_second else before_edit
                result["secondChangeAt"] = second_began
                result["firstChangeAt"] = first_start
                result["beforeEditRevision"] = before_edit.get("revision")
                self.results.append(result)
                self.record("round-result", result=result)
                self.save()
                if self.peer:
                    peer = self.peer
                    self.peer = None
                    self.run("stop", root=peer)
        finally:
            self.stop.set()
            for future in threads:
                future.result(timeout=15)
            pool.shutdown()
            self.run("stop")
            if self.peer:
                self.run("stop", root=self.peer)
            self.save()

    def save(self):
        summary = dict(case=self.opt.case, version=self.opt.version, binary=self.opt.version,
                       sha=BASE if self.opt.version == "base" else "a8f7c1c1f0dc0a2af0ccdb3f6e26eea22a5a7ff8" if self.opt.version == "final" else HEAD,
                       planned=self.opt.rounds, group=self.opt.settings_group,
                       loadDelayMs=self.opt.load_delay_ms, killEdit=self.opt.kill_edit,
                       fixtureFiles=self.n, helperReaders=self.half,
                       walkDepth=getattr(self.opt, "walk_depth", 0),
                       lookupDelayMs=getattr(self.opt, "lookup_delay_ms", 0),
                       dataReads=getattr(self.opt, "data_reads", False),
                       listingWindowMs=self.listing_ms, attempted=len(self.results),
                       completed=sum("final" in r for r in self.results), results=self.results)
        (self.out / "results.json").write_text(json.dumps(summary, indent=2))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True)
    parser.add_argument("--binary", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--version", choices=["base", "head", "final"], required=True)
    parser.add_argument("--case", choices=["A", "B"], required=True)
    parser.add_argument("--shard", type=int, required=True)
    parser.add_argument("--rounds", type=int, required=True)
    parser.add_argument("--kill-window-ms", type=float, default=0)
    parser.add_argument("--settings-group", choices=["defaults", "controlled"], required=True)
    parser.add_argument("--load-delay-ms", type=int, default=15)
    parser.add_argument("--kill-edit", choices=["helper", "branch"], default="helper")
    parser.add_argument("--first-delay", type=float)
    parser.add_argument("--files", type=int, default=N)
    parser.add_argument("--helper-readers", type=int, default=HALF)
    parser.add_argument("--walk-depth", type=int, default=0)
    parser.add_argument("--lookup-delay-ms", type=int, default=0)
    parser.add_argument("--first-delay-min", type=float, default=0)
    parser.add_argument("--first-delay-max", type=float, default=6)
    parser.add_argument("--drain-news", action="store_true")
    parser.add_argument("--data-reads", action="store_true")
    parser.add_argument("--variant", type=int, choices=range(9))
    opt = parser.parse_args()
    trial = Trial(opt)
    try:
        trial.rounds()
    except Exception as e:
        trial.record("driver-error", type=type(e).__name__, error=str(e))
        trial.save()
        raise


if __name__ == "__main__":
    main()
