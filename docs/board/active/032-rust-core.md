# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Waves 0 through 7, Wave 7q (Slices 7q-a `6bc604c9dc`, 7q-b `dd3e5622da`), Wave 8 (8a `2929ac3b65`, 8b `fc680ea63a`), Wave 9a (import graphs and `squeal impact` `ba2b358e8d`), Wave 9b (native `tree-sitter` complexity, bounded keeper listings `032-27`, and `lint` `351cb4eacd`), and Wave 9c (`squeal checks` `032-56`/`032-256`, `squeal-ci` `032-24..26`, folded `018-75`, and removal of all 5 Wave 9 `KNOWN` gaps `a985551d8a`) landed on `main` (coordinator `d21c1c3e`). Option A complete (2026-12-15): stopped cleanly after Wave 9 landed on `main`. Human roadmap amendment (2026-12-14, task `152e8132`): Wave 9.5 (native Rust remote execution) added to D12 after Wave 9 and before the Wave 10 kit/bench gate. Waves 9.5 through 12 are the roadmap of spec D12; their rows are written when the next coordinator starts. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

No active Wave 0 through Wave 9 rows remain; Wave 9.5 (Slices 9.5a through 9.5d) is active below; Waves 10 through 12 await the final release coordinator after human review.

### Wave 9.5: Native Rust Remote Execution (D12 roadmap amendment, 2026-12-14)

#### Slice 9.5a: `squeal-remote` foundations — settings, SSH transport & machines registry (`tasks/wave-9.5a.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-291 Wave 9.5a: `squeal-remote` scaffold, provider contracts, settings, pools config, remote-key, environment, summary, dormant & presence | review (2a58caab31) | `rust/crates/squeal-remote/{Cargo.toml,src/{lib,provider,machine_gone,pools,remote_key,environment,summary,dormant,presence}.rs,src/settings/**,tests/remote.rs,tests/remote/settings.rs}`; `tasks/wave-9.5a.md` | `squeal-remote` compiles with zero new third-party crates, zero `unsafe`, and consolidated `tests/remote.rs` passes settings/pools/policy/remote-key/environment/summary/provider-traits parity |
| 032-292 Wave 9.5a: SSH transport, ControlMaster multiplexing, detachment, git-version, remote command probes & disk checks | review (a195b719ba) | `rust/crates/squeal-remote/src/{ssh/**,git_version.rs,commands_there.rs,disk_check.rs,disk_recheck.rs}`, `tests/remote/ssh.rs`; `tasks/wave-9.5a.md` | Fake-SSH integration tests pass `ssh-multiplex`, `ssh-detached`, `git-version`, `commands-there`, `disk-check`, `disk-recheck`, and `disk-removal-fence` under normal and symlinked `TMPDIR` |
| 032-293 Wave 9.5a: Machines registry (`0.1.670`-compatible), exclusive locks, claims, slot & share leases & unused/registry pruning | review (84b27f6072) | `rust/crates/squeal-remote/src/{registry/**,lease/**,prune_unused.rs}`, `tests/remote/registry.rs`; `tasks/wave-9.5a.md` | Scratch-dir tests pass `registry-compat` (`0.1.670`), `machines-lock`, `machines-store`, `machine-record`, `lease`, `lease-late-heartbeat`, `slot-lease`, `prune-claim`, `prune-unused`, and `prune-races` |

#### Slice 9.5b: Tree sync, remote bundle & install, coverage pull, `connect` & `exec-host`

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-294 Wave 9.5b: Tar framing, blob-cache, bundle transfer, package-manager, remote-setup & tree-install | planned | `rust/crates/squeal-remote/src/{tar.rs,blob_cache.rs,bundle.rs,package_manager.rs,remote_setup.rs,tree_install.rs}`, `tests/remote/bundle.rs` | Parity tests pass `tar`, `blob-cache`, `bundle`, `package-manager`, `remote-setup`, and `tree-install` scenarios |
| 032-295 Wave 9.5b: Tree sync, git diffing, raw-byte paths, tree-lock, tree-owner, tree-wire & tree-host | planned | `rust/crates/squeal-remote/src/tree/**`, `tests/remote/tree.rs` | Parity tests pass `tree`, `tree-git`, `tree-dirty`, `tree-byte-names`, `stale-untracked-copy`, `declared-selection`, `tree-owner`, `tree-host*` scenarios with bounded git/tar stdin |
| 032-296 Wave 9.5b: Remote host connection (`connect`), coverage pull, remote `exec-host` & full `prune` | planned | `rust/crates/squeal-remote/src/{connect/**,coverage.rs,exec_host.rs,prune.rs}`, `tests/remote/connect.rs` | Fake-SSH + real Node 26/22.19 tests pass `connect*`, `remote-coverage`, `exec-lane`, `prune`, `prune-abort`, and `prune-keep` |

#### Slice 9.5c: Pure-Rust TLS/HTTP/WS, all providers (`ssh`, `command`, `hook`, `proxy`, `bootstrap`, `proxmox`, `agent37`), `machine-share` & `pool-router`

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-297 Wave 9.5c: Pure-Rust TLS/HTTP/proxy/WS transport, `ssh`/`command`/`hook`/`proxy` providers & shared `bootstrap/*` | planned | `rust/crates/squeal-remote/src/providers/{tls.rs,proxy.rs,ssh.rs,command.rs,hook.rs,bootstrap/**}`, `tests/remote/providers_core.rs` | Zero `openssl-sys`/`native-tls`; pure-Rust `rustls` TLS + HTTP CONNECT proxy + `ssh`/`command`/`hook`/`bootstrap` parity tests pass |
| 032-298 Wave 9.5c: Proxmox remote provider (`providers/proxmox/*`) | planned | `rust/crates/squeal-remote/src/providers/proxmox/**`, `tests/remote/proxmox.rs` | Mock Proxmox HTTPS + inspecting-proxy tests pass all `proxmox-*.test.ts` scenarios (CA/fingerprint pinning, acquire, ip, disk, machine) |
| 032-299 Wave 9.5c: Agent37 / boat.dev remote provider (`providers/agent37/*`) | planned | `rust/crates/squeal-remote/src/providers/agent37/**`, `tests/remote/agent37.rs` | Mock Agent37 API/WebSocket/tunnel/proxy tests pass all `agent37*.test.ts` scenarios |
| 032-300 Wave 9.5c: Provider registry, `machine-share`, `lease-wait` & `pool-router` | planned | `rust/crates/squeal-remote/src/{providers/mod.rs,machine_share/**,lease_wait.rs,pool_router/**}`, `tests/remote/pool_router.rs` | Parity tests pass `machine-share*`, `pool-router*`, `slot-tree-pool`, `prune-pools*`, and `exec-router` |

#### Slice 9.5d: Remote lanes, daemon/engine/scheduler/retry/status integration & `squeal-cli` (`remote`, `exec-ssh`) wiring

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-301 Wave 9.5d: Remote lanes, admission, planning, proof, compare & `daemon-lane` | planned | `rust/crates/squeal-remote/src/{admission.rs,lane/**,daemon_lane/**}`, `tests/remote/lane.rs` | Parity tests pass `admission*`, `lane*`, `daemon-lane*`, `vitest-lanes`, and `jest-remote` scenarios |
| 032-302 Wave 9.5d: Engine, daemon, scheduler, retry & status remote integration | planned | `rust/crates/{squeal-engine,squeal-daemon,squeal-scheduler,squeal-status}/src/**` (remote assembly, retry, unbound, remote-status) | Scratch-daemon & scheduler tests pass `test/scheduler/*remote*`, `test/daemon/*remote*`, and `test/status/remote*` parity without holding SQLite tx across remote waits |
| 032-303 Wave 9.5d: `squeal-cli` `remote` & `exec-ssh` commands (preserving `squeal-cli` independence from `squeal-daemon`) | planned | `rust/crates/squeal-cli/src/{remote/**,exec_ssh.rs,main.rs}`, `rust/crates/squeal-cli/tests/remote/**` | `squeal-cli` depends on `squeal-remote` and NOT `squeal-daemon`; `remote`, `remote-list`, `remote-tunnel`, `remote-outage-text`, and `exec-ssh` pass CLI parity on Node 26 & 22.19 |

### Carried after Wave 7 (coordinator `4987e069`)

Pause for human inspection and a separate daemon subtraction pass. Waves 8 and 9 await new dispatches in smaller landable slices. No release, live store writes or public launcher. See `specifications/032-rust-core/status.md`, `tasks/wave-7.md`, the Wave 7 reviews and `quality/2026-12-4.md` (Q3 belongs with mixed hosts).

- Use explicitly initialized disposable clones. Read `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/NOTES.md`, the daemon's `src/service/NOTES.md` and `tests/hook_process/history/NOTES.md`. Preserve the owner, registration, generation, turn and original deadline. Do not retry an ambiguous mutation. No waiting on Git under a transaction. The scratch stores are not one atomic commit. Crash prefixes can be unusable.
- S1: keep launch contention distinct from a busy private writer. A Claude waiter can exit silently while launch owns the lock, unlike the TypeScript polling loop. Before cutover test an already idle consumer, real launch then Ready with a failure at the saved key and no new prompt. Resolve waiting before a pin without treating contention as absence, rebinding or replaying. Registration alone does not prove a missed wake.
- Audit payment independently of displayed text. Lost output can spend a policy-only hold but leave a delta owed even when both clipped reasons are identical. Keep UTF-16 cuts separate from the 1 MiB encoded reply and seed limits. Oversized policies, Pi synchronous rejection, OpenCode wake races and the 500 ms debug misses need explicit host evidence before cutover. No waiver under D15.
- Preserve provenance and freshness: a stopped match is not a current claim. Require the exact producing row as well as local history before attributing time or caller. The scratch producer lacks tier-start loads and same-key flip notes. Missing notes cannot prove no earlier pass (011 C5). See `research/wave-7-producer.md`.
- Keep the two Slow admission boundaries separate (`research/wave-7-slow-ci.md`). Serialize competing live requester pin reads before checkout, not lifecycle mutations. After checkout, preserve one pinned Groups request through terminal publication, including unready discovery and intermediate ready states. Recheck the nonce, policy, consumer and deadline before dispatch. Neither boundary permits replaying Busy or another submission.
- For tests that immediately reacquire a private guard, a sibling fork can retain a descriptor until exec even with close-on-exec. Use the existing exact-child proof (`squeal-daemon/src/test_isolation.rs`). Prepare fixtures before starting Fast. Keep the same start through reentry. The earlier eight-thread dispatch failures remain unexplained. See the [final review](../../specifications/032-rust-core/reviews/wave-7-r4.md).
- R2-S2: before cutover, exercise first Slow Poll against Fast Admit's separate prior comparison after bind, in both orders. 263 covers EnginePreflight, not this cut. No demonstrated lost hold here.
- Wave 9.5 roadmap (human decision 2026-12-14, task `152e8132`): after Wave 9 lands on `main` and before Wave 10's kit/benchmark gate, add native Rust remote execution in 3 to 4 small landable slices covering `src/core/runner-host/remote/` (SSH transport and tunnels, Proxmox/boat.dev/SSH providers, machine leases/claims/pool router, git/tar/blob-cache tree sync, remote install/disk checks/dormant-wake/coverage pull, and `squeal remote` CLI commands). Do not start Wave 9.5 in coordinator `d21c1c3e`.

### Still relevant from earlier waves

See `quality/2026-12.md`, `quality/2026-12-2.md` and `quality/2026-12-3.md`. D14 settles the environment and VT decisions. Notes the next briefs must carry (details in `specifications/032-rust-core/status.md`):

- Read `reviews/wave-6-r3.md` and `rust/crates/squeal-daemon/src/service/NOTES.md`. `squeal-dev` is a private driver, not a shipping command. Use only explicitly initialized scratch clones. Supply the worktree environment again on registration. Pin both server and registration across waits. Never replay a mutation on an ambiguous reply. A quiet owner has no current claim. Require a fresh view and verify actual outcomes.
- 032-57 stays open. `squeal-daemon/tests/live/NOTES.md` maps 12 vectors to real launch and socket operations. Still prove the public `start` record, claim, predecessor-only stop, timestamps, version, output and exit, including no extra waiter or residual claim.
- Keep the lifetime guard through socket and writer shutdown. Linux user scope is separate from the `setsid` fallback, which does not move cgroups. Avoid unrelated forks in a future launcher holding a claim: a child can keep a close-on-exec lock until exec. A socket with unsafe mode is not evidence of absence.
- D14: #379 tracks the replacement patch exception. Triage decides timing relative to cutover. The original hard-link edits are covered.
- Preserve exact snapshot evidence and acknowledgements, including unnumbered changes. Withdraw invalid keys in the transaction, not at a later refresh. Never wait for external work inside a transaction. Keep u32 path ids and metadata digests. The SQLite errors the reader does not map are not proven unreachable. `worktree_exits` applies to one engine, not the clone.
- Wave 6 R2 S1: 032-81 now fences cold growth by project only when the scan proves membership. A pending unnamed host such as Vitest keeps the full fence. Keep the growth, first-offer and config-switch controls in `squeal-engine/src/assembly/NOTES.md`. Two Local slots are not a hard execution cap: Unleased edits count against later grants.
- 032-71: compare the [first smoke](../../specifications/032-rust-core/research/wave-6-smoke.md) with the [repeat after repairs](../../specifications/032-rust-core/research/wave-6-smoke-r2.md). Time the first publication separately from the first result. Identify transient children and idle writes. Wave 10 needs a matched launcher benchmark with code and lint work.
- Later: older code and lint stores stay `KNOWN` gaps until cutover (D8, Wave 12). The command path that harness lines print is decided at cutover (D12 Wave 11; three `KNOWN` gaps on both binaries). All Wave 8 and Wave 9 `rust-parity` rows (`032-24` to `032-28`, `032-56`, `032-256`) landed; only `032-57` remains for Wave 11.
- Running commands: path lists go to git on stdin or under a byte bound, never unbounded argv (rows 032-24, 032-27, 032-28, 032-29 all landed). `squeal-exec` copies Node's `execFile`/`spawnSync` exactly, so a `docker` or `git` that ignores SIGTERM hangs TypeScript and Rust alike. A bounded wait belongs in both, as a TypeScript fix plus a rust-parity row.
- Accepted exceptions: the local time zone under a `TZ` Node rejects (`squeal-zone` NOTES), and `compare_utf16`'s private-use clamp next to a lone surrogate (`squeal-code` NOTES).
- Known divergences recorded in NOTES: `ps-source`'s `tree.ts` drops a BOM; `ps-model` deep JSON and a lone-surrogate escape in store values. Text `ps` (without `--json` or `--locks`) exits 2 in this build.
- TypeScript wording bug: `src/core/ps/work.ts` prints "its record, token and last use are has a format this release does not know"; a maintenance fix regenerates six lines of `test/contracts/ps-snapshot/`.

### rust-parity: TypeScript fixes the Rust port must carry (spec D3, D13)

Each row names a TypeScript behaviour fix that landed in maintenance mode and the cases both implementations must pass. Rows `032-24` to `032-28`, `032-56` and `032-256` landed in Waves 8 and 9; only `032-57` remains for Wave 11's public launcher.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-57 rust-parity for 011-304: `start` joins a live handoff | planned (Rust daemon lifecycle and launcher) | `test/contracts/start-handoff/cases.json`, TypeScript replay `test/cli/start-handoff.test.ts`, 011 C9 | Replay cleared and retained predecessor records, pre-registration pings, registration during the decision, equal start times and socket replacement. Only the proven predecessor receives stop. No second lock waiter or claim from the successor. The registered successor serves. |
