# Wave 11a-4 R3: FAIL 44251540d749bac3311e57b6737c328b2f31910b

One proven blocker in 032-341: B5's **waiter exits during a successful stop**. The timeout row itself is fixed. B1, the R2 background note and S1 are closed. No remaining should-fix items or nits. Bounded by [R2](wave-11a-4-r2.md) and `2662f5fea8..44251540d7` on `cand/032w11a-4-r3`, under 032 D15. No change reopening B2–B4, B6–B7, S2 or 032-343.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD                      44251540d749bac3311e57b6737c328b2f31910b
git rev-parse origin/cand/032w11a-4-r3  44251540d749bac3311e57b6737c328b2f31910b
git diff --shortstat 2662f5fea8..HEAD   14 files changed, 554 insertions(+), 94 deletions(-)
git diff --check 2662f5fea8..HEAD       no output
pnpm install --frozen-lockfile          pnpm 12.15.0, reused 325, downloaded 0
pnpm run lint                           exit 0, 5521 files, 3 warnings, 2 infos
pnpm run typecheck                      exit 0
pnpm run build                          exit 0, TS and 5 plugin builds
git status --short                      clean before and after build
pnpm run check:private 2662f5fea8       554 added lines in 13 files, OK, local denylist empty
(cd rust && ~/.cargo/bin/cargo fmt --check)  exit 0
squeal status --wait 60000 $(git diff --name-only 2662f5fea8..HEAD)
  revision 7, exit 3: no test closure holds the 14 Rust paths. Unscoped wait returned
  on quiet: 0 known failures, 1 unknown of 2901 (baseline test/checkout/left-under.test.ts).
squeal status --wait 60000 <review>     no closure, 0 known failures, same baseline unknown
```

### CI

Read `gh run list --commit $(git rev-parse HEAD)` and `gh api repos/{owner}/{repo}/actions/` endpoints `runs/<id>`, `runs/<id>/jobs`, `runs/<id>/attempts/<n>` and `jobs/<id>/logs`. No dispatch or rerun. Exact candidate branch and SHA, attempt 1:

- **Rust 50526243853 failed.** Ubuntu x64 155902425320: CLI 228 passed, 1 failed, B5 below. Ubuntu ARM 155902425143: success, CLI 229 passed. macOS 26 155902425396: success, CLI 228 passed. Both green jobs include `cap_wait_releases_lock`. All three passed `cap_timeout_no_second_tree` and all three provenance cases.
- **Rust parity 50526243799 passed**, all six jobs. CLI parity and engine 155902425153: 315/315 CLI, 78/78 bench on both Nodes. Kit 155902425222, both native hook and both clone jobs passed.
- **Private material 50526243804 passed**, job 155902424789.

**CI 50514902980** is on `cand/032w11a-4` at `f4fb8c5eac9b99475921ec2f50bcec23723a9a13`, not R3. `git diff --stat f4fb8c5eac..HEAD -- ':!rust'` lists only the R1 and R2 reviews, ignored by `ci.proof`; the non-Rust product and test trees are identical. Attempt 1 failed Node 22 shard 1, `test/runner-host/host-nice.test.ts:694`, job 155867111357. Attempt 2 unverified: the run shows queued with `run_attempt=1`, no latest jobs, and `attempts/2` returns 404. Coordinator notified.

### Probe setup

Linux, supplied debug `squeal` from the clean candidate Rust tree and `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs`. Each case used a fresh Git repo and blank environment except the selected Node bin first on `PATH`, isolated `HOME`, `TMPDIR`, `XDG_RUNTIME_DIR` and `GIT_NO_REPLACE_OBJECTS=1`. Verified `node -v` as `v26.13.0` and `v22.19.0`. Empty package, coverage off, nodeTest `app`, `**/*.test.mjs`, passing `b.test.mjs`. Ran `start`. Below, `at N` means `status --at HEAD~N a.test.mjs --json`, run adds `--run --wait=10000`, join adds `--wait=5000`, stored adds neither. `stop --at` for leases, `stop` for current, one worktree left. Results below held on both Nodes. Rust paths relative to `rust/crates/`.

## Blocker: B5 release race (proven)

`tests/status_at/live/regressions.rs:216` in `squeal-cli` now captures the child. In x64 CI, `cap_wait_releases_lock` reported `waiting=true`, stop succeeded, then the waiter exited **3**. `waitMs=15000`, `usedMs=910`, `run.commit={reached:false,tree:null,late:false,problem:"invalid data",...}`, `files[0].at={state:"not determined",reason:"invalid data"}`, `now` pass. This is not a slow timeout or evidence that the slot stayed locked.

Reproduction: three commits with `a` pass/fail/pass and `daemon.maxCommitDaemons=1` at HEAD. Run `at 1` to occupy the place. Start `at 2 --run --wait=15000` directly, no preceding timeout. At 780 ms the child was waiting with two worktrees. To widen the retirement window, take `BEGIN IMMEDIATE` on the **fixture** `.git/squeal/store.sqlite`, launch `stop --at HEAD~1`, then roll back after 95 ms. Trace the waiter only (`strace -tt -s 4096 -e trace=read,recvfrom,connect,sendto`). This is timing-dependent. CI needed no added contention.

| Node | Stop | Waiter | First Stats: old checkout id and phase | Next Stats |
| --- | --- | --- | --- | --- |
| 26.13.0 | 0, removed | 3, 976 ms, `invalid data` | `fe351ff12a5853c7` retiring | current only |
| 22.19.0 | 0, removed | 3, 971 ms, `invalid data` | `082c8837f7801f96` retiring | current only |

Both ids match the first 16 hex digits of the private tree path hash. Both waiters reported `reached=false`, `late=false`, no tree. `squeal-cli/src/lifecycle/stop/checkout.rs:88-104` requests lease exit before registration retirement finishes. On retry `status_at/checkout/places.rs:117-127` sweeps under the clone lock. `checkout/sweep.rs:16-25` sees a dead lease. `retire_dead` (`lifecycle/stop/checkout.rs:135-145`) calls `native::stop` again. Its target inventory (`lifecycle/native.rs:164`) goes through `squeal-daemon/src/launch/mod.rs:156-158`, which rejects a matching non-active registration as `InvalidData`. The error escapes admission even though retirement is proceeding normally.

**Fix:** distinguish the verified old registration already retiring from malformed inventory. Let the place waiter release the lock and recheck within its original budget. Do not retry arbitrary invalid data, send a second unregister, remove a replacement or extend the timeout. Pin this overlap in a regression: hold retirement open until the waiter observes it, finish stop, require exit 0 and `reached=true`. Keep the separate timeout assertion.

## What fits

### B1 and R2 completion closed (`9abb98b6d8`)

Repeated R2's three commits: gated `a` reads tracked `unused.txt`, records the value outside the tree, waits 300 ms and passes only for `BAD`. The middle commit adds only `unrelated.txt`. HEAD replaces `a` with an unconditional failure.

- Clean control with gate open: `at 2` run read `unused`, `run.commit.files=1`, exit 0, unchanged fail/fail. Same on join, former join after `stop --at HEAD~2`, and stored read after `stop`.
- During `at 1` run, after ready, wrote `BAD` in the private tree, opened the gate, waited for the external record, then restored `unused`. Exit 3, `not comparable`, `tracked checkout inputs changed since installation`. After `stop --at HEAD~1`, join returned 3, unverified key. Stored reads of both refs returned 3, no result. A read-only query of `results` still showed the rejected pass.
- `at 2` run now ran **one** file. External reads were `BAD`, then `unused`. The new failure replaced the rejected pass at the **same key** under a different owner. Run, join, former join and stored read all returned 0, unchanged fail/fail, origin commit the base, never the middle. Node 26: middle `81e4ecf02d48`, base `638e704ab2d6`, key prefix `41a760875ad5`. Node 22: `7bb6c4535759`, `9cb0839e4e34`, `210646a2f988`. In a separate clean middle-first run the base correctly reused the verified failure with zero files, retaining the middle origin through retirement. D15 requires rejecting the contaminated pass even where R2 observed TS reuse it.
- **Clean background**, `a` pass then fail, both CLIs: `at 1 --run --wait=0` returned 3. Waited 2 s without joining, observed both producers in SQLite, then `stop --at HEAD~1`. Join, stored read after `stop`, and fresh run after `start` each returned 0, `pass -> fail`. In Rust, changing only `startedAt` to 1 in the retired fixture proof made stored and former reads return 3. Explicit run executed one file, returned 0 and wrote a different run id at the same key.

`status_at/checkout/worker.rs:100-130` takes the pre-admission cut and checks completions through the first idle observation and on stop. `checkout/proven.rs:196-288` seals completed producer runs at the projected key after input, blob, installed stamp and owner checks, before advancing the watermark. `verify` can save a consumer key, not certify a foreign run. `state.rs:11-35` rejects mixed owners/runs and calls `Proofs::accepts` on live, former and stored paths. For private producers this checks the originating registration and exact owner/run/key/start evidence, not the consumer's checkout. `queue.rs:181-227` uses `Explicit::Force` for an unverified settled key, not for pending or shared work. No schema, key format or wire change.

### B5 timeout closed (`4efa7e8b10`)

Both CLIs, cap fixture above: `at 2 --run --wait=650` returned 3, `late=true`, `reached=false`, still two worktrees. Full `files[0].at` was exactly `{state:"not determined",reason:<text>}` without `setup`; `run.commit.problem` held the same text:

```text
the call's wait ended before a commit worktree was free (waiting for a place: 1 of 1 commit worktrees live (<id>))
```

The id was exactly the occupying commit's first 12 digits: Rust/TS `d91ca56ebc14`/`5b5a0b687ec7` on 26 and `7548ba241b23`/`bffda52ba7c0` on 22. `checkout/places.rs` now retains ids by folder and `report.rs:48-55` separates unreached from setup failure. Matches `src/core/commit-side/{daemon.ts:173-193,side.ts:157-166}`, `src/cli/status-at-side-words.ts:94` and `src/core/checkout/commit-places.ts:165-166`. In these ordinary runs the second 15 s waiter was still waiting at 800 ms and reached the checkout with exit 0 after stop. That does not rule out the overlap above.

### S1 closed (`44251540d7`)

`squeal-cli/tests/status_at/mod.rs:13-47` runs Rust first, unconditionally. Only Darwin probes `import.meta.resolve('@parcel/watcher')` from the bundle directory. Only the missing-module branch signals skip of the live TS leg. Other probe errors fail. With TS enabled, start must reach `alive` with files listed within 15 s, and the comparison still asserts equality. `src/core/watcher/backend.ts` uses Parcel on Darwin. The empty fixture cannot provide it, and `.github/workflows/rust.yml` installs no pnpm dependencies. `tests/lifecycle/bounds.rs:24` changes only the test's elapsed ceiling from 20 to 45 s. Busy exit, stderr, no socket and hold rollback checks remain. No production timeout changed. The macOS log shows `live_parity_and_stop`, `join_pending_does_not_repeat`, `wait_after_stop_uses_only_the_former_keys` and `holds_are_transactional_and_busy_never_launches` all passed. This proves the Rust assertions ran, not that Darwin executed the optional TS leg.

## Next wave

Repair only the B5 overlap under the process step 6 repair budget. Preserve producer verification and the new timeout shape. Require a pinned re-review and exact CI. No local full suite or boat run. Process 6c inputs: release `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` vs `44251540d749bac3311e57b6737c328b2f31910b`, `@hooks`, `@contention`, `@scheduler`. Job, owner and results not supplied, unverified.
