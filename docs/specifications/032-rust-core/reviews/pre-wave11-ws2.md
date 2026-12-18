# Pre-Wave 11 WS2: paired flights and waiting checkpoints

**FAIL `22488755544b5d3e6e832df4d6331cb58fa56238`** (`cand/032-pre11-ws2`, `ca17ee71af..2248875554`). Three proven blockers, one plausible should-fix, no nits. B1 is a false current pass with real Vitest, without modifying a wire reply. B2 and B3 use fault injection at the same boundary as the candidate tests.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD` returned the SHA above. `git status --short` empty before and after the probes. `git diff --check ca17ee71af..HEAD` silent. All references below are under `rust/crates/` unless stated otherwise.

- `pnpm install --frozen-lockfile`: done (pnpm 12.15.0). `pnpm run check:private`: `750 added lines in 21 files over ca17ee71afa450727397fe82ef5938d74047e795, ok`; local private denylist empty, that rule skipped. `pnpm run lint`: 5,525 files, 3 warnings, 2 infos, no fixes. `pnpm run typecheck`: no diagnostics. No build by instruction.
- `squeal checks` lists Vitest, not Cargo. `squeal status --wait 60000 $(git diff --name-only ca17ee71af..HEAD)` at revision 0: `Selection: unknown, not empty: tests not listed: remote dormant`. No affected verdict. No remote wake, sandbox or local full suite requested.
- In `rust/`, `cargo fmt --check` silent. `cargo clippy --locked -p squeal-daemon -p squeal-engine -p squeal-scheduler --all-targets -- -D warnings` finished in 19.03 s (Cargo manifest warning: unused `squeal-status` dependency); adding `--features squeal-daemon/daemon-allocator` finished in 35.16 s. Local Cargo jobs limited to two, dev debug info off.
- `cargo test --locked -p squeal-scheduler --lib beside::`: 3 passed. `cargo test --locked -p squeal-scheduler --test capacity`: 14 passed.
- On **each** of Node 26.13.0 and 22.19.0 (version first on `PATH`, `SQUEAL_NODE` that executable, `SQUEAL_PEER_NODE` the other), `cargo test --locked -p squeal-engine --test assembly -- --ignored --test-threads=2 groups::batch cancel::vitest`: 10 passed. `cargo test --locked -p squeal-daemon --test store_and_engine registration::warm -- --ignored --test-threads=2`: 5 passed. No claims about pre-fix red runs.
- Additional scratch probes: `rustc --test --edition=2024` against the candidate Cargo rlibs, with `Scratch`, `pump`, `until`, `result` from `squeal-engine/tests/assembly.rs` and the `groups/batch/paired.rs` setup, outside tracked sources. `SQUEAL_NODE=<node> target/debug/ws2-{cut,probe} --nocapture extra_probes` (each binary separately) produced the observations below on both runtimes. These are measurements of behavior, not passing regression assertions.
- `gh run list --commit 22488755544b5d3e6e832df4d6331cb58fa56238`: Private material 50258361265 and Rust parity 50258361132 succeeded. Rust 50258361436 **failed**. Both Linux jobs succeeded. `gh run view 50258361436 --job 155010527079 --log-failed`: macOS `hooks_and_settlement`, 262 passed, 1 failed, 15 ignored. `squeal-daemon/tests/history_presence/git.rs:43`, `git.clean_head(end()).unwrap().is_some()` failed. That isolated Git fixture is outside this diff. Cause **unverified**, not counted against WS2.
- **Unverified performance:** WS2 calls for `size-l`, `ref`, `wt-3`, `--profile oxlint --steps 24 --repeat 3` after integration. The recorded `ace84ed8f3` vs `96a60ba412` results predate this SHA. No WS2 comparison result or job ID supplied. Coordinator to record the repaired input and owner.

## Blockers

### B1 (proven): a cancelled beside tier can publish a pass from the wrong environment

`squeal-engine/src/assembly/run/poll.rs:99-110,125-128` skips the producer recheck and environment for a partial cancellation. `assembly/run.rs:54-67` checks for missing or different producer evidence only if `f.clean()`. `Dirty` does run, but `assembly/drive.rs:183-199` replaces the busy listing host. `assembly/complete.rs:214-251` can verify the replacement's keys, not the environment of the beside worker that actually ran the file. `src/outcomes/report.rs:205-258` intentionally permits completed files from a partial report. Hence an unverified pass can become current. This violates WS2 requirements 2 and 4 and 032 D15.

Reproduce in `tests/assembly/groups/batch/paired.rs`:

1. Use `start(t, true)` with `tierSize: 2`, no CLI wrapper. After appending the PID to `../starts` in `vitest.config.mjs`, set `test.env.VARIANT` to `beside` if `readFileSync('../starts','utf8').trim().split('\n').length === 2`, otherwise `warm`. That is a real difference in the keyed Vitest config. Record `process.env.VARIANT` in each `*.entered`. After the gate loop let only `b` throw if `VARIANT === 'warm'`.
2. Save `b`'s published key. Keep warm `a` and beside `c` blocked. Release `b`. Use `step_with` and wait for `FileEnded(b)` and `c.entered`. Call `cancel_with(CancelCause::Stop)` on the foreground tier. Pump and ack its result.
3. Release `a` and `c`, drain until ready and not running, then `request_forced` for `b`. Compare the key and states.

```text
warm=warm beside=beside epoch 6 -> 8, end Cancelled, current b=true, same key=true, executing=true, last loss=None
b.test.mjs decision Accepted, states=[Pass, Pass]
c.test.mjs decision Cancelled, states=[]
rerun b.test.mjs variant=warm, same key=true decision Accepted, states=[Fail, Pass]
```

Control: a whole clean `b` report from the differing environment is correctly `Stale`. A synthetic crashed report retaining completions also bypassed the check, but real Vitest clears completions on crash (`src/runners/vitest/run.ts:213-217` at repo root). The real cancellation above needs no invalid input.

**Repair:** require the producing session's own stable proof for every completed file that might be accepted, even if its tier is not clean. Preserve verified whole files on cancellation. If a producer cannot attest them, withhold those files rather than borrowing a replacement's proof. Keep the unfinished files' cancellation/timeout decisions and empty-crash semantics. Add the differing-env case and a matching-env control for both slot orders.

### B2 (proven): an invalid result identity skips full rediscovery

`squeal-engine/src/assembly/run/poll.rs:125-147` checks identities in `completedFiles` only. Keep the list exact, but in the existing wrapper set `frame.r.results[0].check.testPath = 'other.test.mjs'` for `b` after dispatch. Keep `a` blocked. `src/outcomes/report.rs:110-114` rejects the foreign row, but only after `assembly/drive.rs:111` chose clean verification. `assembly/run.rs:160-163` does not reconcile with the sibling still active.

```text
end Invalid, file b.test.mjs, decision Invalid, current b=false, epoch 6 -> 6
four more pumps after ack: epoch=6, can join=true, ready=true
```

This is not itself a false pass. It breaks WS2 requirement 4, full `Dirty` rediscovery on ambiguous identity or failed report. The supplied ambiguity test changes the completion list itself, so it misses this path.

**Repair:** share the outcome decoder's selection and evidence validation with clean eligibility, or explicitly withdraw the clean proof on invalid projection before admitting a checkpoint or next dispatch. Test foreign result and file-error rows with exact completions. Require a new discovery fence, not only a non-accepted decision.

### B3 (proven): the beside host's failed proof loses the independent warm batch

`squeal-engine/src/assembly/run/poll.rs:15-41,104-106` propagates a failed recheck or environment RPC with `?`, unlike the owned-run error branch at lines 91-94. `assembly/drive.rs:38-59` then marks **both** unacknowledged flights lost and retires the listing session. This breaks WS2's independent per-flight verification and lifecycle (032 D15).

Use the existing wrapper's `ran && frame.r?.[0]?.runnerName` branch to set `frame.r[0].runnerName = null` instead of appending to `adapterVersion`. Release only `b`. With `a.gate` still closed, the first result is for **a**, `end Lost`, `decision Stale`, `executing=false`, `last loss=Some("runner host: runner host: invalid runnerName")`. No warm reply or cancellation caused that loss.

**Repair:** handle a failed owned pass proof on that flight, bar its evidence, retire its host and request rediscovery. Keep the other producer alive through its own terminal report and exact ack. Test a malformed reply and a failed recheck while the other gate is held, including during writer retry.

## Should-fix

**S1 (plausible): immediate launch error after registration.** `squeal-engine/src/assembly/run/launch.rs:168-215` records the slot and handoff even if `run` returns `Err`, then propagates the error. `assembly/quiet.rs:138-149` now handles a launch error locally only with no sibling installed. A synchronous send loss after setup could therefore take the global B3 path too. I did not force that timing. Inject a send refusal after `outcomes.start`, verify one `NotStarted`, no sibling loss, and both charges released only at their proper boundaries. Earlier failures before installing a slot do restore the scheduler turn and request reconciliation.

## What fits and inputs for re-review

- `squeal-daemon/src/registration/drive.rs:224-249` limits the new running exception to waiting refreshes. `squeal-engine/src/assembly/complete.rs:119-159` checks ready local inventory, epoch, withdrawals, pending invalidation, part, scheduled run and selected key, including both slots. `registration/drive/refresh.rs` still polls the disk/config comparison and brackets checkpoint selection with `refresh_shared`. Running is not settled. The live test observed a pending unknown, then a different revision and stamp after edit. B2 concerns retaining eligibility after a rejected report, not this comparison itself.
- `squeal-scheduler/src/plan.rs:157-262` requires a real beside flight and reuses fast ordering, the backlog turn and width allocation. It begins only `Kind::Batch`. The engine additionally requires a local batch companion. `capacity/mod.rs:224-252` filters the exact owner and tier, not every edit. `State::usage` still includes `beside` in `free`; a denied offer retained its 25 ms retry. `active_tier()` prefers the warm allocation regardless of slot order. No scheduler or capacity blocker found.
- The clean path checks both environments, observed-set growth, executable, disk and key stability. Tests cover both reply orders, peer withdrawal, drift, edited inputs, empty crash, writer retry and reuse through drain. `groups/batch.rs:70-104` is byte-identical to base (SHA-256 `b8806fdec957ffd1df9bce8b0133ce84715bd8432c4524a8e3bbd326cadaa7c3`). Preserve that supersession contract and the warm continuation before beside exit in repair.
- `rust/Cargo.toml:15` retains `unsafe_code = "deny"`; no added unsafe code, dependencies, top-level test binary, root `src/`, `plugins/`, `Cargo.lock`, board or live-store write path. Tests used scratch roots. The scheduler and `tests/registration/warm.rs` go beyond the brief's original ownership list but are explicitly in this review's scope. No frozen format change found.
- Re-review the repaired SHA against B1-B3 and its delta. Repeat the two-runtime cases above and check exact-commit CI. No nits.
