# Spec 029 Wave 2: Proxmox clone, lifecycle, and provider registration

Spec: `docs/specifications/029-proxmox-remote-provider/spec.md` (D6, D7, D9, plus D4 `pveNode` amendment and D5.1 `node:tls` transport).
Prior wave review inputs: `docs/specifications/029-proxmox-remote-provider/reviews/0.1.698.md`, `0.1.698-r2.md`, `0.1.705-r3.md`.
Wave 1 landed on `main` at `0.1.705` (`bee2b84caf`).

## Row 029-07: Proxmox clone, lifecycle, IP discovery, and provider registration

**Standing model:** `claude` / `opus` / `high` (`/worker`).

### Owned files

Create:
- `src/core/runner-host/remote/providers/proxmox/machine.ts`
- `src/core/runner-host/remote/providers/proxmox/acquire.ts`
- `src/core/runner-host/remote/providers/proxmox/index.ts`
- `test/runner-host/remote/providers/proxmox-machine.test.ts`
- `test/runner-host/remote/providers/proxmox-acquire.test.ts`
- `test/runner-host/remote/providers/proxmox-remote-cli.test.ts`
- `test/runner-host/remote/provider-boundaries.test.ts`

Edit:
- `src/core/runner-host/remote/providers/index.ts` (register `proxmox: proxmoxProvider`)
- `src/core/runner-host/remote/providers/agent37/index.ts` (import bootstrap directly from `../bootstrap/index.js`; make `AcquireAborted` extend `BootstrapAborted` preserving its exact message)
- `test/runner-host/remote/providers/proxmox-api-mock.ts` (only if small additive helper hooks are needed for Wave 2 tests, keeping all Wave 1 tests passing unchanged)

Do **not** edit:
- `package.json`, `install.sh`, `plugins/`, `docs/board/`, `src/core/keys/key-format.ts` (`KEY_FORMAT_VERSION` stays 21), or any core file outside `providers/` (if a core gap surfaces, stop and report to the coordinator).

### Requirements

1. **Machine, IP discovery, SSH target, sleep, wake, destroy (`providers/proxmox/machine.ts`, D7):**
   - `PROXMOX = "proxmox"`; display ID `proxmox:${state.node}:${state.guestType}:${state.vmid}`.
   - `ProxmoxState`: `{ node, vmid, guestType, pool, knownHostsPath, bootstrap }` with `stateOf(value): ProxmoxState | null`.
   - `ProxmoxTiming`: injectable timing/retry overrides for fast tests, with spec defaults (LXC IP 60 s, QEMU IP 120 s, IP poll 500 ms to 2 s backoff, SSH ready 120 s / 500 ms to 2 s, clone retries 6 with 200 to 1500 ms random jitter, config/power retries 3 with short jitter, task poll 500 ms to 2 s / 10 min, `bootstrap: BOOTSTRAP_DEADLINES`).
   - `discoverIp`:
     - LXC polls `api.lxcInterfaces`; QEMU polls `api.qemuAgentInterfaces` (retrying while `null`).
     - Discard interfaces `lo`, `docker0`, `br-*`, `veth*` and addresses in `127.0.0.0/8`, `::1`, `fe80::/10`, `169.254.0.0/16`. Strip `/prefix` from LXC `inet`.
     - If `settings.ipFilter` CIDR is set, return the first IPv4 matching that CIDR.
     - Otherwise prefer the first IPv4 on `net0`, then the first remaining interface's IPv4.
     - One deadline owns expiry; respect `AbortSignal`; throw a clear error naming the guest (and `ipFilter` if set) on timeout.
   - `proxmoxSsh(settings, ip, knownHostsPath, env)`:
     - `destination`: `${settings.sshUser}@${ip}`.
     - Per-machine `knownHostsPath` under `join(dirname(machinesPath(env)), "known-hosts", sanitizedId)` (ensure parent directory exists with mode `0o700`).
     - `args`: `-o StrictHostKeyChecking=accept-new`, `-o UserKnownHostsFile=${knownHostsPath}`, `-o ServerAliveInterval=15`, `-o ServerAliveCountMax=3`, `-o LogLevel=ERROR`, plus `-i ${sshKeyPath} -o IdentitiesOnly=yes` when `sshKeyPath` is set, plus `-J ${sshJumpHost}` when `sshJumpHost` is set.
   - `sleep()`:
     - Inspect status via `api.inspectStatus(..., state.pool)`; throw `ProxmoxGoneError` if `null`.
     - Skip if already asleep (`status === "stopped"`, or `qmpstatus === "paused"` when `sleep === "pause"`).
     - QEMU: `"hibernate"` -> `suspend` (`todisk: 1`), `"pause"` -> `suspend` (`todisk: 0`), `"shutdown"` -> `shutdown` (`timeout: 30, forceStop: 1`), `"stop"` -> `stop`.
     - LXC: `"stop"` -> `stop`, `"shutdown"` -> `shutdown` (`timeout: 30`).
     - Always `await api.waitTask(...)`, retrying up to 3 times on `isRetryableRace` (`can't lock file`).
   - `wake(signal)`:
     - Inspect status and config (throw `ProxmoxGoneError` if gone from pool).
     - QEMU paused (`qmpstatus === "paused"`): `resume` + `waitTask`.
     - QEMU hibernated (`lock === "suspended"` or `config.vmstate !== undefined`) or `stopped`: `start` + `waitTask`.
     - LXC `stopped`: `start` + `waitTask`.
     - Already running and unpaused: no power call.
     - Retry power call on transient `isRetryableRace`.
     - Re-run `discoverIp(signal)` -> build `nextTarget` -> `waitForSsh(nextTarget, { ..., signal })` -> `await git?.sync(nextTarget, signal)`.
     - Update machine's live `ssh` target; return `nextTarget` when `destination` or `args` changed (triggering D3 ControlMaster close and registry persistence), else return `undefined`.
   - `release(reason, signal)`:
     - `"idle"` / `"daemon-exit"`: call `sleep()`, ignoring `ProxmoxGoneError`.
     - `"worktree-removed"` / `"unused"`: check `existsInPool` (if absent, remove `knownHostsPath` and return); if running or paused/suspended, call `stop` + `waitTask` (retry once on `can't lock file`, honour `signal`); call `api.destroy` (`DELETE ?purge=1`, never `destroy-unreferenced-disks`) + `waitTask`; remove `knownHostsPath` (`rmSync(..., { force: true })`).
   - `capabilities`: `{ hasGitRepository: hasGitRepository, sleepOnIdle: true, ephemeralHostKey: true }`.
   - `gitCurrent` / `syncGit`: wired via shared `gitKeeper` when `bootstrap === "git-bundle"`, identical to `agent37Machine`.

2. **Acquire, races, config, disk resize, abort safety (`providers/proxmox/acquire.ts`, D6):**
   - **Reuse (`request.claimed`):** If `claimed.provider === "proxmox"` and `stateOf(claimed.state)` is valid and `await api.existsInPool(state.pool, state.vmid, state.guestType, signal)`: wake, discover IP, `waitForSsh`, `ensureNode`, `ensureGitTree` (if `git-bundle`), return `proxmoxMachine`. Never destroy a claimed guest on abort or error (throw `BootstrapAborted("proxmox")` on abort). If gone from pool, `request.log` and fall through to fresh clone.
   - **Template resolution:** `api.resolveTemplate(settings.pveNode, settings.guestType, settings.template, signal)`.
   - **Concurrent clone retry loop (D6.3):** Up to `timing.cloneRetries` (default 6) attempts with random jitter:
     - `api.nextId(lastTriedVmid, signal)` (skipping previously attempted VMIDs).
     - Name `squeal-${repoHash8}-${rand6}` (lowercase DNS-safe); `description: "squeal-managed: id=proxmox:${node}:${guestType}:${vmid} repo=${repoHash8}"`; **no `tags` on clone**; `storage` only when `clone === "full"`.
     - Await `api.waitTask(node, upid, signal)`.
     - **Abort during clone (D6.4):** If `signal?.aborted` after `clone` returned a UPID, run `api.stopTask(node, upid)` (unaborted so cleanup completes), then check `api.existsInPool`: if guest still exists, stop and destroy it (`purge=1`) and remove `knownHostsPath` before throwing `new BootstrapAborted("proxmox")`.
     - Retry on `isRetryableRace(error)` (`already exists`, `is locked`, `can't lock file`).
   - **Post-clone config (D6.5, retried up to `timing.configRetries` on `isRetryableRace`):**
     - QEMU: resolve public key from `settings.sshPublicKeyPath`, or `${settings.sshKeyPath}.pub` if `sshKeyPath` is set and that `.pub` file exists; call `configureQemu` (`cores`, `memory: memoryMb`, `cpu`, `ciuser: sshUser`, `sshkeys`, `tags: "squeal"`) and await UPID if non-null.
     - LXC: call `configureLxc` (`cores`, `memory: memoryMb`, `tags: "squeal"`).
     - Grow-only disk resize: if `settings.diskGb !== undefined`, inspect current guest config (`rootfs` on LXC; `bootdisk` or first of `scsi0`/`virtio0`/`sata0`/`ide0` on QEMU), parse `size=<N><unit>` (G/M/T/K), and call `api.resizeDisk` (+ await UPID if non-null) only when `settings.diskGb` exceeds current size.
   - **Start, IP, SSH, bootstrap (D6.6):** Start guest + `waitTask` -> `discoverIp` -> `waitForSsh` -> `ensureNode` -> `ensureGitTree` (if `git-bundle`). On **any** failure or abort during steps 5 or 6 for a newly created guest, stop and destroy the fresh guest and remove `knownHostsPath` before rejecting (`BootstrapAborted("proxmox")` if aborted).

3. **Provider registration and cleanup (`providers/proxmox/index.ts`, `providers/index.ts`, `providers/agent37/index.ts`):**
   - `createProxmoxProvider(timing?)` + `proxmoxProvider`:
     - `kind: "proxmox"`, `sharing: "always"`, `template: proxmoxTemplate`, `defaults: { start: "on-demand", onSlowDisk: "warn" }`, `replaceOnSlowDisk: false`, `validate: validateProxmox`, `acquire`, `reattach` (never throws; returns `unusable("proxmox", record, ...)` on invalid state).
   - Register `proxmox: proxmoxProvider` in `src/core/runner-host/remote/providers/index.ts`.
   - In `src/core/runner-host/remote/providers/agent37/index.ts`: import shared bootstrap from `../bootstrap/index.js` and make `AcquireAborted extends BootstrapAborted { constructor() { super("Agent37"); } }`.

4. **Core vendor-boundary test (`test/runner-host/remote/provider-boundaries.test.ts`):**
   - Modeled on `test/runners/boundaries.test.ts`:
     - No file under `src/core/runner-host/remote/` outside `providers/` imports any individual provider module (`providers/agent37/*`, `providers/proxmox/*`, `providers/ssh.js`, `providers/command.js`); only `providers/index.js` may be imported by core.
     - No provider folder (`agent37/`, `proxmox/`) imports another provider folder (shared code lives only in `providers/bootstrap/` and `providers/config.js`).
     - No runtime code under `src/core/runner-host/remote/` outside `providers/` contains string literals `"agent37"` or `"proxmox"` (strip comments before checking; `"ssh"` top-level `target` in `settings.ts` is the only allowed static-host exception).

### Verification

- Write tests first or alongside each module; cover every requirement above (QEMU + LXC acquire, claimed reuse, races, abort mid-clone UPID cancel, post-clone cleanup, all sleep/wake modes, IP change on `wake()`, `purge=1` destroy, `reattach` + `unusable`, `squeal remote list|sleep|prune`, vendor boundaries).
- Verify with Squeal (`squeal status --wait 60000 <changed-paths>`), `pnpm run lint`, `pnpm run typecheck`, `pnpm run check:private`, targeted Vitest on Node 26 (including `test/keys/key-format.test.ts` and existing `agent37` / `remote` tests), and targeted Vitest on floor Node 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run ...`).
- Do **not** run a full local test suite or `pnpm run build` (the coordinator builds bundles at integration).
- Commit clean, focused commits on your worker branch and report commands, actual results, any spec decision points, and any type changes.
