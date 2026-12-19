# Wave 11a-4 R5: FAIL a5c0551943a32c363a3b4406f19db65afc457eab

One proven blocker, **B5** in 032-341, with three remaining paths. One should-fix, no nits. Bounded by [R4](wave-11a-4-r4.md) and the one commit `2f9c944a67..a5c0551943`. The original overlap timeouts now report `late=true`. The sweep can still delete a checkout with an active registration, replay an uncertain unregister, or misreport a stopping daemon. The new overlap test also failed on macOS.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD                      a5c0551943a32c363a3b4406f19db65afc457eab
git rev-parse origin/cand/032w11a-4-r5  a5c0551943a32c363a3b4406f19db65afc457eab
git diff --shortstat 2f9c944a67..HEAD   5 files changed, 558 insertions(+), 52 deletions(-)
git diff --check 2f9c944a67..HEAD       no output
pnpm install --frozen-lockfile          Done in 2s using pnpm v12.15.0
pnpm run lint                           exit 0, 5521 files, 3 warnings, 2 infos
pnpm run typecheck                      exit 0
pnpm run build                          exit 0, TS and 5 plugin builds
git status --short                      clean before and after build and targeted tests
pnpm run check:private 2f9c944a67       558 added lines in 5 files, ok (local denylist empty)
```

In `rust/`, isolated `HOME`, `TMPDIR`, `XDG_RUNTIME_DIR`, `CARGO_PROFILE_DEV_DEBUG=0`, each Node first on `PATH`:

```text
cargo fmt --check
cargo test --locked --offline -j 2 -p squeal-daemon --features daemon-allocator --lib -- launch::inventory_tests
cargo test --locked --offline -j 2 -p squeal-cli --bin squeal -- lifecycle::native::retire_tests
cargo test --locked --offline -j 2 -p squeal-cli --test cli -- cap_ lifecycle:: --test-threads=2
v26.13.0  fmt 0; 1, 7, 15 passed; 0 failed, 0 ignored; CLI 216 filtered out, 24.65s
v22.19.0  fmt 0; 1, 7, 15 passed; 0 failed, 0 ignored; CLI 216 filtered out, 24.34s
```

Bundled `squeal checks` lists default tests, not Cargo. The revision 7 registration reported 0 known failures, 2900 of 2901 files current and a restarting daemon. Affected results unverified, no live-store query under the isolation rule. No local full suite. Process 6c inputs per R4: `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` vs the candidate above, `@hooks`, `@contention`, `@scheduler`. No job, owner or result supplied. No boat run.

### CI

Read `gh run view <id> --json headSha,headBranch,attempt,name,status,conclusion,jobs` and Rust logs via `gh api`. No dispatch or rerun. Attempt 1, `cand/032w11a-4-r5` and exact SHA above:

- **Rust 50531817851 failed.** Ubuntu x64 155919817035 and ARM 155919816465 succeeded, CLI 231 passed including all four cap tests on each. macOS 26 155919816190: CLI 229 passed, 1 failed, S1 below. All seven retirement unit tests passed there.
- Rust parity 50531817932 succeeded, all six jobs. Private material 50531818177 succeeded.
- CI 50528311784 succeeded on `171768c73d93e1a11e399972da6f79a7f863f3d1`, attempt 1, not R5. `git diff --stat 171768c73d HEAD -- . ':!rust'` shows just the R4 review file. No change to TypeScript inputs.

## B5: uncertainty during dead-owner retirement (proven, blocking)

032 D15 preserves lifecycle, side effects and uncertainty. 023 D7.2-4 requires cleanup of dead owners and one wait for a place. R4 requires a yield on retirement, not a second mutation or permission to delete on uncertain evidence. Paths below are relative to `rust/crates/`.

Use R4's isolated Linux fixture and supplied candidate debug binary. Empty package, nodeTest `app`, coverage off, passing `b.test.mjs`, `a.test.mjs` pass/fail/pass, `daemon.maxCommitDaemons=1` at HEAD. `start`, then `status --at=HEAD~1 --run --wait=15000 --json a.test.mjs`. Each probe starts fresh. The waiter is `status --at=HEAD~2 --run --wait=<ms> --json a.test.mjs`.

### 1. A missing endpoint is not a retired checkout

**Real daemon, Node 26.13.0.** Take `BEGIN EXCLUSIVE` on the fixture `.git/squeal/locks/<old-id>.sqlite`, then start `stop --at HEAD~1`. This lets stop request lease exit but holds it before native retirement. After 280 ms start the 460 ms waiter with the same home and clone but another empty private `XDG_RUNTIME_DIR`. At waiter +330 ms, the old tree no longer existed. Git listed two trees and the original socket's Stats still reported **both** `e2d2235e44a36491` and the deleted `821720112b603423` active. Release the legacy lock. Stop exited 0. Waiter exited 3 with `reached=true`, `late=false`, a HEAD~2 tree and `setup=install`.

`squeal-cli/src/lifecycle/native.rs:118-124` returns `Ok(true)` for a missing/refused socket without consulting the lifetime lock. The socket directory depends on the caller's runtime (`squeal-daemon/src/scratch/socket.rs:26-31`), the clone lifetime lock does not. `lifecycle/stop/checkout.rs:153-163` rechecks the lease, not registration absence, then removes the tree. R4's `native::stop` checked the lifetime lock after a missing ping. Do not remove on this evidence while the lock is held. Yield, then check again outside the guard with the original budget.

### 2. A lost unregister reply is replayed across sweeps

**Scripted socket, Node 26.13.0.** Keep the fixture daemon holding its lifetime lock. Create the lease's `run/native-<pid>/stop` directory, allow 320 ms for exit, then run the 500 ms waiter against a private test socket in a second runtime. Use the fixture clone id, protocol 1, version `0.1.812`, one fixed valid server token and registration. Greet Ready. Answer Stats with that active target. Read the entire Unregister and close without a reply. Answer the next Stats identically. Observed request tags **7, 6, 7, 6**, the second Unregister 53.96 ms after the first, same incarnation, tree and registration. Refuse the second with Conflict to end the probe. This proves two sends, not two completed removals.

`squeal-cli/src/lifecycle/native.rs:187` returns `Ok(false)` on EOF while held. `status_at/checkout/places.rs:125-136` drops the guard and retries without memory of the uncertain send. Active Stats leads straight back to `native.rs:138`. The disconnect unit test ends after one step. This violates `squeal-daemon/src/socket/NOTES.md:53-54`. Carry an observation-only state for that target across admission iterations after an uncertain mutation, or surface the non-expiry error without retrying. Test two iterations and count sends. Never switch the mutation to a replacement registration.

### 3. Stopping between ping and a call becomes a hard refusal

Same scripted setup. Greet Ready, return active Stats, refuse Unregister with Busy, then greet **Stopping** with the same incarnation on the recheck and thereafter. Exit 3, `reached=false`, `late=false`, `problem=daemon refused request: Unavailable`. The wire saw tags 7, 6 only. `squeal-daemon/src/socket/client.rs:83-93` opens a fresh connection per call and maps a non-ready greeting to `Unavailable` before sending. `squeal-cli/src/lifecycle/native.rs:99,183` makes that terminal. The explicit ping checks at `:127,161` cannot see this transition. The same recheck serves NotRegistered.

Distinguish a verified stopping owner from an ordinary refusal, for example by re-probing on Unavailable. Yield on stopping, surface real refusals, never resend the mutation. Pin the transition at the socket boundary, including the recheck. Keep the original deadline and `TimedOut` type through `status_at/active.rs:150-155`.

## S1: the new lock assertion does not test the admission lock (proven, should-fix)

`squeal-cli/tests/status_at/live/regressions.rs:296-330` samples `File::try_lock()` at any point in a fixed 180 ms window. `src/lifecycle/store.rs:30-33` uses SQLite `BEGIN EXCLUSIVE`. On Linux, with one connection holding that transaction on an isolated `checkouts.lock`, a second connection with zero timeout reported `database is locked` while a separate Rust process reported `try_lock: Ok(())` on the same file. Even a correct lock probe can succeed before retirement starts.

macOS failed the **reached** assertion at `:330`: `waitMs=500`, `usedMs=910`, `reached=true`, `late=false`, `problem=null`, HEAD~2 tree, `setup=install`. That failure is real. The log does not establish when the place became free relative to the child's deadline. Synchronize on the actual retirement observation, probe with an independent zero-timeout SQLite transaction during the yielded interval and keep the place occupied through expiry. Retain the short and long JSON assertions. Do not treat this as an unrelated CI flake.

## What fits and next review

Replayed [R4's exact delays](wave-11a-4-r4.md) on both Nodes. Times below are `run.usedMs`. Each stop exited 0. Each short waiter exited 3, `late=true`, `reached=false`, no lock/EOF diagnostic, one tree left. Long waits reached HEAD~2 unchanged, exit 0, one tree after cleanup.

| R4 recipe | Node 26.13.0 | Node 22.19.0 |
| --- | ---: | ---: |
| A, 635 ms | 762 | 750 |
| B, 635 ms | 801 | 789 |
| Untraced sweep wins, 460 ms | 519 | 522 |
| Long, 15000 ms, writer held 780 to 875 ms | 1568 | 1575 |

R5 removed a Stats call, so the same send numbers no longer force the same transitions. A on Node 26 saw Busy then retiring and unlocked in 2.11 ms. B on both saw active then Unregister, not two active reads. With the locally built candidate, moving the writer start to 500 ms and the stop's second-send delay to 99 ms forced active, Busy, retiring on both. Retiring Stats to whole-file `F_UNLCK` took 2.54/2.04 ms respectively. With stop and writer at 452 ms, rollback at 690 ms and `--wait=650`, initial retiring Stats to unlock took 2.13/2.12 ms. These are not measurements of the untraced case. In the extended 452 ms case on Node 22 and a longer writer hold (735 to 968 ms, 15 s wait) on both Nodes, standalone stop exited 1 `Unavailable`. Both long waiters still reached HEAD~2. Attribution of those extended-case refusals is unverified.

- Valid retiring Stats, including after Busy/NotRegistered and after successful unregister, and explicit stopping pings yield. `sweep.rs:23-28` returns immediately and `places.rs:125-136` releases the guard before the 50 ms retry. No retirement polling sleep remains in the helper. This is not a guarantee of zero time under lock: one RPC can wait for its reply, and existing `scratch/live.rs:101,130,180` can sleep 1 ms on detached sidecar rechecks. Timed-out transport errors become typed timeouts, not clone-lock diagnostics.
- R4 inventory note closed for the sweep. `squeal-daemon/src/launch/mod.rs:139-183` checks server, all rows, phases, ids and uniqueness even after a retiring match. The strict wrapper still rejects a retiring target. No new unsafe code, dependencies, SQLite schema, stored format, key or wire changes.
- Keep standalone stop confirmation separate. Recheck B5 across admission iterations, not just individual helper calls. Follow process step 6's repair budget before another repair. Require independent re-review and exact-SHA CI. No other R4 disposition changes.
