# Proxmox remote provider

Stage: shipped (2026-12-01, `0.1.708`, reviews `0.1.705-r3.md`, `0.1.707-r2.md`, `0.1.708-r2.md` PASS; live dogfooding in `lessons.md`; approved by the human 2026-12-01: "Approve and build", slow disk "Warn, no replace", VM sleep configurable via `providerConfig.sleep`; clarified LXC `POST /nodes/{node}/lxc` vs `clone` key injection). Written 2026-12-01 from `research/proxmox-api-and-live.md` (row 029-01) and `research/provider-seam-and-bootstrap.md` (row 029-02), after the human asked to add Proxmox VE as a built-in remote provider alongside `agent37` supporting both LXC containers and QEMU VMs cloned from a template.

## Problem

Teams running a local or LAN Proxmox VE host want per-worktree remote test execution without per-hour cloud VM billing or bespoke `command` scripts. Today Spec 026 ships three providers (`ssh`, `command`, `agent37`):

1. `command` lets a user drive Proxmox through scripts, but it skips Squeal's Node provisioning, `.git` bundle and staged-index sync (`needsRepository` tests stay local), shared-machine template matching by resource shape, and built-in orphan teardown.
2. Adding a second first-class managed provider exposes three seam gaps in `src/core/runner-host/remote/` (`provider-seam-and-bootstrap.md` Q1 to Q3):
   - core checks vendor names (`"agent37"`, `"command"`, `"ssh"`, `MANAGED_PROVIDERS`) in 9 places across `provider.ts`, `machine-share.ts`, `settings.ts`, and `pools.ts`, so a new provider would default to eager on a legacy entry, never share across worktrees, and collide on template `""`;
   - transport-agnostic SSH bootstrap helpers (`ensureNode`, `ensureGitTree`, `bundle-cache`, `git-index`, `gitKeeper`) live inside `providers/agent37/`;
   - `RemoteMachine.ssh` is fixed after `acquire()` and `remote-machines.json` never updates `destination` after `wake()`, breaking reconnects and `squeal ps` attribution if a restarted guest receives a new DHCP IP; `lost()` also leaves a stale SSH `ControlMaster` open.

Live benchmarks on Proxmox VE 9.2.2 (`proxmox-api-and-live.md` Q3, Q4) proved that Proxmox matches cloud VM speed (0.71 to 0.73 s 1-file and 1.83 to 1.91 s 10-file Vitest edit-to-verdict over kept SSH via a jump host, 0.11 to 0.12 s `node:test`, 0.86 to 1.12 ms `dsync`, 0 false failures across 63 test files per guest).

## Goals

1. Replace core vendor-name branching with four static traits on `RemoteMachineProvider` (`sharing`, `template()`, `defaults`, `replaceOnSlowDisk`) while keeping `ssh`, `command`, and `agent37` behaviour unchanged (D1).
2. Extract transport-agnostic SSH bootstrap (`ensureNode`, `ensureGitTree`, `bundle-cache`, `git-index`, `gitKeeper`, `waitForSsh`) into `src/core/runner-host/remote/providers/bootstrap/` shared by `agent37` and `proxmox` (D2).
3. Allow `RemoteMachine.wake()` to return an updated `SshTarget`, closing the old `ControlMaster`, swapping the active target, and persisting `destination` and `sshArgs` in `remote-machines.json`, and close the `ControlMaster` on `lost()` (D3).
4. Ship a built-in `proxmox` provider (`src/core/runner-host/remote/providers/proxmox/`) supporting both **QEMU VMs** and **LXC containers** cloned from a template, using Node's built-in `node:https` with zero new runtime dependencies (D4 to D7).
5. Integrate `proxmox` with Spec 026 Slice 1 (dormant `on-demand` start, shared repository machines, `keep`/`keepHours`, `squeal pools list|sleep|prune`) and Slice 2 (stacked pools such as `local -> proxmox -> agent37` with `maxLeases`), leaving `KEY_FORMAT_VERSION` unchanged at 21 (D9).
6. Document least-privilege `PVEAPIToken` setup and QEMU/LXC template requirements (D8), and prove the provider with unit tests, loopback `sshd` E2E tests, stacked-pool tests, and live Proxmox host dogfooding (D10).

## Non-goals

- Pre-created fixed VMID pools (starting and stopping static VMIDs without cloning). Deferred for later consideration.
- Creating LXC containers from scratch (`ostemplate` tarballs) on every acquire (42 s cold bootstrap; clone-from-template is the supported path).
- Multi-node cluster migration or cross-node target selection in v1 (`node` is explicitly configured).
- Passing `destroy-unreferenced-disks=1` on guest deletion (`proxmox-api-and-live.md` Q1: scans every storage on the node and fails on broken legacy storages, leaving half-deleted configs).
- Changing `KEY_FORMAT_VERSION` or adding a WebSocket tunnel to `squeal remote-tunnel` (Proxmox uses direct SSH or `-J` `ProxyJump`).
- Changing Agent37's existing `template()` key (kept as-is so existing tracked Agent37 records do not regroup).

## Design

### D1. Provider traits (removing core vendor branches)

Extend `RemoteMachineProvider` (`src/core/runner-host/remote/provider.ts`) with four static traits read through `providerOf(kind)`:

```ts
export interface RemoteMachineProvider {
  readonly kind: string;
  /** Spec 026 D15.1: whether worktrees of one repository share a machine in turn. */
  readonly sharing: "always" | "never" | "when-sleeps-on-idle";
  /** Spec 026 D15.2: template key of a lane's providerConfig ("" when none). */
  template(config: Readonly<Record<string, unknown>>): string;
  /** Optional fallback template key for legacy records written before `template` existed. */
  templateFromState?(state: unknown): string;
  /** Spec 026 D14.1, D11.2: defaults when a lane omits `start` or `diskCheck.onSlowDisk`. */
  readonly defaults: {
    readonly start: LaneStart;
    readonly onSlowDisk: "warn" | "refuse";
  };
  /** Spec 026 D11: whether a refused slow disk destroys and replaces the machine once. */
  readonly replaceOnSlowDisk: boolean;
  validate(config: Readonly<Record<string, unknown>>): string | null;
  acquire(
    request: MachineRequest,
    config: Readonly<Record<string, unknown>>,
  ): Promise<RemoteMachine>;
  reattach(
    record: MachineRecord,
    config: Readonly<Record<string, unknown>>,
    env?: NodeJS.ProcessEnv,
  ): RemoteMachine;
}
```

Trait values per built-in provider:

| Provider | `sharing` | `defaults.start` | `defaults.onSlowDisk` | `replaceOnSlowDisk` |
|---|---|---|---|---|
| `ssh` | `"never"` | `"eager"` | `"warn"` | `false` |
| `command` | `"when-sleeps-on-idle"` | `"eager"` | `"warn"` | `true` |
| `agent37` | `"always"` | `"on-demand"` | `"refuse"` | `true` |
| `proxmox` | `"always"` | `"on-demand"` | `"warn"` | `false` |

Core cleanups (`provider-seam-and-bootstrap.md` Q1):
1. Remove the `AGENT37_DEFAULTS` import from `provider.ts` and `MANAGED_PROVIDERS` from `settings.ts`.
2. `shareable(record)` reads `providerOf(record.provider)?.sharing` (unknown providers resolve `"never"`). `machine-share.ts` `leases()` checks `provider.sharing === "always"` (true), `"never"` (false), or `"when-sleeps-on-idle"` (registry lookup).
3. `machineTemplate(provider, config)` delegates to `providerOf(provider)?.template(config) ?? ""`; `templateFromState(provider, state)` delegates to `providerOf(provider)?.templateFromState?.(state) ?? ""`.
4. `settings.ts` `startOf()` and `pools.ts` `startOfStack()` (for a single-pool stack) read `providerOf(kind)?.defaults.start ?? "eager"`; multi-pool stacks stay `"on-demand"`.
5. `settings.ts` `diskCheckDefaults()` reads `providerOf(kind)?.defaults.onSlowDisk ?? "warn"`.
6. `machine-share.ts` slow-disk replacement checks `provider.replaceOnSlowDisk && machine.capabilities.sleepOnIdle`. On a single Proxmox host, a replacement clone lands on the same storage, so `replaceOnSlowDisk: false` avoids thrashing the host while still honoring an explicit user `onSlowDisk: "refuse"` by refusing without destroying.
7. Only the top-level `target` config rule in `settings.ts` remains `ssh`-specific.
8. Add a `proxmox` record compatibility case to `test/runner-host/remote/registry-compat.test.ts` (documenting that a frozen 0.1.670 reader treats unknown providers as non-shareable and leaves them alone).

### D2. Shared SSH bootstrap (`src/core/runner-host/remote/providers/bootstrap/`)

Move transport-agnostic SSH bootstrap code out of `providers/agent37/` into `providers/bootstrap/`:

1. **Moved modules:** `node.ts` (`ensureNode`, `NODE_SCRIPT`, `scriptCommand`), `git-tree.ts` (`ensureGitTree`, `localGitState`, `remoteGitState`, `sendGit`, `sendIndex`, `GitState`, `GitTree`), `bundle-cache.ts` (`createGitBundle`, `sharedFullBundle`), `git-index.ts` (`stagedIndex`, `INDEX_HASH`, `INDEX_SCRIPT`), `git-keeper.ts` (`gitKeeper`, `GitPlace`, `GitKeeper`, `gitPlace`), `timing.ts` (`pause`, `BOOTSTRAP_DEADLINES`, `BootstrapDeadlines`), `unusable.ts` (`unusable(provider, record, why)`), and `abort.ts` (`BootstrapAborted`, with `AcquireAborted` re-exported from `agent37/index.ts`).
2. **New `ssh-ready.ts` (`waitForSsh`):** Polls `ssh -o ConnectTimeout=5 ... true` with short backoff (500 ms to 2 s) until SSH answers, deadline expires, or `AbortSignal` fires. Required by Proxmox because API status `running` precedes DHCP and `sshd` readiness (`proxmox-api-and-live.md` Q3; `provider-seam-and-bootstrap.md` Q2.9).
3. **Provider-neutral PATH marker:** `NODE_SCRIPT` writes `export PATH="$HOME/.local/bin:$PATH" # squeal-node` on fresh installs and checks `grep -Eq 'squeal-(node|agent37)'` so existing Agent37 machines never receive duplicate lines.
4. **Actionable missing-tool errors:** `ensureNode` runs inside `acquire()` before `remote.setup` (026 D13.1), so `remote.setup` cannot install bootstrap prerequisites. If `curl`, `tar`, `sha256sum`, `git`, or `libatomic.so.1` (required by Node 25/26 tarballs, `proxmox-api-and-live.md` Q3) is missing on the guest, `ensureNode` / `ensureGitTree` fails with an explicit message naming the missing tool so the user fixes the template.
5. **Shared test helpers:** Move `fakeSshAt` and `startSshd` out of `agent37-api-mock.ts` and `spec-026-agent37-world.ts` into shared test helper modules so `proxmox` and other remote tests do not import Agent37 test files.

### D3. Dynamic SSH target on `wake()` and `ControlMaster` cleanup

1. **Contract:** `RemoteMachine.wake(signal?: AbortSignal): Promise<SshTarget | void>`. Existing providers keep returning `void`.
2. **Target swap on wake (`machine-share.ts` `reachOnce`):** When `wake()` returns an `SshTarget` whose `destination` or `args` differs from the active target:
   - close the existing SSH `ControlMaster` for the old target;
   - update the active target returned by `reach()` (via a mutable target slot in `machine-share.ts` or updated wrapper);
   - persist the new `destination` and `sshArgs` into `remote-machines.json` inside the same registry update as the wake (both leased and non-leased paths), so `squeal ps` (`snapshot-shape.ts` `machineOf`) attributes the runner host to the right machine and `squeal pools list` stays accurate.
3. **Close master on `lost()`:** `machine-share.ts` `lost()` closes the `ControlMaster` for the lost target so a powered-off or restarted guest never leaves a dead multiplexed socket open across the next reconnect (`provider-seam-and-bootstrap.md` Q3).

### D4. `proxmox` configuration and validation (`providers/proxmox/config.ts`)

User-owned `~/.config/squeal/pools.json` only, or `~/.config/squeal/remote.json` when `pools.json` is absent (never in repository files). `squeal.config.json` `remote.allowed: false` blocks it as it blocks every non-`local` pool; a `local` pool in the same stack still applies (amended 2026-12-04 by spec 026 Part 6, D30).

```jsonc
{
  "provider": "proxmox",
  "providerConfig": {
    "apiUrl": "https://pve.example:8006",
    "pveNode": "pve2",
    "tokenId": "squeal@pve!runner",
    "tokenSecretEnv": "PROXMOX_TOKEN_SECRET",
    "tls": { "caFile": "~/.config/squeal/pve-root-ca.pem", "serverName": "pve2" },
    "guestType": "qemu",
    "template": 9000,
    "pool": "squeal",
    "clone": "linked",
    "storage": null,
    "cores": 4,
    "memoryMb": 8192,
    "diskGb": null,
    "cpu": null,
    "sshUser": null,
    "sshKeyPath": "~/.ssh/squeal_ed25519",
    "sshPublicKeyPath": null,
    "sshJumpHost": null,
    "ipFilter": null,
    "sleep": "hibernate",
    "bootstrap": "git-bundle",
    "node": "node",
    "cache": ".squeal-remote"
  }
}
```

Validation rules (001 D11 loader rules; unknown keys rejected):
- `apiUrl`: required `https://` URL (no query/fragment, no embedded credentials; `http://` allowed only for loopback test mocks or rejected unless `https://`).
- `pveNode`: required non-empty Proxmox node name matching `^[A-Za-z0-9][A-Za-z0-9._-]*$` (amended 2026-12-01, row 029-06: renamed from `node` to avoid colliding with `settings.ts` `machineOf()`'s standard `node` binary field).
- `tokenId`: `user@realm!tokenname` format (never secret). Amended 2026-12-02 (the human, task 77eaa876; row 026-100): optional when the connection is proxied. Its format is checked whenever it is given; it is required at load when `"proxy": false`. At call time an omitted `tokenId` on a proxied connection sends the placeholder `proxy@pve!placeholder` (an injecting proxy replaces the header); on a direct one it fails before connecting, naming `tokenId`.
- `tokenSecretEnv`: optional env var name (default `"PROXMOX_TOKEN_SECRET"`); secret read only from `env[tokenSecretEnv]`, never logged, persisted, or passed on any CLI. Amended 2026-12-02 (row 026-100): unset or empty on a proxied connection sends a placeholder secret; on a direct one it fails naming `tokenSecretEnv` and saying a proxy may supply it.
- `proxy`, `proxyEnv`: added 2026-12-02 (row 026-100), the same keys and rules as `agent37` (026 D7.3.1) and D5.6 below. Neither enters the template key: a proxy changes how the API is reached, not the guest.
- `tls`: optional object, mutually exclusive forms:
  - `{ caFile: string, serverName?: string }` (`~` expanded via `os.homedir()`),
  - `{ fingerprint: string }` (SHA-256 hex with optional colons),
  - `{ insecure: true }` (explicit opt-in; logs a one-line warning on acquire).
  - Omitted: system CA trust store.
- `guestType`: `"qemu"` (default) | `"lxc"`.
- `template`: required positive integer VMID (`>= 100`) or non-empty template name string.
- `pool`: required non-empty Proxmox pool name (enforces pool-scoped token safety and enables pool-member inspection).
- `clone`: `"linked"` (default) | `"full"`.
- `storage`: optional non-empty storage name; validation rejects `storage` when `clone === "linked"` (Proxmox rejects `storage` on linked clones).
- `cores`: optional positive integer; `memoryMb`: optional integer `>= 512`; `diskGb`: optional positive integer (grow-only resize after clone).
- `cpu`: optional string (QEMU only, e.g. `"host"`; rejected on `lxc`). Default unset (keeps the template's CPU model).
- `sshUser`: optional non-empty username; defaults to `"ubuntu"` for `qemu`, `"root"` for `lxc`.
- `sshKeyPath`: optional private key path (`~` expanded); passed as `-i <path> -o IdentitiesOnly=yes`.
- `sshPublicKeyPath`: optional `.pub` path (QEMU only; rejected on `lxc` with a clear message explaining that Proxmox API cannot inject SSH keys into LXC clones and the public key must be baked into the LXC template). For QEMU, if omitted and `sshKeyPath` is set and `${sshKeyPath}.pub` exists, reads `${sshKeyPath}.pub` for cloud-init `sshkeys`.
- `sshJumpHost`: optional SSH jump destination passed as `-J <host>`.
- `ipFilter`: optional IPv4 CIDR (`a.b.c.d/prefix`) used to select the matching guest IP when a guest has multiple interfaces.
- `sleep`:
  - for `qemu`: `"hibernate"` (default) | `"pause"` | `"stop"` | `"shutdown"`;
  - for `lxc`: `"stop"` (default) | `"shutdown"` (`"hibernate"` and `"pause"` rejected by validation because `lxc-checkpoint` fails on Proxmox VE).
- `bootstrap`: `"git-bundle"` (default) | `"tree-sync"`.
- `node` / `cache`: standard remote Node.js binary and cache directory defaults (`"node"`, `".squeal-remote"`, inherited from `settings.ts` `machineOf()`).

**Template key (`template(config)`):** SHA-256 over canonical JSON of `{ apiUrl, pveNode, guestType, template, pool, clone, storage, cores, memoryMb, diskGb, cpu, sshUser, bootstrap }` so changing template, guest type, clone mode, sizing, or login user never reuses an incompatible guest.

### D5. Proxmox VE HTTP client and TLS (`providers/proxmox/{tls,api}.ts`)

1. **Transport:** Built on Node's built-in `node:tls` + `node:http` over an already verified TLS socket (amended 2026-12-01, review 0.1.698: preserves identical zero-dependency behaviour on Node 22.19 and 26.13 and guarantees pre-auth certificate verification before any HTTP bytes or `PVEAPIToken` leave the client).
2. **TLS modes:**
   - System CA: standard TLS verification over the shared `node:tls` socket.
   - `{ caFile, serverName }`: reads PEM once per client, passes `ca` and `servername` (plus `checkServerIdentity` matching `serverName` when connecting by IP to a hostname-only Proxmox leaf cert).
   - `{ fingerprint }`: opens TLS socket via `createConnection` with `rejectUnauthorized: false`, normalizes and constant-time compares `socket.getPeerX509Certificate().fingerprint256` BEFORE sending the HTTP request line and `Authorization: PVEAPIToken=...` header; destroys the socket immediately on mismatch.
   - `{ insecure: true }`: `rejectUnauthorized: false`.
3. **Authentication:** Header `Authorization: PVEAPIToken=${tokenId}=${secret}` on every request. Form-encoded bodies (`application/x-www-form-urlencoded`) for `POST`/`PUT` endpoints.
4. **UPID task polling:** Every async endpoint (`clone`, QEMU `config`, `start`, `shutdown`, `stop`, `suspend`, `resume`, `DELETE`) returns a UPID string. `waitTask(node, upid, signal)` polls `GET /nodes/{node}/tasks/{upid}/status` (500 ms -> 2 s capped backoff) until `status === "stopped"`. If `exitstatus !== "OK"`, fetches the tail of `GET .../tasks/{upid}/log` and throws with both `exitstatus` and log tail.
5. **Pool-scoped missing-guest detection:** Because pool-scoped tokens receive HTTP 403 (not 404) for a missing VMID (`proxmox-api-and-live.md` Q1), `existsInPool(pool, vmid)` reads `GET /pools/{pool}` and checks `members` for `{ vmid, type }`. `inspect()` treats a VMID absent from the pool as `null` ("gone") rather than an auth failure, while surfacing genuine 401/403 token errors.
6. **Proxy (amended 2026-12-02, the human, task 77eaa876; row 026-100).** The transport no longer goes direct only (the "No proxy" of row 029-06). The API is reached through the transport shared with `agent37`, `providers/proxy.ts`: `proxy` unset or `null` honours `HTTPS_PROXY` / `NO_PROXY` from `env`; `false` is always direct (a LAN host on a machine with a global proxy); an `http:` or `https:` URL without credentials is used as given; `proxyEnv` names a variable whose URL may carry Basic credentials and fails closed when unset. When proxied, the client opens the HTTP `CONNECT` tunnel first, then runs the D5.2 TLS handshake over that socket with the same trust modes (`system` now uses the shared roots + `NODE_EXTRA_CA_CERTS` + `SSL_CERT_FILE`). A `fingerprint` pin is still checked against the peer certificate of that inner handshake before one HTTP byte or the token is written. Errors name the proxy as `host:port` only. SSH to the guest is unchanged: it goes to the guest's address, through `sshJumpHost` when set; the proxy covers the API only. `http:` API URLs (loopback test mocks) stay direct.

### D6. Clone, concurrency races, configuration, and abort safety (`providers/proxmox/acquire.ts`)

1. **Reuse path (`request.claimed`):** If `claimed.provider === "proxmox"`, inspect `claimed.state` (`node`, `vmid`, `guestType`, `pool`). If the VMID exists in `pool`: wake it (D7), discover its current IP, wait for SSH (`waitForSsh`), run `ensureNode` + `ensureGitTree` (if `git-bundle`), and return the `RemoteMachine`. If gone from `pool`, log and fall through to fresh clone.
2. **Template resolution:** If `template` is a string name, query `GET /nodes/{node}/{qemu|lxc}` and find the single entry with `template === 1 && name === settings.template`. Reject with a clear error if zero or multiple templates match.
3. **Concurrent clone retry loop:** Up to 6 attempts with random 200 to 1500 ms jitter:
   - call `GET /cluster/nextid` (jumping past previously attempted VMIDs on retry);
   - call `POST /nodes/{node}/{qemu|lxc}/{templateVmid}/clone` with `newid`, `name` (QEMU) or `hostname` (LXC) set to `squeal-<repoHash8>-<rand6>`, `pool`, `full: clone === "full" ? 1 : 0`, `storage` (only when `full === 1`), and `description: "squeal-managed: id=<machineId> repo=<repoHash8>"`;
   - do NOT pass `tags` on the clone call (LXC create/clone rejects `tags` with 403 for pool-scoped tokens);
   - retry on HTTP 500 or task failure matching `already exists`, `is locked`, or `can't lock file` (covers both QEMU `nextid` collision and LXC source-template `CT is locked (disk)`).
4. **Abort during clone (`request.signal`):** Once `clone` returns a `UPID` (in ~20 ms), if `signal` aborts while the task runs:
   - call `DELETE /nodes/{node}/tasks/{upid}` and poll until the task stops (`proxmox-api-and-live.md` Q1: cancels the clone cleanly and removes its volume);
   - verify `existsInPool(pool, vmid)`: if the guest completed creation anyway, stop and destroy it (`DELETE ?purge=1`) before rejecting with `BootstrapAborted`.
5. **Post-clone configuration (retried up to 3 times on `can't lock file`):**
   - **QEMU:** `POST /nodes/{node}/qemu/{vmid}/config` (await UPID) setting `cores`, `memory`, `cpu` (if configured), `ciuser` (`sshUser`), URL-encoded `sshkeys` (if public key available), and `tags: "squeal"`. If `diskGb` is set and larger than current root disk, `PUT /nodes/{node}/qemu/{vmid}/resize` (`disk`, `size: "${diskGb}G"`).
   - **LXC:** `PUT /nodes/{node}/lxc/{vmid}/config` (sync) setting `cores`, `memory`, and `tags: "squeal"`. If `diskGb` is set and larger than current `rootfs`, `PUT /nodes/{node}/lxc/{vmid}/resize` (`disk: "rootfs"`, `size: "${diskGb}G"`).
6. **Start, IP, SSH, bootstrap:** Call `POST .../status/start` (await UPID), poll IP discovery (D7), run `waitForSsh`, then run shared `ensureNode` and `ensureGitTree` (if `git-bundle`). On any failure or abort during steps 5 or 6 for a newly created guest, stop and destroy the fresh guest before throwing so no untracked guest leaks.

### D7. IP discovery, SSH args, sleep, wake, and destroy (`providers/proxmox/machine.ts`)

1. **Display ID:** `proxmox:<node>:<guestType>:<vmid>` (e.g. `proxmox:pve2:qemu:117`).
2. **IP discovery (`discoverIp`):**
   - **LXC:** poll `GET /nodes/{node}/lxc/{vmid}/interfaces` (500 ms to 2 s backoff, deadline 60 s).
   - **QEMU:** poll `GET /nodes/{node}/qemu/{vmid}/agent/network-get-interfaces` (ignoring HTTP 500 `QEMU guest agent is not running` while booting; deadline 120 s).
   - **Selection:** discard interfaces named `lo`, `docker0`, `br-*`, `veth*`, and addresses in `127.0.0.0/8`, `::1`, `fe80::/10`, `169.254.0.0/16`. If `ipFilter` CIDR is configured, pick the first IPv4 inside that CIDR; otherwise prefer the first IPv4 on `net0`/first remaining interface.
3. **SSH target (`SshTarget`):**
   - `destination`: `${sshUser}@${ip}`.
   - `args`:
     - `-o StrictHostKeyChecking=accept-new`
     - `-o UserKnownHostsFile=<stateDir>/known-hosts/<sanitizedId>` (per-machine file under `$XDG_STATE_HOME/squeal/known-hosts/`, removed when the machine is destroyed; prevents reused-DHCP-IP host-key collisions without disabling verification mid-session)
     - `-o ServerAliveInterval=15 -o ServerAliveCountMax=3` (ensures a hard-stopped or crashed guest fails within ~45 s instead of hanging indefinitely, `proxmox-api-and-live.md` Q3; Squeal closes ControlMaster before `machine.sleep()`, so keepalives never prevent idle sleep)
     - `-o LogLevel=ERROR`
     - `-i <sshKeyPath> -o IdentitiesOnly=yes` (when `sshKeyPath` is configured)
     - `-J <sshJumpHost>` (when `sshJumpHost` is configured).
4. **Sleep (`machine.sleep()`):**
   - **QEMU `"hibernate"` (default):** `POST /nodes/{node}/qemu/{vmid}/status/suspend` with `todisk=1` (await UPID; 4.9 to 10 s, frees host RAM, writes a state volume deleted automatically on resume).
   - **QEMU `"pause"`:** `POST .../status/suspend` with `todisk=0` (await UPID; ~0.3 s, keeps host RAM).
   - **QEMU `"shutdown"` / `"stop"`:** `POST .../status/shutdown` (with `timeout=30, forceStop=1`) or `POST .../status/stop`.
   - **LXC `"stop"` (default) / `"shutdown"`:** `POST .../status/stop` (~1.3 s) or `POST .../status/shutdown` (~2.1 s).
   - Retry transient `can't lock file` errors up to 3 times with short jitter.
   - Skip if guest is already stopped/hibernated/paused.
5. **Wake (`machine.wake(signal)`):**
   - Inspect `status/current` + `config`:
     - QEMU paused (`qmpstatus === "paused"`): `POST .../status/resume` (await UPID).
     - QEMU hibernated (`lock: "suspended"` or `vmstate`) or `stopped`: `POST .../status/start` (await UPID; Proxmox restores the hibernate state volume and removes it automatically, ~3.1 to 3.9 s).
     - LXC `stopped`: `POST .../status/start` (await UPID, ~4.5 to 5.8 s total to SSH).
     - Already running and unpaused: no power call.
   - Re-run `discoverIp(signal)` and `waitForSsh(newTarget, signal)`.
   - Refresh `.git` via `gitKeeper` if `git-bundle`.
   - Return `newTarget` if `newTarget.destination !== current.destination` (triggering D3 master close and registry persistence); otherwise return `undefined`.
6. **Release (`machine.release(reason, signal)`):**
   - `"idle"` / `"daemon-exit"`: calls `sleep()`.
   - `"worktree-removed"` / `"unused"`:
     - Check `existsInPool(pool, vmid)`; if already absent, remove per-machine `known_hosts` file and return.
     - If running or paused/suspended: call `POST .../status/stop` (await UPID; retry once on `can't lock file`).
     - Call `DELETE /nodes/{node}/{qemu|lxc}/{vmid}?purge=1` (await UPID; never pass `destroy-unreferenced-disks=1`).
     - Remove per-machine `known_hosts` file.
7. **Capabilities:** `{ hasGitRepository: bootstrap === "git-bundle", sleepOnIdle: true, ephemeralHostKey: true }`.
8. **Reattach (`reattach(record, config, env)`):** Reconstructs `RemoteMachine` from `record.state` (`node`, `vmid`, `guestType`, `pool`, `knownHostsPath`, `bootstrap`) using API-only `sleep()` and `release()` so `squeal pools sleep` and `squeal pools prune` work with no running daemon. Returns `unusable("proxmox", record, ...)` if state is malformed (never throws).

### D8. User setup, least-privilege token, and template docs

Add a concise Proxmox section to Squeal's remote documentation / skill reference covering:
- Minimal `PVEAPIToken` privileges (`proxmox-api-and-live.md` Q1):
  - `/vms/<template>`: `VM.Clone`, `VM.Audit`
  - `/pool/<pool>`: `VM.Allocate`, `VM.Audit`, `VM.PowerMgmt`, `VM.Config.CPU`, `VM.Config.Memory`, `VM.Config.Disk`, `VM.Config.Options`, `VM.Config.Cloudinit` (QEMU), `VM.GuestAgent.Audit` (QEMU), `Pool.Audit`
  - `/storage/<guest-storage>`: `Datastore.AllocateSpace`, `Datastore.Audit`
  - `/sdn/zones/<zone>/<bridge>`: `SDN.Use`
- QEMU template recipe prerequisites: Ubuntu 24.04 cloud image with `qemu-guest-agent` pre-installed (cuts boot-to-IP from 50 s to ~10 s), `curl`, `git`, `tar`, `xz-utils`, `libatomic1` (for Node 25/26), `openssh-server`, and non-root `ubuntu` user.
- LXC template recipe prerequisites: pre-baked SSH authorized public key (Proxmox API cannot inject SSH keys into LXC clones), `curl`, `git`, `tar`, `xz-utils`, `libatomic1`, `ca-certificates`, `openssh-server`, `nesting=1` if tests use Docker, and a non-root login user recommended (avoiding the 3 `chmod`/`EACCES` failures observed as `root`).
- Example stacked pool config (`local -> proxmox -> agent37`).

### D9. Pooling, sharing, CLI, and key format

- Works with Spec 026 Slice 1 (`start: "on-demand"`, `keep`, `keepHours`, `idleSleepMinutes`, `squeal pools list|sleep|prune`, with `squeal remote` a deprecated alias since spec 026 D30.2) and Slice 2 (`pools`, `maxLeases`, `whenFull`, `environmentMode: "remote-key"`).
- `squeal pools list`, `squeal status`, and `squeal ps` render `provider: "proxmox"` and `proxmox:<node>:<guestType>:<vmid>` without any vendor-specific CLI changes.
- `KEY_FORMAT_VERSION` remains `21` (`src/core/keys/key-format.ts` untouched).

### D10. Testing and proof

1. **Wave 1 (seam refactor, standalone reviewed candidate):**
   - `029-03`: provider traits (D1) + `registry-compat.test.ts` `proxmox` case.
   - `029-04`: shared `providers/bootstrap/` extraction + `waitForSsh` + shared test helpers (`fakeSshAt`, `startSshd`).
   - `029-05`: dynamic `wake()` target swap + registry persistence + `lost()` master close (D3).
   - All existing Agent37, remote, settings, pool, and E2E tests pass unchanged.
2. **Wave 2 (`proxmox` provider):**
   - `029-06`: `providers/proxmox/{config,tls,api}.ts` + mock HTTPS PVE API server covering CA+`servername`, pre-auth fingerprint pin (pass and mismatch verifying no `Authorization` header sent), `insecure`, UPID polling/cancel, and pool-token 403 missing-guest detection, verified on both Node 22.19 and 26.13.
   - `029-07`: `providers/proxmox/{acquire,machine,index}.ts` + registry entry covering QEMU and LXC acquire, claimed reuse, `nextid`/`CT is locked`/`can't lock file` retries, abort mid-clone UPID cancel, hibernate/pause/stop + wake with IP change, `purge=1` destroy, `reattach`, and `squeal remote list/sleep/prune`.
3. **Wave 3 (E2E, stacked pools, docs, and live dogfood):**
   - `029-08`: `test/e2e/spec-029-proxmox.test.ts` running the built plugin bundle against mock HTTPS PVE API + loopback `sshd` (including `127.0.0.1 -> 127.0.0.2` IP change on `wake()`), stacked pool `local -> proxmox -> agent37` test, and D8 docs.
   - `029-09`: live dogfooding on the lab Proxmox host (QEMU hibernate/wake + LXC stop/start, Vitest + `node:test` + Git + coverage + `squeal remote list/sleep/prune`), recorded in `lessons.md` with zero leftover lab guests verified via `bin/list`.

## Open questions

1. **LXC `ostemplate` create mode (follow-up option):** Proxmox VE API accepts `ssh-public-keys` on `POST /nodes/{node}/lxc` (creating a fresh container from an `ostemplate` tarball, ~42 s cold bootstrap), but does not accept it on `POST /nodes/{node}/lxc/{vmid}/clone` or `PUT /nodes/{node}/lxc/{vmid}/config`. Wave 2 ships clone-from-template (pre-baked public key in LXC template, 1 s linked clone); adding an optional `ostemplate` create mode later is additive if the human wants it. (Owner: human.)
2. **QEMU default `sleep` value:** `providerConfig.sleep` is user-configurable (`"hibernate" | "pause" | "stop" | "shutdown"` on QEMU, `"stop" | "shutdown"` on LXC). Spec defaults to `"hibernate"` on QEMU (3.1 to 3.9 s wake, frees RAM, temporary state volume) and `"stop"` on LXC; easy to flip default before Wave 2 if the human prefers `"stop"`. (Owner: human.)

## References

- `research/proxmox-api-and-live.md` (row 029-01, Proxmox VE 9.2.2 live measurements and API schema)
- `research/provider-seam-and-bootstrap.md` (row 029-02, codebase seam audit at `dc50298b3e`)
- `docs/specifications/026-tiered-and-cloud-execution/spec.md` (D6 to D28, remote provider seam, Slice 1 dormant/shared machines, Slice 2 stacked pools)
- `docs/specifications/021-remote-store-and-execution/spec.md` (Part 3 SSH runner-host protocol, blob proof, D19 `needsRepository`)
