# Spec 032, Wave 9.5d: Remote Lanes, Engine/Daemon/Scheduler/Retry/Status Integration & `squeal-cli` (`pools`/`remote`, `remote-tunnel`, `exec-ssh`)

Coordinator brief for rows `032-301` through `032-303` (Slice 9.5d — the FINAL slice of Spec `032-rust-core` Wave 9.5).

## Scope & Guardrails (all rows)

1. **Zero TypeScript `src/` or `plugins/` edits** and **zero live user store or `~/.squeal` writes** (explicitly initialized scratch clones, temp dirs, fake SSH, and mock servers only).
2. **Pure-Rust TLS & musl cleanliness (Open Question #4):** ZERO `openssl`, `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, or `hyper` anywhere in `cargo tree -p squeal-remote`, `squeal-cli`, `squeal-engine`, or `squeal-daemon`.
3. **Wave 7q D2 invariant (`squeal-cli` independence):** `squeal-cli` depends on `squeal-remote` and MUST NOT depend on `squeal-daemon` (`cargo tree --locked -p squeal-cli` must have zero `squeal-daemon` matches). For `squeal pools sleep` contacting a live daemon, speak directly over the daemon Unix socket (`squeal-store` socket path + `squeal-json` NDJSON).
4. **Safety, boundaries, and test-binary discipline:**
   - `unsafe_code = "deny"` everywhere. Keep Rust files `<= ~300` lines.
   - Keep **1 consolidated integration test binary** in `squeal-remote` (`tests/remote.rs`) and preserve consolidated test binaries in `squeal-engine`, `squeal-daemon`, and `squeal-cli` (do NOT add new `tests/*.rs` binaries per row).
   - Keep Spec 029 D1 boundary tests (`squeal-remote/tests/remote/settings/boundaries.rs`) green: ZERO vendor strings (`proxmox`, `agent37`) or direct vendor imports in `admission`, `lane`, `daemon_lane`, `policy_remote`, `squeal-engine`, `squeal-daemon`, or `squeal-cli` (except `remote-tunnel agent37` CLI entry where TS explicitly dispatches `agent37`).
   - **Never hold a SQLite read or write transaction across SSH, HTTP, provider, or external waits.**
   - Use explicit `WorktreeEnv` / `temp_dir`; write fake shell scripts in parallel tests via child `/bin/sh -c 'cat > "$1" && chmod 755 "$1"'` to prevent Linux `ETXTBSY`.
   - Use `~/.cargo/bin/cargo` (`-j 2` on this shared host).
5. **D15 parity calibration (human decision 2026-12-15):**
   - Preserve exact protocol, TLS/proxy security, SSH/tunnel exit codes (0/2/255), lock/lease/registry format, CLI stdout/stderr/exit/machine-output, provenance, safety, and cross-platform behavior (Linux + macOS, normal + symlinked `TMPDIR`, Node 26.13 & 22.19).
   - Do not invent synthetic JS/Node-internal fuzz workarounds; document benign D15 divergences cleanly.

## Execution Order

- **Sub-batch 1 (`032-301`):** Folded Wave 9.5c `R3-B1` + Wave 9.5b nit `N1` + full `admission`, `lane/**`, `daemon_lane/**`, and `policy_remote` inside `squeal-remote`.
- **Sub-batch 2 (`032-302` and `032-303` in parallel, disjoint crates):** Coordinator wires `squeal-remote = { path = "../squeal-remote" }` into `squeal-engine`, `squeal-daemon`, and `squeal-cli` `Cargo.toml` + `Cargo.lock` once before dispatch. Then `032-302` integrates `squeal-scheduler`/`squeal-engine`/`squeal-daemon`/`squeal-status`, and `032-303` wires `squeal-cli` (`pools`/`remote`, `remote-tunnel`, `remote-outage-text`, `exec-ssh`).

---

## Row `032-301`: Remote lanes, admission, planning, proof, compare, `daemon-lane` & `policy-remote` (plus carried `R3-B1` and `N1`)

- **Carried fixes (MUST be completed & tested in `032-301`):**
  1. **Wave 9.5c `R3-B1` (human decision `askSeq: 4721`, `reviews/wave-9.5c-r3.md:44-61`):** In `rust/crates/squeal-remote/src/machine_share/acquire.rs`, carry the worktree's own claimed non-deleting private predecessor into checked publication (`PendingFresh::record` and pending retry). Under the checked lock (`Registry::try_change`), revalidate that it is still this worktree's non-deleting private row and replace just that row atomically with the shared lease (including same-ID upgrade). Never exempt foreign, shared, ambiguous, or deleting collisions; do not revert to unchecked `record`. Add regression tests in `tests/remote/pool_router/publication.rs` covering same-ID and different-ID private-to-shared `command` transitions through 3 consecutive start/reach/release cycles, transient publication failure, and successor takeover (assert no extra provisioning, no stale Awake row, 1 detached shared row on clean exit, no release of a successor).
  2. **Wave 9.5b nit `N1` (`reviews/wave-9.5b-r2.md:67`):** In `rust/crates/squeal-remote/tests/remote/connect/force.rs`, pass `beforeForce: true` on the run request and assert it in the fake peer.
- **TypeScript references (read-only — zero TS `src/` edits!):**
  - `src/core/runner-host/remote/{admission,lane,lane-commands,lane-compare,lane-planning,lane-proof,lane-repository,lane-tiers,daemon-lane}.ts`
  - `src/core/daemon/policy-remote.ts`
  - Reference tests: `test/runner-host/remote/{admission,admission-expiry,lane,lane-*,daemon-lane,daemon-lane-*,daemon-disk-recovery,daemon-remote-key,daemon-verified-machine,vitest-lanes,jest-remote,remote-provenance}.test.ts` and `lane-{fixture,ready}.ts`.
- **Owned paths:**
  - `rust/crates/squeal-remote/src/{lib.rs,machine_share/acquire.rs,admission.rs,policy_remote.rs,lane/**,daemon_lane/**}`
  - `rust/crates/squeal-remote/tests/remote.rs`, `tests/remote/connect/force.rs`, `tests/remote/pool_router/publication.rs`, `tests/remote/lane/**`
  - Do NOT edit `Cargo.toml`, `Cargo.lock`, or crates outside `squeal-remote/`.
- **Key contracts:**
  - `admission`: per-lane / per-machine concurrency permits, expiry, cancellation, release on drop/completion.
  - `lane/**`: full port of `lane.ts` + `lane-{commands,compare,planning,proof,repository,tiers}.ts` — remote host lifecycle, git vs tar tree sync, remote command/version/disk/setup/install checks, drift & config-drift invalidation, `created-by-run` files, declared selection & `stale-untracked-copy` run-id lifetime, proof runtime & coverage pull, mid-run edits, outage-before / reconnect / repair, tier planning, Vitest lanes & Jest remote support, remote provenance.
  - `daemon_lane/**`: full port of `daemon-lane.ts` integrating `PoolRouter` (`PoolRemote` impl with `exec_lanes()`), `SharedMachine` (`PoolContext::share_options`, `git_lease`, `serial_work`, `check_disk`), dormant/wake transitions, `reach_now`, idle sleep & exit shutdown drain, verified machine checks, `remote-key`, disk recovery, and summary emission (`Summary`).
  - `policy_remote`: full port of `src/core/daemon/policy-remote.ts` (lane eligibility, stack/policy resolution, allowed/used runner policy for `RouterOptions`).
  - Keep Spec 029 D1 boundary suite (`boundaries.rs`) green!

---

## Row `032-302`: Engine, daemon, scheduler, retry & status remote integration

- **TypeScript references (read-only — zero TS `src/` edits!):**
  - `src/core/daemon/runner-assembly/remote.ts`, `src/core/retry/remote.ts`, `src/core/scheduler/remote-unbound.ts`, `src/core/status/remote-status.ts` (verify `squeal-status`/`squeal-sections`/`squeal-text` parity + wire daemon `remoteSummary` meta & `listingFailed` / `remoteDormant` / `remoteLeaseWait` publication).
  - Daemon socket handlers for `remote-sleep`, `remote-reach-now`, `exec-begin`, `exec-end`, `exec-reconcile` (`src/core/daemon/`).
  - Reference tests: `test/daemon/runner-assembly/remote-*.test.ts`, `test/daemon/{assembly-exit-remote,exec-requests,remote-prune-sentinel,remote-prune-start,remote-reach-now,dormant-listing*}.test.ts`, `test/scheduler/{dormant-remote,remote-*,tier-plan-remote,promoted-remote,runtime-files-created-by-run-remote}.test.ts`, `test/status/remote-*.test.ts`.
- **Owned paths:**
  - `rust/crates/squeal-scheduler/src/**`, `rust/crates/squeal-scheduler/tests/**`
  - `rust/crates/squeal-engine/src/**`, `rust/crates/squeal-engine/tests/**`
  - `rust/crates/squeal-daemon/src/**`, `rust/crates/squeal-daemon/tests/**`
  - `rust/crates/squeal-status/src/**`, `rust/crates/squeal-status/tests/**` (only if any remote-status gap needs closing)
  - Do NOT edit `squeal-cli/` or `Cargo.lock` (coordinator pre-wires workspace deps before Sub-batch 2).
- **Key contracts:**
  - Wire `squeal_remote::{daemon_lane, pool_router, policy_remote, exec_host}` into `squeal-engine` runner assembly and `squeal-daemon` clone service (including `remote-sleep`, `remote-reach-now`, `exec-begin`/`exec-end`/`exec-reconcile`, startup prune sentinel/check, clean exit drain of remote lanes/machines).
  - Wire `remote_unbound` in `squeal-scheduler` and remote retry classification (`src/core/retry/remote.ts`) so remote outages/dormant/lease-wait/lost-machine states flow cleanly through scheduler, store (`remoteSummary` meta, `remoteDormant`, `remoteLeaseWait`, `listingFailed`), and `squeal-status`.
  - **NEVER hold a SQLite read or write transaction across any SSH, HTTP, or provider wait.**
  - Scratch-clone tests only — ZERO writes to live user stores or `~/.squeal`.

---

## Row `032-303`: `squeal-cli` `pools`/`remote`, `remote-tunnel`, `remote-outage-text` & `exec-ssh` (preserving `squeal-cli` independence from `squeal-daemon`)

- **TypeScript references (read-only — zero TS `src/` edits!):**
  - `src/cli/remote.ts` (`squeal pools` + hidden deprecated alias `squeal remote`: `list`, `sleep`, `prune`), `src/cli/remote-list.ts`, `src/cli/remote-tunnel.ts` (`squeal remote-tunnel agent37 <id> ...`), `src/cli/remote-outage-text.ts`, `src/cli/exec-ssh.ts`.
  - Reference tests: `test/cli/{remote,remote-pools,remote-tunnel,remote-tunnel-proxy,remote-outage-diagnostics,remote-outage-retry,remote-lost-asked,remote-lost-idle-wait,remote-refused-selection,remote-unbound-verdict,exec}.test.ts`, `test/runner-host/remote/providers/{proxmox,agent37}-remote-cli.test.ts`.
- **Owned paths:**
  - `rust/crates/squeal-cli/src/{main.rs,remote/**,exec_ssh.rs,outage_text.rs}` (and `status.rs` if outage text integrates there)
  - `rust/crates/squeal-cli/tests/**` (keep consolidated CLI integration test binary `tests/cli.rs`!)
  - Do NOT edit `squeal-daemon/`, `squeal-engine/`, `squeal-scheduler/`, or `Cargo.lock` (coordinator pre-wires `squeal-remote` into `squeal-cli/Cargo.toml` before Sub-batch 2).
- **Key contracts:**
  - **Wave 7q D2 invariant:** `cargo tree --locked -p squeal-cli` MUST NOT contain `squeal-daemon` (and ZERO `openssl`/`native-tls`/`aws-lc-rs`). Contact a running daemon for `squeal pools sleep` directly over the Unix domain socket (`squeal_store` + `squeal_json`).
  - `squeal pools` (and hidden alias `squeal remote`): `list` (`--json`, template/lease age/unleased keep countdown, shareable-vs-removed tail count), `sleep` (ask running daemon first over Unix socket; fallback to direct `reattach` + `sleep` when no daemon holds it; leave non-sleeping static `ssh` untouched), `prune` (`--dry-run`, removed worktrees + unused hours + keep cap, live outcome reporting).
  - `squeal remote-tunnel agent37 <instance-id> [--api-key-env <NAME>] [--host <host>] [--port <port>] [--proxy <url> | --proxy-env <NAME> | --no-proxy]`: hidden `ProxyCommand` wired to `squeal_remote::providers::agent37::run_tunnel` with nonblocking stdin/stdout, exit `0` on clean stream end, `2` on usage error, `255` (`TUNNEL_FAILED`) on upgrade/open failure, diagnostics strictly on stderr (never stdout!), zero credential/header reflection.
  - `remote-outage-text` & `exec-ssh`: exact parity with `remote-outage-text.ts` and `exec-ssh.ts` (`pid_file`, `remote_script`, `-t` only when stdin is a TTY, remote signal forwarding over shared `ControlPath` with fallback to local `ssh` signal).
  - Verify existing `test/contracts/cli/` parity tests stay 100% green alongside the new remote CLI tests on Node 26.13 & Node 22.19!

## Verification Requirements (each worker before reporting done)

1. `~/.cargo/bin/cargo fmt --check` (from `rust/`).
2. `~/.cargo/bin/cargo clippy --locked -j 2 -p <touched-crates> --all-targets -- -D warnings`.
3. `~/.cargo/bin/cargo tree --locked -p squeal-remote` (and `-p squeal-cli` for `032-303`) — confirm ZERO `openssl`/`native-tls`/`aws-lc-rs`, and ZERO `squeal-daemon` in `squeal-cli`.
4. Run touched Cargo integration tests on normal `TMPDIR` AND symlinked `TMPDIR` (and Node 26.13 + Node 22.19 where JS runner-host interactions apply).
5. `git diff --check` clean, zero TS `src/` or `plugins/` edits, and Squeal affected status check (`squeal status --wait 60000 <changed-paths>`).
