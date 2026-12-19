# Wave 11a-4 R7: PASS 225a97c4c9aa371cc579d39db1797d0dc4bf5210

**Zero blockers.** [R6 B5](wave-11a-4-r6.md) is closed. Both live replays retained the tree and the successor's registration, with zero Unregister requests. One carried should-fix (R6 S1), one new non-blocking diagnostic note, no nits. Scope: 032-341, `75d697fa9c..225a97c4c9` only.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD                      225a97c4c9aa371cc579d39db1797d0dc4bf5210
git rev-parse origin/cand/032w11a-4-r7  225a97c4c9aa371cc579d39db1797d0dc4bf5210
git rev-parse HEAD^                     75d697fa9cba9cc639c8e0b65c1b784edfd114cf
git diff --shortstat 75d697fa9c..HEAD   1 file changed, 175 insertions(+), 13 deletions(-)
git diff --check 75d697fa9c..HEAD       no output
pnpm install --frozen-lockfile          Done in 2.5s using pnpm v12.15.0
pnpm run lint                           exit 0, 5521 files, 3 warnings, 2 infos
pnpm run typecheck                      exit 0
pnpm run build                          exit 0, TypeScript and five plugin builds
pnpm run check:private 75d697fa9c       175 added lines in 1 file, ok (local denylist empty)
git status --short                      clean before and after build and targeted tests
```

Linux, private `HOME`, `TMPDIR` and `XDG_RUNTIME_DIR`. In `rust/`, `CARGO_PROFILE_DEV_DEBUG=0`, each Node first on `PATH`:

```text
cargo fmt --check                       exit 0
cargo test --locked --offline -j 2 -p squeal-cli --bin squeal -- lifecycle::native::retire_tests
cargo test --locked --offline -j 2 -p squeal-cli --test cli -- cap_ lifecycle:: --test-threads=2
v26.13.0  11 and 16 passed; 0 failed, 0 ignored; 41 and 216 filtered out; CLI 27.65s
v22.19.0  11 and 16 passed; 0 failed, 0 ignored; 41 and 216 filtered out; CLI 27.12s
```

Bundled `squeal checks` with the repository config in a disposable Git repository listed default tests, not Cargo. Registration reported dormant validation at revision 0. Affected results unverified under the no-live-store rule. No local full suite. Process 6c inputs per R6: `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` vs this candidate, `@hooks`, `@contention`, `@scheduler`. No job, owner or result supplied. No boat run.

### CI

Read `gh run view <id> --json headSha,headBranch,attempt,name,status,conclusion,jobs` and `gh api` job logs. Exact SHA above on `cand/032w11a-4-r7`. No reviewer dispatch or rerun.

- Rust 50536480114, attempt 1: **all 11 retirement tests and all five cap cases passed on all three platforms**. Ubuntu ARM 155934430616 passed (232 CLI). Ubuntu x64 155934430333 passed 231/232. macOS 26 155934430647 passed 229/231.
- Rust attempt 2: macOS 26 155937195716 passed (231/231), ARM remained green. Ubuntu x64 155937195877 failed `simultaneous_zero_wait_runs_serialize_admission` (231/232). This join had both commit results but one unknown comparison. No retirement or cap test failed.
- Rust attempt 3: ARM and macOS green. Ubuntu x64 155940887475 failed only `status_at::live::join_pending_does_not_repeat` (231/232 CLI, `tests/status_at/mod.rs:46`). As in R6, current-side known/running was 0/1 in Rust versus 1/0 in TypeScript. No dead checkout. All retirement and cap cases passed again. Reported to coordinator. **Attempt 4 (x64) pending at review time.** This review is not a green CI result.
- Rust parity 50536480106 passed all six jobs on attempt 1.
- Private material 50536480107 passed on attempt 1.
- Separate CI 50528311784 passed on attempt 1 at `171768c73d93e1a11e399972da6f79a7f863f3d1`, not R7. `git diff --stat 171768c73d HEAD -- . ':!rust'` lists only the R4, R5 and R6 reviews. No TypeScript inputs changed.

Reported the three attempt 1 failures to the coordinator. None exercises retirement of a dead lease. Ubuntu x64 `accepts_both_zero_wait_asks_while_installing` saw `Unavailable` on the current side during install (`tests/status_at/live/regressions.rs:77`). macOS `simultaneous_zero_wait_runs_serialize_admission` saw `Unavailable` on a join, exit 3 instead of 0 (`tests/status_at/mod.rs:194`). On macOS, `shortest_other_direct_importer_beats_path_order` picked `a.test.cjs` over `x.test.cjs` (`tests/code_gate/repairs.rs:67`). All three passed on both local Nodes with the CLI command above, replacing the filters with the exact test names (`--exact`, x64 case alone and macOS cases together). Local results do not replace CI.

## B5 closed: a new incarnation no longer authorizes removal

032 D15, 023 D7.2-4. CLI paths relative to `rust/crates/squeal-cli/`. The delta changes only `src/lifecycle/native.rs`. No new unsafe code, dependencies, SQLite schema, stored format, key or wire changes.

- Both the Unavailable re-ping (`:153-155`) and the post-Unregister success re-ping (`:253-254`) call `verify_successor_readonly` on a changed incarnation. It records the worktree id **before** testing readiness (`:112-116`). It sends only Stats, with the original deadline. `rust/crates/squeal-daemon/src/socket/client.rs:83-92` checks the peer again before sending. `launch::registration_state` validates the server and inventory. Only `Absent` succeeds from inventory. `Active` errors, `Retiring` and non-Ready yield. Disconnect handling still requires a free lifetime lock to prove exit (`:92-100,126,137`).
- `src/status_at/checkout/places.rs:117-136` keeps the set across retries and drops the guard before sleeping up to 50 ms. On Starting then Ready/Active the duplicate insert at `native.rs:231` stops the call before Unregister. Neither a yield nor an error reaches `remove_locked` in `src/lifecycle/stop/checkout.rs:157-160`.
- The new scripted test (`native.rs:977-1087`) covers active B after Unavailable, active B after successful Unregister on A, Starting B then active B, and absent on B. Total Unregister calls respectively: 0, 1, 0, 0. The single call precedes the change of owner.

### Live replay

Used the supplied exact-candidate debug binary and [R6's real-daemon schedule](wave-11a-4-r6.md#reproduce) in two disposable cap-one repositories. In each, stopped just the HEAD~1 lease, checked it was dead and A still had its active registration after 320 ms, then ran:

```text
strace -tt -s 300 -e trace=connect,sendto,recvfrom \
  -e inject=connect:delay_enter=600ms:when=2..3 -o <trace> \
  squeal status --at=HEAD~2 --run --wait=4500 --json a.test.mjs
```

Held `BEGIN IMMEDIATE` from +588 to +706 ms, sent Shutdown to A and ran `squeal start <saved-tree>` once its socket disappeared. Both waiter traces show Ready A, Stopping A, Ready B, then Stats on B (tag 7). No tag 6 anywhere in either waiter trace. Independent Stats at +1600 ms and after exit showed the same active registration on B as before the re-ping. The directory remained. Git listed the current tree and HEAD~1, not HEAD~2. Explicit cleanup left one tree.

| Node | Saved worktree id | B active | `run.usedMs` | Exit |
| --- | --- | ---: | ---: | ---: |
| 26.13.0 | `5c9c2a4a9b03b351` | +850 ms | 1641 | 3 |
| 22.19.0 | `194ffd1110f93984` | +836 ms | 1597 | 3 |

Both reported `run.commit.reached=false`, `late=false`, `problem="successor daemon holds an active registration for this checkout"`. R6 instead reported success and removed the active tree.

## Notes and next wave

- **Diagnostic (proven, non-blocking).** `native.rs:1067-1068` asserts both `uncertain unregister` and zero Unregister calls on Starting then Ready/Active. The retry fence is correct, but membership alone no longer proves a send. `src/status_at/active.rs:150-154` surfaces this as the commit problem. Distinguish a read-only fence from an uncertain send in the diagnostic and test, retaining the zero-call assertion. This does not reopen B5.
- **R6 S1 (proven, carried should-fix).** `tests/status_at/live/regressions.rs:306-327,400-420` can still count a free lock before the first acquisition. Sample after a synchronized yield. Keep the per-call fence and deadline across sweeps. No other R6 disposition changes.
