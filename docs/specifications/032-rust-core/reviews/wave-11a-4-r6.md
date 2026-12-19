# Wave 11a-4 R6: FAIL af58e732a14fa9367f2c533d53287f2848a8ef45

One proven blocker, **B5** in 032-341. One residual should-fix, S1. No nits. Bounded by [R5](wave-11a-4-r5.md) and `0ff0ffd32e..af58e732a1`. The three original reproductions no longer delete an active tree, replay Unregister or report Stopping as a refusal. **The new Unavailable re-ping can still authorize deletion of a successor's active checkout.** Reproduced on both Nodes with real daemons.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD                      af58e732a14fa9367f2c533d53287f2848a8ef45
git rev-parse origin/cand/032w11a-4-r6  af58e732a14fa9367f2c533d53287f2848a8ef45
git rev-parse HEAD^                     0ff0ffd32e4834b7b760345dc9a2208f8649d612
git diff --stat 0ff0ffd32e..HEAD        5 files changed, 443 insertions(+), 65 deletions(-)
git diff --check 0ff0ffd32e..HEAD       no output
pnpm install --frozen-lockfile          Done in 1.8s using pnpm v12.15.0
pnpm run lint                           exit 0, 5521 files, 3 warnings, 2 infos
pnpm run typecheck                      exit 0
pnpm run build                          exit 0, TS and 5 plugin builds
pnpm run check:private 0ff0ffd32e       443 added lines in 5 files, ok (local denylist empty)
git status --short                      clean before and after build and targeted tests
```

In `rust/`, isolated `HOME`, `TMPDIR`, `XDG_RUNTIME_DIR`, `CARGO_PROFILE_DEV_DEBUG=0`, each Node first on `PATH`:

```text
cargo fmt --check                       exit 0
cargo test --locked --offline -j 2 -p squeal-daemon --features daemon-allocator --lib -- launch::inventory_tests
cargo test --locked --offline -j 2 -p squeal-cli --bin squeal -- lifecycle::native::retire_tests
cargo test --locked --offline -j 2 -p squeal-cli --test cli -- cap_ lifecycle:: --test-threads=2
v26.13.0  1, 10, 16 passed; 0 failed, 0 ignored; CLI 216 filtered out, 27.04s
v22.19.0  1, 10, 16 passed; 0 failed, 0 ignored; CLI 216 filtered out, 26.91s
```

Bundled `squeal checks` lists default tests, not Cargo. Registration reported dormant validation and no dependencies at revision 0. Affected results unverified under the no-live-store rule. No local full suite. Process 6c inputs per R5: `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` vs the candidate above, `@hooks`, `@contention`, `@scheduler`. No job, owner or result supplied. No boat run.

### CI

Read `gh run view <id> --attempt 1 --json headSha,headBranch,attempt,name,status,conclusion,jobs` and `gh api` job logs. No dispatch or rerun. Attempt 1 on `cand/032w11a-4-r6` at the exact SHA above:

- Rust 50534492077: Ubuntu x64 155928189913 failed, CLI 231 passed and 1 failed. Unchanged `status_at::live::join_pending_does_not_repeat`, `tests/status_at/mod.rs:46`: Rust now known/running 0/1 vs TS 1/0. No dead checkout in that comparison. Reported to coordinator, not attributed to this delta. Ubuntu ARM 155928190193 passed, CLI 232 passed.
- **macOS 26 155928190174 passed on attempt 1**, CLI 231 passed. Its log shows all five cap cases and all ten retirement unit tests `ok`, including the overlap that failed in R5.
- Rust parity 50534492309 passed all six jobs.
- Private material 50534492281 passed.
- Separate CI 50528311784 passed on `171768c73d93e1a11e399972da6f79a7f863f3d1`, not R6. `git diff --stat 171768c73d HEAD -- . ':!rust'` shows just the R4 and R5 review files. No TypeScript input changed.

## B5: a successor greeting is not proof of absence (proven, blocking)

032 D15 preserves lifecycle, side effects and uncertainty. 023 D7.2-4 permits dead-owner cleanup, not removing a tree still served by the clone. Paths below are relative to `rust/crates/squeal-cli/`.

`src/lifecycle/native.rs:111` returns `Some(true)` on a changed incarnation, before checking even the new lifecycle. On initial Stats, `:134-135,174` return this as proof of absence. `src/lifecycle/stop/checkout.rs:157-168` rechecks the dead **lease**, not the successor registration, then runs `git worktree remove --force --force`. No Unregister is necessary. The attempted set cannot prevent this deletion.

### Reproduce

Linux, supplied exact-candidate debug binary. Use [R4's cap-one fixture](wave-11a-4-r4.md) in a fresh disposable clone with only `PATH`, private `HOME`, `TMPDIR`, `XDG_RUNTIME_DIR` and `GIT_NO_REPLACE_OBJECTS=1`. Use the **same runtime** throughout. Run `start`, then `status --at=HEAD~1 --run --wait=15000 --json a.test.mjs`. Save `run.commit.tree`. As in R5 #2, create its sibling `run/native-<lease-pid>/stop`. After 320 ms verify the lease exited and Stats still shows the tree active.

```text
strace -tt -s 300 -e trace=connect,sendto,recvfrom \
  -e inject=connect:delay_enter=600ms:when=2..3 -o <trace> \
  squeal status --at=HEAD~2 --run --wait=4500 --json a.test.mjs
```

1. At waiter +588 ms take `BEGIN IMMEDIATE` on the fixture `.git/squeal/store.sqlite`. Send Shutdown (tag 8) on a separate connection to the real daemon. As in `squeal-daemon/src/socket/message.rs`, frame the tag and compact `[1,version,clone,incarnation,nowMs+4000,null]` with their 4-byte big-endian length. Use that socket's greeting. Keep the writer through +706 ms, then roll back and close.
2. Once the old socket disappears, run `squeal start <saved-tree>`. Verify with Stats that the new daemon has the target active. The waiter trace must show Ready A, Stopping A on the Stats connection, then Ready B on re-ping. Only the connect timings changed. No simulated peers or changed replies.
3. At +1600 ms the saved tree was gone. Stats still showed its **same successor registration active**, also after the waiter finished. Git listed two trees: current and HEAD~2. Both waiters exited 0, `reached=true`, `late=false`, `problem=null`, `unchanged`. `stop <saved-tree>`, `stop --at HEAD~2`, `stop` left one tree.

| Node | Deleted worktree id | Active on B with tree present | `run.usedMs` |
| --- | --- | ---: | ---: |
| 26.13.0 | `0ccbb84d26bad521` | +834 ms | 1929 |
| 22.19.0 | `e655bdc71e328ba1` | +824 ms | 1911 |

**Repair:** fail closed on a changed incarnation, or validate the successor's inventory read-only before removal. Never redirect the old operation to the successor. A bare yield before the first Unregister leaves `attempted` empty, so ensure a retry cannot unregister that replacement. Apply the same rule to the analogous post-success shortcut at `native.rs:206-207` (pre-existing, not a second finding). Pin the transition with a scripted re-ping and an active replacement. Assert tree retention, zero successor mutations and the original deadline.

## R5 replay and what fits

Both Nodes, fresh fixtures, [R5 schedules](wave-11a-4-r5.md). All times are `run.usedMs`, Node 26 then 22.

- **Missing endpoint:** with the legacy lock held and a second empty runtime, waiter +330 ms showed the original tree present, two Git trees and active Stats. Released the lock. Stop exited 0, waiter 3, unreached and late, no new tree. Initial and post-success missing or disconnected pings now consult the lifetime lock (`native.rs:92-100,164,200`). A held lock yields or times out. This is not a blanket retry of transport errors.
- **Lost reply:** read the complete tag 6 and close. Tags 7, 6, 7 through the next inventory, one Unregister total. Both same and replacement registration returned exit 3, `late=false`, `daemon registration remained active after an uncertain unregister`, tree retained. Same: 78/76 ms. Replacement: 79/76 ms. `src/status_at/checkout/places.rs:117-136` owns the set outside the loop. `sweep.rs:31` and `stop/checkout.rs:157` pass it through. `native.rs:184` inserts the worktree id before sending.
- **Busy then Stopping:** tags 7, 6 only. Stopping greeting on Stats recheck and subsequent pings, exit 3, `reached=false`, `late=true`, retirement timeout, original tree retained. An explicit scripted Unavailable reply to tag 6 followed by Ready instead produced exit 3, `late=false`, `daemon refused request: Unavailable`, 32/24 ms. No second Unregister. Initial, post-success and Busy/NotRegistered Stats share `check_stats_once`; Unregister also calls `unavailable_stopping`.
- **Timing note (proven observation, outside delta):** the 460 ms missing-runtime call took 10001/10002 ms. The 500 ms persistent Stopping call took 10001/10001 ms on the lock-probed runs. The checkout reports expiry, but `src/status_at/active.rs:120-130` still calls `now` with at least 10 s from start. The short commit budget is not an end-to-end bound. Track separately against 023 D7.3. Test elapsed time with an unreachable current side before claiming that bound.
- **R4 controls:** exact A/B delay recipes, untraced sweep-wins and initial overlap all exited 3, unreached and late, one tree left, no lock/EOF diagnostic. Every stop exited 0. Long wait reached HEAD~2, unchanged, exit 0 and one tree after cleanup. The delays do not force identical interleavings after R5. Node 26 A saw active, Busy, retiring. Both B traces sent Unregister after a single Stats.

| R4 recipe | Node 26.13.0 | Node 22.19.0 |
| --- | ---: | ---: |
| A, 635 ms | 763 | 740 |
| B, 635 ms | 800 | 795 |
| Untraced, 460 ms | 521 | 518 |
| Initial overlap, 650 ms, writer 539 to 690 ms | 704 | 711 |
| Long, 15000 ms, writer 780 to 875 ms | 1482 | 1484 |

## S1: correct lock, sampling still starts before the yield (proven, should-fix)

`tests/status_at/live/regressions.rs:306-327,400-420` now uses zero-timeout SQLite `PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE`, matching `src/lifecycle/store.rs:30-33`. The overlap accepts a reached result without a commit problem or checks exit 3, late and one tree on expiry. The new missing-runtime case keeps the original registration occupied and requires expiry and tree retention.

Neither `lock_free` flag requires a sample **after** retirement starts. The new loop can set it immediately after spawn, before the child first acquires the guard. That success sticks even if every later probe fails. Synchronize on the Stopping re-ping instead. In the scripted Busy control on both Nodes, an independent zero-timeout SQLite exclusive transaction failed with `database is locked` while withholding that greeting and succeeded 12 ms after delivering it, before the next ping. Pin that ordering rather than a fixed start window.

## Next review

No new unsafe code, dependencies, SQLite schema, stored format, key or wire changes. No other R5 disposition changes. Keep the per-call mutation fence, drop the admission guard before the 50 ms retry and keep standalone stop separate. Follow process step 6's repair budget before another repair. Require independent re-review and exact-SHA CI on any replacement.
