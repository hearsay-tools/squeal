# Wave 10d-B: Daemon Test Isolation, Contracts, Engine & Cross-Platform Fixtures

Disjoint worker briefs for Wave 10d-B (`032-328`..`032-333`), derived from `@5064`'s forensic report, Wave 10d-A R1/R2 review inputs, and human decision `askSeq: 1358` (folding `tests/hook_process/endings.rs:143` `BUSY` code 5 polling fix).

## Shared Rules (Every Worker)

- **Role:** `Use /worker.`
- **Toolchain:** `export PATH="$HOME/.cargo/bin:$PATH"` so `cargo` uses `rust/rust-toolchain.toml` (`1.100.1`). Node binaries on host: `$HOME/.nvm/versions/node/v26.13.0/bin/node` and `$HOME/.nvm/versions/node/v22.19.0/bin/node`.
- **Hard Anti-Masking Guardrails:** NEVER add global sleeps, blanket retry loops, reduced test concurrency, weakened assertions, sorted normalized golden outputs, or CI-only production timeouts. Preserve workspace `unsafe_code = "deny"` (no new `unsafe` unless strictly justified), zero new third-party crates in `rust/Cargo.lock`, pure-Rust `rustls`, and zero `squeal-daemon`/`squeal-engine` dependencies in `squeal-cli`. Never touch live user stores, TypeScript `src/**`, `plugins/**`, Wave 11 cutover work, `docs/board/**`, or `status.md`. Never run `pnpm run build` or full-suite Vitest.
- **Required Evidence in Final Report:**
  1. Reproducible red failing cut (or deterministic fault-injected proof) BEFORE the fix.
  2. Green fix PLUS negative control proving the underlying invariant still catches real regressions.
  3. >= 50 targeted repeats on the affected test(s) (both Node `26.13.0`/`22.19.0` orders for live/parity tests; normal parallel Rust and serial parity as applicable).
  4. `cargo fmt --check` and `cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings` (plus `pnpm run lint` and `pnpm run typecheck` if touching `test/contracts/**`).
  5. Exact commit SHAs on your worker branch and changed file list.
  6. If a worker finds a test-only seam is strictly required in a production `src/` file outside its listed ownership, stop and send a `hsq message request` to the coordinator BEFORE editing outside ownership.

---

## Row 032-328: Daemon Test Isolation (`LOCK`, `WIRE`, and `endings.rs:143` `BUSY` Code 5)

- **Shape:** slice (test isolation + deterministic protocol & SQLite polling fixes).
- **Outcome:** Eliminate three recurrent daemon test flakes without weakening production invariants: sibling-fork descriptor retention in `tests/turn_epoch/`, server-lane/clock races in `tests/socket/protocol.rs`, and zero-timeout cross-process `SQLITE_BUSY` (5) polling in `tests/hook_process/endings.rs:143`.
- **Starting seams:**
  - `LOCK`: `rust/crates/squeal-daemon/tests/turn_epoch/{mod.rs,rotations.rs}` and reference `rust/crates/squeal-daemon/tests/hooks_and_settlement.rs:32-36` (`isolate_handoff()`), `tests/hook_presence/legacy.rs:117-121` (commit `1654095aec`).
  - `WIRE`: `rust/crates/squeal-daemon/tests/socket/protocol.rs:36-139` (`malformed_and_misrouted_requests_never_get_to_the_handler`), `src/socket/{desk.rs:155-183,message.rs:22-26,78-79,240-246}`.
  - `BUSY` (`askSeq: 1358`): `rust/crates/squeal-daemon/tests/hook_process/endings.rs:117-144` (`state()`) and `tests/hook_process/endings/claude.rs:168-200` (`private_waiter_trims_a_rekey_then_reselects_for_timeout_seen`).
- **Exact Requirements:**
  1. **`LOCK` (`tests/turn_epoch/`):** Wrap immediate lifetime-handoff tests (including `identical_idle_after_prompt_across_owners_rejects_the_original_observation` and any other immediate drop-and-reopen handoffs in `turn_epoch/`) with `isolate_handoff()` BEFORE setup, matching `1654095aec`. NO lock retries. Preserve immediate handoff and genuine second-owner contention checks.
  2. **`WIRE` (`tests/socket/protocol.rs`):**
     - Split parser bounds (including `now + 121_000` future-timestamp rejection) under a fixed/controlled time from real transport rejection so a prebuilt frame can NEVER age into validity after 1 s (reproduced 2/2 with `sendto:delay_enter=1100ms` in `@5064`).
     - Explicitly drain admission between probes (or isolate servers per probe) so preceding peer EOF cannot race thread completion and yield `Busy` (`false,0`) before decode (reproduced 1/10 uninjected in `@5064`).
     - Assert zero handler calls across all malformed/misrouted cases, and test overload (`Busy`) in its own dedicated test case.
     - Include actual decoded response diagnostics on assertion failure (not just `Ok(1)`).
  3. **`BUSY` (`tests/hook_process/endings.rs:117-144`):**
     - `private_waiter_trims_a_rekey_then_reselects_for_timeout_seen` calls `gate::until(|| state(pair, &pin)...)` while a separate `squeal-dev` private waiter process opens, writes, and checkpoints `store.sqlite`. Because `state()` uses zero-timeout `writer::snapshot`, it hit `SqliteFailure(DatabaseBusy, extended_code: 5)` twice in a row on CI `dev-first` (`50257163842`, `50260789701`) and in `49324555870`.
     - **STRICT RULE:** Do NOT touch `src/writer/database.rs` or widen production's `261`-only retry! Fix strictly in `tests/hook_process/endings.rs` by using a test-only read helper for `state()` (or polling read) with a bounded `busy_timeout` / bounded read-only retry on `SQLITE_BUSY` (5) (preserving `SQLITE_OPEN_NOFOLLOW`, schema/read-only integrity, and clear error diagnostics on exhaustion). Keep non-busy errors failing immediately!
- **Owned files:**
  - `rust/crates/squeal-daemon/tests/turn_epoch/**`
  - `rust/crates/squeal-daemon/tests/socket/protocol.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/endings.rs`
- **Forbidden:** `src/**`, `tests/launch/**`, `tests/hook_presence/**`, `tests/history_presence/**`, `tests/service/**`, `tests/hook_process/fixture.rs`, `tests/registration/**`, `rust/Cargo.lock`.
- **Done when:**
  1. Red proofs before fix: demonstrate `WIRE` Busy/aging cut (`sendto` delay or rapid probe), `LOCK` unisolated sibling-fork hazard (or audit proof), and `BUSY` code-5 contention on zero-timeout `writer::snapshot` vs exclusive/write lock in `endings.rs`.
  2. Green + negative controls: malformed frames with zero handler calls + separate Busy overload test; genuine lock contention still fails in `turn_epoch`; non-busy SQLite error / timeout exhaustion still fails in `endings.rs`.
  3. >= 50 repeats of `identical_idle_after_prompt_across_owners_rejects_the_original_observation`, `malformed_and_misrouted_requests_never_get_to_the_handler`, and `private_waiter_trims_a_rekey_then_reselects_for_timeout_seen` (both Node `26.13.0`/`22.19.0` orders for `endings::claude`), plus `cargo fmt --check` and workspace allocator Clippy clean.

---

## Row 032-329: Daemon Test Isolation (`GRACE` & `GIT`)

- **Shape:** slice (test phase gating, controlled clock, deterministic Git fixtures).
- **Outcome:** Eliminate the 10 macOS CI `GRACE` and `GIT` flakes in `tests/launch/`, `tests/hook_presence/`, and `tests/history_presence/` while preserving zero holds, handoff, 500 ms grace boundary, real Git smoke, and timeout-retains-mark proofs.
- **Starting seams:**
  - `GRACE`: `rust/crates/squeal-daemon/tests/launch/steps.rs:50-128` (`slow_enters_during_fast_record_grace_before_end`), `squeal-hooks/src/stop/fast.rs:157-165,213-224`, `src/service/private.rs:105-125`.
  - `GIT`: `rust/crates/squeal-daemon/tests/launch/{entry.rs:100-265,order.rs:1-45}` (`slow_record_cannot_invalidate_fast_during_git`), `tests/hook_presence/marks.rs:1-80` (`rowless_first_print_holds_equal_print_holds_second_edit_clears`), `tests/history_presence/git.rs:1-80` (`scoped_git_outside_private_authority_and_legacy_compare_inside_it`).
- **Exact Requirements:**
  1. **`GRACE` (`tests/launch/steps.rs` and `tests/launch/**`):**
     - Currently polls a directory lock every 250 us while the 500 ms Fast record-grace clock is already ticking (`trace(flock,delay_exit=550ms:when=1)` reproduced exact `:108` 2/2).
     - Gate after the first actual `Delay` and entry release, complete `Slow` before permitting `Fast` reentry, and test the 500 ms boundary with a controlled clock (so host jitter cannot expire the 500 ms window during setup/reentry, while the boundary test proves expiry at >= 500 ms!).
     - Retain zero holds, handoff, and recorded wait assertions; print actual reply and remaining time on any failure.
  2. **`GIT` (`tests/launch/{entry,order}.rs`, `tests/hook_presence/marks.rs`, `tests/history_presence/git.rs`):**
     - Currently depends on real `git` completing within 1 s (over up to 4 calls on unborn HEAD, `trace(execve,delay_enter=370ms:when=1)` reproduced `marks.rs:47` 2/2) and real timing inside `entry.rs` (`64 x 10 ms` spin).
     - Use gated deterministic Git stub/output for ordering and mark comparisons so slow host `git` cannot fail eligibility or leave marks falsely intact.
     - Keep separate dedicated **real Git smoke** test(s) AND explicit **timeout-retains-mark** test(s) (negative control!).
     - Log Git outcome, entry release, and grant order on assertion failures. Do NOT weaken product exclusion or extend production 1 s / 500 ms clocks.
- **Owned files:**
  - `rust/crates/squeal-daemon/tests/launch/**`
  - `rust/crates/squeal-daemon/tests/hook_presence/**`
  - `rust/crates/squeal-daemon/tests/history_presence/**`
- **Forbidden:** `src/**` (if a tiny `#[cfg(test)]` clock/gate seam is strictly needed in `src/`, request coordinator authorization first!), `tests/turn_epoch/**`, `tests/socket/**`, `tests/hook_process/**`, `tests/service/**`, `rust/Cargo.lock`.
- **Done when:**
  1. Red proofs: reproduce `steps.rs:108` (`flock` 550 ms delay) and `marks.rs:47` (`execve` 370 ms delay) before the fix.
  2. Green + negative controls: 500 ms grace boundary expiry test fails/rejects past 500 ms; timeout-retains-mark negative control proves timed-out Git retains the mark; real Git smoke passes; ordering/mark comparison tests survive `flock`/`execve` perturbation cleanly.
  3. >= 50 repeats of `slow_enters_during_fast_record_grace_before_end`, `slow_record_cannot_invalidate_fast_during_git`, `rowless_first_print_holds_equal_print_holds_second_edit_clears`, and `scoped_git_outside_private_authority_and_legacy_compare_inside_it` under normal parallel Rust test execution, plus `cargo fmt --check` and workspace allocator Clippy clean.

---

## Row 032-330: Daemon Test Isolation (`PEER`)

- **Shape:** slice (deterministic event clock & rejection diagnostics).
- **Outcome:** Eliminate the 4 macOS/ARM CI `PEER` flakes in `rust/crates/squeal-daemon/tests/service/fast/` (`dispatch.rs`, `peer_git.rs`, `peer_fast.rs`) by injecting event time through `Poll`/`Cancel`/verdict, asserting remaining lifetime and actual rejection reason before mapping, and keeping separate explicit expiry tests.
- **Starting seams:**
  - `rust/crates/squeal-daemon/tests/service/fast/{dispatch.rs:1-100,peer_git.rs:1-100,peer_fast.rs:1-170}`
  - `rust/crates/squeal-daemon/tests/service/faults.rs:1-40`
  - Read-only reference: `src/service/hooks/{peer_fast.rs:41-49,95-103,observations.rs:147-152,181-185}`, `src/service/unbound.rs:191-220`.
- **Exact Requirements:**
  - `tests/service/faults.rs` allows 8 s, but `src/service/hooks/peer_fast.rs` preserves a 2 s event clock with 1,500 ms pending grace, and `src/service/unbound.rs` rejects expired IDs (`trace(clone3,delay_exit=2100ms:when=7)` reproduced exact `dispatch.rs:84` Cancel Conflict 2/2, while the preceding expected Poll conflict could pass for expiry rather than engine arrival!).
  - Assert remaining lifetime and the actual rejection reason BEFORE mapping (so an expected Poll conflict cannot silently pass due to expiry instead of engine arrival!).
  - Inject/control event time through `Admit`, `Poll`, `Cancel`, Git reentry, and verdict so host scheduling jitter on macOS/ARM cannot accidentally expire the 2 s event clock in non-expiry tests.
  - Keep separate explicit expiry tests proving that an expired event clock (`>= 2 s` / past pending grace) STILL rejects with the expected expiry outcome!
  - Do NOT widen production 2 s / 1,500 ms clocks! (If a tiny `#[cfg(test)]` clock-injection seam in `src/service/` is genuinely required and none exists yet, send a `hsq message request` to the coordinator first before touching `src/`.)
- **Owned files:**
  - `rust/crates/squeal-daemon/tests/service/fast/**`
  - `rust/crates/squeal-daemon/tests/service/faults.rs`
- **Forbidden:** `src/**` (ask coordinator first if a `#[cfg(test)]` seam is strictly needed), `tests/turn_epoch/**`, `tests/socket/**`, `tests/hook_process/**`, `tests/launch/**`, `tests/hook_presence/**`, `tests/history_presence/**`, `rust/Cargo.lock`.
- **Done when:**
  1. Red proof: reproduce exact `dispatch.rs:84` Cancel Conflict / false-pass Poll expiry under delayed registration (`clone3` 2,100 ms delay or equivalent).
  2. Green + negative controls: non-expiry tests pass with controlled event clock AND assert exact rejection cause (distinguishing engine arrival from expiry); separate expiry tests prove genuine expiry still rejects.
  3. >= 50 repeats of `dispatch::marked_child_wait_cannot_follow_an_engine_but_can_cancel_after_arrival`, `registered_fast_rotates_then_offers_only_on_the_original_epoch`, `git_releases_the_peer_and_rechecks_after_the_only_probe`, and `matching_resume_offers_stopped_news_on_the_peer_book` under default parallel Rust concurrency, plus `cargo fmt --check` and workspace allocator Clippy clean.

---

## Row 032-331: Contracts (`PS` & `BEFORE`)

- **Shape:** slice (golden fixture determinism + serial batch splitting).
- **Outcome:** Eliminate the 5 `PS` PID-hash ordering flakes (`every_case_is_typescripts:434`) and the Node 26 `BEFORE` 5 s Vitest timeout (`hooks-before/before.test.ts:7`) without sorting normalized output or raising global timeouts.
- **Starting seams:**
  - `PS`: `test/contracts/ps-model/{host-busy.ts:229-246,host-edges.ts:215-226,ps-model.jsonl,ps-model.test.ts,generate.ts}`, `rust/crates/squeal-ps/tests/model.rs:115-128,165-168,229-239,434`, `rust/crates/squeal-ps/tests/common/mod.rs:35-46`.
  - `BEFORE`: `test/contracts/hooks-before/{before.test.ts,controls.ts,generate.ts,vectors.jsonl}`.
- **Exact Requirements:**
  1. **`PS` (`test/contracts/ps-model/**` + `rust/crates/squeal-ps/tests/model.rs`):**
     - Currently the golden embeds literal `0123456789abcdef` in the same directory as an `alpha` checkout whose ID is the first 16 hex digits of SHA-256 of a `TMPDIR`/PID-dependent path; ~0.444% of runs hash `< "0123456789abcdef"` and invert UTF-16 sorted order (`ps.py` counter `20` and `34` reproduced 2/2!).
     - **NEVER sort normalized output!** Keep exact ordered arrays in both TS and Rust comparisons.
     - Put literal `0123456789abcdef` in a distinct enumerated directory (or use controlled IDs so PID-dependent SHA-256 hashes can NEVER invert the golden order).
     - Add a dedicated fixed, reversed-creation same-directory ordering vector proving UTF-16 name ordering is still strictly enforced (negative control: reversing array order MUST fail!).
     - Regenerate `test/contracts/ps-model/ps-model.jsonl` on **BOTH** Node `26.13.0` and Node `22.19.0`, verifying byte-identical goldens across both Nodes!
  2. **`BEFORE` (`test/contracts/hooks-before/{before.test.ts,controls.ts}`):**
     - Node 26.13.0 hit Vitest's 5,000 ms default per-test timeout (5,352 ms) because one `it(...)` serially builds ~30+ fresh `squealRepo()` control scenarios in one test.
     - **NEVER raise global Vitest timeouts or pass a relaxed timeout flag!**
     - Split `controls()` into bounded deterministic scenario batches (each with its own `it(...)` well under 5 s on BOTH Node 26.13.0 and Node 22.19.0) while preserving **exact aggregate byte-for-byte equality** with `test/contracts/hooks-before/vectors.jsonl` (keep `vectors.jsonl` byte-identical, and preserve `SQUEAL_GENERATE_HOOKS_BEFORE=1` regeneration!).
- **Owned files:**
  - `test/contracts/ps-model/**`
  - `rust/crates/squeal-ps/tests/model.rs`
  - `rust/crates/squeal-ps/tests/common/**`
  - `test/contracts/hooks-before/**`
- **Forbidden:** `src/**`, `plugins/**`, `vitest.config.ts`, `rust/crates/squeal-ps/src/**`, `rust/crates/squeal-daemon/**`, `rust/Cargo.lock`.
- **Done when:**
  1. Red proof for `PS`: run `@5064`'s `ps.py` TMPDIR hash-selection trick (counters `20` and `34`) against unmodified `squeal-ps/tests/model.rs` -> reproduces failure 2/2; after fix, the same hash-collision TMPDIRs pass!
  2. Negative controls: tampering an ordered array element in `ps-model` (including the new reversed-creation same-directory vector) fails; tampering a single byte in `hooks-before/vectors.jsonl` fails.
  3. Regenerate & verify `ps-model.jsonl` byte-identical on Node `26.13.0` and `22.19.0`; verify `test/contracts/ps-model/ps-model.test.ts` and `test/contracts/hooks-before/before.test.ts` pass on BOTH Node `26.13.0` and `22.19.0` (each `hooks-before` test well under 5 s), with >= 50 repeats of `squeal-ps` `every_case_is_typescripts` and `hooks-before/before.test.ts` across both Nodes!
  4. `cargo fmt --check`, `cargo clippy --locked -p squeal-ps --all-targets -- -D warnings`, `pnpm run lint`, and `pnpm run typecheck` all pass cleanly.

---

## Row 032-332: Engine & Exec (`REVOKE` & `PIPE`)

- **Shape:** slice (deterministic polling gate + native SIGPIPE child harness).
- **Outcome:** Eliminate the `REVOKE` race (and inspect `mounted_install_quiet_wake` macOS 5 s git timeout) in `squeal-engine/tests/assembly/container/lifetime.rs` and the 5 macOS `PIPE` flakes in `squeal-exec/tests/collect.rs`.
- **Starting seams:**
  - `REVOKE`: `rust/crates/squeal-engine/tests/assembly/container/lifetime.rs:132-190` (`poll_after_expiry`, `expired_owner_keeps_queued_revocation`, `expired_owner_keeps_queued_image_mismatch`, `expired_owner_keeps_healthy_host`) AND `:267-305` (`mounted_install_quiet_wake`, which timed out on `git rev-parse` after 5 s on macOS 26 CI in run `50257163646`).
  - `PIPE`: `rust/crates/squeal-exec/tests/collect.rs:175-176,252-258` (`output_after_sigterm_is_not_read_and_its_write_fails`), `rust/crates/squeal-exec/src/collect.rs:287-295`.
- **Exact Requirements:**
  1. **`REVOKE` (`rust/crates/squeal-engine/tests/assembly/container/lifetime.rs`):**
     - `poll_after_expiry` expects the first `poll_confirm_inputs` to return `Ok(None)`, then sleeps until 500 ms expiry, but a fast confirmation worker can reply `Some(false)` BEFORE the first poll (`50116192040.1`).
     - Gate the container confirmation reply (using a fixture gate file/barrier, like `delay-image` already used at `:123`) until AFTER the first pending observation (`Ok(None)`), then release the gate and confirm the queued reply arrives before owner expiry, then verify owner expiry (`TimedOut`) preserves the queued revocation (`allow-container`) and image mismatch!
     - Cover immediate completion (`Some(false)` on first poll without gating) in a separate test case.
     - Also inspect `mounted_install_quiet_wake` (`:267-305`), which hit `git rev-parse ... timed out after 5s` on macOS 26 CI (`50257163646`): diagnose why `git rev-parse` ran slowly or contended in `lifetime.rs` under parallel test load (check `fixture(&t)` and `WorktreeEngine::start`), and fix any fixture contention cleanly without weakening real git error handling or raising production timeouts!
  2. **`PIPE` (`rust/crates/squeal-exec/tests/collect.rs`):**
     - Currently spawns `/bin/sh -c '... trap "printf late; exit 0" TERM ...'` and assumes `printf late` must fail with non-zero exit after 200 ms. Under `SIG_IGN` for `SIGPIPE` (`trap '' PIPE`, reproduced 2/2 in `@5064`), `printf` fails with `EPIPE` but `exit 0` still succeeds while returning `Some("good")` (not `goodlate`).
     - Replace the shell `printf late; exit 0` assumption with a native child (e.g., helper mode in the `collect` test binary or compiled/native Rust child, zero shell `SIGPIPE` ambiguity) with **explicit `SIGPIPE` disposition** (`SIG_DFL` vs `SIG_IGN`) AND an independent write-result/`errno` side-channel file (recording exact write return / `EPIPE` errno).
     - Compare BOTH policies (`execFile` and `spawnSync`) against Node (`$SQUEAL_NODE` / `node`) using the exact same native child for both `SIG_DFL` and `SIG_IGN`!
     - Test "no late bytes read" (`Some("good")`, never `"goodlate"`) separately from write-error/exit-status observation!
- **Owned files:**
  - `rust/crates/squeal-engine/tests/assembly/container/lifetime.rs`
  - `rust/crates/squeal-exec/tests/collect.rs`
- **Forbidden:** `rust/crates/squeal-daemon/**`, `rust/crates/squeal-cli/**`, `rust/crates/squeal-ps/**`, `test/contracts/**`, `rust/Cargo.lock`. (If `squeal-engine/tests/assembly/container/mod.rs` or a tiny test helper file in `tests/assembly/container/` is needed for the reply gate, check first and keep changes strictly inside `tests/assembly/container/`.)
- **Done when:**
  1. Red proofs: demonstrate `PIPE` failure under `trap '' PIPE` before fix; demonstrate `REVOKE` immediate `Some(false)` hazard before gating.
  2. Green + negative controls: `REVOKE` passes gated expiry + separate immediate completion + negative control (removing revocation does not trigger `allow-container`); `PIPE` passes under BOTH default environment AND `trap '' PIPE` / `SIG_IGN` wrapper, proving `EPIPE` on side-channel and exact Node parity for both `execFile` and `spawnSync`.
  3. >= 50 repeats of `expired_owner_keeps_queued_revocation`, `expired_owner_keeps_queued_image_mismatch`, `expired_owner_keeps_healthy_host`, `mounted_install_quiet_wake`, and `output_after_sigterm_is_not_read_and_its_write_fails` (plus new `SIG_IGN`/`SIG_DFL` cases), plus `cargo fmt --check` and workspace Clippy clean.

---

## Row 032-333: CLI Darwin Fixtures (`TABLE` & `HUP`)

- **Shape:** slice (deterministic process-table injection + diagnostics + bounded HUP gate).
- **Outcome:** Eliminate the 3 macOS `TABLE` flakes (`a_docker_child_holding_stdout_does_not_hold_the_command` exit 3 at `squeal-cli/tests/ps/mod.rs:265`) and the macOS `HUP` flake (`record_forwards_during_native_startup` exit 43 vs 37 at `squeal-cli/tests/ci/mod.rs:233`).
- **Starting seams:**
  - `TABLE`: `rust/crates/squeal-cli/tests/ps/mod.rs:120-140,240-367`, `rust/crates/squeal-ps/src/{darwin.rs,run.rs,command.rs,snapshot/window.rs}`.
  - `HUP`: `rust/crates/squeal-cli/tests/ci/{mod.rs:221-234,startup.py}`.
- **Exact Requirements:**
  1. **`TABLE` (`rust/crates/squeal-cli/tests/ps/mod.rs` + `squeal-ps/src/{darwin.rs,run.rs,snapshot/window.rs}` diagnostics):**
     - All 3 macOS CI failures exited `3` (live Darwin `ps` table unavailable/timed out/failed during concurrent sampling), NOT the held-Docker-stdout timing assertion!
     - In `squeal-ps/src/{darwin.rs,run.rs,snapshot/window.rs}`, improve error diagnostics (without changing any JSON/exit contract!) so any process-table read failure reports sample number, exit code/signal, output byte size, and elapsed timing instead of flattening spawn/exit/timeout/overflow into an opaque error.
     - In `squeal-cli/tests/ps/mod.rs`, inject deterministic process-table samples alongside the real held Docker stdout pipe (e.g. via a deterministic `ps` stub in the test `PATH` on macOS — check whether `darwin.rs` calls `/bin/ps` or `ps`! If `darwin.rs` hardcodes `/bin/ps`, check how `squeal-ps` tests inject `PsSource` or add a clean `SQUEAL_PS_BIN` / test-only or `squeal-ps` unit/integration seam while keeping production default `/bin/ps` untouched and safe!).
     - **CRITICAL:** Retain the live host smoke test at `squeal-cli/tests/ps/mod.rs:123` untouched so real host `ps`/`/proc` continues to be tested!
  2. **`HUP` (`rust/crates/squeal-cli/tests/ci/{mod.rs,startup.py}`):**
     - `startup.py:11-20,24-47` currently lets the native child exit autonomously with code 43 after only ~91.5 ms, racing asynchronous `SIGHUP` forwarding on Darwin (`49799530425` saw exit 43 instead of handler exit 37).
     - Replace the short autonomous exit with a long bounded fuse (e.g., several seconds — never infinite, so a lost signal still fails cleanly with exit 43!) PLUS a deterministic pending-publication gate while keeping immediate `SIGHUP` send after readiness!
     - Add a negative control proving that if `SIGHUP` is NOT sent, the bounded fuse exits cleanly with 43 (never hangs).
- **Owned files:**
  - `rust/crates/squeal-cli/tests/ps/mod.rs`
  - `rust/crates/squeal-cli/tests/ci/**`
  - `rust/crates/squeal-ps/src/darwin.rs` (diagnostics only; do NOT break `squeal-ps` contracts or live `/bin/ps` default!)
  - `rust/crates/squeal-ps/src/run.rs` (diagnostics only)
  - `rust/crates/squeal-ps/src/snapshot/window.rs` (diagnostics only)
- **Forbidden:** `rust/crates/squeal-daemon/**`, `rust/crates/squeal-ps/tests/model.rs`, `test/contracts/**`, `rust/crates/squeal-engine/**`, `rust/crates/squeal-exec/**`, `rust/crates/squeal-cli/src/remote/**`, `rust/Cargo.lock`.
- **Done when:**
  1. Red proofs: demonstrate `HUP` exit-43 race under short delay before fix; demonstrate `TABLE` diagnostic reporting sample/exit/size/timing on a failing `ps` sample.
  2. Green + negative controls: `a_docker_child_holding_stdout_does_not_hold_the_command` tests the REAL held Docker stdout pipe with deterministic process-table samples AND still fails if Docker stdout actually blocks; live host smoke at `:123` stays intact; `record_forwards_during_native_startup` sends `SIGHUP` immediately and verifies exit 37 + negative control verifies bounded fuse exits 43 without signal.
  3. >= 50 repeats of `a_docker_child_holding_stdout_does_not_hold_the_command`, live host `ps` smoke, and `record_forwards_during_native_startup`, plus `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo tree -p squeal-cli` clean.
