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
        return row

    def run(self, *args, root=None, stdin=None, timeout=60):
        result = command([self.binary, *args], root or self.root, self.env, stdin, timeout)
        self.record("command", args=list(args), result=result, root="peer" if root == self.peer else "anchor")
        return result

    def git(self, *args, root=None):
        p = command(["git", *args], root or self.root, self.env)
        if p["code"] != 0:
            raise SetupError(f"git {args}: {p}")
        return p["stdout"].strip()

    def write(self, name, text, root=None):
        path = (root or self.root) / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        self.record("write", path=name, sha256=hashlib.sha256(text.encode()).hexdigest())

    def helper(self, mode, stamp):
        self.write("src/helper.mjs", f"export const stamp={stamp}; export const value=i=>i%4===0?{mode}:0;\n")

    def middle(self, offset, stamp):
        self.write("src/one.mjs", f"import {{value}} from './helper.mjs'; export const first=i=>value(i)+(i%2?{offset}:0); // {stamp}\n")

    @staticmethod
    def testname(i):
        return "test/helper.test.mjs" if i == 0 else f"test/t{i:03}.test.mjs"

    def test(self, i):
        if i < HALF:
            load = "import {second} from '../src/two.mjs';"
            value = f"second({i})"
        else:
            load = f"import {{value}} from '../src/independent/m{i}.mjs';"
            value = "value"
        return (f"import {{it,expect}} from 'vitest'; {load}\n"
                f"it('probe-{i:03}',async()=>{{await new Promise(r=>setTimeout(r,{i % 7}));expect({value}).toBe(0);}});\n")

    def prepare(self):
        self.git("init", "-q")
        self.git("config", "user.name", "Squeal review probe")
        self.git("config", "user.email", "probe@example.invalid")
        self.write(".gitignore", "node_modules/\n")
        self.write("package.json", json.dumps(dict(name="review-1076", private=True, type="module")))
        (self.root / "node_modules").symlink_to(self.source / "node_modules", target_is_directory=True)
        self.write("vitest.config.mjs", "export default {test:{include:['test/*.test.mjs'],cache:false,isolate:false,maxWorkers:2,fileParallelism:true},plugins:[{name:'probe-window',async load(id){if(id.includes('/test/')&&id.endsWith('.mjs'))await new Promise(r=>setTimeout(r,15));}}]};\n")
        self.write("squeal.config.json", json.dumps(dict(
            baseline=dict(onStart="lookup-only"), coverage=dict(enabled=False),
            runner=dict(tierSize=4, backlogTierSize=210, timeoutMs=120000, nice=0),
            stop=dict(waitMs=0, blockOnKnownFailures=False, requireFullSuite=False))))
        self.helper(0, 0)
        self.middle(0, 0)
        self.write("src/two.mjs", "import {first} from './one.mjs'; export const second=i=>first(i);\n")
        for i in range(N):
            if i >= HALF:
                self.write(f"src/independent/m{i}.mjs", "export const value=0;\n")
            self.write(self.testname(i), self.test(i))
        # Extra tracked directories ensure a production look crosses the 2,000-name
        # parallel threshold, without increasing the number of Vitest test files.
        for i in range(2100):
            self.write(f"tree/{i % 40}/{i}/item.txt", "fixture\n")
        self.git("add", ".")
        self.git("commit", "-qm", "generated fixture")
        self.clean = self.git("rev-parse", "HEAD")
        truth = self.truth("fixture-check")
        if len(truth) != N or any(v != "pass" for v in truth.values()):
            raise SetupError("generated fixture did not pass all 420 files in plain Vitest")
        self.hook("session-start", "SessionStart")
        self.run("start")
        warm = self.run("run", "--all", "--wait", "120000", timeout=125)
        if warm["code"] != 0:
            raise SetupError("fixture warmup did not pass: " + str(warm))
        self.await_current(truth, 40)

    def truth(self, name):
        # The oracle is the runner's file outcomes, never the expected values
        # inferred from our generator. Keep its JSON and return code verbatim.
        output = self.out / f"truth-{self.round}-{name}.json"
        argv = ["node", self.source / "node_modules/vitest/vitest.mjs", "run",
                "--reporter=json", "--outputFile", output]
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
        p = self.run(*args, ".", root=root, timeout=5)
        if begun != (self.round, self.phase):
            self.record("crossed-edit-status", begun=begun)
            return None
        try:
            j = json.loads(p["stdout"])
            rows = j["selection"]["testFiles"]
        except (ValueError, KeyError, TypeError):
            self.record("invalid-status", result=p)
            return None
        row = self.record("snapshot", status=j, root="peer" if root == self.peer else "anchor")
        with self.lock:
            self.snapshots.append(row)
        return rows

    def hook(self, entry, event, root=None):
        self.counter += 1
        cwd = root or self.root
        packet = dict(session_id=self.session + ("-peer" if root == self.peer else ""),
                      cwd=str(cwd), permission_mode="default", hook_event_name=event,
                      transcript_path=str(self.scratch / "transcript.jsonl"), source="startup",
                      tool_name="Read", tool_input=dict(file_path=str(cwd / "src/helper.mjs")),
                      tool_use_id=f"probe-{self.counter}", tool_response="ok", stop_hook_active=False,
                      tool_calls=[dict(tool_name="Read", tool_input=dict(file_path=str(cwd / "src/helper.mjs")),
                                       tool_use_id=f"probe-{self.counter}", tool_output="ok", tool_output_error=False)])
        p = self.run("hook", "claude-code", entry, root=root, stdin=json.dumps(packet), timeout=5)
        row = self.record("hook-packet", event=event, response=p)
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

    def await_current(self, truth, seconds=45):
        end = time.monotonic() + seconds
        matched = 0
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
        self.record("settle-timeout", expected=len(truth), matched=matched)
        return False

    def compare(self, truth, phase, start):
        with self.lock:
            snapshots = [s for s in self.snapshots if s["round"] == self.round and s["phase"] == phase and s["t"] >= start]
        wrong = []
        observations = 0
        for s in snapshots:
            for f in s["status"]["selection"]["testFiles"]:
                if f["state"] != "current":
                    continue
                observations += 1
                expected = truth.get(f["path"])
                if f.get("verdict") != expected:
                    wrong.append(dict(t=s["t"], path=f["path"], got=f.get("verdict"), expected=expected, root=s["root"]))
        return dict(currentObservations=observations, wrongCurrent=wrong, snapshots=len(snapshots))

    def notifications(self, round_no):
        counts = collections.Counter()
        with self.lock:
            packets = [p for p in self.packets if p["round"] == round_no]
        for p in packets:
            raw = p["response"]["stdout"]
            try:
                j = json.loads(raw)
                text = j.get("hookSpecificOutput", {}).get("additionalContext", j.get("reason", ""))
            except ValueError:
                text = raw
            for line in text.splitlines():
                m = re.match(r"\s*(FAIL|PASS)\s+.*probe-(\d+)", line)
                if m:
                    counts[f"{m[1]}:{int(m[2]):03}"] += 1
        return dict(counts)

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
            (self.root / self.testname(208)).unlink()
        elif variant == 5:
            (self.root / self.testname(208)).rename(self.root / "test/renamed.test.mjs")
        elif variant == 6:
            # Restore a committed tree by an ordinary branch switch. The edit is
            # uncommitted; -f discards only this generated fixture's changes.
            self.git("switch", "-f", "--detach", self.clean)
        elif variant == 7:
            self.helper(2, stamp)
            time.sleep(.15)
            self.helper(3, stamp + 1)
            time.sleep(.15)
            self.helper(1, stamp + 2)
        elif variant == 8:
            if self.peer is None:
                peer = self.scratch / f"peer-{self.round}"
                self.git("worktree", "add", "--detach", str(peer), self.clean)
                (peer / "node_modules").symlink_to(self.source / "node_modules", target_is_directory=True)
                self.peer = peer
                # The peer ends with the same tested files and can share keys.
                self.helper_peer(1, stamp)
                self.hook("session-start", "SessionStart", root=peer)
                self.run("start", root=peer)
            else:
                self.helper_peer(1, stamp)
        self.record("second-change", label=label, stamp=stamp)
        return label

    def helper_peer(self, mode, stamp):
        self.write("src/helper.mjs", f"export const stamp={stamp}; export const value=i=>i%4===0?{mode}:0;\n", root=self.peer)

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
            for local in range(self.opt.rounds):
                if time.monotonic() - self.start > 510:
                    self.record("budget-exhausted", completed=len(self.results))
                    break
                self.round = self.opt.shard * self.opt.rounds + local
                stamp = (self.round + 1) * 100
                # Restore explicit generated paths; no wildcard deletion or clean.
                self.phase = "reset"
                self.git("restore", "--source", self.clean, "--", "src", "test")
                for extra in ["test/new.test.mjs", "test/renamed.test.mjs"]:
                    p = self.root / extra
                    if p.exists():
                        p.unlink()
                self.helper(0, stamp)
                self.middle(0, stamp)
                if self.peer:
                    self.helper_peer(0, stamp)
                baseline = self.truth("reset")
                if not self.await_current(baseline):
                    self.results.append(dict(round=self.round, setup="reset did not settle"))
                    break
                self.phase = "first-edit"
                self.helper(1, stamp + 1)
                delay = self.rand.uniform(0, 6)
                if self.opt.case == "B":
                    # Restart itself is the only stimulus after SIGKILL. Source
                    # status and directory snapshots never request a missing run.
                    # Admit only a witnessed open listing, then choose a short
                    # random offset inside that window. Save both boundaries.
                    end = time.monotonic() + 10
                    while time.monotonic() < end:
                        self.snapshot()
                        with self.lock:
                            last = self.snapshots[-1]["status"] if self.snapshots else {}
                        if last.get("testFilesListed") is False:
                            break
                        time.sleep(.02)
                    else:
                        self.results.append(dict(round=self.round, setup="no witnessed open listing for SIGKILL"))
                        self.save()
                        continue
                    delay = self.rand.uniform(0, .1)
                    time.sleep(delay)
                    self.kill_daemon()
                    self.phase = "final"
                    start = time.monotonic() - self.start
                    self.run("start")
                    label = "SIGKILL-restart"
                else:
                    time.sleep(delay)
                    self.phase = "changing"
                    label = self.mutate_second(self.round % 9, stamp + 1)
                    self.phase = "final"
                    start = time.monotonic() - self.start
                truth = self.truth("final")
                settled = self.await_current(truth)
                final = self.compare(truth, "final", start)
                self.phase = "fixing"
                self.helper(0, stamp + 9)
                self.middle(0, stamp + 9)
                if self.peer:
                    self.helper_peer(0, stamp + 9)
                self.phase = "fixed"
                fixed_start = time.monotonic() - self.start
                fixed_truth = self.truth("fixed")
                fixed_settled = self.await_current(fixed_truth)
                # Four extra hooks check duplicate delivery after settlement.
                for _ in range(4):
                    self.hook("post-tool-batch", "PostToolBatch")
                fixed = self.compare(fixed_truth, "fixed", fixed_start)
                result = dict(round=self.round, label=label, delay=delay, final=final,
                              fixed=fixed, settled=settled, fixedSettled=fixed_settled,
                              told=self.notifications(self.round), expectedFinal=truth,
                              expectedFixed=fixed_truth)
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
                       sha=BASE if self.opt.version == "base" else HEAD,
                       planned=self.opt.rounds, attempted=len(self.results),
                       completed=sum("final" in r for r in self.results), results=self.results)
        (self.out / "results.json").write_text(json.dumps(summary, indent=2))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True)
    parser.add_argument("--binary", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--version", choices=["base", "head"], required=True)
    parser.add_argument("--case", choices=["A", "B"], required=True)
    parser.add_argument("--shard", type=int, required=True)
    parser.add_argument("--rounds", type=int, required=True)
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
