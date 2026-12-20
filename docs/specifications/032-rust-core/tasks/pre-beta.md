# Spec 032 Pre-Beta Hardening Brief

Base: `origin/main` (`d895f61a81facdb13051c5d9310df6c4088a2faf`).
Goal: close the two non-blocking Wave 11c `install.sh` follow-ups (`reviews/wave-11c-r11.md` S1 and registration-row note) and the `ubuntu-24.04` flake (`status_at::live::join_pending_does_not_repeat` from CI run `50578843601`) before cutting `release/0.2.0-beta.1`.

Hard boundaries:
- Keep `package.json` and `install.sh` `SQUEAL_VERSION` at `0.1.812` (no version bump on `main`).
- Keep `unsafe_code = "deny"`, pure-Rust `rustls`, frozen v1 SQLite schemas, and `KEY_FORMAT_VERSION = 21`.
- Never write to real user directories (`~/.claude`, `~/.codex`, `~/.pi`, `~/.gemini`, `~/.local/bin`, `~/.local/share/squeal`, `~/.local/state/squeal`).
- Never run `pnpm run build` or full Vitest in a worker worktree.

## Row PB-1: `install.sh` Darwin per-PID probe guard + registration-row validation

- **Shape:** slice
- **Read:** `docs/vision.md`, `docs/styleguide.md`, `docs/specifications/032-rust-core/reviews/wave-11c-r11.md` (S1 and final note), `install.sh:934-1180`, `rust/crates/squeal-daemon/src/launch/mod.rs:136-184`, `test/cli/install-sh-rust.test.ts`.
- **Owns:** `install.sh`, `test/cli/install-sh-rust.test.ts`.
- **Leave alone:** `rust/**`, `package.json`, `plugins/**`.
- **Starting seam:** `install.sh:1020-1075` (Darwin per-PID `ps`/`lsof` probes) and `install.sh:1139-1146` (`stats.rows` validation).
- **Requirements:**
  1. On `!linux` (Darwin), whenever a per-PID `ps` or `/usr/sbin/lsof` probe fails inside `probe(pid, args)` (including `comm=`, `args=`, `eww command=`, `-Fn`, and `-d cwd -Fn`), skip that PID ONLY after positively establishing `!alive(pid)` (`kill(pid, 0)` returns `ESRCH`). Keep every failure for a still-live PID strictly fatal (fail closed, refusing cutover). Ensure the `try/catch` around relative-root `cwd` lookup does not swallow an `ESRCH` from a vanished PID, nor hide a live-PID `lsof` error.
  2. Mirror `launch::registration_state` (`rust/crates/squeal-daemon/src/launch/mod.rs:139-175`) when validating `stats.rows` in `install.sh:1139-1146`:
     - `worktree`: lowercase 16-char hex (`/^[0-9a-f]{16}$/`), unique across rows, matching one canonical clone worktree.
     - `phase`: must be `'starting'`, `'active'`, `'retiring'`, or `'quarantined'`.
     - If `phase === 'starting'`, `row.registration === null`.
     - Otherwise (`active`/`retiring`/`quarantined`), `row.registration` must be a lowercase 32-char hex string (`/^[0-9a-f]{32}$/`) and unique across all rows.
  3. Add targeted regression tests in `test/cli/install-sh-rust.test.ts` covering:
     - Darwin per-PID `ps`/`lsof` error on a live PID (fails closed, no publication).
     - Darwin per-PID `ps`/`lsof` error on an exited PID where `!alive(pid)` (skips cleanly).
     - Registration-row validation: invalid `phase`, malformed/non-hex/wrong-length registration token, duplicate registration token, non-null registration on `starting`, and valid `starting`/`active`/`retiring`/`quarantined` rows.
- **Done when:** `sh -n install.sh`, `pnpm run lint`, `pnpm run typecheck`, and `pnpm exec vitest run test/cli/install-sh-rust.test.ts test/cli/install-sh.test.ts test/cli/install-sh-uninstall.test.ts` pass on both Node 26.13.0 and Node 22.19.0. Commit cleanly.
- **Role:** Use `/worker`.

## Row PB-2: Fix `status_at::live::join_pending_does_not_repeat` Ubuntu CI flake

- **Shape:** repair
- **Read:** `docs/vision.md`, `docs/styleguide.md`, `rust/crates/squeal-cli/tests/status_at/mod.rs`, `rust/crates/squeal-cli/tests/status_at/live.rs:105-197`, `rust/crates/squeal-cli/src/status_at/active.rs`, `rust/crates/squeal-cli/src/status_at/queue.rs`, and the TS reference under `src/cli/status-at/`.
- **Owns:** `rust/crates/squeal-cli/tests/status_at/**` (and `rust/crates/squeal-cli/src/status_at/**` only if a real product root cause is proven).
- **Leave alone:** `install.sh`, `test/cli/**`, `package.json`, `plugins/**`.
- **Failure evidence (CI run `50578843601`, `Cargo (ubuntu-24.04)`):**
  - Panicked at `crates/squeal-cli/tests/status_at/mod.rs:46` (`assert_eq!(rust, run(true))`) in `status_at::live::join_pending_does_not_repeat`.
  - Outputs 2, 3, and 4 (`pending`, `estimate`, `join`) matched byte-for-byte.
  - Output 1 (`first = status --at=HEAD~1 --run --wait=8000 --json`) diverged ONLY on `now`: Rust reported `now: { files: 1, reached: true, known: 0, running: 1 }` (`files[0].now.state = "no result", pending = "running"`), while TS reported `now: { files: 1, reached: true, known: 1, running: 0 }` (`files[0].now.state = "fail"`).
- **Requirements:**
  1. Identify the exact root cause comparing Rust vs TS (`r.start(false)` vs `r.start(true)`, `active.rs` `commit()`-before-`now.enqueue()` ordering vs TS, and the `--wait=8000` / 6s `bound` timing budget under load).
  2. Fix the root cause cleanly without weakening any parity assertions or removing load/estimate checks.
- **Done when:** `cargo test -p squeal-cli --test cli status_at` passes (including repeated runs of `status_at::live::join_pending_does_not_repeat` under concurrent load), `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo fmt --check` pass. Commit cleanly.
- **Role:** Use `/worker`.
