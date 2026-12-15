# Wave 9.5b: Tree Sync, Remote Bundle & Install, Coverage Pull, `connect`, `exec-host` & Full `prune`

Spec: `docs/specifications/032-rust-core/spec.md` (D1, D3, D9, D11, D12 Wave 9.5, D14, D15), `docs/specifications/032-rust-core/status.md`, `docs/board/active/032-rust-core.md`.
Board rows: `032-294`, `032-295`, `032-296`.

## Goals and Hard Invariants

1. **Zero TypeScript `src/` or `plugins/*/dist/` edits** (D3, D13).
2. **Zero new third-party crates in `rust/Cargo.lock` for Slice 9.5b:** reuse already-locked crates (`sha1 = { version = "0.11.0", default-features = false }`, `miniz_oxide = "0.8.9"`, `squeal-keys`, `squeal-wire`, `squeal-worktree`, `squeal-exec`, `squeal-json`, `squeal-store`, `squeal-policy`, `squeal-presence`, `squeal-zone`, `sha2`, `rustix`, `libc`, `url` — all already locked in `Cargo.lock`).
3. **Consolidated test binary:** add submodules ONLY under `rust/crates/squeal-remote/tests/remote/` (`bundle.rs`, `tree.rs`, `connect.rs`) wired from the single `tests/remote.rs` binary. Never add a second top-level `tests/*.rs` binary.
4. **Hard parity lessons from Slice 9.5a (apply everywhere):**
   - Preserve exact raw bytes (`Vec<u8>`) for Linux non-UTF-8 git filenames and exact UTF-16 `JsString` for JSON/wire text — never collapse lone surrogates or invalid UTF-8 lossily when TypeScript preserves them.
   - Read JSON numbers by JS numeric value (`f64`/integer-tolerant), not lexical `Value::Int` variant only.
   - Never pass unbounded path lists on `git` argv — send path lists on stdin or bounded within `PATHSPEC_LIMIT` (100 paths & 16 KiB UTF-8+1).
   - Keep `unsafe_code = "deny"`, files <= ~300 lines, zero vendor strings (`proxmox`, `agent37`) outside `providers/` (`tests/remote/settings/boundaries.rs`), zero live user store or `~/.squeal` writes, and explicit `WorktreeEnv` / `temp_dir` everywhere.
   - Verify under BOTH normal and symlinked `TMPDIR` (and both Node 26 & 22.19 where Node runner-host / JS bundle interactions apply). Use `~/.cargo/bin/cargo` (`1.100.1`, `-j 2`).

## Rows and Execution Order

### Sub-batch 1 (1 Codex `gpt-6.3-astra` `high` worker)

1. **`032-294`: Wire helpers (`tree_wire`), tar framing, blob-cache, bundle transfer, package-manager, remote-setup, tree-install & coverage pull**
   - **Shape:** slice.
   - **Starting seam:** `rust/crates/squeal-remote/src/tree_wire.rs`, then `src/tar.rs`, `src/bundle.rs`, `src/blob_cache.rs`, `src/package_manager.rs`, `src/remote_setup.rs`, `src/tree_install.rs`, `src/coverage.rs`.
   - **Owned files:**
     - `rust/crates/squeal-remote/Cargo.toml` and `rust/Cargo.lock` (ONLY if adding already-locked `sha1`/`miniz_oxide` to `squeal-remote`'s local stanza — zero new third-party crates!)
     - `rust/crates/squeal-remote/src/lib.rs` (exporting the 8 new modules)
     - `rust/crates/squeal-remote/src/tree_wire.rs` (or `src/tree_wire/**`)
     - `rust/crates/squeal-remote/src/tar.rs`
     - `rust/crates/squeal-remote/src/bundle.rs`
     - `rust/crates/squeal-remote/src/blob_cache.rs` (or `src/blob_cache/**`)
     - `rust/crates/squeal-remote/src/package_manager.rs`
     - `rust/crates/squeal-remote/src/remote_setup.rs`
     - `rust/crates/squeal-remote/src/tree_install.rs`
     - `rust/crates/squeal-remote/src/coverage.rs`
     - `rust/crates/squeal-remote/tests/remote.rs` (adding `mod bundle;`)
     - `rust/crates/squeal-remote/tests/remote/bundle.rs` and `tests/remote/bundle/**`
   - **Reference TS:**
     - `src/core/runner-host/remote/tree-wire.ts`
     - `src/core/runner-host/remote/tar.ts`
     - `src/core/runner-host/remote/bundle.ts`
     - `src/core/runner-host/remote/blob-cache.ts`
     - `src/core/runner-host/remote/package-manager.ts`
     - `src/core/runner-host/remote/remote-setup.ts`
     - `src/core/runner-host/remote/tree-install.ts`
     - `src/core/runner-host/remote/coverage.ts`
   - **Reference TS tests to mirror in `tests/remote/bundle/**`:**
     - `test/runner-host/remote/blob-cache.test.ts`
     - `test/runner-host/remote/bundle.test.ts`
     - `test/runner-host/remote/package-manager.test.ts`
     - `test/runner-host/remote/remote-setup.test.ts`
     - `test/runner-host/remote/tree-install.test.ts`
     - `test/runner-host/remote/remote-coverage.test.ts`
   - **Key requirements:**
     - Exact POSIX ustar tar framing (`tar_of` matching `tar.ts` byte-for-byte including 512-byte padding, octal mode/size/checksum, EOF blocks, long-path / symlink handling).
     - Exact `tree_wire` (`inside_root` rejecting traversal/escapes/NULs, `pack_files` / `unpack_files`, `tree_blob` SHA-1/SHA-256 matching `squeal-keys`, `TreeEntry`, `TreeWrite`, `InstallAnswer`, `RemoteRecord`, `HostCore`).
     - Exact `blob_cache` (stat cache with `RACY_WINDOW_MS`, installed dependency & lockfile hashing, pnpm graph & stale pnpm lockfile handling, raw-byte safety).
     - Exact `bundle` (`bundle_dir`, `read_bundle`, `ensure_bundle` uploading over SSH with tar stream and remote extraction verification).
     - Exact `package_manager` (`host_tools`, `manager_env`, `run_output`), `remote_setup` (`SETUP_MS`, `run_setup`, `setup_refusal`), `tree_install` (`LOCKFILES`, `install_tree`), and `coverage` (mapping remote coverage records back to local worktree paths & shared records).
   - **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` pass under both normal and symlinked `TMPDIR`.
   - **Role:** Use `/worker`.

### Sub-batch 2 (1 Codex `gpt-6.3-astra` `high` worker after `032-294` integrates)

2. **`032-295`: Tree sync, git diffing, raw-byte paths, `tree-lock`, `tree-owner` & `tree-host`**
   - **Shape:** slice.
   - **Starting seam:** `rust/crates/squeal-remote/src/tree/mod.rs` (`git.rs`, `lock.rs`, `owner.rs`, `host.rs`).
   - **Owned files:**
     - `rust/crates/squeal-remote/src/lib.rs` (adding `pub mod tree;`)
     - `rust/crates/squeal-remote/src/tree/**`
     - `rust/crates/squeal-remote/tests/remote.rs` (adding `mod tree;`)
     - `rust/crates/squeal-remote/tests/remote/tree.rs` and `tests/remote/tree/**`
   - **Reference TS:**
     - `src/core/runner-host/remote/tree.ts`
     - `src/core/runner-host/remote/tree-git.ts`
     - `src/core/runner-host/remote/tree-lock.ts`
     - `src/core/runner-host/remote/tree-owner.ts`
     - `src/core/runner-host/remote/tree-host.ts`
   - **Reference TS tests to mirror in `tests/remote/tree/**`:**
     - `test/runner-host/remote/tree.test.ts`
     - `test/runner-host/remote/tree-git.test.ts`
     - `test/runner-host/remote/tree-dirty.test.ts`
     - `test/runner-host/remote/tree-byte-names.test.ts`
     - `test/runner-host/remote/stale-untracked-copy.test.ts`
     - `test/runner-host/remote/declared-selection.test.ts`
     - `test/runner-host/remote/tree-owner.test.ts`
     - `test/runner-host/remote/tree-host.test.ts`
     - `test/runner-host/remote/tree-host-lock.test.ts`
     - `test/runner-host/remote/tree-host-hold.test.ts`
     - `test/runner-host/remote/tree-host-handover.test.ts`
     - `test/runner-host/remote/tree-host-unmade.test.ts`
   - **Key requirements:**
     - Exact raw-byte path handling (`git -z` parsing, non-UTF-8 Linux filenames, `tree-byte-names.test.ts`, bounded command-line pathspecs via stdin/bounds, never unbounded argv).
     - Exact dirty/untracked/stale-untracked-copy & declared-selection behavior (`tree_entries`, `tree_paths_for`, `writes_for`, `materialize_from_git`).
     - Exact `tree_lock` (`locked`, `host_runs`), `tree_owner` (`TreeOwner`), and `tree_host` handover/hold/unmade lifecycle.
   - **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` pass under both normal and symlinked `TMPDIR`.
   - **Role:** Use `/worker`.

### Sub-batch 3 (1 Codex `gpt-6.3-astra` `high` worker after `032-295` integrates)

3. **`032-296`: Remote host connection (`connect`), remote `exec-host` & full `prune` orchestrator**
   - **Shape:** slice.
   - **Starting seam:** `rust/crates/squeal-remote/src/connect/mod.rs`, `src/exec_host.rs`, `src/prune.rs`.
   - **Owned files:**
     - `rust/crates/squeal-remote/src/lib.rs` (adding `pub mod connect; pub mod exec_host; pub mod prune;`)
     - `rust/crates/squeal-remote/src/connect/**`
     - `rust/crates/squeal-remote/src/exec_host.rs` (or `src/exec_host/**`)
     - `rust/crates/squeal-remote/src/prune.rs` (or `src/prune/**`)
     - `rust/crates/squeal-remote/tests/remote.rs` (adding `mod connect;`)
     - `rust/crates/squeal-remote/tests/remote/connect.rs` and `tests/remote/connect/**`
   - **Reference TS:**
     - `src/core/runner-host/remote/connect.ts`
     - `src/core/runner-host/remote/exec-host.ts`
     - `src/core/runner-host/remote/prune.ts`
   - **Reference TS tests to mirror in `tests/remote/connect/**`:**
     - `test/runner-host/remote/connect.test.ts`
     - `test/runner-host/remote/connect-handover.test.ts`
     - `test/runner-host/remote/connect-process.test.ts`
     - `test/runner-host/remote/connect-setup.test.ts`
     - `test/runner-host/remote/exec-lane.test.ts`
     - `test/runner-host/remote/prune.test.ts`
     - `test/runner-host/remote/prune-abort.test.ts`
     - `test/runner-host/remote/prune-keep.test.ts`
   - **Key requirements:**
     - `connect`: full remote runner-host session over SSH stdio (`squeal-wire` JSON-line protocol), `ensure_bundle`, `commands_there`, `setup_refusal`, tree sync & handover, `RemoteRefusal` vs transport failure classification, `AdmitAsk`/`AdmitAnswer` hooks, bounded shutdown/reaping (verified with fake SSH AND real Node 26 & 22.19 bundled runner-host interactions!).
     - `exec_host`: remote manual exec framing (`ExecBeginOutcome`, `ExecEndOutcome`, `ExecSshTarget`, `WhenLost`) behind a clean trait seam for `MachineShare` (which Slice 9.5c implements).
     - `prune`: full `prune` orchestrator connecting `load_remote_settings`, `machine_lane_of`, `registry::sweep`, `slot_lease`, and an injected provider-release resolver (preserving `tests/remote/settings/boundaries.rs` — zero vendor strings!).
   - **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` pass under both normal and symlinked `TMPDIR`, and on BOTH Node 26 and Node 22.19.
   - **Role:** Use `/worker`.
