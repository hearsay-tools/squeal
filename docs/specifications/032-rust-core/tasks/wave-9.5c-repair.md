# Spec 032, Wave 9.5c R1 Repair (B1–B6)

Repair brief for [Wave 9.5c review](../reviews/wave-9.5c.md) (`FAIL dfdcf2edba72f05f68e5c07a5864306bba471775`). All 6 findings (`B1`–`B6`) are proven real bugs; 0 should-fix, 0 nits.

## Guardrails

- Zero TypeScript `src/` or `plugins/` edits; zero live user store or `~/.squeal` writes.
- Keep `unsafe_code = "deny"`, files `<= ~300` lines, 1 consolidated integration test binary (`rust/crates/squeal-remote/tests/remote.rs`), Spec 029 D1 boundary tests (`boundaries.rs`) green, and ZERO `openssl`/`openssl-sys`/`native-tls`/`aws-lc-rs`/`tokio`/`reqwest`/`hyper` in `cargo tree -p squeal-remote` (host + Linux musl x64/arm64 + macOS arm64).
- Avoid Linux `ETXTBSY` in any fake shell scripts written by parallel tests (write scripts via a child `/bin/sh -c 'cat > "$1" && chmod 755 "$1"'`).
- Write a red test reproducing each blocker BEFORE fixing it; commit cleanly (one logical commit per blocker or closely related pair).

## Blockers to Fix

### B1 (`032-300`): Delayed provider wake/acquire overwrites a newer foreign-scope lease
- **Location:** `rust/crates/squeal-remote/src/machine_share/{acquire,loss,owner}.rs`, `rust/crates/squeal-remote/src/registry/share.rs` (if needed).
- **Bug:** When `reach()` wakes or re-acquires a claimed machine and the provider call takes longer than the lease TTL so another worktree/scope legitimately claims that row via `Registry::claim_lease`, the returning call calls `recording_acquired` which overwrites the row by ID without verifying current owner/scope/non-deleting status, and `self.lease.hold(&id)` silently takes the machine back from the new owner (violating Spec 026 D15.4).
- **Fix:**
  - For a reused ID (both claimed-acquire and retained-machine wake/retarget paths), in the **same locked registry edit** as publication, require that the existing row still belongs to this claimant (`worktree_id` + `scope`) and is not `deleting` (or has not been deleted/reassigned).
  - If ownership was lost (or cannot be confirmed under the lock), fail the reach cleanly (drop our local machine handle / do NOT re-hold, mutate, or release the successor's machine, and mark/discard stale handle so subsequent exit does not touch the successor's machine).
  - Keep fresh replacement of a genuinely gone ID separate.
  - **Regression tests:** reproduce the exact gated-wake foreign `claim_lease` handoff (and retained-machine wake handoff, plus `release()` / exit after lease loss) and assert the successor retains its lease and the old holder fails reach and never mutates or releases the successor's machine.

### B2 (`032-297`/`032-300`): Deleting the worktree prevents its release hook from starting
- **Location:** `rust/crates/squeal-remote/src/providers/hook/mod.rs`, `rust/crates/squeal-remote/src/providers/command/mod.rs`, `rust/crates/squeal-remote/src/machine_share/exit.rs`.
- **Bug:** `run_hook` always sets `cmd.current_dir(run.env.root())`. After the worktree directory is deleted/renamed away, `release()` fails to spawn even `/bin/sh` (`ENOENT`), leaving the registry row orphaned.
- **Fix:**
  - Allow `HookRun` to accept an explicit surviving working directory (e.g., for `release`, use `env.root()` when it exists and is accessible, otherwise fall back to an explicit surviving directory such as `env.temp_dir()` — never inheriting daemon process cwd, and never retrying an already-executed hook).
  - Keep the original worktree root, machine ID, state, and `SQUEAL_RELEASE_REASON` intact in the hook environment.
  - Cover both a removed worktree (`worktree-removed`, registry row removed) and an inaccessible/unknown root (`daemon-exit`, not `worktree-removed`).

### B3 (`032-297`/`032-300`): Daemon exit mid-fresh-command-acquire orphans a provisioned machine
- **Location:** `rust/crates/squeal-remote/src/providers/command/mod.rs`, `rust/crates/squeal-remote/src/providers/hook/process.rs`, `rust/crates/squeal-remote/src/machine_share/acquire.rs`.
- **Bug:** Calling `release()` while a fresh `command` acquire hook is mid-flight kills the hook before it prints its JSON machine ID, leaving a live provisioned machine with zero registry rows and no `daemon-exit` release.
- **Fix:**
  - Reject before spawning if already cancelled (`request.cancelled`).
  - Once fresh `command` provisioning has spawned (no `claimed` record), do NOT abort it on `cancelled` — drain its JSON answer under the configured hook `timeout_ms` deadline so `machine_share` records the returned machine and `exit` runs `daemon-exit` release exactly once, leaving the detached record (matching `providers/command.ts:225-242` and `machine-share.ts:651-666`).
  - Preserve cancellation of wake/reuse and other cancellable operations.
  - **Regression tests:** gated post-spawn acquire hook where `release()` fires after the hook creates the machine; assert reach refuses, machine is recorded, `daemon-exit` runs once, and detached row remains. Also test pre-cancelled acquire rejects without spawning.

### B4 (`032-300`): Queued `ExecLanes` opens after exit starts
- **Location:** `rust/crates/squeal-remote/src/exec_host/lanes.rs`, `rust/crates/squeal-remote/src/machine_share/mod.rs` (and any test fakes implementing `exec_host::MachineShare`).
- **Bug:** `ExecLanes::place` acquires a bare `MutexGuard` from `share.serial()` without checking whether the share has begun exiting, so a queued exec opens a tree after `release()` started.
- **Fix:**
  - Make `MachineShare::serial(&self) -> Result<MutexGuard<'_, ()>>` (or equivalent checked serial guard) check exit state under the mutex and return the exact exit error (`"the daemon's exit released the remote machine"`) if exit has started, while keeping teardown's own internal lock usable.
  - **Regression tests:** barrier test holding serial after reach, queueing `ExecLanes::begin`, starting `release()`, observing `ending()`, then dropping the barrier — assert `open` is NEVER called and `begin` returns the exit error; also test an already-running `open` that `release()` drains cleanly.

### B5 (`032-298`/`032-299`): Acquired Proxmox and Agent37 machines discard Git refresh warnings
- **Location:** `rust/crates/squeal-remote/src/provider.rs`, `rust/crates/squeal-remote/src/providers/proxmox/{acquire,machine}.rs`, `rust/crates/squeal-remote/src/providers/agent37/{mod,machine}.rs`, `rust/crates/squeal-remote/src/machine_share/{acquire,git}.rs`.
- **Bug:** `ProxmoxMachine` and `Agent37Machine` pass `&|_| {}` to `GitKeeper::sync` in both `sync_git()` and `wake()`, silently dropping Git refresh failure diagnostics (Spec 032 D15 protects warnings).
- **Fix:**
  - Carry an owned/shared logger (e.g., `Arc<dyn Fn(&str) + Send + Sync>`) from `acquire` / `MachineRequest` (or pass logger to `sync_git` AND retain on acquired machine for `wake`), keeping silent `reattach` (prune) distinct.
  - **Regression tests:** test BOTH Proxmox and Agent37 acquired machines through a failed Git refresh and subsequent retry, asserting the safe warning diagnostic is logged and `git_current()` transitions `false` then `true`.

### B6 (`032-297`): Daemon `SSL_CERT_FILE`/`SSL_CERT_DIR` disables macOS native Keychain trust
- **Location:** `rust/crates/squeal-remote/Cargo.toml`, `rust/Cargo.lock`, `rust/crates/squeal-remote/src/providers/proxy/roots.rs`, `rust/crates/squeal-remote/tests/remote/providers_core/proxy.rs`.
- **Bug:** On macOS, `roots.rs:32` skipped `rustls_native_certs::load_native_certs()` whenever ambient daemon `SSL_CERT_FILE` or `SSL_CERT_DIR` was set (even empty), losing macOS Keychain corporate CAs for registrations.
- **Fix:**
  - On macOS (`#[cfg(target_os = "macos")]`), load Keychain trust anchors directly via the already-locked `security-framework` crate (`TrustSettings::new(Domain::{User, Admin, System})` — without consulting ambient process `SSL_CERT_FILE`/`SSL_CERT_DIR`!) and remove the `rustls-native-certs` direct dependency (which also drops unused `openssl-probe`/`schannel` metadata from `Cargo.lock`!).
  - Keep bundled `webpki-roots` + OS roots + registration's content-keyed `NODE_EXTRA_CA_CERTS` & `SSL_CERT_FILE`.
  - Verify `cargo tree --locked -p squeal-remote` on host, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, and `aarch64-apple-darwin` has ZERO `openssl`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, `hyper`.
  - **Regression tests:** test in isolated child processes (with and without ambient `SSL_CERT_FILE`/`SSL_CERT_DIR` set to empty/bogus paths) that system roots + distinct registration CA file load consistently without daemon env interference (plus macOS Keychain helper compiles cleanly under `#[cfg(target_os = "macos")]`).

## Verification

1. `~/.cargo/bin/cargo fmt --check`
2. `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings`
3. `~/.cargo/bin/cargo tree --locked -p squeal-remote` (host + `x86_64-unknown-linux-musl` + `aarch64-unknown-linux-musl` + `aarch64-apple-darwin`) — 0 forbidden matches
4. `~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` on all 4 Linux cells (Node 26.13 / 22.19 × real / symlinked `TMPDIR`)
5. `git diff --check`, zero TS `src/` or `plugins/` edits, `squeal status --wait 60000 <changed-paths>`.
