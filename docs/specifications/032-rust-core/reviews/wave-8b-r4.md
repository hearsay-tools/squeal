# Spec 032 Wave 8b R4: PASS

**0 blockers, 0 should-fix, 0 nits** at `fc680ea63ad614e09454ca1925a8c3c5d4b15347`. Both [R3 blockers](wave-8b-r3.md) close. This is the independent review gate, not permission to land without passing exact-commit CI.

## Verification

Clean `cez/647d51e1`, `export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD origin/cand/032w8b-r4 origin/main`:

```text
fc680ea63ad614e09454ca1925a8c3c5d4b15347
fc680ea63ad614e09454ca1925a8c3c5d4b15347
855dc148ba3e1c781ac811168714b3ff840ef80a
```

`git ls-remote origin refs/heads/cand/032w8b-r4 refs/heads/main` agreed. `git diff --shortstat 6fe5d9eb72 HEAD`: 22 files, +591/-227, commits `5cffa394a1` and `fc680ea63a`. From `origin/main`: 100 files, +6565/-843. `git diff --check` clean on both ranges.

`gh run list --commit fc680ea63ad614e09454ca1925a8c3c5d4b15347`, `gh run view` and failed job log (2026-12-14, 22:24 Europe/Warsaw):

- Rust `49394085458`: attempt 2 in progress. Both Ubuntu runners passed. macOS 26 running allocator tests. Attempt 1 failed on macOS, job `152025842908`, in `squeal-daemon/tests/launch/steps.rs:108` and `launch/entry.rs:120`. Neither file changed in this wave. Cause unverified. The two cases passed together here on Linux, not a macOS verdict.
- Rust parity `49394085453`: attempt 1 in progress, job `152025842217`, `Clone daemon on both Node pairings`.
- Private material `49394085630`: attempt 1 success.

From `rust/`, `cargo` below means `~/.cargo/bin/cargo`. Targeted tests ran under `squeal hold`. Node orders were `SQUEAL_NODE`/`SQUEAL_PEER_NODE` set to the absolute nvm binaries for 22.19.0/26.13.0 then 26.13.0/22.19.0.

| Command on candidate | Result |
| --- | --- |
| `pnpm install --frozen-lockfile`; `pnpm run lint`; `pnpm run typecheck` | pnpm 12.15.0; 5484 files, no fixes, 3 warnings, 2 infos; `tsrs --fast --noEmit` clean |
| `pnpm run check:board`; `pnpm run check:private` | 161 files, 332 open and Triage rows, OK; 6565 added lines in 100 files, OK, empty local denylist skipped |
| `cargo fmt --check` | exit 0, no diff |
| `cargo clippy --locked -j 2 -p squeal-hosts -p squeal-engine -p squeal-daemon --all-targets -- -D warnings` | clean in 21.98 s; also clean with `--features squeal-daemon/daemon-allocator` before `--`, 42.92 s |
| `cargo test --locked -j 2 -p squeal-keys -p squeal-hosts -- --test-threads=2` | keys 33 unit and 14 vector tests, hosts 93 passed, 0 failed |
| `cargo test --locked -j 2 -p squeal-engine --test keying --test assembly -- --test-threads=2` | keying 32 passed, 2 ignored; assembly 42 passed, 61 ignored; 0 failed |
| `cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test daemon_service -- --test-threads=2` | 148 passed, 4 ignored, 0 failed; all 7 native proof cases passed |
| `cargo test --locked -j 2 -p squeal-engine --test terminal -- --ignored --test-threads=2` | 4 passed per order (1.30 s, 1.32 s), 0 failed |
| Same command with `--test assembly`, then `--test keying` | 61 assembly passed per order (25.99 s, 27.25 s); 2 keying passed per primary Node, 0 failed |
| `cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --lib -- launch::entry::steps::slow_enters_during_fast_record_grace_before_end launch::entry::slow_record_cannot_invalidate_fast_during_git --test-threads=2` | 2 passed, 390 filtered out |

`squeal checks` lists no Rust tests. `squeal status --wait 60000 $(git diff --name-only origin/main HEAD)` twice exited 3: unmatched paths including Rust. The one selected file, `test/policy/board-layout.test.ts`, was current with no known failures, also checked by name. Revision 0, worktree 0 known failures, 1 unknown of 2892 files. No build script or local full suite. Step 6c: base and candidate above, no paired job, cells or measurements supplied. Phase 3a defers launcher comparison to Wave 10.

## Blockers

None. I used an external `rustc --edition 2024 --test` harness linked to the candidate libraries and fixtures for the additional checks below. `r4 --test-threads=1 --nocapture`: 2 passed. `r4 r4_writer --nocapture` with the Node order reversed: 1 passed. Removed the probes. Paths below are relative to `rust/crates/`.

### B2a closed: pytest selection and denial (032-279/280)

`squeal-hosts/src/pytest/environment/site.rs` reads the sorted distribution names and entry-point text once for plugin discovery, local fingerprint and portable hash. `hash.rs:82-103` normalizes editable and worktree spellings. Interpreter device, inode and times stay in the local fingerprint. No JS key or golden vector changed. The host test compares installations in different roots and changes just the registration name.

`squeal-engine/src/assembly/plan/evidence.rs` attaches the flight's selection on result ack for the same nonempty state updates as `Outcomes::ack`. Inventory replacement carries that evidence, not the latest scan's claim. `plan.rs` and `status.rs` use the same trust check. A changed finder at a settled key queues work again. Missing restart evidence does not settle pytest. `scan.rs:230-240` bars a completion if the refreshed selection differs from the flight or published inventory.

With empty `hook_one.py` and unchanged `METADATA`, changing only `[pytest11]` from `demo = hook_one` to `other = hook_one` withdrew the pass through inventory ack and successful input confirmation. Restoring the original selection before a replacement result recovered the original key and pass. Quiet wake at 30,000 ms instead ran the changed registration and failed at a different key. Seed, same-key finder, late switch and restoration controls passed.

Independent scratch `squeal-dev`, real pytest 9.2.0, no Node on the registered PATH: I held `test_sample.py` at a file barrier only when `hasplugin('demo')` was false. `Before` for `pytest test_sample.py` returned Silent after the rename and Silent again while the new test waited. After release the same consumer received a denial reporting `1 check passed, 1 known failure, none inherited` at revision 0. On restoring `demo`, a new consumer got Silent, then the original pass key settled. The pending answers did not consume the denial.

### B4a closed: acknowledgement and retirement (032-279)

`squeal-engine/src/assembly/run.rs` keeps the public directory in `pending_run()` across retries. `host/worker/retirement.rs` matches the dispatch part and path, not every retiring host. On ack, `logs.rs` verifies the original directory and renames it privately for an outstanding writer. A JS writer received a separate relative symlink. A finished writer needs no deferred cleanup. Normal polling collects finished handles without a blocking join. Shutdown hands joins and cleanup to the reaper under the remaining close budget.

`missing_root_loss_retains_dispatch_facts` passed both orders with the wrong-token, retry, stale loss and immediate absence assertions intact. The delayed removal cases are in `tests/assembly/container/retirement.rs`, not a fifth terminal test. Both reap and shutdown passed with the fixture Docker CLI. Quiet, shutdown, `groups::pending_nudge`, `policy::overload` and `lost_root::loss` controls passed.

Independently I kept the JS child blocked through the root rename, loss staging, wrong token and correct ack. The public directory remained until correct ack, then disappeared in both orders. Ack took 87 and 93 microseconds in these two probes. The private directory had the original inode and marker. A real Node `mkdirSync(..., {recursive:true})` below the writer alias returned `ENOENT` both times. After release and shutdown neither directory nor the link remained.

## Should-fix and nits

None.

## What fits and inputs for the next wave

- No reopening of B1, B2b, B3, B4b or S1. Largest repair file: `assembly/plan.rs`, 299 lines. No new unsafe, dependency, integration binary, live TS store write or TS source edit in the repair. The full wave adds only a local `squeal-hosts` dependency edge. No D15 waiver.
- Keep producer checks before the disk fence. Confirm outside SQL, then revalidate at the denial transaction. Never promote discovery alone into a settled result. Keep the replacement barrier at discovery, not ahead of terminal staging or planner deadlines. Preserve the caller's shorter deadline across polls (registration defaults: Git 5 s, call 30 s, close 2 s).
- Require green exact-SHA CI before landing. A changed candidate needs another independent review. No release or cutover claim.
