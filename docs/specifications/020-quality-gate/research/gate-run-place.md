# Where `squeal code --base` runs its test files in this repository, and why (row `gate-run-place`)

Researcher, 2026-12-01. Brief: `gate-run-place-brief.md`. Source at `818113d849` (main, 0.1.706). Read-only: the two stores under the Git common directory's `squeal` folder (`node:sqlite`, `readOnly: true`; every query under 10 s, one-minute load 3.7 to 7.3 on 16 CPUs while they ran), its `runs/` and `logs/` folders, the non-secret settings of the user-local `remote.json`, and agent session records on this host (counts only). No test, no gate run, no daemon contact. Probes: `probes/gate-run-place/` (README there).

This file proposes; it does not decide.

**Correction, 2026-12-01 (coordinator 0b48821d, read in source code at `4dfe7805dd`).** This file says below, in findings 1 and 2 and in option A, that `squeal proof` and `status --at --run` skip the stores while coverage is off, as the gate does. That is wrong for `squeal proof`. Proof looks up stored results itself, by key, before it runs anything (`inCheckout`, `found` and `resultsAt` in `src/core/commit/at-keys-checkout.ts`), and that lookup does not read the coverage setting; its green side may also be answered by a commit daemon. Coverage off changes only what proof keeps: the runs its child makes are not stored (`runGateFiles` under `resolveStored`), so a second proof of the same sides runs them again (`test/cli/proof-review.test.ts`, "B1, coverage off": `runs` is 2 in both calls), and proof's report already says so per file: "run by this command, not stored (the gate keeps a result only with coverage on)". `status --at --run` no longer uses that child (`status-at-run-child.ts`). The statements about `squeal code --base` stand, and so do the counts.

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

## Addendum, 2026-12-01: which squeal code

Researcher, 2026-12-01, topic A of `gate-cpu-brief.md`. Source at `a345f2b205` (0.1.709). Read-only on this host: `/proc`, the `logs/` folder and `code.sqlite` (`readOnly: true`, each query under 1 s) under each clone's `squeal` folder, `bench/results/`, and agent session records (counts and seconds only). No test, no gate run, no daemon contact. Probes added under `probes/gate-run-place/`: `store-code-log.mjs`, `code-invocations.mjs`, `cpu-sample.mjs`.

**Answer.** On the records, no `squeal code` command is the heavy one, and the gate is not. Since 2026-11-21 agents on this host ran `squeal code --base` twice (6.5 s here, 106 s in another repository) and the plain report 99 times for 693 wall seconds in all (about 12 minutes), most of it waiting (inferred from the 50 ms poll). `squeal proof` ran 171 times for 71 minutes of wall time, 169 of them in another repository, and it runs tests on this host. The largest steady CPU is the daemons' own: in four samples of 20 to 60 s today the daemons used 1.9 to 3.0 cores, 64 to 73% of it on their main threads (in the three samples that split threads), with every test of this repository on the remote and no `squeal code` process alive. The daemon's code pass runs on that main thread, so it is a candidate; the records cannot split it from the rest of the daemon's work. What would tell: a CPU profile of one busy daemon of this repository (as `54a0100a9b` took), on boat.dev or with the human's consent here, or the process list at the moment the human sees the load (`cpu-sample.mjs` gives it by role in 20 s).

### A1. What carries "code" in a process name or line

`comm` (what `top` shows by default) is `node-MainThread` for every Node process of Squeal on this host (Node 26 names its main thread); `top -c`, `ps` and `squeal ps` show the command line. **Read in source code** unless tagged; the `/proc` reads are **verified by experiment**.

| What | Process and command line | Runs tests here? |
|---|---|---|
| Plain report: `squeal code [<path>...] [--changed \| --told] [--json]` (`src/cli/code.ts`) | One short CLI process, `node <plugin>/dist/cli/squeal.mjs code ...`; no label. With paths it waits for the code pass over a pending file, reading the code store every 50 ms (`CODE_POLL_MS`), so its wall time is mostly waiting | No |
| The gate: `squeal code --base <ref>` | The CLI process, `... code --base <ref>`; with `--json` a second, detached process with the same arguments (`code-gate-relaunch.ts:137`). Vitest runs inside it (`createVitest`, `runners/vitest/adapter.ts:257`), its workers as its children; node:test children carry the label `squeal <project> node-test @<id8>` (`runners/node-test/run/run.ts:163`) | Yes: every selected file, coverage off (main finding, Q2) |
| `squeal proof`, `squeal status --at <ref> --run` | The CLI, then a child `... status --at <commit>` in a temporary checkout (`status-at-run-child.ts:185`); "code" is not in either line | Yes, through the gate's engine |
| The daemon's code pass (complexity; coverage mapping when coverage is on) | No process of its own: it runs inside the daemon (`code/pass/index.ts`: "It runs in the daemon process"), on the main thread, with coverage mapping in a worker thread (`coverage/mapper.ts:203`; thread name `WorkerThread`). The daemon's line starts with its label `squeal <project> daemon @<id8>` (`daemon/ensure.ts:287`); "code" is not in it | No |
| The code store process (spec 021 D22) | `squeal <project> store ... store-process <common dir> --store code` (`store-process/spawn.ts:42`), one per clone, detached. **The only long-lived Squeal process whose command line ends in "code"**; `squeal ps` lists it as `<pid>  code.sqlite of <common dir>` under "Store processes" (`ps/store-processes.ts:42`). It writes the code pass's results and coverage records | No |
| Hooks | `node <plugin>/dist/<hook>.mjs`; the text "squeal code lists them" is a hook message, read from the code store | No |
| The cockpit | Not determined: this research has no read of what the cockpit renders. An agent's tool call `squeal code ...` appears in its task's transcript | |

### A2. How often each ran since 2026-11-21

**Logs.** `logs/cli-<worktree>.log` records only `squeal status` (including `status --at`) calls slower than 5 s (`SLOW_CALL_MS = 5_000`, `core/status/call-timing.ts:12`; written by `timedStatus`, which wraps `status` alone, `cli/main.ts:439`). It never records `squeal code` or `proof`. This repository: 210 lines, all `status --wait`; another repository: 235 lines, 13 of them `status --at`. **Verified by experiment.**

**Session records** (`code-invocations.mjs`; Squawk task records, the widest source; Claude Code's own records give the same or fewer, at most 8 fewer per kind). Invocations, with each tool call's wall seconds from call to result (an upper bound: a call may chain other commands). **Verified by experiment.**

| Kind | This repository | Another repository on this host | Wall s, all: median, p90, max, sum |
|---|---|---|---|
| `squeal code --base` | 1 (2026-11-21) | 1 (2026-11-27) | 6.5 and 106; sum 113 |
| `squeal code` bare | 3 | 49 | 1.5, 24, 35; sum 348 |
| `squeal code <path>...` | 25 | 15 | 1.1 to 1.8, 10 to 18, 62; sum 226 |
| `squeal code --told` | 3 | 4 | 2.7 here, 40 elsewhere; max 64; sum 119 |
| `squeal code --changed` | 0 | 0 | |
| `squeal proof` | 2 | 169 | 5.1, 92, 300; sum 4,265 |
| `squeal status --at ... --run` | 0 | 2 | 16; sum 17 |

Per day, every kind of `squeal code` together: 0 to 7 a day here (32 in 11 days), 1 to 13 a day in another repository (69 in 11 days); `squeal proof` 0 to 2 a day here, 0 to 29 a day elsewhere (29 on 2026-11-26, 28 on 2026-11-30 and 2026-12-01). The day table is in the probe's output; it is not committed (it is derived from session records).

### A3. What each costs

| What | Cost on record | Tag |
|---|---|---|
| Plain report | 693 wall s in 11 days over 99 calls; median 1.1 to 1.5 s. No CPU figure: no log times it and no benchmark cell runs it | verified by experiment (records); CPU not determined |
| Gate | 2 runs, 113 wall s; the CPU order from row 020-38 stands (15 Vitest workers for about 3 to 4 minutes a run) | verified by experiment; CPU inferred |
| `squeal proof` | 4,265 wall s in 171 runs; runs tests here with the gate's engine. No CPU figure on record | verified by experiment (records); CPU not determined |
| Code store process ("edit" writes are the code pass's, `code/pass/index.ts:182`; "record" writes coverage) | From `logs/store-code.log`, writer busy seconds per day: this repository 38 to 328 s of edit writes (busiest minute 6.5 to 20.5 s), record writes 0 after 2026-11-21 except 21 s on 2026-11-29 (663 s on 2026-11-20, coverage on); another repository 102 to 376 s. Lifetime CPU of this repository's live store process: 96 s in 89 minutes (1.8% of a core), 85% on its writer thread | verified by experiment |
| The code pass's counting | `code.sqlite` `counts`: newly counted file versions per day, 79 to 1,885 (1,885 on 2026-11-30); counts are shared by blob across worktrees. No duration is stored | verified by experiment |
| The daemon's code pass, CPU | Not determined: no log line times it, and the daemon's CPU is not split by step anywhere. The bench cells measure the whole daemon with coverage and complexity on, on a synthetic project: CPU per edit 0.3 to 2.7 s, code store process 0.8 to 3.2 s per session (`bench/results/2026-12-01-0.1.702-vs-0.1.703-default-AMD-EPYC/scorecard.md`) | read in benchmark results |
| The daemons, all | `cpu-sample.mjs`, four samples of 20 to 60 s from 11:29 to 11:32 UTC, load 10 to 16 on 16 CPUs: Squeal daemons (with their children) 2.9, 1.9, 3.0 and 2.3 cores; their main threads 1.9, not read, 2.2 and 1.6 cores; the code store process 0 to 0.003 cores; no `squeal code`, `proof` or `status --at` process alive. In the 60 s sample this repository's daemons used 2.1 cores (main threads 1.45), with all tests on the remote. The sample misses processes that start and end between its two reads | verified by experiment |

### A4. Verdict

Not the gate: two runs on the whole host in eleven days. Not the plain report: about 100 calls, 693 wall seconds, mostly waiting on the code store at a 50 ms poll. `squeal proof` is the only `squeal` command agents run often that runs tests on this host (171 runs, 71 wall minutes, up to 5 minutes each; CPU not on record), nearly all in another repository; it does not carry "code" in its process line. The steady CPU on this host is the daemons' main threads, 1.6 to 2.2 cores in the samples, while their tests run remotely; whether the code pass is a large part of that is not determined. If the human saw "code" in a process line, the likeliest is the code store process (`... store-process <common dir> --store code`, `code.sqlite of ...` in `squeal ps`), which is long-lived but small (under 2% of a core on average, at most about a third of a core in its busiest minute). What would decide it: a 20 s CPU profile of one busy daemon of this repository, split by step, taken on boat.dev or here with consent; and `cpu-sample.mjs` run at the moment the load is seen.
