"""One named baseline test must pass, then fail under one deliberately removed safeguard."""
from pathlib import Path
import os
import subprocess
import sys

kind = sys.argv[1]
root = Path.cwd()
tunnel = root / "crates/squeal-remote/src/providers/agent37/tunnel.rs"
reach = root / "crates/squeal-daemon/src/registration/remote/mod.rs"
walk = root / "crates/squeal-remote/src/pool_router/walk.rs"
cases = {
    "retry": (tunnel, 'Ok(None) => waited = true,', 'Ok(None) => return Err(local("retry removed")),',
              "squeal-remote", "remote", "a_gateway_that_does_not_reach_the_machine_yet_is_asked_again"),
    "deadline": (tunnel, 'self.start.elapsed() >= self.options.connect_timeout', 'false',
                 "squeal-remote", "remote", "the_wait_ends_with_the_time_for_one_connection_and_says_what_it_waited_for"),
    "auth": (tunnel, '"HTTP 502" | "HTTP 503" | "HTTP 504"', '"HTTP 401" | "HTTP 502" | "HTTP 503" | "HTTP 504"',
             "squeal-remote", "remote", "every_other_refusal_ends_the_connection_at_once"),
    "reason": (reach, 'return Err(format!("remote {why}"))', 'return Err("none served it".into())',
               "squeal-cli", "cli", "a_run_hears_why_no_pool_is_free"),
    "mask": (walk, 'let why = masked::masked(why);', 'let why = why.to_owned();',
             "squeal-cli", "cli", "a_run_hears_why_no_pool_is_free"),
}
file, old, new, package, target, test = cases[kind]
cmd = ["cargo", "test", "--locked", "-p", package, "--test", target, test, "--", "--nocapture", "--test-threads=1"]

def run(label):
    result = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=180)
    Path(f"../../{kind}-{label}.log").write_text(result.stdout)
    print(result.stdout, flush=True)
    return result

baseline = run("baseline")
if baseline.returncode or "1 passed" not in baseline.stdout:
    raise SystemExit("Baseline did not pass the named test; mutation is unverified")
text = file.read_text()
assert text.count(old) == 1, (kind, text.count(old))
text = text.replace(old, new)
if kind == "deadline":
    # Remove the inner exchange deadline as well as the outer controller's stop.
    text = text.replace("timeout: o.connect_timeout,", "timeout: Duration::from_secs(60),")
file.write_text(text)
mutant = run("mutant")
print(f"REVIEW_C mutation={kind} test={test} baseline={baseline.returncode} mutant={mutant.returncode}", flush=True)
assert mutant.returncode != 0 and "test result: FAILED" in mutant.stdout, "Mutant not killed by a built named test"
