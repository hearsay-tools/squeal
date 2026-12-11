# Tiered local checks and remote execution providers

Stage: approved (the human, 2026-11-24: "Approve and build", D2 "2 min default", D5 "Option A: Fix output + add --narrow", build order "Track 1 + Track 2 scaffold"). Written 2026-11-24 from `research/tiered-pre-pr.md` (026-01), `research/boat-sandboxes.md` (026-02), `research/daemonless-hooks.md` (026-03) and `research/agent37-sandboxes.md` (026-04), after the human asked to spec both Track 1 (local slim/tiered checks) and Track 2 (provider-agnostic remote execution targeting Agent37 EU `vm`, with a clean seam for future providers and custom LAN wake/start logic).

## Problem

Large repositories (Squeal, cezar) with 10+ concurrent worktrees hit two connected cost limits:

1. **Local cost stays high even when heavy tests leave `edit`.** Today's `checks` key already lets a project put complexity and oxlint at `edit` and test groups at `manual` or `stop`, but seven daemon paths still start and reopen the Vitest keying host (0.5 to 1.1 GB RSS per worktree) at start and on every edit, including `README.md` edits (`tiered-pre-pr.md` Q1). Without a runner host, an idle daemon still holds 274 to 343 MB RSS per worktree plus 138 MB per clone and 2.2% of one core (`daemonless-hooks.md` Q3), and Squeal's oxlint provider spawns three processes per pass (500 ms p50 vs 70 to 80 ms for one raw oxlint process; `daemonless-hooks.md` Q2). On the pre-PR side, a closure-complete run re-keys 38 to 90% of Squeal and 74% of cezar even with CI imports, saving zero CPU vs live daemons; only a narrow pre-PR run (0.05 to 1.3% of the suite) is cheap, and no command selects it from a base ref (`tiered-pre-pr.md` Q2, Q3). Meanwhile `squeal code --base` skips `manual` groups by default and hides broken tests behind `incomplete` (`tiered-pre-pr.md` Q3).
2. **Remote execution in Spec 021 Part 3 cannot take over a worktree's test load.** Today's remote lane sends only Vitest `background` tiers to one static, always-on SSH host, keeps planning (`affected`, `closure`, `environment`, `testFiles`) on a local Vitest host (0.3 to 2.4 GB RSS), strips coverage, refuses cross-platform remotes (blocking macOS laptops from Linux VMs and Linux CI exports), and has no lifecycle seam for provisioning, starting, waking, sleeping or deleting machines (`boat-sandboxes.md` Q1, Q7; `agent37-sandboxes.md` Q1, Q5).

The two tracks are non-exclusive: Track 1 makes local daemons cheap and pre-PR runs narrow; Track 2 offloads all test execution and planning to per-worktree remote machines (cloud VMs or LAN hosts) behind one provider seam while keeping hooks, the shared SQLite store (Decision 0002), and cheap local checks local.

## Goals

### Track 1: tiered local checks

1. When a runner has no test group at `edit` or `pause`, its runner host does not start on daemon start, edits, touches, observed updates, CI imports or idle re-walks; it starts only on an explicit test request and closes again when idle (D1).
2. A daemon for a repository with no test group at `edit` or `pause` can exit cleanly between edit bursts (`daemon.unusedExitMinutes`) for 0 idle RAM, after fixing why `unusedExitMinutes` failed to fire in the probe, and no-daemon reads report honestly when working-tree files changed since the last pass (D2).
3. Squeal's oxlint provider runs one process on the common edit path instead of three, cutting pass time from ~500 ms to ~80 to 120 ms (D3).
4. `squeal run <group> --base <ref> [--wait]` runs only the narrow set of tests (or linted files) selected by changes since the merge base, reuses current/imported results, and states honestly what remains for full-group or CI runs (D4).
5. `squeal code --base` does not hide broken tests in `manual` groups behind `incomplete` under a tiered policy, and supports `--narrow` for fast local pre-PR checks (D5).

### Track 2: provider-agnostic remote execution and Agent37

6. One typed `RemoteMachineProvider` seam separates machine provisioning, startup, wake, sleep, teardown and SSH transport from the runner-host protocol and lane. Adding a new cloud or LAN provider requires implementing one provider module with zero changes to core sync, proof, scheduling or lanes (D6).
7. Three built-in providers ship against that seam: existing static `ssh` (backward compatible), `command` (user-defined scripts/commands for LAN Wake-on-LAN, local VMs, or bespoke provisioning without building extra cloud providers now), and `agent37` targeting EU `vm` (4 vCPU / 8 GB) with proxy-aware WebSocket SSH tunneling and sleep/wake lifecycle (D7).
8. Hybrid 2A execution sends all configured test tiers (`edit`, `background`, `slow`, `group`), all runners (`vitest`, `node-test`, `pytest`) and runner planning (`affected`, `closure`, `testFiles`, `environment`) to the remote machine, so zero local runner hosts start while the remote is active (D8).
9. Coverage maps payloads to relative `CoverageRecord`s on the remote runner host and streams compact records back to the local `code.sqlite` store (D9).
10. Cross-platform remote execution (for example, macOS laptop to Linux VM) works opt-in via a remote environment key space in the local store, matching Linux CI exports without polluting local native keys (D10).
11. Connect-time disk flush probing catches degraded-disk machines (such as boat.dev's 9700X class) before storing false timeout failures (D11), and CLI commands inspect, sleep and prune tracked machines (D12).

## Non-goals

- Running complexity or lint inline inside `PostToolBatch` hooks (`daemonless-hooks.md` Q2, Q5: 250 to 900 ms p50, over the 200 ms warn limit; cold typed ESLint 6.8 to 7.3 s, over the 2 s timeout).
- Running the full daemon inside a cloud sandbox (2B) as Squeal's architecture (`boat-sandboxes.md` Q1: loses Decision 0002 cross-worktree store reuse and still requires a local process for <80 ms hooks).
- Mutagen or `boat push` for file sync (`boat-sandboxes.md` Q5; 021 `remote-execution.md` Q3, Q6: Mutagen leaks `.env`, returns 0 on stale/missing files, 10 s Linux polling, SSPL; `boat push` is non-incremental at 13 s for 1 file).
- Narrowing test closures or changing `KEY_FORMAT_VERSION` for type-only imports (closed in 022-11, 022 phase 2 and 015-15).
- Agent37 US `default` (gVisor) as a default or recommended type (`agent37-sandboxes.md` Q4: 3 to 4x slower, 5 false timing failures in 50 files, US-only).
- Building native drivers for other cloud vendors (boat.dev, GCE, Fly, Modal) in this spec. The `RemoteMachineProvider` seam (D6) and `command` provider (D7.2) let them plug in later.
- Google Colab (ToS and ephemeral sessions).

## Design

### Part 1: Track 1 (tiered local checks)

#### D1. Moment-aware runner keying

Policy stays on `checks` (019 D1); no new top-level mode key is added.

1. **Active-on-edit predicate.** A runner (`vitest`, `node-test`, `pytest`) is *eager* for a worktree when at least one resolved test group belonging to that runner has moment `edit` or `pause`. Otherwise (all its groups are `manual`, `stop`, or `commit`) that runner is *deferred*.
2. **Deferred paths.** While a runner is deferred, the daemon does not start or reopen that runner's host on any of the seven background paths identified in `tiered-pre-pr.md` Q1:
   - daemon start baseline (`bootstrap.ts`: `readEnvironments`, `listTestFilesOf`, missing closures);
   - content revisions (`refinement.ts`: `fetchRunnerPart` calls to `invalidate`, `environment`, `affected`, `closure`);
   - touched files (`queueTouched`);
   - observed-path updates (`queueObserved`);
   - CI imports naming files (`imports-waiting.ts`: store imports still apply by committed blob without waking a runner host);
   - idle per-version import re-walk (`import-rewalk.ts`).
3. **Stored-graph re-keying.** While a runner is deferred, content revisions still update the revision ledger, complexity counts, lint passes, and static re-keying from stored closures and stored import edges (021-30) without opening a runner host. Tests whose closure is unknown stay `unknown` (not current), never `pass`.
4. **On-demand wake.** A deferred runner starts its host lazily on the first explicit request that requires it: `squeal run <group>`, `squeal run --all`, `squeal run --slow`, Stop's required-group request (019 D4), a `commit` group trigger on `HEAD` move (019 D5), or a named `status --wait <path>` that needs runner resolution. When it opens, it catches up any pending invalidations since daemon start (or does a fresh baseline listing).
5. **Idle close.** Once explicit work finishes, `runner.hostIdleMinutes` (021 D20) closes the runner host again and returns its memory (0.5 to 1.1 GB on Squeal/cezar).

#### D2. Short-lived daemon for edit-free test policies

From `daemonless-hooks.md` Q5, built on today's daemon lifecycle (`src/core/daemon/lifecycle.ts`) rather than a second helper process:

1. **Fix `daemon.unusedExitMinutes`.** First diagnose and fix why a `norunner` daemon with `daemon.unusedExitMinutes: 0.5` and one registered consumer stayed alive for 20 minutes in `probes/daemonless-hooks/restart.sh`. Add a real-process test proving that a daemon with an idle registered consumer exits within `unusedExitMinutes`, calls `markRest`, and restarts silently on the next hook.
2. **Short default for edit-free policies.** When a repository's resolved `checks` have no test group at `edit` or `pause` and `daemon.unusedExitMinutes` is not explicitly set in `squeal.config.json` or user config, default `daemon.unusedExitMinutes` to `2` minutes (instead of `30`). An explicit `daemon.unusedExitMinutes` in project or user config always wins (so users who want a warm ESLint worker or continuous watcher can set `30` or higher).
3. **Zero idle memory between bursts.** Between edit bursts, the worktree holds 0 MB daemon RAM and 0% idle CPU. The next hook restarts the daemon (~200 ms to first `status --wait`, ~1.0 to 1.2 s start-scan CPU; `daemonless-hooks.md` Q5) and delivers updated complexity and lint results on the next hook boundary.
4. **Honest no-daemon staleness (vision principle 2).** When `squeal status`, `squeal code`, or `squeal lint` answers with no daemon running, check cheaply whether `HEAD` moved or tracked/untracked files modified since the last recorded revision (for example `git status --porcelain=v2` or `HEAD` + mtime comparison). When edits occurred while no daemon ran, print a one-line notice naming the last recorded revision and that results may predate working-tree edits until the next hook or `squeal start` runs.
5. **Proof check.** The row's verification compares burst-restart CPU against the slim daemon's 2.2% idle core over repeated edit bursts (as `restart.sh` intended) and records the numbers in the row's notes.

#### D3. Single-process oxlint pass

`daemonless-hooks.md` Q2 measured Squeal's oxlint provider at 500 to 510 ms p50 (three spawns: `--print-config` 250 ms, `--debug files` 80 to 90 ms, lint 90 to 100 ms) vs 70 to 80 ms for one raw `oxlint --format json --threads 1` process.

1. **Blob-keyed config cache.** Cache the resolved `--print-config` output keyed by `(oxlint_version, config_closure_blob_hashes)` in `lint.sqlite` (and in-process memory). On a cache hit, including across short-lived daemon restarts (D2), skip spawning `oxlint --print-config` (saves ~250 ms).
2. **Conditional `--debug files`.** Run `oxlint --format json` directly on the target paths without a prior `--debug files` spawn. Only when oxlint's output accounts for fewer files than requested (indicating ignore rules or unsupported extensions) run `--debug files` to classify ignored paths accurately (saves ~80 to 90 ms on the common edit path).
3. **Correctness invariant.** Lint keys, ignore classification, and transition semantics (spec 017) do not change; any config blob change invalidates the cached `--print-config` entry immediately.

#### D4. Narrow pre-PR run from a base ref

Extends 019 D6's `squeal run <group> <path>...` with `--base <ref>`:

1. **Command.** `squeal run <group> --base <ref> [--wait [ms]] [--json]`. Passing both `--base <ref>` and positional `<path>...` is a usage error (exit 2). An unknown `<ref>` or invalid merge base is a usage error (exit 2) naming the git error.
2. **Changed paths.** Collects paths changed between `git merge-base <ref> HEAD` and the current working tree (committed branch diff plus staged, unstaged, and non-ignored untracked files, matching 020 D2).
3. **Selection.**
   - For a **test group**: passes the changed paths into 019 D6's narrow selection rule (changed test files in the group, namesakes of changed sources, or direct importers plus up to `runner.tierSize` shortest other direct importers). Files already current at their keys (including from CI imports) do not rerun; their results count.
   - For a **lint group**: runs the group's linters on the changed paths that match the group's rules.
4. **Honest reporting (vision principle 2).** The command's text and `--json` output report:
   - the merge base SHA and count of changed paths;
   - the selected narrow files and their verdicts (passed, failed, not-finished, from store/CI vs run);
   - the count of other files in `<group>` reached by closure that this narrow run left out, explicitly stating they were not run here and wait for `squeal run <group>` or CI;
   - changed paths that selected no test file in `<group>`.
   A narrow run never marks the whole group current and never says "all tests passed".
5. **Skill and status.** `squeal checks` and the squeal skill name `squeal run <group> --base <ref> --wait` as the pre-PR command when a repository has `manual` test groups.

#### D5. `squeal code --base` under tiered policies

Fixes the gap from `tiered-pre-pr.md` Q3 where a repository with all test groups at `manual` gets `incomplete` on broken tests:

1. **Headline honesty for left-out groups and stored failures.** When `squeal code --base` leaves out a `manual` test group (020 D14.1):
   - If zero test groups are in scope (every test group is `manual` and neither `gate.groups` nor `--group` included one), say so on the headline verdict line (`Code gate: incomplete (0 test groups in scope; manual groups left out: <names>; add --group <name>, use --narrow, or set gate.groups)`).
   - If the local store already holds a current `fail` at the head key for a left-out loading test file, surface that stored failure in the report (`failedTests` / headline warning) instead of hiding it solely behind `incomplete (left-out)`.
2. **`--narrow` selection flag.** Add `squeal code --base <ref> --narrow` (combinable with `--group <name>`): selects only D4's narrow test set instead of the full closure (cutting local pre-PR runs from 38 to 90% of the suite to ~0.05 to 1.3%). Functions whose full loader set includes non-selected tests keep accurate `loaders.leftOut` / `incomplete` semantics so a narrow gate never claims full-closure coverage (vision principle 2).
3. **Default scope (decided 2026-11-24, the human: Option A).** Keep 020 D14.1's default (leave `manual` groups out unless `gate.groups` or `--group` names them) so `squeal code --base` never accidentally triggers a 10 to 15 minute full-closure run locally, while making the 0-groups gap and any stored failures unmistakable and adding `--narrow`.

---

### Part 2: Track 2 (provider-agnostic remote execution and Agent37)

#### D6. The `RemoteMachineProvider` seam

All remote test execution (runner-host stdio protocol, tree delta sync, blob proof, environment comparison, remote planning, remote coverage mapping, admission, `whenLost` fallback, status notes) talks **only** to the machine seam below and never branches on a vendor name.

1. **Extended `SshTarget` (`src/core/runner-host/remote/ssh.ts`).**
   ```ts
   export interface SshTarget {
     readonly destination: string;
     /** Extra ssh flags placed before `destination` (e.g. ProxyCommand, IdentityFile, port, known_hosts). */
     readonly args?: readonly string[];
     readonly ssh?: string;
     readonly env?: NodeJS.ProcessEnv;
   }
   ```
   `sshArgs()` always prepends `["-T", "-o", "BatchMode=yes"]`, then `target.args ?? []`, then `destination` and `command`. Existing callers passing only `{ destination }` behave identically.
2. **Core provider contract (`src/core/runner-host/remote/provider.ts`).**
   ```ts
   export interface MachineCapabilities {
     /** True when the remote tree holds `.git` (lets D19 `needsRepository` tests run remotely). */
     readonly hasGitRepository: boolean;
     /** True when closing idle SSH connections lets the provider stop compute billing or sleep the host. */
     readonly sleepOnIdle: boolean;
     /** True when the host key may rotate across relocations/restarts (provider supplies its own SSH args). */
     readonly ephemeralHostKey: boolean;
   }

   export interface MachineRequest {
     readonly repositoryKey: string;
     readonly worktreeId: WorktreeId;
     readonly worktreeRoot: AbsolutePath;
     readonly commonDir: AbsolutePath;
     readonly remoteUrls: readonly string[];
     /** Local Node version string (e.g. `v26.13.0`), used by providers that provision Node. */
     readonly nodeVersion: string;
     readonly log: (line: string) => void;
   }

   export type ReleaseReason = "idle" | "daemon-exit" | "worktree-removed";

   export interface RemoteMachine {
     /** Stable display id for status and logs, e.g. `build-box`, `agent37:eu:vm:c0myhlo00m`, `cmd:lan-1`. */
     readonly id: string;
     readonly provider: string;
     readonly ssh: SshTarget;
     readonly places: RemotePlaces;
     readonly capabilities: MachineCapabilities;
     /** Ensures the machine is awake and SSH-reachable before opening a runner-host channel. */
     wake(signal?: AbortSignal): Promise<void>;
     /** Notifies the provider after the daemon closes idle SSH channels so compute may sleep. */
     sleep(): Promise<void>;
     /** Lifecycle release: `idle` sleeps, `daemon-exit` sleeps/detaches, `worktree-removed` destroys. */
     release(reason: ReleaseReason): Promise<void>;
     /** Optional: whether remote `.git` matches the local worktree's Git state (HEAD, branch/detached, tags). */
     gitCurrent?(): boolean;
     /** Optional: refreshes remote `.git` and `.git/index` only (never working-tree files) to local Git state. */
     syncGit?(ssh: SshTarget | null, signal?: AbortSignal): Promise<boolean>;
   }

   export interface RemoteMachineProvider {
     readonly kind: string;
     /** Validates provider-specific config under 001 D11 loader rules; returns problem text or `null`. */
     validate(config: Record<string, unknown>): string | null;
     /** Acquires or reuses a machine for one worktree and brings it to an SSH-ready state. */
     acquire(request: MachineRequest, config: Record<string, unknown>): Promise<RemoteMachine>;
     /** Reattaches a tracked machine record without a running daemon (for `squeal remote sleep|prune`). */
     reattach(record: TrackedMachineRecord, config: Record<string, unknown>, env?: NodeJS.ProcessEnv): RemoteMachine;
   }
   ```
3. **Provider registry (`src/core/runner-host/remote/providers/index.ts`).** Maps `provider` kind strings (`"ssh"`, `"command"`, `"agent37"`) to `RemoteMachineProvider` instances. Adding any future provider (boat.dev, GCE, Fly, LAN daemon, etc.) adds one folder under `src/core/runner-host/remote/providers/<kind>/` and one registry line; zero changes to `lane.ts`, `connect.ts`, `tree*.ts`, or the scheduler.
4. **User configuration (`~/.config/squeal/remote.json`).** Backward compatible with 021 D9:
   - An existing entry `{ "target": "build-box" }` (no `provider` key) resolves to `provider: "ssh"`, `lanes: ["background"]`, `runners: ["vitest"]`, `planning: "local"`, `coverage: "off"`, `environmentMode: "match-local"`.
   - New optional keys on a repository entry:
     - `provider`: `"ssh"` (default) | `"command"` | `"agent37"`.
     - `providerConfig`: provider-specific object (for `"ssh"`, `target` may stay top-level as today).
     - `runners`: `"all"` | array of `"vitest" | "node-test" | "pytest"` (keeps singular `runner` as alias).
     - `lanes`: `"all"` | array of `"background" | "edit" | "slow" | "group"`.
     - `planning`: `"local" | "remote"` (defaults to `"remote"` when `lanes` is `"all"` or includes `"edit"`, else `"local"`).
     - `coverage`: `"off" | "remote"` (defaults to `"remote"` when `lanes` is `"all"` or includes `"edit"`, else `"off"`).
     - `environmentMode`: `"match-local" | "remote-key"` (default `"match-local"`).
     - `idleSleepMinutes`: number >= 0 (default `10` when `capabilities.sleepOnIdle` is true, `0` otherwise; `5` since Slice 1, D15.5). Slice 1 adds `start` (D14.1), `keep` and `keepHours` (D15.7).
     - `diskCheck`: `{ enabled?: boolean; maxWriteMs?: number; onSlowDisk?: "warn" | "refuse" }` (default `{ enabled: true, maxWriteMs: 10, onSlowDisk: "warn" }`).
   - Repository opt-out (`squeal.config.json` `remote.allowed: false`) continues to forbid all providers.

#### D7. Built-in providers: `ssh`, `command`, and `agent37`

##### D7.1 `ssh` provider (static always-on host)

Wraps today's `target` string with `capabilities: { hasGitRepository: false, sleepOnIdle: false, ephemeralHostKey: false }` and no-op `wake`, `sleep`, and `release`. Preserves 100% of Spec 021 Part 3 behavior.

##### D7.2 `command` provider (custom provisioning, startup and wake seam for LAN and bespoke setups)

Lets users plug in any LAN machine (Wake-on-LAN, local Proxmox/Docker/KVM VM, Tailscale box, SSH jump host) or external CLI (including custom boat.dev scripts) without waiting for a built-in provider.

1. **Config (`providerConfig`).** Every hook is an argument list (`string[]`), never a shell string (matching 020 D15):
   - `acquire: string[]` (required): provisions or selects the machine and prints one JSON line to stdout:
     ```json
     {
       "v": 1,
       "id": "lan-ryzen",
       "destination": "dev@192.168.1.50",
       "sshArgs": ["-p", "2222"],
       "node": "node",
       "cache": ".squeal-remote",
       "hasGitRepository": false,
       "sleepOnIdle": true,
       "ephemeralHostKey": false,
       "state": { "mac": "aa:bb:cc:dd:ee:ff" }
     }
     ```
   - `wake?: string[]`: called before reconnecting after idle sleep (for example sending a Wake-on-LAN packet and waiting for TCP port 22).
   - `sleep?: string[]`: called after Squeal closes idle SSH connections.
   - `release?: string[]`: called on daemon exit or worktree removal.
   - `timeoutMs?: number`: per-hook deadline (default `120000` for `acquire`/`wake`, `30000` for `sleep`/`release`).
2. **Environment passed to hooks.** `SQUEAL_WORKTREE_ID`, `SQUEAL_WORKTREE_ROOT`, `SQUEAL_REPO_KEY`, `SQUEAL_NODE_VERSION`, and (for `wake`/`sleep`/`release`) `SQUEAL_MACHINE_ID`, `SQUEAL_RELEASE_REASON`, and `SQUEAL_MACHINE_STATE` (JSON string of `state`). Non-zero exit or invalid JSON fails `acquire`/`wake` with stderr context (triggering `whenLost` fallback).
3. **Security boundary.** `command` configuration lives only in user-owned `~/.config/squeal/remote.json`, never in repository files; `squeal.config.json` `remote.allowed: false` still blocks it.

##### D7.3 `agent37` provider (EU `vm` default)

Built from the measurements in `agent37-sandboxes.md` (0.61 s 1-file / 1.50 s 10-file edit-to-verdict, 0.22 to 0.87 ms `dsync`, 0.68 to 1.65 s memory-preserving wake, `$0` compute while sleeping, `$0.09/GB-month` disk while kept):

1. **Config (`providerConfig`).**
   - `region`: `"eu"` (default) | `"us"` | `"ap-south"`.
   - `type`: `"vm"` (default) | `"performance"` | `"default"`. Validation rejects `region: "eu"` and `region: "ap-south"` with `type: "default"` (`400 invalid_request` on Agent37) and logs a warning if `type: "default"` (gVisor) is explicitly configured in `us`.
   - `vcpu`: default `4`; `memoryGb`: default `8`; `diskGb`: default `10` (sent under `resources: { cpu, memory, disk }`).
   - `autoSleepMinutes`: default `10` (range `5..1440`, sent as `auto_sleep: true` and `idle_timeout_seconds: autoSleepMinutes * 60`, matching Agent37's `300..86400` s bound).
   - `apiKeyEnv`: default `"AGENT37_API_KEY"` (name of env var holding the key; control-plane HTTP calls send `Authorization: Bearer <key>`, while the WebSocket SSH tunnel sends `X-Agent37-Key`; Squeal never stores the key in `remote.json`, logs, error messages, or command-line arguments).
   - `sshKeyPath`: path to the private SSH key registered in the Agent37 workspace (defaults to standard user SSH agent/keys; SSH connects as `node@<instance-id>.agent37.app`).
   - `bootstrap`: `"git-bundle"` (default) | `"tree-sync"`.
   - `apiBaseUrl`: default `"https://api.agent37.com"` (overridable for testing against local mocks).
   - Proxy support: all API calls and the WebSocket tunnel honor `HTTPS_PROXY` / `NO_PROXY`. Amended 2026-12-02 (the human, task 77eaa876; row 026-100), the same keys and rules as `proxmox` (029 D5.6), built on the shared transport `providers/proxy.ts` (HTTP `CONNECT` over an `http:` or `https:` proxy, Basic `Proxy-Authorization` only from a URL read from the environment, a timeout and `AbortSignal` on the handshake, errors that name the proxy as `host:port` only and never carry its credential, reason phrase, headers or body; trust = roots + `NODE_EXTRA_CA_CERTS` + `SSL_CERT_FILE`):
     - `proxy`: unset or `null` (default): `HTTPS_PROXY` / `https_proxy`, unless `NO_PROXY` / `no_proxy` names the host. `false`: always direct, whatever the environment says. `"http://host:port"` or `"https://host:port"`: this proxy, `NO_PROXY` ignored; a URL with a user name or password is rejected at load, as `apiBaseUrl` is, so no secret enters `remote.json`.
     - `proxyEnv`: the name of an environment variable (`ENV_NAME`) whose value is the proxy URL, which may carry a credential; mutually exclusive with `proxy`. Unset or empty at call time is an error naming the variable, never a fall-back to direct or `HTTPS_PROXY`. `NO_PROXY` ignored.
     - A proxied connection with `env[apiKeyEnv]` unset or empty sends a placeholder key (an injecting proxy replaces it); a direct one fails naming `apiKeyEnv`.
     - Neither key enters the template key: a proxy changes how the API is reached, not the machine.
2. **Built-in proxy-aware tunnel (`squeal remote-tunnel agent37 <instance-id>`).**
   - Vendor `agent37 tunnel` ignores `HTTPS_PROXY` (`agent37-sandboxes.md` Q3). Squeal ships a ~90-line dependency-free WebSocket tunnel subcommand (proven in `probes/agent37-sandboxes/tunnel.mjs`: HTTP `CONNECT` when `HTTPS_PROXY` is set, TLS, WebSocket upgrade to `<instance-id>-22022.agent37.app` with `X-Agent37-Key` read from `apiKeyEnv`, binary frame bridge to stdio).
   - Amended 2026-12-02 (row 026-100): the tunnel takes the provider's proxy choice as `--proxy <url>` (a credential-free URL from `proxy`), `--proxy-env <NAME>` (the variable named by `proxyEnv`, read by the tunnel, so a credential never enters `argv`) or `--no-proxy` (`proxy: false`); with none, `HTTPS_PROXY` / `NO_PROXY` as before. `reattach` (`squeal remote list`, `sleep`, `prune`) reads the same keys from `providerConfig` and `env`.
   - `RemoteMachine.ssh.args` sets `-o ProxyCommand=<squeal> remote-tunnel agent37 <id>` plus `-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null` (Agent37 regenerates host keys on host relocation; transport authentication is carried by TLS + `X-Agent37-Key` + SSH key). No `agent37` CLI installation is required.
3. **Provisioning and local git-bundle bootstrap (`acquire`).**
   - (Slice 1, D15 and D16, replace this lookup for shareable machines: a machine is leased per worktree and reused within one repository and template.) Tracks `(provider, worktreeId) -> { instanceId, region, type, createdAt, lastUsedAt, worktreeRoot }` in `$XDG_STATE_HOME/squeal/remote-machines.json` (fallback `~/.local/state/squeal/remote-machines.json`).
   - Reuses an existing instance for `worktreeId` if `GET /v1/instances/<id>` reports it exists (waking if `sleeping` or `stopped` via `POST /v1/instances/<id>/start`).
   - Otherwise calls `POST /v1/instances` (1.2 s), installs matching Node if absent (~2 s), and when `bootstrap: "git-bundle"` creates a local `git bundle` of `HEAD` + tags, streams it over SSH, and populates `.git` and `.git/index` only (`git read-tree --reset HEAD`, never `git reset --hard`) so `tree-host` owns 100% of working-tree files (~31 s total on EU `vm`, faster than Agent37's 55 s `POST /fork` and requiring **zero** git credentials on the cloud VM). On reuse and across attached commits, `syncGit` compares local Git state (HEAD, branch/detached, tags, and a hash of the staged index: `git ls-files -s -z` plus `git diff --cached --name-status -z`, so an intent-to-add entry differs from a staged empty file) and refreshes `.git` only when stale; a bundle goes only when HEAD, branch or tags moved. When only the index differs, one more SSH call resets the remote index to HEAD and applies the local staged entries (merge stages and intent-to-add included) with their blobs, never writing working-tree files (row 026-39, #303; about 34 ms of local Git per check on a 20,435-entry index, 63 ms at 100,000). Sets `capabilities.hasGitRepository = true`.
4. **Sleep and wake lifecycle (compute billing control).**
   - Agent37 charges compute (`$0.0301/h` for 4/8 `vm`) only while awake; sleeping instances cost `$0` compute and do not count against the awake-memory quota (`agent37-sandboxes.md` Q5). Disk costs `$0.09/GB-month` (`$0.90/month` for 10 GB) until deleted.
   - Because SSH keepalives prevent auto-sleep (`agent37-sandboxes.md` Q1), the remote lane never sends SSH keepalives past `idleSleepMinutes`. After `idleSleepMinutes` with no active run or edit, the lane closes its SSH channels and calls `machine.sleep()`, which sends `POST /v1/instances/<id>/sleep` (4.5 to 6.4 s) so compute billing stops immediately.
   - On the next edit or explicit request, `machine.wake()` sends `POST /v1/instances/<id>/start` and polls until `running` to restore the memory checkpoint (~0.7 to 1.7 s), refreshes `.git` if local Git state moved, and reconnects the runner-host channel. If Agent37 rebuilt the instance instead of restoring memory, the lane detects the closed/missing host, re-runs `startRemoteHost`, syncs the delta, and continues transparently.
   - On `release("worktree-removed")`: calls `DELETE /v1/instances/<id>` and removes the state entry so disk billing stops too. On `release("daemon-exit")`: calls `sleep()` and keeps the sleeping instance for fast wake on the next session. Row 026-43 (2026-11-28): a kept instance that no daemon uses for `deleteUnusedHours` (a `remote.json` lane field, default 24, `0` never) is released `unused`, which deletes it like `worktree-removed`; D12.5 says when. Each kept 20 GB instance costs about $1.80 a month; 22 kept ones cost about $40.

#### D8. Hybrid 2A: all tiers, all runners, and remote planning

Extends `src/core/runner-host/remote/{lane,daemon-lane,connect,settings}.ts` (solving `boat-sandboxes.md` Q7 items 1, 2, 3):

1. **All configured lanes.** `goesRemote()` checks the configured `lanes` set (`background`, `edit`, `slow`, `group`, or `all`) instead of hardcoding `background`-only. Slow and explicit group lanes open their own remote runner-host process on the same `RemoteMachine` (reusing one SSH ControlMaster per machine while awake, closed on idle sleep so auto-sleep works).
2. **All runners.** `withDaemonRemoteLane` wraps every runner listed in `runners` (`vitest`, `node-test`, `pytest`, or `all`). Runner-host start options translate local `tempDir` and `cacheDir` paths to remote-owned directories under `<remote tree>/tmp` and `<remote cache>`.
3. **Remote planning (`planning: "remote"`).**
   - `testFiles()`, `environment()`, `affected()`, `closure()`, and `enumerate()` route to the remote runner host while the machine is ready.
   - On connect, the remote host warms its first `affected` (6 to 8 s on EU `vm`) before reporting ready.
   - **Result:** zero local Vitest, node:test, or pytest runner hosts start while the remote is active. The local daemon stays at ~274 to 343 MB RSS (or exits between bursts under D2).
   - When the remote is `down` (unreachable or refused): `whenLost: "local"` lazily starts the local runner host as fallback; `whenLost: "not-run"` leaves test files `unknown` without starting a local runner host.
   - A connect that starts a new remote runner host (a new machine, a host that slept, a reconnect) makes the scheduler list again on it: each invalidate that reaches the new host answers `relist` (011 C14) until the host has answered a listing, so a failed invalidate loses nothing. It does not report its projects recreated, which would re-read the environment and every closure on each reconnect (row 011-493 W1, coordinator decision 2026-12-06). The listing comes with the next invalidate after the connect, from an edit or a named request, not at the connect itself (amended 2026-12-06, the human, row 011-493, gh-161: a fresh host's listing was never read, and a file one listing had missed stayed out). Each remote invalidate and each remote listing writes one daemon log line: the paths and kinds sent, and the files listed per project.
   - **A runner host here that only ran (row 026-109; the human, 2026-12-06).** A runner host here started for a run here (`remote.alwaysLocal`, `requires.commands`, `needsRepository`, D8.5's git-ignored inputs) and not planning hears each edit's paths while it is up, but an edit does not hold it up and does not start it: 021 D20.2's idle close counts only runs and planning calls here, and after the close the next run here starts a new host, whose first invalidation reports drift as 021 D20.3 says (a config file changed while it was closed included). While planning falls back here (`whenLost: "local"`), edits count as before. Seen on 0.1.759: three daemons kept such a host 13 to 22 minutes past an 8 minute limit, 150 to 330 MiB each.
4. **Repository-reading tests (021 D19).** When `machine.capabilities.hasGitRepository` is `true` and remote `.git` metadata is verified current with the local worktree (`gitCurrent()`/`syncGit()` when provided), `remote.needsRepository` files run on the remote machine instead of forcing a local runner host (verified 27/27 pass in `boat-sandboxes.md` Q2 and `agent37-sandboxes.md` Q1). If metadata refresh cannot run or fails, `needsRepository` files stay local. D19's guard still catches any unexpected "not a git repository" error and reruns locally without storing a false failure.
5. **Git-ignored local inputs run here (row 026-107, [#308](https://github.com/hearsay-tools/squeal/issues/308); the human, 2026-12-05, card "B. Run them here").** A test file whose proof (declared closure or observed inputs, D8.3 and row 026-24) names a git-ignored path that exists on this machine and is not synced (021 D10) runs here, on the local bytes, under either `whenLost`. Its sibling files keep running on the remote. It is placement, like `remote.alwaysLocal` (021 D11.3), not loss fallback: `whenLost: "not-run"` still means no fallback when the remote is lost or refuses. The local run takes the local budget and its results are keyed on the local inputs, so a later change to the ignored file makes them stale like any other input. `remote.ignoredInputs` (`"here"`, default, or `"refuse"`) turns this off: `"refuse"` keeps row 026-24's refusal, and the status names the offending path and the ways out (delete the output, list the test files in `remote.alwaysLocal`, set `remote.ignoredInputs` to `"here"`, or `whenLost: "local"`). Unchanged: inputs that exist only on the remote (026-38) and trees that stay different after one resend (026-40) are still refused, also when the same file reads a git-ignored input too (at the retry limit the stayed tree wins; review 0.1.760 B2); git-ignored config and setup files of the environment comparison (`lane-compare.ts`) are still refused. A cancelled tier (`signal` or `stop`) starts no such run and no loss fallback; its files stay uncompleted (review 0.1.760 B1). Known limit: under `environmentMode: "remote-key"` (D25.1) a file run here, like every file run here in that mode (`alwaysLocal`, `whenLost: "local"`), is stored under this machine's key while its row is keyed to the remote (review 0.1.620 B1), so it is never shown current; a stack with a `local` pool (`match-local`) shows it current.

#### D9. Remote coverage mapping

Closes `boat-sandboxes.md` Q7 item 4 and Spec 021 D12's deferred coverage row:

1. **Map on the host.** When `coverage: "remote"` and the repository policy has `coverage.enabled: true`, `remoteHostOver` stops stripping `coverage` from `adapterOptions` and `policy()`. Instead, the remote `runner-host` process maps each completed test file's raw V8 coverage payload into Squeal's compact `CoverageRecord` (remapping remote absolute paths under `<tree>/root` to repository-relative paths, ~25 KiB per file vs 1.0 to 1.5 MB raw V8 payloads) and returns the records on the `run` reply.
2. **Local storage.** The local daemon validates the run's blob proof (021 D11.1) and stores the returned `CoverageRecord`s in `code.sqlite` through the normal store-process relay, feeding CRAP and `squeal code --base` identically to local runs.
3. **Opt-out.** Setting `coverage: "off"` in `remote.json` preserves Spec 021 D12's behavior (coverage stripped, environment comparison ignores `coverage`).

#### D10. Cross-platform remote environment key space

Closes `boat-sandboxes.md` Q7 item 5 and `tiered-pre-pr.md` Q3's macOS gap:

1. **`environmentMode: "match-local"`.** The default until 2026-11-30; since Part 5 (D25) the default only of a stack with a `local` pool. Preserves 021 D11.2 unchanged: `compareEnvironment` against the local descriptor must return `equal`. Best when local and remote share `(platform, arch)` (Linux host to Linux VM).
2. **`environmentMode: "remote-key"`.** Opt-in until 2026-11-30; since Part 5 (D25) the default of a legacy entry and of a stack with no `local` pool. For cross-platform setups (macOS laptop to Linux VM), and for any remote whose Node patch or platform differs from this machine's:
   - Environment validation verifies that the remote's resolved config files match local blobs and that the remote's `node` major/minor/patch matches any pinned version policy, without rejecting `darwin != linux` or `arm64 != x64`.
   - The daemon keys test results and coverage records under the **remote machine's own environment descriptor** (for example `linux/x64/Node v26.13.0`), using the store's existing `(test_file, key)` schema where `key` embeds `environment_hash`.
   - Local native results (darwin) and remote results (linux) coexist in the same store under distinct keys and never masquerade as each other (vision principle 2).
   - Because Linux CI exports (`refs/squeal/<sha>`, spec 018) share the `linux/x64` environment descriptor, a macOS developer using a Linux remote lane with `remote-key` automatically reuses Linux CI exports.
3. **Visibility.** `squeal status` explicitly names the remote execution environment whenever `remote-key` is active (for example `remote agent37:eu:vm (linux/x64, Node v26.13.0); results keyed to remote environment`).

#### D11. Connect-time disk health check

Prevents the slow-disk lottery observed in `boat-sandboxes.md` Q3 (where 3 of 4 boat.dev starts hit 17 to 123 ms 4 KiB `dsync` writes and stored false timeouts):

1. **Probe.** Once per machine incarnation at connect (after Node check, before accepting runs), run 20 writes of 4 KiB with `fsync`/`dsync` inside the remote cache directory (~10 ms total on healthy disks; ~0.4 to 2.5 s on degraded disks).
2. **Threshold and action.** If median per-write sync exceeds `diskCheck.maxWriteMs` (default `10` ms):
   - Record the measurement in daemon log and `squeal status` (`degraded disk: 34 ms/sync, limit 10 ms`).
   - `onSlowDisk: "warn"` (default for `ssh`/`command`): warn in status and continue.
   - `onSlowDisk: "refuse"` (default for managed cloud providers, or user-chosen): refuse the machine (firing `whenLost` fallback, or letting a managed provider retry once on a fresh instance before falling back).

#### D12. CLI and observability

1. **`squeal status`:** names provider kind, machine id, state (`awake`, `sleeping`, `connecting`, `degraded-disk`, `refused`, `unreachable`), active runners and lanes, planning mode (`remote`/`local`), environment mode (`match-local`/`remote-key`), and last proof time.
2. **`squeal ps`:** lists remote runner hosts under their daemon with provider, machine id, and state (`awake`/`sleeping`).
3. **`squeal remote list`:** prints tracked machines from `$XDG_STATE_HOME/squeal/remote-machines.json` (machine id, provider, worktree path, whether worktree still exists on disk, last-used time, status, and for a `detached` machine how long it has had no daemon, row 026-43). Supports `--json`.
4. **`squeal remote sleep [<worktree>]`:** closes idle remote SSH channels and asks the provider to sleep the machine immediately.
5. **`squeal remote prune [--dry-run]`:** calls `release("worktree-removed")` for every tracked machine whose worktree path no longer exists on disk, stopping disk charges for orphaned cloud VMs. Since row 026-37 (#301, 2026-11-27) the same prune also runs in the background at every daemon start, and a daemon whose own worktree is gone at its exit releases its machine `worktree-removed`. A worktree is gone only when `lstat` fails with `ENOENT` or `ENOTDIR`; any other error keeps the machine. Each record stores a `scope` (host name plus mount namespace); the automatic prune acts only on records of its own scope or with none, rechecks the record's id, scope and path just before each release, and forgets only that exact record. The daemon's exit aborts the prune and its provider calls, including connection setup, and never waits for it; the background prune never waits on the registry lock on the daemon thread. `squeal remote list` names the count of machines of removed worktrees. The manual `prune` still acts on every record and prints a foreign record's scope. Since row 026-43 (2026-11-28) both prunes also release `unused` and forget a machine whose worktree is still there but which no daemon has used for `deleteUnusedHours`: a `detached` record whose `detachedAt` (written at the daemon's exit; an older record without it: `lastUsedAt`) is that old, or a record of the prune's own scope marked `awake` or `sleeping` whose worktree has no live daemon and whose `lastUsedAt` is that old (a daemon that crashed). The manual prune judges a foreign record by its `detached` status only. The record is read again just before the release and kept if its status, timestamps or id moved or a daemon is live. A daemon that starts later acquires a new machine. The prune and a daemon exclude each other under the registry lock: the prune first moves the record to `deleting` only while it is unchanged and no daemon is confirmed live (a store that cannot be read counts as a daemon that may be live, and keeps the machine); a daemon marks its record `awake` before it acquires or wakes. A daemon that meets `deleting` releases that machine `unused` and acquires another; the next prune finishes a `deleting` record a prune left.
6. **`squeal remote-tunnel agent37 <instance-id>`:** internal proxy-aware WebSocket tunnel invoked by SSH `ProxyCommand` (reads API key from env, never from CLI args).

#### D13. The project owns its remote machine's setup

The human, 2026-11-27, after `hearsay-tools/squeal#289`: a project's browser tests ran on the remote VM, whose image had no Chrome. Fix the image, not the routing, and let the project, not Squeal and not the user's config, own what its tests need there. Approved as written (design `tasks/026-35-36-design.md`).

1. **`remote.setup`** (row 026-35) in `squeal.config.json`: a repository-relative path to an executable script; default none. Squeal runs it on the remote, in the worktree's remote tree, as the remote login user, after the tree arrives and before the dependency install, bounded to 15 minutes, its output in the daemon log. A mark on the machine, under the remote cache and per machine (system tools are machine-wide), holds the SHA-256 of the script's content. At each connect an equal mark means ready; a different or absent mark runs the script again. A failing script refuses that remote with its exit code and last output lines in `squeal status`; its runs go as `whenLost` says, and the next try waits for a changed script or the backoff. The script is never part of a result key: system tools are in no key on either side, and keying it would re-key every remote result on each edit and end reuse between remote, worktrees and CI. It works for every provider. There is no project `remote.template`; the agent37 `template` stays in the user's config as the prebuilt fast path.
2. **Per-file `requires.commands`** (row 026-36): the array form keeps its meaning (every test needs these; a missing one on the remote refuses it, spec 021 D19.1). The object form maps a test-file glob, or `"*"` for all, to commands: `{ "packages/web/e2e/*.e2e.ts": ["google-chrome"], "*": ["git"] }`. A per-file command missing on the remote keeps only the matching files here, and `squeal status` names it: `agent37 lacks google-chrome for packages/web/e2e/*.e2e.ts; these files run here; add it to remote.setup`. An entry may be `{ "command": "google-chrome", "version": "--version" }`: Squeal runs it with that argument on both machines at connect, and a different first output line keeps the matching files here, named. A plain name does no version check. A command missing here is named in status as today and the tests still run. No remote result is stored for a file whose command is missing or differs there.

### Part 3: Slice 1 (demand-driven remote start and shared managed machines)

Approved 2026-11-28 by the human (session `1f47b4e0`: "OK, define Slice 1 and start a new coordinator on Opus 5.5 (Claude runner) to implement it"), after an Opus 5.5 verification pass (`1d8aa248`, constraints B1 to B6). Written by coordinator 89a1b584 from two code surveys of `main` at `73f9d62cb`.

**Problem.** An orchestrator such as Squawk starts a new worktree and runs `squeal start` for every session, including read-only, review, triage and docs sessions. Today an `agent37` lane connects at once (`daemon-lane.ts` `eager`, `lane.ts` `connect()`) and the start baseline under `planning: "remote"` asks the remote for environments and test files (`bootstrap.ts` `baseline()`), so each session creates or wakes a VM and pays compute and disk before any code changes. Machines are keyed one per `(provider, worktreeId)` (`machines-store.ts` `same()`, `agent37/index.ts` `trackedState`): a finished worktree leaves a sleeping machine paying disk for `deleteUnusedHours`, and the next worktree of the same repository creates a new machine (31 to 45 s or more).

**Out of scope for Slice 1.** Stacked pools (`local` -> `ssh` -> `agent37`, pool-level `lanes`/`planning`, `whenFull`) are Slice 2 (Part 4). No detached `squeal remote-reaper` process. No `maxHot`, no `sleepAfterMinutes`; `idleSleepMinutes` and `runner.hostIdleMinutes` keep their meaning. The `squeal code --base` gate keeps keying in its own CLI process as today: it never reaches the remote lane.

#### D14. Dormant remote start

1. **`start` on a `remote.json` lane:** `"on-demand"` or `"eager"`. Default `"on-demand"` for `agent37`, `"eager"` for `ssh` and `command` (a `command` machine's `sleepOnIdle` is known only after its `acquire` hook runs; the user sets `start` explicitly there). An unknown value is a lane problem under the 001 D11 loader rules.
2. **A separate predicate.** The remote is *dormant* while its lane is `on-demand`, the lane covers every runner the resolved policy uses, and this daemon has not woken it yet. Once woken, the daemon never goes dormant again in its life; an idle sleep (D15.5) is not dormancy. When the lane leaves a runner the policy uses to local hosts, start is eager as today and `squeal status` names the runner that kept it eager. Dormancy is its own predicate (`remoteDormant`), not `keyingDeferred`: the D2 two-minute exit (`policy.ts` `daemonExits`) and the listing wait end (`cli/wait/listing.ts` `listingSettled`) stay on `keyingDeferred` alone, so a dormant daemon of a policy with tests at `edit` keeps its configured `unusedExitMinutes`. The scheduler defers runner work when either holds (`keyingDeferred(policy) || remoteDormant()`), reusing D1's owed-work queue, `deferredStart` and wake points. The lane's `eager` is false while dormant, and `RunnerGate.deferred` sees dormancy.
3. **Start while dormant.** No `connect()`, no provider `acquire` or `wake`, no remote `environment()`, `testFiles()`, `closure()` or `affected()`, and no local runner host. Amended 2026-11-30 (Part 5, the human): unless the entry turns it off, a clean dormant start then lists its tests on this machine with a short-lived local host that answers `environment()` and `testFiles()` only (D27, D28); the remote stays dormant. Complexity, lint and the revision ledger run as today. The start goes through `deferredStart`; it is a wake (item 5) at once when work is owed at start: a test-relevant path (item 4) dirty against `HEAD` (`git status`, since a new worktree's scan seeds every path), a handed-over `test_file_keys.pending` row, or a queued retry or held failure.
4. **Test-relevant path (wake hint).** Decided without a runner host. A path is test-relevant when it is: a listed test file or a path in this worktree's closure index (`keys.index.reverse`); a path in any closure the clone's store holds (`store.testFiles`, all branches; used only to decide a wake, never shown as a listing or used for a key or result); a declared `inputs` path; an install file (`package.json`, an installed lockfile, `touchesInstall`); a runner config file; and, while this worktree has no closure index, any path with a code extension (`CODE_EXTENSIONS`) or matching a `nodeTest`/`pytest` include glob. Anything else stays dormant: `docs/foo.md` or `README.md` outside every stored closure wakes nothing. The rule errs toward waking. Amended 2026-11-30 (row 026-62; the human, session `1f47b4e0`): the code-extension and include-glob test also holds for a path the revision added (no earlier content; at start, an untracked or added path) once this worktree has a closure index, since a new test or source file is in no closure yet; and a setup or environment file the keys read (`keys.isEnvironmentInput`) is test-relevant.
5. **Wake triggers.** A revision with a test-relevant path; `squeal run` (any form), `squeal retry`, `requestFullSuite`, group runs, `promote` and `focus`; `squeal status --wait <path>` on a test-relevant path; a `commit` group trigger on `HEAD` move (019 D5); Stop's required-group request when something is owed. **Not wakes:** `squeal status`, `squeal status <path>` and `status --at` snapshots (a `SyncRequest` gains `read: "snapshot" | "wait"`, and only `"wait"` may wake; this also holds under D1, whose item 4 already names only a waiting `status --wait`), `squeal code` and `code --base`, and Stop with nothing owed, which answers from stored results and names what is unknown. A CI import (spec 018 D14) is not a wake either (amended 2026-11-30, row 026-61; the human, session `1f47b4e0`): its results are adopted at the next pass, and only a retry request that is queued in the store wakes. Before the repair the import's retry request woke a dormant remote about 200 ms after each import. The same import no longer opens a runner under D1. A manual `squeal import` is a command and still wakes: it reaches the daemon as `squeal retry` does. A wake runs D1's catch-up: a full baseline with the owed paths as edits. Amended 2026-11-30 (row 023-94, issue #329; the human, task f9850cc2): a commit daemon's start is a wake (023 D7.2), and so is the `commit-wake` request that `squeal proof`, `status --at --run` and `status --at --wait` send to a commit daemon whose listing never completed. A commit worktree is a clean checkout with no watcher, so no other trigger reaches it; under D1 the same start opens runners that a policy with no test group at `edit` or `pause` deferred. Cost: each proof or `status --at --run` at a new HEAD wakes or leases a machine for the commit worktree, as before 0.1.670. A plain `status --at` read stays no wake.
6. **Honest status (B1).** A dormant worktree with no listing of its own shows `tests not listed: remote dormant (starts on first code edit or squeal run)` in place of "still starting". It never borrows another worktree's list: `test_files` is a never-pruned union of every branch, and another worktree's `test_file_keys` are at its own commit (001 D6, `stored-closures.ts`, `import-graph.ts` row 015-128). A dormant worktree with its own stored listing shows its usual counts, its unkeyed files `unknown`, and the line `remote dormant`. Since Part 5 that also holds once files are listed and keyed (D29.3): before row 026-68 the header dropped the dormant state at the first key row. `--json` carries `remoteState: "dormant"` (row 026-44: `remote` stays a string, so JSON readers keep working).
7. **The first wake waits for the remote.** Under `planning: "remote"` the first wake's planning calls wait for the acquire and wake (bounded by the existing connect deadline) instead of starting a local runner host while the lane is `connecting`. Only a failed or refused acquire or wake goes to `whenLost`: `"local"` starts the local host, `"not-run"` leaves files `unknown`.

#### D15. Leased machines shared by worktrees of one repository

1. **Shareable machines.** A machine whose provider is `agent37`, or `command` with `capabilities.sleepOnIdle` true, is *shareable*. `ssh` machines and `command` machines without `sleepOnIdle` stay one per worktree as today.
2. **Record fields.** `MachineRecord` in `remote-machines.json` (the same file, under `registry-lock.ts` and `machine-claim.ts`; no second registry) gains `template` (agent37: `providerConfig.template`, else `"<region>/<type>"`; command: SHA-256 of the `acquire` argument list), `lastWorktreeId`, and `lease: { worktreeId, worktreeRoot, scope, leaseSeenAt } | null`. `repositoryKey` is already required. A shareable record is identified by `(provider, id)`, no longer by `worktreeId`. An older record reads as `lastWorktreeId = worktreeId`, `template` from its `state`, and `lease` = `{ its worktree, its scope, leaseSeenAt: lastUsedAt }` when `awake` or `sleeping`, else `null`.
3. **Claim.** Before any provider call, one edit under the registry lock picks and leases a machine: first a record leased to this worktree; then an unleased record (lease `null` or expired, item 4; not `deleting`) with the same `(provider, repositoryKey, template)`, `lastWorktreeId` equal to this worktree first, then the newest `max(detachedAt, lastUsedAt)`; the edit writes `lease`, `lastWorktreeId` and `status: "awake"`. A machine of another repository or template is never claimed. No candidate: the provider creates a machine and its record is written with the lease. The claimed record goes to the provider in `MachineRequest.claimed`; a provider never looks up a machine by `worktreeId` again. A claim that meets a `deleting` record skips it (026-43 rules stand).
4. **Heartbeat.** A daemon holding a lease rewrites `leaseSeenAt` every 60 s (an unref'd timer, `changeMachinesSoon`, never blocking the daemon thread). A lease is expired when `leaseSeenAt` is older than 10 minutes, in any scope; in the claimant's own scope it is also expired when `recordedDaemonLiveness` of its worktree is `absent` (an extra fast path; `unknown` keeps the lease). In the holder's own scope a daemon confirmed live keeps its lease however old its heartbeat (row 026-45). A fresh foreign-scope lease is never taken. Before a daemon uses its machine after any pause (a reach after idle sleep, a suspended host), it re-claims; if its lease was taken or the machine is `deleting`, it claims another or creates one.
5. **Idle sleep releases the lease.** `idleSleepMinutes` defaults to `5` for a `sleepOnIdle` machine (was 10; Agent37's `auto_sleep` minimum). When the lane is idle (`busy()` null: no run, planning call, Git refresh or connect in flight) and the machine sleeps, one edit writes `status: "sleeping"`, `lease: null`, `detachedAt: now`, then the keep cap (item 7) runs. The next reach of the same daemon claims again (item 3): the same machine when still free, a free one of the same repository, or a new one. No result is lost: results are in the local store and `environment_hash` does not name the machine.
6. **Daemon exit.** After in-flight tiers commit and the lanes close (`releaseOnce`), one edit writes `status: "detached"`, `lease: null`, `detachedAt: now`, and in the same edit claims `deleting` every record the keep cap evicts. The exit then releases the evicted machines `unused`, bounded to 20 s in total; a release it did not finish stays `deleting`, and the next prune (any daemon start, or `squeal remote prune`) finishes it. The exit never waits on the registry lock past `changeMachinesSoon`'s bound.
7. **Keep cap.** Two lane fields: `keep` (integer >= 0; default `1` for `agent37`) is the most unleased machines kept per `(provider, repositoryKey, template)`; `keepHours` (number >= 0; default `8`; `0` never deletes by age) is how long an unleased machine is kept. `deleteUnusedHours` (026-43) stays accepted as an alias of `keepHours`; when both are set, `keepHours` wins and the lane reports a problem line. Eviction order: records whose `lastWorktreeId` worktree is gone, then the oldest `detachedAt`. `keep: 0` deletes every unleased machine at once. Evictions use 026-43's compare-and-swap claim (`deleting` only while unchanged and unleased).
8. **Prune.** The start prune and `squeal remote prune` enforce, for shareable machines: expired leases (they become unleased), the keep cap, `keepHours`, and unfinished `deleting` records. A shareable machine whose last worktree is gone is no longer deleted for that alone: its tree is per repository (D16.1); it is first in the eviction order. Non-shareable records keep 026-37 and 026-43 as they are.

#### D16. Handing a machine to another worktree

1. **One tree per repository on a shareable machine.** The remote tree is `<cache>/squeal/trees/repo-<sha256(repositoryKey) first 16>`, so `.git`, `node_modules`, the install mark and the `remote.setup` mark stay warm across worktrees. One function decides the tree directory for both `connect.ts` and the agent37 bootstrap. `ssh` and non-shareable `command` machines keep the per-worktree `hostname + worktreeRoot` directory. On first attach in the new layout, other `trees/*` directories on a shareable machine are removed (an older machine held one worktree's tree).
2. **Names.** A new agent37 instance is named `squeal-<repo hash 8>-<random 6>`, not by `worktreeId`.
3. **Reuse.** agent37 reuses `MachineRequest.claimed`'s instance (GET, then start when sleeping or stopped); a template mismatch can no longer occur there (D15.3 filters it). `command` reuses through `reattach(claimed)` plus `wake`, with `SQUEAL_WORKTREE_ID` and `SQUEAL_WORKTREE_ROOT` naming the claimant.
4. **Switch cleanup.** The tree directory records its owner (`owner.json`: `worktreeId`). When a worktree attaches a tree whose owner differs, the first `tree` request carries `clean: true`: the host deletes every path under `root/` that the incoming entry list does not name, except `.git/` and any path with a `node_modules` segment; empties `tmp/` and `runs/`; resets the synced-file ledger to the entries; drops `installed.json` when it deleted anything, so the install runs again (a frozen-lockfile install over a warm `node_modules`); then writes the new owner. Leftover `.vite`, `coverage/`, `.pytest_cache` or a file a test of worktree A created therefore cannot reach worktree B's `testFiles()` or trigger 026-38's remote-only refusal.
5. **Unchanged.** `syncGit` (026-39), the install lockfile check and per-file blob proof (026-38) run on every attach and run.

#### D17. Observability for Slice 1

1. **`squeal status`:** `remote agent37 dormant: starts on first code edit or squeal run`; when leased, the machine id as today; after an idle release, `remote machine released after 5 min idle; the next run claims one`.
2. **`squeal remote list`:** per machine its lease holder (worktree path, scope, heartbeat age) or `unleased`, `lastWorktreeId`'s path, `template`, and for unleased machines `kept 1 of keep 1` per group and the time left under `keepHours`; `deleting` records as such. `--json` carries `lease`, `lastWorktreeId`, `template`, `keep`, `keepHours`.

### Part 4: Slice 2 (stacked execution pools)

Approved 2026-11-29 by the human (session `1f47b4e0`), after an Opus 5.5 certification pass (`c67b5ab8`) of the design against `main` at `e583fd0829` (0.1.670): certified with eight fixes, B1 to B8, all folded in below. The human settled two product choices the same day. Decision 1: a daemon bound to a `local` or `ssh` pool keeps its lease until the daemon exits. Decision 2: every pool of one stack has the same `environmentMode`. Written by coordinator 2e847bcf.

**Problem.** Slice 1 gives a repository one lane: every worktree that wakes goes to the same provider. A host with free cores and LAN machines still pays for one cloud VM per coding worktree, and nothing caps how many worktrees run their tests on this machine at once.

**Goal.** Named pools shared by every repository on the host (`pools`), and per repository an ordered `stack` of them, for example `["local", "lan-1", "lan-2", "agent37-squeal"]`. A worktree with test work owed takes the first pool with a free lease, so the free tiers fill before a cloud VM starts. Caps are hard. The router that picks the pool names no provider. A 0.1.670 daemon and a Slice 2 daemon share one registry file without losing a record.

**Out of scope for Slice 2.** Letting a `local` or `ssh` lease go while its daemon lives, or moving a bound daemon to another pool (Decision 1). A per-pool `whenFull`. Affinity of a worktree to the slot it held before. Weights, `maxHot`, a reaper process (as in Slice 1).

#### D18. Pools and stacks in `remote.json`

1. **`pools`.** A new optional top-level key: an object from pool name to pool. A name matches `^[A-Za-z0-9][A-Za-z0-9._-]*$`: it appears in status lines and in remote tree names. A bad pool is one problem under the 001 D11 loader rules and is left out; the others are kept.
2. **A pool's keys.** `provider`: `"local"`, `"ssh"`, `"command"` or `"agent37"` (any kind of the provider registry, plus `local`). `maxLeases`: a whole number of 1 or more, the most worktrees that hold the pool at once, counted over every repository on the host; absent: no cap. A `local` pool accepts only `provider` and `maxLeases`; any other key is a problem, so nothing is silently ignored. A remote pool accepts every key a repository entry accepts today (`target`, `providerConfig`, `node`, `cache`, `runner`, `runners`, `lanes`, `planning`, `coverage`, `environmentMode`, `diskCheck`, `whenLost`, `idleSleepMinutes`, `keep`, `keepHours`, `deleteUnusedHours`) with the same defaults and checks, except `start`, which belongs to the stack. A remote pool is a `RemoteLane` plus its name and `maxLeases`.
3. **A repository entry is one of two shapes.** The entry of today (a *legacy* entry) is unchanged. A *stacked* entry has only `stack`, `start` and `whenFull`:
   - `stack`: a non-empty array of pool names, tried in order. Problems, each leaving the entry out: an empty array; a name `pools` does not have (also a pool left out for its own problem); a name twice; any legacy key beside `stack`; pools of different `environmentMode` (a pool that sets none takes its stack's default, D25.1); a `local` pool in a stack whose remote pools are not all `"match-local"` (Decision 2: results of one worktree are keyed one way wherever they ran).
   - `start`: `"on-demand"` or `"eager"`. Default `"eager"` only for a stack of one pool whose provider is `ssh` or `command`; every other stack defaults to `"on-demand"`.
   - `whenFull`: `"wait"` (default), `"local"` or `"not-run"` (D21).
   - `listWhenDormant`: a boolean, default `true` (Part 5, D25.2).
4. **A legacy entry is an anonymous stack of one pool.** `stackFor(settings, repositoryRoot, commonDir)` answers both shapes as one `RemoteStack`: the pools in order, `start`, `whenFull`. A legacy entry gives one pool with no name and no cap, `start` from `startOf(lane)`. It writes no slot record and its machine records carry no `pool`, so its registry content and behavior are those of 0.1.670. `remoteLaneFor` keeps answering legacy entries only until row 026-52 moves the daemon to `stackFor`.
5. **`remote.allowed: false`** in `squeal.config.json` (amended 2026-12-04 by Part 6, D30.3): forbids non-`local` pools and legacy remote lanes. A stacked entry that includes a `local` pool still runs through the pool router so `local`'s `maxLeases` and `whenFull` apply; remote pools in that stack are skipped as forbidden. A legacy entry, or a stack with no `local` pool, runs here uncapped with the forbidden note.
6. **`maxLeases` is read live.** `remote.json` is read once at a daemon's start (`daemon-lane.ts`), while the prune reads the file each time. A lease claim reads the pool's `maxLeases` from the file as it is at the claim, inside the registry edit, so daemons started before and after an edit enforce one cap. A file that cannot be read, or a pool no longer in it: the value the daemon loaded. A cap lowered below the leases held takes none away; it refuses new claims until the count is below it.
7. **An older Squeal reading the new file.** A 0.1.670 daemon reports the top-level `pools` as an unknown key and leaves a stacked entry out (`has unknown key "stack"`): that worktree runs here, uncapped, and takes no lease. Legacy entries in the same file work as before.

#### D19. The registry: slot records and pool-scoped machines

1. **One file, one lock, `v: 1` (B1).** `$XDG_STATE_HOME/squeal/remote-machines.json` under `registry-lock.ts`. A running 0.1.670 daemon keeps only records that pass its `isMachineRecord` and rewrites the whole file on each write; a raised `v` would read there as an empty file, and its next write would drop every tracked VM. So `v` stays 1, and every record Slice 2 writes passes the 0.1.670 check: `provider`, `id`, `worktreeId`, `worktreeRoot`, `repositoryKey`, `destination` as strings, `sshArgs` an array, `places` and `capabilities` objects, `status` one of `awake`, `sleeping`, `detached`, `deleting`, `createdAt` and `lastUsedAt` numbers. A 0.1.670 rewrite keeps fields it does not know (`withDefaults` spreads the record), so `pool` and `slotIndex` survive it. A test holds a frozen copy of the 0.1.670 reader and writer and proves both.
2. **A slot record (B2, B3).** One lease of a capped pool is one record with the reserved provider kind `"slot"`, the same for every pool kind: `{ provider: "slot", id: "slot:<pool>:<slotIndex>", pool, slotIndex, worktreeId, worktreeRoot, repositoryKey, scope, status: "awake", createdAt, lastUsedAt, lease: { worktreeId, worktreeRoot, scope, leaseSeenAt }, destination: "", sshArgs: [], places: { node: "", cache: "" }, capabilities: all false, template: "", lastWorktreeId }`. It is never stored under the pool's own provider: an `ssh` kind would collide with a machine's `(provider, worktreeId)` key, and an `agent37` kind would be claimed or evicted as a machine by 0.1.670. There is no placeholder that a machine record later replaces. A pool with no `maxLeases` writes no slot record.
3. **Claim.** One edit under the registry lock, before any provider call: drop the pool's expired slot records (item 4); read the live `maxLeases` (D18.6); when the unexpired slot records with this `pool` number `maxLeases` or more, refuse and answer the counts; else write the claimant's record with `slotIndex` the lowest non-negative integer no unexpired record of the pool holds. A claimant that already holds an unexpired record of the pool keeps it, with its index, also past a lowered cap; an expired one is dropped and claimed again, so its index may change. A pool with no cap at the claim writes nothing, and a claimant's own slot is removed then (review 0.1.671 S1: the cap is read at every claim, the holder's too). A slot record with no lease, also one whose `lease` is absent from the file, counts as expired (S2). Two daemons that claim the last lease at once cannot both get it, whatever the pool's kind: for a cloud pool the claim precedes `acquire`, so no second VM is created over the cap.
4. **Expiry** follows D15.4 (`leaseExpired`): in the holder's own scope a daemon confirmed absent ends the lease at once and one confirmed live keeps it however old its heartbeat; else it ends 10 minutes (`LEASE_TTL_MS`) after its last heartbeat. So a slot of a crashed daemon in another scope (another mount namespace sharing the registry) is free again after 10 minutes at most.
5. **Heartbeat.** The holder rewrites `leaseSeenAt` every 60 s. A daemon that holds a slot and a machine lease renews both in one edit: one registry write a minute per daemon. A renewal that finds its slot record gone claims again (item 3). When the pool is full then: on a shareable pool the machine is put to sleep as at idle and D20.8 applies; a daemon bound to a `local` or `ssh` pool keeps its binding without a slot and logs it (Decision 1: it is never moved or stopped mid-life). That can happen only when another scope judged the lease expired after 10 minutes without a heartbeat.
6. **Release.** The slot record is removed at the daemon's exit; when a bind attempt on its pool fails (D20.4); and with the machine lease, in one edit, when a shareable machine's idle sleep lets its lease go (D15.5).
7. **`pool` on machine records (B4, B5).** A machine acquired for a named pool records `pool`. `MachineGroup` gains `pool`: a record is in a group only when provider, repository, template and pool all match, an absent `pool` matching only the anonymous pool. Two pools of one provider, repository and template (say with different `keep`) never claim or evict each other's machines; a machine made under a legacy entry is not claimed by a pool. `keep` and `keepHours` stay per `(pool, repositoryKey, template)`; `maxLeases` is per pool over every repository.
8. **`laneOfRecord(settings, record)`** is the one way from a record to its configuration, used by the prune (`unusedContext`, `reattach`), `prune-unused.ts` (`unusedCause`, `shareableCauses`), the keep cap and `squeal remote list`: `record.pool` names a pool of `settings.pools`; a record with no `pool` reads `settings.repositories[record.repositoryKey]`, and when that repository's entry is now a stack, the first pool of its stack with the record's provider (so a machine made before the move to a stack is still pruned and released). A record whose `pool` is gone from `remote.json`, or names a pool of another provider now, has no answer and never falls back to its repository's entry. No answer: the record is an orphan, kept and named (D23.2).
9. **What 0.1.670 does with a slot record.** It never claims or evicts it (`shareable` is false for it), keeps it through every rewrite, and its prune keeps it (`no remote provider "slot" in this Squeal`); its `squeal remote list` shows it as a machine of provider `slot`. One direction is not protected: a 0.1.670 daemon still running a legacy entry of the same provider, repository and template ignores `pool`, so it may claim or evict an unleased machine of a named pool, without a slot. It ends when that daemon exits; the cap can be over by such daemons until then.

#### D20. The pool router: binding and spill

1. **Shape.** For a stacked entry `createDaemonRemote` answers a pool router with the `DaemonRemote` members of today. The decorator stands: the `local` pool is the runner as it is here; a remote pool is that runner under `laneOver` with that pool's lane settings and its own machine share. The router names no provider: it reads a pool's kind only as local or remote, and everything else through the lane, the share and the registry. A legacy entry takes today's path unchanged.
2. **Dormant until bound (B7).** A stack that starts `on-demand` is dormant from the daemon's start until a wake (D14.5), whatever runners its pools cover: `local` is a pool too, so a session that owes no test work holds no lease anywhere. D14.2's rule that a lane which does not cover every runner starts eager applies to legacy entries only. A stack that starts `eager` binds at the daemon's start.
3. **The bind walk.** A wake starts one walk of `stack` in order; the first wake's planning calls wait for it, as D14.7 waits for a connect. Per pool: a remote pool that does not cover every runner the policy uses (`runnersUsed`) is skipped as not eligible; a capped pool claims a slot (D19.3) and is skipped as full when refused; a `local` pool that passes is bound at once; a remote pool acquires or wakes its machine and connects its first runner host, each bounded as today. The first connect that succeeds binds the daemon to that pool: "bound" is that connect, not the slot claim.
4. **Spill.** A remote pool is *unavailable* when its acquire, wake or first connect fails for a cause that is not a refusal: SSH unreachable, the connect deadline, an HTTP 503 or `no_capacity`, a quota or balance error, a missing API key. Its slot record is removed and the walk goes on to the next pool. During the walk no file runs here under a pool's `whenLost: "local"`: the pool is not bound yet. A `RemoteRefusal` (a failing `remote.setup`, a missing required command, an environment that differs, a slow disk refused after its one replacement) does not spill: the daemon is bound to that pool, status names the refusal, and its runs go as that pool's `whenLost` says, as in Slice 1. Spilling there would hide a broken setup behind cloud spend.
5. **No pool bound.** When the walk ends with every pool full, not eligible or unavailable, `whenFull` decides (D21). A pool's `whenLost` never decides it.
6. **Bound for the daemon's life (Decision 1).** Once bound, the daemon never walks the stack again. An outage after the bind goes as the bound pool's `whenLost` says, with the lane's reconnect and backoff of today. A daemon bound to a `local` or `ssh` pool holds its slot until it exits: at `sessions-gone`, or `daemon.unusedExitMinutes` after its last use (default 30 minutes; 2 minutes under D2 policies). An idle coding session therefore holds a `local` or LAN lease for up to that long. Cheaper pools are taken again by later daemons: one that starts after another exited walks the stack from the top.
7. **`wrap()` before and after the bind (B7).** `wrap()` is synchronous and is called before the bind (Vitest at the daemon's start) and after it (node:test, pytest and Jest call it per project, also at a reload; slow, group and beside lanes per pass). Before the bind it answers a runner that has `spec.local`'s members and makes no remote or local host call while dormant; at the bind each such runner becomes the bound pool's: `laneOver` for a remote pool, `spec.here ?? spec.local` for `local`, with today's rules for a runner or tier the pool's lane does not name. A `wrap()` after the bind builds for the bound pool directly.
8. **A shareable pool's idle release.** When a bound daemon's machine sleeps on idle and its lease and slot go (D15.5, D19.6), its next reach claims a slot of the same pool again, then a machine (D15.3). When that pool is full then, `whenFull` applies to the reach: `"local"` runs the files here, `"not-run"` leaves them not run, `"wait"` leaves them not run and runs them once a lease is claimed. This holds whatever the pool's `whenLost`: before a run falls back here the lane asks whether the pool is full (one registry edit, never a wait for a lease), and a full pool runs here only under `whenFull: "local"`; an outage with a lease held goes by `whenLost`. The daemon stays bound to its pool.
9. **Bound to `local`.** The summary names the pool and no longer reads dormant, so a listing wait holds for the listing; `squeal remote sleep` answers `no remote lane`. `local`'s `maxLeases` caps the worktrees whose tests are placed on this machine by the stack. A worktree bound to a remote pool still runs its `remote.alwaysLocal` files, files whose `requires.commands` the remote lacks, and `whenLost: "local"` fallbacks here, without a `local` slot.
10. **Exit.** `beginExit` aborts a walk, a claim or a retry timer in flight. `release` releases the bound pool's machine as today and removes the slot record; a slot claimed by a walk the exit cut short is removed too.

#### D21. `whenFull`

1. **`"local"`.** The daemon is bound to this machine with no slot and no cap; the local runner pool (`LockFilePool`) throttles it as any local run.
2. **`"not-run"`.** Nothing is bound. The files of the work that woke it stay `unknown`, with the reason naming each pool's state. Each later wake walks the stack again.
3. **`"wait"` (the default; B6).** Nothing is bound and the remote is dormant again, with a waiting reason in its summary: `stack dormant: waiting for lease: local 2/2, lan-1 2/2, agent37-squeal 6/6` (an unavailable pool reads `lan-1 unreachable`, one not eligible `lan-1 lacks jest`). The line still matches `^\S+ dormant: ` (`remote-status.ts`), so a listing wait settles at once and never holds to its deadline. No call waits for a lease inside `testFiles()`, `environment()` or the scheduler's wake: only the registry claim (milliseconds, at most `LOCK_WAIT_MS`) and a walk's connects are awaited there. The work stays owed in D1's queue. A timer the exit aborts reads the registry, without the lock, every 5 seconds (`LEASE_RETRY_MS`) and walks the stack again when a pool shows room; an unavailable pool is tried again no sooner than a minute later (`UNAVAILABLE_RETRY_MS`) and reads `unreachable` in the waiting line meanwhile. When a walk the timer started binds, the router calls the scheduler (`DaemonRemoteOptions.onBound`, the pattern of `onRecovered`), which runs the owed wake and queues again the files whose not-run reason names the lease wait; a wake that binds does its catch-up itself. A bound daemon whose pool is full at a later reach (D20.8) is served by the same timer: it claims the slot once the pool shows room.
4. **Requests while waiting.** `squeal run`, `status --wait <path>` and Stop answer at once from stored results and name the lease wait and the files not run; they do not hold to their bound. No request completes a checkpoint, a group run or a retry over a worktree bound to no pool (review 0.1.673 B1: an unlisted ledger must never read as an empty suite that passed): `run --all` (also `--fast` and `--force`), group and narrow runs and `retry` are refused before intake with the stack line, exit 3, `No verdict: ... waiting for lease: local 1/1; the request runs once a lease is claimed`. Under `"wait"` the request is owed, the latest of each kind, and taken at the bind after the catch-up; `promote` and `focus` are refused and not owed; under `"not-run"` every one is refused and not owed. A stack bound to a pool with zero test files still completes. While a walk is in flight under `"wait"` the stack reads dormant to the scheduler, so a walk is never taken for a bind (N1). The run starts when a lease is claimed and reports through the usual delivery. The unlisted line reads `tests not listed: remote dormant, waiting for a lease (local 2/2, lan-1 unreachable); they run once one is free` in `squeal status`, `status --wait <path>`, `squeal retry` and Stop's counts clause; the status header carries the awaited pools (`remoteLeaseWait`) from the same store read as `remoteState`.

#### D22. Per-slot trees on an `ssh` pool

On an `ssh` pool with `maxLeases`, the remote tree is one per slot: `<cache>/squeal/trees/repo-<sha256(repositoryKey) first 16>-slot-<slotIndex>`, built on `repositoryTreeDir`, the index the one of the daemon's slot record. A LAN machine then holds at most `maxLeases` trees and `node_modules` per repository, not one per worktree. The tree records its owner and a different worktree's first `tree` request carries `clean: true` (D16.4). D16.1's removal of other `trees/*` directories never runs for a slot tree: its siblings are other slots in use. An `ssh` pool without `maxLeases`, and every legacy entry, keeps the per-worktree directory of today. The index reaches the provider as `MachineRequest.slotIndex`, read from the held slot record when the machine is acquired; the tree is fixed then. A daemon whose slot is lost and claimed again under another index (D19.5's rare case) keeps the tree it started with, so two daemons may share one tree for a while; each run's per-file proof (021 D11.1) still decides what is stored.

#### D23. Observability for Slice 2

1. **`squeal status`.** Dormant: `stack dormant: starts on first code edit or squeal run (local, lan-1, agent37-squeal)`. Waiting: D21.3. Bound to a remote pool: today's summary line with the pool's name, and the pools the walk passed with why (`local full 2/2; lan-1 unreachable`). Bound to `local`: `pool local: runs are here (lease 1 of 2)`. While a walk runs: `stack: finding a free pool of <pools>`. After a walk that bound nothing: `stack dormant: no pool free (<each pool's state>); not run until the next code edit or squeal run (whenFull "not-run")`; under `whenFull: "local"`: `stack: runs are here, no pool free (...)`. `--json` keeps `remote` and `remoteState` and adds `remotePool`, read from its own store row beside the summary, never parsed from the summary text.
2. **`squeal remote list`** groups by pool: per pool its provider, `leased <n> / <maxLeases>` (slot records; for an uncapped shareable pool its machine leases), each lease's worktree path, scope, slot index and heartbeat age, then its machines with `kept <n> of keep <k>` as in D17.2. Records with no pool come under their repository as today. Records that name a pool `remote.json` no longer has are listed under that name as orphaned. `--json` is additive: `machines` holds machines only, each with `pool`; `slots` holds the slot records; `pools` holds each pool's `provider`, `maxLeases`, `leased`, `keep`, `kept` and `orphaned`.
3. **`squeal remote prune`**, and the prune at each daemon start, remove expired slot records and enforce `keep` and `keepHours` per pool through `laneOfRecord`. `squeal ps` lists no slot record as a machine.

#### D24. Jest and dormancy (repair of D14.2, B8)

`ADAPTER_RUNNERS` in `scheduler/runner-gate.ts` maps the member adapter names `vitest`, `node-test` and `pytest` to check runners and leaves out `jest`, the name of every Jest member (`daemon/jest-runners.ts`). The composite runner therefore never gates a Jest member, and a dormant remote with Jest projects gets keying calls at the daemon's start: it acquires a machine or starts a local host, against D14.3. A Jest member is gated for dormancy only: shut while the remote is dormant and no request holds it open, owed what it missed as the others are. D1's deferral still never applies to Jest (028 D7.4: no check group selects a Jest project). No request names Jest, so a hold taken while the remote is dormant opens Jest too (row 026-51).

### Part 5: the local listing of a dormant worktree and the `remote-key` default

Approved 2026-11-30 by the human (session `1f47b4e0`), after a read-only Fable 5.2 verification pass (`bd075d85`) of the design against `main` at `8e3527e62b` (0.1.673): certified with seven fixes, B1 to B7, all folded in below. Written by coordinator c55117eb from the code on `main` at `6757e0dad2` (0.1.678). Rows 026-61 to 026-68, waves 25 and 26.

**Problem.** Since Slice 1 a worktree whose remote is dormant lists no tests until its first code edit or `squeal run`: a read-only, review or docs session reads `tests not listed: remote dormant` and learns nothing from the results the clone's store already holds for its commit. Listing the tests needs no test run and no remote: a local runner host answers `environment()` and `testFiles()` in seconds, and closures and results are in the store.

**Goal.** A clean dormant worktree lists its tests on this machine, keys them, adopts every stored result that is current for its content, and stays dormant: 0 provider calls, 0 remote wakes, no test run, one short-lived local host. Whatever the listing cannot settle stays `unknown`, and any failure of the listing leaves today's `tests not listed: remote dormant`.

**Out of scope.** Jest, pytest and container projects, and a policy that defers its keying (D1): each keeps the unlisted dormant state. `closure()` and `affected()` on this machine while dormant. A second attempt after a listing that failed or was dropped. A per-pool listing switch.

#### D25. Settings: the `remote-key` default and the listing switch

1. **`environmentMode` default.** A legacy entry, and every pool of a stack with no `local` pool, default to `"remote-key"`. Every pool of a stack that has a `local` pool defaults to `"match-local"` (Slice 2 Decision 2: the pools of one stack share one key space, and `local` keys with this machine). A pool is shared by stacks, so its default is read per stack: `stackFor` fills it. An explicit `environmentMode` stands and is checked as before: pools of one stack must agree, and with a `local` pool they must be `"match-local"` (D18.3). A legacy entry or pool that sets `"match-local"` behaves as before 2026-11-30.
2. **`listWhenDormant`.** A boolean on a legacy entry and on a stacked entry (beside `start` and `whenFull`; a pool does not take it), default `true`. `false` keeps D14.3 as Slice 1 shipped it: a dormant start runs nothing on this machine. It has no effect on an entry that starts eager. Any other value is a problem under the 001 D11 loader rules.
3. **An older Squeal reading the new key.** A daemon before this part reports `listWhenDormant` as an unknown key and leaves that entry out (D18.7's rule), so the worktree runs here until its Squeal is updated; the skill's reference says so.

#### D26. The last verified remote machine

1. **What is recorded.** When a connect's environment check passes under `"remote-key"` (`lane.ts`, where `remoteCore` is set), the remote's `{ nodeVersion, platform, arch }` (`MachineCore`, `remote-key.ts`) is recorded where it is known (styleguide: record a fact where it is known). Nothing else of the remote's core is kept: the key reads only these three from the remote (`keying.ts`, `onMachine(own, environment.core)`).
2. **Where.** In the clone's store, shared by its worktrees: one `meta` row outside `WORKTREE_META_ROWS`, keyed by the pool's name (a legacy entry: its `remote.json` key) and a hash of the settings that decide the machine: `provider`, `target`, `node` and `providerConfig`. A change to any of them reads no record. The row holds the triple and the time of the check.
3. **Who reads it.** The dormant listing under `"remote-key"` (D28.2) and the status line (D29.3). A stack reads its pools in stack order and takes the first that has a record. With no record the listing does not run: a worktree of a clone that never connected under `"remote-key"` reads `tests not listed: remote dormant`, as today.
4. **When it is wrong.** A machine replaced by one with another Node patch keeps its old record until the next connect. Results adopted meanwhile are those of the recorded machine, which status names (D29.3); the wake's baseline reads the real machine and keys again.

#### D27. The dormant listing call (the daemon)

One daemon callback handed to the scheduler: `dormantListing(signal)`. It answers the local environments, the listed test files and the omitted count, or `null`.

1. **Its own hosts (B2).** It builds dedicated local adapters for the call: Vitest (`vitestInstance("vitest")()`) and `node:test` (`createHostedNodeTest`), never through the daemon's shared runners (`RecoveringRunner`, whose `close()` is final and whose errors become daemon notes), `CompositeGate`, `RunnerGate` or a remote lane. It calls `environment()`, `testFiles()` and `traits.omittedTestFiles()` only. It never calls `closure()` or `affected()`: on Squawk those would load 101 runtime-selected `e2e` files and take the host from about 150 MiB to over 600 MiB.
2. **Eligibility.** Asked only when the policy has no Jest and no pytest project, no container project (spec 027) and does not defer its keying (D1). Otherwise it answers `null` without starting a host.
3. **One listing at a time per host.** Before it starts a host it takes a 1-slot host-wide permit with `takePermit` (`slow/slot.ts`), a lock file of its own in the slot directory, asked again every 200 ms until it is free. A wave of new worktrees therefore lists one after another and never starts a host each at once. This permit is not `local`'s `maxLeases` (D18.9), which caps where tests run, and not the slow or group slots.
4. **Bounds.** The wait for the permit ends at 60 s. Once the permit is held, one deadline of 10 s covers the hosts' start and their answers. The hosts are closed in `finally`, and the permit is released after at most 2 s of that close, so a slow teardown never holds the next worktree. The signal aborts the wait and the calls at once: the daemon aborts it at `beginExit`, the scheduler at a wake. The bounds are constants. Row 026-63 measured the listing (`research/dormant-local-listing.md`): 0.6 to 1.5 s median and 2.3 s worst from host start to host closed on Squeal and Squawk, 150 to 450 MB of private memory, at a load of 3.5 to 11.9 on 16 CPUs.
5. **Failure is silent.** A refused permit wait, a deadline, an abort or any error answers `null`, with the reason in the daemon's log only: no note, no error state, no hook text. The worktree reads `tests not listed: remote dormant`, as before this part.

#### D28. Applying the listing (the scheduler)

1. **Never inside the start (B1).** `start()` holds the scheduler's lock for its whole length and every CLI request waits for the daemon's start. The start stays as fast as today: `deferredStart`, then the D14.3 test for owed work. The listing is a tracked background task launched after `start()` returns. It runs only when all of these hold then: the remote is dormant; nothing was owed at start (owed work wakes the remote, D14.3, and the wake's baseline lists); the policy is eligible (D27.2); no install is awaited; `listWhenDormant` is not `false`; and, under `"remote-key"`, a machine record exists (D26.3). It calls `dormantListing(signal)` holding no lock, then takes one short lock turn to apply.
2. **The environments.** Under `"match-local"` the local answers are applied as they are: the check at connect requires the remote to equal this machine (021 D11.2). Under `"remote-key"` each gets the recorded machine through `attachRemoteCore(environments, onMachine(localCore, recorded))`, so the keys are those a connect to that machine would give.
3. **The apply turn (`dormantLookup`, beside `deferredStart` in `bootstrap.ts`).** The result is dropped, leaving the state `deferredStart` made, when any of these changed while the listing ran: the scheduler closed; an install is awaited or happened; the baseline is no longer owed; the remote is no longer dormant; the revision moved. Otherwise, in order: `keys.setEnvironments(environments)` (which records the worktree's environments); each listed file added to the ledger; closures from the store only (`store.testFiles.get(ref)`), a file with no stored closure left unresolved, so it stays `unknown`; a runtime-selected file (021 `runtimeFiles`) with a stored closure is keyed tentatively, its `runtimeFiles` paths applied by the same local protection a verified walk uses, its stored closure standing in for the runner's paths (amended 2026-12-03, row 026-101: before it every runtime-selected file stayed `unknown` for the whole dormant life of a worktree, so Squawk's 110 CI-imported browser files read `not run` until the first wake); `keys.trackUntracked()`; `keys.reconcileRuntime()`, and when that makes a revision the captured environments are applied again without another runner call; the omitted count recorded; then one lookup, `ledger.settle(refs, NOTHING_CHANGED, { queueMisses: false, heldFails })`. A tentative key counts only when that lookup finds a stored result at it: the runtime identity is part of the key, so a hit is a result a verified walk wrote on the same closure bytes with the same applied paths. A runtime-selected file that misses, or whose application conflicts, is left unkeyed before the commit, so no unverified key is published; one that hits keeps its key but its application still reads unverified (`squeal status --full`) until the woken baseline walks it. A tentative key also needs each applied runtime file to exist as a regular file (the human, 2026-12-03, after review `0.1.742-r2`; read with `lstat`, so a symlink is not one, review `0.1.742-r3`): a missing one or another kind of entry is a conflict for a tentative key only, so deleting it unkeys the adopted file in that content pass, and a directory later created there (which makes no content change) finds it unkeyed already; the file coming back keys it again at the same pin. Known limitation (the human, 2026-12-03, after review `0.1.742-r4`): a regular file whose bytes equal a symlink's target string, replaced by that symlink, keeps the same blob hash (a link hashes by its target's name, with no entry kind), so no content pass reaches the reader and the adopted result stays until the first wake. The same holds for every closure path today; proposed Triage row `file-symlink-blob` owns it for all inputs. Amended 2026-12-06 (row 026-111, the human): a `runtimeFiles` rule may set optional `"createdByRun": true` (default `false`) to declare that the test run itself creates those runtime files on first run. A path is treated as `createdByRun` for a test file only when every matching rule naming that path declares `createdByRun: true`. For such a path: (a) when missing on disk, `RuntimeFiles.classify` applies it without recording it in `missing` and without making missing a conflict for tentative or unverified readers (non-regular entries such as directories or symlinks still conflict), so a fresh worktree gets the steady-state key, can adopt stored and CI passes, and does not move its key mid-run; existing stored keys are unchanged; (b) after a completed run, if any applied `createdByRun` path is still missing or not a regular file on disk, the run's results are not stored (in both the scheduler and `squeal code`), and in the scheduler the file becomes `unknown` with a reason naming the path(s) and does not re-run; (c) flipping `createdByRun` on disk mid-run prevents storing or keeping the run's results (`runtimePolicySignature` and `runtimeAtEnd` include `createdByRun`). Amended 2026-12-07 (row 026-113, the human): when a completed file ran on a remote machine, Squeal checks regular-file presence (`lstat` + `isFile()`) of its `createdByRun` paths on the remote tree at run end instead of the local worktree disk (failing closed when the remote reply omits the check), and carries per-file results in `RunReport.remoteRuntimeUnmade` so mixed remote+local tiers check each file on the machine that ran it. No checkpoint starts, nothing is handed over and nothing is queued. The ledger is committed with `refined` at its revision. The baseline stays owed: the first wake runs it in full, which reads the real machine and walks every closure the lookup took from the store (`unprovenWalks`). Amended 2026-12-11 (row 011-498, gh-371 slice 2 with dormant-listing-busy-apply, the human): the omitted count is recorded first; a busy store's refusal of any write of the apply turn, its last commit included, is tried again in the same lock turn (spec 021 D2, each try waiting at most the daemon's busy slice) until it lands or the scheduler closes, so no other turn can commit a refused try's keys, retirements or ledger writes; an edit or a wake waits for the turn, and the drop checks above run once, at the turn's start (review `011-core/reviews/wave-158.md` B1: a fresh turn per retry let an edit publish a refused try's state and then dropped the listing as stale).
4. **Held failures (B6).** When the lookup finds a held inherited failure, the remote is woken at once: an unconfirmed failure is owed work (D14.3). The same holds when `baseline.onStart` is `"lookup-then-run-missing"` and the lookup left a miss.
5. **No tier while dormant (B3).** While the baseline is owed and the remote dormant, the pump selects no tier: a halt reason of its own in the admission facts. A revision that changes the key of a listed file wakes the remote: the wake hint (D14.4) already names a listed file, a path of the closure index, an environment input and an added code file. After a listing is applied the wake hint also takes the worktree to have no closure index until a woken baseline ran, so any code file and any include-glob path wakes, changed or added: the closures came from the store unproven, a listed file may have none, and an unknown file's text says a code edit starts the remote. The same holds for any worktree in which a listed file has no closure (D14.4's index counts only when every listed file has one). A docs file still wakes nothing. Found by row 026-68's end-to-end test: before the repair an edit to an existing source file of a listed worktree with no stored closures woke nothing and selected no test. So nothing runs on a closure taken from the store before a woken baseline confirmed it, and a dormant lane never connects behind the scheduler.
7. **What the lookup misses.** Measured by row 026-63 with the key code itself: stored closures alone find a result for 67 percent of Squeal's files and 98 percent of Squawk's Vitest files. A miss stays `unknown` until the first wake. Its causes: the stored list was written by another commit; and, where packages are keyed per test file (001 D3 as amended by 001-105: npm or pnpm with a plain Vitest config), a stored closure carries no packages, so a test file whose packages are not opaque keys by the whole install here and never equals its walked key. Storing a walk's packages with its closure would close the second cause (proposed row 026-69); Part 5 does not.
6. **Triggers are unchanged.** The listing adds no wake and removes none (D14.5). One follows from the files now having keys: an interval pass can claim a retry request for a listed file, also one another worktree asked for, and that wakes the remote, as a queued retry does at start (D14.3; row 026-67). A miss it leaves `unknown` is not owed work: nothing changed in this worktree, as under a lookup-only start. Stop with nothing owed still answers from stored results and names what is unknown.

#### D29. CI import order, status and requests

1. **CI import waits for the listing (B5).** The shared CI reader's first pass waits until the listing settled: applied, dropped, answered `null` or never started. The worktree's environments are then recorded before the first import, so the import keys its results into this worktree's environment at once and no second import is needed.
2. **Requests while listed and bound to no pool.** Listing a stack's worktree binds no pool. D21.4 holds over a listed ledger as over an unlisted one: `run --all` and `run <group>` are refused with the stack line under `whenFull` `"wait"` and `"not-run"`, and nothing completes a checkpoint or a baseline over files no bound runner confirmed (row 026-71: before it, a wake that bound no pool under `"not-run"` still completed an empty baseline). `squeal retry <file>` for a file that has a key stores its request and exits 0, as row 026-58 settled for an outage: its line names the lease wait and says the run starts once a lease is claimed (`"wait"`), or names the pools' state and says it is not run until the next code edit or `squeal run` (`"not-run"`). A retry with no key to store under is refused with exit 3 as before.
3. **Status and hook headers (B7).** A listed dormant worktree shows its counts and keeps the dormant state: `remoteState: "dormant"` in `--json`, the dormant clause in hook headers, and in `squeal status` the line `remote agent37 dormant: starts on first code edit or squeal run`. Under `"remote-key"` the line names the machine the keys are for: `remote agent37 (linux/x64, Node v26.13.0, dormant)`. A file the lookup left `unknown` says it is not run because the remote is dormant and what starts it. While the listing runs, and after one that failed, the text is today's `tests not listed: remote dormant (starts on first code edit or squeal run)`.

### Part 6: Execution pools rename (`pools.json`, `squeal pools`, `remote.allowed: false` with `local` pools)

Approved 2026-12-04 by the human (task `12115aff`): a `local` pool with `maxLeases` lives beside remote pools, so naming the config file and CLI `remote` hides local leases.

#### D30. Pools config, CLI surface, `remote.allowed: false` and docs

1. **Config file `pools.json` (fallback `remote.json`).** The primary user-level file is `$XDG_CONFIG_HOME/squeal/pools.json` (default `~/.config/squeal/pools.json`), beside `config.json`. `POOLS_FILE = "pools.json"`, `REMOTE_FILE = "remote.json"`, `poolsSettingsPath(env)` names `pools.json`, `legacyRemoteSettingsPath(env)` names `remote.json`, and `remoteSettingsPath` stays an alias of `poolsSettingsPath`. `loadRemoteSettings(env)` checks `pools.json` with `lstatSync` first:
   - Present (not `ENOENT`/`ENOTDIR`, including unreadable or invalid JSON): load `pools.json` (`settings.path` is `pools.json`); never fall back to `remote.json`. If `remote.json` is also present, append one problem: `remote.json also exists and is ignored while pools.json is present`.
   - Missing, and `remote.json` is present: load `remote.json` (`settings.path` is `remote.json`) with no deprecation problem, so existing setups keep working cleanly.
   - Neither exists: empty settings with `settings.path` set to `pools.json` and no problems.
   - `maxLeasesOf` reads through `loadRemoteSettings`, so live cap edits work on `pools.json` and on fallback `remote.json`.
   - `$XDG_STATE_HOME/squeal/remote-machines.json` and its lock stay unchanged so running daemons across versions share one lease and machine registry (D19.1).
2. **CLI `squeal pools` (hidden deprecated alias `squeal remote`).**
   - Primary commands in `HELP` and `COMMANDS`: `squeal pools list [--json]`, `squeal pools sleep [<worktree>]`, `squeal pools prune [--dry-run]`.
   - `squeal remote` stays in `COMMANDS` as a hidden deprecated alias (`HELP_OF.remote = "pools"`, matching `reach` -> `impact`): prints `squeal remote is deprecated: use squeal pools, which gives the same answer.\n` to `stderr` unless `--json` is passed, and runs `poolsCommand`.
   - Internal `squeal remote-tunnel` stays unchanged (invoked by SSH `ProxyCommand`).
   - `squeal status --json` keeps `remote`, `remoteState`, `remotePool` and `remoteLeaseWait` unchanged.
   - Output strings in `src/cli/remote.ts`, `src/cli/remote-list.ts`, `src/cli/remote-outage-text.ts`, `src/core/runner-host/remote/prune.ts` and `src/core/runner-host/remote/summary.ts` name `pools.json` and `squeal pools` (`squeal pools prune`, `squeal pools sleep`, `Pools and machines (<path>):`, `No pools or remote machines tracked (<path>).`). `summary.ts`'s `nextCheckOf` parses both `or at once after squeal pools sleep` and older stored `or at once after squeal remote sleep`.
3. **`remote.allowed: false` honors `local` pools (amends D18.5).**
   - `squeal.config.json`'s `remote.allowed`, `remote.alwaysLocal`, `remote.needsRepository` and `remote.setup` keep their names.
   - When `remote.allowed` is `false` and the repository has a stacked entry containing at least one `local` pool (`legacy === null && stack.pools.some(isLocalPool)`), `createDaemonRemote` creates the pool router instead of returning `null`. If the stack also contains non-`local` pools, it records one note on `REMOTE_TOPIC`: `remote pools in <label> not used: this repository's squeal.config.json forbids remote lanes (remote.allowed: false); only local pools apply`.
   - During a walk (`pool-router.ts` `untried`), any non-`local` pool is passed untried while `!options.policy().remote.allowed`, recorded as `<name> forbidden (remote.allowed: false)`: no slot is claimed on it and no provider call starts. `local` pools claim slots normally and obey `maxLeases` and `whenFull`.
   - When `remote.allowed` is `false` on a legacy remote entry or a stack with no `local` pool, `createDaemonRemote` returns `null` with the existing forbidden note (running locally uncapped rather than deadlocking). If `remote.allowed` flips to `false` live after a remote-only router started, `walkOnce` binds `{ kind: "here" }` instead of waiting forever.
4. **Docs and skill references.** Update all four identical `policy.md` copies (`plugins/{claude-code,antigravity,codex-runtime,pi}/skills/squeal/references/policy.md`), `docs/specifications/029-proxmox-remote-provider/spec.md`, and add a cross-reference note in `docs/specifications/021-remote-store-and-execution/spec.md` D9.

## Slices

Each row ships and works alone. Track 1 and Track 2 are independent and can run sequentially or in parallel.

| Row | Track / Wave | Design | Scope |
|---|---|---|---|
| 026-05 | Track 1 / Wave 1 | D1 | Moment-aware runner keying (defer all 7 keying paths when no test group is at `edit`/`pause`; lazy open on explicit request) |
| 026-06 | Track 1 / Wave 1 | D3 | Single-process oxlint pass (blob-keyed `--print-config` cache in `lint.sqlite`, conditional `--debug files`) |
| 026-07 | Track 1 / Wave 1 | D4 | Narrow pre-PR command `squeal run <group> --base <ref> [--wait] [--json]` (tests + lint, honest omission wording, skill/checks update) |
| 026-08 | Track 1 / Wave 1 | D5 | `squeal code --base` under tiered policies (headline honesty for 0 in-scope groups + stored failures in left-out groups + `--narrow`) |
| 026-09 | Track 1 / Wave 2 | D2 | Fix `daemon.unusedExitMinutes` not firing, 2-min default for edit-free policies, no-daemon staleness notice, burst-restart CPU proof |
| 026-10 | Track 2 / Wave 3 | D6, D7.1, D7.2, D12 | Wave 0 scaffold for Track 2: `RemoteMachineProvider` seam, extended `SshTarget`, provider registry, `remote.json` schema, `ssh` + `command` providers, `remote-machines.json`, `squeal remote list\|sleep\|prune` |
| 026-11 | Track 2 / Wave 4 | D8 (lanes & runners) | All lanes (`edit`, `slow`, `group`, `background`) and all runners (`vitest`, `node-test`, `pytest`) over `RemoteMachine` |
| 026-12 | Track 2 / Wave 4 | D8 (remote planning & git) | Remote `affected`/`closure`/`testFiles`/`environment` (0 local runner hosts while remote ready), `hasGitRepository` integration with D19 |
| 026-13 | Track 2 / Wave 5 | D9, D11 | Remote coverage payload-to-`CoverageRecord` mapping on runner host + connect-time `dsync` health check |
| 026-14 | Track 2 / Wave 5 | D10 | Cross-platform `environmentMode: "remote-key"` (distinct environment key space in local store + Linux CI import reuse) |
| 026-15 | Track 2 / Wave 6 | D7.3, D12 | `agent37` provider (EU `vm` default, local git-bundle bootstrap over SSH, `squeal remote-tunnel agent37`, idle SSH close + sleep/wake, delete on worktree removal) |
| 026-16 | Both / Wave 7 | Proof | End-to-end suite (local `sshd` + `command` provider + mock Agent37 API + opt-in live Agent37 EU `vm` dogfooding) and `lessons.md` |
| 026-44 | Slice 1 / Wave 17 | D14, D17.1 | Dormant remote start: `start` lane field, `remoteDormant` predicate, test-relevant wake hint, snapshot reads never wake, honest dormant status, first wake waits for the remote |
| 026-45 | Slice 1 / Wave 17 | D15.1-3, D15.7-8, D17.2 | Registry: shareable records with `template`, `lastWorktreeId`, `lease`; claim by repository and template; lease expiry; `keep`/`keepHours`; prune; `remote list` |
| 026-46 | Slice 1 / Wave 18 | D15.3-6 | Daemon side: claim before acquire, heartbeat, lease release at idle sleep and exit, re-claim on reach, exit eviction bounded to 20 s |
| 026-47 | Slice 1 / Wave 18 | D16 | Providers and tree: per-repository tree directory, agent37 and `command` reuse of the claimed record, repo-scoped instance names, switch cleanup |
| 026-48 | Slice 1 / Wave 19 | Proof | End-to-end Slice 1 tests (mock Agent37 API): fresh worktree, docs-only edit, handoff with a test-created file, wave exit eviction, idle release and re-claim, foreign-scope lease, old `remote.json` |
| 026-49 | Slice 2 / Wave 20 | D18, D19.8 | Settings: `pools`, stacked entries (`stack`, `start`, `whenFull`), their validation, `stackFor`, `laneOfRecord`, the live `maxLeases` read |
| 026-50 | Slice 2 / Wave 20 | D19.1-7, D19.9 | Registry: slot records that pass the 0.1.670 reader, claim with the lowest free `slotIndex`, expiry, folded heartbeat, release; `pool` on machine records and `MachineGroup` |
| 026-51 | Slice 2 / Wave 20 | D24 | Jest members gated while the remote is dormant |
| 026-52 | Slice 2 / Wave 21 | D20, D21.1-2, D23.1 | Pool router: dormant stack, bind walk, spill, deferred `wrap()`, bound to `local`, exit; `whenFull` `"local"` and `"not-run"` |
| 026-53 | Slice 2 / Wave 21 | D19.8, D23.2-3 | Prune and CLI by pool: `laneOfRecord` at every lookup, slot cleanup, `remote list` by pool, `ps` |
| 026-54 | Slice 2 / Wave 22 | D21.3-4 | `whenFull: "wait"`: waiting summary, retry timer, the scheduler's owed wake at the bind, requests while waiting |
| 026-55 | Slice 2 / Wave 22 | D22 | One remote tree per slot on a capped `ssh` pool |
| 026-56 | Slice 2 / Wave 22 | Proof | End-to-end Slice 2 tests: last-slot race, spill on 503 and connect timeout, no spill on a refusal, Jest dormancy, a `local` slot held until exit, a 0.1.670 writer beside slot records |
| 026-57 | Slice 2 / Wave 22 | D18, D20, D21 | The skill's policy reference documents pools, stacks, `maxLeases` and `whenFull` |
| 026-61 | Part 5 / Wave 25 | D14.5 | A CI import does not wake a dormant remote |
| 026-62 | Part 5 / Wave 25 | D14.4 | An added code file or an environment input wakes a dormant remote that is already listed |
| 026-63 | Part 5 / Wave 25 | Research | The cost of the local listing on Squawk and Squeal |
| 026-64 | Part 5 / Wave 26 | D25 | `remote-key` default for entries with no `local` pool; `listWhenDormant` |
| 026-65 | Part 5 / Wave 26 | D26 | The last verified remote machine triple, recorded per lane or pool |
| 026-66 | Part 5 / Wave 26 | D27 | The daemon's dormant listing call: own hosts, host-wide permit, bounds, silent failure |
| 026-67 | Part 5 / Wave 26 | D28 | The scheduler's background listing, the apply turn, no tier while dormant, wakes |
| 026-68 | Part 5 / Wave 26 | D29.1, Proof | Wiring, CI import order, end-to-end cases |
| 026-70 | Part 5 / Wave 26 | D29.2, D29.3 | Status and headers of a listed dormant worktree, requests while bound to no pool |
| 026-101 | Wave 37 | D28.3 | A dormant lookup adopts stored results for runtime-selected files on a hit only |
| 026-102 | Wave 38 | D30.1, D30.3 | `pools.json` loader (with `remote.json` fallback), `remote.allowed: false` honoring `local` pools, prune/summary wording |
| 026-103 | Wave 38 | D30.2 | `squeal pools list\|sleep\|prune` CLI, hidden deprecated `squeal remote` alias, CLI output wording |
| 026-104 | Wave 38 | D30.4 | Docs and plugin skill policy reference updates (`policy.md` x4, Spec 029, Spec 021 cross-ref) |
| 026-111 | Wave 43 | D28.3 | `runtimeFiles[].createdByRun`: avoid fresh-worktree double-runs for run-created runtime files, with end-of-run regular-file verification and docs/skill updates |
| 026-113 | Wave 44 | D28.3 | Check `runtimeFiles[].createdByRun` regular-file presence on the remote tree when a tier runs remotely |

Wave 1 rows (`026-05` to `026-08`) touch disjoint areas (scheduler keying, oxlint provider, CLI run command, code gate) and can run in parallel. Wave 3 (`026-10`) establishes the reviewed `RemoteMachineProvider` interface before Waves 4 to 6 build on it (`docs/process.md` step 4).

## Testing

- **Track 1:**
  - D1: fixture daemon with Vitest at `manual` and oxlint at `edit`; assert 0 `runner-host` processes after start, after editing `src/` and `README.md`, after CI import, and after idle ticks; assert `runner-host` opens on `squeal run unit --wait` and closes after `runner.hostIdleMinutes`.
  - D2: real-process test reproducing `restart.sh` with `unusedExitMinutes` set short and an idle registered consumer; assert clean `idle` exit, silent restart on next hook, and honest staleness warning from `squeal status` after an external edit while down.
  - D3: spy/instrument oxlint spawn counts across repeated edits with unchanged vs changed `.oxlintrc.json` and ignored vs included files; assert 1 spawn on common edit, 2 only on config change or ignored file.
  - D4: git fixture with branch commits + uncommitted edits; assert `squeal run unit --base main --wait` selects only changed tests/namesakes, reuses current results, names omitted closure files, and rejects `--base` combined with positional paths.
  - D5: fixture with all test groups at `manual` and a broken test; assert `squeal code --base` surfaces the 0-groups headline and stored failure, and `--narrow --group unit` runs only the narrow set while keeping `loaders.leftOut` honest.
- **Track 2:**
  - D6/D7.1/D7.2: unit and integration tests for provider registry, backward-compatible `remote.json`, `command` provider (`acquire`/`wake`/`sleep`/`release` with fake scripts and failure/timeout handling), and `squeal remote list|sleep|prune`.
  - D8/D9/D10/D11: local `sshd` (or loopback mock channel) end-to-end tests covering all 3 runners (`vitest`, `node-test`, `pytest`), `edit`/`slow`/`group`/`background` tiers, remote planning with 0 local runner hosts spawned, remote `CoverageRecord` round-trip into `code.sqlite`, `remote-key` cross-platform environment isolation + CI import match, and slow-disk `dsync` warning/refusal.
  - D7.3: mock HTTP + WebSocket server testing Agent37 create, reuse, proxy `CONNECT` tunnel, idle SSH close + `POST /sleep`, memory-restore wake, rebuild recovery, and `DELETE` on `worktree-removed`; plus one bounded live EU `vm` dogfooding proof in `026-16`.
- **Hygiene:** no test reads real `HOME`, real `~/.ssh`, or live cloud credentials; `pnpm run check:private` passes on every wave.

## Open questions for the human (spec review)

1. ~~**D5 (`squeal code --base` when every test group is `manual`)**~~ Decided 2026-11-24, the human: Option A (keep `manual` out by default, fix 0-groups headline + surface stored failures in left-out loaders, and add `--narrow`).
2. ~~**D2 (short-lived daemon default)**~~ Decided 2026-11-24, the human: `2 min default` when no test group is at `edit` or `pause` (overridable in config).
3. ~~**D10 (`remote-key` on macOS)**~~ Accepted 2026-11-24, the human (opt-in `environmentMode: "remote-key"`).
4. ~~**Build order**~~ Decided 2026-11-24, the human: Track 1 Wave 1 and Track 2 Wave 3 scaffold (`026-10`) in parallel.

## References

- Research: `research/tiered-pre-pr.md` (026-01), `research/boat-sandboxes.md` (026-02), `research/daemonless-hooks.md` (026-03), `research/agent37-sandboxes.md` (026-04), and probes under `research/probes/`.
- Specs: 015 (complexity/CRAP), 017 (oxlint provider), 018 (CI exports & environment descriptor), 019 (`checks` moments, narrow `run <group> <path>`), 020 (`squeal code --base`, D14 scope, D15 argument-list commands), 021 (runner host protocol, Part 3 SSH remote lane, D19 `needsRepository`, D20 `runner.hostIdleMinutes`).
- Decisions: `docs/decisions/0002-content-keyed-shared-store.md`.
- Vision: principles 1 (silence stays readable), 2 (results tied to code state, say what is unknown), 3 (non-blocking feedback), 8 (explicit boundaries and policy for remote/external work).
