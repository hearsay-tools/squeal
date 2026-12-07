# Manual command execution (`squeal exec`)

Stage: draft (2026-12-07). Grounded in multi-agent fallback audits (Squawk task `b2557d18`, Squeal task `db598f09`), an independent read-only Opus 5.5 verification against `main` (`d54cd955a2`, task `222a24ea`), and alignment with the Wave A/B fixes in task `d3f0cb7a` (`011-496`, `018-83`, `017-42`, `018-84`, `018-85`, `021-46`, `#365`).

## Problem

When coding agents run tests or heavy diagnostic commands outside Squeal's continuous validation loop, they invoke raw tools directly (`npx vitest run`, `npm run test:e2e`, shell loops). Multi-agent host audits (`b2557d18`, `db598f09`) showed five recurring causes:

1. **Flake reproduction and custom diagnostic runs** (for example, 8 parallel `vitest run -t ...` loops burning 6 to 8 cores on a 16-core host, custom configs, or verbose logging). This is a permanent workload that Squeal's cached, keyed loop will never replace.
2. **Explicit TDD or runtime-floor checks** requested by coordinator briefs.
3. **Unlisted or nondeterministic-read tests** where Squeal's selection or keying refuses a verdict (`gh-161`, E2E tests reading per-PID or query-string paths).
4. **Transient Squeal bugs** (such as `026-110` holding browser runs as `unknown`).
5. **Remote provider outages** (such as HTTP 502 under `whenLost: "not-run"`).

Running raw commands directly causes two host-level failures:

- **Bypassed remote pools:** even when 3 to 4 of the 5 causes above had a healthy remote VM, raw local commands run on the agent host instead of the configured `pools.json` stack. Several concurrent agents quickly saturate CPU and memory.
- **Collision with Squeal's daemon:** the worktree's daemon continues validating in parallel, duplicating local CPU load or contending for the same remote machine and synced tree.

Squeal already ships `squeal hold -- <cmd>` (`src/cli/hold.ts`), which holds the worktree's daemon, streams stdio and exit code through, stores no test results, survives a dead daemon, and moves on after 2 s if a daemon does not answer. Today `squeal hold` runs only locally, takes no host capacity permits, and does not appear in `squeal ps`.

**Explicit limit:** `gh-161`, `026-110`, and remote-outage handling under `whenLost: "not-run"` remain Squeal defects or policy questions. `squeal exec` makes the fallback safe and governed; it does not replace fixing those defects.

## Goals

1. Expose `squeal exec -- <cmd> [args...]` sharing `squeal hold`'s hold machinery: passes stdio and exit code through, stores nothing in `store.sqlite`, performs no test selection, and automatically follows the worktree's `pools.json` stack with zero placement flags (D1, D2).
2. Keep `squeal hold -- <cmd> [args...]` strictly local so existing callers (local builds, pre-PR gates, local file side effects) keep working unchanged and have an explicit local escape hatch (D1).
3. Execute remote `squeal exec` commands safely over a healthy daemon's leased machine via a new daemon socket request that marks the command as a busy lane, syncs the tree, and provides the remote install's `PATH` (D3).
4. Guarantee crash-safe remote tree cleanliness via a pre-run `dirty` mark in `owner.json` and `tree-owner.ts`'s existing `sweep()`, preserving `installed.json` and avoiding unnecessary daemon reconnects (D4).
5. Gate local `squeal exec` and `squeal hold` commands through Squeal's existing host capacity permits (`~/.config/squeal/config.json` `capacity`), with separate mark files and an initial unmeasured core assumption to stop simultaneous bursts from melting the host, while taking zero local permits for remote runs (D5).
6. Surface held commands and external permits in `squeal ps` without flagging them as orphans, while keeping default agent `squeal status` minimal (D6).
7. Keep `squeal exec` and `squeal hold` exempt from `005 D8` (`denyWhenCurrent`) while counting wrapped test runs in `005 D7` adoption telemetry and updating `SKILL.md` to make `squeal exec` the sanctioned manual fallback (D7).

## Non-goals

- Storing results from `squeal exec` in `store.sqlite`, advancing Squeal's validation state, or running affected-test selection.
- Output reformatting or filtering in v1 (stdio passes through untouched; optional formatting can layer on later).
- Adding `--remote` or `--local` placement flags to `squeal exec` (`exec` follows the `pools.json` stack; `hold` is local).
- Bypassing a dead or wedged daemon directly to a remote machine (unsafe for lease expiry and tree ownership; falls back to local policy instead).
- Syncing git-ignored local files (`dist/`, `.env`) to the remote tree or reverting in-place writes inside `node_modules/`.
- Claiming `pools.json` `local.maxLeases` slots for `exec` or `hold` (`local.maxLeases` counts bound worktrees per daemon, not processes or CPU).
- Changing `KEY_FORMAT_VERSION` or SQLite `user_version`.

## Design

### D1. Command surface (`squeal exec` and `squeal hold`)

Add one top-level command sharing `src/cli/hold.ts`'s hold lifecycle:

```text
squeal exec [--max <duration>] [--cores <n>] [--permit-wait <duration>] -- <command> [args...]
squeal hold [--max <duration>] [--cores <n>] [--permit-wait <duration>] -- <command> [args...]
```

1. **Placement split without flags:**
   - `squeal exec` follows the worktree's configured execution pool stack (`pools.json` / `remote.json`, subject to `remote.allowed`).
   - `squeal hold` always runs locally on the host. Existing local callers (`squeal hold -- pnpm run build`, pre-PR scripts that expect local filesystem outputs) keep their exact behavior, and `squeal hold` serves as the explicit local escape hatch when a remote pool refuses local fallback (`whenLost: "not-run"`).
2. **Verb choice:** `exec` follows `pnpm exec`, `docker exec`, and `kubectl exec` ("run my command inside an existing environment"). `bypass` is rejected because the command goes through Squeal's hold, pool stack, and capacity permits rather than skipping them. `HELP` (`src/cli/main.ts`) contrasts `squeal run` (validates and stores results) with `squeal exec` (runs your command as-is and stores nothing).
3. **Options:**
   - `--max <duration>`: hold bound (default `COMMAND_HOLD_MAX_MS`, 3 h), as in `hold.ts`.
   - `--cores <n>`: positive integer overriding the initial assumed core count for local permit admission (D5). Ignored when running remotely.
   - `--permit-wait <duration>`: maximum time to wait for a local host permit before failing (default `120s`, D5). Ignored when running remotely.
4. **Stdio and exit codes:** stdin, stdout, and stderr inherit/stream directly. Exit codes match `hold.ts`: child exit code, `128 + signal`, `127`/`126` when the command cannot start, `2` on usage error, and `125` (`HOLD_NOT_STARTED`) when Squeal refuses to start the command (store lock past `BUSY_BOUND_MS`, remote refusal under `whenLost: "not-run"`, or local permit wait timeout).
5. **Start line (stderr):** prints one line naming placement, environment (remote machine id, pool, and remote Node/platform, or local with permit), hold bound, and an explicit provenance notice: `output is not recorded; Squeal's stored results are unchanged`.

### D2. Pool-stack placement and daemon lifecycle

`squeal exec` resolves placement from the worktree's `pools.json` stack (`stackFor` in `src/core/runner-host/remote/pools.ts`) and repository policy (`remote.allowed`):

1. **No remote pool configured, or `remote.allowed: false`:** runs locally through the hold + local permit path (D5).
2. **Remote pool in stack, live daemon:** sends `exec-begin` (D3) to the worktree's daemon.
   - If the daemon is dormant (remote machine not yet acquired or woken), `exec-begin` wakes or binds the stack using the pool router.
   - **Interactive `whenFull` rule:** `squeal exec` never waits indefinitely on `whenFull: "wait"`. If a capped remote pool is full, the router tries the next pool in the stack; if none can serve immediately, `exec-begin` returns a prompt refusal naming the full pool(s).
   - When `exec-begin` succeeds on a remote machine, `squeal exec` takes **zero local `PermitPool` permits** (matching row `021-46`, where remote-bound tiers bypass the local CPU pool).
   - If the stack resolves to a `local` pool entry, `exec-begin` answers `{ placement: "local", reason }` and the CLI runs locally through D5.
3. **Dead or unresponsive daemon (or remote unavailable/lost):**
   - **No direct CLI-to-remote bypass.** `lease.ts:126-133` ties shareable machine lease expiry to daemon liveness: once a daemon is dead, its lease expires immediately and another worktree can claim the VM and sweep the tree out from under a running command. Around a wedged daemon, a second CLI holder races `machine-share.ts` idle sleep and exit release.
   - Instead, when the daemon does not answer within `CLI_SOCKET_TIMEOUT_MS` (2 s), is not running, or `exec-begin` reports the remote lost/refused, placement follows the stack's `whenLost` policy:
     - `whenLost: "local"`: runs locally through D5 and prints why the remote was not used.
     - `whenLost: "not-run"`: refuses with exit `125`, naming the daemon or remote state and advising `squeal hold -- <cmd>` if the caller explicitly wants a local held run.
4. **Store write lock (`BUSY_BOUND_MS`, 10 s):** retains `hold.ts:96-104` exit `125` refusal if the command hold record cannot be written. With `017-42` and `018-85` store pruning eliminating multi-second SQLite locks, failing loud avoids silently colliding with a live daemon.

### D3. Daemon socket protocol for remote exec (amends Spec 026 D15.4)

Borrowing a healthy daemon's remote machine requires explicit coordination with `MachineShare` (`src/core/runner-host/remote/machine-share.ts`). During a hold, every validation lane is idle, so without a busy marker the daemon's idle-sleep timer (default 5 min, `machine-share.ts:534-541`) closes the shared SSH `ControlMaster` (`ssh -O exit`), sleeps the machine, and releases the lease mid-command.

Add two daemon socket requests in `src/core/daemon/socket-requests.ts`:

1. **`exec-begin` (`{ type: "exec-begin", token: string }`):**
   - Requires that `token` matches an active `commandHold` entry in `store.sqlite` (so background validation is already held and cancelled).
   - Resolves the configured pool stack without waiting on `whenFull: "wait"`.
   - Registers `token` as an active **busy exec lane** on `MachineShare`, blocking idle sleep and lease release while held and keeping the lease heartbeat alive (Spec 026 D15.4).
   - Syncs `.git` if `capabilities.hasGitRepository` (`refreshGit`), syncs the current working tree to the remote `TreeHost`, and writes the pre-run `dirty` mark (D4).
   - Answers either:
     - `{ ok: true, type: "exec-begin", placement: "remote", machineId, pool, ssh, treeRoot, envPath, nodeVersion, platform }`,
     - `{ ok: true, type: "exec-begin", placement: "local", reason }`, or
     - `{ ok: true, type: "exec-begin", placement: "refused", reason }` (when `whenLost: "not-run"` or pool full with no fallback).
2. **`exec-end` (`{ type: "exec-end", token: string }`):**
   - Triggers an eager remote tree sweep (D4) while still holding the busy lane, clears `dirty` if the sweep succeeded, and unregisters `token` from `MachineShare`.
   - Called before `removeCommandHold` and `{ type: "resume" }`.
3. **Crash recovery for the busy marker:** `MachineShare` checks the `commandHold` entry associated with `token` on each daemon heartbeat and hold prune (`holderGone`, `command-hold.ts:44-47`, and `--max` expiry). If the CLI wrapper and its SSH child both die before sending `exec-end`, the daemon automatically clears the busy marker (leaving `dirty: true` on the remote tree for D4 to sweep at the next attach).
4. **Remote SSH launch:**
   - Spawns `ssh` using the returned `SshTarget` (reusing the daemon's active `ControlMaster` socket).
   - Runs inside `treeRoot` with `PATH` prepended from `envPath` (the remote install's Node and package manager bin directories, `tree-host.ts:111-115, 244-246`), so `<cmd>` sees the same Node and package manager Squeal uses instead of the login shell's default.
   - Forwards `SIGINT`, `SIGTERM`, and `SIGHUP` to the remote process group; passes `-t` only when stdin is a TTY.
   - **Static shared SSH host caveat:** on per-worktree machines (`agent37`, `proxmox`, `command` with `sleepOnIdle`), holding this worktree's daemon isolates the VM completely. On a static `ssh` host shared across multiple worktrees, holding one worktree's daemon does not stop sibling worktrees' remote tiers (which after `021-46` gate only on the remote host's `admitRun()`). Document this explicitly in `SKILL.md` and `squeal exec --help`; remote-side `admitRun()` accounting for static multi-worktree SSH hosts is left as a follow-up if needed.

### D4. Remote tree isolation and crash-safe cleanup (amends Spec 026 D16.4)

Cleanup on exit alone is unsafe: if the CLI is killed (`SIGKILL`) or SSH drops, files created by `<cmd>` (`coverage/`, `test-results/`, generated tests) remain on the remote tree, causing `unsynced` refusals (`lane-proof.ts:17-26`, `tree-host.ts:273-276`) and leaking into remote test listings (`gh-161` class).

Extend `owner.json` (`src/core/runner-host/remote/tree-owner.ts:130-155`) with an optional `dirty?: true` field:

1. **Pre-run mark:** inside `exec-begin`, before returning to the CLI, the remote host writes `dirty: true` to `owner.json` under `owner.lock` while keeping `worktreeId` and `mark` unchanged.
2. **Hold check unchanged:** `holds(root, hold)` (`tree-owner.ts:113-122`) checks `worktreeId` and `mark` and ignores `dirty`, so marking the tree dirty does **not** invalidate the daemon's hold or trigger a `treeTakenError` reconnect on the next Squeal run.
3. **Eager cleanup + crash fallback:**
   - On normal exit (`exec-end`), the host runs `sweep(root, given)` (`tree-owner.ts:162-193`), empties `tmp/` (keeping `KEPT_TMP`), re-checks `files.json` against disk, and clears `dirty` in `owner.json`.
   - If the command or CLI crashed before `exec-end`, `dirty: true` remains in `owner.json`. On the next `tree()` attach (`handOverInTurn`), `dirty === true` triggers the same `sweep(root, given)` and `files.json` reconciliation even though `worktreeId` did not change, then clears `dirty`.
4. **Preserve `installed.json` on exec sweep:** unlike a worktree handover (which deletes `installed.json` whenever `sweep` removes a path, `tree-host.ts:194`), a same-worktree `dirty` sweep **keeps `installed.json`**. `tree-install.ts:77-86` already re-installs if the dependency fingerprint changed, avoiding a full reinstall after every `squeal exec`.
5. **Known limits (documented in help and skill):**
   - Git-ignored local files (`dist/`, `.env`) are never synced (`tree.ts:46-50`, Spec 021 D10); a command needing `dist/` must build it remotely or run locally via `squeal hold`.
   - In-place edits to tracked files are detected by `differing(expected)` (`host.ts:271`) and re-sent automatically on the next Squeal run.
   - Writes inside `node_modules/` are not touched by `sweep()` and persist until a lockfile change or reinstall.

### D5. Host-wide local permits and burst control (amends Spec 001 D11, 011 C10, 021 D18)

Local `squeal exec` and `squeal hold` runs share Squeal's existing host-wide `LockFilePool` (`src/core/capacity/pool.ts`), configured under `capacity` in `~/.config/squeal/config.json` (`src/core/daemon/user-config.ts`). They never claim `pools.json` `local.maxLeases` slots.

1. **Configuration:**
   - Reuses `capacity.hostSlots` (default `CPUs - 1`, capped at CPU count).
   - Optional `capacity.execSlots` (positive integer, capped at `hostSlots`) in `~/.config/squeal/config.json` to bound concurrent local `exec`/`hold` permits if desired; when omitted, shares `hostSlots`.
2. **Permit acquisition and mark identity:**
   - Takes **1 permit** from `LockFilePool` gated by `gatedPermits` (`src/core/capacity/cores.ts:81-101`) as a fast-lane checkpoint.
   - Writes **its own mark file** keyed by the hold token (`pool.mark.exec.<sha256(token)[:16]>`) rather than `pool.mark.<sha(worktreeId)>`, so it never overwrites the worktree daemon's mark.
   - Refreshes the mark with the child process tree's measured CPU cores (`TreeCpu`, `cores.ts:35-43`) on the standard mark interval, and removes the mark file and releases the SQLite lock file on exit (the OS releases the lock file automatically on crash; stale marks expire by TTL).
   - Remote `squeal exec` runs take **0 local permits** and write **no local mark**.
3. **Closing the simultaneous-burst hole:**
   - Today an unmeasured permit counts as 1 core (`cores.ts:67-68`), allowing 8 commands started within the same second (such as `fa50e1d2`) to pass the gate before the first CPU sample.
   - For `exec`/`hold` marks before the first `TreeCpu.read()` sample, the mark records an initial assumed core count: `--cores <n>` (clamped to `[1, hostSlots]`) if provided, otherwise `Math.max(1, Math.floor(hostSlots / 2))`. Once the first real sample arrives, measured cores take over.
4. **Waiting and reporting:**
   - If the gate cannot admit immediately, print one stderr line naming the current marked cores vs `hostSlots` and wait up to `--permit-wait` (default `120s`), polling at the pool cadence (re-printing at most once every 15 s if still waiting).
   - If the deadline expires without a permit, remove the hold record, print the blocking permit holders, and exit `125`. Never block silently.

### D6. Observability: `squeal ps` and `squeal status` (amends Spec 014, aligns with `018-84` and `#365`)

1. **`squeal ps` (`src/core/ps/`):**
   - Reads active `commandHold` entries from each discovered worktree store (`hold.ts:116-128` already stores wrapper and child PIDs) and external permit holders from `LockFilePool`.
   - Adds a `Held commands` section (and matching fields in `squeal ps --json`) showing worktree, command, placement (`local` or `remote <machineId>`), PID, measured CPU/memory (when local), held permit index, and remaining hold bound.
   - Includes local `exec`/`hold` process trees in the host totals and explicitly excludes them from `ps` orphan/leftover flags (`src/core/ps/flags-processes.ts`) so `squeal ps` never recommends killing an active `squeal exec` or `squeal hold`.
2. **`squeal status` (aligned with `018-84` `detail: "agent" | "full"` and `#365`):**
   - Extend `CommandHoldEntry` (`src/core/scheduler/hold-rows.ts`) with `readonly placement?: "local" | "remote"` and optional `readonly remoteMachineId?: string` (recorded at start, never inferred later).
   - Default agent `squeal status` and `status --json` keep only the existing `holds` summary (with placement where recorded); do not add permit-table or process-tree diagnostics to agent status.

### D7. Hooks, adoption telemetry, `squeal start`, and skill text (amends Spec 005 D7/D8, Spec 011 C9)

1. **`005 D8` (`denyWhenCurrent`):** `squeal exec` and `squeal hold` remain **exempt** from test-command denial. The deny hook catches reflexive raw test runs when Squeal already has a current result; `squeal exec` is the explicit opt-out for flake stress loops (`fa50e1d2`) and diagnostics on already-passing tests.
2. **`005 D7` (adoption telemetry):** unwrap `squeal exec ... -- <cmd>` and `squeal hold ... -- <cmd>` in telemetry accounting so evals still record when an agent ran tests manually instead of relying on Squeal's verdicts.
3. **`squeal start` interaction with active holds:** `endCommandHolds` (`hold.ts:155-167`) continues to clear local holds as today. For an active **remote** `exec` hold whose holder is still live (`!holderGone`), `squeal start` preserves the hold (and prints a line saying so) until `exec-end` or `holderGone`, preventing the daemon from running tests in a dirty remote tree concurrently with `<cmd>`.
4. **Skill and `AGENTS.md` guidance:** update `SKILL.md` step 7 and `references/commands.md` across all harness plugins so `squeal exec -- <cmd>` is the documented fallback when Squeal leaves a result unknown, cannot select a file, or an agent needs custom flags or flake stress loops, and `squeal hold -- <cmd>` is documented for local-only held commands.

### D8. Spec amendments and sequencing

Spec 030 amends:

- **Spec 011 C9 (`hold`):** `CommandHoldEntry.placement` / `remoteMachineId`, `squeal start` preserving live remote `exec` holds, shared hold core used by `squeal exec`.
- **Spec 011 C10 / Spec 001 D11 / Spec 021 D18 (capacity):** external CLI permits with separate mark files, initial unmeasured core assumption, optional `capacity.execSlots`, and zero local permits for remote `exec` (aligned with `021-46`).
- **Spec 026 D15.4 and D16.4:** daemon `exec-begin`/`exec-end` busy lane blocking idle sleep and lease release; `owner.json` `dirty` mark swept on next attach while keeping `installed.json`.
- **Spec 014 (`squeal ps`):** held commands and external permits listed and excluded from orphan flags.
- **Spec 005 D7 and D8:** `exec`/`hold` exempt from `denyWhenCurrent`, unwrapped for D7 adoption counting, and documented in `SKILL.md`.

**Sequencing note:** Wave 1 should start after task `d3f0cb7a` Wave B (`021-46`, `018-84`, `018-85`) lands on `main`, so `exec` builds directly on the amended local-permit bypass (`021-46`) and `detail: "agent" | "full"` status split (`018-84`).

### D9. Proposed wave decomposition

| Wave | Proposed rows | Scope |
|---|---|---|
| Wave 1 | `030-01` (permits + burst cores), `030-02` (`owner.json` `dirty` mark + exec sweep) | Disjoint core seams: `src/core/capacity/` + `user-config.ts` (`execSlots`, external mark, initial assumed cores, wait loop) and `src/core/runner-host/remote/tree-owner.ts` + `tree-host.ts` (`dirty` mark ignored by `holds()`, crash-safe sweep keeping `installed.json`). |
| Wave 2 | `030-03` (daemon `exec-begin`/`exec-end` + `MachineShare` busy lane), `030-04` (`squeal exec` + permit-gated `squeal hold` CLI + SSH runner) | Protocol + CLI wiring: socket requests, `MachineShare` busy-lane guard with heartbeat/hold-pruning recovery, SSH launch with remote `envPath` and signal forwarding, `CommandHoldEntry.placement`, `squeal start` remote-hold guard. |
| Wave 3 | `030-05` (`squeal ps` held-command & permit visibility), `030-06` (005 D7 telemetry unwrap + `SKILL.md` / `commands.md` / `HELP`) | Observability, adoption metrics, and harness docs. |
| Wave 4 | `030-07` (loopback `sshd` E2E + crash-recovery + burst-permit proof + live dogfooding) | End-to-end verification of remote exec, `SIGKILL` recovery, 8-way local burst throttling, `whenLost: "not-run"` refusal, and live dogfooding in `lessons.md`. |

## Testing

1. **Unit tests (Node 26 and Node 22.19 floor):**
   - `tree-owner.ts` / `tree-host.ts`: `dirty: true` keeps `holds()` true; normal `exec-end` sweeps extras and clears `dirty`; simulated `SIGKILL` leaves `dirty: true` and the next `tree()` attach sweeps extras, reconciles `files.json`, and preserves `installed.json`.
   - `capacity/`: external mark file does not clobber daemon mark; 8 concurrent local `exec` starts within one window are throttled by initial assumed cores (`hostSlots / 2`) and `--cores <n>`; `--permit-wait` timeout cleans up hold and exits `125`; OS releases lock file on `SIGKILL`.
   - `MachineShare` / `socket-requests.ts`: `exec-begin` blocks idle sleep past `idleSleepMinutes`; `exec-end` re-enables idle sleep; dead CLI process causes daemon heartbeat to clear busy lane and prune hold; `whenFull: "wait"` never blocks interactive `exec-begin`.
   - `squeal ps`: renders active `exec`/`hold` rows and external permits, includes local CPU/RAM in totals, and never flags them as leftovers.
   - `005`: `denyWhenCurrent` exempts `squeal exec -- vitest run` and `squeal hold -- vitest run`; D7 telemetry counts them as manual test runs.
2. **Integration and loopback `sshd` E2E:**
   - Remote `squeal exec -- node -v` runs on loopback `sshd` with the remote install's `PATH`, streams stdout/stderr, returns child exit code, stores zero results in `store.sqlite`, and leaves subsequent Squeal runs clean after creating untracked files.
   - Dead daemon under `whenLost: "not-run"` exits `125` naming `squeal hold`; dead daemon under `whenLost: "local"` runs locally with permits.
   - `squeal start` during a live remote `exec` preserves the hold until exit.
3. **Live dogfooding (`lessons.md`):**
   - Run an 8x parallel `-t` flake loop through `squeal exec` on a remote-configured repo and confirm host CPU stays flat, daemon stays held during the run, and the next Squeal validation pass succeeds without `unsynced` refusals.

## Open questions

1. **`capacity.execSlots` knob:** include optional `capacity.execSlots` in `~/.config/squeal/config.json` in v1, or share `capacity.hostSlots` only until real host usage shows a need for a separate ceiling? Owner: human.
2. **Permit wait and burst defaults:** confirm default `--permit-wait` (`120s`) and default unmeasured assumed cores (`Math.max(1, Math.floor(hostSlots / 2))`). Owner: human.
3. **`squeal start` during live remote `exec`:** confirm `squeal start` preserves a live remote `exec` hold (unlike local holds) so restarting a daemon cannot run tests concurrently inside a dirty remote tree. Owner: human.

## References

- Product vision and decision filter: `docs/vision.md`
- Related specs: `docs/specifications/005-agent-adoption/spec.md` (D7, D8), `docs/specifications/011-core/spec.md` (C9, C10), `docs/specifications/014-ps/spec.md`, `docs/specifications/018-ci-and-shared-results/spec.md` (D5, `018-84`, `018-85`), `docs/specifications/021-remote-store-and-execution/spec.md` (D10, D18, `021-46`), `docs/specifications/026-tiered-and-cloud-execution/spec.md` (D15, D16, D20, D30), `docs/specifications/029-proxmox-remote-provider/spec.md`
- Motivating audits and issues: Squawk task `b2557d18`, Squeal task `db598f09`, Opus 5.5 verification task `222a24ea`, Squeal task `d3f0cb7a`, GitHub issues `#161`, `#365`
