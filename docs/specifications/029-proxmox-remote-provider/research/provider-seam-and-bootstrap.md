# Research: provider seam and bootstrap (spec 029, topic `provider-seam-and-bootstrap`)

Row 029-02. Read-only audit of this repository at commit `dc50298b3e` (2026-11-30). No probe was run: every finding is `read in source code` at that commit unless tagged `inferred`. Paths below drop the prefix `src/core/runner-host/remote/` as `R/`. The brief names `test/core/runner-host/remote/`; at HEAD that folder does not exist, and the tests live in `test/runner-host/remote/`.

## Questions answered

| # | Question | Answer in one line | Tag |
|---|---|---|---|
| 1 | Vendor-name coupling | 9 vendor branches in core across 4 files; 4 static provider traits remove all but the `ssh` `target` config rule | read in source code |
| 2 | Shared SSH bootstrap | `bootstrap.ts`, `bundle-cache.ts`, `git-index.ts` and the Git keeper in `machine.ts` are transport-agnostic over `SshTarget`; 9 Agent37 assumptions listed | read in source code |
| 3 | Lifecycle, pools, dynamic IP | A new IP after `wake()` is not seen today (`RemoteMachine.ssh` is fixed; the record is not rewritten); a cold stop loses nothing, since every sleep closes the host first; `refuse` replacement is harmful on one Proxmox host | read in source code, partly inferred |
| 4 | Tests, key format, bundles | Mirror the agent37 test layout with a mock PVE API; `KEY_FORMAT_VERSION` (21) is untouched; `test/version-sensitive.txt` gains entries only for fakes that echo `process.version`; plugin `dist` bundles change | read in source code |

## Q1. Vendor-name coupling inventory

**Provider internals (fine as they are):** `R/providers/agent37/*`, `R/providers/command.ts` (`provider: "command"` at 171, `claimed.provider === "command"` at 215), `R/providers/ssh.ts`, the registry `R/providers/index.ts:12-17` (`PROVIDERS`, the one line D6.3 allows). `src/cli/remote-tunnel.ts:2-8,40` imports `providers/agent37/tunnel.ts` and accepts only `agent37`; it is a hidden CLI helper for Agent37's `ProxyCommand`, not core logic (`src/cli/main.ts:471`).

**Core logic that branches on a vendor name** (spec 026 D6 says core "never branches on a vendor name"):

| Place | What it decides | Branch |
|---|---|---|
| `R/provider.ts:6` | imports `AGENT37_DEFAULTS` from `providers/agent37/config.ts` | core depends on a provider |
| `R/provider.ts:202-207` `shareable()` | D15.1 shareable machine | `"agent37"`, or `"command"` with `sleepOnIdle` |
| `R/provider.ts:215-226` `machineTemplate()` | D15.2 template key | `"agent37"` region/type/template; `"command"` SHA-256 of `acquire`; else `""` |
| `R/provider.ts:229-241` `templateFromState()`, `agent37Template()` | template of a pre-D15 record | `"agent37"` only |
| `R/machine-share.ts:351-358` `leases()` | lease before any machine is known | `provider.kind === "agent37"` true; `!== "command"` false; command reads the registry |
| `R/settings.ts:155-156` `startOf()` | D14.1 default `start` of a legacy entry | `"agent37"` on-demand, else eager |
| `R/pools.ts:237-242` `startOfStack()` | D18.3 default `start` of a stack | one `"ssh"` or `"command"` pool eager, else on-demand |
| `R/settings.ts:451-458` `MANAGED_PROVIDERS`, `diskCheckDefaults()` | D11.2 default `onSlowDisk` | `["agent37"]` refuse, else warn |
| `R/settings.ts:351,371` `machineOf()` | top-level `target` | `provider.kind === "ssh"` |

The `target` check (`settings.ts:351`) is a config-shape rule for the built-in `ssh` provider and can stay.

**Inconsistency a `proxmox` entry would hit today:** a legacy `{ "provider": "proxmox" }` entry starts `eager` (`settings.ts:156`), but the same provider as the only pool of a stack starts `on-demand` (`pools.ts:241`). `machineTemplate("proxmox", …)` returns `""` (`provider.ts:225`), so every Proxmox machine of a repository would share one template group whatever its node, template VMID or size. `shareable()` returns false, so Proxmox machines would never be leased or shared.

**Already generic** (no vendor name): `R/lane.ts`, `R/connect.ts`, `R/daemon-lane.ts`, `R/pool-router.ts`, `R/lease.ts`, `R/prune.ts`, `R/prune-unused.ts`, `R/machine-claim.ts`, `R/share-lease.ts`, `R/summary.ts`, `R/dormant-line.ts`, `R/dormant.ts`, `src/cli/remote.ts`, `src/cli/remote-list.ts`, `src/core/ps/`. They reach a provider through `providerOf(record.provider)` or read capabilities. `capabilities.ephemeralHostKey` is set by providers but read by no core module: agent37 adds its own `StrictHostKeyChecking=no` and `UserKnownHostsFile=/dev/null` (`providers/agent37/index.ts:100-103`).

**Minimal trait surface.** Four static fields on `RemoteMachineProvider`, read through `providerOf(record.provider)` so that a persisted record needs no new field:

```ts
interface RemoteMachineProvider {
  // existing: kind, validate, acquire, reattach
  /** D15.1: "always" (agent37, proxmox), "never" (ssh), "when-sleeps-on-idle" (command). */
  readonly sharing: "always" | "never" | "when-sleeps-on-idle";
  /** D15.2: the template key of a lane's config, and of an older record's state ("" when none). */
  template(config: Readonly<Record<string, unknown>>): string;
  templateFromState?(state: unknown): string;
  /** D14.1, D11.2: defaults a lane gets when it sets none. */
  readonly defaults: { readonly start: LaneStart; readonly onSlowDisk: "warn" | "refuse" };
  /** D11: a slow disk is replaced by a fresh acquire (another host); false keeps the machine and refuses it. */
  readonly replaceOnSlowDisk: boolean;
}
```

`shareable(record)` becomes `sharing === "always" || (sharing === "when-sleeps-on-idle" && record.capabilities.sleepOnIdle)`; an unknown provider reads `"never"`. `leases()` keeps its registry read for `"when-sleeps-on-idle"` only. `startOf` and `startOfStack` read `defaults.start` (a stack of several pools stays on-demand). `diskCheckDefaults` reads `defaults.onSlowDisk`. `machine-share.ts:637` adds `replaceOnSlowDisk` to its `capabilities.sleepOnIdle` test. Existing behaviour is kept when agent37 declares `{ sharing: "always", start: "on-demand", onSlowDisk: "refuse", replaceOnSlowDisk: true }`, command `{ "when-sleeps-on-idle", "eager", "warn", true }` and ssh `{ "never", "eager", "warn", false }`; a stack of one `agent37` pool stays `on-demand` as `pools.ts:241` gives it. The registry imports `agent37/index.ts`, which imports only types from `provider.ts`, so `provider.ts` reading the registry makes no runtime cycle (`inferred`; a `providers/traits.ts` module avoids the question).

The tests that pin today's defaults keep passing under that mapping: `test/runner-host/remote/settings-start.test.ts:36-42`, `settings.test.ts:243-251`, `machines-store.test.ts:184-209`.

**Cross-version note.** The frozen 0.1.670 reader `test/runner-host/remote/registry-0.1.670.ts:144-147` decides `shareable` by name, so a 0.1.670 daemon sharing `remote-machines.json` sees a `proxmox` record as one per worktree. Its pickers then never claim it; `registry-compat.test.ts:98` should gain a `proxmox` record case (`inferred` consequence).

## Q2. Shared SSH bootstrap extraction

**Transport-agnostic, move to a shared module** (all take an `SshTarget` and use `sshRun` from `R/ssh.ts`; none calls the Agent37 API):

| File | Symbols |
|---|---|
| `providers/agent37/bootstrap.ts` | `BootstrapDeadlines`, `BOOTSTRAP_DEADLINES` (35-45), `NODE_SCRIPT` (56-82), `scriptCommand` (85), `ensureNode` (93-111), `STATE`, `LOOK_SCRIPT`, `SYNC_SCRIPT` (119-158), `GitState`, `gitStateOf`, `localGitState` (161-192), `GitTree`, `remoteGitState`, `knownHere`, `ensureGitTree` (195-267), `sendGit` (273-330), `sendIndex` (333-363) |
| `providers/agent37/bundle-cache.ts` | the whole file: `SINGLE_THREAD_PACK` (28), `fullBundleKey` (31), `createGitBundle` (127), `sharedFullBundle` (287); its cache is `<commonDir>/squeal/remote-bundles` (239), already provider-neutral |
| `providers/agent37/git-index.ts` | the whole file: `INDEX_HASH` (36), `INDEX_SCRIPT` (44-59), `StagedIndex`, `stagedIndex` (101) |
| `providers/agent37/machine.ts` | `pause` (83-96), `GitKeeper`, `GitPlace`, `gitKeeper` (124-172); `unusable` (232-244) once its `provider: AGENT37` (236) is a parameter |
| `providers/agent37/index.ts` | `gitPlace` (290-297), `aborted` (237-242), and the sequence in `bootstrap()` (244-287): `ensureNode`, places with `repositoryTreeDir`, `ensureGitTree`, `gitKeeper` |

Stays Agent37's: `Agent37State`, `stateOf`, `apiOf`, `goneError`, `untilRunning`, `agent37Machine` (`machine.ts`), `agent37Ssh`, `claimedState`, `instanceName`, `acquire`, `reuse` (`index.ts`), `config.ts`, `api.ts`, `net.ts`, `tunnel.ts`, `websocket.ts`.

**Agent37-specific assumptions hidden in those files:**

1. **PATH marker.** `NODE_SCRIPT` prepends `export PATH="$HOME/.local/bin:$PATH" # squeal-agent37` to `~/.bashrc` and `~/.profile` once, keyed by `grep -q squeal-agent37` (`bootstrap.ts:76-80`). A renamed marker would add a second line on existing Agent37 machines unless the grep accepts both. The prepend relies on bash reading `~/.bashrc` for a non-interactive `ssh host cmd` (`inferred`); a `dash` login shell reads neither file then. Node itself is an absolute path (`bootstrap.ts:82`, `places.node`), so only the `npm`, `npx` and corepack shims in `~/.local/bin` depend on it.
2. **Tools before any `remote.setup`.** `ensureNode` needs `curl` and HTTPS egress to `nodejs.org` (65-66), `sha256sum`, `grep`, `tar`, `xz` or else `gzip` (62-63), `mktemp`, `uname`, `ln`, a writable `$HOME`; x86_64 and aarch64 only (61). `git-bundle` needs `git` there (`SYNC_SCRIPT`, `INDEX_SCRIPT`). Core's `ensureBundle` needs `tar` (`R/bundle.ts:158`) and Node.
3. **Order against `remote.setup`.** The provider bootstraps inside `acquire` (`index.ts:189-191`), before `startRemoteHost` (`R/connect.ts:227`) runs the setup script (D13.1: tree, setup, look, install). So `remote.setup` cannot install `curl`, `xz` or `git` for the bootstrap; a Proxmox template must carry them.
4. **Login user.** `defaultSshUser` (`config.ts:82-87`) picks `root` for `agent37-ubuntu` or a `/root` disk, else `node`. A `root` login made 3 `chmod`/`EACCES` tests fail (`remove.test.ts`, `stop-lock.test.ts`; 026 `status.md:43`). Node installs under `$HOME/.local/node-v<V>` for either user (59).
5. **`bootstrap: "git-bundle" | "tree-sync"`** is parsed in Agent37's config (`config.ts:13`, default at 44) and decides `hasGitRepository` (`index.ts:267-283`). It is a generic choice that a shared module should take as a parameter.
6. **`AcquireAborted`** (`index.ts:58-62`) says "Agent37 acquire stopped"; tests import it (`agent37.test.ts:24`).
7. **Names in output.** The local temp prefix `squeal-agent37-bundle-` (`bootstrap.ts:246`); log lines "Agent37 instance … git history sent" (`index.ts:272-274`); the header comment of `bundle-cache.ts:11`.
8. **Deadlines.** `BOOTSTRAP_DEADLINES` (node 300 s, bundle 900 s, ssh 120 s) and `TIMING.readyMs` 300 s (`index.ts:64-69`) were sized for Agent37; `TIMING.cli` (68) exists only for the tunnel `ProxyCommand`.
9. **Wake readiness.** Agent37's `wake` waits for API status `running` only (`machine.ts:99-121`, `209-215`); it never probes SSH. That is enough there because the tunnel answers once the instance runs (`inferred`). A Proxmox `running` status does not mean an IP or `sshd` exists yet, so a shared helper should offer an SSH-ready wait (core has none: no `ConnectTimeout` in `R/`).

**Imports of `providers/agent37/` from outside it.** Source: `R/provider.ts:6`, `R/providers/index.ts:2`, `src/cli/remote-tunnel.ts:2-8`. Tests importing agent37 source: `test/cli/remote-tunnel.test.ts:13,17`; `test/e2e/spec-026-agent37-world.ts:7`; `test/runner-host/remote/providers/agent37-api.test.ts:7,11`, `agent37-bundle-cache.test.ts:18,23`, `agent37-git-index.test.ts:6,10`, `agent37-git-sync.test.ts:16,20`, `agent37-node.test.ts:19`, `agent37-servers.ts:7`, `agent37-tunnel-close.test.ts:8,12`, `agent37.test.ts:23-24`; `test/runner-host/remote/prune-pools-agent37.test.ts:13`, `prune-unused-agent37.test.ts:13`. The generic fake `fakeSshAt` sits in `test/runner-host/remote/providers/agent37-api-mock.ts:134` and is imported by non-Agent37 tests: `test/e2e/spec-026-remote-fixture.ts:14`, `test/daemon/dormant-daemon-fixture.ts:25`, `test/runner-host/remote/daemon-lane-dormant.test.ts:23`, `daemon-lane-exit.test.ts:18`, `pool-router-fixture.ts:26`. Moving the shared code moves the bootstrap, Git-index and bundle-cache tests' imports with it.

## Q3. Lifecycle, pooling and dynamic IP

**Wake path today.** A lane's connect (`R/daemon-lane.ts:639-672`) calls `share.reach()` (643). `reachOnce` (`R/machine-share.ts:519-551`) calls `m.wake()` on the same `RemoteMachine` object (541). `reach()` returns `target(reached)` (816), built from `m.ssh` at every call (`target`, 401-405). So the lane would see a new address only if `m.ssh` changed.

**Where `ssh.destination` is fixed after `acquire()`:**

| Place | Behaviour on a new IP after `wake()` |
|---|---|
| `R/provider.ts:85` `readonly ssh: SshTarget` | the contract gives `wake()` no way to report a new target; a provider could expose a getter (TypeScript allows it), but nothing tells core it changed |
| `R/provider.ts:282-283` `recordOf` | `destination` and `sshArgs` are written only at acquire (`recordAcquired`, `machine-share.ts:379-388`; `recordingAcquired`, `share-lease.ts:238`) |
| `R/machine-share.ts:545` | a non-leased wake rewrites only `status` and `lastUsedAt`; a leased wake rewrites the lease claim only |
| `src/core/ps/snapshot-shape.ts:286` `machineOf` | `squeal ps` maps a host's ssh destination to `record.destination`; a stale one leaves the host unattributed |
| `R/prune.ts:317-333`, `src/cli/remote.ts:149` `reattach` | the machine is rebuilt from `record.destination`; harmless for an API-driven `sleep` or `release`, wrong for any SSH step |
| `R/providers/command.ts:197-207,215-219` | a reused command machine takes `claimed.destination`; its `wake` hook cannot return a new one |
| `R/ssh.ts:179-183` `controlSocket` | keyed by machine id and worktree root, not destination: the ControlPath survives an IP change |

The ControlMaster is closed before every planned sleep (`machine-share.ts:447`, then `m.sleep()` at 450), at a lease loss (306), a replacement (662) and the exit (716, 788). It is not closed by `lost()` (`machine-share.ts:854-857`), which `lane.ts:471` calls when a host is lost. After a guest stopped or moved outside Squeal, the next `ssh` with `ControlMaster=auto` may reuse a master still bound to the old address until TCP gives up; no `ServerAliveInterval` is set (`inferred` from `ssh(1)` semantics; not measured).

**Minimal seam change.** Let `wake(signal)` resolve to an optional new `SshTarget` (or `void` as today). In `reachOnce`, when it returns one: close the master at the old target, replace the in-memory target (make `machine` a wrapper, or `RemoteMachine.ssh` a getter), and write `destination` and `sshArgs` in the same registry edit as the wake (`updateMachine` for a non-leased machine; the lease edit for a leased one). Also close the master in `lost()`. A Proxmox `acquire` given `claimed` must rediscover the IP from the API and ignore `claimed.destination`; `recordAcquired` already persists the result. Code that reads `destination` for SSH outside a daemon is only `reattach`, so `remote sleep` and `prune` keep working if the Proxmox `sleep` and `release` use the API alone.

**Cold stop versus memory-preserving suspend.** The runner host is an `ssh` child (`R/connect.ts:272`). On idle, `lane.sleep` closes the host adapter (`R/lane.ts:1424`) before `machineSleep` (1425), which closes the master and calls `m.sleep()`. So no runner-host process survives any sleep, for any provider: a QEMU suspend to RAM keeps the guest's page cache, never a warm Vitest host (`read in source code`; the cache benefit is not measured). After the sleep, `failures` resets (1430) and status reads "asleep; the next … run wakes it" (1431). The next connect re-runs `startRemoteHost` (`connect.ts:227-282`): `ensureBundle` (237, finds Squeal present), a disk check for the new incarnation (247; `incarnation++` at `machine-share.ts:542`), the commands look, the tree delta, and the install and `remote.setup` marks. Everything Squeal keeps there is on the guest's disk under the cache (`connect.ts:166-180`; per-tree `tmp` and `cache`, D8.2), which an LXC stop and start keeps. Results stay in the local store (spec 026 D15.5). So a cold-stopped LXC reconnects without lost state (`read in source code`). The risk is the first connect after `start`: if `wake()` returns before `sshd` answers, `ensureBundle`'s `ssh` fails, the lane goes down with a 30 s backoff (`lane.ts:295`) and files run locally under `whenLost: "local"`. No false failure is stored, but the remote is idle for the backoff. The Proxmox `wake` must wait for an IP and an SSH answer.

**Sharing, templates and stacked pools.**

- Matching is `inGroup` (`R/lease.ts:154-161`): `provider`, `repositoryKey`, `template`, `pool`. The claim order is in `pickForClaim` (179-194). A Proxmox `template()` must hash everything that makes two guests unequal: node, template VMID, guest type (`lxc` or `qemu`), clone mode, cores, memory, disk, the SSH user and the bootstrap mode. Agent37's key leaves out `vcpu`, `memoryGb`, `diskGb` and `bootstrap` (`provider.ts:235-241`), so a resized lane reuses an old instance there (`inferred` gap).
- `start: "on-demand"`: see the Q1 inconsistency. `keep` (1) and `keepHours` (8) default for every provider (`R/settings.ts:112-124`). `idleSleepMinutes` defaults to 5 for a `sleepOnIdle` machine (`settings.ts:130-132`).
- `maxLeases` and `whenFull` live in slot records (`R/slot-lease.ts`) and the router; neither names a provider. A stack `local -> proxmox -> agent37` routes by pool order and pool names (`R/pools.ts:250-272`, `laneOfRecord` 281-297). `laneOfRecord` gives a pool-less record the first pool of its stack with the record's provider (296), so two `proxmox` pools in one stack need named pools.
- **`onSlowDisk: "refuse"` replacement.** On a refused slow disk, a machine with `capabilities.sleepOnIdle` is destroyed (`release("worktree-removed")`, `machine-share.ts:663`) and the connect acquires a fresh one once (`daemon-lane.ts:666-667`), at most 2 per hour (`R/disk-recheck.ts:16`), rechecked after 5 min (13). On one Proxmox host a new clone lands on the same storage, so it will likely measure the same, and each round costs a clone, a boot, a Node install, a Git bundle and a fresh `node_modules` (`inferred`). Recommendation: `proxmox` defaults to `warn` (not in `MANAGED_PROVIDERS`) and declares `replaceOnSlowDisk: false`, so a user's `refuse` refuses without destroying.

**CLI and status.** `squeal remote list` (`src/cli/remote-list.ts:88,142`), `squeal remote sleep` (`src/cli/remote.ts:137,148`), `squeal remote prune` (`R/prune.ts:286-289`), `squeal status` (`R/summary.ts:97,158`, `R/dormant-line.ts:20-23`) and `squeal ps` (`src/core/ps/render.ts:217`) print `provider` as data and branch on none. The only provider list shown to users is `PROVIDER_KINDS` in the config problem text (`settings.ts:350`). The hidden `squeal remote-tunnel` accepts only `agent37`.

## Q4. Test strategy, key format and bundles

**How agent37 is tested.** A local HTTP or HTTPS mock of the control plane (`test/runner-host/remote/providers/agent37-api-mock.ts:81`, with `beforeCreate` for the abort race and `tryAgain` for `409`), and `fakeSshAt` (134), which runs the remote command in a local home and logs each argv. Unit and integration files: `agent37.test.ts` (config, acquire, reuse of the claimed instance, abort during create and bootstrap, lifecycle, reattach), `agent37-node.test.ts`, `agent37-git-sync.test.ts`, `agent37-git-index.test.ts`, `agent37-bundle-cache.test.ts`, `agent37-attached.test.ts` (Git state under a live lane), `agent37-remote-cli.test.ts`, `prune-unused-agent37.test.ts`, `prune-pools-agent37.test.ts`, and the router fixture `pool-router-fixture.ts:26`. End to end: `test/e2e/spec-026-remote.test.ts:288-291` runs the built plugin bundle against the mock API, a CONNECT proxy, a TLS WebSocket bridge and a loopback `sshd` (`spec-026-agent37-world.ts:32-38,194`), skipped without `openssl`, `ssh`, `ssh-keygen` or `/usr/sbin/sshd`.

**What `proxmox` needs** (`inferred` from that layout):

1. A mock PVE API over HTTPS with a private CA from `certificates()` (`spec-026-agent37-world.ts:41`), so the custom CA and the opt-in insecure path are both covered: `nextid`, clone returning a UPID, task status, `config`, `status/start|shutdown|stop`, `interfaces` or agent `network-get-interfaces`, `DELETE`.
2. Unit: config validation and `template()`; a concurrent `nextid` race (the mock rejects a clone to a VMID in use) and its retry; abort during clone, during start and during bootstrap (the guest is destroyed, as `agent37.test.ts:502-546`); reuse of a claimed guest; reattach with no daemon; `release("unused")` destroys.
3. Core, with the fake SSH: a wake that returns a new IP, asserting that the next `ssh` argv (`fakeSshAt().argv()`) names it, that `remote-machines.json` holds it, and that `squeal ps` attributes the host; a `lost()` that closes the master; a cold stop where the fake home keeps the tree and the next connect sends no full tree.
4. Settings and pools: defaults (`start`, `onSlowDisk`, `replaceOnSlowDisk`), a stack `local -> proxmox -> agent37` routing and spilling with both mocks, and a `registry-compat.test.ts` case for a `proxmox` record.
5. End to end: a loopback `sshd` behind the mock PVE API; an IP change can be simulated by answering `127.0.0.1` then `127.0.0.2` (Linux routes all of `127/8` to loopback; `inferred`). Move `fakeSshAt` and `startSshd` out of the agent37 files first.

**Key format.** `KEY_FORMAT_VERSION` is 21 (`src/core/keys/key-format.ts:22`). The remote key names a machine by Node version, platform and arch only (`R/remote-key.ts:19-36`); no key reads the provider, machine id or destination. A `proxmox` provider leaves the key format alone (`read in source code`).

**`test/version-sensitive.txt`.** The rule selects test files matching `process.version` (`test/version-sensitive.test.ts:36`). Agent37 fakes that echo it are listed (`version-sensitive.txt:148-154`: `daemon-lane-exit`, `daemon-lane-dormant`, `pool-router`). A Proxmox fake whose guest Node answers `process.version` must be listed the same way; one with a fixed version need not.

**Bundles.** Any change under `src/` changes the committed plugin bundles that CI diffs (`.github/workflows/ci.yml:121,166`), so they are rebuilt in the same commit. The remote copy of Squeal is keyed by the bundle checksum (`R/bundle.ts:56-65`), so each release copies Squeal again, as today.

## Recommendation for Squeal

1. Before `proxmox`, land a seam row: the four static traits (Q1), the shared SSH bootstrap module (Q2), `wake()` returning an optional new `SshTarget` with the registry write and master close (Q3), and `lost()` closing the master. Agent37's behaviour stays the same; the pinned tests above prove it.
2. `proxmox` declares `sharing: "always"`, `start: "on-demand"`, `onSlowDisk: "warn"`, `replaceOnSlowDisk: false`, and a `template()` over node, template VMID, guest type, clone mode, resources, SSH user and bootstrap mode.
3. Its `wake()` waits for a guest IP and an SSH answer before it resolves, and returns the target when the IP changed. Its `sleep` and `release` use the API only.
4. Templates must carry `curl`, `tar`, `xz` or `gzip`, `sha256sum` and `git`, since `remote.setup` runs after the bootstrap; or the bootstrap gains an install step, which is a design choice for the spec.
5. Prefer a non-root SSH user in templates, or document the 3 root-only test failures.

## Open questions for the human

1. Should the seam refactor (traits, shared bootstrap, `wake()` returning a target) be its own reviewed row before any Proxmox code, or land with the provider?
2. Should Agent37's template key also cover `vcpu`, `memoryGb`, `diskGb` and `bootstrap`? Changing it regroups existing records once.
3. Should the PATH marker become provider-neutral (`# squeal-node`), accepting the old one, or stay `squeal-agent37` on every provider?
4. A slow disk on a single Proxmox host: warn by default (recommended), or refuse and fall back locally with no replacement?

## Sources

- This repository at `dc50298b3e`: `src/core/runner-host/remote/` (all files named above), `src/cli/remote.ts`, `src/cli/remote-list.ts`, `src/cli/remote-tunnel.ts`, `src/cli/main.ts`, `src/core/ps/snapshot-shape.ts`, `src/core/ps/processes.ts`, `src/core/keys/key-format.ts`.
- Tests at the same commit: `test/runner-host/remote/` (providers, prune, pool-router, settings, lease, machines-store, registry-compat and the frozen `registry-0.1.670.ts`), `test/e2e/spec-026-remote.test.ts`, `test/e2e/spec-026-agent37-world.ts`, `test/e2e/spec-026-remote-fixture.ts`, `test/daemon/dormant-daemon-fixture.ts`, `test/version-sensitive.txt`, `test/version-sensitive.test.ts`, `.github/workflows/ci.yml`.
- `docs/specifications/026-tiered-and-cloud-execution/spec.md` D6, D7, D11, D14, D15, D16, D18, D19 and `status.md:43`.
- `ssh(1)` ControlMaster semantics are cited from memory and tagged `inferred`; no outside page was fetched.
