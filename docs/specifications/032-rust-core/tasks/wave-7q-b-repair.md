# Wave 7q-b repair brief (after `reviews/wave-7q-b.md`)

Base: `cand/032w7qb` (`fba93fb408`) plus `reviews/wave-7q-b.md` (`8c8bd949ac`).
Worker runs on Codex `gpt-6.3-astra` high (`--runner codex --model gpt-6.3-astra --effort high`).
Use `~/.cargo/bin/cargo` with `-j 2`. Never run `pnpm run build` and never edit `docs/board/`.

## Repair scope (B1 + B2 + S2 + N1 from `reviews/wave-7q-b.md`)

- **Role:** Use `/worker`.
- **Shape:** repair.
- **Outcome:** Fix review blockers B1 (`service/private.rs:278-279` settlement side error converter bypass) and B2 (`tests/hook_presence/legacy.rs` repeat `ServerGuard::acquire` fork isolation inside merged `hooks_and_settlement`), plus S2 (`service/hooks/drive/NOTES.md`) and N1 (stale Cargo test target names in daemon `NOTES.md`).
- **Read:** `docs/specifications/032-rust-core/reviews/wave-7q-b.md`, `rust/crates/squeal-daemon/src/service/private.rs`, `rust/crates/squeal-daemon/src/service/hooks/drive/effects.rs`, `rust/crates/squeal-daemon/tests/common/isolation.rs`, `rust/crates/squeal-daemon/tests/hooks_and_settlement.rs`, `rust/crates/squeal-daemon/tests/hook_presence/{legacy.rs,marks.rs}`.
- **Exact edits:**
  1. **B1 (`src/service/private.rs`, `src/service/hooks/drive/effects.rs`):** Replace `side.map_err(|_| Refusal::Unavailable)?` at `service/private.rs:278-279` with `side?` (or a shared typed side-result helper with `committed`), so `settlement::Error` uses the sole `From<settlement::Error> for Refusal` impl across all of `service/`. Audit `PrivateError::Settlement` separately from departure and I/O (preserve private transport contracts and confirmed guarded End miss as `Applied::Moved`). Add focused unit tests covering definite side `RolledBack` -> `Refusal::Failed` and `Ok(false)` (superseded, not failure) in both live and private routes.
  2. **B2 (`tests/hooks_and_settlement.rs`, `tests/hook_presence/{legacy.rs,marks.rs}`, plus audit across merged binaries):** Wire `tests/common/isolation.rs::run_exact` into `tests/hooks_and_settlement.rs` and isolate all repeat `ServerGuard::acquire` tests in `tests/hook_presence/legacy.rs` and `tests/hook_presence/marks.rs` before fixture setup (preserving required child environment). Audit all other merged integration test modules (`hooks_and_settlement`, `store_and_engine`, `daemon_service`, `hook_protocol`) for any other repeat `ServerGuard::acquire` fixture that drops and reacquires the guard in a binary containing fork-spawning tests, and isolate them with `run_exact` too! Keep real contention tests, deadlines, and production locking completely intact. Never add retry loops or weaken locks. Preserve the exact test count (1,244 total + any new B1 unit tests).
  3. **S2 (`src/service/hooks/drive/NOTES.md`):** Update lines 15-18 and 67-70 to reference `step.entry()` fields and the stamped path (`fast/decide.rs`, `effects.rs`) instead of removed `step.harness()`, `step.handed()`, `step.clock()` and unmarked departure.
  4. **N1 (`src/{invocation,registration,service,socket,launch,bin/squeal_dev/hook}/NOTES.md`):** Replace stale removed Cargo `--test` target names at lines 142, 131, 147, 125/189, 71, and 111 respectively with the new consolidated `--test <group> -- <module>::` commands (keeping the user-bus probe opt-in).
- **Done when:**
  - `grep -rn 'map_err.*Unavailable' rust/crates/squeal-daemon/src/service/` shows no bypass of `From<settlement::Error> for Refusal`.
  - `~/.cargo/bin/cargo fmt --check` passes.
  - `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-daemon --all-targets -- -D warnings` and with `--features daemon-allocator` both pass.
  - `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test hooks_and_settlement` passes (including running parallel at default threads, proving `hook_presence::marks::legacy` isolation works cleanly!).
  - `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --lib -- service::private:: service::hooks::drive::effects::` passes (including the new B1 side `RolledBack` and `Ok(false)` tests).
  - Commit cleanly on your branch and report exact commands, counts, and audit findings.
