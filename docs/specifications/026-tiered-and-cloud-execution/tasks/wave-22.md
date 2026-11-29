# Spec 026 Wave 22: Slice 2, waiting for a lease, slot trees, proof and docs (rows `026-54` to `026-57`)

Slice 2 (spec Part 4). Waves 20 and 21 are below you: `pools.ts`, `slot-lease.ts`, the pool router (`remote/pool-router.ts`: `createPoolRouter`, its `walkOnce` and `tryRemote`; `daemon-lane.ts` `poolRemote`, `PoolContext`; `summary.ts` `stackSummaryLine`, `StackState`), the prune and `remote list` by pool. Four workers on disjoint seams.

All: read `docs/vision.md` principles 2 and 3, spec 026 D14, Part 4 and the 2026-11-29 entries of `status.md`. Do not edit `docs/`. Do not run `pnpm run build` and do not commit `plugins/*/dist`. No key-format change. Test first. A direct `vitest` run gets explicit test paths and a timeout. Ask me before you edit a file you do not own. Finish with lint, typecheck, `squeal status --wait 60000 <changed paths>`, and list the decisions the spec did not settle and every exported name you added.

## W1: row `026-54`, `whenFull: "wait"`. Shape: **slice**. Use /worker. Harder row.

**Outcome.** With every pool full and `whenFull: "wait"` (the default), nothing blocks: the remote reads dormant with the lease wait named, requests answer at once, and the owed work runs when a lease is claimed (D21.3, D21.4).

**Seam.** `pool-router.ts` `walkOnce`, the no-pool branch (`state = { kind: "none", whenFull }`, where `"wait"` is `"not-run"` today), and the `whenLost` mapping in `tryRemote` for a full pool at a later reach (D20.8): first edit, a `"wait"` state whose summary is `stack dormant: waiting for lease: local 2/2, lan-1 2/2, ...` (`summary.ts` `stackSummaryLine`; it must match `remoteDormant`'s `^\S+ dormant: `). Then a retry timer (unref'd, aborted by `beginExit`) that reads the registry without the lock every few seconds and walks again when a pool shows room, an unavailable pool no sooner than a minute later. When a walk binds, a new `DaemonRemoteOptions.onBound` runs; `daemon.ts` wires it to the scheduler as `onRecovered` is wired, and the scheduler runs the owed wake (`scheduler.ts` `#wakeDormant`, `#wakeLater(ALL_RUNNERS)`, `#owesKeying`). No call waits for a lease inside `testFiles()`, `environment()` or `#wakeKeying`. Requests while waiting (D21.4): `status --wait <path>` (`#namedWake` path, `cli/wait/listing.ts`), `squeal run`, and Stop (`nudge`, `stopRunners`) answer at once and name the wait; the unlisted line (`remote-status.ts` `unlistedText`, `DORMANT_UNLISTED`) says a lease is awaited, not "starts on first code edit".

**Owns:** `src/core/runner-host/remote/{pool-router,summary,dormant}.ts`, `src/core/status/remote-status.ts`, `src/core/scheduler/**`, `src/cli/wait/**`, in `daemon-lane.ts` only `DaemonRemoteOptions` (`onBound`) and in `daemon.ts` only its wiring; their tests. Leave alone: `machine-share.ts`, `provider.ts`, `connect.ts`, `tree-owner.ts`, `providers/**` (W2), `test/e2e/**` (W3), `plugins/**` (W4).

**Done when** tests show: all pools full under `"wait"`: `testFiles()`, `environment()` and a wake return without waiting, no local runner host starts, the summary reads dormant with each pool's count, a listing wait settles at once, `status --wait <path>` and Stop answer from stored results and name the wait; another worktree's exit frees a lease: the timer's walk binds within its period and the owed work runs without a new edit; an unreachable pool is not tried again within a minute; `beginExit` during the wait leaves no timer and no slot; `"local"` and `"not-run"` unchanged; a bound agent37 daemon whose pool is full at a later reach leaves the files not run and runs them once a lease is claimed. Benchmark cells: the daemon start and hook cells (the coordinator runs them): the scheduler changes.

## W2: row `026-55`, one remote tree per slot on a capped `ssh` pool. Shape: **slice**. Use /worker.

**Outcome.** On an `ssh` pool with `maxLeases`, each lease uses its own remote tree, `trees/repo-<hash>-slot-<slotIndex>`, cleaned when another worktree takes the slot (D22).

**Seam.** `connect.ts` `treeDir` and `repositoryTreeDir` (a provider's `places.tree` wins): first edit, a `slotTreeDir(cache, repositoryKey, slotIndex)` beside them, and `providers/ssh.ts` `acquire` setting `places.tree` from a new `MachineRequest.slotIndex` (`provider.ts`). The index is the one of the daemon's slot record, known once the router claimed it: carry it from the pool's slot (`CarriedSlot`, `PoolContext.slot`) to the request in `daemon-lane.ts` `poolRemote`'s request block or `machine-share.ts` at the acquire. `tree-owner.ts`: the owner file and `clean: true` on a worktree switch apply to a slot tree (D16.4), and D16.1's removal of other `trees/*` directories must never run for one: its siblings are other slots in use.

**Owns:** `src/core/runner-host/remote/{connect,tree-owner,machine-share,provider}.ts`, `providers/ssh.ts`, in `daemon-lane.ts` only the request block of `poolRemote`; their tests. Leave alone: `pool-router.ts`, `summary.ts`, `scheduler/**` (W1), `test/e2e/**` (W3). If the router must hand you the index, ask me: W1 owns it.

**Done when** tests show: two worktrees bound to one capped `ssh` pool use `...-slot-0` and `...-slot-1`; a third worktree that takes a freed slot gets `clean: true` and the first's leftover files are gone, `node_modules` and `.git` kept; a worktree that takes its own slot again does not clean; no sibling slot tree is removed at an attach; an `ssh` pool with no `maxLeases` and a legacy `{ target }` entry keep the per-worktree directory byte for byte; agent37 and `command` trees unchanged. Benchmark cells: none.

## W3: row `026-56`, Slice 2 end-to-end tests. Shape: **finish** (proof). Use /worker.

**Outcome.** Real daemons, started the way the product ships, prove the Slice 2 goals over the mock Agent37 API and a local ssh stand-in.

**Seam.** `test/e2e/spec-026-slice1-fixture.ts` and `spec-026-agent37-world.ts` (the Slice 1 pattern): first edit, a `spec-026-slice2-fixture.ts` that writes a stacked `remote.json`. Cases: (1) two worktrees race for the last lease of a pool: one binds it, the other the next pool; (2) the cloud pool's API answers 503, and separately its connect times out: the next pool binds, no slot record is left; (3) a failing `remote.setup` on the first pool binds it and does not spill; (4) a dormant stack with a Jest project makes no provider call until a code edit, through the composite runner under `planning: "remote"` (the route that leaked on 0.1.670; row 026-51's worker found the bare scheduler start does not show it); (5) a daemon bound to `local` keeps its slot while idle and frees it at exit; (6) a 0.1.670 writer (the frozen `test/runner-host/remote/registry-0.1.670.ts`) rewrites the registry beside live slot and pooled records, and the new daemon still holds its lease; (7) an old `remote.json` with no `pools` behaves as before. A defect you find is reported, not fixed outside your files.

**Owns:** `test/e2e/spec-026-slice2*.ts`. Leave alone: all `src/`.

**Done when** the cases pass alone and together on Node 22 and 26, listed in `test/version-sensitive.txt` only if they need it (ask me), with no real home, ssh key or cloud credential read.

## W4: row `026-57`, the skill's policy reference documents pools. Shape: **slice**. Use /worker.

**Outcome.** An agent or user reading the skill can configure pools and predict what happens.

**Seam.** `plugins/claude-code/skills/squeal/references/policy.md`, the `remote.json` section (about line 73): first edit, a short part on `pools`, a stacked entry (`stack`, `start`, `whenFull`), `maxLeases`, with one example. Say: a session that owes no test work holds no lease; the first pool with a free lease is used; a lease on `local` or an `ssh` pool is held until the daemon exits (30 minutes after its last use by default); what each `whenFull` value does; that a failing setup does not spill; that an older Squeal ignores a stacked entry and runs here. Plain sentences, no internals. Keep the four copies identical (`plugins/{claude-code,antigravity,codex-runtime,pi}/skills/squeal/references/policy.md`).

**Owns:** those four files and any test that pins their text. **Done when** the four copies are identical and the skill and bundle tests that read them pass.
