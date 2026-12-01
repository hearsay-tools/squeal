# Open rows: Feature 029: Proxmox remote provider

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/029-proxmox-remote-provider.md`.

## Feature 029: Proxmox remote provider

Spec folder `specifications/029-proxmox-remote-provider/` (stage: approved, human 2026-12-01: "Approve and build", slow disk "Warn, no replace", VM sleep configurable). Coordinator `de6dc156`.

### Wave 2: Proxmox clone, lifecycle, and provider registration (`specifications/029-proxmox-remote-provider/spec.md` D6, D7, D9)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-07 Proxmox clone, lifecycle, IP discovery, and provider registration (D6, D7, D9) | running (worker `70d21672`, `claude` `opus` `high`) | Implement `providers/proxmox/{acquire,machine,index}.ts` and register `"proxmox"` in `providers/index.ts` (and switch `agent37/index.ts` direct imports to `providers/bootstrap/`): QEMU + LXC linked/full clone with concurrent `nextid`/`CT is locked`/`can't lock file` retries, description ownership + tags, abort UPID cancel/destroy, cloud-init `sshkeys` (QEMU), IP discovery + CIDR filter, per-machine `known_hosts` + `ServerAliveInterval` + `ProxyJump`, hibernate/pause/stop/shutdown sleep and wake, `purge=1` destroy, and `reattach` | Unit + integration tests cover QEMU and LXC acquire, claimed reuse, race retry, abort cleanup, sleep/wake with IP change, destroy, `reattach`, and `squeal remote list/sleep/prune` |

### Wave 3: E2E, stacked pools, docs, and live proof (`specifications/029-proxmox-remote-provider/spec.md` D8–D10)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-08 E2E loopback `sshd`, stacked pools, and user setup docs (D8–D10) | planned | Add `test/e2e/spec-029-proxmox.test.ts` (mock HTTPS PVE API + loopback `sshd` + `127.0.0.1 -> 127.0.0.2` IP change on `wake()`), stacked `local -> proxmox -> agent37` pool spillover test, and Proxmox setup/template/least-privilege docs in skill/remote reference | E2E and stacked-pool tests pass on Node 22.19 and 26; `key-format.test.ts` passes with `KEY_FORMAT_VERSION` unchanged |
| 029-09 Live Proxmox host dogfooding and `lessons.md` (D10) | planned | Run the built Squeal bundle end-to-end against the lab Proxmox host (QEMU VM hibernate/wake + LXC stop/start, Vitest + `node:test` + Git + coverage + `squeal remote list/sleep/prune`), record findings in `lessons.md`, verify zero leftover lab guests | `lessons.md` committed with real timings, zero blockers, zero leftover guests on `bin/list`, `pnpm run check:private` passes |
