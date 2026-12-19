# Wave 11a-4 R2: FAIL 6bcc1dee5cc99836c6946ee85050de0ecb3d0490

Two proven blockers in 032-341: B1 and the timeout report in B5. B2, B3, B4, B6, B7 and S2 closed. S1 partly open. One related should-fix, no nits. No other 032-343 item reopened. Bounded by [R1](wave-11a-4.md) and `666af647af..6bcc1dee5c` on `cand/032w11a-4-r2`, under 032 D15.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD                      6bcc1dee5cc99836c6946ee85050de0ecb3d0490
git diff --shortstat 666af647af..HEAD   37 files changed, 2115 insertions(+), 314 deletions(-)
git diff --check 666af647af..HEAD       no output
pnpm install --frozen-lockfile          pnpm 12.15.0, done
pnpm run lint                           5521 files, 3 warnings, 2 infos
pnpm run typecheck                      exit 0
pnpm run build                          TS and 5 plugin builds, exit 0
git status --short                      clean before and after build
pnpm run check:private 666af647af       2115 added lines in 37 files, OK, local denylist empty
(cd rust && cargo fmt --check)          exit 0
(cd rust && cargo test --locked -p squeal-daemon --features daemon-allocator --no-run)
  exit 0, 7 test executables, no target/debug/squeal-dev; see S2
squeal status --wait 60000 $(git diff --name-only 666af647af..HEAD)
  exit 3, revision 7: no test closure holds the 37 Rust paths. Worktree 0 known failures,
  1 unknown of 2901. Not Rust coverage.
squeal status --wait 60000 <review>     no closure. Unscoped wait returned on quiet at revision 8,
  0 running, 0 queued, baseline test/checkout/left-under.test.ts unknown.
```

`gh run list --commit $(git rev-parse HEAD)`, `gh run view <id> --json jobs,attempt,headSha` and job logs via `gh api repos/{owner}/{repo}/actions/jobs/<id>/logs`. Exact SHA and branch, **attempt 1** throughout. No workflows started or retried by this review.

- **Rust 50522396105 failed**. Ubuntu x64 155890435357: CLI 225 passed, 1 failed (B5). Ubuntu ARM 155890435552: success, CLI 226/226. macOS 26 155890435599: CLI 221 passed, 4 failed (S1 and the separate `tests/lifecycle/bounds.rs:24` 20 s assertion). Coordinator notified. The latter also failed on R1; attribution unverified.
- **Rust parity 50522396099 passed**. Job 155890435147: 315/315 CLI, 78/78 bench twice. Kit, both native hook and both clone jobs passed.
- **Private material 50522396104 passed**, job 155890434840. **CI not triggered** for R2. `git diff --stat f4fb8c5eac..HEAD -- ':!rust'` shows only the R1 review. Prior CI 50514902980 attempt 1 had the Node 22 shard 1 `host-nice.test.ts` failure (155867111357), not an exact-SHA result.

### Live differential setup

Both Node 26.13.0 and 22.19.0 on Linux, each first on `PATH`. Used the supplied exact-SHA debug `squeal` (also a byte-identical copy beside the candidate plugins) and `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs`. Each case had a fresh Git repo, cleared environment except `PATH`, private `HOME`, `TMPDIR`, `XDG_RUNTIME_DIR` and `GIT_NO_REPLACE_OBJECTS=1`. Base: `{}` package, coverage off, nodeTest `app`, `**/*.test.mjs`, passing `a.test.mjs` and `b.test.mjs`. HEAD makes `a` fail. Ran `start`; `at` below is `status --at HEAD~1 --json`. Run wait 10000 ms, join 5000 ms unless noted. Cleanup: `stop --at` for each lease, `stop`, one worktree left. Results below reproduced on both Nodes unless qualified. Source paths relative to `rust/crates/squeal-cli/src/status_at/` unless stated.

## Blockers

### B1. Proven open: a different commit accepts a result the producer rejected

The direct R1 case is fixed. `squeal-daemon/src/registration/{checkout,mod}.rs` checks private installed marker, layout, HEAD and lock. `squeal-engine/src/assembly/mod.rs:235` selects `Watch::commit`, with no native edit subscription. After a successful named run, overwriting the private `a` with HEAD and waiting 1 s gave Rust `not comparable` (3) on join and the original `pass -> fail` (0) after retirement. TS kept the original on both. The in-flight write/read/restore of tracked `unused.txt` from `tests/status_at/live/regressions.rs` gave Rust 3 on refresh, join, former and stored read. TS accepted fail/fail. Rejecting wrong bytes is required, not a TS quirk to copy.

**Counterexample with a clean control:**

1. In the base, track `unused.txt` containing `unused`. Have `a` signal ready outside the tree, wait for a gate, read `unused.txt` with `readFileSync`, record the bytes outside the tree, wait 300 ms, and pass only if they equal `BAD`. Add a middle commit containing only a new `unrelated.txt`. HEAD replaces `a` with an unconditional failure.
2. Start `at a.test.mjs --run --wait=10000`. After ready, write `BAD` to the private tree's `unused.txt`, open the gate, wait for the test to record `BAD`, then restore `unused` before it finishes. Rust correctly returns 3, `tracked checkout inputs changed since installation`. `stop --at HEAD~1`, then join that commit: still 3.
3. Run `status --at HEAD~2 a.test.mjs --run --wait=10000 --json`. Rust returns **0, `pass -> fail`, `run.commit.files=0`**. The pass has `origin.kind=worktree`, `origin.commit` equal to the rejected middle commit. A join, a former join after `stop --at HEAD~2`, and a stored read after `stop` all repeat it. In a fresh equivalent repo with the gate open and no mutation, HEAD~2 actually runs one file and returns **unchanged, fail/fail**. TS accepted the bad pass even at HEAD~1 and reused it too. D15 preserves provenance over that behavior.

`state.rs:9-39` reads the shared key before validation. `checkout/proven.rs:100-116` checks proof only when the producer id equals the **requested** tree id. `:59-75` then persists the foreign record as proof for the new checkout. Recording key/run/time does not establish that the producer verified that run. Fix at producer completion: prevent unverified commit runs from becoming reusable, or require the producing lease's exact evidence before crediting them anywhere, including before queue deduplication. Never certify a foreign run by checking the consumer's disk. Add the three-commit test, with both a clean and a contaminated producer, through retirement.

### B5. Proven open: a capacity timeout is reported as a failed setup

The ceiling now works locally. `checkout/places.rs:68-135` checks configured or memory capacity and reserves under the clone and machine locks. The locks are released before the retry sleep. With `daemon.maxCommitDaemons=1` and `a` pass/fail/pass in three commits, run HEAD~1, then HEAD~2 with `--run --wait=650`. Both CLIs returned 3, `late:true`, 1 of 1, no second private tree. A second HEAD~2 caller with 10000 ms was still waiting at 800 ms with two worktrees total. `stop --at HEAD~1` let it finish with 0.

But the timeout's `files[0].at` was consistently different:

```text
Rust  state="not run"         reason="setup"     setup=<wait text>
TS    state="not determined"  reason=<wait text including occupied commit's 12-digit id>
```

`report.rs:48-53` treats every problem as a setup failure. No setup was reached. TS distinguishes these states in `src/core/commit-side/daemon.ts:173-193`, `side.ts:157-166` and `src/cli/status-at-side-words.ts:94`. `checkout/places.rs:77-79,124-131` also drops the occupied commit that `src/core/checkout/commit-places.ts:165-166` gives the caller to stop. Preserve the unreached state and occupying ids. Assert the complete timeout row, not just `late` and a substring.

**Proven CI failure, cause unverified:** x64 `tests/status_at/live/regressions.rs:200` failed `child.wait().unwrap().success()` in `cap_wait_releases_lock`. The test discards stdout. Retain the child's JSON and stderr on failure and check admission before releasing the slot. ARM, macOS and local release probes passed. This failure alone does not prove a lock leak.

## Should fix

- **S1 partly closed.** `queue.rs:189-220` records both admissions separately from shared execution. With a 1.4 s shared `b`, wide run then `--run --all-missing` gave `run.now.files/reached/known=1/true/1`, exit 0, in both CLIs. Both Linux CI live comparisons passed. **Proven still red on macOS:** `live_parity_and_stop` (all-missing), `join_pending_does_not_repeat` (final named join) and `wait_after_stop_uses_only_the_former_keys` (initial named run) all hit `tests/status_at/mod.rs:123`, `ts=true`, `now.kind=unserved`, 3 instead of 0. Canonicalizing `/tmp` and calling `start` did not settle readiness. Capture TS registration and daemon liveness/logs at the failing call and establish readiness before comparison. Do not mask the state. Cause unverified.
- **Proven R2 note, clean background completion:** `at a.test.mjs --run --wait=0`, wait 2 s without joining, `stop --at HEAD~1`, join, stop current, read stored, restart and repeat the named run. With no checkout edits, all three Rust reads returned 3, not comparable. Even the fresh `--run` admitted zero commit files. TS returned 0, pass -> fail throughout. Only the caller writes proof (`active.rs:198`, `checkout/proven.rs:59-75`), not the detached owner (`checkout/worker.rs:102-136`). `queue.rs:172-220` skips the existing result before checking proof. Cover this in B1's producer fix: seal clean asynchronous completions and let an explicit run recover missing proof without trusting rejected bytes.

## What fits

- **B2 closed for admission.** With dirty failing `b` and `c`, submit named `a` and then `b` via `--run --wait=0` during a 2.8 s preinstall. Both returned 3, install. `b --wait=12000` and then `a --wait=5000` each returned 0, one commit file, pass -> fail. `c --wait=0` during setup and `c --wait=1000` afterwards submitted nothing (3, no result). Exactly `ask-1`, `ask-2`, `reply-1`, `reply-2` in Rust. `checkout/mailbox.rs` publishes under the admission lock and drains in order. A waiter pins the sequence, not a new ask.
- **B3 closed.** `idle.rs:12-35` qualifies wide evidence by change and names; `active.rs:205-241` uses the commit-to-disk diff. Wide run initially omitted unchanged `b` with complete closure. Dirty `b` to fail, wait 1 s, wide join: zero omitted, `run.idle.commit=1`, `--run` remedy. Same after narrow `a` with both files changed and current results warmed. Dirty-revert `a` to base: pass/pass, no `at.changedSince` on run or join. Both CLIs agreed on these distinctions.
- **B4 closed.** Base `a` imports `dep.mjs`; HEAD deletes the dependency and import and fails `a`. Warm named `a`, stop both, `at dep.mjs`: 0, stored pass -> fail. `keyed.rs::compare` makes the second current lookup for missing references after selecting the commit readers.
- **B6 closed.** Killed only the disposable marker's identified owner (Rust `--commit-lease` plus commit; TS daemon argv with bundle and private tree, fixture cwd and environment). Both replaced the pid and returned 0, pass -> fail. `checkout/sweep.rs` and `lifecycle/stop/checkout.rs::retire_dead` recheck identity and death under lock before retirement and removal. `checkout/worker.rs:94-136` checks work, activity, shared waiter locks and pending asks again at retirement. `checkout/ttl.rs` injected-time test passed in CI: 600 s inactive, 10800 s even busy. Not a three-hour wall-clock run.
- **B7 closed for the R1 estimate.** `estimate.rs::both` uses `estimate/{pool,groups,rate}.rs` for fresh demand and project shares, group caps and workers, per-group measured rate and rounded load scaling. With `a` held open, `--run --wait=3500` and `--wait=0` returned 3 with `files=width=known=seconds=1`, basis `durations`, in both CLIs. Samples were below one per CPU, including single-CPU joins. Exact CI unit tests passed for peer/project limits, shared slots, measured floors and `10.08 / 8` giving `load=1.26`, `seconds=2`. `tests/status_at/live.rs` replays observed host inputs into TS and compares the output including `load`; both Linux pending comparisons passed. No claim of a live high-load sample or green macOS comparison.
- **S2 closed.** All 12 `CARGO_BIN_EXE_squeal-dev` references are under dual-gated modules/targets, including the shared `common/dev.rs` callers. Fresh allocator-only build, two jobs, offline, debug info off: 7 executables, no dev binary. Cargo warned about unused `squeal-status` in the manifest, not an unresolved or stale harness. No change to lockfile, store formats, keys, host wire, TS or bundles in R2.

## Next wave

Fix B1 before relying on any stored join. Preserve B2's admission barrier and non-cancelling waits. Separate unreached capacity from failed setup, then rerun the timeout and release comparisons with captured diagnostics. Resolve S1 on macOS. Require a new pinned review and exact CI. No local full suite or boat run. Process 6c inputs: release `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` vs `6bcc1dee5cc99836c6946ee85050de0ecb3d0490`, `@hooks`, `@contention`, `@scheduler`. Job, owner and results not supplied, unverified.
