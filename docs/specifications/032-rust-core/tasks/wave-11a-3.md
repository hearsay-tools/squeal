# Wave 11a-3: Daemon-Interactive CLI Commands & Row `032-57`

**Baseline:** `origin/main` (`48ad46188be27af5cf5d82edec1c757d286506d9`, after Wave 11a-2 landed single shipping `squeal` binary with live clone daemon, native hooks, `pools sleep` tag-13, `proof`, and `code --base`).
**Standing worker & reviewer model:** Codex `gpt-6.3-astra` @ `high`.
**Hard invariants:**
- Keep `unsafe_code = "deny"` (no new `unsafe`), pure-Rust `rustls` (zero `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, `hyper`), zero new third-party dependencies in `rust/Cargo.lock`, zero TypeScript `src/` or `plugins/*/dist/` edits.
- Keep SQLite schemas (`store.sqlite`, `code.sqlite`, `lint.sqlite`), `KEY_FORMAT_VERSION`, and the JS runner-host wire protocol frozen (ADR 0006 D5, Spec 032 D3).
- **NEVER** write to live user stores or harness directories (`~/.claude`, `~/.codex`, `~/.pi`, `~/.gemini`, `~/.local/*`). Use isolated `HOME`/`TMPDIR`/`XDG_RUNTIME_DIR` only.
- **NEVER** create `boat.dev` sandboxes. Run `~/.cargo/bin/cargo -j 2` locally. Do NOT run a full Vitest suite.
- Apply Spec `032` D15 pragmatic parity: match real user semantics, exit codes, JSON schemas, lock/race safety, and error paths; do not invent synthetic JS-only shims.
- Shared files (`rust/crates/squeal-cli/src/main.rs`, `rust/crates/squeal-cli/tests/cli.rs`, `rust/crates/squeal-cli/Cargo.toml`, `rust/Cargo.lock`): keep edits strictly additive (1–3 lines for module wire/dispatch). If any worker needs a narrow additive helper in `rust/crates/squeal-daemon/src/`, request authorization from the coordinator via `hsq message request` first and keep it in a standalone commit so integration stays conflict-free.

## Parallel Workers (Disjoint Ownership)

### 1. Row `032-57`: `start` (live handoff + 011 C9), `stop`, and `remove`
- **Owned files:** `rust/crates/squeal-cli/src/lifecycle/**`, `rust/crates/squeal-cli/tests/lifecycle/**`, additive dispatch in `rust/crates/squeal-cli/src/main.rs` and `rust/crates/squeal-cli/tests/cli.rs`.
- **TypeScript references:** `src/cli/{start,start-older,start-ready,stop,stop-at,stop-removed,stop-run-groups,stop-waits,stopped-mark,remove}.ts`, `test/contracts/start-handoff/cases.json`, `test/cli/start-handoff.test.ts`, `rust/crates/squeal-daemon/tests/live/NOTES.md`.
- **Scope:**
  - `squeal start [root]`: clears stopped mark and ends command holds (respecting busy store bounds), handles live clone daemon launch/join and **full 011 C9 / `032-57` live handoff**:
    - Replay ALL 12 vectors from `test/contracts/start-handoff/cases.json` in `rust/crates/squeal-cli/tests/lifecycle/`: cleared & retained predecessor records, pre-registration pings, registration during decision, equal start times, and socket replacement.
    - Prove: only the proven predecessor receives `stop`, no second lock waiter or residual claim from the successor, the registered successor serves, and timestamps/version/output/exit codes match TypeScript (`0` when served, `1` on unavailable/timeout/busy-write failure, `2` on usage error, `3` when spawned process lives past wait without answering).
  - `squeal stop [--until-start | --at <commit>] [root]`: stops the serving daemon cleanly (or commit daemon with `--at`), writes stopped mark for `--until-start`, reports leftover processes if lock stays held past bound.
  - `squeal remove [--config] [root]`: stops daemon if running, removes `<common>/squeal/` store/runtime state (and `squeal.config.json` only with `--config`) cleanly without following symlinks or touching outside the worktree/common dir.
- **Done when:** All 12 `test/contracts/start-handoff/cases.json` vectors + live `start`/`stop`/`remove` integration tests pass on Node 26.13.0 and 22.19.0; `cargo fmt --check`, full workspace `clippy --all-targets -D warnings`, `check:private`, and 315/315 CLI parity pass.

### 2. Row `032-338`: `status <path>... [--check <text>]...`, `status --wait <ms>`, and `warmup`
- **Owned files:** `rust/crates/squeal-cli/src/status.rs`, `rust/crates/squeal-cli/src/status_wait/**`, `rust/crates/squeal-cli/src/warmup/**`, `rust/crates/squeal-cli/src/setup/flow.rs` (ONLY replacing `fn warmup`), `rust/crates/squeal-cli/tests/status_wait/**`, additive dispatch in `rust/crates/squeal-cli/src/main.rs` and `rust/crates/squeal-cli/tests/cli.rs`.
- **TypeScript references:** `src/cli/{status-paths,status-wait,status-wait-*,warmup}.ts`, `rust/crates/squeal-cli/src/setup/NOTES.md`.
- **Scope:**
  - Preserve pathless `squeal status [--full] [--notes] [--json]` byte-identical to all 315 CLI parity cases, and leave `squeal status --at ...` cleanly stubbed (exit 2) for `032-341` in Wave 11a-4.
  - `squeal status <path>... [--check <text>]... [--full] [--json]`: resolves test files, directories, and source-file closures against store/live daemon (750 ms pass settle window when daemon running), reports verdicts (`0` pass, `1` known failure, `3` unknown/unselected, `2` usage), `--full` prepends worktree status, `--json` emits `selection.testFiles` / `selection.complete` / `selection.focused` (`--check`).
  - `squeal status --wait <ms> [<path>...] [--check <text>]... [--full] [--json]`: talks to the live clone daemon (`Request::Checkpoint` / `Request::Run` / `Request::Status` / `Request::Refresh`) up to `<ms>`, handles focused `--check` runs, prints status + why-returned line (or JSON), matching TypeScript exit codes.
  - `squeal warmup`: starts/joins the live clone daemon, runs every test file without a current result (or full warmup for `setup` flow), reports progress/ignored reads/slow summary cleanly, and wires `rust/crates/squeal-cli/src/setup/flow.rs::warmup` (keeping `--no-warmup` untouched and existing 27/27 `setup::` tests green!).
- **Done when:** Integration tests prove `status <path>`, `status --wait`, `--check`, `warmup`, and `setup` live warmup against real isolated git repos + live `squeal` daemon on both Node 26.13.0 and 22.19.0; 315/315 CLI parity, 27/27 `setup::`, `fmt`, workspace `clippy`, and `check:private` pass.

### 3. Row `032-339`: `run` and `retry`
- **Owned files:** `rust/crates/squeal-cli/src/run/**`, `rust/crates/squeal-cli/src/retry/**`, `rust/crates/squeal-cli/tests/run/**`, additive dispatch in `rust/crates/squeal-cli/src/main.rs` and `rust/crates/squeal-cli/tests/cli.rs`.
- **TypeScript references:** `src/cli/run.ts`, `src/cli/run-*.ts`, `src/cli/retry.ts`, `test/cli/run*.test.ts`, `test/cli/retry*.test.ts`.
- **Scope:**
  - `squeal run [--all | --fast | --slow | <group> [<path>...]] [--base <ref>] [--force] [--wait [<ms>]] [--json]`: parses all flags matching `src/cli/run.ts` (rejecting conflicting flags with exit 2), wakes/starts or joins the live clone daemon (`squeal_daemon::launch` / `Request::Run` / `Request::Checkpoint` / `Request::Refresh`), queues selected test/lint/commit groups or file paths, optionally waits and formats text or JSON output with TypeScript exit codes.
  - `squeal retry [--reason <text>] [--cancel] [<path>...]`: clears/requeues failures or pending retries via the live clone daemon / frozen store semantics matching `src/cli/retry.ts`.
- **Done when:** Integration tests prove `run` (`--all`, `--fast`, `--slow`, named group, path selection, `--force`, `--wait`, `--json`, usage errors) and `retry` (`--reason`, `--cancel`) end-to-end against real isolated repos + live `squeal` daemon on Node 26.13.0 and 22.19.0; `fmt`, workspace `clippy`, 315/315 CLI parity, and `check:private` pass.

### 4. Row `032-340`: `hold` and `exec`
- **Owned files:** `rust/crates/squeal-cli/src/hold/**`, `rust/crates/squeal-cli/src/exec/**`, `rust/crates/squeal-cli/src/exec_ssh.rs`, `rust/crates/squeal-cli/src/outage_text.rs`, `rust/crates/squeal-cli/tests/hold_exec/**`, additive dispatch in `rust/crates/squeal-cli/src/main.rs` and `rust/crates/squeal-cli/tests/cli.rs`.
- **TypeScript references:** `src/cli/hold.ts`, `src/cli/exec.ts`, `src/cli/exec-*.ts`, `test/cli/hold*.test.ts`, `test/cli/exec*.test.ts`.
- **Scope:**
  - `squeal hold [--max <duration>] -- <command> [args...]` (and `squeal hold <command> [args...]`): registers a command hold in the frozen store / notifies live daemon to pause background validation while `<command>` runs, enforces `--max` ceiling, forwards exit code and cleans up the hold cleanly on normal exit or signal (including reconciling stale holds).
  - `squeal exec [--max <duration>] [--local | --remote | --pool <name>] -- <command> [args...]`: wires existing tested `rust/crates/squeal-cli/src/exec_ssh.rs` and `rust/crates/squeal-cli/src/outage_text.rs` into the shipping `exec` dispatcher; talks to the live clone daemon via tag-13 `Request::Remote` (`exec-begin`, `exec-end`, `exec-reconcile`, polling `*-status` without replaying mutations), respects host-slot permits, local fallback, remote SSH placement, outage/refusal reporting, and clean exit-code forwarding.
- **Done when:** Integration tests prove `hold` (live daemon pause/resume, hold cleanup, `--max`, signal/error exit) and `exec` (local placement, remote SSH placement via fake `ssh` stub + live daemon tag-13 `exec-begin`/`exec-end`, refusal/outage formatting, `--max`) on Node 26.13.0 and 22.19.0; `fmt`, workspace `clippy`, 315/315 CLI parity, and `check:private` pass.
