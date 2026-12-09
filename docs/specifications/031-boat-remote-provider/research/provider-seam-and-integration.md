# Research: provider seam and integration for a `boat` provider

Row 031-02, Wave 0. Researcher: Claude Opus 5.5, 2026-12-09.

Source read at commit `0d03c4e5b6` (2026-12-09, `docs(031): open Spec 031 ...`). Every `path:line` below is at that commit. This is a read-only audit: no product code changed, no boat.dev call made. Tags: **[src]** read in source code, **[exp]** verified by experiment, **[docs]** read in earlier research or notes (named), **[inf]** inferred.

## Questions answered

| # | Question | Answer in one line | Tag |
|---|---|---|---|
| 1 | Does a 5th provider need vendor branches in core? | No. One module under `providers/boat/` and one line in `providers/index.ts:13-20`. Core reads every trait through `providerOf`. Four existing tests use `"boat"` as their example of an unknown provider and will fail; one boundary regex and the user docs (4 plugin copies) need `boat` added. | [src] |
| 2a | Does the bootstrap write anything lasting under `~/.cache` or `/tmp`? | No. The default remote cache is `~/.squeal-remote`, chosen for boat.dev's `.cache` exclusion (`settings.ts:114-131`). Only transient files touch a temp dir. | [src] |
| 2b | Can `boat` reuse `providers/proxy.ts`? | Yes for an `https:` API behind `HTTPS_PROXY`/`proxy`/`proxyEnv`. No for an `http://127.0.0.1:<port>` credential injector: both existing placeholder rules treat an `http:` base as direct and demand a real key. A small credential rule is needed. | [src], [exp] |
| 2c | Does `wake()` retargeting cover boat's new-machine resume? | Yes. Any change of destination or any SSH arg is a move: the old ControlMaster is closed and the new target written to `remote-machines.json`. Host-key handling is per provider and must expect a new key on every new machine. | [src] |
| 3 | Lifecycle, slow disk, auto-stop, pools, `squeal exec` | All generic. A mid-run auto-stop ends that run `unknown` (never `fail`) and the lane wakes the sandbox again. Gaps: no per-provider default for `idleSleepMinutes`, and no Squeal-wide budget on starts. | [src], [inf] |
| 4 | Tests, `KEY_FORMAT_VERSION`, bundles | `KEY_FORMAT_VERSION` stays 21. `version-sensitive.txt` needs a line only for a test whose fake sandbox answers this Node version. Committed `plugins/*/dist` bundles must be rebuilt. | [src] |

## Q1. The seam after specs 029 and 030

**Registry.** `PROVIDERS` in `src/core/runner-host/remote/providers/index.ts:13-20` maps kind to provider. `PROVIDER_KINDS = Object.keys(PROVIDERS)` (`:28`) has one reader, the error text at `settings.ts:385`. A `boat` line joins both by itself. No JSON schema or TypeScript union lists the kinds. **[src]**

**Core reads traits, never names.** Every core decision goes through `providerOf`:

| Trait | Reader |
|---|---|
| `sharing` | `shareable` (`provider.ts:209-214`), used by `lease.ts:188,322,351`, `share-lease.ts:243`, `prune.ts:233` |
| `template()`, `templateFromState()` | `machineTemplate`, `templateFromState` (`provider.ts:217-227`) |
| `defaults.start` | `startOf` (`settings.ts:163`), `startOfStack` (`pools.ts:242-247`) |
| `defaults.onSlowDisk` | `diskCheckDefaults` (`settings.ts:487`) |
| `replaceOnSlowDisk` | `checkDisk` (`machine-share.ts:779`) |
| `acquire`, `reattach` | `machine-share.ts:252,651`, `prune.ts:286,320` |

A grep of `src/` for `"agent37"`, `"proxmox"` and `provider ===`/`!==` outside the two provider folders finds three branches, none of which blocks `boat` **[src]**:

- `settings.ts:386` and `:406`: `provider.kind !== "ssh"` keeps the top-level `target` key for `ssh` alone (spec 029 D1.7). `boat` names its sandbox in `providerConfig`, like `agent37`.
- `src/cli/remote-tunnel.ts:99`: `parse` accepts only `agent37`. `boat` needs it only if SSH must go through a `ProxyCommand` (Q2c).
- `src/core/ps/snapshot-shape.ts:288-300`: `machineOf` matches a runner host to a record by `destination` string alone. Generic, but see Q2c.

Spec 030 `exec-host.ts` and row 026-113 `createdByRun` (`src/core/daemon/runner-assembly/remote.ts:151-152`) name no provider. `summary.ts`, `dormant-line.ts`, `prune*.ts`, `cli/remote.ts`, `cli/pools.ts` and `cli/ps.ts` mention `agent37` only in comments. **[src]**

**What a `boat` provider must touch outside its own folder.**

| File:line | Why | Kind |
|---|---|---|
| `providers/index.ts:13-20` | The registry line | code |
| `test/runner-host/remote/providers-command.test.ts:96` | `expect(providerOf("boat")).toBeNull()` | fails; rename the unknown kind (e.g. `"nope"`) |
| `test/runner-host/remote/settings.test.ts:300,311-313` | `"/a": { provider: "boat" }` with `problems` of length 9 and `problems[0]` the unknown-provider text | fails; rename |
| `test/runner-host/remote/settings.test.ts:374-378` | `{ provider: "boat" }` expected left out with 2 problems | fails unless boat rejects an empty config; rename |
| `test/cli/remote-tunnel.test.ts:386` | `["boat", "abc123def0"]` must be a usage error | fails only if `remote-tunnel` learns `boat` |
| `test/runner-host/remote/provider-boundaries.test.ts:22` | `VENDOR = /\b(?:agent37\|proxmox)\b/i` | add `boat`, or core may name it unseen |
| `test/runner-host/remote/provider-boundaries.test.ts:27` | `SHARED` lists what a provider folder may import (`bootstrap`, `config`, `proxy`) | extend only for a new shared top-level module |
| `test/runner-host/remote/registry-compat.test.ts:167-223` | The proxmox block under the frozen 0.1.670 reader | copy for `boat` (spec 029 D1.8) |
| `test/runner-host/remote/provider-traits.test.ts:67-86,137-146` | Trait table (ssh, command, agent37; no proxmox row) and core-file regex | optional row; optional regex term |
| `README.md:14` | "remote lanes over SSH, Agent37, Proxmox VE, or host pools" | docs |
| `plugins/claude-code/skills/squeal/references/policy.md:101,103,143` | Provider list and `providerConfig` text | docs, byte-identical in `antigravity`, `codex-runtime`, `pi` (`test/harness/setup-skill.test.ts:310-313`) |
| same `policy.md:146,152,166`, `commands.md:333` | Lines grouping providers by trait (start default, lease give-back, proxy support, machine per worktree) | docs, if `boat` shares the trait |
| `settings.ts:159-161`, `pools.ts:238-239` | Comments listing defaults per provider; already omit `proxmox` | stale comments |

**Seam gaps** **[src]**:

1. The Proxmox host-key helpers `knownHostsPathOf` and `forgetHostKeys` (`providers/proxmox/machine.ts:121-131`) and the Agent37 HTTP pieces `apiKeyFor` and `openEndpoint` (`providers/agent37/net.ts:32-39,85`) are provider-private. The boundary rule (`provider-boundaries.test.ts:27`) forbids `boat` importing them. Reuse means moving them under `providers/bootstrap/` or a new shared module.
2. `RemoteMachine` has no activity or keep-alive call (`provider.ts:82-121`). A provider that must renew a wall-clock TTL while in use can only key on "awake between `acquire`/`wake` and `sleep`/`release`", which the share calls reliably. That suffices for a renew timer inside the provider. **[inf]**
3. `idleSleepMinutesOf` (`settings.ts:138-140`) gives 5 minutes to every machine that sleeps on idle. There is no `defaults.idleSleepMinutes` trait, so a provider cannot choose a longer default (Q3c).

## Q2. Bootstrap, proxy and SSH transport

### Q2a. Remote paths written **[src]**

| Path on the sandbox | Writer | Lasting? |
|---|---|---|
| `~/.local/node-v<V>/` | `NODE_SCRIPT`, `providers/bootstrap/node.ts:30-41` | yes |
| `~/.local/bin/{node,npm,npx,corepack}` links | `node.ts:46-51`; `corepack enable` into the same folder `:57` | yes |
| `~/.bashrc`, `~/.profile`: one `# squeal-node` PATH line prepended | `node.ts:52-56` | yes |
| `$(mktemp -d)` download folder | `node.ts:36`, removed at `:40` | no |
| `<cache>/squeal/<version>` Squeal bundle | `bundleDir`, `bundle.ts:102-104` | yes |
| `<cache>/squeal/.disk-check-<pid>-<ms>` | `DISK_SCRIPT`, `disk-check.ts:28-41,59-62`; removed in `finally` | no |
| `<cache>/squeal/trees/<key>` or `places.tree` | `treeDir`, `connect.ts:166-171` | yes |
| `<tree>/tmp`, `<tree>/tmp/coverage`, `<tree>/cache` | `connect.ts:306,331,341` | yes (inside the tree) |
| `<tree>/git.bundle`, `git.refs`, `git.tags` | `SYNC_SCRIPT`, `bootstrap/git-tree.ts:61-66`, removed by `trap` | no |
| package managers under the tree's state (`.../pm`) | `tree-install.ts:95` | yes |

`<cache>` defaults to `.squeal-remote`, relative to the SSH login directory (`LANE_DEFAULTS.cache`, `settings.ts:129`). Its comment (`:114-119`, row 021-25) says it moved off `.cache` because boat.dev drops `.cache` on save. Nothing Squeal keeps lives under `~/.cache` or `/tmp`. The ControlMaster socket under `/tmp` (`ssh.ts:179-183`) is on the local host.

Risks that remain **[inf]**: `placesProblem` (`providers/config.ts:31-37`) accepts any non-empty `cache`, so a user can point it at `.cache/...` and lose the tree at each new machine; a `boat` `validate` could refuse that. A user `.boatignore` that names `.squeal-remote` does the same. Caches Squeal does not choose (corepack's under `~/.cache/node/corepack` where Node 22 enables corepack, Yarn 1's `~/.cache/yarn`) are fetched again after a new-machine resume: time, not correctness. The 2026-12-08 survey ran the disk probe in `~/.cache/squeal`, not the default place (`~/projects/notes/topics/boat-dev.md:64`) **[docs]**.

### Q2b. `proxy.ts` and credentials

`resolveProxy` (`providers/proxy.ts:151-176`) picks a proxy for an `https:` target: `proxyEnv` (fails closed), `proxy` URL, `false`, else `HTTPS_PROXY` unless `NO_PROXY` matches. `connectThrough` (`:267-346`) opens a `CONNECT` tunnel. There is no forward-proxy path for an `http:` target. **[src]**

The two credential rules **[src]**:

- Agent37: `#call` sends an `http:` base direct, always (`agent37/api.ts:180-186`, "a loopback mock"). `apiKeyFor` (`agent37/net.ts:32-39`) sends `"placeholder"` only when proxied, else throws "no Agent37 API key". `httpUrl` (`agent37/config.ts:104-109`) accepts `http:` to any host.
- Proxmox: `credentialsFor` (`proxmox/api.ts:241-259`) fills placeholders only when `resolveProxy` returns a proxy. `apiUrl` must be `https:` (`proxmox/config.ts:166-173`).

So `apiBaseUrl: "http://127.0.0.1:14323"` (the local injector, `~/projects/notes/topics/boat-dev.md:18`) with no key variable set fails under both rules before any connection. **[src]**

Environment checked in this session's shell on 2026-12-09 (names and URL shape only, no values) **[exp]**: `BOAT_API_URL` is unset, although the notes say the shell integration sets it. `HTTPS_PROXY` is set to an `http:` proxy that carries a user name. So a daemon started from an agent harness may lack `BOAT_API_URL`, and a `squeal pools sleep` typed in an interactive shell may have it. `reattach` takes the CLI's env (`provider.ts:262-266`), so the two can reach different endpoints.

Verdict: reuse `proxy.ts` unchanged (`resolveProxy`, `connectThrough`, `trustedContext`, `safeReason`, `proxyKeysProblem`, `cleanProxyUrl`). Add one rule, in `boat` or shared: an `http:` base is allowed only on a loopback address, goes direct, and counts as credential-carrying (placeholder or no `Authorization` when the key variable is unset). An `https:` base keeps Agent37's rule as is. The open-socket-and-JSON-call code exists twice already (`agent37/net.ts:85`, `agent37/api.ts:170-215`; `proxmox/tls.ts:127`); a third copy or one shared `providers/http.ts` (then listed in `SHARED`) is a spec choice. **[inf]**

### Q2c. `wake()` retargeting, `lost()`, host keys

`reachOnce` (`machine-share.ts:647-691`) captures `was = sshOf(m)` before `wake` (`:668`). `moveTo` (`:485-497`) treats any difference in `destination` or in `args`, element by element (`sameTarget`, `share-lease.ts:284-290`), as a move: it closes the master on the old target, keeps the new one in `moved`, logs `woke at <new> (was <old>)`. `recordMoved` (`:454-459`) writes `destination` and `sshArgs` through `retargeting` (`share-lease.ts:274-281`). A new port (`-p`), key (`-i`), `UserKnownHostsFile` or `HostKeyAlias` is therefore recorded. The socket path keys on machine id and worktree root, not address (`ssh.ts:179-183`), so it stays put. The status write (`:685`) and the target write (`:686`) are two registry edits, not one as spec 029 D3.2 says; a crash between them leaves the old address until the next wake moves it again. **[src]**

`lost()` (`machine-share.ts:998-1005`) clears `awake` and the disk verdict and closes the master. A `wake` that throws `MachineGone` (`machine-gone.ts:9`) drops the machine and its record (`dropGone`, `:631-645`); the next reach acquires another. A sandbox deleted or past boat.dev's disk retention must throw it. **[src]**

`squeal ps` reads the destination from the local `ssh` command line (`src/core/ps/processes.ts:148`, `args.at(-2)`) and matches records by it alone (`snapshot-shape.ts:296`). If boat.dev SSH used one shared gateway host with a per-sandbox port, two sandboxes would share a destination; `ps` then prefers the daemon's own worktree, else the first record. A destination unique per sandbox avoids this. **[src]**

Host keys are each provider's args: Agent37 `StrictHostKeyChecking=no`, `UserKnownHostsFile=/dev/null` (`agent37/index.ts:118-124`); Proxmox `accept-new` with one `known_hosts` per guest, plus `ServerAliveInterval=15`, `ServerAliveCountMax=3` (`proxmox/machine.ts:134-155`). The 026 research found that a resume after 10 minutes is a new machine with a new IP and host key, and that `boat ssh` re-pins it per sandbox with a `HostKeyAlias` (`026.../research/boat-sandboxes.md:90`) **[docs]**. Proxmox's scheme as is would then fail with a changed host key whenever the alias or address repeats. A `boat` provider must write the key the API gives at each wake, or forget the file on each move, or use Agent37's `/dev/null`. It should keep Proxmox's `ServerAliveInterval`, so a stopped sandbox ends the channel within about 45 s. **[inf]**

`remote-tunnel`: the 026 probe captured `boat ssh` running plain `ssh -p <port> ... BatchMode=yes` with its own key and `known_hosts` (`026.../research/probes/boat-sandboxes/sshargs.sh`) **[docs]**. Direct SSH then needs nothing in `src/cli/remote-tunnel.ts`. A gateway needing a `ProxyCommand` would need a `boat` branch in `parse` (`:97-99`), a new module, and the test at `remote-tunnel.test.ts:386` changed. **[src]**

## Q3. Lifecycle, pooling, slow disk, `squeal exec`

**Q3a. Sharing and template.** `sharing: "always"` fits as for `agent37` and `proxmox` (`agent37/index.ts:339`, `proxmox/index.ts:22`): a cloud machine that sleeps on idle, one tree per repository (`connect.ts:178`). `template()` keys the sandbox's shape: Agent37 keys `template` else `region/type` (`agent37/index.ts:325-330`); Proxmox hashes a canonical shape that includes `apiUrl` (`proxmox/config.ts:406-424`). For `boat`, shape is size, the environment choice (`--no-env` or a named one, since it changes what is inside), any image or snapshot source, `sshUser`. Transport stays out: `apiBaseUrl`, any `apiBaseUrlEnv`, `apiKeyEnv`, `proxy`, `proxyEnv`, `sshKeyPath`, the TTL. `node` and `cache` arrive merged into `providerConfig` (`settings.ts:394-399`) and neither existing template keys them. A record claimed from another account answers 404, which `MachineGone` turns into a fresh acquire. **[src]**, **[inf]**

**Q3b. Slow disk.** `checkDisk` (`machine-share.ts:747-790`) runs once per incarnation (each acquire, and each wake after a sleep or loss). `warn` notes and goes on. `refuse` replaces the machine only when `provider.replaceOnSlowDisk && m.capabilities.sleepOnIdle` (`:779`) and the budget allows: `replace` (`:798-832`) closes the master, calls `release("worktree-removed")`, forgets the record and throws `FreshMachine`, so the next connect acquires. The budget (`disk-recheck.ts:13-16,42-60`) is 2 replacements per hour and none within 5 minutes of the last, per share, that is per daemon and lane; nothing bounds it across worktrees. Agent37 is `refuse` plus replace; Proxmox `warn` and no replace (`proxmox/index.ts:24-25`, D1.6: a clone lands on the same storage). The 2026-12-08 survey saw 0 of 51 slow starts but could not tell whether the 9700X hosts were fixed or only absent (`boat-dev.md:64-65`) **[docs]**. A fresh boat sandbox lands on another host class, so Agent37's model fits; each replacement costs one start. **[inf]**

**Q3c. Starts.** The 026 research read "Create, fork and resume each count as one start" (12/min, 60/h, 200/day on the $20 plan; `boat-sandboxes.md:88`) **[docs]**. Squeal starts a sandbox at each acquire, each wake after an idle sleep (5 minutes default, `settings.ts:138-140`), each wake after a loss, and each slow-disk replacement. Failing reconnects per lane back off 30 s to 600 s (`lane.ts:340`). There is no start count across daemons. Twelve worktrees each resuming 5 times an hour reach the 60/h limit. **[inf]**

**Q3d. Mid-run stop (auto-stop TTL).** boat.dev "stop" is no pause (`boat-sandboxes.md:90`) **[docs]**: processes die, so no test sees a frozen clock. The path at the source **[src]**: the host ends, `cutShort` (`lane.ts:1244-1259`) calls `down(cause, false)` (`:550-565`), which calls `options.lost` (`daemon-lane.ts:770`) then `share.lost()`. The run's report is `lostReport` (`lane.ts:1264-1265`): every check `unknown`, never `completed` (row 026-23); under `whenLost: "local"` the files run here. After the backoff, `reachOnce` calls `wake`; a new machine moves the target (Q2c), a provider that syncs `.git` in `wake` as Proxmox does (`proxmox/machine.ts:367-374`) brings it current, the new incarnation measures the disk, and `ensureBundle` finds the bundle kept under `~/.squeal-remote` (`bundle.ts:136-150`). No false failure follows from the stop itself. The cost is one lost tier, one reconnect and one start each time the TTL fires on a busy machine. A `squeal exec` running then fails with ssh's error; its tree stays `dirty` and the next attach sweeps it (`exec-host.ts:11-25`). `execBusy` blocks Squeal's idle sleep, not boat.dev's TTL. **[src]**, **[inf]**

**Q3e. Stacks.** `pools.ts` and `pool-router.ts` name no provider. A stack of several pools starts `on-demand` (`pools.ts:242-247`); a stack with `local` requires `environmentMode: "match-local"` (`:228-235`). A shareable `boat` pool gives its lease back at the idle sleep, as `policy.md:152` says for `agent37` and `proxmox`. `local -> proxmox -> boat` and `local -> boat -> agent37` need no code beyond the provider. **[src]**

## Q4. Tests, key format, bundles

| Test | Model to copy | Reusable helpers |
|---|---|---|
| `providers/boat-config.test.ts`: `validate`, `template`, loopback-only `http:` | `proxmox-config.test.ts` | none |
| `providers/boat-api.test.ts` against a local mock: create, inspect, stop, resume, delete, 404, 429, abort-during-create deletes | `proxmox-api.test.ts`, `agent37-api.test.ts` | a new `boat-api-mock.ts` |
| `providers/boat-proxy.test.ts`: `https:` via `CONNECT` with placeholder; loopback `http:` direct; no secret in errors | `proxmox-proxy.test.ts`, `agent37-proxy.test.ts` | `mockProxy`, `refusal` (`proxy-servers.ts:42,112`) |
| `providers/boat-machine.test.ts`: wake to a new target, host-key file per move, `MachineGone`, release stop vs delete, TTL renew if any | `proxmox-machine.test.ts`, `machine-share-wake-ip.test.ts` | `fakeSshAt` (`fake-ssh.ts:15`) |
| `providers/boat-remote-cli.test.ts`: `pools list/sleep/prune` with no daemon | `proxmox-remote-cli.test.ts` | as above |
| `registry-compat.test.ts` block; `provider-traits.test.ts` row | `:167-223`; `:67-86` | `registry-0.1.670.ts` |
| `test/e2e/spec-031-boat.test.ts`: built bundle, mock API, loopback `sshd`, wake from `127.0.0.1` to `127.0.0.2` with a new host key | `spec-029-proxmox.test.ts`, gated by `describe.skipIf` (`:53-55`) | `startSshd`, `remoteSshdMissing` (`test/e2e/remote-sshd.ts:23,87`), `slice2World` (`spec-026-slice2-fixture.ts:57`) |
| stacked e2e `local -> proxmox -> boat` | `spec-029-proxmox.test.ts:237-310` | `slice2World`, `poolOf`, `configure` |

E2E files never run in Squeal's background (`squeal.config.json:3`, `exclude: ["test/e2e/**"]`); CI runs them. **[src]**

- **`KEY_FORMAT_VERSION`** stays `21` (`src/core/keys/key-format.ts:22`). Its alarm bundles `test/keys/validity/entries/` (`global`, `node-test`, `pytest`, `recorder`, `vitest`), whose imports reach no file under `providers/`. **[src]**
- **`test/version-sensitive.txt`** lists test paths, no source. A `boat` test needs a line only if its fake sandbox answers `process.version` or it names node:test, as `daemon-lane-exit` and `pool-router` do (`:148-155`); `test/version-sensitive.test.ts` enforces it. **[src]**
- **Bundles.** Committed `plugins/*/dist` must be rebuilt (`test/harness/plugin.test.ts:157-161`; CI `git diff --exit-code -- plugins/*/dist`). Zero new runtime dependencies keep `plugin.test.ts:185-215` green. There is no byte budget. **[src]**

## Recommendation for Squeal

1. Register `boat` as one folder `providers/boat/` and one registry line; no core change is required.
2. Traits: `sharing: "always"`, `defaults.start: "on-demand"`, `defaults.onSlowDisk: "refuse"`, `replaceOnSlowDisk: true` (Agent37's row). Template: size, environment, image or snapshot source, `sshUser`.
3. Transport: reuse `proxy.ts`. Add a loopback-only `http:` rule that sends a placeholder; prefer an explicit `apiBaseUrl` (or a variable name read at each call) over relying on `BOAT_API_URL` in the daemon's env.
4. SSH: direct `ssh` with a per-sandbox destination, `ServerAliveInterval`, and host keys written or forgotten on every move. Move `knownHostsPathOf`/`forgetHostKeys` to `providers/bootstrap/` rather than copying them.
5. Lifecycle: set boat.dev's auto-stop off or long, or renew it while awake, so Squeal's idle sleep decides; consider a `defaults.idleSleepMinutes` trait so `boat` can default above 5 minutes.
6. Before the first candidate: rename the four `"boat"`-as-unknown test fixtures, add `boat` to `VENDOR`, copy the registry-compat block, update `README.md:14` and the four `policy.md` copies, rebuild bundles.

## Open questions

1. Does the boat.dev API return a per-sandbox SSH destination, port, key and host key? It decides host-key handling, `ps` attribution and whether `remote-tunnel` is touched. Owner: sibling topic `boat-api-and-live`.
2. Can auto-stop be disabled, or extended on a running sandbox? It decides between "TTL off" and a renew timer. Owner: `boat-api-and-live`.
3. Default `idleSleepMinutes` for `boat` (5 now) against the 60/h start limit, and whether a per-provider default trait is worth adding. Owner: human, with the coordinator's spec.
4. `onSlowDisk` default: `refuse` plus replace costs one start per replacement; `warn` trusts the 0-of-51 survey. Owner: human.

## Sources

- Repository at `0d03c4e5b6`: `src/core/runner-host/remote/` (`provider.ts`, `providers/{index,config,proxy}.ts`, `providers/bootstrap/{node,git-tree,bundle-cache,index}.ts`, `providers/agent37/{api,net,config,index}.ts`, `providers/proxmox/{api,config,machine,index,tls}.ts`, `machine-share.ts`, `disk-check.ts`, `disk-recheck.ts`, `ssh.ts`, `share-lease.ts`, `settings.ts`, `pools.ts`, `lane.ts`, `connect.ts`, `bundle.ts`, `tree-install.ts`, `exec-host.ts`, `machine-gone.ts`), `src/core/ps/{snapshot-shape,processes}.ts`, `src/cli/remote-tunnel.ts`, `src/core/keys/key-format.ts`, `test/runner-host/remote/**`, `test/e2e/{spec-029-proxmox.test.ts,spec-029-proxmox-fixture.ts,remote-sshd.ts,spec-026-slice2-fixture.ts}`, `test/version-sensitive.txt`, `test/harness/{plugin,setup-skill}.test.ts`, `README.md`, `plugins/claude-code/skills/squeal/references/{policy,commands}.md`, `squeal.config.json`.
- Specs: `docs/specifications/029-proxmox-remote-provider/spec.md` D1 to D3, D9, D10; `docs/specifications/026-tiered-and-cloud-execution/research/boat-sandboxes.md` Q6 (2026-11-23) and `probes/boat-sandboxes/sshargs.sh`.
- Notes: `~/projects/notes/topics/boat-dev.md` lines 18 and 62-65 (2026-12-08 survey).
- Experiment: this session's shell env on 2026-12-09, names and URL shape only.
