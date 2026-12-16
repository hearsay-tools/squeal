# Wave 10b: Carried Pre-Cutover Host-Evidence Proofs (`032-310` through `032-314`)

Source research: `docs/specifications/032-rust-core/research/wave-10-carried-evidence.md`, `docs/specifications/032-rust-core/research/wave-7-producer.md`, `docs/specifications/032-rust-core/research/wave-7-host-limit.md`, `docs/specifications/032-rust-core/research/wave-7-slow-ci.md`, `docs/specifications/032-rust-core/reviews/wave-10a-r6.md`, and `docs/board/active/032-rust-core.md`.

Global guardrails for EVERY worker in Wave 10b:
- Zero edits to TypeScript `src/` or `plugins/*/dist/`.
- Zero live user store or `~/.squeal` writes; use explicitly initialized scratch clones and disposable temp dirs only.
- Zero new top-level `tests/*.rs` binaries; consolidate all new integration tests into existing crate integration binaries (`hook_process`, `daemon_service`, `hooks_and_settlement`, `store_and_engine`, `hook_protocol`, `hooks`, `assembly`, `remote`).
- Keep `squeal-cli` decoupled from `squeal-daemon` and `squeal-engine` (D2); keep pure-Rust TLS (`rustls` only, zero `openssl-sys`/`native-tls`/`aws-lc-rs`/`tokio`/`reqwest`/`hyper`); keep `unsafe_code = "deny"`.
- Use `~/.cargo/bin/cargo` (pinned `1.100.1`, `-j 2` on this shared host), from `rust/` with `-p squeal-daemon --features daemon-allocator` for daemon targets. Never run a local full Vitest suite. Never run `bench/` here.
- Verify touched tests on BOTH Node 26.13.0 and Node 22.19.0 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` and both `SQUEAL_NODE`/`SQUEAL_PEER_NODE` orders for `hook_process`).
- No em-dashes in docs, no absolute home paths in committed files, `git diff --check` clean.

## Sub-batch 10b-1 (4 disjoint parallel Codex `gpt-6.3-astra` `high` workers)

### Row `032-310`: Wave 7 `S1` fix and red-to-green host proof (+ ARM `dev_hook` / `engine/tests.rs:266` triage)
- **Role:** Use `/worker`. Shape: slice.
- **Read:** `docs/specifications/032-rust-core/research/wave-10-carried-evidence.md` (Section 1), `docs/board/active/032-rust-core.md` (Carried Wave 7 S1 note), `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/NOTES.md`, `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/provider/wait.rs`, `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/engine.rs`, `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/engine/tests.rs`, `rust/crates/squeal-daemon/tests/hook_process/history/idle.rs`, `rust/crates/squeal-daemon/tests/hook_process/history/arrival.rs`, `rust/crates/squeal-daemon/tests/dev_hook/mod.rs`, `rust/crates/squeal-daemon/tests/dev_hook/desk/waiter.rs`.
- **Owned files ONLY:**
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/provider/wait.rs`
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/engine.rs`
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/engine/tests.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/history/idle.rs`
  - `rust/crates/squeal-daemon/tests/dev_hook/mod.rs`
  - `rust/crates/squeal-daemon/tests/dev_hook/desk/waiter.rs`
- **Requirements:**
  1. Fix Wave 7 `S1`: in `provider/wait.rs` capture actual pending idle scope with the stamp in one snapshot; in `hook/engine.rs` distinguish ONLY launch-probe contention (`WouldBlock` on launch lock before any owner pin) from owner absence or busy private lifetime. Drop entry and probes, keep waiter exclusion, observe readiness without side effects under cancellation and the original budget. If a valid `Starting` identity is seen, require that incarnation at Ready. Never infer absence from contention, wait through a busy lifetime as if launching, launch, rebind, or replay. Reject changed authority, unsafe roots, malformed/stopping peers, and policy changes. Keep `news_by` (+2 s for Seen only). Pin Ready and Stats once, sending tag 12 `Prior::Expected` with the original generation.
  2. Red-to-green `S1` host proof in `tests/hook_process/history/idle.rs`:
     - Already-idle consumer records running key `K` at Stop, then shut down and reap the old owner before releasing `go` (preserving bytes, session, generation, turn, and `K`).
     - Another session starts the real clone held before exec (`pair.launcher.wait(2, ...)` pattern from `history/arrival.rs`, without editing `arrival.rs` or `fixture.rs`).
     - Start the original waiter while the launch claim is held and socket is missing; prove launch-probe contention deterministically (not a bare sleep), Held state, unchanged debt, and a silent competitor.
     - Release launch to Ready, register the target root separately, assert the new producer actually runs at `K`, then release its failure with NO new prompt.
     - Assert the original waiter alone emits expected stderr, empty stdout, exit 2, `accepted` (idle cleared, FAIL paid once, lock Free), broken stderr leaves `unchanged`, and SessionEnd removes the lock.
  3. Triage and fix two pre-existing ARM CI flakes inside your owned files:
     - `src/bin/squeal_dev/hook/engine/tests.rs:266` (`unsafe_socket_silent_listener_and_invalid_root_are_not_absence` `None` unwrap on Ubuntu ARM).
     - `tests/dev_hook/mod.rs:61` (`PoisonError` cascade / `SqliteFailure(FileLockingProtocolFailed)` under parallel ARM runs).
- **Done when:**
  - `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --all-targets -- -D warnings`.
  - Targeted tests pass on BOTH Node 26.13.0 and 22.19.0 (and both `SQUEAL_NODE`/`SQUEAL_PEER_NODE` orders for `hook_process`): `--bin squeal-dev`, `--test hook_protocol`, `--test hook_process -- --ignored history::idle:: --test-threads=1`, plus `tests/launch/process.rs` / `desk::waiter` controls.

### Row `032-311`: Wave 7 `R2-S2` serialization and both-orders proof (+ `hook_process` `fixture.rs` / `endings/slow.rs` flake hardening)
- **Role:** Use `/worker`. Shape: slice.
- **Read:** `docs/specifications/032-rust-core/research/wave-10-carried-evidence.md` (Section 3), `docs/specifications/032-rust-core/research/wave-7-slow-ci.md`, `rust/crates/squeal-daemon/src/service/hooks.rs`, `rust/crates/squeal-daemon/src/service/hooks/native.rs`, `rust/crates/squeal-daemon/src/lifecycle/mod.rs`, `rust/crates/squeal-daemon/tests/service/pin_entry.rs`, `rust/crates/squeal-daemon/tests/hook_process/endings/slow.rs`, `rust/crates/squeal-daemon/tests/hook_process/fixture.rs`.
- **Owned files ONLY:**
  - `rust/crates/squeal-daemon/src/service/hooks/native.rs`
  - `rust/crates/squeal-daemon/src/service/hooks.rs` (only if a helper is needed)
  - `rust/crates/squeal-daemon/tests/service/pin_entry.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/endings/slow.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/fixture.rs`
- **Requirements:**
  1. Red-to-green `R2-S2` proof in `tests/service/pin_entry.rs` (runs under `cargo test -p squeal-daemon --features daemon-allocator --lib`!):
     - Park a real Slow admission, stop Fast Admit **after bind**, and gate its `compare_prior` read before SQL against the first Slow Poll requester resolution in **BOTH orders** with unchanged pins.
     - Prove red `Busy` before the fix, then `PIN_ENTER`/`PIN_WAIT` serialization after the fix.
  2. Fix in `src/service/hooks/native.rs`: route that live Fast `compare_prior` read through `Owner::live_requester` instead of separate `exclusive` (never nested, released before driving). Preserve rechecks, quiescence, deadline, mutation `Busy`, replacement conflict, cancellation, and private/history exclusion.
  3. In `tests/hook_process/endings/slow.rs` and `fixture.rs`:
     - Verify single token rotation, old nonce rejection, one dispatch, and terminal hold; never retry Groups.
     - Triage and fix the `endings::slow::cancelled_by_prompt` CI flake at `endings/slow.rs:113` (`assertion failed: next.stamp != before.stamp && next.turn.idle.is_none()`, likely equal-ms stamp or turn check race; inspect exact cause before touching).
     - Harden `fixture.rs:39` (`CHILDREN.lock()`) so a single panicking test never poisons the static mutex and cascade-fails 66 unrelated tests while still keeping `Family` subreaper exclusion intact.
- **Done when:**
  - `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --all-targets -- -D warnings`.
  - Targeted tests pass on BOTH Node 26.13.0 and 22.19.0 (both `SQUEAL_NODE`/`SQUEAL_PEER_NODE` orders for `hook_process`): `--lib pin_entry`, `--lib slow::`, `--test hook_process -- --ignored endings::slow:: --test-threads=1`.

### Row `032-312`: `032-253` scratch producer metadata (`failure-keys`, `failure-producers`, tier-start `failed-run-loads`, cross-root `flaky-checks`)
- **Role:** Use `/worker`. Shape: slice.
- **Read:** `docs/specifications/032-rust-core/research/wave-10-carried-evidence.md` (Section 2, `032-253`), `docs/specifications/032-rust-core/research/wave-7-producer.md`, `src/core/state/{sink,producers,flaky}.ts`, `src/core/slow/state.ts`, `src/core/scheduler/{store-results,retries}.ts`, `src/core/retry/load.ts`, `rust/crates/squeal-daemon/src/results/**`, `rust/crates/squeal-daemon/src/registration/drive.rs`, `rust/crates/squeal-daemon/src/context/{seed,confirmation,producer}.rs`, `rust/crates/squeal-daemon/src/test_news/{proof,evidence}.rs`, `rust/crates/squeal-states/src/failures/{mod,scratch}.rs`, `rust/crates/squeal-presence/src/host/load.rs`, `rust/crates/squeal-engine/src/assembly/{drive.rs,run.rs,run/flight.rs}`.
- **Owned files ONLY:**
  - `rust/crates/squeal-engine/src/assembly/drive.rs`
  - `rust/crates/squeal-engine/src/assembly/run.rs`
  - `rust/crates/squeal-engine/src/assembly/run/flight.rs`
  - `rust/crates/squeal-engine/tests/assembly/groups.rs`
  - `rust/crates/squeal-daemon/src/results/**`
  - `rust/crates/squeal-daemon/src/registration/drive.rs`
  - `rust/crates/squeal-daemon/src/context/{seed.rs,confirmation.rs,producer.rs}`
  - `rust/crates/squeal-daemon/src/test_news/{proof.rs,evidence.rs}`
  - `rust/crates/squeal-states/src/failures/**`
  - `rust/crates/squeal-daemon/tests/results/mod.rs`
  - `rust/crates/squeal-daemon/tests/context_confirm/mod.rs`
  - `rust/crates/squeal-daemon/tests/context/producer.rs`
  - `rust/crates/squeal-daemon/tests/test_news/proof.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/history/attribution.rs`
- **Requirements:**
  1. Complete `squeal-daemon::results::apply` in ONE Main SQLite transaction matching TS `src/core/state/{sink,producers,flaky}.ts`, `slow/state.ts`, `scheduler/{store-results,retries}.ts`, and `retry/load.ts`:
     - Maintain `failure-keys:<wt>` and `failure-producers:<wt>` (`runId`, `recordedAt`) for accepted failures and applied hits even without a transition; remove non-failing checks; unknown is not a producer; load/retry reads are not producers.
     - Before `Writer::replace` deletes shared results, compare prior by check and key across roots for BOTH `PASS -> FAIL` and `FAIL -> PASS` directions, excluding unresolved preloads. Persist `flaky-checks` flip notes so 011 C5 advice ("failed here, never seen passing" vs flip history) is backed by real producer writes rather than missing notes.
     - Keep independent 1,024-entry bounds by check or run.
  2. Sample nullable one-minute load per CPU at **tier start** outside SQL (`squeal-presence/src/host/load.rs`), carry it from engine `Flight` / `ResultBatch` (or daemon `PendingRun`) to `Captured`, and persist `failed-run-loads` ONLY for failing runs. Never substitute completion-time load or the scheduling default in `status.rs`.
  3. Keep all existing provenance checks (check, key, origin, run, time, revision, commit, fingerprint, intact text, linked replacement stays unknown, not current).
  4. Prove capture vs completion load, transaction rollback, 1,024-entry eviction, same-key cross-root PASS/FAIL flips, replacement between seed and confirmation, exact attribution, and 011 C5 advice in existing binaries (`--test store_and_engine`, `--test hooks_and_settlement`, `--test hook_process -- --ignored history::attribution:: --test-threads=1`, and `squeal-engine --test assembly`).
- **Done when:**
  - `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-states -p squeal-engine -p squeal-daemon --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`.
  - Targeted tests pass on BOTH Node 26.13.0 and 22.19.0 (both Node orders for `hook_process`).

### Row `032-313`: Wave 7 audit/host evidence (oversized policies, Pi synchronous rejection, OpenCode wake races, 500 ms release timing)
- **Role:** Use `/worker`. Shape: slice.
- **Read:** `docs/specifications/032-rust-core/research/wave-10-carried-evidence.md` (Section 2: Oversize, Pi, OpenCode, 500 ms), `docs/specifications/032-rust-core/research/wave-7-host-limit.md`, `rust/crates/squeal-policy/src/file.rs`, `rust/crates/squeal-hooks/src/**`, `rust/crates/squeal-daemon/src/service/hooks/drive/fast/{first,output}.rs`, `rust/crates/squeal-daemon/src/service/hooks/drive/slow/report.rs`, `rust/crates/squeal-daemon/tests/hook_process/history/limits.rs`, `rust/crates/squeal-daemon/tests/service/{fast/envelope,slow/live}.rs`, `rust/crates/squeal-daemon/tests/recorded_stop/tail.rs`, `rust/crates/squeal-daemon/tests/hook_process/{pi.rs,pi/news.rs,opencode.rs,opencode/overtaken.rs,opencode/NOTES.md}`, `rust/shims/{pi,opencode}/**`, `test/helpers/{pi,opencode}.ts`, `test/integration/pi-wake.test.ts`, `test/harness/opencode-wake.test.ts`.
- **Owned files ONLY:**
  - `rust/crates/squeal-hooks/src/**`
  - `rust/crates/squeal-hooks/tests/shell/mod.rs`
  - `rust/crates/squeal-daemon/src/service/hooks/drive/fast/first.rs`
  - `rust/crates/squeal-daemon/src/service/hooks/drive/fast/output.rs`
  - `rust/crates/squeal-daemon/src/service/hooks/drive/slow/report.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/history/limits.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/pi/**` (and `pi.rs`)
  - `rust/crates/squeal-daemon/tests/hook_process/opencode/**` (and `opencode.rs`)
  - `rust/crates/squeal-daemon/tests/service/fast/envelope.rs`
  - `rust/crates/squeal-daemon/tests/service/slow/live.rs`
  - `rust/crates/squeal-daemon/tests/recorded_stop/tail.rs`
  - `rust/shims/pi/**`
  - `rust/shims/opencode/**`
  - `docs/specifications/032-rust-core/research/wave-10b-host-evidence.md` (write exact measured evidence tables for Oversize vs TS 0.1.812, real Pi RPC session, real OpenCode 1.18.35 serve races, and `--release` OpenCode 500 ms timing)
- **Requirements:**
  1. **Oversized policies (no D15 waiver):** Capture matched TS 0.1.812 active & inactive host behavior (Claude, Codex, Antigravity) at and past 8,000 / 9,550 / 10,000 UTF-16 units and at/past the 1 MiB encoded reply/seed boundary (varying escaped bytes and astral surrogate units independently). Fix the real transport mismatch where a small final display (e.g. Codex 8,000 units at 155,000 `w`s) is currently refused with `TooLarge` / zero holds instead of matching TS 0.1.812's bounded display + 1 hold, while keeping bounded transport safety (no unbounded frame cap, no partial seed, no prepayment on refusal, no double clipping; document exact bounded Claude >1 MiB handling clearly if Claude uncut >1 MiB exceeds the 1 MiB socket frame!). Preserve policy-only immediate spend even on lost output and combined hold+delta owed until accepted. Pin in `history/limits.rs`, `fast/envelope.rs`, `slow/live.rs`, `recorded_stop/tail.rs`, and `squeal-hooks/tests/shell/mod.rs`.
  2. **Real Pi synchronous rejection evidence:** Exercise the private Rust shim (`rust/shims/pi/`) against the real installed `@earendil-works/pi-coding-agent` runtime/session (`test/helpers/pi.ts::runPi` pattern with a scripted offline local HTTP provider, isolated temp `HOME`/`TMPDIR`), distinguishing synchronous stale-API throws (votes `false`, handed stays null, debt preserved) from asynchronous `sendCustomMessage` errors, plus fresh positive controls. Add/update deterministic regression coverage in `rust/shims/pi/*.test.mjs` and `tests/hook_process/pi/`.
  3. **Real OpenCode wake/echo/rejection races & `--release` 500 ms timing (do NOT loosen the 500 ms budget):** Exercise the private Rust shim (`rust/shims/opencode/`) against real installed `opencode` (`1.18.35` serve, `test/helpers/opencode.ts::runOpenCode` pattern with scripted offline provider, isolated temp `HOME`/`TMPDIR`): prove message-before-wake-acceptance (leaves server debt), message-after-positive-vote (takes local copy once for same generation), exact echo before & after SDK rejection, and refusal without echo carrying to next main boundary. Build `squeal-dev` with `--release --features daemon-allocator` and measure real OpenCode Stop latency at `waitMs=0` and `waitMs=1500` (recording lookup, answer, verdict, continuation, and any missed deadlines + remaining debt; if shared-host load causes variance, record exact measurements in `research/wave-10b-host-evidence.md` and note whether quiet boat.dev confirmation is needed in Slice 10c-2).
- **Done when:**
  - `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-hooks -p squeal-daemon --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`.
  - All `squeal-hooks` tests, `squeal-daemon` `--lib`, `--test hooks_and_settlement`, `--test hook_process -- --ignored "history::limits::|pi::|opencode::" --test-threads=1`, and `rust/shims/{pi,opencode}/*.test.mjs` pass on BOTH Node 26.13.0 and 22.19.0 (both Node orders for `hook_process`).
  - Complete measured evidence recorded in `docs/specifications/032-rust-core/research/wave-10b-host-evidence.md`.

## Sub-batch 10b-2 (1 focused Codex `gpt-6.3-astra` `high` worker, dispatched after Sub-batch 10b-1 integrates)

### Row `032-314`: Wave 9.5d carried note: real `beside:` concurrent edit dispatch & error/close handling
- **Role:** Use `/worker`. Shape: slice.
- **Read:** `docs/specifications/032-rust-core/research/wave-10-carried-evidence.md` (Section 4), `docs/specifications/032-rust-core/reviews/wave-10a-r6.md` (Next inputs), `src/core/scheduler/tier-pass.ts`, `rust/crates/squeal-scheduler/src/**`, `rust/crates/squeal-engine/src/assembly/**`, `rust/crates/squeal-engine/tests/assembly/remote/routing/passes.rs`.
- **Owned files ONLY:**
  - `rust/crates/squeal-scheduler/src/**`
  - `rust/crates/squeal-engine/src/assembly/**`
  - `rust/crates/squeal-engine/tests/assembly/remote/routing/passes.rs`
  - `rust/crates/squeal-engine/tests/assembly/groups.rs`
- **Requirements:**
  1. Port `src/core/scheduler/tier-pass.ts`'s concurrent edit-beside-a-batch selection into `squeal-scheduler`, and give `squeal-engine` independent flight, cancellation receipt, terminal capture (`DispatchEvidence`), write token, and exact-ack ownership for a concurrent `beside:` edit pass running alongside a held slow/group batch.
  2. Preserve all Wave 10a cancellation & loss-fence invariants on BOTH the held batch AND the concurrent `beside:` pass independently: submit both protocol 1 Stop controllers before waiting, preserve the existing 2 s default grace, capture terminal evidence before `owned.close()`, publish only on exact ack, keep loss fenced without corrupting the sibling pass.
  3. Prove real `beside:` dispatch (not a relabeled group or injected lane!) in `tests/assembly/remote/routing/passes.rs` on BOTH Node 26.13.0 and 22.19.0:
     - Held slow/group batch + eligible edit triggers actual `beside:` lane execution concurrently,
     - `beside:` success publishes independently while the held batch completes cleanly,
     - `beside:` forced pass error returns `End::Crashed` with labeled failure, closes the distinct `beside:` pass PID, leaves no engine problem, keeps the held batch unchanged, and leaves the fast adapter reusable,
     - `beside:` cancellation closes cleanly with real receipt and leaves the held batch / fast adapter intact.
- **Done when:**
  - `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-scheduler -p squeal-engine --all-targets -- -D warnings`.
  - Targeted tests pass on BOTH Node 26.13.0 and 22.19.0: `squeal-scheduler`, `squeal-engine --lib`, `--test assembly`, and ignored `remote::routing::`, `cancel::`, `groups::`, `kit::`.

## R1 Repair (`reviews/wave-10b.md` FAIL on `1c4c923db0`: 2 disjoint parallel Codex `gpt-6.3-astra` `high` workers)

### Repair B1 (`032-310`) + S1 (`032-313`): Scoped idle news hint across launch contention and `envelope.rs` fixture readiness
- **Role:** Use `/worker`. Shape: repair.
- **Read:** `docs/specifications/032-rust-core/reviews/wave-10b.md` (B1 and S1), `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/provider/wait.rs`, `rust/crates/squeal-daemon/src/consumers/idle.rs`, `rust/crates/squeal-daemon/src/service/hooks/drive/idle/history.rs`, `rust/crates/squeal-daemon/tests/hook_process/history/idle.rs`, `rust/crates/squeal-daemon/tests/service/fast/envelope.rs`.
- **Owned files ONLY:**
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/provider/wait.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/history/idle.rs`
  - `rust/crates/squeal-daemon/tests/service/fast/envelope.rs`
- **Fix:**
  1. **B1 (`032-310`):** In `wait.rs`, replace `needs_producer`'s "any file is current/missing/rekeyed" check with a read-only scoped news hint reusing `squeal_daemon::consumers::idle::scoped` planning inputs, distinguishing an eligible wake (admit promptly even if another saved sibling is still running, so an early failure is never hidden behind a long runner!) from a history-only trim (do NOT surrender another still-matching unresolved saved key merely because a quiet/passing sibling settled or moved!). Preserve the original deadline, turn, policy, cancellation, Ready identity checks, one `Stats`, and one `Admit`.
  2. Add the two-file regression in `tests/hook_process/history/idle.rs` (`tierSize: 1`, gated passing `a.test.mjs` beside failing `x.test.mjs` at saved key `K`, crossing the real inotify-held peer launch) proving BOTH completion orders (quiet sibling finishes before launch while failing sibling finishes after launch -> original waiter wakes with exit 2 & expected stderr; early failing sibling wakes promptly while quiet sibling stays held) plus broken stderr leaving `unchanged`.
  3. **S1 (`032-313`):** Stabilize `tests/service/fast/envelope.rs::combined` (both width 8000 and 210_000) so `y.test.mjs` does not race watcher readiness before `h.request(...)` (create `y.test.mjs` before registration or synchronize with a fresh inventory and bound retry ONLY on the definitive pre-mutation `"not ready to request tests"` error, never replaying Groups or a lost reply), keeping all vote and writer assertions intact.
- **Done when:**
  - `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --all-targets -- -D warnings`.
  - Both Node orders (`26.13.0`/`22.19.0` and `22.19.0`/`26.13.0`): `--bin squeal-dev`, `--test hook_protocol`, `--lib -- --ignored fast::live::envelope:: --test-threads=1`, and `--test hook_process -- --ignored history::idle:: --test-threads=1`.

### Repair B2 (`032-314`): Worktree-wide `cancel()` / `exec-begin` hold drains EVERY live flight
- **Role:** Use `/worker`. Shape: repair.
- **Read:** `docs/specifications/032-rust-core/reviews/wave-10b.md` (B2), `rust/crates/squeal-engine/src/assembly/run/flight.rs`, `rust/crates/squeal-engine/src/assembly/drive.rs`, `rust/crates/squeal-engine/tests/assembly/groups.rs`, `rust/crates/squeal-daemon/src/registration/remote/mod.rs`, `rust/crates/squeal-daemon/tests/registration/remote.rs`.
- **Owned files ONLY:**
  - `rust/crates/squeal-engine/src/assembly/run/flight.rs`
  - `rust/crates/squeal-engine/src/assembly/drive.rs` (only if needed)
  - `rust/crates/squeal-engine/tests/assembly/groups.rs`
  - `rust/crates/squeal-daemon/src/registration/remote/mod.rs`
  - `rust/crates/squeal-daemon/tests/registration/remote.rs`
- **Fix:**
  1. Keep `cancel_with(cause)` and `cancel_tier(id, cause)` targeted for independent per-flight cancellation.
  2. Make `WorktreeEngine::cancel()` (used by `registration/remote/mod.rs:102` for `exec-begin` hold drain) submit `CancelCause::Stop` to **EVERY live flight** before waiting, submitting Stop to the second flight even if the first submission returns an error OR if the foreground edit flight is already terminal awaiting ack. Preserve independent receipts, both protocol 1 Stop controllers, the 2-second default grace, capture-before-close, loss fencing, and exact-ack publication on each flight.
  3. Add BOTH:
     - Engine regression in `tests/assembly/groups.rs` keeping both Vitest gates shut, calling `e.hold_until(Some(100_000)); e.cancel().unwrap();`, and proving BOTH flights receive Stop and terminate with `Cancelled`/`Some(Stop)` without releasing either gate (plus variant where foreground edit is already awaiting ack while slow batch is still held).
     - Daemon `exec-begin` hold regression in `squeal-daemon/tests/registration/remote.rs` proving an actual `exec-begin` hold with both concurrent passes gated cancels BOTH and drains `!executing` cleanly without manually releasing either test.
- **Done when:**
  - `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-engine -p squeal-daemon --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`.
  - Both Node 26.13.0 and 22.19.0: `squeal-engine --lib`, `--test assembly`, ignored `groups::`, `cancel::`, `remote::routing::`, `kit::`, and `squeal-daemon --features daemon-allocator --test daemon_service -- --ignored registration::remote:: --test-threads=1` (or matching filter for `tests/registration/remote.rs`).
