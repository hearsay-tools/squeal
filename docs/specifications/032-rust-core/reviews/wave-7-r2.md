# Wave 7 independent re-review

FAIL e917a0348c92486f7dd4f7a40ed84b4d5d9d839a

Two proven Rust gate blockers (five failed tests), two nonblocking follow-ups including R1 S1, one documentation nit. The two original failing assertions are addressed. Neither the local passes nor the green process workflow replace the failed ordinary Rust job. Do not land this head.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. Linux x64. C, D and H mean `rust/crates/squeal-{cli,daemon,hooks}` respectively.

- `git rev-parse HEAD origin/cand/032w7-r2`: verdict SHA twice. `git merge-base HEAD df328ef86c`: `df328ef86c0d93486f3508ce8ffd2a48f11e7074`. `git status --short` and `git diff --check df328ef86c..HEAD`: empty. `git rev-list --count df328ef86c..HEAD`: 669. `git diff --shortstat df328ef86c..HEAD`: 771 files, +136278/-699. No changes to `src/` or `plugins/`.
- Compared [R1](wave-7.md)'s `043a66938d15530253435ae6c74ee01ebbd2395a` on `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`. `cmp <(git diff --raw --no-abbrev ace84ed8f3 df328ef86c) <(git diff --raw --no-abbrev 043a66938d 8af48e9512)` exited 0. The rebased prefix differs by exactly main's 59 files (bench, docs, `test/bench/ci-import.test.ts`). `git diff --stat 8af48e9512..HEAD`: 28 files, +1447/-115. Five board/spec files and 23 Rust tree files. Only 262 and 263 change runtime code, all in D. No workflow, TS oracle, shim, frozen format or dependency delta in the repair.
- `gh run list --commit $(git rev-parse HEAD)`, `gh run view <id> --json headSha,attempt,status,conclusion,jobs`, `gh run view 49180752114 --log-failed` and `gh run view 49180752102 --log`: all four runs on this SHA, attempt 1. **Rust 49180752114 failed** on Ubuntu 24.04 x64 and ARM and macOS 26. All three passed fmt and Clippy with `--all-targets -- -D warnings`, then failed `cargo test --locked --features squeal-daemon/daemon-allocator` in D lib. Respectively 337/1, 336/2 and 336/2 passed/failed, 125 ignored each. Both 260 schedules and all five 263 barriers passed on all three. No ordinary `recorded_stop` result in those logs.
- **Rust parity 49180752102 passed** including both clone daemon and native process steps. Each Node order passed the Groups barriers, the ten ignored `recorded_stop` cases (five ordinary filtered out), all four `endings::slow` cases and 78/78 native process cases overall. **CI 49180752053 passed** including all six Node 22 shards, Node 24 and 26, CI result, export and publish. **Private material 49180752146 passed**. No retry.
- `~/.codex/plugins/data/squeal-hearsay/bin/squeal checks`: 0 files here. `status --wait 60000 $(git diff --name-only 043a66938d HEAD -- rust)` twice: no verdict after 60.0 s each, revision 0 unlisted, remote dormant. Dependencies installed in scratch only. These Rust targets need Cargo, not Vitest. `status --wait 60000` after drafting the review returned on quiet at revision 1 in 0.8 s: the documentation edit affected no test file; the remote was still dormant.
- Detached disposable `git clone --shared --no-checkout . "$TMPDIR/candidate"`, `git checkout --detach e917a0348c` there. Full HEAD verified before and after. Under `squeal hold --` in that clone: `pnpm install --frozen-lockfile` (pnpm 12.15.0), `pnpm run lint` (5483 files, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0. `git status --short`: empty after build and tests. No tracked product edits. Only initialized synthetic stores.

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
d --lib -- --test-threads=1 slow::direct::
d --lib -- --test-threads=1 malformed_cancelled_or_foreign_finish authenticated_finish_after_peer_burn lost_writer_ack_never_creates inherited_pending_and_engine_answer private_clean_head_after_close
# Each of the following with absolute SQUEAL_NODE/SQUEAL_PEER_NODE
# 26.13.0/22.19.0 and 22.19.0/26.13.0:
d --test recorded_stop -- --include-ignored --test-threads=1
d --lib -- slow::live::movement:: --include-ignored --test-threads=1
d --lib -- --test-threads=1 --ignored running_required_file_uses_one_budget
d --test hook_process -- endings::slow:: --ignored --test-threads=1
```

Fmt and build exited 0. Waiter 5, pin entry 5, direct Slow 5 and isolated hosted failures 5 passed. Per pairing: 15 recorded, 17 movement (7 Groups), 1 executing JS and 4 process cases passed, 0 failed. Initial `slow::movement::` selected 0 (463 filtered); `--lib -- --list` supplied the corrected path above. Separate negative schedule below. No local full suite, macOS or ARM run.

## Blockers: spec goal 1, the workspace “builds and tests in its own CI job”

### R2-B1 [proven gate, plausible cause] Four private lifetime acquisitions failed

| Hosted runner | D test | Failure site |
|---|---|---|
| x64 | `malformed_cancelled_or_foreign_finish_cannot_be_replayed` | `src/service/hooks/transfer/tests.rs:126`, `Private::open`, `Io(Kind(WouldBlock))` |
| ARM | `authenticated_finish_after_peer_burn_can_bind_or_park_without_recording` | Same site and error |
| macOS | `lost_writer_ack_never_creates_a_challenge_even_after_commit` | `src/service/hooks/transfer/tests.rs:170`, `ServerGuard::acquire`, `Kind(WouldBlock)` |
| macOS | `inherited_pending_and_engine_answer_keep_entry_and_progress` | `tests/pair/private_slow.rs:29`, `ServerGuard::acquire`, `Kind(WouldBlock)` |

These are setup failures, not proof of replay, duplicate issue or a lost payment. Transfer drops its seed lifetime, opens Private, closes it and acquires the service lifetime. The pair fixture takes a lifetime per write in setup, group seeding and handoff. The log does not identify which helper invocation lost. D `src/launch/guard.rs:62-91` uses a nonblocking file lock. A fork on another libtest thread can retain the open file description until exec even with close-on-exec. Serial success and `tests/launch.rs:15-55` support that explanation, not proof of the hosted interleaving.

**Smallest repair:** isolate the full immediate reacquisition sequences, starting before the first guard, in a bounded exact-test child as in the launch fixture. Verify child entry and exit, keep real private close, burn, vote and replay assertions. Contrast a deliberately retained descriptor with release before the next acquire. No production wait, unlock, retry or suite-wide serialization. Require parallel hosted Rust green.

### R2-B2 [proven gate and reproduction, hosted timing unverified] Setup spends the Fast Git window

ARM `private_clean_head_after_close_preserves_original_budget_and_handoff`, D `tests/service/fast/history.rs:242-277`: `expected ReadTree`. `main(true)` timestamps Stop via `tests/service/fast.rs:17-24` before fixture creation, Git commits, consumer setup, pending evidence and shutdown. H `src/stop/fast.rs:193-207` requires `now < started + 1250` for ReadTree. The overall 2000 ms deadline is not the Git window. A terminal reply instead of a pause can be correct.

**Isolating case:** the unmodified D lib test executable, `private_clean_head_after_close --test-threads=1`, fresh private `TMPDIR`. A Python parent stopped only its direct test child at first appearance of `*/repo/squeal.config.json` (87 ms), confirmed `WUNTRACED`, held setup 1.32 s and continued it. Exit 101, `history.rs:277:17: expected ReadTree`, 1 failed, 462 filtered, 1.68 s. Without the pause it passed in the serial selection. This reproduces the assertion on Linux x64, not the runner's timing.

**Smallest repair:** use a setup hook for the prior. Timestamp the actual Stop after setup just before starting the private operation. Keep the same identity, prior and clock through close, Git and re-entry. Assert the original deadline, one probe, zero holds and exact idle key. Keep a separate late-entry control that cannot request Git. Do not widen either budget.

## What fits

- **R1 B1 / 259:** D `tests/recorded_stop/tail.rs:58-251` replaces the obsolete refusal, not the runtime. D `src/delivery/render.rs:126-144` appends recorded status after the preview, as `src/harness/shared/stop.ts:328` appends status after `formatDelta`. Exact astral-containing tails at 9999/10000/10001 UTF-16 units survive draft and Fast assembly. The real codec and shell with a test port check the Codex block at total 8000/8001 and the longer cuts, including the status remedy. Prior still Pass at write and after rejection, same text reoffered, accepted Fail plus Code/Lint payment, then quiet. Encoded overflow above 1 MiB refuses before a host cut can help. Source and local checks close the old assertion. Hosted ordinary coverage remains unverified until the Rust gate reaches this target.
- **R1 B2 / 260:** C `tests/hook/desk/waiter.rs:58-115` verifies Held and a silent competitor, observes the child stopped before real Open, then resumes without resetting grace. `tests/hook/desk.rs:166-229` publishes Ready before resumption. Exactly Stats, Admit on the expected engine/generation/turn 0 and positive vote under exclusion. Exit 2, only `wake!` on stderr. The distinct busy-launch fixture proves the claim locked and socket absent before and after silent exit, same debt, no admission or vote. Both clean up Free then Absent. No change to waiter runtime or evidence for the original macOS ordering.
- **263, before checkout:** D `src/lifecycle/mod.rs:71-118` and `src/service/hooks.rs:244-277` serialize only live requester resolution and bind. Waiting releases the mutex and holds no registry, SQL or receipt reservation. Remaining time is recomputed; exclusion checks deadline and closed owner. The captured registration and engine pointer are checked again before the one lookup. No successor lookup on loss. Release precedes driver work. `tests/service/pin_entry.rs` forces both preflight/Poll orders, expiry before checkout, Cancel beating a checked-out Poll, unregister/replacement and real mutation/bind Busy. A parked Slow rotation during Fast End is a different, later path. Direct tests also reject stale generation and turn without recording.
- **262, after checkout:** D `src/service/hooks/drive/slow.rs:95-126,190-236` validates movement before retaining names, wins cancellation, rechecks the handoff, moves the decision policy and submits once. `src/registration/{drive.rs:170-193,240-298,groups.rs:24-86}` retains only a pinned terminal `running && !executing` call in the exclusive refresh slot. Inspect stays available. No waiting for executing JS, second send or Busy catch. Preserve the earlier call deadline and 2 s cap. Across Revision, discovery, intermediate ready and Results require unchanged withdrawals since dispatch, no problem/conflict, ready nonquiet settlement, input confirmation and peer check. Compare loaded policy and the consumer's current generation and original handoff nonce in Main. Drop the read before checking stop and deadline and queueing. Retirement also stops the handle and fences its reply. No claim that this leases disk or recalls a submitted operation.
- **Effects:** D `tests/service/slow/movement/groups.rs` stalls Main or gates publication. An identical-time replacement End, a withdrawal, changed policy and expiry do not launch the missing sibling. A stable mixed request starts `xy`, not `xxy` or only `x`. The next poll verifies the outcome, not the queue count. `tests/hook_process/endings/slow.rs` checks exact output, one start and hold, no repeat, broken output leaving news unpaid, and prompt advancement cancelling the old wait. Both [261](../research/wave-7-slow-ci.md) mechanisms have focused evidence. Neither identifies which occurred in R1 CI.

## Should-fix and nit

- **R1 S1 [proven refusal, missed wake unverified].** Still open as recorded in `status.md`. C `src/hook/provider/wait.rs:63-118` leaves grace on registration. `src/hook/engine.rs:175-199` refuses a busy launch; TS `src/harness/shared/waiter.ts:71-96` keeps polling. A new generation with header debt is not a saved idle obligation. Before cutover run the original waiter owing K through launch, Ready and failure at K without a prompt. Check stderr, exit, liveness and paid view. No private fallback or retry. This is D15 lifecycle, not prose.
- **R2-S2 [plausible].** Do not generalize 263 to every competing read. D `src/service/hooks/native.rs:174-188` takes separate fail-fast exclusion for Fast Admit's prior comparison **after** binding. A first Slow Poll entering then could still see Busy before checkout (`src/invocation/native/controls.rs:30-60` attempts Cancel, not replay). The new barrier exercises EnginePreflight, not this cut. No lost hold observed here. Isolate that exact comparison against Poll in both orders with unchanged authority before considering shared read admission. Keep real mutation and post-dispatch conflicts terminal.
- **R1 N1 addressed, residual nit [proven].** D `src/service/NOTES.md:242-247` now distinguishes the historical limit, and `tests/hook_process/NOTES.md:17` drops the count. The linked `src/socket/NOTES.md:287-289` still shows two-element requests. Label the table historical or show `engine|null` on Preflight and both target and expected stamp on Leave/RecordWait, as `src/socket/native/mod.rs:190-220` requires. No wire change.

## Next inputs

Repair the two fixture boundaries and re-review the new exact head against this delta. Require ordinary Rust on all three runners as well as both Node orders. Preserve one-shot admission, the original deadline, cancellation before winning, exact generation/turn/nonce and post-projection checks. No new D15 allowance. Keep S1 and the R1 producer gaps open before cutover. Stop after Wave 7 for inspection and separate daemon subtraction. No launcher benchmark job or result: the shipping launcher would run TypeScript. Matched `@hooks`, `@worktrees`, `@scheduler`, `@ff` and 032-57 remain Wave 10. No release, live write or speed claim.
