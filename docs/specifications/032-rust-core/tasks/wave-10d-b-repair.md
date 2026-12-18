# Wave 10d-B Repair R1: B1 (`032-329` Darwin `mkfifo`) & S1 (`032-330` `peer_git` Entry Availability)

- **Role:** `Use /worker.`
- **Shape:** repair (B1 + S1 from `docs/specifications/032-rust-core/reviews/wave-10d-b.md`).
- **Outcome:** Make `tests/hook_presence/git_stub.rs` compile and run cleanly on both macOS and Linux using checked `Command::new("mkfifo") -m 600` (fixing macOS 26 E0432), and close S1 in `tests/service/fast/peer_git.rs` by proving peer availability during probe entry without reintroducing real-Git timing sensitivity.
- **Starting seams:**
  - Read `docs/specifications/032-rust-core/reviews/wave-10d-b.md` lines 55–88.
  - B1 (`032-329`): `rust/crates/squeal-daemon/tests/hook_presence/git_stub.rs:1-78` (reference precedent: `rust/crates/squeal-lint/tests/lint/pass/sources.rs:98`).
  - S1 (`032-330`): `rust/crates/squeal-daemon/tests/service/fast/peer_git.rs`, `rust/crates/squeal-daemon/src/service/hooks/peer_fast.rs:135-155` (read-only unless a 2-line `#[cfg(test)]` tap at probe entry is needed).
- **Exact Requirements:**
  1. **B1 (`tests/hook_presence/git_stub.rs`):**
     - Remove `rustix::fs::mkfifoat` (and any unused `rustix` imports/modes).
     - Create the FIFO with a checked `Command::new("mkfifo").args(["-m", "600"]).arg(&fifo)` (asserting exit success with clear stderr diagnostics on failure).
     - Keep the reader ready before the marker, the bounded driver, release only on contention, and the never-released timeout-retains-mark negative control.
     - Do NOT skip macOS, add `unsafe` code, change `Cargo.lock`, or extend the 1 s clock.
     - Verify `aarch64-apple-darwin` metadata / portable imports have ZERO Linux-only symbols in `git_stub.rs`!
  2. **S1 (`tests/service/fast/peer_git.rs`):**
     - Keep the deterministic `after_git` reentry gate and single-probe assertions intact.
     - Add an independent bounded check at probe entry (e.g., via a `#[cfg(test)]` hook in `src/service/hooks/peer_fast.rs` right before/during `progress.probe` — authorized narrow seam — or a gated probe-entry test) proving that another peer operation (`Prompt` or `RecordWait`) can still proceed while the probe is executing (catching any future regression that holds peer exclusion around Git), without charging real Git wall-clock time for a scheduling wait!
- **Owned files:**
  - `rust/crates/squeal-daemon/tests/hook_presence/git_stub.rs`
  - `rust/crates/squeal-daemon/tests/service/fast/peer_git.rs`
  - `rust/crates/squeal-daemon/tests/service/fast/peer_clock.rs` (only if needed for S1 probe-entry gate)
  - `rust/crates/squeal-daemon/src/service/hooks/peer_fast.rs` (ONLY if a 2-3 line `#[cfg(test)]` probe-entry tap is needed for S1; zero production behavior change!)
- **Forbidden:** All other files, `rust/Cargo.lock`, `docs/board/**`, `status.md`.
- **Done when:**
  1. Verify `git_stub.rs` has zero Linux-only `rustix::fs::mkfifoat` calls; run `slow_record_cannot_invalidate_fast_during_git`, `git_timeout_retains_mark`, `rowless_first_print_holds_equal_print_holds_second_edit_clears`, and `scoped_git_outside_private_authority_and_legacy_compare_inside_it` >= 50 repeats.
  2. Verify `git_releases_the_peer_and_rechecks_after_the_only_probe` (and the S1 probe-entry peer-availability check + negative control proving it catches a held peer lock) passes >= 50 repeats under default parallel Rust execution.
  3. `export PATH="$HOME/.cargo/bin:$PATH"; cd rust && cargo fmt --check && cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings && cargo clippy --locked --all-targets -- -D warnings` pass cleanly (ignoring only the pre-existing default-only unused `squeal-status` manifest notice if any).
