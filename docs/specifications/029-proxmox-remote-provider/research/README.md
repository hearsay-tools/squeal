# Research brief for spec 029: Proxmox remote provider

Read `docs/vision.md`, `docs/styleguide.md`, `docs/process.md`, `docs/specifications/026-tiered-and-cloud-execution/spec.md` (Parts 2, 3, 4, and 5), and `../status.md` first.

The human, 2026-11-30, approved researching and speccing a built-in `proxmox` remote provider alongside `agent37`:

- **Guest types:** both LXC containers and QEMU VMs.
- **Lifecycle:** clone from template (on-demand clone, shared across worktrees of a repository, sleep/stop on idle, destroy on prune or `keep` eviction; fixed VMID pool is out of scope for now).
- **Live experiments:** authorized on the lab Proxmox host reachable via `ssh pve2-ops` (see `/root/pve2-lab/AGENTS.md` on that host).

Two parallel researcher topics cover this work. Each topic writes `research/<topic>.md` in this folder and commits it with any throwaway probes under `research/probes/<topic>/`. Neither topic reads the other's file.

## Rules for findings documents

- Length: 1 to 4 pages. Structure: Questions answered (a table), Findings per question, Recommendation, Open questions for the human, Sources.
- Tag every finding `verified by experiment`, `read in official docs`, `read in source code`, or `inferred`. Name the commit you read source at and, for outside tools or Proxmox VE, the version and retrieval date.
- Sources: official Proxmox VE docs and API viewer, this repository, `/root/pve2-lab/` on `pve2-ops`, and live experiments on the lab Proxmox host. Do not search the open web beyond Proxmox VE official documentation. Where a source does not answer a question, write "not determined, because".
- Private material rule (`docs/styleguide.md`): never commit absolute home paths (write `~`), recorded agent session logs or transcripts, credentials, API tokens, private organization or client names, or internal infrastructure secrets. Run `pnpm run check:private` before finishing.
- No em-dashes. Short sentences. Data over adjectives.
- Throwaway scripts live under `research/probes/<topic>/` with a `README.md` that marks them throwaway. Keep `node_modules` out of git.
- Do not design the full feature or edit `docs/board.md`, `docs/board/`, `spec.md`, or product code. Touch nothing outside `docs/specifications/029-proxmox-remote-provider/research/`.

---

## Topic: proxmox-api-and-live

Earlier files to read and extend (do not repeat):
- `../../026-tiered-and-cloud-execution/research/agent37-sandboxes.md` and `../../026-tiered-and-cloud-execution/research/boat-sandboxes.md` (baseline numbers and `probes/boat-sandboxes/{dsync.sh,driver.mjs,run-tests.sh}` for apples-to-apples comparison)
- `../../026-tiered-and-cloud-execution/spec.md` (D6, D7.3, D8 to D17, Part 4 pools)
- On `pve2-ops`: `/root/pve2-lab/AGENTS.md`, `/root/pve2-lab/docs/host.md`, and `/root/pve2-lab/bin/*`

**Safety and cleanup for live lab experiments (authorized by the human, 2026-11-30):**
- Read `/root/pve2-lab/AGENTS.md` completely before creating anything. Touch only the `agents` pool; never modify `pve2-ops` itself or touch anything outside the pool.
- Use `PVE2_AGENT=squeal-research` (never a client or organization name).
- Create a throwaway SSH key pair in `$TMPDIR` with per-guest `UserKnownHostsFile` and delete it before finishing. Never use or copy `/root/.config/pve2-lab/bootstrap_ed25519`. Never read, print, or commit any API token or credential.
- Do not modify, rebuild, or delete existing templates on the lab host.
- Destroy every test LXC and QEMU VM you create before finishing, and verify `bin/list` shows zero leftover test guests.
- No full test suite and no `squeal run --all` in this repository's worktrees.

Questions to answer:

1. **Proxmox VE REST API lifecycle for LXC and QEMU clone-from-template.** From official Proxmox VE docs/API schema, `/root/pve2-lab/bin/*`, and live verification against the lab Proxmox version (record the exact PVE version):
   - Exact HTTP endpoints, parameters, and response shapes for:
     - inspecting a node and template (`/nodes/{node}/{lxc|qemu}/{vmid}/status/current`, `/config`),
     - allocating a VMID (`/cluster/nextid`) and what Proxmox returns when two concurrent clones race for the same VMID (and the reliable retry strategy),
     - linked (`full=0`) vs full (`full=1`) clone (`POST /nodes/{node}/{lxc|qemu}/{template}/clone`), including storage constraints (which storage types support linked clone vs require full clone, and what error Proxmox returns when `full=0` is unsupported),
     - post-clone configuration (`cores`, `memory`, `disk` resize, `pool`, `tags`, `description`, cloud-init `ciuser`/`sshkeys`/`ipconfig0` on QEMU, and LXC options),
     - power and idle sleep endpoints (`start`, `shutdown`, `stop`; QEMU `suspend` with `todisk=0` and `todisk=1` plus `resume`),
     - destroy (`DELETE /nodes/{node}/{lxc|qemu}/{vmid}?purge=1&destroy-unreferenced-disks=1`, and whether running guests must be stopped first),
     - async `UPID` task polling (`GET /nodes/{node}/tasks/{upid}/status`) and safe abort/cleanup when a daemon exits mid-clone or mid-start so no orphaned guest leaks.
   - Minimal least-privilege `PVEAPIToken` privileges required on template, target pool/VMs, storage, and network/SDN.
2. **Networking, TLS, SSH reachability, SSH key injection, and IP discovery.**
   - How Node 22+ reaches Proxmox's default self-signed HTTPS API on `:8006` (custom CA cert file vs opt-in `insecureTls`, without external runtime dependencies; note whether `node:https` or `fetch` + `undici` dispatcher is cleanest in Node 22.19+ and 26).
   - How SSH reaches guests directly over LAN/Tailscale or through a bastion/jump host (`sshJumpHost` / `ProxyJump` like `pve2-ops`), and how host-key rotation on reused DHCP IPs should work (`ephemeralHostKey`, `StrictHostKeyChecking`, per-machine `known_hosts` vs `/dev/null`).
   - **Critical:** how SSH authorized keys are injected into a cloned LXC vs a cloned QEMU VM using only the Proxmox VE API (no host root, no custom wrapper script). Can Proxmox API inject SSH keys on LXC clone, or does LXC require keys baked into the template (or cloud-init / custom config)? Verify by experiment or official API schema.
   - Reliable guest IP discovery for LXC (`GET /nodes/{node}/lxc/{vmid}/interfaces`) and QEMU (`GET /nodes/{node}/qemu/{vmid}/agent/network-get-interfaces`), including DHCP wait time, filtering loopback/link-local/docker bridges/IPv6, and whether DHCP IPs can change across stop/start (`wake`).
3. **Experiment A: LXC vs QEMU clone, boot, bootstrap, sleep/wake, and destroy timings on the lab Proxmox host.**
   - Record what templates exist on the lab host and what tools they include.
   - Clone both one LXC and one QEMU VM from templates (linked clone, plus full clone if cheap) and measure:
     - clone UPID wall time,
     - start UPID -> guest IP discovered -> SSH ready wall time,
     - Node 26.13.0 + `git-bundle` bootstrap time (noting any tools a minimal Ubuntu LXC/QEMU template lacks, e.g. `curl`, `xz`, `git`, `ca-certificates`, `openssh-server`, `qemu-guest-agent`),
     - idle sleep and wake:
       - QEMU VM: `suspend` (`todisk=1` and `todisk=0`, if privileges allow) + `resume` vs `shutdown`/`stop` + `start`, measuring wall time, host RAM freed, and whether a warm Vitest runner-host process survives `resume` (and whether SSH reconnects cleanly),
       - LXC: `shutdown`/`stop` + `start` wall time and RAM freed,
     - destroy wall time (from running and from stopped).
4. **Experiment B: Disk sync (`dsync`) and Squeal test workloads on LXC vs QEMU.**
   - Run apples-to-apples probes against `026/research/agent37-sandboxes.md` and `boat-sandboxes.md`:
     - 200 x 4 KiB `oflag=dsync` write latency (median and p95) on both LXC and QEMU,
     - 10-file `test/capacity` Vitest run on both LXC and QEMU,
     - 1-file warm Vitest edit-to-verdict, 10-file warm Vitest edit-to-verdict (coverage off and on), 1-file `node:test`, and 3 Git-dependent tests over kept SSH (`ControlMaster`), reporting SSH RTT (direct or via jump host),
     - `uid=0` (`root`) vs non-root user behavior on Squeal's `chmod`/`EACCES` tests (`remove.test.ts`, `stop-lock.test.ts`, as seen on `agent37-ubuntu` in 026 `status.md`),
     - container/sandbox capabilities relevant to `remote.setup` and `requires.commands` (Docker nesting, headless Chrome / Chromium, `fs.watch`, SQLite WAL, process groups, `nice`).
5. **Recommendation for `proxmox` provider config and defaults.**
   - Recommend the exact `providerConfig` schema, defaults for LXC vs QEMU, clone mode, idle sleep behavior per guest type, IP discovery, TLS and jump-host options, tag/description ownership conventions, `diskCheck` default, and open questions for the human.

---

## Topic: provider-seam-and-bootstrap

Read-only codebase audit at current `HEAD` (no live Proxmox calls needed, no edits to product code).

Earlier files to read:
- `../../026-tiered-and-cloud-execution/spec.md` (Parts 2, 3, 4, and 5)
- `src/core/runner-host/remote/` (all files, including `providers/agent37/`, `providers/command.ts`, `providers/ssh.ts`, `providers/index.ts`)
- `src/cli/remote.ts`, `src/cli/remote-tunnel.ts`
- `test/core/runner-host/remote/` and `test/e2e/spec-026-remote.test.ts`

Questions to answer:

1. **Vendor-name coupling inventory.** Find every occurrence of `"agent37"`, `"command"`, `"ssh"`, and `MANAGED_PROVIDERS` in `src/` and `test/`. Separate true provider internals from core logic that branches on vendor name (`provider.ts` `shareable()` / `machineTemplate()` / `templateFromState()`, `machine-share.ts` `mayShare()`, `settings.ts` `startOf()` / `MANAGED_PROVIDERS`, `pools.ts`, `prune.ts`, `prune-unused.ts`, `cli/remote.ts`, `dormant-line.ts`, `summary.ts`, etc.). Propose the minimal trait surface on `RemoteMachineProvider` so adding `proxmox` (and any future provider) needs zero vendor-name branches in core.
2. **Shared SSH bootstrap extraction.** Inspect `src/core/runner-host/remote/providers/agent37/{bootstrap,bundle-cache,git-index,machine}.ts`:
   - Which functions and types are transport-agnostic over `SshTarget` and should move to a shared bootstrap module for both `agent37` and `proxmox`?
   - List every Agent37-specific assumption hidden in those files (e.g. `# squeal-agent37` PATH marker in `.bashrc`/`.profile`, `curl`/`tar`/`xz` requirements, `root` vs non-root `HOME` and `PATH`, `AcquireAborted` error messages, `bootstrap: "git-bundle" | "tree-sync"`, interaction with `remote.setup`).
   - List any tests or non-agent37 modules that import from `providers/agent37/` directly.
3. **Lifecycle, pooling, and dynamic-IP fit.** Trace `lane.ts`, `connect.ts`, `daemon-lane.ts`, `machine-share.ts`, `lease.ts`, `slot-lease.ts`, `pool-router.ts`, `machines-store.ts`, `prune.ts`, and `prune-unused.ts`:
   - **Dynamic IP on `wake()`:** if a Proxmox guest gets a new DHCP IP after stop/start (`wake()`), how do `RemoteMachine.ssh`, `ControlMaster`, `lane.ts`, and `remote-machines.json` (`record.destination`) behave today? Identify every place that assumes `ssh.destination` is immutable after `acquire()` and the minimal seam change needed so `wake()` can update `ssh.destination` and persist it.
   - **Cold stop/start on idle vs memory-preserving suspend:** trace what `lane.ts` and `connect.ts` do after `idleSleepMinutes` -> `machine.sleep()` -> next edit -> `machine.wake()`. Confirm whether a cold-stopped LXC (where the remote runner-host process dies on sleep) reconnects and syncs cleanly without false failures or lost state.
   - **Sharing, templates, and stacked pools:** how `(provider, repositoryKey, template, pool)` matching works for Proxmox (`node + templateVmid + guestType + clone/resource config`), how `start: "on-demand"`, `keep`, `keepHours`, `maxLeases`, `whenFull`, and stacked pools (e.g. `local` -> `proxmox` -> `agent37`) work with Proxmox, and whether `diskCheck` `onSlowDisk: "refuse"` replacement retry in `lane.ts` is harmful on a single Proxmox host's shared storage.
   - **CLI and status rendering:** check `squeal remote list/sleep/prune`, `squeal status`, and `squeal ps` for any hardcoded provider list or assumptions.
4. **Test strategy and key-format / bundle impact.** Map how `agent37` is tested in `test/core/runner-host/remote/` and `test/e2e/spec-026-remote.test.ts`, what unit/integration/E2E tests `proxmox` needs (local mock HTTPS Proxmox API + stub SSH, concurrent `nextid` retry, abort-during-clone cleanup, dynamic IP change on wake, stacked `proxmox -> agent37` pool), and confirm whether `KEY_FORMAT_VERSION` (`test/keys/key-format.test.ts`) or `test/version-sensitive.txt` is touched.
