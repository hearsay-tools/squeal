# Wave 11a-4: Standalone `status --at <commit>` and `squeal-dev` Retirement (`D4`) + `SQUEAL_BIN` Verification

Spec: `docs/specifications/032-rust-core/spec.md` (D3, D4, D6, D12 Wave 11, D15) and `docs/decisions/0006-rust-core-rewrite.md`.
Base commit: `4a5da459c4d5b109fb274acd367e508bbab93bda` (after Wave 11a-3 landed `032-57` and `032-338..340` on `origin/main`).
Coordinator: `615185f1` (`@6161`).

## Hard Rules (apply to all rows)

1. **Zero `unsafe`**, keep `unsafe_code = "deny"` and pure-Rust `rustls` (zero `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, `hyper`). No new third-party crates in `Cargo.lock` without explicit coordinator approval.
2. **Frozen formats (ADR 0006 D5, Spec 032 D3):** ZERO changes to SQLite schemas (`store.sqlite`, `code.sqlite`, `lint.sqlite`), `KEY_FORMAT_VERSION`, or JS runner-host wire protocol. Existing TypeScript `src/` and `plugins/*/dist/` stay untouched (zero `src/` edits, zero version bump).
3. **Never touch live user stores or harnesses** (`~/.claude`, `~/.codex`, `~/.pi`, `~/.gemini`, `~/.local/bin`, `~/.local/share/squeal`, `~/.local/state/squeal`). Every test uses isolated `HOME`, `TMPDIR`, `XDG_RUNTIME_DIR`, and `GIT_NO_REPLACE_OBJECTS=1`.
4. **Never write absolute host home paths or recorded agent session log lines** (avoid putting those two transcript keys on the same line; `pnpm run check:private`).
5. **Dual-Node verification:** Run targeted tests on BOTH Node `26.13.0` (`PATH=$HOME/.nvm/versions/node/v26.13.0/bin:$PATH`) and Node `22.19.0` (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`). Do NOT run full Vitest suites locally (`AGENTS.md`); do NOT use `boat.dev`.
6. **File ownership is strictly disjoint.** Ask the coordinator via `hsq message request` before touching any file outside your row's listed ownership.
7. **Apply D15 pragmatic calibration:** match TypeScript behavior, exit codes, JSON shapes, safety invariants, and live comparison semantics without bloating code on synthetic JS-only prose edge cases.

---

## Row `032-341`: Standalone `status --at <commit>` command

### Goal
Port `squeal status --at <commit> [<path>...] [--run [--all-missing]] [--wait [<ms>]] [--full] [--json]` into the shipping `squeal` binary so it matches TypeScript's `src/cli/status-at*.ts` behavior, commit comparison semantics, exit codes, JSON schema, and detached commit-daemon / worktree lifecycle (including clean cleanup on completion/error and `squeal stop --at <commit>` interoperability).

### Reference Implementation
Read the TypeScript source of truth under `src/cli/status-at*.ts` (`status-at.ts`, `status-at-refs.ts`, `status-at-dirty.ts`, `status-at-commit*.ts`, `status-at-daemons.ts`, `status-at-estimate*.ts`, `status-at-idle.ts`, `status-at-join.ts`, `status-at-next.ts`, `status-at-now*.ts`, `status-at-queue.ts`, `status-at-report*.ts`, `status-at-run*.ts`, `status-at-call*.ts`, `status-at-start.ts`, `status-at-after.ts`, `status-at-assemble.ts`) and TypeScript tests under `test/cli/status-at*.test.ts` / `test/e2e/at-commit-kit.ts` / `test/e2e/status-at*.test.ts`.

### Owned Files
- `rust/crates/squeal-cli/src/status_at/**` (new modules)
- `rust/crates/squeal-cli/src/status.rs` (wire `--at` flag dispatch cleanly before `status_wait`)
- `rust/crates/squeal-cli/src/status_wait/args.rs` (only if needed to remove any obsolete `--at` rejection/guard)
- `rust/crates/squeal-cli/src/main.rs` (`mod status_at;` declaration only)
- `rust/crates/squeal-cli/tests/status_at/**` (new integration & differential tests)
- `rust/crates/squeal-cli/tests/cli.rs` (`mod status_at;` declaration only)

### Requirements
1. **CLI parsing & flag validation:** Match TypeScript's `status --at <commit>` flags (`--at <ref>`, optional `<path>...`, `--run`, `--all-missing`, `--wait [<ms>]`, `--full`, `--json`, `--notes` if accepted/rejected per TS). Reject invalid combinations (e.g., `--all-missing` without `--run`, missing commit arg, unresolvable ref, conflicting flags) with exit 2 and clear stderr matching TS.
2. **Read-only comparison mode (without `--run`):**
   - Resolve `<commit>` via `git rev-parse`, inspect committed files/blobs and existing store records/commit reports (`store.sqlite` / `code.sqlite` / `lint.sqlite`), classify files as passed/failed/missing/changed/dirty relative to current worktree and `<commit>`, and emit matching JSON (`--json`) and human text output (`--full` detail) with exact TS exit codes (0 = clean/passed, 1 = failed, 3 = pending/missing/incomplete/unavailable as in TS).
   - Never mutate the user's working tree or create a commit worktree when `--run` is not requested (and never leave dangling git worktrees or orphaned daemons).
3. **Active execution & wait mode (`--run`, `--all-missing`, `--wait [<ms>]`):**
   - Reuse the shipping `squeal` clone daemon / isolated commit worktree mechanism matching `src/cli/status-at-start.ts` / `status-at-daemons.ts` / `status-at-run*.ts` (and interoperable with `squeal stop --at <commit>` landed in `032-57`!).
   - Support joining an already-running commit daemon for the same commit, queuing/running missing tests for `<commit>` (changed-only by default, `--all-missing` for all missing), bounded waiting (`--wait [<ms>]`), clean estimate/progress reporting, and safe cleanup on idle/stop/error without ever leaking temp worktrees or mutating the caller's worktree.
4. **Tests & Verification:**
   - Unit + live integration tests in `rust/crates/squeal-cli/tests/status_at/` covering: flag validation, unresolvable commit, dirty/clean comparison, `--json` & text output, direct TS-vs-Rust differential comparisons (normalized for timestamps/UUIDs/paths) on BOTH Node `26.13.0` and `22.19.0`, `--run` + `--wait` on a real fixture repo (passing + failing + missing tests), joining an existing commit run, and `squeal stop --at <commit>` cleanup.
   - Run `cargo fmt --check`, `cargo clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`, `cargo test --locked -j 2 -p squeal-cli --test cli -- status_at::` on both Node `26.13.0` and `22.19.0`, `SQUEAL_BIN=<debug squeal> pnpm exec vitest run test/contracts/cli/`, `pnpm run check:private`, and `git diff --check`.

---

## Row `032-343`: Retire `squeal-dev` (`D4`), Migrate `bench/` & Shims, and Verify `SQUEAL_BIN`

### Goal
Retire `squeal-dev` from the shipping/default build surface (Spec 032 D4), migrate `bench/` and `rust/shims/client/` to the shipping `squeal` binary and live clone socket, fix the transient `store.sqlite-journal` sidecar recheck in `scratch/live.rs`, and prove `SQUEAL_BIN=<release squeal>` against `test/contracts/cli/`, `test/cli/`, `test/harness/`, `test/kit/`, and `test/bench/` on both Node `26.13.0` and `22.19.0`.

### Owned Files
- `rust/crates/squeal-daemon/Cargo.toml` (gate `[[bin]] name = "squeal-dev"` behind non-default feature `dev-harness = ["daemon-allocator"]` so shipping/default builds never build `squeal-dev`)
- `rust/crates/squeal-daemon/src/scratch/live.rs` (bounded retry loop, e.g. up to 5 rechecks on detached `nlink() == 0` safe SQLite rollback journal sidecars, closing the ARM CI flake on rapid fresh-DB schema init while still rejecting symlinks, hardlinks, and unsafe modes)
- `rust/shims/client/**` (`socket.mjs`, `fixture.mjs`, and `*.test.mjs` — support connecting to the live shipping clone daemon socket `$XDG_RUNTIME_DIR/squeal/squeal-<cloneId>.sock` / `<common>/squeal/squeal-<cloneId>.sock` cleanly alongside isolated test fixtures)
- `bench/**` (excluding `bench/results/**`: `build-pair.mjs`, `bridge.mjs`, `paired-cell.mjs`, `paired-writers.mjs`, `session.mjs`, `README.md`, etc.)
- `test/bench/**` (`bridge.test.ts`, `paired.test.ts`, `stores.test.ts`, etc.)
- `.github/workflows/rust.yml` and `.github/workflows/rust-parity.yml`
- `test/contracts/binary-gaps.ts` (verify gap accuracy — do NOT remove Wave 12 D8 older-store gaps; check `COMMAND_PATH_GAPS` carefully against `test/contracts/cli/`)
- Optional notes file: `docs/specifications/032-rust-core/research/wave-11a-4-squeal-bin-verification.md` (concise verification report of `SQUEAL_BIN=<release squeal>` across `test/cli/`, `test/harness/`, `test/kit/`, `test/contracts/cli/`, `test/bench/` on both Nodes)

### Requirements
1. **Gate `squeal-dev` behind `dev-harness` (`D4`):**
   - In `rust/crates/squeal-daemon/Cargo.toml`, define `dev-harness = ["daemon-allocator"]` and set `[[bin]] name = "squeal-dev"` `required-features = ["daemon-allocator", "dev-harness"]`.
   - Verify `cargo build --release --locked -p squeal-cli` (and `cargo build --locked --features squeal-daemon/daemon-allocator`) builds ONLY `squeal` and produces **zero** `squeal-dev` binary.
   - Keep `squeal-daemon`'s internal scratch/kit/hook_process integration tests compiling and passing by passing `--features squeal-daemon/dev-harness` (or `-p squeal-daemon --features dev-harness`) in `.github/workflows/rust.yml` and `.github/workflows/rust-parity.yml`.
   - Add an explicit CI assertion in `.github/workflows/rust.yml` verifying that a shipping `cargo build --locked -p squeal-cli` build does not emit `squeal-dev` and that `cargo tree -e normal -p squeal-cli` contains zero `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, or `hyper`.
2. **Migrate `bench/` to shipping `squeal`:**
   - Update `bench/build-pair.mjs` to build **only** the shipping release binary `cargo build --release --locked -j 2 -p squeal-cli --bin squeal` (remove `--squeal-dev` and `devSha256` from paired Rust builds; record `binSha256` and `allocator: "jemalloc"`).
   - Update `bench/bridge.mjs`, `bench/paired-cell.mjs`, `bench/paired-writers.mjs`, `bench/session.mjs`, and `bench/README.md` so the Rust leg drives the **exact shipping CLI** (`squeal start`, `squeal run --all --wait 600000`, `squeal status --json`, `squeal status --wait`, `squeal hook claude-code <name>`, `squeal stop`, `squeal impact --json`) against `<common>/squeal/` in the isolated bench clone!
   - For `bench/` writer telemetry (`stats()` / `postStop` / pre-stop `writers`), query the live shipping clone daemon's `Request::Stats` directly over the live Unix socket via `rust/shims/client/socket.mjs` (or a small helper in `bench/` reusing the existing tag-10 `Stats` wire frame) before `squeal stop`, so `bench/` retains full writer telemetry (`writeHoldsOver250ms`, `writeMaxHoldUs`, `busyAttempts`, etc.) with **zero `squeal-dev` dependency** and **zero dev bloat in shipping `squeal`**!
   - Update `test/bench/**` (`bridge.test.ts`, `paired.test.ts`, `stores.test.ts`, etc.) and run ALL `test/bench/` tests on BOTH Node `26.13.0` and `22.19.0`.
3. **Update `rust/shims/client/` for live shipping socket:**
   - Update `rust/shims/client/socket.mjs` and `fixture.mjs` so `socket.mjs` resolves the live shipping clone daemon socket (`$XDG_RUNTIME_DIR/squeal/squeal-<cloneId>.sock` with fallback `<common>/squeal/squeal-<cloneId>.sock`, matching `squeal-daemon/src/scratch/socket.rs`) while keeping existing `rust/shims/{client,pi,opencode}/*.test.mjs` passing on both Node `26.13.0` and `22.19.0`!
4. **Fix transient SQLite rollback journal check in `scratch/live.rs`:**
   - In `rust/crates/squeal-daemon/src/scratch/live.rs::validate_sidecar`, allow a small bounded retry (e.g., up to 5 rechecks with brief `thread::yield_now()` / 1 ms backoff) when a sidecar inode is detached (`stat.is_file() && stat.nlink() == 0 && owner(stat) && ns.safe_mode(stat)`), so rapid fresh-DB schema init on ARM never trips `unsafe clone layout: .../store.sqlite-journal`, while still immediately refusing any symlink, hardlink (`nlink > 1`), wrong owner, or world-writable mode (`0o002`). Add a unit test covering consecutive detached rechecks + refusal of unsafe replacement.
5. **Verify `SQUEAL_BIN=<release squeal>` on BOTH Node `26.13.0` and `22.19.0`:**
   - Build release `squeal` (`cargo build --release --locked -j 2 -p squeal-cli --bin squeal`).
   - Run with `SQUEAL_BIN=<release squeal>` on BOTH Node `26.13.0` and `22.19.0`:
     - `test/contracts/cli/` (315/315 — verify `test/contracts/binary-gaps.ts` accuracy; note why `COMMAND_PATH_GAPS` applies to both `rust` and `typescript` unless/until source-runner test harness changes),
     - `test/cli/start-handoff.test.ts` (and targeted `test/cli/` suites that use `squealBin`/`squealArgv`),
     - `test/harness/` (targeted suites using `squealArgv` / harness hooks),
     - `test/kit/` (K1–K10 against release `squeal` / Rust kit),
     - `test/bench/` + `rust/shims/{client,pi,opencode}/*.test.mjs`.
   - Record exact commands, counts, and any findings in `docs/specifications/032-rust-core/research/wave-11a-4-squeal-bin-verification.md`.
   - Also run `cargo fmt --check`, `cargo clippy --locked -j 2 --features squeal-daemon/dev-harness --all-targets -- -D warnings`, `cargo test --locked -j 2 -p squeal-daemon --features dev-harness --lib scratch::live`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run check:private`, and `git diff --check`.
