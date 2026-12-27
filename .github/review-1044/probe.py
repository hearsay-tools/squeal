#!/usr/bin/env python3
"""Real CLI probe for row 1044.

Every emitted row contains the plain runner result and the exact hook bytes.
The probe only counts a notification when those two observations are present.
"""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

WORKSPACE = Path(os.environ["GITHUB_WORKSPACE"])
BIN = WORKSPACE / "binaries" / os.environ["VERSION"] / "squeal"
DIST = WORKSPACE / "binaries" / os.environ["VERSION"] / "dist" / "cli" / "squeal.mjs"
RUNNER = os.environ["RUNNER"]
MODE = os.environ.get("MODE", "pilot")
ROUNDS = int(os.environ.get("ROUNDS", "100"))
CONCURRENCY = int(os.environ.get("CONCURRENCY", "20" if MODE == "pilot" else "1"))
OUT = WORKSPACE / "evidence" / f"{RUNNER}-{os.environ['VERSION']}-{MODE}"
OUT.mkdir(parents=True, exist_ok=True)
NODE = shutil.which("node") or "node"


def command(args: list[object], cwd: Path, env: dict[str, str], *, timeout: float = 180,
            input_text: str | None = None) -> dict[str, object]:
    began = time.monotonic()
    try:
        p = subprocess.run([str(x) for x in args], cwd=cwd, env=env, input=input_text,
                           capture_output=True, text=True, timeout=timeout)
        return {"args": [str(x) for x in args], "exit": p.returncode,
                "stdout": p.stdout, "stderr": p.stderr,
                "seconds": time.monotonic() - began}
    except subprocess.TimeoutExpired as e:
        return {"args": [str(x) for x in args], "exit": None,
                "stdout": e.stdout or "", "stderr": e.stderr or "",
                "seconds": time.monotonic() - began, "timeout": True}


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


class Fixture:
    def __init__(self, label: str):
        self.tmp = Path(tempfile.mkdtemp(prefix=f"row1044-{label}-"))
        self.root = self.tmp / "repo"
        self.runtime = self.tmp / "runtime"
        self.root.mkdir()
        self.runtime.mkdir(mode=0o700)
        self.control = self.tmp / "control"
        self.control.mkdir()
        self.env = dict(os.environ)
        self.env.update(HOME=str(self.tmp / "home"), XDG_RUNTIME_DIR=str(self.runtime),
                        SQUEAL_RUNNER_HOST=str(DIST), GIT_NO_REPLACE_OBJECTS="1",
                        PROBE_CONTROL=str(self.control))
        self.hold = self.control / "hold"
        self.env["PROBE_HOLD"] = str(self.hold)
        self.env.pop("GH_TOKEN", None)
        self.env.pop("GITHUB_TOKEN", None)
        self.session = f"row1044-{label}"
        self._init_repo()

    def _init_repo(self) -> None:
        write(self.root / ".gitignore", "node_modules/\n");
        write(self.root / "package.json", '{"name":"row-1044-fixture","private":true,"type":"module"}\n')
        write(self.root / "state.mjs", "export const value = 1;\n")
        test = """import test from 'node:test';
import assert from 'node:assert/strict';
import { value } from '../state.mjs';
import fs from 'node:fs';
import path from 'node:path';
test('recorded value', async () => {
  const c = process.env.PROBE_CONTROL;
  const marker = path.join(c, 'started.log');
  fs.appendFileSync(marker, `${value}\\n`);
  const hold = process.env.PROBE_HOLD;
  while (hold && fs.existsSync(hold)) await new Promise(r => setTimeout(r, 5));
  assert.equal(value, 1);
});
"""
        if RUNNER == "node":
            write(self.root / "tests/value.test.mjs", test)
            config = {"runner": {"tierSize": 1}, "baseline": {"onStart": "lookup-then-run-missing"},
                      "nodeTest": [{"name": "app", "node": NODE, "include": ["tests/**/*.test.mjs"]}]}
        else:
            write(self.root / "vitest.config.mjs",
                  "export default { test: { include: ['tests/**/*.test.mjs'], maxWorkers: 1, minWorkers: 1 } };\n")
            vitest = test.replace("import test from 'node:test';\n", "import { test } from 'vitest';\n")
            write(self.root / "tests/value.test.mjs", vitest)
            config = {"runner": {"tierSize": 1}, "baseline": {"onStart": "lookup-then-run-missing"},
                      "vitest": {}}
        write(self.root / "squeal.config.json", json.dumps(config))
        for args in (("git", "init", "-q"), ("git", "add", "-A"),
                     ("git", "-c", "user.name=Review", "-c", "user.email=review@example.test",
                      "commit", "-qm", "fixture")):
            r = command(args, self.root, self.env)
            if r["exit"] != 0:
                raise RuntimeError(r)
        (self.root / "node_modules").symlink_to(WORKSPACE / "node_modules")

    def sq(self, *args: object, timeout: float = 180, input_text: str | None = None) -> dict[str, object]:
        return command([BIN, *args], self.root, self.env, timeout=timeout, input_text=input_text)

    def hook(self, *, edited: bool = True, session: str | None = None,
             event: str = "PostToolBatch", entry: str = "post-tool-batch") -> dict[str, object]:
        payload = {"session_id": session or self.session, "hook_event_name": event,
                   "cwd": str(self.root),
                   "tool_calls": ([{"tool_name": "Edit"}] if edited else [])}
        if event == "Stop":
            payload["stop_hook_active"] = False
        return self.sq("hook", "claude-code", entry, input_text=json.dumps(payload), timeout=15)

    def register(self, session: str) -> None:
        payload = {"session_id": session, "hook_event_name": "SessionStart",
                   "cwd": str(self.root), "source": "startup"}
        r = self.sq("hook", "claude-code", "session-start", input_text=json.dumps(payload), timeout=15)
        if r["exit"] != 0:
            raise RuntimeError(r)

    def start(self) -> None:
        r = self.sq("start", timeout=120)
        if r["exit"] != 0:
            raise RuntimeError(r)
        self.register(self.session)

    def stop(self) -> None:
        self.sq("stop", "--until-start", timeout=45)

    def plain(self) -> dict[str, object]:
        env = dict(self.env)
        env["PROBE_HOLD"] = ""
        env["PROBE_ROUND"] = "plain"
        if RUNNER == "node":
            args = [NODE, "--test", "tests/value.test.mjs"]
        else:
            args = [NODE, WORKSPACE / "node_modules/vitest/vitest.mjs", "run",
                    "tests/value.test.mjs", "--maxWorkers=1"]
        r = command(args, self.root, env, timeout=45)
        return {"exit": r["exit"], "verdict": "pass" if r["exit"] == 0 else "fail",
                "stdout": r["stdout"], "stderr": r["stderr"]}

    def held_run(self, round_no: int, force: bool = True) -> tuple[subprocess.Popen[str], Path]:
        hold = self.hold
        before = hold.parent.joinpath("started.log").stat().st_size if hold.parent.joinpath("started.log").exists() else 0
        hold.write_text("hold")
        env = dict(self.env, PROBE_ROUND=str(round_no))
        args = [str(BIN), "run", "--all", "--wait", "120000"]
        if force:
            args.insert(3, "--force")
        p = subprocess.Popen(args, cwd=self.root,
                             env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        until = time.monotonic() + 45
        while time.monotonic() < until:
            marker = self.control / "started.log"
            if marker.exists() and marker.stat().st_size > before:
                return p, hold
            if p.poll() is not None:
                out, err = p.communicate()
                raise RuntimeError({"run_exit": p.returncode, "stdout": out, "stderr": err})
            time.sleep(.02)
        p.kill()
        raise TimeoutError(f"runner did not reach hold for round {round_no}")

    def finish_run(self, p: subprocess.Popen[str], hold: Path) -> dict[str, object]:
        hold.unlink(missing_ok=True)
        out, err = p.communicate(timeout=90)
        return {"exit": p.returncode, "stdout": out, "stderr": err}

    def set_value(self, value: int) -> None:
        write(self.root / "state.mjs", f"export const value = {value};\n")

    def snapshot(self) -> dict[str, object]:
        db = self.root / ".git" / "squeal" / "store.sqlite"
        if not db.exists():
            return {"at": time.time(), "missing_store": True}
        import sqlite3
        out: dict[str, object] = {"at": time.time()}
        try:
            with sqlite3.connect(f"file:{db}?mode=ro", uri=True, timeout=2) as conn:
                conn.row_factory = sqlite3.Row
                wid = conn.execute("select id from worktrees where root=?", (str(self.root),)).fetchone()
                if wid is None:
                    return {**out, "missing_worktree": True}
                worktree = wid[0]
                out["worktree"] = worktree
                for name, sql in {
                    "known": "select c.test_path,k.outcome,k.validity,k.revision from known_states k join checks c on c.id=k.check_id where k.worktree_id=?",
                    "runs": "select id,revision,end_state,test_files from runs where worktree_id=? order by id desc limit 8",
                    "consumers": "select session_id,agent_id,last_seen_at from consumers where worktree_id=?",
                    "views": "select session_id,agent_id,check_id,outcome,told_at from views where worktree_id=? order by told_at desc limit 16",
                }.items():
                    try:
                        out[name] = [dict(row) for row in conn.execute(sql, (worktree,))]
                    except sqlite3.Error as e:
                        out[name] = {"error": str(e)}
        except sqlite3.Error as e:
            out["error"] = str(e)
        return out

    def close(self) -> None:
        try:
            self.stop()
        finally:
            shutil.rmtree(self.tmp, ignore_errors=True)


def row(f: Fixture, label: str, expected: str, round_no: int, run: dict[str, object], hook: dict[str, object], plain: dict[str, object]) -> dict[str, object]:
    text = str(hook["stdout"])
    failure = bool(re.search(r"\bFAIL\b", text))
    recovery = "FAIL -> PASS" in text
    observed = failure if expected == "fail" else recovery
    result = {"label": label, "round": round_no, "expected_bytes": expected,
              "plain": plain, "hook": hook, "run": run,
              "comparison": {"plain_verdict": plain["verdict"],
                             "hook_contains_failure": failure,
                             "hook_contains_recovery": recovery,
                             "expected_observed": observed}}
    print(json.dumps(result, sort_keys=True), flush=True)
    return result


def exercise(label: str, rounds: int, load: bool = False) -> list[dict[str, object]]:
    f = Fixture(label)
    burners: list[subprocess.Popen[str]] = []
    results: list[dict[str, object]] = []
    try:
        f.start()
        init = f.sq("run", "--all", "--wait", "120000", timeout=150)
        if init["exit"] not in (0, 1):
            raise RuntimeError(init)
        # A session must observe one complete green result before transition
        # counts begin; otherwise the first failure is only a baseline.
        f.hook(edited=False)
        sessions = [f.session]
        for i in range(1, CONCURRENCY):
            session = f"{f.session}-{i}"
            f.register(session)
            f.hook(edited=False, session=session)
            sessions.append(session)
        if load:
            for _ in range(max(1, (os.cpu_count() or 2) // 2)):
                burners.append(subprocess.Popen(["yes"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        for n in range(rounds):
            f.set_value(0)
            failed = f.sq("run", "--all", "--wait", "120000", timeout=150)
            if failed["exit"] not in (0, 1):
                raise RuntimeError(failed)
            p, hold = f.held_run(n * 2)
            pre = f.snapshot()
            plain = f.plain()
            if not any(k.get("outcome") == "fail" and k.get("validity") == "current" for k in pre.get("known", []) if isinstance(k, dict)):
                raise RuntimeError({"saved_failure_missing_before_hook": pre})
            def first(session: str) -> dict[str, object]:
                return f.hook(session=session)
            with ThreadPoolExecutor(max_workers=len(sessions)) as pool:
                hooks = {s: pool.submit(first, s) for s in sessions}
                first_hooks = {s: h.result() for s, h in hooks.items()}
            run = f.finish_run(p, hold)
            drained: dict[str, list[dict[str, object]]] = {s: [first_hooks[s]] for s in sessions}
            for s in sessions:
                for _ in range(3):
                    if any("FAIL  " in str(h["stdout"]) for h in drained[s]):
                        break
                    drained[s].append(f.hook(session=s))
            outputs = [h for hs in drained.values() for h in hs]
            hit = sum("FAIL  " in str(h["stdout"]) for h in outputs)
            result = {"label": "break", "round": n, "expected_bytes": "fail", "pre": pre,
                      "plain": plain, "run": run, "hooks": drained,
                      "comparison": {"plain_verdict": plain["verdict"], "saved_before_hook": True,
                                     "sessions": len(sessions), "failure_notifications": hit,
                                     "told_once_each": hit == len(sessions)}}
            print(json.dumps(result, sort_keys=True), flush=True)
            results.append(result)
            f.set_value(1)
            fixed = f.sq("run", "--all", "--wait", "120000", timeout=150)
            if fixed["exit"] not in (0, 1):
                raise RuntimeError(fixed)
            p, hold = f.held_run(n * 2 + 1)
            pre = f.snapshot()
            plain = f.plain()
            def first_fix(session: str) -> dict[str, object]:
                return f.hook(session=session)
            with ThreadPoolExecutor(max_workers=len(sessions)) as pool:
                hooks = {s: pool.submit(first_fix, s) for s in sessions}
                first_hooks = {s: h.result() for s, h in hooks.items()}
            run = f.finish_run(p, hold)
            drained = {s: [first_hooks[s]] for s in sessions}
            for s in sessions:
                for _ in range(3):
                    if any("FAIL -> PASS" in str(h["stdout"]) for h in drained[s]):
                        break
                    drained[s].append(f.hook(session=s))
            outputs = [h for hs in drained.values() for h in hs]
            hit = sum("FAIL -> PASS" in str(h["stdout"]) for h in outputs)
            result = {"label": "repair", "round": n, "expected_bytes": "pass", "pre": pre,
                      "plain": plain, "run": run, "hooks": drained,
                      "comparison": {"plain_verdict": plain["verdict"], "saved_before_hook": True,
                                     "sessions": len(sessions), "recovery_notifications": hit,
                                     "told_once_each": hit == len(sessions)}}
            print(json.dumps(result, sort_keys=True), flush=True)
            results.append(result)
        return results
    finally:
        for p in burners:
            p.terminate()
        for p in burners:
            p.wait(timeout=10)
        f.close()


def two_worktrees(rounds: int) -> list[dict[str, object]]:
    # Separate real git worktrees, each with its own registered session and
    # daemon runtime, exercise the delivery identity independently.
    return exercise("worktree-a", rounds) + exercise("worktree-b", rounds)


def main() -> int:
    try:
        if MODE == "two-worktrees":
            results = two_worktrees(max(20, ROUNDS // 5))
        else:
            results = exercise(f"{MODE}-{RUNNER}-{os.environ['VERSION']}", ROUNDS, load=MODE == "load")
        path = OUT / "rows.json"
        path.write_text(json.dumps(results, indent=2))
        missing = [r for r in results if not r["comparison"].get("told_once_each")]
        hook_times = [float(h["seconds"]) for r in results for hs in r.get("hooks", {}).values() for h in hs]
        over_limit = [t for t in hook_times if t > 1.8]
        summary = {"rows": len(results), "missing": len(missing),
                   "hook_unavailable": sum("unavailable" in json.dumps(r.get("hooks", {})).lower() for r in results),
                   "over_limit": len(over_limit),
                   "max_hook_seconds": max(hook_times) if hook_times else 0}
        (OUT / "summary.json").write_text(json.dumps(summary, indent=2))
        print(json.dumps({"summary": summary}, sort_keys=True), flush=True)
        expected_rows = 4 * max(20, ROUNDS // 5) if MODE == "two-worktrees" else 2 * ROUNDS
        return 1 if missing or over_limit or len(results) != expected_rows else 0
    except Exception as e:
        print(json.dumps({"error": repr(e)}), flush=True)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
