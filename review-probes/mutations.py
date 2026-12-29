#!/usr/bin/env python3
"""Independent row 032-1110 mutation checks, for an isolated CI checkout only.

Usage: python3 review-probes/mutations.py --checkout HEAD_TREE --output RESULTS_DIR
No source edit survives the command. A compile error never kills a mutation.
The output JSON distinguishes killed mutations, survivors, and invalid runs.
"""

from __future__ import annotations

import argparse
import dataclasses
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import signal
import subprocess
import sys
import time

CANDIDATE = "a58efe197f109949032062a27017e76e77d1c553"
PARTIAL = "rust/crates/squeal-daemon/src/results/inventory/partial.rs"
INVENTORY = "rust/crates/squeal-daemon/src/results/inventory.rs"
BATCH = "rust/crates/squeal-daemon/src/journal/batch.rs"
UNIT_PREFIX = "results::inventory::tests::first::"
WITHDRAWN = UNIT_PREFIX + "a_withdrawn_key_keeps_debt_but_never_proves_a_result"
KEYED = UNIT_PREFIX + "every_surviving_key_needs_its_own_witness"
SHARED = UNIT_PREFIX + "a_shared_pass_and_an_import_must_still_have_their_evidence"
JOURNAL_PREFIX = "journal::growth::"
RESULT = re.compile(r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed;", re.M)
NAMED_FAILURE = re.compile(r"^test ([A-Za-z0-9_:]+) \.\.\. FAILED$", re.M)
NAMED_PASS = re.compile(r"^test ([A-Za-z0-9_:]+) \.\.\. ok$", re.M)


@dataclasses.dataclass(frozen=True)
class Mutation:
    name: str
    path: str
    old: str
    new: str
    test: str
    integration: bool = False


MUTATIONS = [
    Mutation(
        "skip-update", PARTIAL,
        "WHERE k.worktree_id=?1 AND k.key IS NULL",
        "WHERE 0 AND k.worktree_id=?1 AND k.key IS NULL",
        WITHDRAWN,
    ),
    Mutation(
        "null-current", PARTIAL,
        "WHEN s.outcome='unknown' THEN 'unknown' ELSE 'stale' END",
        "WHEN s.outcome='unknown' THEN 'unknown' ELSE 'current' END",
        WITHDRAWN,
    ),
    Mutation(
        "drop-pending", PARTIAL,
        "CASE WHEN k.pending IS NOT NULL THEN 'pending'\n        WHEN s.outcome='unknown' THEN 'unknown' ELSE 'stale' END",
        "CASE WHEN s.outcome='unknown' THEN 'unknown' ELSE 'stale' END",
        WITHDRAWN,
    ),
    Mutation(
        "drop-unknown", PARTIAL,
        "WHEN s.outcome='unknown' THEN 'unknown' ELSE 'stale' END",
        "ELSE 'stale' END",
        KEYED,
    ),
    Mutation(
        "skip-one-keyed-file", INVENTORY,
        "WHERE worktree_id=? AND key IS NOT NULL ORDER BY project,path",
        "WHERE worktree_id=? AND key IS NOT NULL AND path<>'idle.js' ORDER BY project,path",
        KEYED,
    ),
    Mutation(
        "whole-inventory-short-path", BATCH,
        "} else if partial && known && retained.is_empty() && removed.is_empty() {",
        "} else if known && retained.is_empty() && removed.is_empty() {",
        JOURNAL_PREFIX,
        integration=True,
    ),
    Mutation(
        "omit-state-worktree-scope", PARTIAL,
        "AND s.worktree_id=?1 AND s.check_id=c.id",
        "AND s.check_id=c.id",
        WITHDRAWN,
    ),
]


def classify_result(row: dict) -> str:
    if not row["valid_test_execution"]:
        return "invalid"
    if row["exit_code"] == 101 and row["failed_names"]:
        return "killed"
    if row["exit_code"] == 0 and not row["failed_names"]:
        return "survived"
    return "invalid"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--cargo", default="cargo")
    parser.add_argument("--timeout", type=int, default=600)
    args = parser.parse_args()
    root = args.checkout.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, GIT_NO_REPLACE_OBJECTS="1", CARGO_TERM_COLOR="never")
    candidate = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=root, env=env, text=True
    ).strip()
    assert candidate == CANDIDATE, (candidate, CANDIDATE)
    originals = {m.path: (root / m.path).read_text() for m in MUTATIONS}
    for path in originals:
        subprocess.run(
            ["git", "diff", "--exit-code", "HEAD", "--", path],
            cwd=root, env=env, check=True,
        )
    report = {
        "candidate": candidate,
        "source_sha256": {
            path: hashlib.sha256(text.encode()).hexdigest()
            for path, text in originals.items()
        },
        "baselines": [],
        "mutations": [],
    }

    def save() -> None:
        (output / "results.json").write_text(json.dumps(report, indent=2) + "\n")

    def command(test: str, integration: bool) -> list[str]:
        cmd = [args.cargo, "test", "--locked", "-p", "squeal-daemon"]
        if integration:
            cmd += ["--features", "dev-harness", "--test", "store_and_engine", test]
            cmd += ["--", "--include-ignored", "--test-threads=1"]
        else:
            cmd += ["--features", "dev-harness", "--lib", test, "--", "--exact", "--test-threads=1"]
        return cmd

    def execute(name: str, test: str, integration: bool) -> dict:
        cmd = command(test, integration)
        print(json.dumps({"probe": name, "command": cmd}), flush=True)
        started = time.monotonic()
        timed_out = False
        process = subprocess.Popen(
            cmd, cwd=root / "rust", env=env, text=True,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        try:
            raw, _ = process.communicate(timeout=args.timeout)
            code = process.returncode
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            raw, _ = process.communicate()
            code, timed_out = None, True
        (output / f"{name}.log").write_text(
            "$ " + shlex.join(cmd) + "\n" + raw
        )
        print(raw, end="" if raw.endswith("\n") else "\n", flush=True)
        actual = RESULT.findall(raw)
        failures = NAMED_FAILURE.findall(raw)
        passes = NAMED_PASS.findall(raw)
        # The named test must actually have run, even on a nominal green exit.
        expected_names_seen = (
            any(n.startswith(test) for n in failures + passes)
            if integration else test in failures + passes
        )
        valid = bool(actual) and expected_names_seen and not timed_out
        # Any compile error invalidates this run, even if an earlier test binary
        # happened to emit a result line. Only this one test target is invoked.
        compiler_error = any(
            re.match(r"^error(?:\[E\d+\])?:", line)
            and not line.startswith("error: test failed,")
            for line in raw.splitlines()
        )
        valid = valid and not compiler_error
        return {
            "name": name,
            "command": cmd,
            "test_filter": test,
            "exit_code": code,
            "elapsed_seconds": round(time.monotonic() - started, 3),
            "timed_out": timed_out,
            "valid_test_execution": valid,
            "test_result_lines": [m.group(0) for m in RESULT.finditer(raw)],
            "passed_names": passes,
            "failed_names": failures,
            "log": f"{name}.log",
        }

    try:
        # Establish exact-head, unmutated controls for every named unit test and
        # for the entire integration subset used by the guard mutation.
        for number, (test, integration) in enumerate([
            (WITHDRAWN, False), (KEYED, False), (SHARED, False),
            (JOURNAL_PREFIX, True),
        ], 1):
            row = execute(f"baseline-{number}", test, integration)
            report["baselines"].append(row)
            save()
            if not row["valid_test_execution"] or row["exit_code"] != 0 or row["failed_names"]:
                report["status"] = "unverified: unmutated control did not pass"
                save()
                return 2
        for mutation in MUTATIONS:
            source = root / mutation.path
            original = originals[mutation.path]
            assert original.count(mutation.old) == 1, (
                mutation.name, "replacement count", original.count(mutation.old)
            )
            changed = original.replace(mutation.old, mutation.new, 1)
            assert changed != original and mutation.new in changed
            source.write_text(changed)
            assert source.read_text() == changed
            try:
                row = execute(mutation.name, mutation.test, mutation.integration)
            finally:
                source.write_text(original)
                assert source.read_text() == original
            row["path"] = mutation.path
            row["before"] = mutation.old
            row["after"] = mutation.new
            row["outcome"] = classify_result(row)
            report["mutations"].append(row)
            save()
            print("MUTATION_RESULT " + json.dumps(row), flush=True)
        counts = {
            outcome: sum(row["outcome"] == outcome for row in report["mutations"])
            for outcome in ["killed", "survived", "invalid"]
        }
        report["counts"] = counts
        report["status"] = "complete"
        save()
        print("MUTATION_COUNTS " + json.dumps(counts), flush=True)
        return 0 if counts["killed"] == len(MUTATIONS) else 1
    finally:
        for path, original in originals.items():
            assert (root / path).read_text() == original, f"source not restored: {path}"
        save()


if __name__ == "__main__":
    sys.exit(main())
