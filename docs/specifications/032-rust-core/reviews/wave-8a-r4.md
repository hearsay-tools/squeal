# Spec 032 Wave 8a R4: FAIL

**1 proven blocker (B3), 1 should-fix note (S1), 0 nits.** B8 resolved by inspection and injected tests. Live macOS unverified. Both original B3 examples now pass, but the same retargeting can still erase a failed check belonging to B. The direct missing-interpreter case is fixed.

## Verification

Clean `cand/032w8a-r4` content, 2026-12-14. Bounded by [R3](wave-8a-r3.md) and `git diff 280751cd96..a64a441291` (10 files). `280751cd96` itself added only R3. Paths below are relative to `rust/crates/squeal-hosts/` unless stated otherwise.

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD
a64a4412919f52c097f94299a29f407bd59bc5ab
git merge-base HEAD 626eebd26455d9aca01a5ebe653577daa0e46361
626eebd26455d9aca01a5ebe653577daa0e46361
git diff --check 626eebd264..HEAD   (empty)
pnpm install --frozen-lockfile      Done in 201ms using pnpm v12.15.0
pnpm run check:board                board: 161 files, 333 open and Triage rows, ok
pnpm run check:private              private: 9063 added lines in 67 files over 626eebd26455d9aca01a5ebe653577daa0e46361, ok
                                    SQUEAL_PRIVATE_DENYLIST is empty; the private denylist rule is skipped
pnpm run lint                       Checked 5483 files in 1873ms. No fixes applied. 3 warnings, 2 infos.
pnpm run typecheck                  tsrs --fast --noEmit (exit 0)
pnpm run build                      tsrs --fast -p tsconfig.build.json && pnpm run build:plugin (exit 0)
git status --porcelain              (empty)
cd rust
~/.cargo/bin/cargo fmt --check      (exit 0)
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-hosts --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.87s
~/.cargo/bin/cargo test --locked -j 2 -p squeal-hosts
tests/hosts.rs: 86 passed; 0 failed; 0 ignored (Linux). Unit and doc tests: 0 each.
~/.cargo/bin/cargo test --locked -j 2 -p squeal-hosts --test hosts -- pytest::provenance pytest::real pytest::live::live_cancel --nocapture
live pytest 9.2.0 on fixture copy
13 passed; 0 failed; 0 ignored; 73 filtered out (no offline skips)
```

`squeal checks` lists no Cargo suite. From the root, `squeal status --wait 60000 $(git diff --name-only 280751cd96..HEAD)` exited 3: `No verdict: no test file's closure holds` the ten Rust paths. `squeal status`: 0 known failures, 1 of 2,892 files unknown (`test/checkout/left-under.test.ts`, not selected). No local full suite, live Docker or step 6c benchmark. No benchmarked subsystem changed.

`gh run list --commit a64a4412919f52c097f94299a29f407bd59bc5ab`, `gh run view <id> --json headSha,status,conclusion,jobs,attempt` and Cargo job logs. All three workflows matched the exact SHA on attempt 1.

| Workflow | Run | Jobs / conclusions |
|---|---:|---|
| Rust | 49334413938 | Ubuntu 24.04 x64 151812141827 and ARM 151812142438 success (86 host tests each). macOS 26 151812142296 failed before hosts ran. |
| Rust parity | 49334414172 | CLI parity 151812141055 in_progress at 17:32 Europe/Warsaw (Clone daemon on both Node pairings). |
| Private material | 49334413989 | No private material added 151812140607 success. |

**Rust failed on macOS 26.** `gh run view 49334413938 --job 151812142296 --log`: Clippy passed and Cargo compiled `squeal-hosts`. In `squeal-daemon --test hooks_and_settlement`, `history_presence::scoped::scoped_git_outside_private_authority_and_legacy_compare_inside_it` failed at `tests/history_presence/git.rs:43`: `assertion failed: git.clean_head(end()).unwrap().is_some()`. Result: `260 passed; 1 failed; 15 ignored`. No hosts execution in this log. The daemon crate is unchanged from the wave base. Cause unknown. Rust CI is red. This failure does not establish a B8 defect.

## Blocker

### B3, proven: an imported test can lose B's own failure while B still completes (032-276)

`src/pytest/run/events.rs:55-89` treats a phase's source location as a second owner. A test collected in B can be defined in A. When the node ID and physical path both identify B but the definition is in A, `agrees` marks A incomplete and `owner` rejects B's item. `report.rs:199-206,222-234,265-280` then completes B from the remaining items. `finish.rs:98-127` reports a runner failure **and** exports that partial completion. This breaks R3's requirement to preserve B's independently attributable results, 007 D3/D6 and 032 D15. The problem is in the host report, not a claim about a live store.

I linked a temporary `rustc --edition 2024` driver against the clean test build. Use `tests/pytest/provenance.rs:131-161` with `read_environment`, default `run_pytest`, files A then B in one batch, and these bodies:

```python
# test_a.py
import os; os.unlink('test_a.py'); os.symlink('test_b.py', 'test_a.py')
def test_a(): assert False
def test_shared(request): assert request.module.__name__ == 'test_a'

# test_b.py
from test_a import test_shared
def test_b(): pass
```

The `ended` callback captured a failed `test_a.py::test_a` and a separate failed `test_b.py::test_shared`. The latter's item path ends in `/test_b.py`, its `location.path` is `test_a.py`, and the assertion reports `'test_b' == 'test_a'`. B's other test passes. Rust returned:

```text
Completed Some("pytest: conflicting file identities or an unassigned failure in test_a.py, test_b.py") Some(1)
completed = [("test_b.py", [("test_b", Pass)], file_error=false)]
```

Remove the first two lines of A's body (no retarget, only `test_shared`). Rust returns the same partial result. I replayed that control's JSONL with `pnpm exec tsx` through the repository's `src/runners/pytest/run/{events,report}.ts` (`parsePytestEvents`, `readBatch`). TypeScript keeps A's `test_shared` pass and B's `test_shared` failure plus `test_b` pass. It uses `location` for the source line, not the owner (`report.ts:80-96,161-185`). Do not copy its misattribution of A on the retargeted input.

**Repair if authorized:** keep the logical node ID vs pinned physical path check for items and collectors. Do not veto an agreed owner based solely on a source line. Never complete a file from a passing subset after rejecting one of its own items. Replace the synthetic location-only expectation at `tests/pytest/provenance.rs:216-242` with a real import control and test the combined case above. Require both B results in both cases. Withhold A and report runner failure only on retarget. Keep a nested-root conflict test using an actual node ID mismatch.

## Should-fix

**S1, proven delta note (032-277).** `src/container/preflight.rs:59-70` checks one interpreter, not whether that interpreter can start. `src/container/docker.rs:63-70,149-157` still certifies the subshell's code. Using `tests/container/fixture.rs` and the `vanished` argument, set both files to 0755: `gone` starts with `#!./interp` then `echo started > marker; exit 127`; `interp` contains `#!/no-such-interpreter`. The Linux driver saw no marker, `exec: ./gone: not found`, and `Ok` with `Some(127)` and `HostOutcome::Fail`. The payload never started. Add this control. Check a bounded interpreter chain or return an execution error for an unconfirmed launch. Do not infer this from stderr or reserve exit codes.

## What fits and next inputs

- **B3 controls:** both R3 examples with failing B passed. I repeated both with passing B. Each exited 1, set runner failure, omitted A and returned only B's own `test_b` pass, no file error. The cancellation test kept only the completed file. The truncated interrupt and unrequested retarget controls passed.
- **B8 resolved (032-275):** `src/process/group.rs:203-234` pins the child while the caller checks with `NOHANG` or the waiter cleans up before reaping. `pgrp.rs:15-78,91-135` requires observed exit and a successful empty or leader-only list. A full buffer grows. Misaligned, oversized, failed or unknown answers and other members cannot clear EPERM. Non-Darwin membership is unknown. The signal is not retried. Apple XNU `xnu-12377.121.6`, `bsd/sys/proc_info.h:52` and `bsd/kern/proc_info.c:361-484` (`gh api`): selector 2 filters by process group, walks live and zombie lists and returns bytes. A temporary Rust probe also passed leader-only, oversized length, 16/32/64 growth and failed wait evidence (both waitid and killpg errors retained). No live macOS result. The EPERM and membership combinations were injected, not a live macOS permission change.
- **S1 controls:** in the same Docker stub driver, direct `#!/no-such-interpreter` returned `Err(CommandMissing)` with no marker. Real `#!/bin/sh` payloads wrote `started` and returned `HostOutcome::Fail` with 126 and 127 respectively. The missing and mismatched Docker record tests remain green.

No nits. Do not land this commit. B3 has had three repairs. Under process step 6, take the reproduction, cost and options to the human before a fourth. No change to a frozen surface or TypeScript is required by this finding.
