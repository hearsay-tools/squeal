# Wave 7q-a briefs: Approved drop candidates D1, D2 and D3

Base: `origin/main` (`73b71c8fe9`) plus the docs commit recording `quality/2026-12-5.md` and `status.md`.
All workers run on Codex `gpt-6.3-astra` high (`--runner codex --model gpt-6.3-astra --effort high`).
Use `~/.cargo/bin/cargo` with `-j 2` on this shared host. Never run `pnpm run build` in a worker tree.
Follow `docs/styleguide.md`, `docs/specifications/032-rust-core/spec.md` (especially D15), and `docs/specifications/032-rust-core/quality/2026-12-5.md`.

---

## Row 032-267: D1 - Drop cryptographic two-leg Slow observer transfer protocol

- **Role:** Use `/worker`.
- **Shape:** slice (subtraction + D15 simplification).
- **Outcome:** Remove the cryptographic two-leg Slow observer transfer protocol (~38 `.rs` files, ~7,880 LOC) and replace it under D15 with simple Slow resume from `started_ms` + `RecordWait` on the Ready daemon.
- **Read:** `docs/specifications/032-rust-core/spec.md` (D15), `docs/specifications/032-rust-core/quality/2026-12-5.md` (Drop candidate D1), `docs/specifications/032-rust-core/status.md`, and `rust/crates/squeal-daemon/src/invocation/native/mod.rs`.
- **Starting seam:** Start by removing the observer modules from `rust/crates/squeal-daemon/src/lib.rs` (`observer_data`, `observer_proof`, `observer_time`) and deleting `observer_data*`, `observer_proof.rs`, `observer_time*`, `settlement/observer*`, `socket/message/transfer*`, `socket/pair/slow*`, `service/private/slow.rs`, `service/hooks/transfer*`, `service/hooks/observations/restore.rs`, `service/hooks/drive/slow/observer.rs`, plus their tests (`tests/observer_pair.rs`, `tests/pair/private_{slow,finish,arrival,forward}.rs`, `tests/settlement/observer*`). Remove Tags 13/14 from `socket/message/mod.rs`, `socket::pair::slow::ENTRY` from `src/bin/squeal-dev.rs`, and `dev.observer` slot handling.
- **D15 replacement:** In `invocation/native/mod.rs` and `service/hooks/drive/slow/`, remove `observe()` / `socket::pair::slow::start`. When an unguarded `StopSlow` arrives on `Target::Absent`, drive it through the ordinary private pair / Slow flow without transfer proofs or observer slots; if a Ready daemon takes over mid-wait, resume Slow cleanly on the Ready daemon from the original `started_ms` + `RecordWait` (preserving original deadline, owner, generation, turn, and no duplicate mutation on ambiguous reply). Keep all non-observer Slow behavior, `RecordWait`, `Groups` dispatch, cancellation, and `StopSlow` delivery intact. Keep `service/hooks/drive/slow/` and `tests/service/slow/` / `tests/hook_process/` tests updated for the simplified D15 behavior (and add/keep a focused test proving Slow resume from `started_ms` + `RecordWait` on Ready takeover).
- **Ownership:**
  - Own: `rust/crates/squeal-daemon/src/{lib.rs,observer_data*,observer_proof.rs,observer_time*,settlement/**,socket/message/**,socket/pair/**,service/private/**,service/hooks/**,invocation/native/**}`, `rust/crates/squeal-daemon/src/bin/squeal-dev.rs` (only removing the `socket::pair::slow::ENTRY` match arm), and `rust/crates/squeal-daemon/tests/{observer_pair.rs,pair/**,settlement/**,service/slow/**,socket/**,hook_process/**}` (only lines referencing observer/transfer/slow-pair; do NOT change `SQUEAL_BIN` or `hook --scratch` invocation in `hook_process/`).
  - Do NOT edit: `rust/crates/squeal-cli/**`, `rust/crates/squeal-hooks/**`, `rust/crates/squeal-daemon/src/invocation/mod.rs` (owned by D3), `rust/crates/squeal-daemon/tests/{recorded_stop,stop_text}/**` (owned by D3), `docs/board/**`, `test/contracts/**`.
- **Done when:**
  - `grep -rn 'observer_data\|observer_proof\|observer_time\|dev\.observer\|boot_id\|ns/time\|pair::slow' rust/crates/squeal-daemon/` returns nothing.
  - `~/.cargo/bin/cargo fmt --check` passes.
  - `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-daemon --all-targets -- -D warnings` and with `--features daemon-allocator` both pass.
  - Affected daemon unit tests (`--lib`) and integration tests (`--test socket`, `--test settlement`, `--test pair`, `--test service`) pass, including a test proving Slow resume from `started_ms` + `RecordWait` on Ready daemon takeover.
  - Report exact commands, actual counts, any D15 behavioral note, and file/LOC delta in your final message.

---

## Row 032-268: D2 - Move `hook --scratch` and `fixture.rs` out of `squeal-cli` into `squeal-dev`

- **Role:** Use `/worker`.
- **Shape:** slice (crate boundary cleanup).
- **Outcome:** Move dev-only `squeal hook --scratch` and synthetic `fixture.rs` out of the shipping `squeal` CLI binary (`squeal-cli`) into `squeal-dev` (`squeal-daemon`), so `squeal-cli/Cargo.toml` drops its unconditional dependency on `squeal-daemon`, `squeal-hooks`, and `squeal-worktree`.
- **Read:** `docs/specifications/032-rust-core/spec.md` (D1, D10, D15), `docs/specifications/032-rust-core/quality/2026-12-5.md` (Drop candidate D2), `rust/crates/squeal-cli/Cargo.toml`, `rust/crates/squeal-cli/src/main.rs`, `rust/crates/squeal-cli/src/hook/NOTES.md`, `rust/crates/squeal-daemon/src/bin/squeal-dev.rs`.
- **Starting seam:**
  1. Move `rust/crates/squeal-cli/src/hook/` into `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/` (or a private bin-only module tree under `rust/crates/squeal-daemon/src/bin/`; keep `squeal-daemon`'s library surface clean and do not expose `fixture.rs` as library `pub`). Wire `Some("hook") => return ExitCode::from(hook::run(origin, args).unwrap_or(0))` early in `rust/crates/squeal-daemon/src/bin/squeal-dev.rs` before the `panic::set_hook` / JSON command path (preserving the exact `squeal-dev hook --scratch ...` stdin/stdout/stderr/exit behavior and `--scratch` flag). Check whether `squeal-daemon/Cargo.toml` needs any dependency that `hook/` used (e.g. `libc` or `squeal-worktree`; verify whether already present and keep `Cargo.lock` updated if needed).
  2. Remove `mod hook;` and the `"hook"` dispatch in `rust/crates/squeal-cli/src/main.rs`. Remove `squeal-daemon`, `squeal-hooks`, and `squeal-worktree` from `rust/crates/squeal-cli/Cargo.toml`. Update `rust/Cargo.lock` if Cargo changes it.
  3. Move `rust/crates/squeal-cli/tests/hook.rs` and `rust/crates/squeal-cli/tests/hook/` into `rust/crates/squeal-daemon/tests/dev_hook.rs` + `rust/crates/squeal-daemon/tests/dev_hook/`, invoking `env!("CARGO_BIN_EXE_squeal-dev")` instead of `squeal`. Add a unit test in `squeal-cli/src/main.rs` asserting `squeal hook` exits 2 (refused as not in this build).
  4. Update `rust/crates/squeal-daemon/tests/hook_process/fixture.rs` and `rust/crates/squeal-daemon/tests/hook_process/history/idle.rs` to invoke `DEV` (`env!("CARGO_BIN_EXE_squeal-dev")`) with `args(["hook", "--scratch"])` instead of `SQUEAL_BIN` (while keeping `SQUEAL_BIN` `--version` check only if still needed, or dropping the unused `SQUEAL_BIN` requirement from `hook_process` since `hook_process` now invokes `squeal-dev` directly. Check `.github/workflows/rust-parity.yml` too: if `hook_process` no longer needs `SQUEAL_BIN`, document it; leaving `SQUEAL_BIN` env var harmless in `rust-parity.yml` is fine).
  5. Note: sibling D1 (032-267) deletes line 34 (`socket::pair::slow::ENTRY`) in `squeal-dev.rs`. Do NOT touch that line or anything under `observer_*` / `pair::slow` / `service/` / `socket/`. Only add the `"hook"` dispatch arm and moved module declarations in `squeal-dev.rs`.
- **Ownership:**
  - Own: `rust/crates/squeal-cli/**`, `rust/crates/squeal-daemon/Cargo.toml` (only if `dev_hook` needs an existing workspace dep), `rust/crates/squeal-daemon/src/bin/**`, `rust/crates/squeal-daemon/tests/dev_hook*`, `rust/crates/squeal-daemon/tests/hook_process/{fixture.rs,history/idle.rs}`, `rust/Cargo.lock`.
  - Do NOT edit: `rust/crates/squeal-hooks/**`, `rust/crates/squeal-daemon/src/{lib.rs,observer_*,settlement/**,socket/**,service/**,invocation/**}`, `docs/board/**`, `test/contracts/**`.
- **Done when:**
  - `rust/crates/squeal-cli/Cargo.toml` does not depend on `squeal-daemon`, `squeal-hooks`, or `squeal-worktree`.
  - `~/.cargo/bin/cargo fmt --check` passes.
  - `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-cli -p squeal-daemon --features squeal-daemon/daemon-allocator --all-targets -- -D warnings` passes (also check `squeal-daemon` without `daemon-allocator`).
  - `~/.cargo/bin/cargo test --locked -j 2 -p squeal-cli` passes.
  - `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test dev_hook` passes (and verify `hook_process` compiles cleanly and a non-ignored or representative ignored test passes if Node is set).
  - Report exact commands, actual results, and `squeal-cli` binary/dependency reduction.

---

## Row 032-269: D3 - Drop dead TS `withContext` replay scaffolding in `squeal-hooks/src/shell/`

- **Role:** Use `/worker`.
- **Shape:** slice (dead-code subtraction).
- **Outcome:** Delete `rust/crates/squeal-hooks/src/shell/decision.rs`, remove no-op `Port::{close,sent}` and `context_fault` callback ordering from `squeal-hooks/src/shell/mod.rs` and its daemon/test impls, and remove the 9 unread `Input` fields from `squeal-hooks/src/shell/input.rs`, keeping full behavioral shell parity assertions against `test/contracts/hooks-shell/cases.jsonl`.
- **Read:** `docs/specifications/032-rust-core/spec.md` (D15), `docs/specifications/032-rust-core/quality/2026-12-5.md` (Drop candidate D3), `rust/crates/squeal-hooks/src/shell/{mod.rs,decision.rs,input.rs}`, `rust/crates/squeal-hooks/tests/shell/mod.rs`, `test/contracts/hooks-shell/README.md`.
- **Starting seam:**
  1. Delete `rust/crates/squeal-hooks/src/shell/decision.rs` and remove `mod decision;` + `pub use decision::{Decisions, Stop, Tool};` from `squeal-hooks/src/shell/mod.rs` (check if `Text` or anything else in `decision.rs` has live callers; relocate if genuinely used, delete if dead).
  2. Remove `fn close(&mut self);` and `fn sent(&mut self);` from `Port` in `squeal-hooks/src/shell/mod.rs`, simplify `settle()` / `context_fault` callback ordering that only existed to sequence `close`/`sent`, and remove the empty no-op `fn close` / `fn sent` impls in `rust/crates/squeal-daemon/src/invocation/mod.rs`, `rust/crates/squeal-daemon/tests/recorded_stop/tail.rs`, and `rust/crates/squeal-daemon/tests/stop_text/envelope.rs`.
  3. Drop the 9 unread `Input` fields in `rust/crates/squeal-hooks/src/shell/input.rs` (`cwd`, `agent_type`, `turn`, `tool`, `command`, `tools`, `active`, `source`, `transcript`). Double-check every caller across the workspace so nothing live breaks (keep any field that is actually read in production code, and report if any of the 9 turned out to have a real reader).
  4. Update `rust/crates/squeal-hooks/tests/shell/**` to stop asserting the internal `withContext` `close`/`sent` trace order while keeping all behavioral assertions on normalized `Event`, root mutations (`remember`/`forget`/`locate`), stdout/stderr bytes, exit code, and `verdict` against `test/contracts/hooks-shell/cases.jsonl`. Do NOT modify `test/contracts/hooks-shell/cases.jsonl` unless strictly required (leaving the TS oracle contract file untouched keeps TS CI untouched).
- **Ownership:**
  - Own: `rust/crates/squeal-hooks/src/shell/**`, `rust/crates/squeal-hooks/tests/shell/**`, `rust/crates/squeal-daemon/src/invocation/mod.rs` (only removing `fn close` / `fn sent`), `rust/crates/squeal-daemon/tests/recorded_stop/tail.rs` (only removing `fn close` / `fn sent`), `rust/crates/squeal-daemon/tests/stop_text/envelope.rs` (only removing `fn close` / `fn sent`).
  - Do NOT edit: `rust/crates/squeal-cli/**`, `rust/crates/squeal-daemon/src/{observer_*,settlement/**,socket/**,service/**,invocation/native/**,bin/**}`, `docs/board/**`.
- **Done when:**
  - `rust/crates/squeal-hooks/src/shell/decision.rs` is deleted and `Port` has no `close`/`sent`.
  - `~/.cargo/bin/cargo fmt --check` passes.
  - `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-hooks -p squeal-daemon --all-targets -- -D warnings` passes.
  - `~/.cargo/bin/cargo test --locked -j 2 -p squeal-hooks` passes (all behavioral cases in `cases.jsonl` still asserted and passing) and `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --test recorded_stop --test stop_text` passes.
  - Report exact commands, actual test counts, and LOC delta.
