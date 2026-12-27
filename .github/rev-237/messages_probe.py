#!/usr/bin/env python3
"""Measured beta.237 probes for review cases B and D.

Every row records the raw hook replies, independent plain-run exits, and stored
status observed before/after delivery.  The script never writes a verdict
without computing it from those observations.
"""
from __future__ import annotations

import json, os, pathlib, re, shutil, subprocess, tempfile, time, traceback
from dataclasses import dataclass
from typing import Any

W = pathlib.Path(os.environ["GITHUB_WORKSPACE"])
VERSION = os.environ["PROBE_VERSION"]
RUNNER = os.environ["PROBE_RUNNER"]
CASE = os.environ["PROBE_CASE"]
ROUNDS = int(os.environ.get("PROBE_ROUNDS", "2"))
MODE = os.environ.get("PROBE_MODE", "pilot")
BIN = W / "binaries" / VERSION / "squeal"
DIST = W / "binaries" / VERSION / "dist" / "cli" / "squeal.mjs"
NODE = shutil.which("node") or "node"
OUT = W / "evidence"
OUT.mkdir(exist_ok=True)
ROWS = OUT / f"messages-{CASE}-{VERSION}-{RUNNER}-{MODE}.jsonl"


def emit(row: dict[str, Any]) -> None:
    with ROWS.open("a", encoding="utf-8") as f:
        f.write(json.dumps(row, sort_keys=True, default=str) + "\n")
    print(json.dumps(row, sort_keys=True, default=str), flush=True)


def run(args: list[Any], cwd: pathlib.Path, env: dict[str, str], timeout: float = 120,
        stdin: str | None = None) -> dict[str, Any]:
    began = time.monotonic()
    try:
        p = subprocess.run([str(x) for x in args], cwd=cwd, env=env, input=stdin,
                           text=True, capture_output=True, timeout=timeout)
        return {"args": [str(x) for x in args], "exit": p.returncode,
                "stdout": p.stdout, "stderr": p.stderr,
                "seconds": time.monotonic() - began}
    except subprocess.TimeoutExpired as e:
        return {"args": [str(x) for x in args], "exit": None,
                "stdout": e.stdout or "", "stderr": e.stderr or "",
                "seconds": time.monotonic() - began, "timeout": True}


def poll(fn, timeout: float, label: str) -> Any:
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        value = fn()
        if value:
            return value
        time.sleep(0.05)
    raise RuntimeError(f"timeout: {label}")


def transition_text(text: str) -> str | None:
    if "FAIL -> PASS" in text:
        return "recovery"
    if re.search(r"\bPASS -> FAIL\b", text) or re.search(r"\bFAIL\b", text):
        return "failure"
    return None


@dataclass
class Fixture:
    label: str
    files: int = 120

    def __post_init__(self) -> None:
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix=f"r237-{CASE}-{VERSION}-{RUNNER}-{self.label}-"))
        self.root = self.tmp / "repo"
        self.control = self.tmp / "control"
        self.runtime = self.tmp / "runtime"
        self.root.mkdir(); (self.root / "tests").mkdir(); (self.root / "src").mkdir()
        self.control.mkdir(); self.runtime.mkdir(mode=0o700)
        self.gate = self.control / "gate"
        self.started = self.control / "started.jsonl"
        self.runs = self.control / "runs.jsonl"
        self.env = dict(os.environ)
        self.env.update(HOME=str(self.tmp / "home"), XDG_RUNTIME_DIR=str(self.runtime),
                        SQUEAL_RUNNER_HOST=str(DIST), GIT_NO_REPLACE_OBJECTS="1",
                        PROBE_CONTROL=str(self.control), PROBE_BRANCH="main")
        for key in ("GH_TOKEN", "GITHUB_TOKEN", "ACTIONS_RUNTIME_TOKEN"):
            self.env.pop(key, None)
        self.children: list[subprocess.Popen[str]] = []

    def write(self, path: str, text: str) -> None:
        p = self.root / path; p.parent.mkdir(parents=True, exist_ok=True); p.write_text(text)

    def cmd(self, args: list[Any], timeout: float = 120, stdin: str | None = None,
            env: dict[str, str] | None = None) -> dict[str, Any]:
        return run(args, self.root, env or self.env, timeout, stdin)

    def cli(self, *args: Any, timeout: float = 120, stdin: str | None = None) -> dict[str, Any]:
        return self.cmd([BIN, *args], timeout, stdin)

    def spawn(self, *args: Any) -> subprocess.Popen[str]:
        p = subprocess.Popen([str(BIN), *args], cwd=self.root, env=self.env,
                             text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.children.append(p); return p

    def hook(self, session: str, edited: bool, path: str | None = None,
             event: str = "PostToolBatch", entry: str = "post-tool-batch",
             active: bool = False) -> dict[str, Any]:
        calls: list[dict[str, Any]] = []
        if edited:
            calls = [{"tool_name": "Edit", "path": path or "src/m0.mjs"}]
        else:
            calls = [{"tool_name": "Read", "path": "README.md"}]
        packet: dict[str, Any] = {"session_id": session, "hook_event_name": event,
                                  "cwd": str(self.root), "tool_calls": calls}
        if event == "Stop": packet["stop_hook_active"] = active
        return self.cli("hook", "claude-code", entry, stdin=json.dumps(packet), timeout=20)

    def session_start(self, session: str) -> dict[str, Any]:
        packet = {"session_id": session, "hook_event_name": "SessionStart",
                  "cwd": str(self.root), "source": "startup"}
        return self.cli("hook", "claude-code", "session-start", stdin=json.dumps(packet), timeout=20)

    def init_git(self) -> None:
        self.cmd(["git", "init", "-qb", "main"])
        self.cmd(["git", "add", "-A"])
        result = self.cmd(["git", "-c", "user.name=probe", "-c", "user.email=probe@example.invalid",
                           "commit", "-qm", "fixture"])
        if result["exit"] != 0: raise RuntimeError(result)

    def status(self, paths: list[str] | None = None, wait: int | None = None) -> dict[str, Any]:
        args: list[Any] = ["status", "--json"]
        if wait is not None: args += ["--wait", str(wait)]
        if paths: args += paths
        result = self.cli(*args, timeout=(wait / 1000 + 30 if wait else 30))
        try: result["json"] = json.loads(result["stdout"])
        except (json.JSONDecodeError, TypeError): result["json"] = None
        return result

    @staticmethod
    def listed(snapshot: dict[str, Any]) -> list[dict[str, Any]]:
        value = snapshot.get("json")
        if not isinstance(value, dict): return []
        selection = value.get("selection")
        if not isinstance(selection, dict): return []
        files = selection.get("testFiles")
        return files if isinstance(files, list) else []

    def file_state(self, path: str) -> dict[str, Any] | None:
        for row in self.listed(self.status([path])):
            if row.get("path") == path or row.get("testFile") == path or row.get("file") == path:
                return row
        return None

    def all_states(self) -> list[dict[str, Any]]:
        return self.listed(self.status())

    def plain(self, path: str, env_extra: dict[str, str] | None = None) -> dict[str, Any]:
        env = dict(self.env); env.update(env_extra or {}); env["PROBE_PLAIN"] = "1"
        if RUNNER == "node": args = [NODE, "--test", path]
        else: args = [NODE, W / "node_modules/vitest/vitest.mjs", "run", path, "--maxWorkers=1"]
        result = run(args, self.root, env, timeout=60)
        result["verdict"] = "pass" if result["exit"] == 0 else "fail" if result["exit"] == 1 else "unknown"
        return result

    def wait_state(self, paths: list[str], verdict: str, timeout: float = 60) -> list[dict[str, Any]]:
        def ready() -> list[dict[str, Any]] | None:
            rows = [self.file_state(path) for path in paths]
            if all(row and row.get("state") == "current" and row.get("verdict") == verdict for row in rows):
                return [row for row in rows if row]
            return None
        return poll(ready, timeout, f"{verdict} saved for {paths}")

    def close(self) -> None:
        for child in self.children:
            if child.poll() is None:
                child.terminate()
                try: child.wait(5)
                except subprocess.TimeoutExpired: child.kill()
        try: self.cli("stop", "--until-start", timeout=30)
        except Exception: pass
        shutil.rmtree(self.tmp, ignore_errors=True)


def node_test(path: str, module: str, lazy: bool, gate: str | None) -> str:
    import_line = (f"const mod = await import('../src/{module}.mjs');" if lazy
                   else f"import * as mod from '../src/{module}.mjs';")
    gate_line = (f"while (fs.existsSync('{gate}')) await new Promise(r=>setTimeout(r,10));" if gate else "")
    return ("import test from 'node:test'; import assert from 'node:assert/strict'; "
            "import fs from 'node:fs'; " + import_line +
            f" test('probe', async()=>{{fs.appendFileSync(process.env.PROBE_CONTROL+'/started.jsonl',"
            f"JSON.stringify({{path:'{path}',branch:process.env.PROBE_BRANCH}})+'\\n');"
            f"{gate_line} await new Promise(r=>setTimeout(r,{30 + (hash(path)%171)}));"
            "assert.equal(mod.value,1);});\n")


def hash(value: str) -> int:
    return sum(ord(c) for c in value)


def b_fixture(label: str) -> Fixture:
    f = Fixture(label, 120)
    f.write("package.json", '{"private":true,"type":"module"}\n')
    if RUNNER == "node":
        cfg = {"baseline": {"onStart": "lookup-then-run-missing"}, "coverage": {"enabled": False},
               "nodeTest": [{"name": "app", "node": NODE, "include": ["tests/*.test.mjs"]}]}
    else:
        cfg = {"baseline": {"onStart": "lookup-then-run-missing"}, "coverage": {"enabled": False}, "vitest": {}}
        f.write("vitest.config.mjs", "export default {test:{include:['tests/*.test.mjs'],minWorkers:1,maxWorkers:1,fileParallelism:false}};\n")
    f.write("squeal.config.json", json.dumps(cfg).replace('NODE', json.dumps(NODE)))
    for i in range(f.files):
        f.write(f"src/m{i}.mjs", "export const value = 1;\n")
        f.write(f"tests/t{i}.test.mjs", node_test(f"tests/t{i}.test.mjs", f"m{i}", False, str(f.gate)))
    (f.root / "node_modules").symlink_to(W / "node_modules")
    f.init_git()
    return f


def wait_markers(f: Fixture, count: int, timeout: float = 60) -> None:
    def seen() -> int:
        try: return len(f.started.read_text().splitlines())
        except FileNotFoundError: return 0
    poll(lambda: seen() >= count, timeout, f"{count} test files started")


def b_round(n: int) -> dict[str, Any]:
    f = b_fixture(str(n)); sessions = [f"B-{VERSION}-{RUNNER}-{n}-A", f"B-{VERSION}-{RUNNER}-{n}-B"]
    edits: list[dict[str, Any]] = []; hooks: list[dict[str, Any]] = []
    try:
        started = f.cli("start", timeout=60)
        starts = [f.session_start(s) for s in sessions]
        f.gate.write_text("hold")
        initial = f.spawn("run", "--all", "--wait", "120000")
        wait_markers(f, f.files)
        # The first edit is made while the first pass is held, as in Claude Code.
        first = [0]
        for step in range(8):
            targets = [step % f.files]
            if step == 3: targets = [3, 4]
            action = "break" if step in (0, 2, 3, 5, 6, 7) else "repair"
            expected_paths: list[str] = []
            before = {path: f.file_state(path) for path in [f"tests/t{i}.test.mjs" for i in targets]}
            for i in targets:
                module = f.root / f"src/m{i}.mjs"
                module.write_text("export const value = 0;\n" if action == "break" else "export const value = 1;\n")
                expected_paths.append(f"tests/t{i}.test.mjs")
            plain = {path: f.plain(path) for path in expected_paths}
            expected = "fail" if any(item["verdict"] == "fail" for item in plain.values()) else "pass"
            # Release the held first pass just after the first edit. Its result is
            # the baseline; the changed source is then re-run by the daemon.
            if step == 0: f.gate.unlink(missing_ok=True)
            calls: list[dict[str, Any]] = []
            saved = False; first_after_saved: dict[str, str] = {}; told: dict[str, int] = {s: 0 for s in sessions}
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline and (not saved or any(v == 0 for v in told.values())):
                states = {path: f.file_state(path) for path in expected_paths}
                saved_now = all(row and row.get("state") == "current" and row.get("verdict") == expected for row in states.values())
                if saved_now: saved = True
                for idx, session in enumerate(sessions):
                    # Session B checks every second step and has no edit packet.
                    if session.endswith("-B") and step % 2 == 0 and not saved and calls:
                        continue
                    if told[session] and saved: continue
                    call = f.hook(session, edited=session.endswith("-A"), path=f"src/m{targets[0]}.mjs")
                    text = str(call.get("stdout", "")); kind = transition_text(text)
                    calls.append({"session": session, "saved_before": saved, "reply": call, "transition": kind})
                    if saved and session not in first_after_saved: first_after_saved[session] = kind or "silent"
                    if kind == ("failure" if expected == "fail" else "recovery"): told[session] += 1
                if saved and all(v > 0 for v in told.values()): break
                time.sleep(0.35)
            # Ensure a waiting hook is not mistaken for the first post-save hook.
            if saved:
                for session in sessions:
                    if session not in first_after_saved:
                        call = f.hook(session, edited=session.endswith("-A"), path=f"src/m{targets[0]}.mjs")
                        text = str(call.get("stdout", "")); kind = transition_text(text)
                        calls.append({"session": session, "saved_before": True, "reply": call, "transition": kind})
                        first_after_saved[session] = kind or "silent"
                        if kind == ("failure" if expected == "fail" else "recovery"): told[session] += 1
            edits.append({"step": step, "action": action, "targets": expected_paths, "before": before,
                          "plain": plain, "expected": expected, "saved": saved,
                          "calls": calls, "first_hook_after_saved": first_after_saved,
                          "told_counts": told,
                          "stored_matches_plain": all((f.file_state(path) or {}).get("verdict") == plain[path]["verdict"] for path in expected_paths)})
        final_paths = ["tests/t6.test.mjs", "tests/t7.test.mjs"]
        final_plain = {path: f.plain(path) for path in final_paths}
        stop1 = f.hook(sessions[0], edited=False, event="Stop", entry="stop")
        stop2 = f.hook(sessions[0], edited=False, event="Stop", entry="stop", active=True)
        final_states = {path: f.file_state(path) for path in final_paths}
        stop_text = str(stop1.get("stdout", ""))
        held = '"decision":"block"' in stop_text or '"decision": "block"' in stop_text
        plain_end = {path: f.plain(path) for path in final_paths}
        row = {"case": "B", "round": n, "version": VERSION, "runner": RUNNER,
               "start": started, "session_starts": starts, "initial_exit_pending": initial.poll() is None,
               "edits": edits, "stop": {"first": stop1, "polled": stop2, "held": held,
                                         "stored": final_states, "plain": plain_end},
               "last_word_matches_plain": all((final_states[p] or {}).get("verdict") == plain_end[p]["verdict"] for p in final_paths)}
        row["computed"] = {"all_saved": all(e["saved"] for e in edits),
                           "all_plain_match": all(e["stored_matches_plain"] for e in edits),
                           "each_change_told_once": all(all(v == 1 for v in e["told_counts"].values()) for e in edits),
                           "stop_matches_failure": held == any(v["verdict"] == "fail" for v in final_plain.values()),
                           "hooks_under_1_8s": all(c["reply"].get("seconds", 99) <= 1.8 for e in edits for c in e["calls"])}
        return row
    finally:
        if initial.poll() is None:
            initial.terminate()
            try: initial.wait(5)
            except subprocess.TimeoutExpired: initial.kill()
        f.close()


def d_fixture(label: str) -> Fixture:
    f = Fixture(label, 40)
    f.write("package.json", '{"private":true,"type":"module"}\n')
    if RUNNER == "node":
        cfg = {"baseline": {"onStart": "lookup-then-run-missing"}, "coverage": {"enabled": False},
               "nodeTest": [{"name": "app", "node": NODE, "include": ["tests/*.test.mjs"]}]}
    else:
        cfg = {"baseline": {"onStart": "lookup-then-run-missing"}, "coverage": {"enabled": False}, "vitest": {}}
        f.write("vitest.config.mjs", "export default {test:{include:['tests/*.test.mjs'],minWorkers:1,maxWorkers:1,fileParallelism:false}};\n")
    f.write("squeal.config.json", json.dumps(cfg).replace('NODE', json.dumps(NODE)))
    for i in range(6): f.write(f"src/m{i}.mjs", "export const value = 1; export const unchanged = 0;\n")
    for i in range(40):
        module = f"m{i % 6}"; lazy = i < 20
        if lazy:
            import_line = f"const mod = await import('../src/{module}.mjs');"
        else:
            import_line = f"import * as mod from '../src/{module}.mjs';"
        path = f"tests/t{i}.test.mjs"
        f.write(path, "import test from 'node:test'; import assert from 'node:assert/strict'; import fs from 'node:fs'; "
                + import_line + f" test('probe',()=>{{fs.appendFileSync(process.env.PROBE_CONTROL+'/runs.jsonl',"
                + f"JSON.stringify({{path:'{path}',branch:process.env.PROBE_BRANCH}})+'\\n'); assert.equal(mod.value,1);}});\n")
    for i in range(2600): f.write(f"tracked/f{i}.txt", f"{i}\n")
    (f.root / "node_modules").symlink_to(W / "node_modules")
    f.init_git()
    return f


def branch_commit(f: Fixture) -> None:
    f.cmd(["git", "switch", "-c", "other"])
    for i in range(2600): (f.root / "tracked" / f"f{i}.txt").write_text(f"other-{i}\n")
    for i in range(3): (f.root / "src" / f"m{i}.mjs").write_text("export const value = 0; export const unchanged = 0;\n")
    for i in range(3, 6): (f.root / "src" / f"m{i}.mjs").write_text("export const value = 1; export const unchanged = 1;\n")
    f.cmd(["git", "add", "-A"])
    r = f.cmd(["git", "-c", "user.name=probe", "-c", "user.email=probe@example.invalid", "commit", "-qm", "other"])
    if r["exit"] != 0: raise RuntimeError(r)


def branch_plain(f: Fixture, branch: str) -> dict[str, str]:
    f.env["PROBE_BRANCH"] = branch
    out: dict[str, str] = {}
    for i in range(40):
        path = f"tests/t{i}.test.mjs"; plain = f.plain(path, {"PROBE_BRANCH": branch})
        out[path] = plain["verdict"]
    return out


def d_round(n: int) -> dict[str, Any]:
    f = d_fixture(str(n)); session = f"D-{VERSION}-{RUNNER}-{n}-A"
    try:
        f.cli("start", timeout=60); start_hook = f.session_start(session)
        # Main is a complete green baseline before switching branches.
        f.env["PROBE_BRANCH"] = "main"
        main_run = f.cli("run", "--all", "--force", "--wait", "120000", timeout=150)
        main_plain = branch_plain(f, "main")
        branch_commit(f)
        f.env["PROBE_BRANCH"] = "other"
        switched = f.cmd(["git", "switch", "other"])
        terminal_hook = f.hook(session, edited=False)
        switch_hooks: list[dict[str, Any]] = []
        for _ in range(2):
            time.sleep(1.0); switch_hooks.append(f.hook(session, edited=False))
        before_wait_runs = len(f.runs.read_text().splitlines()) if f.runs.exists() else 0
        waited = f.status(wait=60000)
        stored_other = {row.get("path"): row.get("verdict") for row in f.all_states() if row.get("path")}
        after_wait_runs = len(f.runs.read_text().splitlines()) if f.runs.exists() else 0
        other_plain = branch_plain(f, "other")
        # Repair one failing module as an edit and observe its recovery.
        (f.root / "src/m0.mjs").write_text("export const value = 1; export const unchanged = 0;\n")
        repaired_hook = f.hook(session, edited=True, path="src/m0.mjs")
        repair_hooks = [repaired_hook]
        deadline = time.monotonic() + 45
        while time.monotonic() < deadline and not any(transition_text(str(h.get("stdout", ""))) == "recovery" for h in repair_hooks):
            time.sleep(.5); repair_hooks.append(f.hook(session, edited=False))
        f.cmd(["git", "switch", "main"]); f.env["PROBE_BRANCH"] = "main"
        back_hook = f.hook(session, edited=False)
        back_hooks = [back_hook]
        for _ in range(2):
            time.sleep(1.0); back_hooks.append(f.hook(session, edited=False))
        waited_back = f.status(wait=60000)
        stored_main = {row.get("path"): row.get("verdict") for row in f.all_states() if row.get("path")}
        main_after_plain = branch_plain(f, "main")
        switch_text = "\n".join(str(h.get("stdout", "")) for h in switch_hooks + [terminal_hook])
        back_text = "\n".join(str(h.get("stdout", "")) for h in back_hooks)
        failures = [p for p, verdict in other_plain.items() if verdict == "fail"]
        recoveries = [p for p, verdict in main_after_plain.items() if verdict == "pass" and other_plain.get(p) == "fail"]
        row = {"case": "D", "round": n, "version": VERSION, "runner": RUNNER,
               "start_hook": start_hook, "main_run": main_run, "main_plain": main_plain,
               "switched": switched, "terminal_hook": terminal_hook, "switch_hooks": switch_hooks,
               "status_wait": waited, "stored_other": stored_other,
               "runs_before_wait": before_wait_runs, "runs_after_wait": after_wait_runs,
               "other_plain": other_plain, "repair_hooks": repair_hooks,
               "back_hooks": back_hooks, "status_wait_back": waited_back,
               "stored_main": stored_main, "main_after_plain": main_after_plain,
               "computed": {
                   "base_switch_silent_or_head_news": (not bool(switch_text.strip())) if VERSION == "base" else bool(switch_text.strip()),
                   "other_failures_told": all(path in switch_text for path in failures),
                   "repair_told": bool(re.search(r"FAIL -> PASS", "\n".join(str(h.get("stdout", "")) for h in repair_hooks))),
                   "back_repairs_told": all(path in back_text for path in recoveries),
                   "stored_other_matches_plain": all(stored_other.get(path) == verdict for path, verdict in other_plain.items()),
                   "stored_main_matches_plain": all(stored_main.get(path) == verdict for path, verdict in main_after_plain.items()),
                   "all_40_listed_other": len(stored_other) == 40,
                   "all_40_listed_main": len(stored_main) == 40,
                   "hook_limit_1_8s": all(h.get("seconds", 99) <= 1.8 for h in switch_hooks + repair_hooks + back_hooks + [terminal_hook]),
               }}
        return row
    finally:
        f.close()


def main() -> None:
    rows: list[dict[str, Any]] = []
    for n in range(1, ROUNDS + 1):
        try:
            row = b_round(n) if CASE == "B" else d_round(n)
        except Exception as exc:
            row = {"case": CASE, "round": n, "version": VERSION, "runner": RUNNER,
                   "error": repr(exc), "trace": traceback.format_exc()}
        rows.append(row); emit(row)
    if len(rows) != ROUNDS or any("error" in row for row in rows): raise SystemExit(1)


if __name__ == "__main__": main()
