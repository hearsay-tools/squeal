# Wave 11a-4: FAIL f4fb8c5eac9b99475921ec2f50bcec23723a9a13

7 proven blockers in 032-341, 2 should-fix notes, 0 nits. No shipping blocker found in 032-343. The worst failure hides a regression: a join credits the commit with a result for different bytes. Reviewed `cand/032w11a-4` from `4a5da459c4d5b109fb274acd367e508bbab93bda` under 032 D15.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD                      f4fb8c5eac9b99475921ec2f50bcec23723a9a13
git rev-parse f7bef65265:rust HEAD:rust 034b4e59d77540d8bbd81775a2ea32fbb2157152 twice
git diff --shortstat 4a5da459c4..HEAD   56 files changed, 3730 insertions(+), 439 deletions(-)
git diff --check 4a5da459c4..HEAD       no output
pnpm install --frozen-lockfile          exit 0, pnpm 12.15.0
pnpm run lint                           5521 files, 3 warnings, 2 infos, exit 0
pnpm run typecheck                      exit 0
pnpm run build                          TS and 5 plugin builds, exit 0
git status --short                      clean before and after build
pnpm run check:private 4a5da459c4       3730 added lines, 56 files, OK, local denylist empty
bash -n bench/boat-run.sh               exit 0
(cd rust && cargo fmt --check)          exit 0
squeal status --wait 60000 $(git diff --name-only 4a5da459c4..HEAD)
  exit 3, revision 7: 14 selected files current, no known failures. No verdict for
  unselected workflows, Rust, shims, docs and bench/session.mjs. Worktree 1 unknown / 2901.
squeal status --wait 60000 <review>     no closure; unsuffixed wait returned on quiet, 0 running, 0 queued, baseline test/checkout/left-under.test.ts unknown
```

`gh run list --commit $(git rev-parse HEAD)`, `gh run view <id> --json jobs` and job logs via `gh api repos/{owner}/{repo}/actions/jobs/<job>/logs`, exact SHA, attempt 1. No reruns.

- **Rust 50514903204 failed** on all three platforms. Shipping build checks, fmt and clippy passed. CLI tests: Ubuntu ARM 155867111119 213 passed / 1 failed, x64 155867110879 212/2, macOS 26 155867111251 209/4. See B7 and S1.
- **Rust parity 50514902937 passed**. Job 155867110462: 315/315 CLI contracts, bench 78/78 twice. Kit, both clone and both hook process jobs passed.
- **Private material 50514903041 passed**. **CI 50514902980 failed**: Node 22 shard 1/6 (155867111357), `test/runner-host/host-nice.test.ts:694`, second priority read expected 12, got 0 (3883 passed, 1 failed). The test starts the TS daemon with `SOURCE_LAUNCH`. No changed TS host code; attribution unverified. Coordinator notified of a possible unrelated flake. Node 24, Node 26 and Node 22 shards 2 through 6 passed.

Independent probes used the supplied debug binary built at `f7bef65265` (only board status changed after it) and `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs`. Each used its own disposable Git repo, `HOME`, `TMPDIR` and `XDG_RUNTIME_DIR`. Node on `PATH` was 26.13.0 or 22.19.0. Base: `{}` package, coverage off, nodeTest `app` including `**/*.test.mjs`, passing `a.test.mjs` and `b.test.mjs`. HEAD makes `a` fail. Below, `at` means `squeal status --at HEAD~1 --json`. Cleanup used `stop --at` for each commit, `stop` and `git worktree list` (one tree). Unless qualified, paths in B1-B7 are under `rust/crates/squeal-cli/src/status_at/`.

## Blockers

### B1. Proven: a modified checkout replaces commit evidence on join

`checkout/worker.rs:46-80`, `active.rs:61-76,162-175`, `queue.rs:70-92`. Both Nodes: `at a.test.mjs --run --wait=8000` returned `pass -> fail`. Copy HEAD's failing `a` into `run.commit.tree`, allow 1 s for observation, then `at a.test.mjs --wait=4000`. Rust exited 0 with **unchanged, fail/fail**. TS kept **pass -> fail**. A subsequent Rust `--run` detected the modification and exited 3, `not comparable`. That check only runs before re-enqueuing, not on join or when refreshing a result.

Use a commit-mode registration (023 D7.2, no watched edits). Validate checkout and input provenance before accepting completed keys, including refresh, join and former rows. Keep a proven original result or report non-comparability, never a new result for modified bytes. Test a mutation during execution too.

### B2. Proven: a second request during install disappears

`active.rs:34-45,67-73`, `checkout.rs:115-135`, `checkout/worker.rs:97-127`. Node 22, 2.8 s preinstall, dirty `b` to fail. Run `at --run --wait=0 a.test.mjs`, then `at --run --wait=0 b.test.mjs` during install. Both say setup. `at --wait=10000 b.test.mjs` returned Rust 3, `run.commit.files=0`, no result; TS 0, one commit file, `pass -> fail`. Only the creator passes its arguments to the owner. The next caller returns before enqueue and leaves no request behind.

Hand each run's changed-path snapshot, names and all-missing bit to the pinned owner before returning. Drain accepted requests once after setup, including across publication of the first receipt. A wait-only join must not submit work (023 D7.3).

### B3. Proven: joins claim an omission the original request did not establish

`active.rs:183-202`, `queue.rs:203-249`, `checkout.rs:219-240`, `render.rs:57-66,162-171`. Node 26: `at --run --wait=8000` omitted unchanged `b`. Change `b` to fail, let the daemon settle for 800 ms, then `at --wait=1000`. Rust marked `b` `notSelected:true`, `closure:complete` even though its keys differ and it now fails. The renderer says none of its inputs differs. TS reported zero omitted, `run.idle.commit=1` and a `--run` remedy. Node 22: with both files changed, a narrow run of `a` then a wide join also falsely marks `b` omitted.

Keep ask scope and change identity, not just merged file sets. Require a queued wide ask for **this** change as in `src/cli/status-at-commit-rows.ts:56-62` and report idle work per `status-at-idle.ts:51`. Separately, dirty-reverting `a` to base bytes on both Nodes produced Rust `at.changedSince:true` vs TS absent, including bare `--wait`. For this field use the actual commit-to-disk difference as in `status-at-commit-rows.ts:96-101`, not the union via HEAD in `args.rs:165-180`.

### B4. Proven: a read by deleted source drops a known current result

`keyed.rs:57-85,150-202`, `report.rs:65-80`. Node 22: make base `a` import `dep.mjs`. HEAD removes the import and file, and fails `a`. Warm `at a.test.mjs --run --wait=8000` (both exit 0), `stop --at HEAD~1`, `stop`, then `at dep.mjs` without a daemon. Rust exited 3, `no runner lists it`; TS exited 0, `pass -> fail`.

The absent path filters out `a` on the current side before the commit identifies it as a reader. After taking the union, key the listed but unkeyed current references and look up stored results without running tests (`src/cli/status-at.ts:261`, `status-at-now.ts:203`).

### B5. Proven: `daemon.maxCommitDaemons` is ignored

`checkout.rs:166-195`, 023 D7.4, `reference/repository.json:503-505`. Set the ceiling to 1 and make three commits with `a` pass, fail, pass. Run `status --at HEAD~1 a.test.mjs --run --wait=5000 --json`, then repeat for `HEAD~2` without stopping. Rust on both Nodes exited 0 twice and left **two locked checkouts**. TS on Node 22 exited 3 on the second, waiting for a place (1/1), `late:true`, no second tree.

Reuse an existing matching lease first. For a new one, atomically check the configured or memory-based limit and reserve capacity before creating a tree. Release the lock while waiting and report the limit within the shared call deadline. Test a concurrent release and a timeout.

### B6. Proven: a dead owner strands a locked tree and blocks retry

`checkout.rs:166-195,200-218`, `active.rs:35-36`, `checkout/worker.rs:110-128`. Node 26 Rust: after a successful named run, terminate only the disposable marker's daemon PID (verified `--commit-lease` and commit), then repeat `--run`. Exit 3, `commit daemon stopped`; the locked worktree remained until explicit `stop --at`. Open reuses the marker before checking liveness and has no recovery. The owner also expires after 30 s without pending/running work, ignoring requests and waiters, with no 3 h upper bound.

Sweep proven-dead owners under an identity recheck, retire just their registration, clean up and reacquire. Keep uncertain identities. Share retirement checks with `lifecycle/stop/checkout.rs:114-147`. Implement 023 D7.2's 10 min inactivity and 3 h maximum with an injectable clock and a waiter test.

### B7. Proven: pending estimates omit load and misstate duration

`estimate.rs:55-90` uses CPU count and durations alone. In `tests/status_at/live.rs:125`, `join_pending_does_not_repeat` failed on both Linux jobs. Rust `run.estimate.commit.seconds=1`, no `load`; TS `seconds=2`, `load=1.2` ARM and `1.26` x64. These are machine fields, not punctuation.

Port pool shares, group limits, measured-rate selection and load scaling from `src/cli/status-at-estimate.ts:165-243`. Pin demand and load for deterministic tests, including a factor above 1. Do not mask the missing fields in parity output.

## Should fix

- **S1. Proven CI failures, cause unverified.** x64 `tests/status_at/live.rs:85`, `live_parity_and_stop`: on `--all-missing`, `run.now` files/reached/known were Rust `0/false/0` vs TS `1/true/1` for the shared `b` key. Check `queue.rs:163-180` under controlled admission order. Separate deduplication from reporting. On macOS that test, `wait_after_stop_uses_only_the_former_keys` and `join_pending_does_not_repeat` hit `tests/status_at/mod.rs:113` on the **TS** side (`now.kind=unserved`, exit 3 expected 0). Capture startup readiness and diagnose before asserting parity. The separate `tests/lifecycle/bounds.rs:24` timeout (20 s) is not attributed to this patch. Coordinator notified, no rerun requested to clear B7.
- **S2. Plausible stale or missing test executable.** `rust/crates/squeal-daemon/Cargo.toml:65-68` now requires `dev-harness`, but `tests/pair/mod.rs:1,26-32` only requires `daemon-allocator` to launch `CARGO_BIN_EXE_squeal-dev`. `cargo tree --offline --locked --workspace -e features -i squeal-daemon` shows allocator enabled via CLI, not dev-harness. Gate process fixtures on dev-harness as well. Check a fresh allocator-only test target, not a cached harness. Not reproduced locally.

## What fits

- `squeal-cli/src/status.rs:21-45` dispatches both `--at` forms before `status_wait` and handles the private owner outside timing. Both Nodes, both binaries: clean HEAD, bad ref, `--notes` and `--all-missing` without run exited 2. Cold parent read gave two unknowns, next run 1 / all 2; checked `--full` and JSON. `--wait 0` alone exited 3. Caller porcelain and worktree list stayed unchanged; no Rust `.git/squeal` created. `keyed.rs:169-198` uses a temporary shared clone, not a linked commit tree. Dirty bare join exited 3, then `--run --all-missing --wait=6000` filled `b` and exited 0 on both Nodes.
- Rust on both Nodes: `--run --wait 0` then `stop --at HEAD~1` during a 15 s preinstall and separately a 15 s test (also joined for 100 ms). Stop exited 0, recorded child PID gone and worktree removed in each probe. On Node 26 Rust rejected a tracked postinstall rewrite (`changedBy=install`, exit 3) and auto-removed the tree. Both binaries refused a generated import (`needs gen.mjs`) and reported missing-manifest install failure, exit 3.
- `cargo metadata --locked --offline --format-version 1 --no-deps` confirms the dual gate. `cargo tree --offline --locked -e normal --prefix none --color never` for `-p squeal-cli`, `--workspace` and `--workspace --features squeal-daemon/daemon-allocator`: rustls 0.23.49, tikv-jemallocator 0.8.0, zero openssl-sys, native-tls, aws-lc-rs, tokio, reqwest or hyper. `unsafe_code = "deny"` stays. No lockfile, schema, key format, host protocol, TS source or bundle changes. `rust.yml` proved no debug `squeal-dev` for CLI and allocator builds before opt-in tests. Default workspace exclusion follows from feature resolution, not a separate local rebuild.
- `squeal-daemon/src/scratch/live.rs:158-190` checks regular file, effective owner and live mode on each no-follow lookup. Allows disappearance or the same safe detached inode; bounds different detached replacements at five 1 ms rechecks. Node 26 `start` refused symlink, hardlink and mode 0602 rollback journals, each exit 1 `unsafe clone layout`. Wrong owner checked in source, not via chown.
- Bench builds and stages shipping `squeal` and client, not `squeal-dev`. Live socket uses XDG then canonical `/tmp/squeal-<euid>`, with additional clone-local client fallback. Stats is **7/null**, not 10 (`squeal-daemon/src/socket/message.rs:79,225`). Bridge checks registrations and uses a separate same-blob, same-revision Oxlint witness; pre-stop samples exclude shutdown writes. `rust-parity.yml` separates shipping exercises and opt-in process fixtures. On each Node, `node --test --test-concurrency=1 rust/shims/{client,pi,opencode}/*.test.mjs` 93 passed, 0 skipped; `SQUEAL_BIN=<debug> pnpm exec vitest run --maxWorkers=1 test/bench/shipping.test.ts` 1/1, real start, checkpoint, hook, edit wait, Stats and stop. No performance inference.
- `research/wave-11a-4-squeal-bin-verification.md` correctly limits its **release** evidence to `0244cf6e71`, not this candidate. 315 includes 298 judged cases with nine Rust D8 exceptions and three command-path differences applicable to both binaries. The 63 imported start/hook/kit tests are not Rust subprocesses. Rust kit is engine coverage, hook processes use the internal harness. The note discloses two red subprocess probes on each Node: `test/cli/warmup.test.ts:97` expects different checkpoint text despite correct exit 1; `test/harness/work-per-call.test.ts:122` waits on the TS socket via `test/daemon/helpers.ts:278`. No evidence these are new regressions. Do not treat board row 032-343 as blanket green release CLI/harness coverage.

## Next wave

Fix provenance and lease admission before queuing, persist each ask before the caller's wait expires, then derive joins and progress from pinned receipts. Preserve the 100000 ms default, indefinite bare wait and non-cancelling short waits. Repeat the differential fixtures on both Nodes and all three CI platforms. Retain the gap deadlines. Recheck release subprocess coverage at the repaired SHA with a native readiness witness.

**Unverified:** no local full suite, heavy Rust rebuild or benchmark. Process 6c inputs for the coordinator: `squeal--v0.1.812` (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`) vs the reviewed SHA, `@hooks` (ref, wt-3, stress), `@contention` (wt-3, wt-6, stress, store-7g-wt3), `@scheduler` (ref, wt-3, load-50, size-l). No benchmark job, owner or result supplied. No boat run by this reviewer.
