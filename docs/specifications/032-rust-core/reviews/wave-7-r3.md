# Wave 7 independent third review

FAIL 1512ba98f2c21e9cea7cdcc6cf5cffad496c320a

One proven Rust gate blocker, two failing tests. Two carried nonblocking follow-ups, no new nits. Both [R2](wave-7-r2.md) blockers are addressed at the named sites. Other private lifetime handoffs failed in the same ordinary daemon library gate. Do not land this head.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1` throughout. Linux x64. C, D and H below are `rust/crates/squeal-{cli,daemon,hooks}` respectively.

- `git rev-parse HEAD origin/cand/032w7-r3`: verdict SHA twice. `git merge-base HEAD df328ef86c`: `df328ef86c0d93486f3508ce8ffd2a48f11e7074`. `git rev-list --count df328ef86c..HEAD`: 679. `git diff --shortstat df328ef86c..HEAD`: 773 files, +136606/-699. `git status --short` and `git diff --check df328ef86c..HEAD`: empty.
- `git merge-base HEAD e917a0348c`: `e917a0348c92486f7dd4f7a40ed84b4d5d9d839a`. `git diff --stat e917a0348c..HEAD`: 20 files, +372/-44. Four board/spec files, two D notes and 14 D test or test-only module files. No runtime, workflow, dependency, shim, oracle, frozen format, gap or public change in this repair. No `src/` or `plugins/` delta from main. The wave expands Rust parity; ordinary Rust still runs in parallel on all three platforms.
- `gh run list --commit $(git rev-parse HEAD)` and `gh run view <id> --json headSha,name,status,conclusion,attempt,jobs` on `hearsay-tools/squeal`: all four runs at the verdict SHA, attempt 1. No retries. `gh api repos/hearsay-tools/squeal/actions/jobs/<job>/logs` for the Rust matrix. **Rust 49184826368 failed**. All three passed fmt and Clippy. `cargo test --locked --features squeal-daemon/daemon-allocator` reached 464 D lib tests per runner. Ubuntu 24.04 x64 (151305912988) and macOS 26 (151305912655) each reported `338 passed; 1 failed; 125 ignored`, exit 101. Ubuntu ARM (151305913028) reported `339 passed; 0 failed; 125 ignored` and finished green.
- **Private material 49184826289 passed.** **CI 49184891853 passed** including all six Node 22 shards, Node 24, Node 26 and CI result. Earlier-run proof, bundle bump, nightly, export and publish were skipped.
- **Rust parity 49184826317 passed.** Job 151305913057 logs show 78/78 native process cases per Node order, including all four `endings::slow` cases. The clone daemon step passed the ignored Before and history-news siblings and ten ignored `recorded_stop` cases per order. Its serial `--ignored` selection does not run either ordinary failure below.
- `~/.codex/plugins/data/squeal-hearsay/bin/squeal checks`: 0 files here. `status --wait 60000 $(git diff --name-only e917a0348c HEAD -- rust)` twice: exit 3 after 60.0 s each, revision 0 unlisted, remote dormant. Unknown affected verdict. Dependencies installed in scratch only. These Rust targets need Cargo, not Vitest. After drafting, `status --wait 60000` returned on quiet at revision 1 in 0.8 s: the documentation edit affected no test file; the remote was still dormant.
- `git clone --shared --no-checkout . "$TMPDIR/candidate"`, `git checkout --detach 1512ba98f2c21e9cea7cdcc6cf5cffad496c320a` there. Under `squeal hold --` in this disposable clone: `pnpm install --frozen-lockfile` (Node 26.13.0, pnpm 12.15.0, 325 reused), `pnpm run lint` (5483 files, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0. `git rev-parse HEAD` unchanged and `git status --short` empty after build and tests. Only initialized synthetic stores.

Focused commands in the clone's `rust/` with the pinned toolchain:

```sh
export CARGO_PROFILE_DEV_DEBUG=0
c=~/.cargo/bin/cargo
"$c" fmt --check
"$c" build --locked -j 2 -p squeal-cli --bin squeal
export SQUEAL_BIN="$PWD/target/debug/squeal"
"$c" test --locked -j 2 -p squeal-cli --test hook -- waiter --test-threads=1
d() { "$c" test --locked -j 2 -p squeal-daemon --features daemon-allocator "$@"; }
d --lib -- pin_entry:: --test-threads=1
d --lib -- --test-threads=1 native_shell_misses_resume_without_a_host_or_git private_stopped_tool_registers_and_renews_without_inventing_edit_evidence same_private_pin_and_report_survive_suspension_for_a_vote private_uses_the_same_book_and_original_deadline_for_a_guarded_turn
# Each of the following with absolute SQUEAL_NODE/SQUEAL_PEER_NODE
# 22.19.0/26.13.0 and 26.13.0/22.19.0:
d --lib -- --include-ignored --test-threads=4 hooks::transfer::tests:: private_slow:: one_offer_one_same_pair_vote fast::history::
d --test recorded_stop -- --include-ignored --test-threads=1
d --lib -- slow::live::movement::groups:: --include-ignored --test-threads=1
d --test hook_process -- endings::slow:: --ignored --test-threads=1
```

Fmt and build exited 0. Waiter 5/5, pin entry 5/5, serial controls 4/4. Per order: 62/62 private and Fast, 15/15 recorded, 7/7 Groups, 4/4 Slow processes. No local full suite, ARM or macOS run. Serial success does not supersede parallel CI.

## R3-B1 [proven gate, plausible mechanism] Other immediate private handoffs failed

Spec goal 1: the workspace “builds and tests in its own CI job”. Both tests are new since main, unchanged from R2. Neither enters 264's isolated child. Both unwrapped `Io(Kind(WouldBlock))`.

- **Ubuntu x64:** D `tests/service/boundary/history_news.rs:41-52,75-93`, `private_stopped_tool_registers_and_renews_without_inventing_edit_evidence`. The panic is at **51:22**, unwrapping `verdict`, not the initial open or `suspend`. `Offline::call` suspends its actual report and immediately votes. D `src/receipts/private.rs:165-190,212-226` drains the writers and releases lifetime with the witness, then must resume it **even for rejection**. `src/launch/witness.rs:112-125` takes the same nonblocking lifetime lock before removing the sentinel. The log does not identify which vote failed. It does not show payment or lost news.
- **macOS 26:** D `tests/service/before/history.rs:131-145,267-293`, `native_shell_misses_resume_without_a_host_or_git`. **141:90** is `Private::open`. The fixture unregisters, verifies the peer miss, then `release(f)` drops the service and guard before private admission on the same scratch. `src/receipts/private.rs:91-98` takes `ServerGuard::acquire`. This fails before the private Before decision. The log does not identify which harness iteration. No proof the trap ran.

**Smallest discriminating schedules for 266.** In a disposable probe of the first case, keep one sibling fork paused before exec while Private owns lifetime, across `suspend` and through the first `verdict`. In the second, fork under the fixture guard and retain it across `release(f)` through the first `private` call. Verify the child holds the same open file description. Contrast separate fresh cases where exec completes before reacquisition, with the child still alive, and a real second guard that must still fail. Never retry a vote. D `src/launch/guard.rs:62-90` uses `try_lock`; close-on-exec does not exclude the pre-exec interval. The 264 Linux control supports this explanation. Neither hosted log proves the interleaving. The two unmodified cases passed in the four-case serial selection here.

**Repair as one family.** Use D `src/test_isolation.rs` at test entry before the first guard for remaining immediate handoffs. Preserve the actual peer shutdown, all harnesses and trap, rejected debt, distinct renewal generation, accepted vote, quiet repeats and stored state. No production unlock, wait, retry, wider clock or blanket serialization. Require parallel matrix coverage, and check ignored siblings with real paired Node inputs.

**Sibling audit [plausible, no additional observed failures].** In D `tests/service/`, `history_private.rs:190-215` has both cuts in one ordinary case. Also inspect `:24-61,78,162` (offline, close and reopen), `idle/history.rs:223-276` (close, guard, reopen, loss and votes), `idle/private_wait.rs:62-84,140-180` (indirect dispatch and verdict), `idle/suspended.rs:23-62`, `control_history.rs:122-125`, `prelude.rs:205-208`, `native_calls.rs:8-27` and `history_presence.rs:57-59`. Trace helper calls, not just direct `open` sites. `native_pair/fast.rs:30-32,138-141` also takes a guard per write but belongs to `--test service`, not `--lib`.

## What fits

- **R2-B1 / 264.** D `src/lib.rs:49-50` gates the helper on test and allocator. `src/test_isolation.rs:19-55` spawns the same executable with the exact libtest name, passes Node paths, and checks both successful exit and a fresh directory named by that test, with a 30 s child timeout. The child creates the marker and continues into the test. Only the successful parent returns early. A throwaway `rustc --edition=2024 --test` harness imported the unchanged helper by path with the built `tempfile` crate. Normal child: exit 0. Forced panic after marker creation: parent exit 101, `negative failed` at line 51. Calling from a thread named `not_a_real_test` selected zero tests: parent exit 101, `not_a_real_test did not run` at line 53. No tracked probe.
- Matched the 37 guarded function names against each matrix log: **37/37 ok on each**. D `src/service/hooks/transfer/tests.rs:85-171` still seeds, closes, opens Private, issues, closes and reacquires the service guard. Malformed, cancelled and foreign Finish cannot replay. A lost writer ACK still burns without issuing another challenge. `tests/pair/private_forward.rs:83-140` still requires actual issue, owner bind, retained progress for Pending and Terminal, no extra hold or contact. Votes use the same helper without dropping the pair tests. No isolation of competing operations *within* a scenario.
- **R2-B2 / 265.** D `tests/service/fast/history.rs:78-87,255-360` seeds the prior, commits Git, drops the fixture and opens the first Private before setting the actual event start once. Same identity, Prepare and prior. A non-delay pause closes the owner for Git. The longer second admission must restore the exact first deadline on reentry, not issue another probe. Silent End, zero holds, handoff and exactly `app\0x.test.mjs` at K. The expired control starts 2000 ms late, refuses and preserves the stamp and non-idle turn. D `src/service/hooks/drive/step.rs:159-204,209-220` caps and restores the deadline. H `src/stop/fast.rs:193-207` still requires entry before 1250 ms for Git. The two first-Stop siblings only gain child isolation.
- **Dispatch distinction.** The earlier eight-thread local failures in unchanged `tests/service/fast/dispatch.rs` are not the hosted reds. `marked_child_wait_cannot_follow_an_engine_but_can_cancel_after_arrival` and `registered_fast_rotates_then_offers_only_on_the_original_epoch` passed in all three ordinary jobs and both local four-thread pairings. No conclusion about the earlier scheduling cause or repeatability at eight threads.
- **[R1](wave-7.md) B1/B2.** D `tests/recorded_stop/tail.rs:58-251` still tests full tails at 9999/10000/10001 UTF-16 units, separate Codex 8000/8001 cuts, rejection without payment, reoffer, acceptance, quiet and encoded overflow. ARM reached both ordinary tail tests, x64 and macOS stopped before this target. C `tests/hook/desk.rs:165-228` and `desk/waiter.rs:55-115` gate the original waiter before registration. Ready requires Stats, pinned Admit, vote, exit 2 and only `wake!` on stderr. Busy launch stays silent with debt unchanged. Both passed on all three runners.
- **262/263.** No new runtime delta. Rechecked the [two distinct losses](../research/wave-7-slow-ci.md). Before checkout the requester waits only for another requester and rechecks authority within the original deadline. After winning, Slow checks the handoff and sends Groups once. D `src/registration/groups.rs:24-86` retains the 2 s cap, pinned terminal settlement only, policy and nonce checks, stop and deadline before queueing. The barriers cover expiry, cancellation, replacement, true Busy, withdrawal and mixed groups. `endings::slow` verifies the hold and acceptance or debt, not just a queue count.
- **N1 closed.** D `src/socket/NOTES.md:287-300` now agrees with `src/socket/native/mod.rs:190-220` and `src/service/NOTES.md:242-247`: Preflight carries target or required absence, no expected stamp. Leave and RecordWait carry both target and expected stamp outside the unpinned Hook. No wire change.

## Should-fix, nits and next inputs

- **R1 S1 [proven refusal, missed wake unverified].** Keep the launch-contention waiter check distinct from delivery. Before cutover carry an idle obligation at K through launch, Ready and failure at K without a new prompt. Check the original waiter, exit, stderr and payment. Do not infer a lost wake from registration alone.
- **R2-S2 [plausible, correctly left open].** D `src/service/hooks.rs:244-277` leaves `live_requester` before the driver. Fast Admit's prior comparison still takes separate fail-fast exclusion at `src/service/hooks/native.rs:174-188`. The Preflight barrier does not overlap this comparison with first Slow Poll. `src/invocation/native/controls.rs:30-60` attempts Cancel on failure, not replay. Test those two orders with unchanged authority before cutover. No lost hold proven here. Keep real mutation conflicts terminal.

No new nit or D15 exception. Preserve generation, turn, nonce, original deadline and one vote through any repair. Keep missing producer facts open before cutover. Re-review a fresh SHA after 266. No launcher benchmark job or result: the shipping launcher would run TypeScript. Matched `@hooks`, `@worktrees`, `@scheduler`, `@ff` and 032-57 remain Wave 10. Stop after Wave 7 for inspection and separate daemon subtraction. No release, live write or timing claim.
