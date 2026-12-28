#!/usr/bin/env python3
"""One deliberate proof-breaking mutation per product commit, in CI copies.

Each named test must first pass, then fail by assertion. A compiler failure,
timeout, zero tests or skipped test is not a successful mutation kill.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess

ENGINE = "crates/squeal-engine/src/"
# commit, source path, unique old text, replacement, package, target, test filter, ignored
CASES = [
    ("b5fab154ec", "crates/squeal-scheduler/src/early.rs", "let gives_way = self.hold.is_none()", "let gives_way = false && self.hold.is_none()",
     "squeal-scheduler", "early", "an_edit_cuts_the_background_run_before_anything_is_queued", False),
    ("dfcdc9ad01", ENGINE + "assembly/run/poll.rs", "if !self.stopped() {", "if true {",
     "squeal-engine", "assembly", "only_the_files_that_a_cut_run_finished_are_walked_again", True),
    ("d83a59481d", ENGINE + "assembly/first/needed.rs", "let holds = kept - reached.get(&part).unwrap_or(&0);", "let holds = kept;",
     "squeal-engine", "assembly", "an_edit_that_most_tests_load_runs_its_own_test_first", True),
    ("5161737014", ENGINE + "assembly/first/needed.rs", "!self.flights.iter().all(Flight::gave_way)", "!self.flights.is_empty()",
     "squeal-engine", "assembly", "after_a_cut_a_widely_loaded_file_still_runs_its_own_test_first", True),
    ("eb60dd6fad", ENGINE + "assembly/learn.rs", "leads.why(loaded).is_some()", "leads.why(loaded).is_some() || true",
     "squeal-engine", "assembly", "a_module_that_a_run_made_in_the_temporary_folder_asks_for_no_listing", True),
    ("f8907ccde3", ENGINE + "listing/inspect.rs", "walk.verify", "unused",
     "squeal-engine", "listing", "reject_ancestor_replacement_between_inspection_and_staging", False),
    ("7748d14751", ENGINE + "assembly/early.rs", "&& !self.keying.is_setting(&self.ledger, &file, index, path)", "&& true",
     "squeal-engine", "assembly", "a_setup_file_that_changes_during_a_run_makes_no_test_wait", True),
    ("d8b11f3e01", "crates/squeal-hooks/src/header/lines.rs", "if n.open > 0 {", "if false && n.open > 0 {",
     "squeal-hooks", "hooks", "tests_that_are_still_open_are_said_with_their_least_number", False),
    ("859935cb75:kept", "crates/squeal-scheduler/src/kept.rs", "self.work.priority = self.work.priority.max(Priority::Transitive);", "self.work.priority = self.work.priority;",
     "squeal-scheduler", "early", "slow_files_whose_run_was_cut_let_the_others_run", False),
    ("859935cb75:plan", "crates/squeal-scheduler/src/plan.rs", "entry.takes_its_turn();", "// Deliberately keep the old front place.",
     "squeal-scheduler", "early", "slow_files_whose_run_was_cut_let_the_others_run", False),
    ("859935cb75:runs", "crates/squeal-scheduler/src/runs.rs", "entry.work.priority = entry.work.priority.min(before);", "entry.work.priority = entry.work.priority;",
     "squeal-scheduler", "early", "a_front_place_comes_with_an_edit_and_only_a_run_uses_it_up", False),
    ("a8f7c1c1f0", ENGINE + "assembly/scan/cache.rs", "left.count()", "0",
     "squeal-engine", "assembly", "a_folder_that_tests_write_into_costs_a_cut_run_nothing", True),
]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--case", type=int, required=True)
    parser.add_argument("--source", required=True)
    parser.add_argument("--out", required=True)
    opt = parser.parse_args()
    commit, path, old, new, package, target, name, ignored = CASES[opt.case]
    root = Path(opt.source).resolve()
    out = Path(opt.out).resolve()
    out.mkdir(parents=True, exist_ok=False)
    env = dict(os.environ, GIT_NO_REPLACE_OBJECTS="1")
    args = ["cargo", "test", "--locked", "-j", "6", "-p", package, "--test", target,
            "--", name, "--test-threads=1"]
    if ignored:
        args.append("--ignored")
    results = dict(commit=commit, source=path, test=name, command=args)

    def run(label):
        try:
            p = subprocess.run(args, cwd=root / "rust", env=env, text=True,
                               capture_output=True, timeout=360)
            log = p.stdout + p.stderr
            (out / f"{label}.log").write_text(log.replace(str(root), "<source>"))
            return dict(code=p.returncode, passed=bool(re.search(r"test .*" + name + r" \.\.\. ok", log)),
                        failed=bool(re.search(r"test .*" + name + r" \.\.\. FAILED", log)))
        except subprocess.TimeoutExpired:
            return dict(code=None, passed=False, failed=False, timeout=True)

    results["control"] = run("control")
    if not results["control"]["passed"] or results["control"]["code"] != 0:
        results["outcome"] = "unverified-control"
    else:
        file = root / "rust" / path
        original = file.read_text()
        if commit == "f8907ccde3":
            # Keep parallel inspections; deliberately omit the final parent
            # comparisons which must detect the test's deterministic swap.
            old = "if root.moving {\n            return Ok(());\n        }\n        self.spill();"
            new = "if true || root.moving {\n            return Ok(());\n        }\n        self.spill();"
        if original.count(old) != 1:
            raise RuntimeError(f"mutation anchor is not unique: {commit} {path}")
        try:
            file.write_text(original.replace(old, new, 1))
            results["mutant"] = run("mutant")
            results["outcome"] = "killed" if results["mutant"]["failed"] else "survived-or-unverified"
        finally:
            file.write_text(original)
    (out / "results.json").write_text(json.dumps(results, indent=2))
    print(json.dumps(results))
    return 0 if results["outcome"] == "killed" else 1


if __name__ == "__main__":
    raise SystemExit(main())
