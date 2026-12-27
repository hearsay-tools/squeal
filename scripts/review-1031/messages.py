"""Run C: 104 alternating, individually receipted break/fix pairs per leg.

Fixture contract: change_test(roots[i], n) keeps the active test named
``ROOT_{i}_active`` and its assertion message is ``ROOT_{i}_break_{n}``.
All dependencies start good. World.hook owns the real shell receipt.

Import run(leg, runner), or invoke with --runner NAME (repeatable). The CLI
defaults to both legs and both runners and emits distributions together.
"""

import argparse
from contextlib import closing
import math
from pathlib import Path
import re
import sqlite3
import statistics
import time

from common import World, emit


TRANSITION = re.compile(r"\b(?:PASS|FAIL|UNKNOWN)\s*->")
MARKER = re.compile(r"\bROOT_(\d+)_(?:active|quiet|break_\d+)\b")
BREAK_MARKER = re.compile(r"\bROOT_(\d+)_break_(\d+)\b")


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def distribution(samples):
    """Nearest-rank percentiles; preserve all raw samples in hook events."""
    values = sorted(samples)
    if not values:
        return {"count": 0}

    def percentile(p):
        return values[max(0, math.ceil(len(values) * p) - 1)]

    return {
        "count": len(values),
        "min_ms": values[0],
        "mean_ms": statistics.fmean(values),
        "median_ms": statistics.median(values),
        "p95_ms": percentile(0.95),
        "p99_ms": percentile(0.99),
        "max_ms": values[-1],
    }


def consumer_snapshot(w, sessions):
    """One read-only snapshot of both consumers, never an acknowledgement."""
    uri = Path(w.dbPath).resolve().as_uri() + "?mode=ro"
    with closing(sqlite3.connect(uri, uri=True, timeout=5)) as db:
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA query_only=ON")
        db.execute("BEGIN")
        tables = {}
        for table in ("consumers", "consumer_views"):
            if table == "consumer_views":
                sql = (
                    "SELECT v.*,c.project,c.test_path,c.kind AS check_kind,c.full_name "
                    "FROM consumer_views v LEFT JOIN checks c ON c.id=v.check_id "
                    "WHERE v.session_id IN (?, ?) "
                    "ORDER BY v.worktree_id,v.session_id,v.agent_id,v.check_id"
                )
            else:
                sql = (
                    "SELECT * FROM consumers WHERE session_id IN (?, ?) "
                    "ORDER BY worktree_id,session_id,agent_id"
                )
            rows = db.execute(sql, sessions)
            tables[table] = [dict(row) for row in rows]
        return tables


def run(leg, runner, trees=2, label="messages", cycles=104):
    require(trees == 2, "Run C requires exactly two worktrees")
    require(cycles >= 104, "Run C requires at least 104 breaks and 104 fixes")
    require(cycles <= 256, "The common fixture precreates 256 dependencies")
    sessions = [f"review-1031-C-{leg}-{runner}-wt{i}" for i in range(2)]
    timings = {}
    delivered = {"break": [0, 0], "fix": [0, 0]}
    w = World(leg, runner, trees, f"{label}-{leg}-{runner}")
    current = {"cycle": None, "stage": "initial"}
    failed = None

    def record(kind, **fields):
        emit("C-" + kind, run="C", leg=leg, runner=runner, **fields)

    def snapshot(point, **fields):
        rows = consumer_snapshot(w, sessions)
        record("consumer-snapshot", point=point, consumers=rows, **fields)
        return rows

    def hook(index, role, cycle=None, stage=None, event="post-tool-batch"):
        start = time.monotonic()
        reply = w.hook(w.roots[index], event=event, session=sessions[index])
        wall_ms = (time.monotonic() - start) * 1000
        record(
            "hook", role=role, cycle=cycle, stage=stage, root=index,
            session=sessions[index], event=event, result=reply, wall_ms=wall_ms,
        )
        require(isinstance(reply, dict), f"Invalid hook reply: {reply!r}")
        require(reply.get("code") == 0, f"Hook failed: {reply!r}")
        text = reply.get("text")
        ms = reply.get("ms")
        require(isinstance(text, str), f"Hook text missing: {reply!r}")
        require(
            isinstance(ms, (float, int)) and not isinstance(ms, bool)
            and math.isfinite(ms) and ms >= 0,
            f"Invalid hook timing: {reply!r}",
        )
        timings.setdefault(role, []).append(ms)
        foreign = [match.group(0) for match in MARKER.finditer(text)
                   if int(match.group(1)) != index]
        require(not foreign, f"Wrong-root delivery to wt{index}: {foreign!r}: {text}")
        return text

    def quiet(index, role, cycle=None, stage=None):
        text = hook(index, role, cycle, stage)
        require(not TRANSITION.search(text),
                f"Unexpected or duplicate transition in {role}, wt{index}: {text}")
        # A first-seen failure need not contain an arrow. Reject rendered
        # check blocks too, without treating registration headers as news.
        require(not re.search(r"(?m)^\s*(?:FAIL|PASS|UNKNOWN|RESOLVED)\s{2,}", text),
                f"Unexpected or duplicate check block in {role}, wt{index}: {text}")

    def transition(cycle, owner, stage):
        current.update(cycle=cycle, stage=stage)
        bad = stage == "break"
        expected = "PASS -> FAIL" if bad else "FAIL -> PASS"
        opposite = "FAIL -> PASS" if bad else "PASS -> FAIL"
        marker = f"ROOT_{owner}_active"
        break_marker = f"ROOT_{owner}_break_{cycle}"
        start = time.monotonic()
        w.write_dep(w.roots[owner], cycle, bad=bad)
        # This is the readiness boundary. There are deliberately no retries
        # once the plain-runner and full-state oracle have checked the edit.
        w.check_all(f"C-{cycle:03d}-{stage}")
        for index, root in enumerate(w.roots):
            want = "fail" if bad and index == owner else "pass"
            got = w.last_status[str(root)]["selection"]["result"]
            require(got == want,
                    f"Edit did not reach expected state, wt{index}, {stage}: {got} != {want}")
        record("ready", cycle=cycle, stage=stage, root=owner,
               elapsed_ms=(time.monotonic() - start) * 1000)
        other = 1 - owner
        before = snapshot("before-receipt", cycle=cycle, stage=stage)
        quiet(other, "wrong-root", cycle, stage)
        text = hook(owner, "deliver-" + stage, cycle, stage)
        after = snapshot("after-receipt", cycle=cycle, stage=stage)
        require(expected in text, f"Missing {expected} for {marker}: {text}")
        require(opposite not in text, f"Contradictory transition for {marker}: {text}")
        require(marker in text, f"Missing check name {marker}: {text}")
        blocks = re.findall(
            rf"(?m)^\s*(FAIL|PASS)\s{{2,}}[^\n]*\b{re.escape(marker)}\b", text,
        )
        require(blocks == ["FAIL" if bad else "PASS"],
                f"Missing, duplicate or wrong check block for {marker}: {blocks!r}: {text}")
        if bad:
            require(break_marker in text, f"Missing failure identity {break_marker}: {text}")
        break_markers = {match.group(0) for match in BREAK_MARKER.finditer(text)}
        require(break_markers <= {break_marker},
                f"Wrong failure identity for {break_marker}: {break_markers!r}: {text}")
        # Inspect the durable receipt rather than assuming stdout consumed it.
        own_views = lambda rows: [row for row in rows["consumer_views"]
                                  if row["session_id"] == sessions[owner]]
        require(own_views(before) != own_views(after),
                f"Message printed without a changed durable consumer view: {marker} {stage}")
        active = [row for row in own_views(after)
                  if row["check_kind"] == "test" and row["full_name"] == marker]
        require(len(active) == 1 and active[0]["outcome"] == ("fail" if bad else "pass"),
                f"Durable receipt has wrong or missing active outcome: {marker} {stage}: {active!r}")
        delivered[stage][owner] += 1
        quiet(owner, "duplicate-owner", cycle, stage)
        quiet(other, "duplicate-other", cycle, stage)

    try:
        require(len(w.roots) == 2, f"World returned {len(w.roots)} worktrees")
        record("start", cycles=cycles, sessions=sessions,
               roots=[str(root) for root in w.roots],
               marker_contract={"test": "ROOT_{index}_active", "failure": "ROOT_{index}_break_{n}"})
        for index in range(2):
            hook(index, "session-start", event="session-start")
        for index in range(2):
            quiet(index, "initial-quiet")

        for cycle in range(cycles):
            owner = cycle % 2
            current.update(cycle=cycle, stage="activate")
            w.change_test(w.roots[owner], cycle)
            w.check_all(f"C-{cycle:03d}-active-good")
            for index in range(2):
                quiet(index, "baseline-quiet", cycle, "activate")
            transition(cycle, owner, "break")
            transition(cycle, owner, "fix")
            record("cycle-complete", cycle=cycle, root=owner,
                   breaks=sum(delivered["break"]), fixes=sum(delivered["fix"]))

        current.update(stage="final")
        w.check_all("C-final")
        for index in range(2):
            quiet(index, "final-quiet")
        expected_counts = [(cycles + 1) // 2, cycles // 2]
        require(delivered["break"] == expected_counts, f"Break counts: {delivered}")
        require(delivered["fix"] == expected_counts, f"Fix counts: {delivered}")
        summary = {
            "leg": leg, "runner": runner, "cycles": cycles,
            "breaks": sum(delivered["break"]), "fixes": sum(delivered["fix"]),
            "delivered_per_root": delivered,
            "hook_ms": {role: distribution(values) for role, values in timings.items()},
        }
        record("complete", **{key: value for key, value in summary.items()
                              if key not in ("leg", "runner")})
        return summary
    except BaseException as error:
        failed = error
        record("failure", **current, error=repr(error), delivered_per_root=delivered,
               hook_ms={role: distribution(values) for role, values in timings.items()})
        try:
            snapshot("failure", **current)
        except Exception as diagnostic_error:
            record("snapshot-error", error=repr(diagnostic_error))
        raise
    finally:
        try:
            w.close()
        except Exception as close_error:
            record("close-error", error=repr(close_error))
            if failed is None:
                raise
            failed.add_note(f"World.close also failed: {close_error!r}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runner", action="append", choices=("node", "vitest"))
    parser.add_argument("--leg", action="append", choices=("base", "head"))
    parser.add_argument("--cycles", type=int, default=104)
    parser.add_argument("--label", default="messages")
    args = parser.parse_args()
    legs = args.leg or ["base", "head"]
    runners = args.runner or ["node", "vitest"]
    require(len(legs) == len(set(legs)), "Duplicate --leg")
    require(len(runners) == len(set(runners)), "Duplicate --runner")
    results = [run(leg, runner, label=args.label, cycles=args.cycles)
               for runner in runners for leg in legs]
    emit("C-comparison", run="C", results=results)


if __name__ == "__main__":
    main()
