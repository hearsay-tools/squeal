# Spec 032, Wave 9.5c: Pure-Rust TLS/HTTP/Proxy/WS, Providers (`ssh`, `command`, `hook`, `proxy`, `bootstrap`, `proxmox`, `agent37`), `machine-share` & `pool-router`

Coordinator brief for rows `032-297` through `032-300` (Slice 9.5c of Spec `032-rust-core` Wave 9.5).

## Scope & Guardrails (all rows)

1. **Zero TypeScript `src/` or `plugins/` edits** and **zero live user store or `~/.squeal` writes** (scratch temp dirs and isolated fake/mock servers only).
2. **Pure-Rust TLS only (human decision settling Open Question #4, 2026-12-15):**
   - Use `rustls` (with `default-features = false, features = ["ring", "std", "tls12"]` — NO `aws-lc-rs`, NO CMake) + `rustls-pemfile` + `webpki-roots` + `rustls-native-certs`.
   - **NEVER add `openssl-sys` or `native-tls`** anywhere in the dependency tree (`cargo tree -p squeal-remote` must show zero matches for `openssl` or `native-tls`, keeping Linux static `musl` builds clean for Wave 11).
   - No async runtime (`tokio`/`reqwest`/`hyper`) is needed; TypeScript uses raw `node:net`, `node:tls`, and `node:http` with explicit `CONNECT` tunnels and pre-HTTP certificate/fingerprint verification, which maps directly to synchronous `std::net::TcpStream` + `rustls::StreamOwned` + a small, exact HTTP/1.1 & RFC 6455 codec.
3. **Provider boundary discipline (Spec 029 D1):**
   - `tests/remote/settings/boundaries.rs` enforces statically that no vendor names (`proxmox`, `agent37`) or direct `providers::<vendor>` imports appear outside `src/providers/mod.rs` and `src/settings/providers/mod.rs` (and each vendor's own subtree).
   - Shared provider helpers (`proxy`, `http`, `config`, `hook`, `bootstrap`) live directly under `src/providers/` and MUST NOT reference any vendor (`ssh`, `command`, `proxmox`, `agent37`).
   - Core modules (`machine_share`, `lease_wait`, `pool_router`) MUST talk to providers strictly through `crate::providers::provider_of` / `crate::provider::RemoteMachineProvider`.
4. **Safety, code style, and test-binary discipline:**
   - `unsafe_code = "deny"` everywhere. Keep Rust files `<= ~300` lines (split cleanly into submodules).
   - Keep **1 consolidated integration test binary** in `squeal-remote` (`rust/crates/squeal-remote/tests/remote.rs` with submodules under `tests/remote/`). Do not add new `tests/*.rs` binaries.
   - Use explicit `WorktreeEnv` / `temp_dir` (never mutate process-global env or read real `~/.squeal`).
   - Bound all git/tar/subprocess waits, child shutdowns, and HTTP response sizes; never log or echo proxy/API credentials or raw peer certificate/error text when `safeReason` / `peer-text` redaction applies.
   - Use `~/.cargo/bin/cargo` (pinned `1.100.1`, `-j 2` on this shared host).
5. **D15 parity calibration (human decision 2026-12-15):**
   - Preserve exact protocol, TLS/CA/fingerprint/proxy security semantics (abort before sending any HTTP byte or token on fingerprint/CA mismatch, never leak credentials or proxy peer text), SSH/tunnel lifecycle, lock/lease/registry format, error/refusal semantics, and cross-platform behavior (Linux + macOS, normal + symlinked `TMPDIR`, Node 26.13 & 22.19 where JS interactions apply).
   - Do not invent synthetic JS/Node-internal fuzz workarounds (e.g. lone surrogates in synthetic URLs or lossy `readdir` quirks); document any benign D15 divergence cleanly in module notes.

## Execution Order

- **Sub-batch 1 (`032-297`):** Pure-Rust TLS/HTTP/proxy transport + `config`, `hook`, `ssh`, `command` providers + shared `bootstrap/*` (commits `Cargo.toml` + `Cargo.lock` once).
- **Sub-batch 2 (`032-298` and `032-299` in parallel, disjoint subtrees):** Proxmox provider (`src/providers/proxmox/**`) and Agent37 / boat.dev provider (`src/providers/agent37/**`). Coordinator wires module stubs before dispatch.
- **Sub-batch 3 (`032-300`):** Provider registry (`src/providers/mod.rs`), `machine_share/**`, `lease_wait.rs`, and `pool_router/**` (wiring `DiskRecheck`, `ReplacementBudget`, `RemovalFence` from `032-292`, and `exec_host::MachineShare` from `032-296`).

---

## Row `032-297`: Pure-Rust TLS/HTTP/proxy transport, `ssh`/`command`/`hook` providers & shared `bootstrap/*`

- **TypeScript references:**
  - `src/core/runner-host/remote/providers/{config,hook,proxy,ssh,command}.ts`
  - `src/core/runner-host/remote/providers/bootstrap/{abort,bundle-cache,git-index,git-keeper,git-tree,index,node,ssh-ready,timing,tools,unusable}.ts`
  - Reference tests: `test/runner-host/remote/providers/{proxy,trust-cache,bootstrap-node,bootstrap-ssh-ready,bootstrap-ssh-ready-deadline}.test.ts`, `test/runner-host/remote/{providers-ssh,providers-command}.test.ts`, `test/runner-host/remote/providers/{proxy-servers,fake-ssh}.ts`, `test/runner-host/remote/command-machine-fixture.ts`.
- **Owned paths:**
  - `rust/crates/squeal-remote/Cargo.toml`, `rust/Cargo.lock`
  - `rust/crates/squeal-remote/src/lib.rs` (add `pub mod providers;`)
  - `rust/crates/squeal-remote/src/providers/{mod,config,hook,proxy,ssh,command}.rs` (or submodules under those names), `rust/crates/squeal-remote/src/providers/http/**` (shared pure-Rust TLS + HTTP/1.1 client), `rust/crates/squeal-remote/src/providers/bootstrap/**`
  - `rust/crates/squeal-remote/tests/remote.rs` (wire `mod providers_core;`) and `rust/crates/squeal-remote/tests/remote/providers_core/**`
- **Key contracts:**
  - `Cargo.toml` / `Cargo.lock`: pure-Rust `rustls` (`ring` + `std` + `tls12`, `default-features = false`), `rustls-pemfile`, `webpki-roots`, `rustls-native-certs` (and pure-Rust `rcgen` in `[dev-dependencies]` if used for in-process TLS test certs). Verify `cargo tree -p squeal-remote` contains ZERO `openssl`, `openssl-sys`, `native-tls`, or `aws-lc-rs`.
  - `providers/http`: expose clean reusable synchronous TLS & HTTP/1.1 transport for `proxy`, `proxmox` (`032-298`), and `agent37` (`032-299`):
    - TLS trust modes: `System` (bundled `webpki-roots` + OS certs + `NODE_EXTRA_CA_CERTS` + `SSL_CERT_FILE` content-keyed cache), `Ca { pem, server_name }`, `Fingerprint { sha256_colon_hex }` (constant-time SHA-256 leaf DER comparison inside `ServerCertVerifier` *before* any HTTP byte leaves the process, returning a typed `FingerprintMismatch { expected, actual }`), and `Insecure`.
    - Explicit SNI / IP handling (send SNI for hostnames or explicit `server_name`, never raw IP as DNS SNI unless overridden; IP SAN verification works for IPv4/IPv6).
    - Direct TCP or `CONNECT`-tunneled TLS stream (`TlsStream` over `TcpStream`, plus a raw stream option for `agent37` WebSocket upgrade over TLS/proxy), timeouts, and `AtomicBool` cancellation.
  - `providers/proxy`: exact parity with `proxy.ts` — `LocalError`, `safe_reason` (never leak proxy credentials or peer text/cert subjects), `ProxyChoice`, `proxy_choice_of`, `clean_proxy_url`, `proxy_keys_problem`, `bypasses_proxy` (`no_proxy`/`NO_PROXY` with wildcard, leading dot, port filter, IPv6 brackets), `resolve_proxy` (`proxy: false`, literal URL, `proxyEnv` fail-closed when unset/empty/invalid, `HTTPS_PROXY`/`https_proxy`), `proxy_name` (`host:port` without userinfo), content-keyed `trusted_roots(env)` cache (`NODE_EXTRA_CA_CERTS` + `SSL_CERT_FILE`), and `connect_through` (`CONNECT host:port HTTP/1.1` over `http:` or `https:` proxy with `Proxy-Authorization: Basic` redacted from errors/logs).
  - `providers/config` & `providers/hook`: hook execution with `WorktreeEnv`, timeout, cancellation, stdin/stdout JSON contract, non-zero exit / invalid JSON errors.
  - `providers/ssh` & `providers/command`: `RemoteMachineProvider` + `RemoteMachine` implementations matching `ssh.ts` and `command.ts` (including `acquire`, `reattach`, `wake`, `sleep`, `release`, `MachineGone` detection, state preservation, `ephemeral_host_key`/`sleep_on_idle`/`has_git_repository`).
  - `providers/bootstrap/**`: full port of all 11 files (`abort`, `timing`, `tools`, `unusable`, `ssh_ready`, `node`, `bundle_cache`, `git_index`, `git_keeper`, `git_tree`, `mod.rs`) ready for both `proxmox` (`032-298`) and `agent37` (`032-299`).
  - `tests/remote/settings/boundaries.rs` must remain green!

---

## Row `032-298`: Proxmox remote provider (`providers/proxmox/*`)

- **TypeScript references:**
  - `src/core/runner-host/remote/providers/proxmox/{acquire,api,config,disk,index,ip,machine,peer-text,tls}.ts`
  - Reference tests: `test/runner-host/remote/providers/proxmox-{config,tls,api,proxy,inspecting-proxy,acquire,machine}.test.ts` and `proxmox-api-mock.ts`.
- **Owned paths:**
  - `rust/crates/squeal-remote/src/providers/proxmox/**`
  - `rust/crates/squeal-remote/tests/remote/proxmox/**` (wired via stub from `tests/remote.rs`)
- **Key contracts:**
  - Exact parity with Proxmox VE API client (`api.ts`), TLS trust modes (`system`, `ca` + `serverName`, `fingerprint` verified before any HTTP byte/token leaves the process, `insecure`), proxy + TLS-inspecting proxy redaction (`peer-text.ts`, `safe_reason`), VM/LXC config validation & template digest, clone/start/stop/delete/UPID task polling (`acquire.ts`, `machine.ts`), QEMU guest-agent & IP discovery (`ip.ts`), disk check (`disk.ts`), and `bootstrap` integration (`index.ts`).
  - Reuses `super::http`, `super::proxy`, `super::bootstrap`, `super::config` — NEVER imports `ssh`, `command`, or `agent37`.

---

## Row `032-299`: Agent37 / boat.dev remote provider (`providers/agent37/*`)

- **TypeScript references:**
  - `src/core/runner-host/remote/providers/agent37/{api,bootstrap,bundle-cache,config,git-index,index,machine,net,tunnel,websocket}.ts`
  - Reference tests: `test/runner-host/remote/providers/agent37{,-api,-attached,-bundle-cache,-git-index,-git-sync,-node,-proxy,-tunnel-close}.test.ts` and `agent37-{api-mock,servers}.ts`.
- **Owned paths:**
  - `rust/crates/squeal-remote/src/providers/agent37/**`
  - `rust/crates/squeal-remote/tests/remote/agent37/**` (wired via stub from `tests/remote.rs`)
- **Key contracts:**
  - Exact parity with Agent37 REST API (`api.ts`), network/proxy routing (`net.ts`), pure-Rust RFC 6455 WebSocket client (`websocket.ts` — upgrade request/accept validation, masked client frames, 7/16/64-bit server frame decoder, ping/pong/close, safe refusal messages never leaking credentials/headers), local TCP-to-WebSocket SSH tunnel (`tunnel.ts` — localhost bind, clean teardown & `RemoteTunnel` impl, proxy + TLS support), `machine.ts`, `config.ts`, `bootstrap`/`bundle-cache`/`git-index` wrappers, and `index.ts` provider (`acquire`, `reattach`, `wake`, `sleep`, `release`, `git_current`, `sync_git`).
  - Reuses `super::http`, `super::proxy`, `super::bootstrap`, `super::config` — NEVER imports `ssh`, `command`, or `proxmox`.

---

## Row `032-300`: Provider registry, `machine-share`, `lease-wait` & `pool-router`

- **TypeScript references:**
  - `src/core/runner-host/remote/providers/index.ts`
  - `src/core/runner-host/remote/{machine-share,lease-wait,pool-router}.ts`
  - Reference tests: `test/runner-host/remote/{machine-share,machine-share-exit,machine-share-gone,machine-share-lease,machine-share-lease-lost,machine-share-wake-ip,pool-router,pool-router-async-members,pool-router-bind,pool-router-full,pool-router-live,pool-router-wait,slot-tree-pool,prune-pools,prune-pools-agent37,prune-unused-agent37,exec-router}.test.ts` and `{share,pool-router}-fixture.ts`.
- **Owned paths:**
  - `rust/crates/squeal-remote/src/lib.rs` (add `pub mod lease_wait; pub mod machine_share; pub mod pool_router;`)
  - `rust/crates/squeal-remote/src/providers/mod.rs` (wire all 4 providers: `ssh`, `command`, `agent37`, `proxmox`)
  - `rust/crates/squeal-remote/src/{lease_wait.rs,machine_share/**,pool_router/**}`
  - `rust/crates/squeal-remote/tests/remote.rs` (wire `mod pool_router;`) and `rust/crates/squeal-remote/tests/remote/pool_router/**`
- **Key contracts:**
  - Full `machine_share`: shared machine acquisition, reattach, wake (updating changed SSH address in registry), idle sleep timer, lease heartbeat & loss detection, `MachineGone` replacement, `DiskRecheck` / `ReplacementBudget` / `RemovalFence` (`claim_removal -> remove -> forget_claim`) integration from `032-292`, clean daemon-exit release, and implementing `crate::exec_host::MachineShare` from `032-296`.
  - Full `lease_wait`: waiting on shared/slot leases with cancellation, expiry, and wakeups.
  - Full `pool_router`: ordered pool member routing, bind/unbind, async member readiness, pool-full waiting, slot-tree pools, `exec_router` integration with `exec_host::ExecLanes`, and pool-aware prune (`prune_pools`, `prune_unused`).
  - Keep `tests/remote/settings/boundaries.rs` green (zero vendor strings or vendor imports in `machine_share`, `lease_wait`, or `pool_router`).

## Verification Requirements (each worker before reporting done)

1. `~/.cargo/bin/cargo fmt --check` (from `rust/`).
2. `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings`.
3. `~/.cargo/bin/cargo tree -p squeal-remote` — confirm ZERO `openssl`, `openssl-sys`, `native-tls`, or `aws-lc-rs`.
4. `~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` on normal `TMPDIR` AND symlinked `TMPDIR` (and Node 22.19 where JS runner-host interactions apply).
5. `git diff --check` clean, zero TS `src/` or `plugins/` edits, and Squeal affected status check (`squeal status --wait 60000 <changed-paths>`).
