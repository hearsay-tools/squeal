# Spec 032 Wave 8a R3: FAIL

**2 proven blockers** (B3, B8), **1 should-fix** (S1), **0 nits**. B1/B4 resolved.
Bounded by [R2](wave-8a-r2.md) and `git diff 63826449eb..9b5c44c07a` (14 files). The only intervening change from R2's candidate to `63826449eb` was its review. Paths below are relative to `rust/crates/squeal-hosts/`.

## Verification

Clean `cand/032w8a-r3` content, 2026-12-14. Commands and output excerpts:

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD
9b5c44c07a4528a10358aab496ae591617469468
git merge-base HEAD 626eebd26455d9aca01a5ebe653577daa0e46361
626eebd26455d9aca01a5ebe653577daa0e46361
git diff --check 626eebd264..HEAD    (empty)
pnpm install --frozen-lockfile       Done in 217ms using pnpm v12.15.0
pnpm run check:board                 board: 161 files, 333 open and Triage rows, ok
pnpm run check:private               private: 8586 added lines in 65 files over 626eebd26455d9aca01a5ebe653577daa0e46361, ok
                                     SQUEAL_PRIVATE_DENYLIST is empty; the private denylist rule is skipped
pnpm run lint                        Checked 5483 files in 1759ms. No fixes applied. 3 warnings, 2 infos.
pnpm run typecheck                   tsrs --fast --noEmit (exit 0)
pnpm run build                       tsrs --fast -p tsconfig.build.json && pnpm run build:plugin (exit 0)
git status --porcelain               (empty)
cd rust
~/.cargo/bin/cargo fmt --check       (exit 0)
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-hosts --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 10.04s
~/.cargo/bin/cargo test --locked -j 2 -p squeal-hosts
tests/hosts.rs: 78 passed; 0 failed; 0 ignored (Linux). Unit and doc tests: 0 each.
~/.cargo/bin/cargo test --locked -j 2 -p squeal-hosts --test hosts pytest::provenance -- --nocapture
8 passed; 0 failed; 0 ignored; 70 filtered out (no offline skips)
~/.cargo/bin/cargo test --locked -j 2 -p squeal-hosts --test hosts pytest::real -- --nocapture
live pytest 9.2.0 on fixture copy; 1 passed; 0 failed; 77 filtered out
```

`squeal checks` lists no Cargo suite. From the root, `squeal status --wait 60000 $(git diff --name-only 626eebd264..HEAD -- rust)` exited 3: `No verdict: no test file's closure holds` the Rust paths. `squeal status`: 0 known failures, 1 of 2,892 files unknown (`test/checkout/left-under.test.ts`, not selected). No local full suite, live Docker or step 6c benchmark. No benchmarked subsystem changed.

`gh run list --commit 9b5c44c07a4528a10358aab496ae591617469468` and `gh run view <id> --json headSha,status,conclusion,jobs,attempt`: all matched the exact candidate, attempt 1.

| Workflow | Run | Jobs / conclusions |
|---|---:|---|
| Rust | 49329443311 | Ubuntu 24.04 x64 151794221904 and ARM 151794221856 success. macOS 26 151794221108 success. |
| Rust parity | 49329443197 | CLI parity 151794219882 in_progress at 17:10 Europe/Warsaw (Clone daemon on both Node pairings); no conclusion yet. |
| Private material | 49329443191 | No private material added 151794219391 success. |

`gh run view 49329443311 --job 151794221108 --log`: macOS hosts `77 passed; 0 failed; 0 ignored`. All six `process::group` cases logged `ok`, including `signalling_during_and_after_a_clean_exit_is_harmless` and `reaps_survivors_even_before_caller_waits`.

## Blockers

### B3, proven: retarget to another requested file still empties the failing file (032-276)

`src/pytest/run/report.rs:218-226,252-276` assigns items by canonical path. `events.rs:36-56,60-82` accepts a single matching collector path or one item with the right failure count. Neither checks that the logical identity names a different requested file. Once the wrong owner consumes the failure, `finish.rs:98-121` sees no unmatched event. This breaks 007 D3/D6 and 032 D15 even with an intact event log.

I linked a temporary `rustc --edition 2024` driver against the clean test build's `squeal_hosts` rlib. I used `tests/pytest/{mod,real}.rs` setup, `read_environment`, default `run_pytest` and an `ended` callback to inspect JSONL. Real pytest 9.2.0. In `tests/pytest/provenance.rs:117-142`, change only the symlink destination from `other.py` to `test_b.py`. Run both files in one batch:

```python
# test_a.py
import os; os.unlink('test_a.py'); os.symlink('test_b.py', 'test_a.py')
def test_a(): assert False
# test_b.py
def test_b(): assert False
```

The collected path for `test_a.py::test_a` is B, but its failed call names A in both `nodeid` and `location.path`. Repeat with `raise RuntimeError('oops')` instead of A's function. The failed `Module` collector has `nodeid=test_a.py` and `path` ending in `/test_b.py`. Results (last field: file error present):

```text
call:    Completed failure=None exit=Some(1) files=[("test_a.py", [], false), ("test_b.py", [("test_a", Fail), ("test_b", Fail)], false)]
collect: Completed failure=None exit=Some(1) files=[("test_a.py", [], false), ("test_b.py", [("test_b", Fail)], true)]
```

**Repair:** give both joins one owner check against the pre-launch logical and physical file map. Resolve pytest file identities relative to its rootdir, not the post-run filesystem. If they conflict, withhold ambiguous completions and surface runner failure. Never give B A's check or collection error. Add both variants above. Preserve B's independently attributable results and the cancellation control.

### B8, proven by source: leader exit does not prove zombie-only cleanup (032-275)

`src/process/group.rs:206-225,231-235,262-280` now distinguishes `waitid`, `killpg` and `wait`, preserves errors together and keeps the leader waitable until after group KILL. But the macOS guard turns **every** group EPERM into success once that leader exited. `waitid(P_PID, ...)` says nothing about other group members.

Apple `xnu-12377.121.6`, `bsd/kern/kern_sig.c:301-378,1643-1668,1710-1719` (read with `gh api repos/apple-oss-distributions/xnu/contents/bsd/kern/kern_sig.c?ref=xnu-12377.121.6`): the group walk filters zombies. A live member denied by credential or policy checks contributes nothing to `nfound`. The POSIX result for zero is EPERM. With an exited leader and a sole such survivor, no signal reaches the survivor, yet a successful leader wait leaves `exit.error = None`. This violates R2's requirement not to mask genuine permission failures. It does not imply the CI runner had a denied survivor.

I isolated `signal` in a temporary Rust driver, selected its macOS arm and injected `Err(Errno::PERM)` for `kill_process_group`. This tests classification, not a live macOS permission change:

```text
live leader / EPERM => Err(... PermissionDenied ...)
only zombie / EPERM => Ok(())
exited leader + permission denied for survivor / EPERM => Ok(())
```

**Repair:** while the leader still pins the group, excuse macOS EPERM only with evidence of no live members. Surface the cleanup error on a live member or inconclusive check. Cover both caller and waiter paths with injected denied and unknown membership, plus the real clean exit and same-user survivor tests. Do not retry a signal against a recycled group.

## Should-fix

**S1, proven delta note (032-277).** The exact 126/127 payloads now produce `HostOutcome::Fail` with `ran payload`. Absent and non-executable `./gone` produce `State::CommandMissing`. But `src/container/preflight.rs:55-56` proves only resolution and execute permission. `docker.rs:62-70,149-157` still certifies the subshell's code even if `exec` failed. With `tests/container/fixture.rs` and the `vanished` argument from `execution.rs:205-220`, create `gone` mode 0755 containing `#!/no-such-interpreter` followed by `echo started > marker`. The temporary driver got `started=false`, `Ok(... code: Some(127) ... Fail(... exec: ./gone: not found ...))`. The script never ran. `src/process/command.rs:47-52` distinguishes these cases. Record launch failure apart from payload exit, or qualify unconfirmed launch as an execution error. Add this control alongside both real exits. Do not classify by stderr.

## What fits and inputs for the next wave

- **B3 controls:** `tests/pytest/provenance.rs:92-194` passed both exact R2 cases. Truncation then `KeyboardInterrupt` exited 2 with runner failure and no completions. Retargeting to unrequested `other.py` exited 1 with runner failure and only B's failure retained. An unowned collector at exit 0, duplicate identities, extra failed phase and ambiguous directory collector were rejected. `tests/pytest/live.rs` kept only `ok.py` on cancellation. The live five-file fixture preserved a genuine collection error without runner failure.
- **B1/B4 resolved:** `src/pytest/environment/toml.rs:249-259` reserves the final three quotes and keeps zero to two before them. `tests/pytest/{mod,discovery,options}.rs` exercised four and five quotes in both literal and basic strings. PDM kept the PEP 582 note and no install command. Inline `--lf` refused before any batch. List values retained one or two content quotes. Six-quote endings after `word` and the broken PDM table remained invalid.
- Keep `tests/process/group.rs:39-86` (exit 7, racing and late signals, survivor gone before caller wait) and the existing Docker missing/mismatched record controls. No frozen surface or TypeScript change. No nits.

Do not land this SHA. Apply the step 6 repair budget before another B3 repair. Re-review the fixes and delta on a new exact candidate.
