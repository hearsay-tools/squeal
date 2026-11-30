# 029 Proxmox remote provider: status

Stage: research
Started: 2026-11-30

## Decisions so far

- 2026-11-30, the human (task `de6dc156`): asked to add Proxmox VE as a built-in remote provider alongside `agent37`, and approved starting with research and a spec before any code:
  - **Guest types:** both LXC containers and QEMU VMs.
  - **Lifecycle:** clone from template (like `agent37`: on-demand clone, share across worktrees, sleep/stop on idle, destroy on prune or `keep` eviction). Fixed VMID pool deferred for later consideration.
  - **Live research:** authorized benchmarking on the lab Proxmox host (named in shared notes).
- 2026-11-30, the coordinator (`de6dc156`): opened spec 029 for research only (`research/README.md`, `tasks/wave-0.md`), two parallel `/researcher` topics (`proxmox-api-and-live`, `provider-seam-and-bootstrap`) on the standing researcher model (`claude` `opus` `high`). No product code or spec yet.

## Open questions

- Exact Proxmox VE REST API surface, minimal `PVEAPIToken` privileges, TLS handling, SSH key injection on LXC vs QEMU clones, and guest IP discovery (`proxmox-api-and-live`).
- Real timings on the lab Proxmox host for LXC vs QEMU: linked/full clone, boot-to-SSH, Node + git-bundle bootstrap, idle sleep/wake (QEMU suspend vs shutdown, LXC stop/start), `dsync`, and Squeal Vitest/`node:test`/Git workloads (`proxmox-api-and-live`).
- Minimal `RemoteMachineProvider` trait extensions to remove `"agent37"` hardcoding in core, shared SSH bootstrap extraction, and DHCP IP changes across `wake()` (`provider-seam-and-bootstrap`).
