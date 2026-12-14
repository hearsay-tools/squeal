# Wave 7q-a repair brief (after `reviews/wave-7q-a.md`)

Base: `cand/032w7qa` (`ac61dff481`) plus `reviews/wave-7q-a.md` and N2 board update.
Worker runs on Codex `gpt-6.3-astra` high (`--runner codex --model gpt-6.3-astra --effort high`).
Use `~/.cargo/bin/cargo` with `-j 2`. Never run `pnpm run build` and never edit `docs/board/`.

## Repair scope (B1 + S1 + N1 from `reviews/wave-7q-a.md`)

- **Role:** Use `/worker`.
- **Shape:** repair.
- **Outcome:** Fix review blocker B1 (`squeal-cli` panic on non-UTF-8 argv), restore review should-fix S1 (cancellation during `private-pair` long first-byte wait with child reap verification), and fix nit N1 (`squeal-daemon/src/socket/native/NOTES.md`).
- **Read:** `docs/specifications/032-rust-core/reviews/wave-7q-a.md`, `rust/crates/squeal-cli/src/main.rs`, `rust/crates/squeal-cli/tests/version.rs`, `rust/crates/squeal-daemon/src/socket/pair.rs`, `rust/crates/squeal-daemon/tests/invocation/slow.rs`, `rust/crates/squeal-daemon/src/socket/native/NOTES.md`.
- **Exact edits:**
  1. **B1 (`squeal-cli/src/main.rs`, `squeal-cli/tests/version.rs`):** In `squeal-cli/src/main.rs`, read arguments via `std::env::args_os().skip(1)` instead of panicking `std::env::args()`. Reject any non-UTF-8 argument cleanly with exit code 2 and a stderr message (and reject unsupported commands like `squeal hook --scratch $'/tmp/\xff' codex session-start` with exit 2, never panic 101). Preserve exact stdout/stderr/exit-code parity for all valid UTF-8 CLI arguments (`--version`, `code`, `status`, `ps`). Add a binary regression test in `squeal-cli/tests/version.rs` using `OsStrExt::from_bytes` passing `["hook", "--scratch", b"/tmp/\xff", "codex", "session-start"]` and asserting exit code 2 (not 101), empty stdout, and non-empty stderr.
  2. **S1 (`squeal-daemon/tests/invocation/slow.rs` or `squeal-daemon/tests/pair.rs`):** Restore coverage lost when `tests/pair/slow_peer.rs` was deleted: add a test with a scripted `private-pair` child that confirms receipt of the request frame, then withholds the first reply byte. Trigger cancellation during that long first-byte wait, assert bounded return (without waiting for the full deadline), no second admission or vote, and verify via `waitpid` (or process check) that the direct child was reaped with no unreaped child remaining.
  3. **N1 (`squeal-daemon/src/socket/native/NOTES.md`):** Update lines 11-13 so it no longer references removed `First::Ready` or `Admit` with null engine for forwarded Slow; replace with the single `ResumeSlow` after a checked redirect and clean child exit, linking to `../NOTES.md`.
- **Ownership:**
  - Own: `rust/crates/squeal-cli/src/main.rs`, `rust/crates/squeal-cli/tests/version.rs`, `rust/crates/squeal-daemon/tests/invocation/slow.rs` (or `rust/crates/squeal-daemon/tests/pair/`), `rust/crates/squeal-daemon/src/socket/native/NOTES.md`.
  - Do NOT edit: `docs/board/**`, `test/contracts/**`, `src/**`.
- **Done when:**
  - `~/.cargo/bin/cargo fmt --check` passes.
  - `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-cli -p squeal-daemon --features squeal-daemon/daemon-allocator --all-targets -- -D warnings` passes (and `squeal-daemon` without `daemon-allocator`).
  - `~/.cargo/bin/cargo test --locked -j 2 -p squeal-cli` passes (including the new non-UTF-8 `squeal hook` exit-2 regression test).
  - `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test invocation --test pair` passes (including the new S1 cancellation-and-reap test).
  - Commit cleanly on your branch and report exact commands and actual counts.
