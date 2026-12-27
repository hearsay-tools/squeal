#!/usr/bin/env python3
"""Eight exact-head mutation checks. Execute ONLY inside GitHub Actions.

python3 mutations.py --checkout "$GITHUB_WORKSPACE" --output "$RUNNER_TEMP/mutations"
Requires built/cached Rust targets, tracked plugin bundle, installed pnpm deps,
SQUEAL_NODE=absolute Node26, SQUEAL_PEER_NODE=absolute Node22.19+.
No test source is changed. Each original test must pass before its mutant counts.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time


def digest(data):
    return hashlib.sha256(data).hexdigest()


def execute(command, cwd, env, log, timeout):
    """Never raise on a command's exit status; retain evidence even after failure."""
    started = time.monotonic()
    result = {"command": [str(x) for x in command], "cwd": str(cwd), "log": str(log)}
    try:
        proc = subprocess.run(command, cwd=cwd, env=env, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, check=False, timeout=timeout)
        output = proc.stdout.decode("utf-8", errors="replace")
        result.update(returncode=proc.returncode, timed_out=False)
    except subprocess.TimeoutExpired as exc:
        output = (exc.stdout or b"").decode("utf-8", errors="replace")
        result.update(returncode=None, timed_out=True, error="command timed out")
    except OSError as exc:
        output = str(exc)
        result.update(returncode=None, timed_out=False, error=str(exc))
    result["seconds"] = round(time.monotonic() - started, 3)
    log.write_text(output)
    return result, output


def git(checkout, *args):
    proc = subprocess.run(["git", "--no-replace-objects", "-C", str(checkout), *args],
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    if proc.returncode:
        raise RuntimeError(proc.stderr.decode("utf-8", errors="replace"))
    return proc.stdout


def command(case, listing=False):
    cmd = ["cargo", "test", "--locked", "-j", "2", "-p", case["package"], *case["target"]]
    if case["features"]:
        cmd += ["--features", ",".join(case["features"])]
    cmd += [case["test_name"], "--", "--exact", "--ignored"]
    return cmd + (["--list"] if listing else ["--nocapture", "--test-threads=1"])


def ran_exactly_one(output, case, passed):
    status = "ok" if passed else "FAILED"
    # The named result AND harness counts must agree. Merely printing an
    # assertion, or cargo failing without running the test, cannot kill it.
    named = re.search(r"^test " + re.escape(case["test_name"]) + r" \.\.\.(?: " + status + r"$|[\s\S]*?^" + status + r"$)",
                      output, re.M)
    summary = r"test result: " + status + r"\. " + ("1 passed; 0 failed" if passed else "0 passed; 1 failed") + r"; 0 ignored;"
    return bool(named and re.search(r"^running 1 test$", output, re.M)
                and re.search(summary, output))


def product_assertion(output, case):
    expected = case["expected_assertion"]
    pattern = (r"thread '" + re.escape(case["test_name"]) +
               r"'(?: \(\d+\))? panicked at ([^\n]+):(\d+):(\d+):\n([\s\S]*?)"
               r"(?=\nthread '|\nfailures:|\ntest result:|\Z)")
    for match in re.finditer(pattern, output):
        path, line, column, message = match.groups()
        if (path.replace("\\", "/").endswith("tests/" + expected["file_suffix"])
                and expected["line_start"] <= int(line) <= expected["line_end"]
                and re.search(expected["panic_regex"], message)):
            return {"file": path, "line": int(line), "column": int(column),
                    "message": message[:5000]}
    return None


def check_node(path, major, env):
    if not path or not Path(path).is_absolute() or not Path(path).is_file():
        raise RuntimeError(f"Node {major} requires an absolute existing executable path")
    proc = subprocess.run([path, "--version"], env=env, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, check=False, timeout=30)
    version = proc.stdout.decode().strip()
    match = re.fullmatch(r"v(\d+)\.(\d+)\.(\d+)", version)
    if proc.returncode or not match or int(match[1]) != major:
        raise RuntimeError(f"expected Node {major}, got {version}")
    if major == 22 and tuple(map(int, match.groups())) < (22, 19, 0):
        raise RuntimeError("peer must meet the Node 22.19.0 floor")
    return version


def run_case(case, scratch, env, output, timeout):
    result = {"id": case["id"], "rule": case["rule"], "test_name": case["test_name"],
              "selected_count": 0, "status": "INCONCLUSIVE", "restored": False}
    product = scratch / case["product_file"]
    original = product.read_bytes()
    test = scratch / case["test_file"]
    test_before = test.read_bytes()
    try:
        if digest(original) != case["product_sha256"] or digest(test_before) != case["test_sha256"]:
            raise RuntimeError("source/test hash differs from pinned head")
        old, new = case["anchor"].encode(), case["replacement"].encode()
        if original.count(old) != 1 or old == new:
            raise RuntimeError("mutation anchor must match exactly once and change product bytes")
        selected, listing = execute(command(case, True), scratch / "rust", env,
                                    output / (case["id"] + "-selection.log"), timeout)
        result["selection"] = selected
        result["selected_count"] = len(re.findall(r"^" + re.escape(case["test_name"]) + r": test$", listing, re.M))
        # Invalid selection is recorded, never interpreted as a kill. Continue
        # to later cases regardless of selection/build/fixture problems here.
        if selected["returncode"] != 0 or result["selected_count"] != 1:
            result["reason"] = "exact ignored test not selected successfully"
            return result
        baseline, baseline_text = execute(command(case), scratch / "rust", env,
                                          output / (case["id"] + "-baseline.log"), timeout)
        result["baseline"] = baseline
        baseline_ok = baseline["returncode"] == 0 and ran_exactly_one(baseline_text, case, True)
        result["baseline_passed"] = baseline_ok
        # Still execute the mutant when the original test fails, but never
        # call that result a proven kill. A flaky/setup-red baseline is evidence.
        product.write_bytes(original.replace(old, new, 1))
        result["mutated_sha256"] = digest(product.read_bytes())
        mutant, mutant_text = execute(command(case), scratch / "rust", env,
                                      output / (case["id"] + "-mutant.log"), timeout)
        result["mutant"] = mutant
        result["executed_count"] = 1 if re.search(r"^running 1 test$", mutant_text, re.M) else 0
        result["assertion"] = product_assertion(mutant_text, case)
        compilation_error = bool(re.search(r"error\[E\d+\]|error: could not compile|failed to run custom build", mutant_text))
        tests_unchanged = test.read_bytes() == test_before
        result["tests_unchanged"] = tests_unchanged
        if (baseline_ok and mutant["returncode"] == 101 and not compilation_error
                and ran_exactly_one(mutant_text, case, False) and result["assertion"]
                and tests_unchanged):
            result["status"] = "KILLED"
        elif baseline_ok and mutant["returncode"] == 0 and ran_exactly_one(mutant_text, case, True):
            result["status"] = "SURVIVED"
            result["reason"] = "mutated product still passes the selected changed test"
        else:
            result["reason"] = "baseline/selection/setup/compile/timeout or unexpected failure; not a product assertion kill"
    except Exception as exc:
        result["reason"] = f"{type(exc).__name__}: {exc}"
    finally:
        # Always restore even on command errors/timeouts/assertion parser errors.
        # Fresh mtime deliberately makes Cargo rebuild restored sources next time.
        product.write_bytes(original)
        result["restored"] = product.read_bytes() == original
        result["tests_unchanged"] = test.read_bytes() == test_before
        if not result["restored"] or not result["tests_unchanged"]:
            result["status"] = "INCONCLUSIVE"
            result["reason"] = "restoration failed or test source changed"
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--plan", type=Path, default=Path(__file__).with_name("mutation-plan.json"))
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--timeout-seconds", type=int, default=1800,
                        help="per Cargo command, including cached build time; no failure retries")
    parser.add_argument("--target-dir", type=Path, help="existing Cargo cache; defaults to checkout/rust/target")
    parser.add_argument("--cases", nargs="+", help="case IDs, space or comma separated; default all eight")
    args = parser.parse_args()
    # The guard comes before creating worktrees, writing logs or invoking tools.
    if os.environ.get("GITHUB_ACTIONS") != "true" or not os.environ.get("GITHUB_RUN_ID"):
        parser.error("execution is restricted to GitHub Actions; no host test/build runs")
    plan = json.loads(args.plan.read_text())
    if len(plan["cases"]) != 8 or len({c["test_name"] for c in plan["cases"]}) != 8:
        parser.error("exactly eight distinct named tests are required")
    requested = [part for item in (args.cases or []) for part in item.split(",") if part]
    known = {c["id"] for c in plan["cases"]}
    if len(set(requested)) != len(requested) or set(requested) - known:
        parser.error("--cases requires unique IDs from " + ", ".join(sorted(known)))
    selected_cases = [c for c in plan["cases"] if not requested or c["id"] in requested]
    checkout = args.checkout.resolve()
    output = args.output.resolve()
    if output.exists() and any(output.iterdir()):
        parser.error("--output must be empty; prior evidence is never overwritten")
    output.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, GIT_NO_REPLACE_OBJECTS="1", CARGO_TERM_COLOR="never", RUST_BACKTRACE="0")
    summary = {"head": plan["head"], "base": plan["base"], "github_run_id": env["GITHUB_RUN_ID"],
               "runner_os": env.get("RUNNER_OS"), "required_kills": 8,
               "selected_cases": [c["id"] for c in selected_cases],
               "plan_sha256": digest(args.plan.read_bytes()), "results": []}
    scratch = None
    parent = None
    try:
        if git(checkout, "rev-parse", "HEAD").decode().strip() != plan["head"]:
            raise RuntimeError("checkout is not the exact candidate SHA")
        if git(checkout, "status", "--porcelain", "--untracked-files=no").strip():
            raise RuntimeError("checkout has tracked modifications")
        summary["node"] = check_node(env.get("SQUEAL_NODE"), 26, env)
        summary["peer_node"] = check_node(env.get("SQUEAL_PEER_NODE"), 22, env)
        env["PATH"] = str(Path(env["SQUEAL_NODE"]).parent) + os.pathsep + env["PATH"]
        for path in ["node_modules/vitest/package.json", "node_modules/eslint/package.json",
                     "plugins/claude-code/dist/cli/squeal.mjs"]:
            if not (checkout / path).is_file():
                raise RuntimeError(f"prebuilt/installed fixture missing: {path}")
        target = (args.target_dir or Path(env.get("CARGO_TARGET_DIR", checkout / "rust/target"))).resolve()
        env["CARGO_TARGET_DIR"] = str(target)
        parent = Path(tempfile.mkdtemp(prefix="squeal-mutations-", dir=env.get("RUNNER_TEMP")))
        scratch = parent / "checkout"
        git(checkout, "worktree", "add", "--detach", str(scratch), plan["head"])
        (scratch / "node_modules").symlink_to((checkout / "node_modules").resolve(), target_is_directory=True)
        summary["scratch"] = str(scratch)
        summary["cargo_target_dir"] = str(target)
        # Every case gets a result; nonzero subprocess exits never stop this loop.
        for case in selected_cases:
            result = run_case(case, scratch, env, output, args.timeout_seconds)
            summary["results"].append(result)
            (output / (case["id"] + ".json")).write_text(json.dumps(result, indent=2) + "\n")
            print(case["id"], result["status"], "selected=" + str(result["selected_count"]), flush=True)
            (output / "mutation-results.json").write_text(json.dumps(summary, indent=2) + "\n")
        summary["scratch_clean"] = not git(scratch, "diff", "--exit-code").strip()
    except Exception as exc:
        summary["error"] = f"{type(exc).__name__}: {exc}"
    finally:
        existing = {r["id"] for r in summary["results"]}
        for case in selected_cases:
            if case["id"] not in existing:
                summary["results"].append({"id": case["id"], "test_name": case["test_name"],
                                           "status": "INCONCLUSIVE", "selected_count": 0,
                                           "reason": summary.get("error", "not reached")})
        if scratch is not None and scratch.exists():
            try:
                git(checkout, "worktree", "remove", "--force", str(scratch))
            except Exception as exc:
                summary["cleanup_error"] = str(exc)
        if parent is not None and parent.exists():
            shutil.rmtree(parent)
        summary["attempted_count"] = sum("selection" in r for r in summary["results"])
        summary["killed_count"] = sum(r["status"] == "KILLED" for r in summary["results"])
        summary["selected_pass"] = (summary["killed_count"] == len(selected_cases)
                           and summary["attempted_count"] == len(selected_cases)
                           and summary.get("scratch_clean", False) and "error" not in summary
                           and "cleanup_error" not in summary)
        summary["pass"] = (summary["killed_count"] == 8 and summary["attempted_count"] == 8
                           and summary.get("scratch_clean", False) and "error" not in summary
                           and "cleanup_error" not in summary)
        (output / "mutation-results.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps({k: summary[k] for k in ["attempted_count", "killed_count", "selected_pass", "pass"]}), flush=True)
    return 0 if summary["selected_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
