# Open rows: Feature 029: Proxmox remote provider

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/029-proxmox-remote-provider.md`.

## Feature 029: Proxmox remote provider

Spec folder `specifications/029-proxmox-remote-provider/` (stage: draft, written 2026-12-01 from `research/proxmox-api-and-live.md` and `research/provider-seam-and-bootstrap.md`; awaits human approval before Wave 1). Coordinator `de6dc156`.

### Wave 1: provider seam, shared bootstrap, and dynamic-IP wake (`specifications/029-proxmox-remote-provider/spec.md` D1–D3)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-03 Provider traits removing core vendor branches (D1) | proposed (awaits spec 029 approval) | Add `sharing`, `template()`, `templateFromState?()`, `defaults`, and `replaceOnSlowDisk` traits to `RemoteMachineProvider`; remove `"agent37"` / `MANAGED_PROVIDERS` branches from `provider.ts`, `machine-share.ts`, `settings.ts`, and `pools.ts`; add `proxmox` case to `registry-compat.test.ts` | Zero vendor branches left in core (except `ssh` top-level `target`); all existing remote, settings, pool, and registry-compat tests pass unchanged |
| 029-04 Extract shared SSH bootstrap module (D2) | proposed (awaits spec 029 approval) | Move transport-agnostic Node, `git-bundle`, `bundle-cache`, `git-index`, `gitKeeper`, `pause`, `unusable` and new `waitForSsh` out of `providers/agent37/` into `providers/bootstrap/`; use `# squeal-node` PATH marker accepting legacy `squeal-agent37`; move generic `fakeSshAt`/`startSshd` test helpers out of agent37 files | Agent37 delegates to `providers/bootstrap/` with zero behaviour change; all agent37 and remote bootstrap tests pass |
| 029-05 Dynamic SSH target on `wake()` and `ControlMaster` cleanup on `lost()` (D3) | proposed (awaits spec 029 approval) | Let `RemoteMachine.wake(signal?)` return `Promise<SshTarget | void>`; on target change in `machine-share.ts`, close old ControlMaster, swap active target, and persist `destination` + `sshArgs` to `remote-machines.json` (leased and non-leased); close ControlMaster in `lost()` | Unit tests prove a changed IP from `wake()` closes old master, routes next SSH to new address, updates `remote-machines.json` and `squeal ps` attribution, and `lost()` closes master |

### Wave 2: Proxmox VE provider (`specifications/029-proxmox-remote-provider/spec.md` D4–D7, D9)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-06 Proxmox config, TLS, and REST API client (D4, D5) | proposed (awaits spec 029 approval) | Implement `providers/proxmox/{config,tls,api}.ts`: config validation + `template()` key, `node:https` client with CA+`servername`, pre-auth SHA-256 fingerprint pin, or explicit `insecure`, UPID polling/cancel, pool-scoped 403 missing-guest detection, and mock HTTPS PVE API test server | Unit tests cover config validation, CA+`servername`, fingerprint pin pass/fail before sending token, `insecure`, UPID success/fail/cancel, and pool-token 403 detection on Node 22.19 and 26 |
| 029-07 Proxmox clone, lifecycle, IP discovery, and provider registration (D6, D7, D9) | proposed (awaits spec 029 approval) | Implement `providers/proxmox/{acquire,machine,index}.ts` and register `"proxmox"` in `providers/index.ts`: QEMU + LXC linked/full clone with concurrent `nextid`/`CT is locked`/`can't lock file` retries, description ownership + tags, abort UPID cancel/destroy, cloud-init `sshkeys` (QEMU), IP discovery + CIDR filter, per-machine `known_hosts` + `ServerAliveInterval` + `ProxyJump`, hibernate/pause/stop sleep and wake, `purge=1` destroy, and `reattach` | Unit + integration tests cover QEMU and LXC acquire, claimed reuse, race retry, abort cleanup, hibernate/pause/stop + wake with IP change, destroy, `reattach`, and `squeal remote list/sleep/prune` |

### Wave 3: E2E, stacked pools, docs, and live proof (`specifications/029-proxmox-remote-provider/spec.md` D8–D10)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-08 E2E loopback `sshd`, stacked pools, and user setup docs (D8–D10) | proposed (awaits spec 029 approval) | Add `test/e2e/spec-029-proxmox.test.ts` (mock HTTPS PVE API + loopback `sshd` + `127.0.0.1 -> 127.0.0.2` IP change on `wake()`), stacked `local -> proxmox -> agent37` pool spillover test, and Proxmox setup/template/least-privilege docs in skill/remote reference | E2E and stacked-pool tests pass on Node 22.19 and 26; `key-format.test.ts` passes with `KEY_FORMAT_VERSION` unchanged |
| 029-09 Live Proxmox host dogfooding and `lessons.md` (D10) | proposed (awaits spec 029 approval) | Run the built Squeal bundle end-to-end against the lab Proxmox host (QEMU VM hibernate/wake + LXC stop/start, Vitest + `node:test` + Git + coverage + `squeal remote list/sleep/prune`), record findings in `lessons.md`, verify zero leftover lab guests | `lessons.md` committed with real timings, zero blockers, zero leftover guests on `bin/list`, `pnpm run check:private` passes |
