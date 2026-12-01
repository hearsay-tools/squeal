# Where `squeal code --base` runs its test files in this repository, and why (row `gate-run-place`)

Researcher, 2026-12-01. Brief: `gate-run-place-brief.md`. Source at `818113d849` (main, 0.1.706). Read-only: the two stores under the Git common directory's `squeal` folder (`node:sqlite`, `readOnly: true`; every query under 10 s, one-minute load 3.7 to 7.3 on 16 CPUs while they ran), its `runs/` and `logs/` folders, the non-secret settings of the user-local `remote.json`, and agent session records on this host (counts only). No test, no gate run, no daemon contact. Probes: `probes/gate-run-place/` (README there).

This file proposes; it does not decide.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | What recent gate runs did | **No gate run against this repository is on record since 2026-11-14.** The store holds 0 results kept by a gate (0 of 2,091,531 rows have a `gate-` run id) and 0 kept gate logs; `logs/cli-*.log` hold only slow `status` calls; session records hold 11 matches of `squeal code --base` since 2026-11-14, and all 11 are mentions (grep patterns, heredocs, source listings) or runs in scratch repositories. No per-run table can be filled. | verified by experiment (store queries, record scan) |
| 2 | Why each file ran | **One cause for every file, (e) other: the gate does not open the stores at all in this repository.** `storedFiles` returns `null` when the worktree's policy has coverage off, and `squeal.config.json` sets `coverage.enabled: false` since `54a0100a9b` (2026-11-21). So every selected file runs here and none is kept. (b) "a result under another environment key" is 0: the remote keys under the same machine as the host. | read in source code; (b) verified by experiment (store, daemon logs) |
| 3 | Can the gate read a result the remote's run stored? | **Only when the worktree's coverage is on and the daemon stored a coverage record at the key.** The keys agree today: remote and host are both linux/x64, Node v26.13.0, so the daemon's `remote-key` key is the host's key. In this repository today: **no**, because coverage is off (the gate does not look) and the daemon stores no coverage record (0 of 300 sampled keys have one, though 297 of 300 have results). | read in source code; verified by experiment (store sample, daemon logs) |
| 4 | The CPU | A gate run uses one Vitest of 15 workers here (`availableParallelism() - 1` on 16 CPUs) plus `runner.tierSize` node:test processes, for the whole selection. The last measured gate runs in this repository (row 020-38, 0.1.451): 160 Vitest files, 142 to 188 s runner time, 202 to 251 s wall, on a loaded host. No source records CPU seconds. The daemon for the same edit runs **no** test here: every lane and runner goes to the remote, except two `alwaysLocal` globs. | read in source code; times from `no-daemon-reuse.md` (verified by experiment there) |
| 5 | Container entries | **Confirmed, with one correction.** `openRunners` and `daemonAdapters` open Vitest and each `policy.nodeTest` entry and never read `container`: a node:test entry with `container` runs on the host and is keyed in the host's space. Correction: only node:test and pytest entries have `container` (Jest entries have no such key). The gate opens neither Jest nor pytest: their files are never selected, with or without `container`, and a JS/TS function only a Jest file loads reads `incomplete` ("no test Squeal runs loads its file"). | read in source code |

## Findings

### 1. The runs on record

| Source | What it holds for gate runs in this repository | Tag |
|---|---|---|
| `store.sqlite` `results`, `run_id LIKE 'gate-%'` (the keeper's run id, `keep.ts:189`) | 0 rows of 2,091,531 (oldest 2026-10-13). No rows at all are dated 2026-11-18 to 2026-11-23, so gate keeps before 2026-11-21 may have been dropped with the rest; after it, coverage off keeps none (Q2). | verified by experiment |
| `store.sqlite` `runs`, `id LIKE 'gate-%'` (a kept gate log, `run-log.ts`) | 0 rows; `runs/` holds no `gate-*` folder | verified by experiment |
| `logs/cli-*.log` (87 files) | slow `status --wait` calls only; no gate line | verified by experiment |
| Session records since 2026-11-14 (Claude Code and Squawk, this repository's worktrees), `invocations.mjs`, `gate-runs.mjs` | 11 matches; each read by hand for its shape only: none is a gate run in this repository with a report. Since 2026-11-21, `squeal proof` 7 at most and `status --at --run` 0. | verified by experiment |
| Same, the other repositories on this host since 2026-11-21 | `squeal code --base` 2 matches, `squeal proof` 171 to 317, `status --at ... --run` 2 to 3. A range: Squawk's records and Claude Code's overlap for Claude sessions; each count is an upper bound, since a pattern that names a command counts | verified by experiment |

The totals and the median the brief asks for do not exist: there are no runs to add up. The heavy local work agents start with the gate's engine is `squeal proof` (and `status --at --run`): both run `runGateFiles` in a child of the CLI (`status-at-run-child.ts:95`), through the same `collectWithStores`, on this host, with no remote. **Inferred:** the CPU the human saw is that engine under `proof`, or gate runs in another repository, not `squeal code --base` in this one.

### 2. Why a selected file runs here

**Read in source code** (`src/core/code/gate/with-stores.ts:229`, `storedFiles`): `if (!coverageOn(worktree)) return null;`, where `coverageOn` is `coverage.enabled && complexity.enabled` (`coverage/runtime.ts:57`). The comment there gives the reason: with coverage off "no daemon here stores a record and the gate's runs are not its runs". With `null`, `collectWithStores` has no stores source and no keeper: every selected file runs, nothing is kept, and the gate prints no line about the stores. `squeal.config.json` turned coverage off on 2026-11-21 (`54a0100a9b`: the daemon's coverage step used about 42% of a busy daemon's main thread). The same applies to `proof` and `status --at --run`, which reach the stores through `collectWithStores` too (`session-run.ts:153`).

So the cause counts, for any gate run here since 2026-11-21: (a) 0, (b) 0, (c) 0 as a cause of running here (a changed input still changes the key, but no lookup happens), (d) 0, (e) all selected files, "the stores are not opened because coverage is off". A sample of 100 files across runs could not be drawn: no run is on record.

**What the lookup would find if it were opened** (verified by experiment, `keys-covered.mjs`): of 300 current keys held by the 9 live daemons of this repository, 297 have results at that exact key and **0** have a coverage record. `evidenceAt` (`stored.ts`) needs both. So turning only the gate's lookup on would still run every file.

### 3. The remote's key and the gate's key

- **The settings** (read, non-secret only): this repository's entry names one VM provider (4 vCPU), `lanes: "all"`, `runners: "all"`, `whenLost: "not-run"`, no `pools`, no `environmentMode`, no `listWhenDormant`. Unset, `environmentMode` defaults to `"remote-key"` (`settings.ts:116`, `LANE_DEFAULTS`); `listWhenDormant` to `true`. Lanes including `edit` default `coverage` to `"remote"` (`settings.ts`, `tiersOf`).
- **The daemon's key** (read in source code): under `remote-key`, `setEnvironments` keys each project under `onMachine(own, environment.core)` (`keying.ts:350`): only `nodeVersion`, `platform` and `arch` change. `keyForCore` returns the worktree's own key when `sameMachine(keyed, core)` (`keying.ts:405`).
- **The gate's key** (read in source code): `openDaemonKeying` takes the adapters' environments with no remote core (`daemon-keying.ts`), so the core is the CLI process's: `process.version`, its platform and arch (`keys/environment.ts:45`). The `squeal` launcher runs the `node` on `PATH`; here v26.13.0.
- **The machines** (verified by experiment): the daemon logs read `remote ... (linux/x64, Node v26.13.0); results keyed to remote environment` (92 status lines in the 40 newest daemon logs; no other machine named). All 34 environment descriptors in the store are linux/x64; every one since 2026-11-11 is Node v26.13.0. No descriptor for another machine exists, so no result sits under another machine's key.

Answer: equal keys today, so yes in principle; no in practice, for the coverage reasons in Q2. A user whose remote runs another Node, platform or arch (allowed under `remote-key` when the project's Node pin allows it, `nodeRefusal`) would get (b) for every file: the daemon stores under the remote machine's key, the gate looks under the host's. Not measured here: no such remote exists on this host.

### 4. CPU

**Read in source code:** the gate runs Vitest at Vitest's own width, `max(1, availableParallelism() - 1)` (`chunks.ts:42`), 15 on this host, and node:test entries `runner.tierSize` at once (`collect.ts:229`); the runners go at the same time (D18). **From `no-daemon-reuse.md` (row 020-38, verified by experiment there, 0.1.451, loaded host):** one changed function in `src/core/code/gate/estimate.ts` selected 160 Vitest files; a run with nothing stored took 187.6 s runner time and 251.4 s wall; 202 to 216 s in the other runs that ran every file; 24.1 s when all 160 were read from the stores. No log or store gives CPU seconds; 15 busy workers for about 3 to 4 minutes is the **inferred** order. **The daemon for the same edit:** `lanes` and `runners` `"all"` send every tier to the remote (`alwaysLocal`: `test/ps/proc-live.test.ts`, `test/harness/**/latency.test.ts`), and `whenLost: "not-run"` keeps them off the host when the remote is lost: zero local test CPU. A second gate on the same bytes runs everything again, since nothing is kept.

### 5. Container, Jest and pytest entries

**Read in source code:** `openRunners` (`runners.ts`) opens Vitest when `runsVitest`, then one adapter per `policy.nodeTest` entry; `daemonAdapters` (`code-gate-runners.ts`) the same; neither reads `project.container`. The daemon wraps a `container` entry in `createContainerGuardRunner` ("a container project never runs here or remotely", `process-runners.ts:87`), and `ci export` keys it in the container's space (`containerKeyOf`, `ci-export.ts:230`). `container` is a key of `NodeTestProject` and `PytestProject` only (`types/policy.ts`); `JestProject` has none. The gate has no Jest or pytest adapter (`GateAdapters` lists `vitest` and `nodeTest`), so their files are never selected; a changed JS/TS function whose only loaders are Jest files gets the gap `no-loader` (`rule.ts:114`) and reads `incomplete`.

## What a user sees

Each example line is in a format the code prints today; paths and numbers are examples.

1. **This repository today (coverage off, remote on).** Every selected file runs here, at 15 Vitest workers, while the daemon runs nothing here. No line says why the stores were not read. One line per slow file, for example `squeal code: Vitest is still running test/core/keys.test.ts after 10 s (no stored duration); 11 s of the 600 s budget used`. A second gate on the same bytes runs everything again.
2. **Coverage on, remote on the same machine as the host.** Files the remote ran with coverage are read: `squeal code: 160 of 160 selected test files read from the stores`. Only changed closures run here.
3. **Coverage on, remote on another Node, platform or arch.** No line about the stores: every file runs here, because the daemon's results sit under the remote's machine key.
4. **A node:test entry with `container`.** Its files run on the host, outside the container, under the host's key; no line says so.

## Options for the remote case

Not a design; what each would change and roughly cost.

| Option | What a user sees | Cost to build |
|---|---|---|
| A. Unchanged | Case 1 for every gate and `proof` here; case 3 for users with a different remote machine. | None. Host CPU stays. |
| B. Say it | One line when the stores are not read, for example "the stores were not read: coverage is off in squeal.config.json, so every selected file runs here". CPU unchanged. | Small: a note in `storedFiles`; one test. |
| C. Coverage back on in this repository | Case 2 once the remote has run the files with coverage. A repository-local choice. | Config only. Unknown: how much of the 42% daemon cost remains when coverage is taken on the remote (`coverage: "remote"`); measure on boat.dev before. |
| D. The gate also looks under the remote's machine key | Case 3 becomes case 2 for users whose remote differs. No change here (the machines are equal). | Small to medium: the remote's core is recorded per lane (`dormant-line`, `remote-key` logs); `keyForCore` already computes such a key. Needs a spec line on whether a result from another machine may pass a gate. |
| E. The gate keeps its runs under a key of its own when coverage is off | A second gate on the same bytes runs nothing (24 s against about 200 s in row 020-38). First runs unchanged. | Medium: a coverage-on marker in the key exists (D12.5); the keeper and the "not its runs" rule change. |
| F. The gate sends its runs to the remote (through the serving daemon or a lane of its own) | Host CPU near zero, like the daemon's; the budget then includes upload and queue time; with `whenLost: "not-run"` a lost remote makes the gate `incomplete`. | Large: the gate runs with no daemon by design (D1); placement, leases and coverage transfer of spec 026 come in. |

## Open questions

1. Where the CPU the human saw came from. The records point at `squeal proof` (at least 171 runs on this host since 2026-11-21, nearly all outside this repository) or gate runs in another repository, not at `squeal code --base` here. Deciding it needs the process list at the moment, or a gate run here measured on boat.dev (the coordinator's call).
2. Gate keeps before 2026-11-21: none survive, and results dated 2026-11-18 to 2026-11-23 are missing altogether; why they were dropped is not determined.
3. What option C costs locally with `coverage: "remote"`: not measured.

## Sources

- Code at `818113d849`: `src/core/code/gate/with-stores.ts`, `stored.ts`, `keep.ts`, `run-log.ts`, `runners.ts`, `chunks.ts`, `collect.ts`, `rule.ts`, `session-run.ts`; `src/cli/code-gate-runners.ts`, `status-at-run-child.ts`, `proof-run.ts`; `src/core/scheduler/daemon-keying.ts`, `keying.ts`; `src/core/runner-host/remote/remote-key.ts`, `settings.ts`, `pools.ts`; `src/core/daemon/process-runners.ts`; `src/cli/ci-export.ts`; `src/core/code/coverage/runtime.ts`; `src/core/keys/environment.ts`; `src/core/types/policy.ts`.
- Config: `squeal.config.json`; commit `54a0100a9b`.
- Specs: 020 D11.7, D17.3, D18; 026 D10; 027 D4.2.
- Prior measurement: `research/no-daemon-reuse.md` (row 020-38).
- Stores and logs under `<git-common-dir>/squeal/`: `store.sqlite` (`results`, `runs`, `environments`, `test_file_keys`, `worktrees`), `code.sqlite` (`coverage`), `logs/daemon-*.log`, `logs/cli-*.log`, `runs/`.
- Probes: `probes/gate-run-place/`.
