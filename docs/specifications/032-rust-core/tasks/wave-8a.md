# Wave 8a briefs: Native Rust `squeal-hosts` (Generic Process, `pytest` + `032-28`, and Container Hosts)

Base: `origin/main` (`626eebd264`, after Wave 7q landed).
All workers run on Codex `gpt-6.3-astra` high (`--runner codex --model gpt-6.3-astra --effort high`).
Use `~/.cargo/bin/cargo` with `-j 2` on this shared host. Never run `pnpm run build` and never edit `docs/board/`.
Follow `docs/styleguide.md`, `docs/specifications/032-rust-core/spec.md` (especially D1, D4, D12, D14, D15), and keep ALL integration tests inside ONE single consolidated binary `rust/crates/squeal-hosts/tests/hosts.rs` (never add one `tests/*.rs` binary per row!).
Keep every source file under ~300 lines and keep zero Rust writes to live user TS stores (scratch/temp dirs only).

Execution order inside Wave 8a:
- Sub-batch 1: Row `032-275` (crate foundation + generic process host + D14 identity).
- Sub-batch 2 (parallel, after integrating `032-275`): Row `032-276` (`pytest` host + `032-28`) and Row `032-277` (container host).

---

## Row 032-275: `squeal-hosts` foundation - Generic Process Host (`group`, `pool`, `split`, `command`) and D14 Native Identity

- **Role:** Use `/worker`.
- **Shape:** slice (new crate foundation + process host).
- **Outcome:** Create `rust/crates/squeal-hosts/` with the reusable native process-group runner (`process::group`, `process::pool`, `process::split`), generic process command host (`process::command`), and D14 non-Node host identity (`identity`), verified with zero `node` binary on `PATH`.
- **Read:**
  - `docs/specifications/032-rust-core/spec.md` (D1, D12, D14, D15)
  - `rust/Cargo.toml` (workspace lints: `unsafe_code = "deny"` except targeted `#[allow(unsafe_code)]` for `setpgid`/`killpg`/`setpriority` if needed, preferring safe `rustix` APIs wherever possible!)
  - `src/runners/process/{group.ts,pool.ts,split.ts}`
  - `src/core/fs/command-line.ts` (`COMMAND_LINE_PATH_BYTES = 16 * 1024`, `commandLineBytes` = UTF-8 byte length + 1)
  - `rust/crates/squeal-worktree/src/lib.rs`, `rust/crates/squeal-keys/src/lib.rs`, `rust/crates/squeal-wire/src/lib.rs`
- **Design & exact scope:**
  1. Add `rust/crates/squeal-hosts/` (automatically included by `members = ["crates/*"]` in `rust/Cargo.toml`; update `rust/Cargo.lock` using only already-locked workspace crates: `squeal-json`, `squeal-keys`, `squeal-policy`, `squeal-worktree`, `squeal-wire`, `rustix`, `libc`, `sha2`, plus `tempfile` in `[dev-dependencies]`). Keep `[lints] workspace = true`.
  2. **`src/identity.rs` (D14):** Implement `NativeIdentity` producing the stable D14 non-Node identity in the version slot (`"native"`) and Node platform/architecture names (`"linux"`/`"darwin"`, `"x64"`/`"arm64"`, matching Node's `process.platform` and `process.arch`), plus helper to build the D14 environment descriptor JSON / key inputs without probing or invoking `node`.
  3. **`src/process/group.rs`:** Port `src/runners/process/group.ts`:
     - Start a command in its own process group (`process_group(0)` via `CommandExt` / `setpgid`) with explicit `cwd`, `env_clear()` + explicit `env` (never inheriting process-global env!), stdout and stderr redirected to log files (opened append-only so output outlives killed runs).
     - Support `nice` priority adjustment (`runner.nice`) and Linux `ionice -c 3 --` (`idle_io`) when requested and available.
     - Whole-process-group signalling (`killpg` with `SIGTERM` / `SIGKILL`) and automatic cleanup of remaining process-group members when the leader exits or handle drops, returning `ProcessExit { code, signal, error }`.
  4. **`src/process/pool.rs`:** Port `src/runners/process/pool.ts`:
     - Bounded concurrency worker pool over units with optional slot permit acquirer/releaser (`ProcessPoolSlots`), external cancellation (`Arc<AtomicBool>` or channel), per-pool `timeout_ms` deadline, `before_signal` hook, `SIGTERM` followed by `KILL_GRACE_MS` (2,000 ms) escalation to `SIGKILL` on the entire process group, `should_continue` predicate, and `cleanup` guaranteed on every started unit.
  5. **`src/process/split.rs`:** Port `src/runners/process/split.ts` and `src/core/fs/command-line.ts`:
     - `COMMAND_LINE_PATH_BYTES = 16_384`, `command_line_bytes(arg)` = `arg.len() + 1` (UTF-8 bytes + 1 separator).
     - Generic `split_batches(items, batch_size, is_alone, format_arg)` closing a batch at `batch_size` or before exceeding 16 KiB; an item marked `alone` or whose single formatted argument alone exceeds 16 KiB runs in its own single-item batch. (Sibling `032-276` will feed `pytest_path` into this exact splitter to close `032-28`!)
  6. **`src/process/command.rs`:** A clean generic process runner host (`GenericProcessHost`) that runs configured/manual process commands in a `WorktreeEnv` using `process::pool` + `process::group`, captures stdout/stderr logs, produces normalized pass/fail/error outcomes with D14 native identity and `VtPattern::Node24_21` failure fingerprints (preserving UTF-16), and works with zero `node` binary on `PATH`.
  7. **`src/lib.rs` and `tests/hosts.rs`:** Export `identity` and `process` cleanly, leaving clean module slots for sibling `pytest` and `container` modules. Put ALL integration tests in `tests/hosts.rs` + `tests/process/mod.rs` (one binary!). Test:
     - Process-group spawning, stdout/stderr log capture, exit codes, spawn-error reporting;
     - Timeout + `SIGTERM` -> `SIGKILL` escalation and verified zero leaked grandchildren (spawn a child that spawns a sleeping grandchild, cancel/timeout, assert grandchild is dead!);
     - Bounded concurrency and slot permits;
     - `split_batches` edge cases (16,384 vs 16,385 UTF-8 multibyte bytes, `alone`, single item past bound);
     - D14 `NativeIdentity` (`"native"`, `linux`/`darwin`, `x64`/`arm64`);
     - `GenericProcessHost` end-to-end execution with a `PATH` containing **no `node` binary** (explicitly verify `node` is not resolvable in that `PATH`).
- **Ownership:**
  - Own: `rust/crates/squeal-hosts/**`, `rust/Cargo.lock`.
  - Do NOT edit: `rust/crates/squeal-engine/**`, `rust/crates/squeal-daemon/**`, `docs/board/**`, `src/**`, `test/**`.
- **Done when:**
  - `~/.cargo/bin/cargo fmt --check` passes.
  - `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-hosts --all-targets -- -D warnings` passes.
  - `~/.cargo/bin/cargo test --locked -j 2 -p squeal-hosts` passes (1 integration binary `tests/hosts.rs`).
  - Commit cleanly on your branch and report exact commands, counts, public API summary (so `032-276` and `032-277` can build directly on it), and file line counts.

---

## Row 032-276 + 032-28: Native Rust `pytest` Host (`squeal-hosts::pytest`, Sub-batch 2)

- **Role:** Use `/worker`.
- **Shape:** slice (native pytest host + `rust-parity` `032-28`).
- **Outcome:** Implement `squeal-hosts::pytest` on top of `squeal-hosts::process` and `squeal-hosts::identity`, closing `rust-parity` row `032-28` (`test/contracts/path-bounds/path-bounds.jsonl` kind `pytest-argv`) and proving live `pytest` execution with zero `node` binary on `PATH`.
- **Read:**
  - `docs/specifications/032-rust-core/spec.md` (D4, D12, D14, D15)
  - `test/contracts/path-bounds/README.md`, `test/contracts/path-bounds/path-bounds.jsonl` (kind `pytest-argv`)
  - `src/runners/pytest/{adapter.ts,adapter-config.ts,adapter-environment.ts,adapter-files.ts,adapter-run.ts,enumerate.ts,discovery-defaults.ts,environment/*,run/*,runtime/{squeal_pytest.py,sitecustomize.py}}`
  - `rust/crates/squeal-hosts/src/{lib.rs,identity.rs,process/**}`
- **Exact scope:**
  1. **`src/pytest/batches.rs` (closes `032-28`):** Port `src/runners/pytest/run/batches.ts` (`pytest_path` + `split_batches` from `squeal-hosts::process::split`). Add a contract test in `tests/hosts.rs` (`tests/pytest/path_bounds.rs`) reading `../../../test/contracts/path-bounds/path-bounds.jsonl` and asserting EVERY `pytest-argv` vector matches `output.batches` byte-for-byte!
  2. **`src/pytest/runtime.rs`:** Embed `src/runners/pytest/runtime/squeal_pytest.py` and `src/runners/pytest/runtime/sitecustomize.py` via `include_str!` (single source of truth with TypeScript!) and materialize them into a worktree-local `temp_dir` runtime directory cleanly.
  3. **`src/pytest/environment.rs` (split into <=300-line submodules as needed):** Port `src/runners/pytest/environment/{interpreter,discover,site,config,config-values,import-roots,fingerprint,hash}.ts` — discovering the Python interpreter from explicit `WorktreeEnv` / project config (venv, `uv`, configured `python`), reading `pyvenv.cfg` / `site-packages` / `pyproject.toml` / `pytest.ini` / `tox.ini` / `setup.cfg`, and computing environment fingerprint & D14 non-Node identity.
  4. **`src/pytest/enumerate.rs`:** Port `src/runners/pytest/enumerate.ts` & `discovery-defaults.ts` — discovering pytest test files under project root using configured `python_files` / `testpaths` / `norecursedirs` patterns.
  5. **`src/pytest/run.rs` & `report.rs`:** Port `src/runners/pytest/run/{command,basetemp,bytecode,events,observed,report,run}.ts` — invoking Python with `-p squeal_pytest` + `PYTHONPATH` pointing to materialized runtime + `squeal_pytest.py` JSONL event file + `basetemp` inside `WorktreeEnv.temp()`, running batches through `squeal-hosts::process::pool`, parsing JSONL test/error/observed-file/duration events, computing D14 `VtPattern::Node24_21` failure fingerprints (UTF-16 preserved), and producing normalized run reports (`HostOutcome` / `RunReport` ready for `squeal-engine` integration in Wave 8b).
  6. **Tests (all inside consolidated `tests/hosts.rs` under `tests/pytest/`):**
     - Full `test/contracts/path-bounds/path-bounds.jsonl` `pytest-argv` contract test (`032-28`) — runs unconditionally in `cargo test`!
     - Report/event/observed-file/fingerprint parsing unit & integration tests;
     - Environment discovery + config parsing + enumeration tests;
     - **Live Python + `squeal_pytest.py` execution test with ZERO `node` binary on `PATH`** (using a real `uv`/venv pytest when available OR a minimal stdlib Python `pytest` harness test + an ignored/live test that runs real `uv`-synced `pytest` via `test/fixtures/pytest/small` with `node` explicitly stripped from `PATH` — test BOTH: an unconditional real-`python3` test with zero `node` on `PATH` so `cargo test` proves real Python + `squeal_pytest.py` execution everywhere, AND a real `pytest` execution proof when `uv` cache has `pytest`!).
- **Ownership (Sub-batch 2, disjoint from 032-277):**
  - Own: `rust/crates/squeal-hosts/src/pytest/**`, `rust/crates/squeal-hosts/tests/pytest/**` (coordinator registers `pub mod pytest;` in `lib.rs` and `mod pytest;` in `tests/hosts.rs` if both 032-276 and 032-277 touch `lib.rs`/`tests/hosts.rs`).

---

## Row 032-277: Native Rust Container Host (`squeal-hosts::container`, Sub-batch 2)

- **Role:** Use `/worker`.
- **Shape:** slice (native container host).
- **Outcome:** Implement `squeal-hosts::container` on top of `squeal-hosts::process` and `squeal-hosts::identity`, porting `src/core/runner-host/container/*` and proving container preflight, consent, keying, and execution with zero `node` binary on `PATH`.
- **Read:**
  - `docs/specifications/032-rust-core/spec.md` (D12, D14, D15)
  - `src/core/runner-host/container/{consent.ts,docker.ts,preflight.ts,key.ts,manager.ts,runner.ts,index.ts}`
  - `rust/crates/squeal-policy/src/containers.rs`
  - `rust/crates/squeal-hosts/src/{lib.rs,identity.rs,process/**}`
- **Exact scope:**
  1. **`src/container/consent.rs`:** Port `src/core/runner-host/container/consent.ts` — checking container execution consent before any `docker` command runs and surfacing exact refusal diagnostics when consent is missing/denied.
  2. **`src/container/docker.rs` & `preflight.rs`:** Port `docker.ts` and `preflight.ts` — invoking `docker` via `squeal-hosts::process::group` with explicit `WorktreeEnv` (zero global env/PATH), bounded timeouts, checking daemon reachability, target container/image state, worktree mount verification, and command resolution inside the container.
  3. **`src/container/key.rs`:** Port `key.ts` — computing deterministic container environment/runtime key inputs (image digest/id, container config, mount/workdir, runner runtime identity using D14 non-Node identity when no JS host).
  4. **`src/container/runner.rs` & `manager.rs`:** Port `runner.ts` and `manager.ts` — executing commands/test batches inside containers (`docker exec` / `docker run` with worktree path translation, env allowlist, stdout/stderr log capture, bounded timeout + cancellation stopping container command cleanly without leaking orphan exec processes), returning normalized run reports.
  5. **Tests (all inside consolidated `tests/hosts.rs` under `tests/container/`):**
     - Consent refusal vs granted tests;
     - Preflight success/failure tests (missing docker, stopped container, bad mount, timeout);
     - Key determinism & change-invalidation tests;
     - Full container execution + cancellation + failure-parsing tests using a controlled fake `docker` executable in a `PATH` with **zero `node` binary** (runs unconditionally on all CI runners including macOS/ARM without requiring a live Docker daemon!).
- **Ownership (Sub-batch 2, disjoint from 032-276):**
  - Own: `rust/crates/squeal-hosts/src/container/**`, `rust/crates/squeal-hosts/tests/container/**`.
