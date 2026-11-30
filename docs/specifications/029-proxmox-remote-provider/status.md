# 029 Proxmox remote provider: status

Stage: draft
Started: 2026-11-30

## Decisions so far

- 2026-11-30, the human (task `de6dc156`): asked to add Proxmox VE as a built-in remote provider alongside `agent37`, and approved starting with research and a spec before any code:
  - **Guest types:** both LXC containers and QEMU VMs.
  - **Lifecycle:** clone from template (on-demand clone, share across worktrees, sleep/stop on idle, destroy on prune or `keep` eviction). Fixed VMID pool deferred for later consideration.
  - **Live research:** authorized benchmarking on the lab Proxmox host (named in shared notes).
- 2026-11-30, the coordinator (`de6dc156`): opened spec 029 for research only (`research/README.md`, `tasks/wave-0.md`), two parallel `/researcher` topics (`proxmox-api-and-live`, `provider-seam-and-bootstrap`) on the standing researcher model (`claude` `opus` `high`).
- 2026-12-01, the coordinator (`de6dc156`): Wave 0 research complete (`029-01` `35fe724894`, `029-02` `7abc85f268`; all lab test guests deleted, `bin/list` clean):
  - `research/proxmox-api-and-live.md` (researcher `c08c3c06`, Proxmox VE 9.2.2, Ryzen 9 3900X, LVM-thin): edit-to-verdict over kept SSH via jump host was **0.71 s** (1 Vitest file) / **1.83 s** (10 files) on QEMU VM and **0.73 s / 1.91 s** on LXC (vs Agent37 EU `vm` 0.61 s / 1.50 s, boat.dev 9950X 1.12 s / 2.9 s); `node:test` 0.11–0.12 s; `dsync` 0.86–1.12 ms; 0 false failures across 50 `test/scheduler` + 10 `test/capacity` + 3 Git files (3 `chmod` failures as root in LXC match `agent37-ubuntu`; VM `ubuntu` passed 22/22). Linked clone: 1.0 s (LXC), 1.3–1.8 s (VM); clone-to-SSH ~6 s (LXC), ~15 s (VM with guest agent). VM hibernate (`suspend todisk=1`): 4.9–10 s sleep freeing 2.3–5.25 GiB RAM, 3.1–3.9 s resume (vs 13–16 s reboot). LXC suspend fails (CRIU); stop/start 1.3 s + 4.5 s. Critical API findings: Proxmox cannot inject SSH keys into an LXC clone via API (must be baked into LXC template; QEMU uses cloud-init `sshkeys`); concurrent LXC clones lock the source template (`CT is locked (disk)`); concurrent QEMU clones race `nextid` (`config file already exists`); `DELETE /tasks/{upid}` aborts a clone cleanly; `destroy-unreferenced-disks=1` failed on broken storage (use `purge=1` only); pool-scoped tokens receive 403 (not 404) on missing VMIDs and cannot set `tags` on LXC create (put ownership in `description` at clone time); `node:https` with CA+`servername` or pre-auth SHA-256 fingerprint pin works on Node 22.19 and 26.13 with zero dependencies (`fetch` cannot set `servername`); hard-stopped VM hung SSH >46 s without `ServerAliveInterval`.
  - `research/provider-seam-and-bootstrap.md` (researcher `341b24dc`, commit `dc50298b3e`): core checks provider by name in 9 places across `provider.ts`, `machine-share.ts`, `settings.ts`, and `pools.ts` — 4 static traits (`sharing`, `template()`, `defaults`, `replaceOnSlowDisk`) remove all but `ssh`'s top-level `target` rule. `bootstrap.ts`, `bundle-cache.ts`, `git-index.ts`, and `gitKeeper` are transport-agnostic over `SshTarget` and extract cleanly. Every idle sleep closes the remote runner host first (so QEMU hibernate keeps OS page cache and cuts wake from 13–16 s to 3.9 s, rather than keeping Vitest alive). `RemoteMachine.ssh` is currently fixed after `acquire()`; letting `wake()` return an optional `SshTarget` updates both the active connection and `remote-machines.json` (plus closing ControlMaster in `lost()`). `KEY_FORMAT_VERSION` (21) is untouched.
- 2026-12-01, the coordinator (`de6dc156`): drafted `spec.md` (D1 to D10, proposed Waves 1 to 3 rows `029-03` to `029-09`). Awaiting human review before landing `spec.md` on `main` or dispatching Wave 1.

## Open questions

- Spec 029 approval and wave build order (Waves 1 -> 2 -> 3), owner: human.
- LXC SSH key contract: bake authorized public key into the user's LXC template (recommended, 1 s linked clone) vs creating from `ostemplate` tarball (42 s cold bootstrap), owner: human.
- QEMU default idle sleep: `hibernate` (`suspend todisk=1`, 3.9 s wake + warm page cache, temporary RAM-sized state volume on guest storage) vs `stop` (13 s reboot, zero extra storage), owner: human.
- Slow-disk default for `proxmox`: `warn` with `replaceOnSlowDisk: false` (recommended for single-host shared storage) vs `refuse` without replacement, owner: human.
