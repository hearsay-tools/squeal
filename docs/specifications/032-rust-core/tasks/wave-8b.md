# Wave 8b briefs: Mixed-Host Keying (Q3), Engine Native-Host Wiring, and Daemon Pytest Hook Enablement

Base: `origin/main` (`855dc148ba`, after Wave 8a `squeal-hosts` landed).
All workers run on Codex `gpt-6.3-astra` high (`--runner codex --model gpt-6.3-astra --effort high`).
Use `~/.cargo/bin/cargo` with `-j 2` on this shared host. Never run `pnpm run build` and never edit `docs/board/`.
Follow `docs/styleguide.md`, `docs/specifications/032-rust-core/spec.md` (D12, D14, D15), and `docs/specifications/032-rust-core/quality/2026-12-4.md` (Q3).
Keep ALL new tests inside existing consolidated test binaries (zero new `tests/*.rs` binaries!). Keep every `.rs` file <= ~300 lines and keep zero Rust writes to live user TS stores.

Execution order inside Wave 8b (sequential sub-batches for zero conflicts, each building on the previous layer):
- Sub-batch 1: Row `032-278` (`quality/2026-12-4.md` Q3: bind producer evidence to each project in `squeal-engine::keying`).
- Sub-batch 2: Row `032-279` (wire `squeal-hosts` `pytest`, generic process, and container hosts into `squeal-engine::assembly`, making Node optional when no JS host is configured).
- Sub-batch 3: Row `032-280` (remove Wave 7 `before.rs` `Command::Pytest` exclusion in `squeal-daemon` and prove live `pytest`, generic process, and container execution end-to-end with zero `node` binary on `PATH`).

---

## Row 032-278: Q3 (`quality/2026-12-4.md`) - Bind producer evidence per project in `squeal-engine`

- **Role:** Use `/worker`.
- **Shape:** slice (`squeal-engine::keying` + `assembly` producer binding).
- **Outcome:** Replace single-host `Observation.{env, identity}` in `squeal-engine` with per-project producer binding (`Producer { identity, env }` bound to each discovered environment at scan time) so JS and native/container projects coexist cleanly in any order, with zero synthetic Node host.
- **Read:**
  - `docs/specifications/032-rust-core/quality/2026-12-4.md` (row Q3)
  - `docs/specifications/032-rust-core/spec.md` (D14, D15)
  - `rust/crates/squeal-engine/src/keying/{mod.rs,identity.rs,plan.rs,reads.rs,index.rs}`
  - `rust/crates/squeal-engine/src/assembly/{config.rs,drive.rs,scan.rs,mod.rs}`
  - `rust/crates/squeal-engine/tests/keying/impact.rs`
- **Design & exact scope:**
  1. **`src/keying/identity.rs` & `src/keying/mod.rs`:**
     - Introduce a clean per-project `Producer` (or `ProjectProducer<'a>`) pairing each project's `Identity` with its actual effective `WorktreeEnv` (or allowlisted env map / `WorktreeEnv`), rather than taking a single `identity: &'a Identity` and `env: &'a WorktreeEnv` for all projects in `Observation`.
     - Extend `Identity` cleanly so it supports:
       - Verified JS host (`Identity::host(&HostStarted)` — unchanged bytes & checks);
       - Native host (`Identity::native()` — `"native"`, `linux`/`darwin`, `x64`/`arm64`, allowed for `pytest` and `process`);
       - Container host (`Identity::container(version, platform, arch)` or verified container machine identity from `squeal-hosts::container`, supporting `"native"` for native container runners and verified JS version for containerized JS runners).
     - In `Plan::new` / `Keying::refresh` (`src/keying/plan.rs`, `reads.rs`, `mod.rs`):
       - Require EVERY discovered `Environment` to have a matching producer entry (reject missing, duplicate, or mismatched producers before publication!).
       - Validate `Identity::check(runner_name)` per project and read allowlisted `env` variables (including `PATH`) against THAT project's producer environment, never a sibling host's environment!
       - Preserve verified JS bytes and JS consistency checks identically.
  2. **`src/assembly/{scan.rs,drive.rs,config.rs}`:**
     - Bind each host's producer (`Identity` + effective `WorktreeEnv`) during `Scan::poll` (`scan.rs:61-106`) instead of taking `self.hosts[0]` and one global `effective` in `drive.rs:215-235`.
     - Only probe `env.node_launch(&env.pinned_node())` when at least one JS host (`Vitest`, `NodeTest`, `Jest`) is configured (leave `effective` with `session_node: None` when only non-JS hosts exist; `032-279` will add the native hosts on top of this!).
  3. **Tests (inside existing `rust/crates/squeal-engine/tests/keying.rs` -> `tests/keying/impact.rs` — NO new binary!):**
     - Extend `tests/keying/impact.rs:229-243` to mixed JS + native (`pytest` / `process`) in **both orders** (`[JS, native]` and `[native, JS]`).
     - Prove:
       - Verified JS bytes are bit-for-bit preserved alongside native `"native"` projects;
       - Allowlisted `PATH` (and other allowlisted vars) are hashed from each producer's own environment independently;
       - Only native runners accept `Identity::native()` (JS runner with `Identity::native()` is rejected; native runner with a JS host identity is rejected);
       - Missing or mismatched producer for a discovered project is rejected before publication;
       - Container identity checks pass for valid native/JS container descriptors and reject mismatched ones.
- **Ownership:**
  - Own: `rust/crates/squeal-engine/**` (and ONLY caller updates in `rust/crates/squeal-daemon/**` if any daemon test constructs `Observation` directly — check via `rg "Observation" rust/crates/squeal-daemon` first and avoid touching daemon unless needed!).
  - Do NOT edit: `rust/crates/squeal-hosts/**`, `docs/board/**`, `src/**`, `test/**`.
- **Done when:**
  - `~/.cargo/bin/cargo fmt --check` passes.
  - `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-engine -p squeal-daemon --all-targets -- -D warnings` (and `--features squeal-daemon/daemon-allocator`) passes.
  - `~/.cargo/bin/cargo test --locked -j 2 -p squeal-engine --test keying --test assembly` passes.
  - Commit cleanly and report commit SHA(s), exact counts, and the new `Observation` / `Producer` API for `032-279`.

---

## Row 032-279: Wire `squeal-hosts` (`pytest`, generic process, container) into `squeal-engine` (Sub-batch 2)

- **Role:** Use `/worker`.
- **Shape:** slice (`squeal-engine` native host execution + zero-Node-on-PATH proof).
- **Outcome:** Wire `squeal-hosts::{pytest, process, container}` into `squeal-engine/src/assembly/`, replacing the JS-only `Vec<Session>` with a clean unified `Host` abstraction so `WorktreeEngine` discovers, keys, schedules, runs, cancels, and records results for `pytest`, generic process, and container projects directly in Rust — requiring ZERO `node` binary on `PATH` when no JS host is configured.
- **Read:**
  - `rust/crates/squeal-hosts/src/{lib.rs,identity.rs,process/**,pytest/**,container/**}`
  - `rust/crates/squeal-engine/src/assembly/{mod.rs,config.rs,drive.rs,scan.rs,run.rs,plan.rs,logs.rs,NOTES.md}`
  - `rust/crates/squeal-engine/src/outcomes/**`
  - `rust/crates/squeal-policy/src/{containers.rs,facts.rs}`
- **Exact scope:**
  1. Add `squeal-hosts = { path = "../squeal-hosts" }` to `rust/crates/squeal-engine/Cargo.toml` and update `rust/Cargo.lock` (zero new third-party dependencies!).
  2. Introduce a clean `Host` enum/adapter under `rust/crates/squeal-engine/src/assembly/` (`Host::Js(Session)`, `Host::Pytest(...)`, `Host::Process(...)`, `Host::Container(...)`) with non-blocking/background-thread execution matching `Session`'s polling model (`drive.rs` never blocks the engine loop on external processes, and `Flight::cancel` triggers real `AtomicBool` cancellation on `squeal-hosts` pools/containers!).
  3. Update `assembly/config.rs`:
     - Support configured `pytest` projects natively via `squeal-hosts::pytest` (keep `lint.enabled == true` rejected cleanly until Wave 9b!).
     - Support configured container targets on projects via `squeal-hosts::container` (removing `"container execution not supported"`!).
     - Support generic process projects/commands via `squeal-hosts::process::command` where policy configures them.
     - Do NOT require `node_launch` when zero JS hosts are configured (allowing `WorktreeEnv` with `session_node: None` and a `PATH` containing NO `node` binary!).
  4. Map `squeal-hosts` discovery (`Environment`, `TestFileRef`, `Closure`) and execution (`RunReport` / `CommandReport` / `ContainerReport`) cleanly into `squeal-engine`'s `Keying` (`Producer` from `032-278`) and `Outcomes` (preserving exact D14/D15 failure fingerprints, observed files, durations, cancellation/loss handling, and never publishing stale/unattributed results!).
  5. Add integration tests inside existing `rust/crates/squeal-engine/tests/assembly.rs` (NO new test binaries!) proving `WorktreeEngine`:
     - Discovers, keys, runs, records pass/fail/recovery, and cancels a `pytest` project (real `python3` / offline `pytest` when available) with **zero `node` binary on `PATH`**;
     - Executes a generic process project and a container project (via controlled fake `docker` stub) with **zero `node` binary on `PATH`**;
     - Handles a mixed JS + native (`pytest`) worktree cleanly without cross-contaminating producer identities or `PATH`.
- **Ownership:** `rust/crates/squeal-engine/**` and `rust/Cargo.lock` ONLY.

---

## Row 032-280: Remove Wave 7 `before.rs` `Command::Pytest` exclusion and prove daemon zero-Node-on-PATH e2e (Sub-batch 3)

- **Role:** Use `/worker`.
- **Shape:** slice (`squeal-daemon` hook enablement + end-to-end zero-Node proof).
- **Outcome:** Remove the Wave 7 `!matches!(request.command(), Command::Pytest { .. })` exclusion in `squeal-daemon/src/service/hooks/drive/before.rs:80` (updating `before/NOTES.md` and `tests/service/before/adapters.rs`) and prove live daemon `before` hook + engine registration/execution for `pytest` (and container/process) with **zero `node` binary on `PATH`** inside existing consolidated `squeal-daemon/tests/` binaries.
- **Read:**
  - `rust/crates/squeal-daemon/src/service/hooks/drive/before.rs` (lines 70–91)
  - `rust/crates/squeal-daemon/src/service/hooks/drive/before/NOTES.md` (line 81)
  - `rust/crates/squeal-daemon/tests/service/before/adapters.rs` (line 126)
  - `rust/crates/squeal-daemon/src/registration/**` and `tests/daemon_service.rs`
- **Exact scope:**
  1. Remove `!matches!(request.command(), Command::Pytest { .. })` in `before.rs:80`, update `before/NOTES.md`, and update `tests/service/before/adapters.rs` so `pytest` test commands participate in `before` test-command denial/resume just like JS test commands!
  2. Verify `squeal-daemon` registration/service does not unconditionally require a `node` binary on `PATH` when registering a pure native (`pytest` / process / container) scratch worktree (check `registration/settings.rs` or `service/inputs.rs` if anything unnecessarily requires `node` when no JS host is configured).
  3. Add consolidated end-to-end tests inside existing `rust/crates/squeal-daemon/tests/daemon_service.rs` (NO new test binaries!) proving:
     - Registering a scratch worktree with a `pytest` project and a `PATH` containing **NO `node` binary** runs and settles results cleanly;
     - A `Before` hook for a `pytest` shell command consults the current scratch results (denies when current / allows when unproved or after edit) without waking any Node process!
- **Ownership:** `rust/crates/squeal-daemon/**` ONLY.
