# Open rows: Feature 029: Proxmox remote provider

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/029-proxmox-remote-provider.md`.

## Feature 029: Proxmox remote provider

Spec folder `specifications/029-proxmox-remote-provider/` (stage: approved, human 2026-12-01: "Approve and build", slow disk "Warn, no replace", VM sleep configurable). Coordinator `de6dc156`.

### Wave 1: provider seam, shared bootstrap, and Proxmox API client (`specifications/029-proxmox-remote-provider/spec.md` D1–D5, `tasks/wave-1.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-03 Provider traits, dynamic-IP `wake()`, and `lost()` master close (D1, D3) | running (worker `1688198c`, `claude` `opus` `high`) | Add `sharing`, `template()`, `templateFromState?()`, `defaults`, and `replaceOnSlowDisk` to `RemoteMachineProvider`; remove `"agent37"` / `MANAGED_PROVIDERS` core branches in `provider.ts`, `machine-share.ts`, `settings.ts`, and `pools.ts`; let `wake()` return an optional new `SshTarget` closing old ControlMaster and persisting `destination` + `sshArgs` to `remote-machines.json`; close ControlMaster in `lost()`; add `proxmox` case to `registry-compat.test.ts` | Zero vendor branches left in core (except `ssh` top-level `target`); unit tests cover traits, dynamic-IP `wake()` target swap + registry persistence + `squeal ps` attribution, `lost()` master close, and `registry-compat`; all existing remote tests pass |
| 029-04 Extract shared SSH bootstrap module and test helpers (D2) | running (worker `29dbc108`, `claude` `opus` `medium`) | Extract transport-agnostic Node, `git-bundle`, `bundle-cache`, `git-index`, `gitKeeper`, `pause`, `unusable`, `BootstrapAborted`, and new `waitForSsh` into `src/core/runner-host/remote/providers/bootstrap/`; use `# squeal-node` PATH marker accepting legacy `squeal-agent37`; keep thin re-exports in `providers/agent37/{bootstrap,bundle-cache,git-index}.ts` and delegate from `agent37/machine.ts`; extract generic `fakeSshAt`/`startSshd` into shared test helpers with re-exports | Agent37 delegates to `providers/bootstrap/` with zero behaviour change; `waitForSsh` and missing-tool diagnostics tested; all existing agent37 and remote tests pass |
| 029-06 Proxmox config, TLS, and REST API client (D4, D5) | running (worker `a6a228ba`, `claude` `opus` `high`) | Implement `src/core/runner-host/remote/providers/proxmox/{config,tls,api}.ts`: config validation + `template()` key, `node:https` client with CA+`servername`, pre-auth SHA-256 fingerprint pin, or explicit `insecure`, UPID polling/cancel, pool-scoped 403 missing-guest detection, and mock HTTPS PVE API server in `test/runner-host/remote/providers/proxmox-api-mock.ts` | Unit tests cover config validation, CA+`servername`, fingerprint pin pass/mismatch before sending token, `insecure`, UPID success/fail/cancel, and pool-token 403 detection on Node 22.19 and 26 |

### Wave 2: Proxmox clone, lifecycle, and provider registration (`specifications/029-proxmox-remote-provider/spec.md` D6, D7, D9)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-07 Proxmox clone, lifecycle, IP discovery, and provider registration (D6, D7, D9) | planned | Implement `providers/proxmox/{acquire,machine,index}.ts` and register `"proxmox"` in `providers/index.ts` (and switch `agent37/index.ts` direct imports to `providers/bootstrap/`): QEMU + LXC linked/full clone with concurrent `nextid`/`CT is locked`/`can't lock file` retries, description ownership + tags, abort UPID cancel/destroy, cloud-init `sshkeys` (QEMU), IP discovery + CIDR filter, per-machine `known_hosts` + `ServerAliveInterval` + `ProxyJump`, hibernate/pause/stop/shutdown sleep and wake, `purge=1` destroy, and `reattach` | Unit + integration tests cover QEMU and LXC acquire, claimed reuse, race retry, abort cleanup, sleep/wake with IP change, destroy, `reattach`, and `squeal remote list/sleep/prune` |

### Wave 3: E2E, stacked pools, docs, and live proof (`specifications/029-proxmox-remote-provider/spec.md` D8–D10)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-08 E2E loopback `sshd`, stacked pools, and user setup docs (D8–D10) | planned | Add `test/e2e/spec-029-proxmox.test.ts` (mock HTTPS PVE API + loopback `sshd` + `127.0.0.1 -> 127.0.0.2` IP change on `wake()`), stacked `local -> proxmox -> agent37` pool spillover test, and Proxmox setup/template/least-privilege docs in skill/remote reference | E2E and stacked-pool tests pass on Node 22.19 and 26; `key-format.test.ts` passes with `KEY_FORMAT_VERSION` unchanged |
| 029-09 Live Proxmox host dogfooding and `lessons.md` (D10) | planned | Run the built Squeal bundle end-to-end against the lab Proxmox host (QEMU VM hibernate/wake + LXC stop/start, Vitest + `node:test` + Git + coverage + `squeal remote list/sleep/prune`), record findings in `lessons.md`, verify zero leftover lab guests | `lessons.md` committed with real timings, zero blockers, zero leftover guests on `bin/list`, `pnpm run check:private` passes |
