# Wave 11a-2: Single Shipping `squeal` Binary (Production Clone Daemon + Native Hooks + `pools sleep`) and Standalone `proof` / `code --base`

Read before touching code: `AGENTS.md`, `docs/vision.md`, `docs/styleguide.md`, `docs/decisions/0006-rust-core-rewrite.md`, `docs/specifications/032-rust-core/spec.md` (D1, D3, D8, D9, D12 Wave 11, D14, D15).

Hard constraints for every row in Wave 11a-2:
- Keep `unsafe_code = "deny"` (local `#[allow]` only in existing allocator/setsid sites) and pure-Rust `rustls` (ZERO `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, `hyper`).
- Zero new third-party crates in `rust/Cargo.lock` unless strictly justified and approved by coordinator.
- Zero edits to TypeScript `src/` or `plugins/*/dist/`.
- **NEVER** write to live user stores or harness directories (`~/.claude`, `~/.codex`, `~/.pi`, `~/.gemini`, `~/.local/bin`, `~/.local/share/squeal`, `~/.local/state/squeal`) during tests — use `tempfile::tempdir()` with isolated `HOME`, `XDG_RUNTIME_DIR`, `TMPDIR`, and disposable git clones only.
- **Do NOT create `boat.dev` sandboxes** — run local `~/.cargo/bin/cargo -j 2` directly in your worktree.
- Do NOT add new top-level `tests/*.rs` binaries; add test modules under `rust/crates/squeal-cli/tests/<dir>/` wired via `tests/cli.rs` (or existing `squeal-daemon/tests/` binaries).
- Run full workspace Clippy (`CARGO_BUILD_JOBS=2 ~/.cargo/bin/cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`), `cargo fmt --check`, targeted Cargo tests, and `SQUEAL_BIN` CLI parity on Node 26.13.0 and Node 22.19.0. Do NOT run `pnpm run build` or a full Vitest suite.

---

## Row 032-337: Production clone daemon layout, single `squeal` binary (`daemon`, `hook`), and `pools sleep` tag-13 transport

- **Outcome:** Wire `squeal-daemon` into the single shipping `squeal` binary (with `tikv-jemallocator` enabled on the shipping binary), add live production `<common>/squeal/` clone layout beside the existing scratch mode (without breaking any existing scratch tests), implement production `squeal daemon` and native `squeal hook <claude-code|codex|antigravity> <event>`, and unify `squeal pools sleep` with the clone daemon's `Request::Remote` tag-13 transport.
- **Shape:** slice.
- **Spec & TS references:** ADR 0006 D1/D5, Spec 032 D3/D12 Wave 11, `src/cli/daemon.ts`, `src/cli/remote.ts`, `src/harness/{claude-code,codex,antigravity}/`, `rust/crates/squeal-daemon/src/{scratch/**,service/**,launch/**,socket/remote.rs,bin/squeal_dev/hook/**}`, `rust/crates/squeal-cli/src/remote/sleep.rs`.
- **Starting seam:**
  1. In `rust/crates/squeal-daemon/src/scratch/`: add a clean `Live` namespace variant inside `Scratch` (e.g., `Scratch::open_live(root)` / `Scratch::ensure_live(root)` alongside existing `Scratch::initialize`/`Scratch::open` for `squeal-dev`!). In `Live` mode:
     - Store dir is `<common>/squeal/` (`store.sqlite`, `code.sqlite`, `lint.sqlite`, `daemon-launch.lock`, `daemon-lifetime.lock`) — tolerate existing frozen TS store files (`runs/`, `daemon-*.lock`, `store.sqlite`, `code.sqlite`, `lint.sqlite`, WAL/SHM sidecars), create `<common>/squeal/` (`0700`) if absent, and NEVER require a `development-v1` marker or reject ordinary group-writable `0775` user git worktrees (`git.rs` must only enforce the strict `0o022` check on `Scratch` mode, while still validating safe realpath/common-dir ownership and refusing symlinks for `<common>/squeal/` and its lock/DB files).
     - Socket path uses `$XDG_RUNTIME_DIR/squeal/squeal-<clone_id>.sock` when `XDG_RUNTIME_DIR` is an absolute owned directory and the socket path fits `< 104` bytes, falling back to `<canonical /tmp>/squeal-<euid>/squeal-<clone_id>.sock` (mode `0700` dir, `0600` socket via atomic `RENAME_NOREPLACE`/`RENAME_EXCL`).
     - Keep `squeal-daemon`'s public API (`service::serve_live` / `serve_layout`, `launch::ensure`, `socket::{ping, call}`, `invocation::stdio`) working identically for both `Live` and `Scratch` modes so all existing `squeal-daemon` tests stay 100% green!
  2. In `rust/crates/squeal-cli/`:
     - Wire workspace crate `squeal-daemon` with `features = ["daemon-allocator"]` (and install `squeal_daemon::install_daemon_allocator!()` on `squeal` binary so musl/Linux/macOS shipping builds use jemalloc). Keep `squeal-dev` dev-only fixtures (`bench.rs`, `hook/fixture.rs`, `private-pair`) OUT of `squeal-cli` (zero dev/scratch bloat in the shipping binary).
     - Implement `squeal daemon <root> [--await-lock <ms>]` (and internal hidden `--serve-live` / `--serve-live-inherited <common>` entrypoints used by `launch::ensure` to spawn the detached cgroup/setsid clone daemon directly via `std::env::current_exe()`).
     - Implement production `squeal hook <claude-code|codex|antigravity> <event>` (and hidden `waiter` / `stop-slow` sub-events matching `squeal-hooks` / `invocation::stdio`) operating on the live `<common>/squeal/` clone layout, auto-ensuring the clone daemon, resolving the worktree's Node + runner-host bundle (`SQUEAL_RUNNER_HOST` or sibling `dist/cli/runner-host.mjs` / `plugins/claude-code/dist/cli/squeal.mjs`), and preserving the exit-2 refusal for `squeal hook --scratch ...` (`tests/version/` stays green!).
     - Update `rust/crates/squeal-cli/src/remote/sleep.rs` to try the live Rust clone daemon's `Request::Remote` tag-13 transport (`squeal-daemon/src/socket/remote.rs`) first when a Rust clone socket is serving, falling back to legacy TS per-worktree NDJSON socket and direct provider sleep, and fix `worktreeIdFor(realpathSync(root))` hashing for removed worktrees (`032-303` Wave 11 note).
- **Owns:** `rust/crates/squeal-daemon/src/{scratch/**,service/**,launch/**,session_roots/**,socket/remote.rs,lib.rs}`, `rust/crates/squeal-cli/{Cargo.toml,src/{daemon/**,hook/**,remote/sleep.rs}}`, `rust/crates/squeal-cli/tests/{daemon,remote}/**`, `rust/Cargo.lock` (workspace edge only). Minimal dispatch hooks in `rust/crates/squeal-cli/src/main.rs` and `tests/cli.rs` (leave `proof`, `code_gate`, `code.rs` untouched).
- **Leave alone (sibling-owned):** `rust/crates/squeal-cli/src/{proof/**,code_gate/**,code.rs}`, `rust/crates/squeal-cli/tests/{proof,code_gate}/**`.
- **Done when:**
  - Single shipping `squeal` binary builds cleanly with jemalloc (`daemon-allocator`), zero `openssl-sys`/`native-tls`, zero dev/scratch fixture code, and passes `squeal --version` + all 315/315 `test/contracts/cli/` parity cases on Node 26.13.0 and 22.19.0.
  - Real end-to-end live-layout integration tests (in isolated `tempfile::tempdir()` git clones with isolated `XDG_RUNTIME_DIR` and `HOME`) prove:
    1. `squeal daemon` / `launch::ensure` starts a single detached clone daemon on `<common>/squeal/` (including a `0775` group-writable git worktree AND an existing pre-populated frozen TS `store.sqlite` with zero schema bump and preserved results!),
    2. `squeal hook claude-code session-start` / `post-tool-use` / `stop` (and Codex + Antigravity hooks) auto-ensure the live clone daemon on `<common>/squeal/` and deliver clean hook responses,
    3. `squeal hook --scratch` still exits 2 (`tests/version/` green),
    4. `squeal pools sleep` talks over tag-13 `Request::Remote` to a live Rust clone daemon and handles removed worktrees cleanly,
    5. All existing `squeal-daemon` unit/scratch tests and workspace Clippy pass with zero regressions!
- **Role:** Use `/worker`.

---

## Row 032-342: Standalone `proof` and `code --base` (code gate) commands

- **Outcome:** Port standalone `squeal proof <test file>... --base <commit> [...]` and `squeal code --base <ref> [...]` (code gate) into `squeal-cli` with machine (`--json`) and text parity, exit codes (0/1/2/3), and isolated end-to-end tests.
- **Shape:** slice.
- **Spec & TS references:**
  - `proof`: `src/cli/proof.ts`, `src/cli/proof-*.ts` (`args`, `case`, `files`, `green`, `green-steps`, `inputs`, `locate`, `report`, `report-imports`, `report-notes`, `rerun`, `run`, `side`, `side-words`), `test/cli/proof*.test.ts` (or `test/proof/`).
  - `code --base`: `src/cli/code-gate.ts`, `src/cli/code-gate-*.ts` (`args`, `exceptions`, `files`, `log`, `parent`, `prerun`, `progress`, `relaunch`, `runners`, `text`, `text-failed`, `text-left-out`, `text-reruns`, `told`), `src/cli/code-coverage.ts`, `src/cli/code-crap-reason.ts`, `test/code/gate/**`.
- **Starting seam:**
  1. Reuse existing workspace crates already in `rust/crates/`: `squeal-code-pass` (native tree-sitter complexity + CRAP scoring), `squeal-wire` (Node runner-host client for Vitest/Jest/node:test), `squeal-hosts` (native pytest/process/container hosts), `squeal-ci` (parts reader for `--parts <dir|file>`), `squeal-graph` (import graph for changed-file test selection), `squeal-store` (read-only store lookups for cached results/coverage), `squeal-keys` (keying), `squeal-policy` (config at commit). Ask coordinator before adding workspace path deps to `squeal-cli/Cargo.toml` (zero new third-party crates!).
  2. Wire `squeal code --base <ref> ...` inside `rust/crates/squeal-cli/src/code.rs` (delegating to `src/code_gate/**`) and `squeal proof ...` via `src/proof/**`. Update the obsolete `code --base main` refusal in `main.rs` unit test (note: keep `tests/version/` green).
- **Owns:** `rust/crates/squeal-cli/src/proof/**`, `rust/crates/squeal-cli/src/code_gate/**`, `rust/crates/squeal-cli/src/code.rs`, `rust/crates/squeal-cli/tests/{proof,code_gate}/**`. Minimal 1-line module/dispatch hooks in `rust/crates/squeal-cli/src/main.rs` and `tests/cli.rs` (coordinator merges `Cargo.toml`/`Cargo.lock`/`main.rs`/`tests/cli.rs` with sibling `032-337`).
- **Leave alone (sibling-owned):** `rust/crates/squeal-daemon/**`, `rust/crates/squeal-cli/src/{daemon/**,hook/**,remote/**}`, `rust/crates/squeal-cli/tests/{daemon,remote}/**`.
- **Done when:**
  - `squeal proof <test file>... --base <commit>` supports `--case source|test|dependency`, `--env`, `--without`, `--home-keep`, `--repeat`, `--with`, `--source`, `--red-error`, `--timeout`, `--json`; checks store first and runs temporary checkouts only when needed; distinguishes assertion/labelled red vs engine/setup/timeout (`red for another reason`), outputs `proven` / `not red` / `red for another reason` / `not green` / `not comparable` with exit 0/1/2/3.
  - `squeal code --base <ref>` supports `[<path>...]`, `--test`, `--group`, `--narrow`, `--timeout`, `--parts`, `--exceptions` (`squeal-code-exceptions/1`), `--rerun-stored-failures`, `--json` (`squeal-code-gate/1`), reading committed config at `merge-base`, reusing `--parts` / store results & coverage, running uncached test files with coverage (no daemon), and exiting 0 pass / 1 violations / 3 incomplete / 2 usage/setup error.
  - Integration tests in `tests/proof/` and `tests/code_gate/` prove both commands end-to-end on real isolated temp git repos (including `--json`, `--exceptions`, `--parts`, `--case`, `--without`, `--red-error`, and usage/error exit codes) on Node 26.13.0 and Node 22.19.0.
  - Workspace Clippy, `cargo fmt --check`, targeted Cargo tests, and 315/315 `SQUEAL_BIN` CLI parity pass on both Nodes.
- **Role:** Use `/worker`.
