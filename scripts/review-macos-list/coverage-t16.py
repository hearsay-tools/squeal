#!/usr/bin/env python3
"""GitHub/macOS only: does T16 discard a wrong first successful fresh proof?

python3 coverage-t16.py --checkout "$GITHUB_WORKSPACE" --output "$RUNNER_TEMP/t16"
Keep mutations.py and mutation-plan.json beside this script. Uses their strict
exact-test parser, dev-harness feature and disposable-worktree case runner.
This ninth coverage probe does not contribute to the eight required kills.
"""
import argparse
import copy
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

sys.dont_write_bytecode = True
import mutations as runner


MARKER = "T16_CORRUPTED_FIRST_SUCCESS"
TEST = "registration::faults::publication::a_listing_joined_after_a_failed_step_is_still_compared_with_disk"
TEST_FILE = "rust/crates/squeal-daemon/tests/registration/publication.rs"
PRODUCT = "rust/crates/squeal-daemon/src/registration/evidence.rs"
ANCHOR = '''    pub(crate) fn fresh(&self, deadline: Instant) -> io::Result<Evidence> {
        self.read_evidence(Command::Fresh { compare: true }, deadline)
    }'''
REPLACEMENT = '''    pub(crate) fn fresh(&self, deadline: Instant) -> io::Result<Evidence> {
        static FIRST_SUCCESS: std::sync::atomic::AtomicBool =
            std::sync::atomic::AtomicBool::new(true);
        self.read_evidence(Command::Fresh { compare: true }, deadline).map(|mut proof| {
            if proof.fresh && !proof.files.is_empty()
                && FIRST_SUCCESS.swap(false, std::sync::atomic::Ordering::SeqCst)
            {
                proof.files[0].key.push_str("-T16-wrong-first-key");
                eprintln!("T16_CORRUPTED_FIRST_SUCCESS revision={} file={} key={}",
                    proof.revision, proof.files[0].path, proof.files[0].key);
            }
            proof
        })
    }'''
CURRENT_ASSERTION = "    stands(&h, proof, true);"
FORMER_ASSERTION = "    assert!(h.compare(&proof, end(), true).unwrap());"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--target-dir", type=Path)
    parser.add_argument("--timeout-seconds", type=int, default=1800)
    args = parser.parse_args()
    if os.environ.get("GITHUB_ACTIONS") != "true" or not os.environ.get("GITHUB_RUN_ID"):
        parser.error("execution is restricted to GitHub Actions")
    if os.environ.get("RUNNER_OS") != "macOS":
        parser.error("this retry-coverage comparison requires a macOS GitHub runner")
    checkout = args.checkout.resolve()
    output = args.output.resolve()
    if output.exists() and any(output.iterdir()):
        parser.error("--output must be empty; prior evidence is never overwritten")
    output.mkdir(parents=True, exist_ok=True)
    plan_path = Path(__file__).with_name("mutation-plan.json")
    plan = json.loads(plan_path.read_text())
    env = dict(os.environ, GIT_NO_REPLACE_OBJECTS="1", CARGO_TERM_COLOR="never", RUST_BACKTRACE="0")
    result = {"id": "T16", "head": plan["head"], "base": plan["base"],
              "github_run_id": env["GITHUB_RUN_ID"], "runner_os": env["RUNNER_OS"],
              "test_name": TEST, "status": "INCONCLUSIVE", "counts_toward_eight": False,
              "product_mutation": {"file": PRODUCT, "anchor": ANCHOR, "replacement": REPLACEMENT},
              "harness_delta": {"file": TEST_FILE, "anchor": CURRENT_ASSERTION,
                                "replacement": FORMER_ASSERTION}, "variants": []}
    scratch = None
    parent = None
    try:
        if runner.git(checkout, "rev-parse", "HEAD").decode().strip() != plan["head"]:
            raise RuntimeError("checkout is not the exact candidate SHA")
        if runner.git(checkout, "status", "--porcelain", "--untracked-files=no").strip():
            raise RuntimeError("checkout has tracked modifications")
        result["node"] = runner.check_node(env.get("SQUEAL_NODE"), 26, env)
        result["peer_node"] = runner.check_node(env.get("SQUEAL_PEER_NODE"), 22, env)
        env["PATH"] = str(Path(env["SQUEAL_NODE"]).parent) + os.pathsep + env["PATH"]
        for path in ["node_modules/vitest/package.json", "node_modules/eslint/package.json",
                     "plugins/claude-code/dist/cli/squeal.mjs"]:
            if not (checkout / path).is_file():
                raise RuntimeError("missing installed/built fixture: " + path)
        env["CARGO_TARGET_DIR"] = str((args.target_dir or Path(env.get("CARGO_TARGET_DIR", checkout / "rust/target"))).resolve())
        product_original = runner.git(checkout, "show", plan["head"] + ":" + PRODUCT)
        test_original = runner.git(checkout, "show", plan["head"] + ":" + TEST_FILE)
        test_base = runner.git(checkout, "show", plan["base"] + ":" + TEST_FILE)
        if product_original.count(ANCHOR.encode()) != 1 or test_original.count(CURRENT_ASSERTION.encode()) != 1:
            raise RuntimeError("product/test anchor must match once")
        if FORMER_ASSERTION.encode() not in test_base:
            raise RuntimeError("restored assertion is absent from the pinned base")
        test_former = test_original.replace(CURRENT_ASSERTION.encode(), FORMER_ASSERTION.encode(), 1)
        line = test_original[:test_original.index(CURRENT_ASSERTION.encode())].count(b"\n") + 1
        case = {"id": "T16-current", "rule": "the first successful fresh proof cannot carry a wrong file key",
                "product_file": PRODUCT, "product_sha256": runner.digest(product_original),
                "anchor": ANCHOR, "replacement": REPLACEMENT,
                "test_file": TEST_FILE, "test_sha256": runner.digest(test_original),
                "test_name": TEST, "package": "squeal-daemon", "target": ["--lib"],
                "features": ["dev-harness"],
                "expected_assertion": {"file_suffix": "registration/publication.rs",
                                       "line_start": line, "line_end": line,
                                       "panic_regex": r"assertion failed: h\.compare\(&proof, end\(\), true\)\.unwrap\(\)"}}
        parent = Path(tempfile.mkdtemp(prefix="squeal-t16-", dir=env.get("RUNNER_TEMP")))
        scratch = parent / "checkout"
        runner.git(checkout, "worktree", "add", "--detach", str(scratch), plan["head"])
        (scratch / "node_modules").symlink_to((checkout / "node_modules").resolve(), target_is_directory=True)
        result["scratch"] = str(scratch)
        result["cargo_target_dir"] = env["CARGO_TARGET_DIR"]
        result["restored_assertion_line"] = line
        # Each variant runs one unmutated baseline and one mutated product.
        # New process per test resets FIRST_SUCCESS, so neither variant can
        # inherit an already-spent corruption marker from the other.
        for label, test_bytes in [("current", test_original), ("former", test_former)]:
            variant = copy.deepcopy(case)
            variant["id"] = "T16-" + label
            variant["test_sha256"] = runner.digest(test_bytes)
            try:
                (scratch / TEST_FILE).write_bytes(test_bytes)
                (scratch / PRODUCT).write_bytes(product_original)
                observed = runner.run_case(variant, scratch, env, output, args.timeout_seconds)
                for phase in ["baseline", "mutant"]:
                    log = output / (variant["id"] + "-" + phase + ".log")
                    observed[phase + "_injection_count"] = log.read_text().count(MARKER) if log.exists() else None
                observed["harness"] = label
                result["variants"].append(observed)
                (output / (variant["id"] + ".json")).write_text(json.dumps(observed, indent=2) + "\n")
                print(variant["id"], observed["status"], flush=True)
            finally:
                (scratch / PRODUCT).write_bytes(product_original)
                (scratch / TEST_FILE).write_bytes(test_original)
        current, former = result["variants"]
        injection_valid = all(v.get("baseline_injection_count") == 0 and v.get("mutant_injection_count") == 1
                              and v.get("baseline_passed") and v.get("restored") and v.get("tests_unchanged")
                              for v in [current, former])
        result["injection_valid"] = injection_valid
        if injection_valid and current["status"] == "SURVIVED" and former["status"] == "KILLED":
            result["status"] = "COVERAGE_GAP_DEMONSTRATED"
            result["meaning"] = "The current macOS helper discards a wrong first successful proof that the former direct assertion rejects. This is coverage evidence, not a naturally occurring product failure."
        elif injection_valid and current["status"] == "KILLED" and former["status"] == "KILLED":
            result["status"] = "BOTH_REJECT"
        result["scratch_clean"] = not runner.git(scratch, "diff", "--exit-code").strip()
    except Exception as exc:
        result["error"] = f"{type(exc).__name__}: {exc}"
    finally:
        if scratch is not None and scratch.exists():
            try:
                runner.git(checkout, "worktree", "remove", "--force", str(scratch))
            except Exception as exc:
                result["cleanup_error"] = str(exc)
        if parent is not None and parent.exists():
            shutil.rmtree(parent)
        if "error" in result or "cleanup_error" in result or not result.get("scratch_clean"):
            result["status"] = "INCONCLUSIVE"
        (output / "coverage-t16-results.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps({"id": "T16", "status": result["status"]}), flush=True)
    # The differential experiment completed even if it demonstrates a gap.
    return 0 if result["status"] in ["COVERAGE_GAP_DEMONSTRATED", "BOTH_REJECT"] else 1


if __name__ == "__main__":
    sys.exit(main())
