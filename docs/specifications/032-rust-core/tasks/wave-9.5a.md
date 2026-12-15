# Wave 9.5a: `squeal-remote` Foundations — Domain Types, Settings, SSH Transport & Machines Registry

Spec: `docs/specifications/032-rust-core/spec.md` (D1, D3, D9, D11, D12 Wave 9.5, D14, D15), `docs/specifications/032-rust-core/status.md`, `docs/board/active/032-rust-core.md`.
Board rows: `032-291`, `032-292`, `032-293`.

## Goals and Hard Invariants

1. **Zero TypeScript `src/` or `plugins/*/dist/` edits** (D3, D13). Only `rust/` (and docs if noted) changes in Slice 9.5a.
2. **Zero new third-party crates in `Cargo.lock` for Slice 9.5a:** reuse already-locked workspace crates (`squeal-json`, `squeal-keys`, `squeal-policy`, `squeal-store`, `squeal-wire`, `squeal-worktree`, `squeal-exec`, `squeal-presence`, `squeal-hosts`, `sha2`, `rustix`, `libc`, `tempfile` in dev-dependencies).
3. **Consolidated test binary:** create exactly ONE integration test binary in `squeal-remote`: `rust/crates/squeal-remote/tests/remote.rs` (with submodules `tests/remote/settings.rs`, `tests/remote/ssh.rs`, `tests/remote/registry.rs`). Never add a separate top-level `tests/*.rs` binary per row.
4. **Zero live user store or `~/.squeal` writes:** every registry, lock, lease, control socket, and settings reader must accept explicit paths / `WorktreeEnv` / `temp_dir` / `home` so tests operate exclusively in disposable scratch directories and never touch `~/.squeal` or live user stores.
5. **Safety & style:** keep `unsafe_code = "deny"`, files <= ~300 lines (split into clean submodules), preserve D9 JSON ordering & UTF-16 `JsString` where JSON shapes cross the wire/store boundary, never pass unbounded path lists on argv, and verify tests under both normal and symlinked `TMPDIR`. Use `~/.cargo/bin/cargo` (`1.100.1`, `-j 2` on this shared host).

## Rows and Disjoint Ownership

### Sub-batch 1 (1 Codex `gpt-6.3-astra` `high` worker)

1. **`032-291`: `squeal-remote` crate scaffold, provider contracts, settings/pools config, remote-key, environment, summary, dormant & presence**
   - **Shape:** slice.
   - **Starting seam:** `rust/crates/squeal-remote/Cargo.toml` and `rust/crates/squeal-remote/src/lib.rs`, then `src/provider.rs` and `src/settings/mod.rs`.
   - **Owned files:**
     - `rust/crates/squeal-remote/Cargo.toml`
     - `rust/crates/squeal-remote/src/lib.rs`
     - `rust/crates/squeal-remote/src/provider.rs`
     - `rust/crates/squeal-remote/src/machine_gone.rs`
     - `rust/crates/squeal-remote/src/settings/**`
     - `rust/crates/squeal-remote/src/pools.rs`
     - `rust/crates/squeal-remote/src/remote_key.rs`
     - `rust/crates/squeal-remote/src/environment.rs`
     - `rust/crates/squeal-remote/src/summary.rs`
     - `rust/crates/squeal-remote/src/dormant.rs`
     - `rust/crates/squeal-remote/src/presence.rs`
     - `rust/crates/squeal-remote/tests/remote.rs`
     - `rust/crates/squeal-remote/tests/remote/settings.rs`
   - **Reference TS:**
     - `src/core/runner-host/remote/provider.ts`
     - `src/core/runner-host/remote/machine-gone.ts`
     - `src/core/runner-host/remote/settings.ts`
     - `src/core/runner-host/remote/pools.ts`
     - `src/core/runner-host/remote/providers/config.ts` (and provider config shape validation hooks so Slice 9.5c providers plug in cleanly; keep provider-specific validation modular for `ssh`, `command`, `proxmox`, `agent37`)
     - `src/core/runner-host/remote/remote-key.ts`
     - `src/core/runner-host/remote/environment.ts`
     - `src/core/runner-host/remote/summary.ts`
     - `src/core/runner-host/remote/dormant.ts`, `src/core/runner-host/remote/dormant-line.ts`
     - `src/core/runner-host/remote/presence.ts`
     - `src/core/daemon/policy-remote.ts` (cross-check with existing `squeal-policy/src/remote.rs`)
   - **Reference tests to mirror in `tests/remote/settings.rs`:**
     - `test/runner-host/remote/settings.test.ts`, `settings-defaults.test.ts`, `settings-start.test.ts`, `pools.test.ts`, `policy.test.ts`, `remote-key.test.ts`, `environment.test.ts`, `summary.test.ts`, `provider-traits.test.ts`, `provider-boundaries.test.ts`.
   - **Key requirements:**
     - Define clean, reusable domain types (`SshTarget`, `RemotePlaces`, `MachineRecord`, `MachineLease`, `MachineStatus`, `MachineCapabilities`, `SLOT_PROVIDER`, `shareable`, `RemoteMachineProvider` trait, `RemoteMachine` trait, `RemoteTunnel` handle, `MachineGone` error, `RemoteLane`, `RemoteRunner`, `WhenLost`, `RemotePool`, `RemoteStack`, etc.) that Rows `032-292`, `032-293`, and Slices 9.5b–9.5d build directly on.
     - Preserve exact D15 parity on user/project remote config resolution, defaults (`keep`, `keepHours`, `idleSleepMinutes`, `start`, `whenLost`, `whenFull`, pool/stack ordering), remote-key digest & inputs (`squeal-keys`), environment variable normalization/filtering, summary/dormant line formatting (agreeing with `squeal-sections::remote::is_dormant` and `dormant_not_run`), and worktree presence / machine scope.
     - Note: `provider_of` config parsing for `proxmox` and `agent37` can validate their config keys cleanly via a pluggable validator or dedicated config-validation helpers matching `providers/{ssh,command,proxmox/config,agent37/config}.ts` so `settings.ts` and `pools.ts` pass every `settings*.test.ts` and `pools.test.ts` scenario right away.
   - **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test -j 2 -p squeal-remote --test remote` pass (including symlinked `TMPDIR` run), covering all referenced TS test scenarios.
   - **Role:** Use `/worker`.

### Sub-batch 2 (2 parallel Codex `gpt-6.3-astra` `high` workers after `032-291` integrates)

2. **`032-292`: SSH transport, ControlMaster multiplexing, detachment, git-version, remote command probes & disk checks**
   - **Shape:** slice.
   - **Starting seam:** `rust/crates/squeal-remote/src/ssh/mod.rs`, then `src/git_version.rs`, `src/commands_there.rs`, `src/disk_check.rs`, `src/disk_recheck.rs`.
   - **Owned files:**
     - `rust/crates/squeal-remote/src/ssh/**`
     - `rust/crates/squeal-remote/src/git_version.rs`
     - `rust/crates/squeal-remote/src/commands_there.rs`
     - `rust/crates/squeal-remote/src/disk_check.rs`
     - `rust/crates/squeal-remote/src/disk_recheck.rs`
     - `rust/crates/squeal-remote/tests/remote/ssh.rs`
     - (Coordinator wires `pub mod` exports in `src/lib.rs` and `mod ssh;` in `tests/remote.rs`, or worker adds its module exports cleanly if disjoint — note: `032-292` and `032-293` must NOT conflict on `src/lib.rs` or `tests/remote.rs`; leave wiring lines isolated at bottom or let coordinator integrate.)
   - **Sibling-owned files to leave alone:** `src/registry/**`, `src/lease/**`, `src/prune/**`, `tests/remote/registry.rs`, `src/settings/**`, `src/pools.rs`.
   - **Reference TS:**
     - `src/core/runner-host/remote/ssh.ts`
     - `src/core/runner-host/remote/git-version.ts`
     - `src/core/runner-host/remote/commands-there.ts`
     - `src/core/runner-host/remote/disk-check.ts`
     - `src/core/runner-host/remote/disk-recheck.ts`
   - **Reference tests to mirror in `tests/remote/ssh.rs`:**
     - `test/runner-host/remote/ssh-multiplex.test.ts`, `ssh-detached.test.ts`, `git-version.test.ts`, `commands-there.test.ts`, `disk-check.test.ts`, `disk-recheck.test.ts`, `disk-removal-fence.test.ts`.
   - **Key requirements:**
     - Exact POSIX `shell_quote`, SSH argv construction (`BatchMode=yes`, `ConnectTimeout`, `ServerAliveInterval`, `ServerAliveCountMax`, user `sshArgs` ordering, `--` separator), ControlMaster/ControlPath short socket hashing under explicit `temp_dir` (respecting Unix `sun_path` byte limits even under long or symlinked `TMPDIR`), `multiplexed`, `close_master`, detached process-group spawning & reaping (`SIGTERM` -> `SIGKILL` bounded teardown, no orphaned `ssh` children), `ssh_run`, `spawn_ssh`, `ssh_failure` classification.
     - `git_version` probing & semver floor checks; `commands_there` & `ssh_look` (checking required commands and `--version` probes remotely); `disk_check` (`judge_disk`, `df -Pk` parsing, free bytes & percent thresholds) and `disk_recheck` (`DISK_RECHECK_MS`, `DiskRefusal`, `replacement_budget`, removal fence).
     - Test with fake executable `ssh` stubs (respecting `ETXTBSY`-safe creation + symlinked `TMPDIR`, zero real network).
   - **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test -j 2 -p squeal-remote --test remote ssh` pass (normal and symlinked `TMPDIR`).
   - **Role:** Use `/worker`.

3. **`032-293`: Machines registry (`0.1.670`-compatible), exclusive locks, claims, slot & share leases & unused/registry pruning**
   - **Shape:** slice.
   - **Starting seam:** `rust/crates/squeal-remote/src/registry/mod.rs`, then `src/lease/mod.rs` and `src/prune_unused.rs`.
   - **Owned files:**
     - `rust/crates/squeal-remote/src/registry/**` (`lock.rs`, `record.rs`, `store.rs`, `claim.rs`, `prune.rs`)
     - `rust/crates/squeal-remote/src/lease/**` (`mod.rs`, `slot.rs`, `share.rs`)
     - `rust/crates/squeal-remote/src/prune_unused.rs`
     - `rust/crates/squeal-remote/tests/remote/registry.rs`
   - **Sibling-owned files to leave alone:** `src/ssh/**`, `src/git_version.rs`, `src/commands_there.rs`, `src/disk_check.rs`, `src/disk_recheck.rs`, `tests/remote/ssh.rs`, `src/settings/**`, `src/pools.rs`.
   - **Reference TS:**
     - `src/core/runner-host/remote/registry-lock.ts`
     - `src/core/runner-host/remote/machine-record.ts`
     - `src/core/runner-host/remote/machines-store.ts`
     - `src/core/runner-host/remote/lease.ts`
     - `src/core/runner-host/remote/slot-lease.ts`
     - `src/core/runner-host/remote/share-lease.ts`
     - `src/core/runner-host/remote/machine-claim.ts`
     - `src/core/runner-host/remote/prune-registry.ts`
     - `src/core/runner-host/remote/prune-unused.ts`
   - **Reference tests to mirror in `tests/remote/registry.rs`:**
     - `test/runner-host/remote/registry-0.1.670.ts`, `registry-compat.test.ts`, `machines-lock.test.ts`, `machines-store.test.ts`, `machine-record.test.ts`, `lease.test.ts`, `lease-late-heartbeat.test.ts`, `slot-lease.test.ts`, `prune-claim.test.ts`, `prune-unused.test.ts`, `prune-races.test.ts`.
   - **Key requirements:**
     - Exact `machines.json` v1 compatibility including `0.1.670` legacy records (`with_defaults` for `template`, `lastWorktreeId`, `lease`, `shareable`, unknown extra fields tolerance, atomic temp-file + rename persistence, D9 JSON formatting).
     - `registry_lock`: exclusive lock file with PID/start-time/owner metadata, stale-lock detection & safe reclamation (using `squeal-presence` liveness probes, never racing live holders), bounded wait/timeout, and multi-process contention tests (spawning real child test helpers or multi-thread/process checks matching `machines-lock.test.ts` and `machines-writer-entry.ts`).
     - `lease`, `slot_lease` (`SLOT_PROVIDER`, `SlotKey`, claim/heartbeat/release/expiry), `share_lease` (shared-machine lease & late-heartbeat fences, `forgetting_claim`), `claim_before_use`, `prune_registry`, and `still_unused` / `prune_unused`.
     - Zero writes outside caller-supplied scratch paths.
   - **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test -j 2 -p squeal-remote --test remote registry` pass (normal and symlinked `TMPDIR`).
   - **Role:** Use `/worker`.
