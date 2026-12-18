# Wave 10d-A Repair R1: B1 (`032-325` Post-Prepare Watchdog Completion Proof)

- **Role:** `Use /worker.`
- **Shape:** repair (single blocker from `docs/specifications/032-rust-core/reviews/wave-10d-a.md`, B1).
- **Outcome:** Require a distinct final completion datagram emitted AFTER `invocation::stdio` returns and its watchdog timer has been disarmed, within the original 2 s hook deadline, so a late watchdog `_exit(0)` after `joined` + `silent`/`prepared` can NEVER pass as a successful start.
- **Starting seam:**
  - Read `docs/specifications/032-rust-core/reviews/wave-10d-a.md` lines 94–155 (exact B1 root cause + `strace` reproduction).
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/mod.rs` (where `invocation::stdio` runs and returns / watchdog disarms)
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/provider.rs:139-151`
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/NOTES.md`
  - `rust/crates/squeal-daemon/tests/hook_process/fixture.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/history/start.rs`
- **Exact Requirements:**
  1. Keep the existing `joined` and `prepared`/`silent` diagnostics intact.
  2. Emit a distinct final completion datagram from the same probe **AFTER** `invocation::stdio` returns and its watchdog timer has been disarmed (distinguishing `Miss` / error from intentional silence or output, and preserving deliberate broken-output cases).
  3. In `tests/hook_process/history/start.rs` & `fixture.rs`, require that matching final completion datagram (same PID/incarnation/root, non-`Miss` outcome, within the original 2 s hook deadline) in addition to `joined`, `Ready`, and active `Stats`. Reject missing, late, `Miss`, or mismatched completion even when the daemon is `Ready` and `Stats` shows the root active.
  4. Do NOT retry the hook, `Register`, or any vote. Preserve the 2 s hook deadline, separate 10 s observation bound, and original incarnation.
  5. Add an automated negative control test in `tests/hook_process/history/start.rs` covering expiry after the second (`silent`/`prepared`) message (before final completion), proving the fixture rejects it even with `Ready` + active `Stats`.
- **Owned files:**
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/**`
  - `rust/crates/squeal-daemon/tests/hook_process/fixture.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/history/start.rs`
- **Forbidden:** Do NOT touch `032-324` (`src/writer/**`, `src/journal/**`), `032-326` (`tests/registration/**`), `032-327` (`squeal-cli/**`), `src/socket/**`, `src/service/**`, `rust/Cargo.lock`, `docs/board/**`, or `status.md`.
- **Done when:**
  1. Re-run the reviewer's exact `strace` `N=1` and `N=2` late-watchdog cut on the fixed binary and prove BOTH `N=1` AND `N=2` now FAIL the startup fixture (zero masked watchdog passes!).
  2. All startup tests (`fixture::start::`, `failure_across_launch_does_not_wait_for_a_quiet_sibling`, and the new post-prepare expiry negative control) pass across both Node orders (`26.13.0`/`22.19.0` and `22.19.0`/`26.13.0`), with >= 50 repeats of `failure_across_launch_does_not_wait_for_a_quiet_sibling` + startup controls (at least 25 per Node order).
  3. `export PATH="$HOME/.cargo/bin:$PATH"; cd rust && cargo fmt --check && cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings` pass cleanly.
