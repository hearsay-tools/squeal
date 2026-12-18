# Wave 10d-A: Product Defects & High-Severity Rust CI Fixes

Disjoint worker briefs for Wave 10d-A (`032-324`..`032-327`), derived from `@5064`'s read-only forensic report.

## Shared Rules (Every Worker)

- **Role:** `Use /worker.`
- **Toolchain:** `export PATH="$HOME/.cargo/bin:$PATH"` so `cargo` uses `rust/rust-toolchain.toml` (`1.100.1`). Node binaries on host: `$HOME/.nvm/versions/node/v26.13.0/bin/node` and `$HOME/.nvm/versions/node/v22.19.0/bin/node`.
- **Hard Anti-Masking Guardrails:** NEVER add global sleeps, blanket retry loops, reduced test concurrency, weakened assertions, sorted normalized golden outputs, or CI-only production timeouts. Preserve workspace `unsafe_code = "deny"` (local `#[allow(unsafe_code)]` only where genuinely required with a `// SAFETY:` comment), zero new third-party crates in `rust/Cargo.lock`, pure-Rust `rustls`, and zero `squeal-daemon`/`squeal-engine` dependencies in `squeal-cli`. Never touch live user stores, Wave 11 cutover work, `docs/board/**`, or `status.md`. Never run `pnpm run build` or full-suite Vitest.
- **Required Evidence in Final Report:**
  1. Reproducible red failing cut (or deterministic fault-injected proof) BEFORE the fix.
  2. Green fix PLUS negative control proving the underlying invariant still catches real regressions.
  3. >= 50 targeted repeats on the affected test(s) (both Node `26.13.0` -> `22.19.0` and `22.19.0` -> `26.13.0` orders for live/parity tests; normal parallel Rust and serial parity as applicable).
  4. `cargo fmt --check` and `cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings` (or crate-scoped + workspace check).
  5. Exact commit SHAs on your worker branch and changed file list.

---

## Row 032-324: WAL-261 Budgeted Snapshot Recovery (`WAL`, High — Product Defect)

- **Shape:** slice (product fix + regression tests).
- **Outcome:** Add a caller-budgeted snapshot read variant in `squeal-daemon/src/writer/database.rs` that bounds retry of **only pre-callback SQLite extended error `261` (`SQLITE_BUSY_RECOVERY`)** on a fresh connection/transaction, wire it into `src/journal/mod.rs` and `tests/common/engine/journal.rs`, and prove the two-reader recovery cut with negative controls.
- **Starting seam:**
  - `rust/crates/squeal-daemon/src/writer/database.rs:68-146` (`snapshot`, `connect`, `validate`)
  - `rust/crates/squeal-daemon/src/journal/mod.rs:220-261` (`sync`, `check_shared`)
  - `rust/crates/squeal-daemon/tests/common/engine/journal.rs:156-158` (`Repo::read`)
  - Read `src/writer/NOTES.md:85-88`, `src/journal/NOTES.md:26-34`, `src/writer/transaction.rs:14-37,72-77`.
- **Exact Requirements:**
  - After writer rollback drops the connection, two concurrent readers racing WAL-index recovery hit SQLite extended error `261` (`SQLITE_BUSY_RECOVERY`, reproduced 236/2,400 = 9.83% vs 0/2,400 open writer). `journal/mod.rs:220-244` currently escalates this transient to terminal journal failure (`self.failed = true`).
  - Provide a caller-budgeted snapshot API (e.g. `snapshot_budgeted` or `snapshot_until` — keep `snapshot` bare or clearly separate per `writer/NOTES.md:85-88`) for `journal/mod.rs` and `tests/common/engine/journal.rs`.
  - Retry **ONLY pre-callback SQLite extended error `261` (`SQLITE_BUSY_RECOVERY`)** (check `rusqlite::Error::SqliteFailure(ffi::Error { extended_code: ffi::SQLITE_BUSY_RECOVERY, .. }, _)` — never plain `SQLITE_BUSY` 5, `SQLITE_PROTOCOL` 15, `SQLITE_LOCKED` 6, or any error returned by the caller closure `read`).
  - On each retry: drop the `Transaction` and `Connection` completely BEFORE waiting/backoff, then open a fresh connection and transaction.
  - Respect the caller's deadline AND a short local cap (bounded backoff), failing closed on exhaustion with structured error context (store kind, stage, SQLite extended code, attempts, elapsed budget).
  - Preserve writer connection discard after rollback (`src/writer/transaction.rs`). NEVER replay a caller callback (`FnOnce` enforces this at the type level if `read` is only invoked after `connect` + `transaction` + `validate` succeed!), write, vote, or ambiguous commit.
  - Note: SQLite's `BEGIN` (deferred) may not acquire the WAL read mark until the first SQL statement in `validate(&tx)` runs — ensure both `transaction()` and `validate(&tx)` (before `read(&tx)`) are covered by the pre-callback `261` check!
- **Owned files:**
  - `rust/crates/squeal-daemon/src/writer/database.rs`
  - `rust/crates/squeal-daemon/src/writer/database/tests.rs` (or `src/writer/database/tests/**`)
  - `rust/crates/squeal-daemon/src/writer/mod.rs`
  - `rust/crates/squeal-daemon/src/writer/NOTES.md`
  - `rust/crates/squeal-daemon/src/journal/mod.rs`
  - `rust/crates/squeal-daemon/src/journal/NOTES.md`
  - `rust/crates/squeal-daemon/tests/common/engine/journal.rs`
  - `rust/crates/squeal-daemon/tests/writer/**` (if needed)
- **Forbidden (sibling-owned):** `src/socket/**`, `src/launch/**`, `src/service/**`, `src/bin/**`, `tests/hook_process/**`, `tests/registration/**`, `rust/crates/squeal-cli/**`.
- **Done when:**
  1. Red proof: demonstrate two-reader post-rollback `261` failures on bare `writer::snapshot` (e.g., paired barrier probe after `InvalidQuery` rollback, matching `@5064`'s `probe.rs` cut).
  2. Regression tests in writer/journal tests proving:
     - Concurrent two-reader post-rollback recovery succeeds (e.g. >= 1,000 paired rounds with 0 spurious failures) and invokes the `FnOnce` callback **exact 1x** per recovered read.
     - Expired/zero budget on `261` fails closed with stage/code/budget context and invokes callback **0x**.
     - Incompatible scratch schema still fails immediately (no retry).
     - Genuine lock errors (`SQLITE_BUSY` 5, e.g. exclusive/immediate lock or post-callback error) still fail immediately without retrying or replaying the callback.
     - Registration / journal `check_shared` serves snapshots after recovery without marking the journal failed.
  3. >= 50 repeats of `changed_revision_refuses_even_with_identical_keys` and `final_refusal_rolls_back_the_real_pin_and_view` across both Node orders (`26.13.0`/`22.19.0` and `22.19.0`/`26.13.0`), plus `cargo fmt --check`, `cargo clippy`, and writer/journal tests green.

---

## Row 032-325: START Socket Birth Mode, Fixture Barrier & CLEAN Diagnostics (`START` & `CLEAN`, High)

- **Shape:** slice (product socket birth-mode fix + fixture synchronization + cleanup diagnostics).
- **Outcome:** Ensure the daemon Unix socket is private (`0600`) at birth without mutating process-wide umask in threaded code, establish a positive same-incarnation registration barrier in `tests/hook_process/fixture.rs` for successful-start fixtures, and split `cleanupFailures` diagnostics by increment site and error.
- **Starting seam:**
  - `rust/crates/squeal-daemon/src/socket/owner.rs:28-58` (`Owner::bind`)
  - `rust/crates/squeal-daemon/src/scratch/socket.rs:7-32` (`Scratch::socket_path`, `private(&stat, 0o600)`)
  - `rust/crates/squeal-daemon/src/launch/spawn.rs:76-139` and `rust/crates/squeal-daemon/src/bin/squeal-dev.rs:70-92`
  - `rust/crates/squeal-daemon/tests/hook_process/fixture.rs:98-215` (`connect`, `stats`, `bind`)
  - `rust/crates/squeal-daemon/src/service/{registry.rs:132-135,registry/history.rs:120-149,mod.rs:320-335}` (`cleanupFailures`).
- **Exact Requirements:**
  1. **Socket private (`0600`) at publication (product fix):**
     - Currently `Owner::bind` binds `&path` then calls `fs::set_permissions(&path, 0o600)`. Under `umask 002`, a concurrent `Scratch::socket_path` probe sees a non-`0600` socket inode and rejects it (`3/3` in `@5064`'s `listen:delay_exit=30ms` cut).
     - Ensure the socket inode at the published path is ALREADY `0600` before it becomes visible at `scratch.socket()`, working on BOTH Linux and macOS, respecting `sun_path < 104`, NOT breaking `DirBuilder::new().mode(0o700)` directory creation (note: `umask(0o177)` breaks `mkdir` `+x`, and on Linux `bind` under `umask(0o077)` produces `0700`, NOT `0600`!), and NEVER mutating process-wide `umask` in threaded code!
     - Hint: consider binding a short temp socket path inside the private `0700` dir (checking `len < 104`), `chmod`ing it to `0o600` BEFORE `rename` (or `link`/`rename` — verify Linux + macOS semantics for `connect()` on a renamed bound Unix socket!) OR scoping `umask(0o177)` strictly around `bind()` ONLY in single-threaded startup before threads (but note: `Owner::bind` is also called in multi-threaded unit/integration tests!). Temp-bind inside the `0700` socket dir -> `set_permissions(0o600)` -> atomic `rename` into place (with cleanup on error, plus length check `< 104`) works safely in BOTH threaded tests AND standalone daemons on Linux & macOS! Verify carefully that `connect()` works after `rename` of a bound `UnixListener` on Linux and that `Owner::bind` still preserves `AddrInUse` live-socket check and existing unsafe-socket rejection (`tests/socket_owner/**` and `unsafe_socket_silent_listener_and_invalid_root_are_not_absence`).
  2. **Positive same-incarnation registration barrier in `tests/hook_process/fixture.rs` (`START`):**
     - `fixture.rs:145-177` (`Pair::connect`) currently does one `socket::ping` and asserts `Lifecycle::Ready` immediately after a silent `SessionStart` hook exit 0, even though a `SessionStart` hook's 2 s watchdog can exit 0 silently while the launched daemon is still `Starting` (exact `:147` failure in `failure_across_launch_does_not_wait_for_a_quiet_sibling`).
     - Record attempt/root, elapsed phases, native outcome before shell normalization, first lifecycle, PID, incarnation, and active registration in diagnostics on failure.
     - For successful-start fixtures, establish a positive same-incarnation registration barrier (confirming the launched daemon reached `Ready` AND the expected worktree registered on that same incarnation, OR fail with full phase/PID/incarnation diagnostics).
     - **CRITICAL ANTI-MASKING:** Do NOT turn a failed launch or silent watchdog timeout into success by blindly polling `Ready` alone! Keep separate forced-expiry and single-launch/wake proofs (verify `launches.len() == n`, single daemon, no silent failure masked as success).
  3. **Categorized `cleanupFailures` diagnostics (`CLEAN`):**
     - Split `cleanupFailures` in `src/service/registry.rs`, `src/service/registry/history.rs`, and `src/service/mod.rs` by increment site (e.g., temp removal, history fence, periodic consumer expiry, owner exit cleanup) and record the last/categorized error context in `Request::Stats` (keeping existing `"cleanupFailures"` integer sum intact for compatibility while exposing breakdown/diagnostics, and printing the full breakdown in `fixture.rs:186` assertion failure messages).
- **Owned files:**
  - `rust/crates/squeal-daemon/src/socket/owner.rs`
  - `rust/crates/squeal-daemon/src/socket/NOTES.md`
  - `rust/crates/squeal-daemon/src/launch/**`
  - `rust/crates/squeal-daemon/src/bin/squeal-dev.rs`
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/**`
  - `rust/crates/squeal-daemon/src/service/mod.rs`
  - `rust/crates/squeal-daemon/src/service/registry.rs`
  - `rust/crates/squeal-daemon/src/service/registry/history.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/fixture.rs`
  - `rust/crates/squeal-daemon/tests/hook_process/history/**`
  - `rust/crates/squeal-daemon/tests/socket_owner/**`
- **Forbidden (sibling-owned):** `src/writer/**`, `src/journal/**`, `tests/common/engine/journal.rs`, `tests/registration/**`, `rust/crates/squeal-cli/**`.
- **Done when:**
  1. Red proof: reproduce the `umask 002` socket publication window (unsafe mode visible between `bind` and `chmod`) AND the `Starting` race on `connect()`.
  2. Green + negative controls:
     - Concurrent `Scratch::socket_path` observer under `umask 002` NEVER sees a non-`0600` socket at `scratch.socket()` during `Owner::bind`; `connect()` succeeds on the published socket.
     - Negative control: a deliberately unsafe pre-existing socket (e.g. `0644` or `0666`) is STILL rejected by `Scratch::socket_path` and `unsafe_socket_silent_listener_and_invalid_root_are_not_absence`.
     - Negative control: forced launch failure / non-registration STILL fails the fixture barrier (never masked by polling).
     - Categorized `cleanupFailures` unit/service tests prove each increment site is reported distinctly with error context.
  3. >= 50 repeats of `failure_across_launch_does_not_wait_for_a_quiet_sibling` (or targeted `hook_process::history` + `socket_owner` tests; at least 50 total across both Node orders `26.13.0`/`22.19.0` and `22.19.0`/`26.13.0`), plus `cargo fmt --check` and `cargo clippy` green.

---

## Row 032-326: CODE Durable Coverage Evidence (`CODE`, High)

- **Shape:** slice (contract verification + deterministic test fix + shutdown ordering proof).
- **Outcome:** Fix the `proven_coverage:92` race in `rust/crates/squeal-daemon/tests/registration/remote_results.rs` without relaxing any assertion, and verify & document the optional-coverage shutdown contract using the existing before-poll seam.
- **Starting seam:**
  - `rust/crates/squeal-daemon/tests/registration/remote_results.rs:48-126` (`exercise`, `proven_coverage`)
  - Read-only inspection: `rust/crates/squeal-daemon/src/journal/mod.rs:166-198,263-270`, `rust/crates/squeal-daemon/src/registration/drive.rs:55-88`, `rust/crates/squeal-daemon/src/registration/mod.rs:205-220`, `rust/crates/squeal-daemon/tests/registration/mod.rs` (for existing before-poll seam!).
- **Exact Requirements:**
  - In `proven_coverage` (`remote_results.rs:55-92`), the test waits only for Main `known_states` (2 rows) and immediately calls `h.retire(end())`. Because `journal/mod.rs:174-183` forms the `Code` coverage job AFTER collecting Main's committed ticket, `drive.rs` can stop before polling/submitting the `Code` write, leaving 0 rows in `code.sqlite`'s `coverage` table (`50154730619.1`).
  - Inspect `src/journal/mod.rs` and `src/registration/mod.rs` carefully to verify the exact optional-coverage shutdown contract:
    - Once Main commits and `save_coverage` submits the `Code` job, `retire()` fences submitted sidecar writes.
    - If `retire()` interrupts BEFORE `drive` collects Main's ticket and submits the optional `Code` job, pending unsubmitted coverage is intentionally dropped (optional coverage does not block urgent shutdown / Main commit already landed).
  - Document this verified contract clearly in `rust/crates/squeal-daemon/src/registration/NOTES.md` (and note if you discover any genuine defect in `src/journal/` — do NOT edit `src/journal/` since sibling `032-324` owns it; report to coordinator instead if needed).
  - Fix `remote_results.rs`:
    - In the `coverage == "remote"` case, wait for the corresponding coverage commit (and zero coverage drops / non-failed handle) before retiring the owner, keeping ALL exact assertions on `result_key == keys[0].1`, inflated manifest `record["unread"][0] == "repo.mjs"`, `coverage_parts` length > 0, and `coverage == "off"` negative control (`code.is_empty()`).
    - Add a deterministic registration test using the existing before-poll seam gating retirement between Main commit and Code submission, proving both orderings explicitly (retirement before Code submission drops unsubmitted optional coverage cleanly with `!failed`; retirement after Code submission fences and persists the coverage record).
- **Owned files:**
  - `rust/crates/squeal-daemon/tests/registration/remote_results.rs`
  - `rust/crates/squeal-daemon/tests/registration/**`
  - `rust/crates/squeal-daemon/src/registration/NOTES.md`
- **Forbidden (sibling-owned):** `src/writer/**`, `src/journal/**`, `src/socket/**`, `src/launch/**`, `src/service/**`, `src/bin/**`, `tests/common/engine/journal.rs`, `tests/hook_process/**`, `rust/crates/squeal-cli/**`.
- **Done when:**
  1. Red proof: demonstrate via the before-poll seam (between Main commit and Code submission) that retiring immediately upon Main visibility produces 0 coverage rows (`proven_coverage:92` failure mode).
  2. Green + negative controls:
     - `proven_coverage` passes with exact key/manifest/parts assertions AND `coverage == "off"` still asserts `code.is_empty()` (negative control: turning coverage off or tampering key still fails).
     - Deterministic before-poll seam test proves both retirement-before-Code-submission and retirement-after-Code-submission contracts.
  3. >= 50 repeats of `proven_coverage` across both Node orders (`26.13.0`/`22.19.0` and `22.19.0`/`26.13.0`), plus `cargo fmt --check` and `cargo clippy` green.

---

## Row 032-327: POOL Darwin `squeal-cli` Remote Sleep `EINVAL` Fix (`POOL`, High — Product Suspect)

- **Shape:** slice (product transport fix + diagnostics + adversarial tests).
- **Outcome:** Eliminate the Darwin `EINVAL` (errno 22) socket timeout-setter vs peer-close race in `rust/crates/squeal-cli/src/remote/sleep.rs` by switching to deadline-driven nonblocking I/O + `poll()`, add operation/phase/remaining-budget diagnostics, and prove immediate-close, half-close, delayed, fragmented, and timeout cases without ever treating ambiguity as daemon absence or replaying sleep against the provider.
- **Starting seam:**
  - `rust/crates/squeal-cli/src/remote/sleep.rs:67-173` (`ask`, `daemon`)
  - `rust/crates/squeal-cli/tests/remote/pools.rs:139-174` (`daemon_owns_sleep_until_settled_and_only_none_falls_back`)
  - Reference pattern in repo: `rust/crates/squeal-daemon/src/socket/sys.rs` (nonblocking Unix socket + `libc::poll` with deadline).
- **Exact Requirements:**
  - Root cause diagnosis: `sleep.rs:107-115` calls `stream.set_write_timeout(Some(remaining()?))` and then `stream.set_read_timeout(Some(remaining()?))` inside the read loop. In `pools.rs:162`, the peer writes a single newline-terminated JSON line and immediately drops/closes the accepted stream. On macOS 26 (Darwin XNU), calling `setsockopt(SO_RCVTIMEO)` / `setsockopt(SO_SNDTIMEO)` on a Unix domain socket whose peer has already closed returns `EINVAL` (errno 22), failing the read even when the complete reply is already buffered in the kernel receive buffer!
  - Fix `ask()` in `rust/crates/squeal-cli/src/remote/sleep.rs`:
    - Remove `set_write_timeout` and `set_read_timeout` completely.
    - Use nonblocking I/O (`stream.set_nonblocking(true)`) paired with deadline-driven `libc::poll` (one tightly scoped `#[allow(unsafe_code)]` helper with `// SAFETY:` comment, matching `squeal-cli/src/remote/tunnel.rs` and `squeal-cli/src/exec_ssh.rs`; zero new `Cargo.lock` dependencies!).
    - Handle partial writes (`write` loop polling `POLLOUT` on `WouldBlock`, retrying `Interrupted`), partial/fragmented reads (`read` loop polling `POLLIN` on `WouldBlock`, retrying `Interrupted`), and peer close AFTER buffered bytes (always try `read()` to drain buffered bytes on `POLLIN | POLLHUP`, only treating `n == 0` with no `\n` as `"closed without an answer"`!).
    - Preserve nonblocking/bounded `connect` behavior (existing connect thread or nonblocking connect with 2 s budget, still mapping `NotFound`/`ConnectionRefused` ONLY on `connect` to `Ok(None)` — NEVER treat any post-connect write/read/poll/EOF/timeout error as daemon absence `Ok(None)` and NEVER replay a sleep against the provider!).
    - Add clear operation, phase, and remaining-budget diagnostics to I/O error messages (e.g., `connect`, `set_nonblocking`, `write`, `poll_write`, `read`, `poll_read`, raw errno if any, remaining ms) without breaking any existing user-facing contract strings tested by CLI parity or `pools.rs` (check `test/contracts/cli/` to confirm whether any CLI parity test pins `sleep.rs` error strings!).
  - Add thorough tests in `rust/crates/squeal-cli/tests/remote/pools.rs`:
    - Immediate write + immediate close (peer drops stream right after `writeln!`, matching Darwin race).
    - Immediate write + `Shutdown::Write` half-close.
    - Fragmented response (reply written byte-by-byte / chunked across writes before `\n`).
    - Delayed response (within 2 s budget succeeds; beyond 2 s budget fails with timeout error and does NOT invoke provider `sleep` script!).
    - Ambiguous error / premature EOF without `\n` fails with clear phase diagnostic and does NOT fall back to provider `sleep` (negative control!).
    - Keep `daemon_owns_sleep_until_settled_and_only_none_falls_back` intact and unweakened.
- **Owned files:**
  - `rust/crates/squeal-cli/src/remote/sleep.rs`
  - `rust/crates/squeal-cli/tests/remote/pools.rs`
- **Forbidden (sibling-owned):** `rust/crates/squeal-daemon/**`, `rust/crates/squeal-ps/**`, `test/contracts/**`, `rust/Cargo.lock`.
- **Done when:**
  1. Verify whether `test/contracts/cli/` tests any error text from `sleep.rs` (read-only check) and preserve exact parity.
  2. Red/fault proof: demonstrate (or document exact Darwin `setsockopt` vs peer-close mechanism + prove nonblocking `poll` drains buffered bytes after immediate peer close/reset) plus negative controls proving premature EOF / timeout NEVER triggers provider `sleep` fallback (`$HOME/log` absent).
  3. >= 50 repeats of `daemon_owns_sleep_until_settled_and_only_none_falls_back` and all new `pools.rs` tests, `cargo tree -p squeal-cli` confirms zero `squeal-daemon`/`squeal-engine` and zero `openssl`/`native-tls`/`tokio`, `cargo fmt --check`, and `cargo clippy --locked --all-targets -- -D warnings` green.
