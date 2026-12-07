# 015 The code squeals: dogfooding lessons

## Wave 34 proof: squeal impact v3 (row 015-138)

Worker 8aec7bc2, 2026-12-07, 16:39Z to 17:00Z. Read only. Squeal source: branch `cez/8aec7bc2` at `e9cdfbaa1` (015-134 to 015-136 on it), run from `src/` with the main checkout's `tsx`; nothing built. Store copies (`store.sqlite*`, `code.sqlite*` with `-wal` and `-shm`) taken 16:40Z from `~/projects/squeal/.git/squeal/` and `~/projects/cezar/.git/squeal/` into `/tmp/proof-015-138/`, removed at the end; no live store or daemon opened. Worktrees read for bytes and id only, the same two as 015-133: squeal `282d7e4d` (now at `c0e5feefa`), cezar `27aa2cc4` at `59a5983f4`. Host: 16 vCPUs, one-minute load 2.9 to 5.8 in every run.

**Probe.** A throwaway script did what `src/cli/reach.ts` does: `parseImpactArgs`, `cutSpecOf`, the store opened read only as `status/open.ts` opens it, `openExistingCodeStore`, `readSnapshot` with `promotedGroups`, one `buildReport`, `formatImpact`. On the same snapshot it also timed `buildReport`'s parts one by one: `buildReachModel`, `simulateCuts(NO_CUT)` (2 to 3 ms, left out below), `fileFacts` + `testFileFacts` + `groupFacts` + `bucketFacts` ("facts"), `rankCandidateCuts`, and each cut flag's `simulateCuts` three times. Times are in process: no process start, no bundle load. "Call" is `readSnapshot` plus the text `buildReport` plus `formatImpact`, what one `squeal impact` pays for its answer.

### Verdict

| D11 target (row 015-135) | squeal | cezar | Met |
|---|---|---|---|
| Full read, facts and ranked cuts, at most 5 s | call 7.7 to 8.6 s warm (4 runs); 12.7 s on the first run after the copy | 5.9 to 6.4 s warm (3 runs); 12.0 s first run | **no** |
| Explicit cut, at most 500 ms | simulation 15 to 270 ms; whole call 4.1 to 5.0 s (9 runs) | simulation 1 to 119 ms; whole call 4.1 to 4.4 s (7 runs), one at 9.8 s | yes |
| Stale coverage fallback and labels | `coverageSource: "none"`: 0 records match (finding 2) | `"stale"`, 1,478 test files, labelled | yes as specified |
| Lean text | 0 advice lines; all outputs end with the `/squeal:impact` pointer | same | yes |
| Agrees with 015-133's `cut.ts` | direction agrees; seconds moved with the window | `run-database.ts` seconds within 0.7% | yes |

015-133 measured the v2 call at 9 to 15 s on these stores. v3 is about 1.5 times faster warm, and the read alone is now the larger half on cezar.

### Phases of the default report (ms)

| Phase | squeal, warm (4 runs) | cezar, warm (3 runs) | First run after copy, squeal / cezar |
|---|---|---|---|
| `readSnapshot` | 2,946 to 3,632 | 3,194 to 3,400 | 7,980 / 9,085 |
| `buildReachModel` | 917 to 1,106 | 661 to 736 | 891 / 713 |
| facts | 617 to 652 | 433 to 483 | 617 / 466 |
| `rankCandidateCuts` | 3,764 to 4,124 | 1,848 to 2,073 | 3,839 / 2,597 |
| `buildReport`, text (all of the above but the read) | 4,791 to 4,946 | 2,737 to 3,180 | 4,755 / 2,925 |
| `formatImpact` | 1 to 2 | 1 to 2 | 1 / 2 |
| Load, one minute | 2.85 to 5.52 | 3.12 to 5.78 | 2.96 / 3.05 |

`--json` with no `--limit` costs the same as the text (`buildReport` 4,734 to 5,011 ms squeal, 2,936 to 3,450 ms cezar): paging is free, ranking is not. The window: squeal 382 edits from 2026-10-07, 335,067 s; cezar 641 edits from 2026-10-14, 521,885 s; 2,726 and 2,178 suite test files (cezar 125 manual left out).

### Where the time goes

CPU profiles of one warm default run each (`--cpu-prof`; that run builds the report twice, so read shares). Inclusive time:

| Function | squeal (14.2 s profiled) | cezar (9.4 s profiled) |
|---|---|---|
| `rankCandidateCuts` | 55% | 39% |
| of it `simulateCuts` > `droppedPaths` | 47% (`reachOf` self 31%, `droppedPaths` self 15%) | 33% (`reachOf` self 22%, `droppedPaths` self 10%) |
| `readSnapshot` | 19%: import-graph `walk` 10% (`decodeImports` 9%, zlib 2%), stale reader 5%, result reads 2% | 31%: `readStaleCoverage` 10% (`coverageViewOf` 6%, `decodeRecord` 4%), `walk` 9% (`decodeImports` 7%), stale reader 4%, result reads 3% |
| `buildReachModel` (`testModel`) | 10% | 12% |
| `fileFacts` (`fileFact`) | 8% | 8% |
| `chainWeights` | 4% | under 3% |
| garbage collection | 6% | 6% |

`rankCandidateCuts` scores up to 40 candidates (20 edges, 10 nodes, 10 inputs), each by a lone `simulateCuts`. For an import cut, `droppedPaths` walks again every test file whose import reach holds the cut's `from` (`touches`), breadth first until it finds the edited paths. Timed one by one on squeal (`rankCandidateCuts` 4,056 ms, load 4.2): the 31 kept cuts take 2,572 ms together (edges 9 to 233 ms, nodes 8 to 241 ms, declared inputs 33 to 40 ms); the 9 scored that save nothing and `chainWeights` take the other 1.5 s. Slowest: node `src/core/store/store.ts` 241 ms (1,571 test files walked), edge `prune.ts -> prune-imports.ts` 233 ms (1,796). Cezar (2,028 ms): kept 1,433 ms, slowest 105 ms.

**For a Wave 34.5 decision.** A ranking-only fix does not reach 5 s on squeal: read, model and facts alone are 4.5 to 5.4 s warm. The levers, measured but not tried: ranking 3.8 to 4.1 s (fewer candidates scored, or skip one whose upper bound, the seconds times re-running edits of the test files whose reach holds `from`, is below the 10th best found so far); walk reads 1.5 s profiled on squeal (decoding 1.3 s), 0.85 s on cezar; cezar's stale coverage 0.9 s profiled (1,478 records read and decoded on every call); model and facts 1.5 to 1.8 s. Or restate the target for the ranked part. The first run after the copy read 8.0 s and 9.1 s, and one cezar cut call read 8.7 s at load 3.9; the cause (page cache or host IO) is not determined.

### Cuts against 015-133

Shares are of each window's re-run seconds; 015-133's window was squeal 350 edits, 365,441 s, and cezar 530 edits, 249,974 s, so compare seconds. Simulation: three runs each.

| Flags | 015-133 saved | v3 saved | v3 test files | Simulation |
|---|---|---|---|---|
| squeal `--cut src/core/store/prune.ts:src/core/store/prune-imports.ts` | 6.3%, 23,023 s | 7.5%, 25,231 s | 1,796 | 256 to 270 ms |
| squeal `--cut test/scheduler/vitest-harness.ts` (node) | 5.3%, 19,368 s | 3.9%, 12,948 s | 166 | 19 to 26 ms |
| squeal `--cut src/core/daemon/daemon.ts` (node) | 5.1%, 18,637 s | 0.6%, 2,141 s | 71 | 83 to 85 ms |
| squeal `--cut test/scheduler/catch-up-fixture.ts` (node) | 1.4% | 0.8%, 2,617 s | 99 | 18 to 24 ms |
| squeal `--cut test/cli/status-at-real-daemon.ts` (node) | 1.5% | 0.1%, 181 s | 12 | 15 to 21 ms |
| squeal those three first cuts together | 14.5% (prune edge, harness and daemon hub edges) | 12.1%, 40,698 s | 1,796 | 250 to 265 ms |
| squeal `--without-input 'src/**/*.ts'` | 1.5% (OpenCode tests only) | 4.6%, 15,346 s | 97 | 33 to 53 ms |
| squeal `--group tests=pause` | | window 0; at the edit 100%, 335,067 s | 2,513 | 44 to 57 ms |
| squeal prune edge, harness node, `--without-input 'src/**/*.ts'`, `--group slow=commit` | | 16.4%, 54,911 s | 1,893 | 223 to 244 ms |
| cezar `--cut` `run-database.ts` to `report-rows.ts`, `run-database-migrations.ts`, `run-database-version.ts` | 11.6%, 28,997 s | 5.5%, 28,801 s | 747 | 102 to 107 ms |
| cezar `--cut packages/cezar/src/runs/run-database.ts` (node) | 13.9%, 34,746 s | 6.6%, 34,581 s | 747 | 100 to 114 ms |
| cezar `--cut packages/cezar/src/plugin/runtime.ts` (node) | 0.3%, 750 s | 0.1%, 655 s | 94 | 85 to 89 ms |
| cezar `--cut packages/cezar/src/runs/run-store.testkit.ts` (node) | 0.0% | 0.0%, 13 s | 2 | 64 to 71 ms |
| cezar `--cut packages/web/src/routes.tsx` (node) | 4.4%, 10,999 s | 2.8%, 14,389 s | 22 | 5 to 8 ms |
| cezar the three `run-database.ts` edges, `routes.tsx`, `task-session-client.testkit.ts` | 18.0% (three cuts) | 13.8%, 72,185 s | 769 | 107 to 119 ms |
| cezar `--group browser=edit` (manual to edit) | | adds 1,721,251 s (330%) | 0 | 1 to 4 ms |
| cezar `--group tests=commit` | | window 0; at the edit 100% | 1,857 | 27 to 35 ms |

- **Agrees.** Cezar's `run-database.ts` cuts save the same seconds as 015-133's probe (0.7% and 0.5% apart); the share halved because the window's seconds more than doubled (641 edits against 530). The 0.0% claims of 015-133 hold: `run-store.testkit.ts` saves 13 s and ranks 28th of 31; `plugin/runtime.ts` is not among the 31. The named view of `src/core/store/prune-imports.ts` now leads with `prune.ts -> prune-imports.ts` (25,231 s), where v2 named `repo.ts`, which saved 0.0%.
- **Moved, not explained.** Squeal's `daemon.ts` node saves 0.6% against 5.1%, `status-at-real-daemon.ts` 0.1% against 1.5%. The worktree moved from `0330ac714` to `c0e5feefa` and the window changed (more edits, fewer seconds); which one moved these is not determined.
- **Group moves** are exact: a whole group off the edit moment keeps the window and removes its edit-moment seconds. Promoting cezar's manual `browser` group reads as "adds" in text and a negative `saved` in JSON; "0 test files no longer re-run" is right for a move that only adds.
- **Text** of a simulation: one "Simulation of ..., applied together" part with before, after, saved, the coverage split and the top five edited files; no ranked cuts. Text read for the squeal three-cut run and cezar's `browser` move; JSON `simulation` read for every run.

### Named path view

| Call | Named files | `buildReport` | Call | Load |
|---|---|---|---|---|
| squeal `src/core/store/prune-imports.ts` | 1 | 6,111 to 6,888 ms | 9.7 to 9.9 s | 3.7 |
| cezar `packages/cezar/src/runs/run-database.ts` | 1 | 3,266 to 3,596 ms | 6.8 s | 3.4 to 3.7 |
| squeal `src/core/reach` (folder) | 31 | 10,659 to 10,846 ms | 14.3 s | 3.3 |

Each named file adds a `pathCuts` ranking (13 candidates) on top of the full ranking: 1.2 to 2.0 s for `prune-imports.ts` (6 window edits, 1,985 test files), 0.2 to 0.9 s for cezar's file, 5.9 s for the folder's 31 (about 0.2 s each). Output checked: routes with alone seconds, coverage split, three cuts, paged test files with project, seconds, mechanisms and coverage. A named file with no window edits (cezar `run-database.ts`) gives cuts in seconds per edit only.

### Stale coverage and lean text

- **cezar**: `coverage: "off"`, `coverageSource: "stale"`, `stale.coverage` = 1,478 test files, records from 2026-11-11 to 2026-11-17 (1,412 of them suite files). The header says `Coverage is off; 1478 test files read the newest coverage record stored at older inputs, a proxy: the code may have changed since.`; the Stale line counts them beside 32 closures and 14 walks; the `coverage` proposal has `stale: true` and says "from current records ..., not from older inputs' records, a proxy". Cuts and files split called, unknown, loaded only and not loaded.
- **squeal**: `coverageSource: "none"`, no `stale.coverage`, header `Coverage is off, so called reads unknown`, proposal `stale: false`. See finding 2.
- **Lean text.** 21 text outputs (defaults, named, every cut run) end with `For a code-aware audit and refactoring plan, run /squeal:impact.` None has an advice line (searched: split, consider, should, could, try, refactor, suggest, instead, recommend). Default text: 75 lines squeal, 77 cezar, at `--limit` 10.

### Findings

1. **D11's 5 s read is missed on both stores** (above): squeal 7.7 to 8.6 s, cezar 5.9 to 6.4 s warm. Ranking is the largest part on squeal (3.8 to 4.1 s), the read on cezar (3.2 to 3.4 s). The cut target holds. Coordinator's call: a narrow Wave 34.5, or a restated target.
2. **Squeal reads no stale coverage at all.** Its 3,446 version 4 records (2026-11-11 to 11-29) are owned by project `""`; its test files are now in `isolated` (2,213), `unit` (481) and `unit-isolated` (32). The exact (project, path) match of row 015-134 finds 0; by path alone 1,760 of 2,726 would match, and every path is in one project only. As specified, not a code defect; whether a path-only fallback applies when no project matches is a spec question. Cezar: exact and path-only both give 1,412.
3. **A named folder lists paths with no bytes.** `squeal impact src/core/reach` gives 31 named files, 13 of which the worktree does not have, among them runtime resolution probes `src/core/reach/stale-coverage.js`, `stale-coverage.js.ts` and `stale-coverage.js/index.ts`. `namedFiles` filters `facts`, not the present files the lists use (D11, "Absent paths"), and ranks cuts for each. Candidate fix: drop folder matches without bytes, keep a file named exactly. Cost: noise, and about 0.2 s of ranking per such file.

## Edit reach, round 2 (015-114)

Worker d90b7aae, 2026-11-07 22:46Z to 2026-11-08 00:00Z, resumed by coordinator f3b0d84b. The candidate is 0.1.416 (`cand/0.1.416`, `2e996bd8b`), with 015-116 to 015-119. Probes and outputs are in `research/probes/reach-proof/round-2/`.

**Verdict.** 0.1.416 repairs what round 1 found. No round 1 case of P2 to P7, P9, P10 or P12 occurs where I re-read it (table below). The setup and config chains and the reporter suggestion appear. The runner factory is named as a second gateway with its own suggestion. The new second list puts the files that cost the most in the window first. But the re-walk after an upgrade (015-117) does not make the report count the whole suite. After its marker, the report leaves out 169 of squeal's 1,490 test files and 791 of cezar's 1,689. The report trusts a closure only by the worktree that wrote it, and the re-walk does not change that. Five other new defects follow.

### Method

- **Candidate.** `plugins/claude-code/dist` of `2e996bd8b`, taken with `git archive` and pinned in a copy. Nothing was built.
- **Store copies.** Taken at 22:47Z with their `-wal` and `-shm`, at load 16.6 / 12.7 / 13.3 (1, 5 and 15 minutes) on 24 CPUs. Each passed `PRAGMA quick_check`. Neither real store had any import table yet, so phase A is an upgrade from 0.1.413 and 0.1.414. The real stores and checkouts were only read.
- **Clones.** The same commits as in round 1: squeal `bc282b63d`, cezar `5f7c94cf3`. Each got its own fresh store copy, and nothing of round 1's stores was used. The cezar copy still held the 10 backslash paths of issue #166, and `strip-backslash.mjs` removed them, as in round 1.
- **Phase A.** The store as copied. `sample.mjs` read the daemon's process tree CPU, the load, a digest of the worktree's keys, the walks stored at current keys and the re-walk marker, once a second.
- **Phase B.** A second fresh copy with its `test_files` rows dropped, so the start walks every closure. This judges the setup, config, factory and second-list cases with every test file counted.
- **No test ran.** Each clone's store has 0 runs, 0 results and 0 revisions of its own worktree.
- **This worker's own daemon.** Resetting this worktree to the candidate queued 1,345 test files in its daemon (0.1.414). The work here is docs only, and the candidate has its own CI, so I stopped that daemon with `squeal stop --until-start` before it ran them.

### 1. The re-walk after an upgrade (015-117)

| | Squeal | Cezar |
| --- | --- | --- |
| Test files listed | at 19.5 s, 10.6 s CPU | at 15.6 s, 19.6 s CPU |
| Start-up walk (not the re-walk) | 1,261 test files, until 45.1 s, 29.8 s CPU | 996 test files, until 61.6 s, 41.6 s CPU |
| Re-walk | 45.1 to 65.5 s: 20.4 s wall, 16.3 s CPU; 229 tried, 153 stored; load 16.5 to 25.3 | 84.4 to 108.3 s: 23.9 s wall, 48.2 s CPU; 672 stored; load 26.5 to 23.4 |
| Marker written | at 65.5 s; 56.6 s daemon CPU since start | at 108.3 s; 129.3 s daemon CPU since start |
| Test files the report counts after the marker | 1,321 of 1,490 (169 out) | 898 of 1,689 (791 out; round 1 phase A: 931) |
| Keys | the re-walk moved none | the re-walk moved none |

CPU is the daemon's process tree: user and system time of the daemon and its live children, from `/proc`. In cezar, the 20 s of CPU between 61.6 and 84.4 s went to other start-up work; the walk count did not change then.

**No key moved in the re-walk.** The digest of the worktree's keys stayed the same from the end of the start-up walk to after the marker: squeal `47766bc05b1a`, cezar `203e8a312c87`. Phase B, a full walk from another fresh copy, gave the same two digests. Those keys find 1,481 squeal and 1,679 cezar results, the same as in round 1.

**The start-up walk is a different thing.** The daemon first keyed each test file from the newest stored closure. Other worktrees on later commits had written those closures; wave 28, for example, changed squeal's imports. So the first keys found few stored results: 229 of 1,490 in squeal and 791 of 1,787 in cezar. The start then walked those test files and changed their keys to the right ones (1,260 in squeal, 893 in cezar), 25 to 45 s after the listing. This is how a start works on a branch behind the store's newest closures, not part of 015-117. For those seconds, the worktree's keys matched few results.

**Why the report still leaves test files out.** From the store (`trust.mjs`), for each listed test file:

| Stored closure | Walk at the current key | Squeal | Cezar |
| --- | --- | ---: | ---: |
| this worktree's | yes | 1,261 | 991 |
| this worktree's | no | 0 | 5 |
| another worktree's, same current key | yes | 60 | 0 |
| another worktree's, other current key | yes | 93 | 672 |
| another worktree's, other current key | no | 76 | 119 |

The report counts a test file only when `closureTrust` accepts its closure row: written by this worktree, or by a worktree whose current key equals this one's. The re-walk stores the walk (`test_file_imports`) only after `keysAlike` showed that the fresh closure is the one the key covers. But it leaves the `test_files` row to the other worktree, so the 93 and 672 stay out although their walks are stored. The 76 squeal files are ones where `keysAlike` refused to store; most of cezar's 119 are node:test files, which have no walks by design. The report still says of all of them "their next runs store them". Under lookup-only, no run comes until an edit reaches them.

### 2. Setup and config (round 1 B3)

- **Config reporters, cezar.** `.github/scripts/ci-test-sequencer.mjs` and `vitest-coverage-tests.mjs` read "setup through vitest.config.ts", with the chain `vitest.config.ts → .github/scripts/ci-test-sequencer.mjs`, and the suggestion "vitest.config.ts imports .github/scripts/ci-test-sequencer.mjs: name it by path, or load it only where it is used". This is the research's finding and D11's config text. Repaired.
- **`vitest.setup.ts` to `contract/src/waits.ts`, cezar.** `waits.ts` has the route "setup through packages/cezar/src/runs/run-exits.ts: 1156 test files, 8501 s; called 83%", with the chain `packages/cezar/vitest.setup.ts → packages/cezar/src/runs/run-exits.ts → packages/contract/src/waits.ts`. Repaired. `run-exits.ts` gets "keep the setup's imports leaf-only: packages/cezar/vitest.setup.ts → packages/cezar/src/runs/run-exits.ts". But `waits.ts` itself now gets a barrel suggestion, for a route of 65 test files and 249 s, and the schema files further down the setup chain get helper or barrel suggestions (new defect 2).
- **Global teardown, squeal.** `test/daemon/strays.ts` reads "setup through test/global-teardown.ts", with the chain `test/global-teardown.ts → test/daemon/strays.ts`. No `src/` file has a setup path.

### 3. The runner factory (P6) and the second list (015-118), cezar

- **Factory.** Each runner adapter has "second gateway: packages/cezar/src/core/runner-factory.ts". Its first suggestion is now "load packages/cezar/src/core/cursor-runner.ts only where it is used: packages/cezar/src/core/runner-factory.ts imports 6 sibling modules, so each test file that loads packages/cezar/src/core/runner-factory.ts loads them all; for example, a registry that each test fills". The named view shows the route "transitive through packages/cezar/src/core/runner-factory.ts: 149 test files, 756 s; loaded only 97%". This is the research's proposal 2. Repaired. The same rule also fires on modules that import 2 siblings (new defect 3).
- **Second list, cezar.** "Files, by seconds re-run over the window's edits": 1. `delegation/workspace.ts` (25 edits re-ran 189,915 s; rank 127 in the first list), 2. two files of `delegation/` through `worker-wait.testkit.ts`, 3. `workflows/run.ts`, 4. `runs/store.ts`, 5. `delegation/process-liveness.ts`, 6. `core/codex-app-server-runner.ts` with the factory suggestion, then `runner-runtime.ts`, `scripts/test-sandbox.mjs`, `vitest.setup.ts` and two files of `runs/`. These are the research's real-edit leaders. Eight of the ten have a suggestion; the other two are transitive routes, for which D11 gives none.
- **Second list, squeal.** The barrels and the helper follow, with the research's leaders: `state/slow.ts` 6th (through `state/index.ts`), `scheduler/tiers.ts` 4th, `types/runner.ts` 7th. But the first two entries are by-design notes. The first is a group of 17 files that do not exist at the clone's commit (new defect 5).

### 4. Read time and load

| Run | Wall | User CPU | Peak memory | Load (1 minute, 24 CPUs) |
| --- | ---: | ---: | ---: | ---: |
| squeal, phase B, text, 4 runs | 6.55 to 9.72 s | 5.5 to 8.7 s | 420 to 442 MB | 11.7 to 17.8 |
| squeal, phase B, later | 8.14 s | 8.4 s | 423 MB | 29.0 |
| squeal, phase B, `--json` | 8.08 s | | | 15.9 |
| squeal, phase A, 3 runs | 11.37 to 12.30 s | 9.5 to 11.2 s | 412 to 434 MB | 18.6 to 23.4 |
| squeal, one named path, `--limit 3`, 4 paths in turn | 9.19 to 12.42 s | 9.5 to 11.1 s | 421 to 449 MB | 23.3 to 28.0 |
| squeal, 3 named paths, `--limit 3` | 19.86 s | 14.3 s | | 16.9 |
| squeal, no listing (the start proposal) | 0.47 s | | | 19.7 |
| cezar, phase B, text, 5 runs | 8.30 to 15.36 s | 8.9 to 11.4 s | 481 to 503 MB | 15.3 to 18.0 |
| cezar, phase B, `--json` | 8.61 s | | | 15.0 |
| cezar, phase A, 3 runs | 7.66 to 11.56 s | 8.2 to 10.0 s | 474 MB | 21.8 to 23.8 |
| cezar, 7 named paths | 6.48 s | 7.0 s | 480 MB | 15.8 |

Round 1 read squeal in 6.0 to 6.3 s (6.1 to 6.3 s user) at load 18 and cezar in 4.6 to 5.5 s (4.7 to 5.0 s user) at load 4.3. Cezar's user CPU is now about twice that, at a load 3 to 4 times higher (new defect 6).

### Round 1 defects, re-read on 0.1.416

| Round 1 | Now |
| --- | --- |
| P1, after an upgrade few test files count | Not met; see section 1 and new defect 1 |
| P2, `path not recorded yet` after a full walk (452 and 363 pairs) | 0 in both phase B reports |
| P3, by-design note over import paths (5 squeal, 1 cezar) | 0; squeal entries 2 and 3 name `test/scheduler/helpers.ts` and give a split suggestion |
| P4, `export type *` on a file with a value | Only on `src/core/types/state.ts`, which exports no runtime value; `types/policy.ts` gets the barrel text |
| P5, "0 of the N … never call it" (16 squeal, 86 cezar) | 0 |
| P6, the factory as gateway | Repaired (section 3) |
| P7, the no-record proposal | Names `squeal retry` with the 9 (squeal) and 10 (cezar) test files without a result, and the forced checkpoint for the 11 and 13 with a result and no record |
| P8, coverage-off ranking | Not re-read: the coverage-off clone was not rebuilt |
| P9, the no-listing answer (squeal, in a third clone with no daemon) | "no daemon has listed this worktree's test files yet … squeal start lists them and looks up the results stored for their inputs … and runs no test"; with `lookup-then-run-missing` it says that it runs the missing ones |
| P10, unbounded named view (6,632 lines for 5 paths) | 436 lines for 7 cezar paths |
| P12, the test-file field | The header reads "by avoidable pair-seconds (seconds times the source files they load on import paths and never call)"; the field is `avoidablePairSeconds` |
| B1, a called first-line function | Cezar's engine block: 54.5% of pair-seconds called (59.0% by real edits), against 54.4% and 58.9% in round 1; B1 did not change the answer |

### New defects

1. **The re-walk leaves test files out of the report (015-117 not met).** After the marker, squeal counts 1,321 of 1,490 test files and cezar 898 of 1,689. 93 squeal and 672 cezar test files have a walk at their current key but another worktree's closure row; 76 squeal files got no walk because `keysAlike` refused. The line "their next runs store them" is false under lookup-only.
2. **Setup pairs in the test's process are never avoidable, so the setup route loses its suggestion.** `setupFiles` run in each test's process: cezar's `contract/src/application-update.ts` and `health.ts` read setup 89% and loaded only 99%. Yet D11 counts only import pairs as avoidable, and P3 now picks the main route among routes with avoidable seconds. So these files get "split packages/contract/src/test-factories.testkit.ts: 70 of the 70 …", a route of 70 test files. `waits.ts` gets a barrel route of 65 test files and 249 s, while its setup route has 1,156 test files and 8,501 s. The research's third cezar finding is named only on `run-exits.ts`.
3. **The second gateway fires on modules that import 2 siblings, with no evidence count.** Cezar has 40 such entries (and 4 with 3, 4 with 5, 4 with 10 siblings); squeal has 4 (for example `src/core/keys/environment.ts`). For example, `cursor-print-capabilities.ts` "imports 2 sibling modules … for example, a registry that each test fills". Unlike the helper text, this suggestion gives no count of test files that load the file and never call it.
4. **The edit history shrinks when worktrees are removed.** A worktree's revisions go with it. Between the round 1 copy (15:03Z) and this one (22:47Z), squeal lost 110 of its 521 edits (21%) with 10 removed worktrees, and cezar lost 14 with 3. `src/core/types/index.ts` went from 2 edits to 0, and `scheduler/tiers.ts` from 9 to 6. The second list ranks by these edits, so on a repository whose worktrees are short-lived it forgets most of the work.
5. **Entries for paths that do not exist in the worktree.** 1,581 of squeal's 2,511 entries and 1,672 of cezar's 2,949 are paths with no bytes in the clone. Nearly all are runtime reads: resolution candidates such as `test/keys/validity/cases/observe/dep.cjs.js`, and files of other branches. None is in the first 100 of the first list. But squeal's second list starts with one: a group of 17 `src/core/reach/**` files from later commits, read at run time by daemon tests in other worktrees, with 150 edits made there.
6. **The read costs more, and a named path costs more than the whole report.** Cezar's read takes 8.9 to 11.4 s of user CPU at load 15 to 18 (round 1: 4.7 to 5.0 s at load 4.3); squeal's 5.5 to 8.7 s (round 1: 6.1 to 6.3 s at load 18). One named squeal path costs 9.5 to 11.1 s of user CPU and three cost 14.3 s, more than the whole report. The loads differ between the rounds, so how much is a regression is not settled.

### Proposed rows

| # | Row | From |
| --- | --- | --- |
| R2-1 | The re-walk also writes the closure row of each walk it stores (owned by this worktree; `keysAlike` already showed it is the keyed closure, so no key moves), or the report trusts a closure whose walk is stored at the current key. Count the test files still out with their cause, not "their next runs" | defect 1 |
| R2-2 | Count `setupFiles` pairs that are loaded only or not loaded as avoidable, like import pairs; global setup and config stay outside the process. D11 change | defect 2 |
| R2-3 | The second-gateway suggestion gives the count of test files that load the file through the module and never call it, and is left out when that count is 0 | defect 3 |
| R2-4 | Keep each watch edit's paths and time for the window after its worktree is removed (spec 001 D8 pruning), so the edit counts do not depend on worktree lifetimes | defect 4 |
| R2-5 | Leave paths with no bytes in this worktree out of the lists, with one line that counts them; count edits only for paths the worktree has | defect 5 |
| R2-6 | Measure the read at low load and profile it, the named view first | defect 6 |

## Edit reach, round 1 (015-114)

Worker d90b7aae, 2026-11-07, 15:03Z to 15:30Z. The brief is `tasks/wave-29.md`, "015-114". It runs the candidate 0.1.415 (`f70cedb92`) `squeal reach` on squeal and on cezar and compares the answer with `research/edit-reach.md`. Probes, outputs and the steps to re-run them are in `research/probes/reach-proof/`.

**Verdict.** The report finds what the research found by hand, from the store alone, in 3 to 6 s. On squeal it names both barrels and `test/scheduler/helpers.ts`, and its barrel share equals the research's (40.9% against 41.1% of pair-seconds). On cezar it names the parity testkits with strong evidence ("287 of the 287 test files that load it through the testkit never call it"), and it answers the research's open question: 54% of the engine's reach seconds are in test files that call the edited file (59% by real edits). It misses the runner factory and the config reporters, for the reasons below. A user does not get this answer after an upgrade: until each test file is walked again, the report counts 11% of squeal's test files and 55% of cezar's (defect 1). Eleven other defects follow. Two of them make three of squeal's first ten entries give a wrong suggestion or none.

### Method

- **Candidate.** The CLI and daemon of `f70cedb92` (`plugins/claude-code/dist`), pinned in a copy. No other daemon touched the scratch stores.
- **Store copies.** Taken at 15:03Z with their `-wal` and `-shm`, at load 8.6 / 14.4 / 19.1 (1, 5 and 15 minutes) on 24 CPUs: squeal `store.sqlite` and `code.sqlite`; cezar `store.sqlite`, `code.sqlite` and `lint.sqlite`. `PRAGMA quick_check` passed on each. The real stores, `~/projects/squeal` and `~/projects/cezar` were only read.
- **Clones.** Squeal at `bc282b63d`: the candidate's code before wave 28 and after 015-106, without 015-108 and 015-109. The candidate commit itself has current results for 169 test files only, because 015-108 changes `src/core/types/runner.ts`, which the `src/core/types/index.ts` barrel puts in nearly every key. `bc282b63d` has 1,481 of 1,490 current, so its coverage records are at current keys. Cezar at `5f7c94cf3` (main, 2026-11-07 12:18Z): the newest commit with `baseline.onStart: lookup-only`; `6805796bb` has more stored results but `lookup-then-run-missing`. Both clones were installed with `pnpm install --frozen-lockfile --offline`.
- **Cezar crash, issue #166.** The first cezar daemon exited at start: `closure of server:packages/cezar/src/home/read-process.test.ts: expected a worktree-relative path, got "\home\agent\AppData\Local\Hearsay Squawk\cache"`. The released 0.1.413 does the same: the copy holds 53 such notes from 9 cezar worktrees, 14:14Z to 15:03Z. Two cezar tests use Windows paths as file names; on Linux these are names with backslashes, and `meta observed.server` keeps 10 of them. With the coordinator's approval, `strip-backslash.mjs` removed these 10 paths from the cezar copy only. The crash is issue #166 and is not a row of this proof.
- **Phase A, the store as copied.** The candidate daemon started in each clone. Under lookup-only it finds stored results and runs nothing. It walks only the test files with no stored closure: 9 in squeal, 996 in cezar.
- **Phase B, every closure walked.** `drop-closures.mjs` deleted the `test_files` rows of each copy; the restarted daemon then walked every closure and stored its edges and environment files. Keys did not change: squeal kept 1,481 current, cezar 1,679. Phase B is the full answer; phase A is what a user gets after an upgrade.
- **Coverage off.** A second cezar clone at the same commit, with `"coverage": { "enabled": false }` in `squeal.config.json`, a fresh store copy, and the same two edits to the copy.
- **No test ran.** Each clone's store has 0 runs and 0 results of its own worktree.

Known defects of 0.1.415 from its review, not counted here as new: **B1** a called function at line 1, column 0 reads as loaded only, so every "called" share below is a lower bound; **B2** edges from two alias configurations overwrite each other; **B3** setup and config import edges are not stored, so setup and config chains start at the first file a test walk also reached, and the reporter suggestion does not appear. The setup and config cases are to be re-run on the repaired build.

### Read time and load

Each run is one `node <candidate>/dist/cli/squeal.mjs reach` in the clone; load is the 1-minute load average on 24 CPUs just before it.

| Run | Wall | User CPU | Peak memory | Load |
| --- | ---: | ---: | ---: | ---: |
| squeal, phase B, text, 3 runs | 5.99 to 6.34 s | 6.1 to 6.3 s | 430 MB | 17.8 to 18.3 |
| squeal, phase B, `--json` | 5.79 s | | | 18.3 |
| squeal, phase A | 3.15 s | 2.09 s | 366 MB | 10.4 |
| squeal, no daemon yet (the proposal) | 0.34 s | 0.18 s | 95 MB | 9.3 |
| cezar, phase B, text, 3 runs | 4.63 to 5.51 s | 4.7 to 5.0 s | 450 MB | 4.2 to 4.5 |
| cezar, phase B, 5 named paths | 4.88 s | | | 4.4 |
| cezar, phase A | 4.79 s | 4.74 s | 432 MB | 6.5 |
| cezar, coverage off, 2 runs | 3.07 to 3.16 s | 3.1 s | 329 MB | 5.2 to 5.4 |

The scratch daemons cost the following, in the clones only. Squeal phase A start: 20 s (load 10.4). Squeal full walk: 33 s (load 21.5, then 16.8). Cezar start: 36 s (load 6.8). Cezar full walk: 38 s (load 5.8, then 4.6). Coverage-off cezar start: 80 s (load 5.6). After that start, its daemon spent at least 3 more minutes at about 2 CPUs in its lint pass (1,424 of 3,079 files when I stopped it). Neither cezar clone stored a new lint result, so the pass found stored results; what the time went on was not measured.

### The comparison

**Squeal** (`bc282b63d`; 1,490 test files, 6,301 s; 516 edits from 2026-10-06 to 2026-11-07):

| Research finding | The report | Match |
| --- | --- | --- |
| Barrel `src/core/types/index.ts` | Entry 3 (94% of the suite, 1,252 test files, avoidable 4,087 s). It is the gateway of entry 1 (`types/policy.ts`) and of the 9-file group with `types/runner.ts` and `types/state.ts` | yes; entry 3 reads the wrong note (defect 3) |
| Barrel `src/core/state/index.ts` | Entry 5 (84%, avoidable 3,784 s). It is the gateway of the 15-file group with `state/slow.ts`, which is first by edit cost (38 edits) and 31% called (research: 29%) | yes |
| `test/scheduler/helpers.ts` | The test-helper gateway of entries 4, 7, 8 and 10, e.g. "split test/scheduler/helpers.ts: 113 of the 116 test files that load src/core/keys/index.ts through it never call it" | yes |
| `src/core/types/state.ts` holds types only | In the 9-file barrel group with the generic barrel suggestion. The types-only text goes to `types/policy.ts`, which exports a value | no (defect 4) |
| Global teardown path | Gone from `src/`: no `src/` file has a setup path. `test/global-teardown.ts` and `test/daemon/strays.ts` still read setup at 100% reach (the config's `globalSetup`), at ranks 513 and 514 with 0 avoidable seconds | yes |

| Share of pair-seconds, every source once / real edits | Research (`bbeb184b6`) | Report |
| --- | --- | --- |
| barrel | 41.1% / 45.6% | 40.9% / 45.2% |
| test helper | 16.2% / 11.6% | 8.5% / 10.2% |
| transitive | 11.0% / 9.1% | 6.2% / 7.2% |
| direct | 0.9% / 0.8% | 0.8% / 1.0% |
| setup | 0.9% / 0.7% | 0.5% / 0.0% |
| declared input | 5.9% / 5.1% | 8.0% / 6.5% |
| child process | 1.7% / 2.5% | 4.1% / 4.6% |
| runtime read (research: observed read) | 19.6% / 22.0% | 30.7% / 25.2% |
| types-only module | 2.6% / 2.7% | no such kind |

The research gave a pair the barrel or helper kind only when every path to the file passes one; the report reads one shortest chain and takes its last barrel or helper. So helper and transitive pairs differ, while barrel pairs agree. The report also counts every non-module closure path (`package.json`, fixtures) as a runtime read, and the code is a month newer. Real edits differ too: the research weighted watch revisions of 1 to 3 paths, the report every watch revision in which `HEAD` did not move.

Coverage: of the pair-seconds that have a record, 23.9% are called, 40.4% loaded only and 35.7% not loaded or outside the test's process. The research found 23.7%, 41.4% and 32.5%. 23% of all pair-seconds read `no record`, against 2.4% in the research, which read each test file's newest record at any key. That 23% comes from 20 test files: 11 have a current result without a coverage record (the known writer drop, `research/missing-coverage-record.md`) and 9 have no result at their inputs.

**Cezar** (`5f7c94cf3`; 1,689 test files, 10,181 s, 98 manual browser files left out; 530 edits from 2026-10-14 to 2026-11-07):

| Research finding | The report | Match |
| --- | --- | --- |
| `harness-parity.testkit.ts` brings the engine into adapter tests | The test-helper gateway of entries 2, 4, 5, 7 and 9, e.g. "split packages/cezar/src/core/harness-parity.testkit.ts: 287 of the 287 test files that load packages/contract/src/live-limits.ts through it never call it". `waits-parity-cells.testkit.ts` is the gateway of entries 1, 3, 6, 8 and 10 | yes |
| `runner-factory.ts` loads all six runner adapters | The factory sits in a group with `omp-runner.ts` (rank 135), with a testkit suggestion. Each adapter (710 to 720 test files, 74 to 75%) reads `harness-parity.testkit.ts` as its gateway, because D11's gateway is the last barrel or helper on the chain and the factory comes after it. The research's proposal 2 has no suggestion | no (defect 6) |
| `vitest.setup.ts` → `runs/run-exits.ts` → `contract/src/waits.ts` | `contract/src/waits.ts`: 93% of the suite, setup 90% through `runs/run-exits.ts`, suggestion "keep the setup's imports leaf-only: packages/cezar/src/runs/run-exits.ts → packages/contract/src/waits.ts". The chain starts at `run-exits.ts`, not at the setup file (B3). The setup pairs are 83% called | yes, partial chain (B3) |
| The config's four CI scripts (sequencer, two reporters, worker count) | One entry of the 4 files: 96% of the suite, 1,655 test files, setup 97%, 98% outside the test's process, 0 edits. Its suggestion is the setup text, not the config text, and there is no chain from `vitest.config.ts` | named; chain and suggestion missing (B3) |
| The contract schema web (85 to 90% each) | Entries 1 to 7 and 10 are contract files at 77 to 83%, each through a parity testkit | yes |
| Real-edit cost leads with engine files | `delegation/workspace.ts` is first by edit cost (25 edits, 189,915 re-run seconds), then `delegation/service.ts` and `workflows/run.ts`. The files part ranks them 115, 71 and 315 | named; ranked low (defect 11) |

| Share of pair-seconds, every source once / real edits | Research (`d6fed8685`) | Report, package sources without testkits |
| --- | --- | --- |
| test helper | 70.5% / 72.4% | 70.9% / 80.6% |
| transitive | 17.9% / 12.0% | 15.6% / 10.6% |
| barrel | 1.3% / 0.0% | 1.1% / 0.5% |
| direct | 1.0% / 3.7% | 0.4% / 2.9% |
| setup or config | 3.1% / 8.1% | 3.6% / 1.0% |
| declared input | 2.3% / 1.0% | 1.1% / 0.6% |
| child process | 3.0% / 1.9% | 5.4% / 3.3% |
| runtime read (research: observed read) | 0.7% / 0.7% | 1.8% / 0.3% |

**Open question 1 of the research, answered.** The engine block is the 342 files that `packages/cezar/src/workflows/run.ts` reaches by stored edges (the research counted 338). Of its pair-seconds, 54.4% are in test files that call a function of the edited file, 44.3% load it and call none, and 1.4% are not loaded, outside the test's process or without a record. By real edits: 58.9% called, 39.8% loaded only. With B1, these called shares are lower bounds. So more than half of the engine's reach runs the edited code. The research's estimate from squeal's helper pairs was 46%. The parity testkits still load much that their tests never call: `harness-cursor-session-parity.test.ts` loads 483 source files and calls 46.

**Proposals.** The no-history proposal appears in a clone before its first daemon, in 0.34 s; defect 9 is about its text. The coverage-off proposal names `"coverage": { "enabled": true }` and `squeal warmup`, and states the cost as option A says. With coverage off, every pair reads `called: unknown`, with the line "Squeal cannot tell which of these tests call the file; the path kinds are a proxy". The `no record` proposal appears in both repositories (defect 7).

### Defects

Each is new: not B1 to B3, not #166. Counts are from phase B unless named.

1. **After an upgrade the report counts few test files.** In phase A, squeal counted 168 of 1,490 test files (1,322 had no closure the worktree trusts), and 3,177 pairs read `path not recorded yet`. Cezar counted 931 of 1,689 (758 untrusted), with 673 such pairs. The daemon seeds closures from the store at start and walks only test files that have none. Under lookup-only, a current test file is walked again only when an edit or a run reaches it. The report's "their next runs store them" does not happen for unchanged files. Example: `src/core/fs/index.ts` read 10% of the suite (103 test files) in phase A, and 96% (1,348) in phase B. A full walk cost 33 s (squeal) and 38 s (cezar) at the loads above, and ran no test.
2. **`path not recorded yet` stays after a full walk, with a false cause.** 452 squeal pairs and 363 cezar pairs. In cezar, 121 of the 123 files without edges are node:test test files: D11 says their pairs read `import`, unsplit, but the report counts them and says "their next run records them", which never happens. In squeal, the 15 files without edges are import targets that do not exist in the worktree, such as `test/scheduler/preloaded.cjs` and `b/runtime/r.cjs` (files that a test writes at run time). Each one marks every walk that reaches it as incomplete.
3. **The main route can be a by-design note while import paths hold most of the seconds.** The main route is the single route with the most seconds. When an entry's helper seconds are spread over many gateways, one runtime-read route wins. The entry then shows "these tests start the program from source; Squeal re-runs them by design", with no gateway and no suggestion, while it ranks by its avoidable import seconds. Squeal entry 2 (`src/core/fs/index.ts`: helper 40%, transitive 26%, runtime read 17%, avoidable 4,241 s) and entry 3 (`src/core/types/index.ts`: helper 36%, runtime read 18%, avoidable 4,087 s). That is 2 of squeal's top 10 and 5 of its 2,417 entries; 1 of cezar's 2,903.
4. **"Holds no functions … `export type *`" for a file that exports a value.** Squeal entry 1 is `src/core/types/policy.ts`, which exports `DEFAULT_POLICY`. With `export type *` in the barrel, every value import of `DEFAULT_POLICY` through it breaks. This is the only entry with that text in either report. The types-only file the research found, `src/core/types/state.ts`, gets the generic barrel text in its group. A function count of zero does not mean types only.
5. **Helper suggestions with no evidence.** For example: "split packages/cezar/src/workflows/waits-parity-cells.testkit.ts: 0 of the 99 test files that load packages/cezar/src/workflows/run.ts through it never call it". Squeal has 16 such entries, cezar 86, none in the first 100. One of them is `workflows/run.ts`, third by edit cost.
6. **A module that imports many siblings, after a helper on the chain, is never the gateway.** This is cezar's runner factory (comparison above). D11's gateway rule causes it, so the fix is a spec change.
7. **The `no record` proposal re-runs the whole suite for a few files.** "16% of the suite's seconds (20 test files) have no coverage record … squeal run --all --force re-runs every test file and records them, about one run of the whole suite." In cezar it is 23 test files and 1% of the seconds. 9 of squeal's 20 have no result at their inputs; `squeal retry` queues those at once, by its help. Whether `squeal run <group> <path>...` re-runs a current result was not tested, because the test would run tests.
8. **With coverage off, the ranking ignores the path kinds.** Every avoidable second is 0, so the files part is ranked by reach seconds. Cezar's first 28 entries are setup files, `package.json` reads and contract files on the setup path. The first test-helper suggestion is at rank 30; with coverage on, it is at rank 1. D11 calls the path kinds the proxy, but the order does not use them.
9. **The no-history answer in a worktree that no daemon has listed overstates the cost.** Before each clone's first daemon, the report said that no test file has a recorded result and that `squeal warmup` "costs about one run of the whole suite". Then `squeal start` found current results for 1,481 of 1,490 squeal test files in 20 s and 1,679 of 1,689 cezar test files in 36 s, with no test run.
10. **The named view has no bound.** `squeal reach` with 5 cezar paths printed 6,632 lines; one route of the sequencer lists 1,568 test files. `--limit` does not apply to these lists, so an agent that names one central file gets thousands of lines.
11. **The order puts files nobody edits first.** Avoidable seconds per edit put cezar's contract files first (0 or 1 edits in 24 days). The files that cost the most in the window rank 115 (`delegation/workspace.ts`, 25 edits), 71 and 315. Squeal's first by edit cost (`state/slow.ts`, 38 edits) ranks 106. This follows D11. It is a product question: whether the edit cost should order the list or a second list.
12. **Minor: the test-file `avoidableSeconds` field is pair-seconds.** It is the seconds times the uncalled source files: `test/scheduler/timed-out-tier.test.ts`, 126 s, has 34,609. The text calls the order "avoidable seconds".

A group pools the coverage of its files: `runner-factory.ts` alone is 86% called (named view), and 63% in its group with `omp-runner.ts`. This follows D11 and is not counted.

### Do the suggestions read as actionable?

Mostly yes where they appear. On squeal, the barrel and helper suggestions name the file to change and give the count of test files that never call the file. They match what wave 28 (015-110, 015-111) then did by hand: import from defining modules, and split `test/scheduler/helpers.ts`. `research/edit-reach-refactor.md` measured a cut of 12.7% of pair-seconds. On cezar, "287 of the 287 never call it" is strong evidence for the research's proposal 1, the testkit split. The example chains are long but show the real edges.

Three things make the list less useful than it looks:

- Three of squeal's first ten entries give a wrong suggestion (entry 1, defect 4) or none (entries 2 and 3, defect 3).
- Cezar's first ten are files nobody edits (defect 11). The engine files, which cost the most in practice, are far down.
- Coverage off hides the actionable entries (defect 8), and the named view is too long to read (defect 10).

The by-design notes are honest. No child-process or runtime-read second is called avoidable: each such entry reads 0 avoidable seconds from those routes.

### Proposed rows

| # | Row | From |
| --- | --- | --- |
| P1 | Walk the closures that this worktree does not trust, or that have no edges, after the baseline. Walk only, no test run, no key change. Or name a command for it that the report proposes. Needs a decision between daemon work and pull only | defect 1 |
| P2 | Count a walk gap only for a file with bytes and no edges. Absent targets are leaves. node:test and pytest pairs read `import`, unsplit, outside the `not recorded` count | defect 2 |
| P3 | Pick the main route from the routes with avoidable seconds when the entry has any. Show the by-design note only when those kinds outweigh the import kinds | defect 3 |
| P4 | Base the types-only text on "exports no runtime value" (from the transformed module's exports), not on the function count. D11 "Suggestions" text change | defect 4 |
| P5 | No split suggestion when no test file on the route skips the file | defect 5 |
| P6 | Name the direct importer as a second gateway when it imports many siblings, even after a helper. D11 gateway change | defect 6 |
| P7 | The `no record` proposal names its test files and proposes `squeal retry` for those with no result. Check a narrow re-run for current results without a record | defect 7 |
| P8 | With coverage unknown, rank by the seconds of import-kind pairs | defect 8 |
| P9 | With no listing for the worktree, say so and name `squeal start`. Keep warmup's cost for when the lookups find nothing | defect 9 |
| P10 | `--limit` bounds the test files listed per route in the named view | defect 10 |
| P11 | Offer an order by edit cost in the window: a flag or a second list. Human decision | defect 11 |
| P12 | Rename the test-file field, or document it as pair-seconds | defect 12 |

### For the next worker

- The clones and store copies stay under `/tmp/r114` (phase B state; the candidate is pinned at `/tmp/r114/cand`). No scratch daemon runs. `research/probes/reach-proof/README.md` gives the steps to re-run the setup and config cases on a repaired build.
- Phase A is the user's view right after an upgrade. Measure a repair of defect 1 against it, not against phase B.

## Round 3 (015-14), final available reading

**Recommendation: keep coverage opt-in.** The scheduled reading is complete. It shows one useful case and remaining noise. It does not establish the CPU goal or seven-day retention. Spec 015 stays approved, not shipped. A later default change remains the human's decision.

The window is **2026-10-27T08:23:46Z to 2026-10-28T06:31:05Z**, 22.12 hours. The [full report](tasks/015-14/round-3/final.md) contains the cases, version tables, commands and limits. Its bounded evidence is under `tasks/015-14/round-3/data/final-*`. Parent a52cf0ea and governed OpenAI researcher 05fecde6 are excluded. Neither made a validation run or coverage record. Their registration and count state can affect gross store bytes.

### Population and deliveries

There are **55 worktree sessions and 340 Squeal deliveries**. **Ten sessions wrote measured `src/` files: five Claude Code and five Codex.** The Claude edits used inferred 0.1.366 hooks; four Codex sessions named 0.1.367 runtime paths. The fifth Codex source-edit session has no observed runtime path, so coverage-on exposure is unknown. Main-checkout helpers are separate: 222 sessions, 226 deliveries, no measured source edits and no coverage lines. There is no measured source-edit sample on 0.1.369. Hours without source edits do not establish usefulness.

The edit census recognizes explicit tool targets, patch headers and selected shell write forms. It excludes integration commands, `test/` and `src/runners/node-test/runtime/`. It is a lower bound, not a complete census of arbitrary scripts or generated writes. Coverage lines on scripts and probes remain in the line denominator.

| Check | Lines | Sessions | Useful | Noise | Unclear |
| --- | ---: | ---: | ---: | ---: | ---: |
| CRAP | 12 | 4 | 4 | 7 | 1 |
| Untested | 30 | 5 | 6 | 20 | 4 |
| Combined | 42 | 5 | 10 | 27 | 5 |

A warning and its recovery each count as a line. The four useful CRAP lines are three FAILs and one PASS. The six useful untested lines are two FAILs and four PASSes. All came from the same session and warning block. The agent acted on that block; the evidence does not isolate which check caused the action. Sessions overlap between checks, so their counts are not added.

| Observed or inferred hook runtime | Check | Lines | Useful | Noise | Unclear |
| --- | --- | ---: | ---: | ---: | ---: |
| 0.1.366 | CRAP | 9 | 4 | 4 | 1 |
| 0.1.366 | Untested | 15 | 6 | 6 | 3 |
| 0.1.367 | CRAP | 1 | 0 | 1 | 0 |
| 0.1.367 | Untested | 5 | 0 | 4 | 1 |
| 0.1.368 | CRAP | 2 | 0 | 2 | 0 |
| 0.1.368 | Untested | 10 | 0 | 10 | 0 |

The **42 lines reached five sessions**; three were measured source-edit sessions. All **10 useful lines came from one session**. Worker cd415cf8 wrote an in-process test after five FAIL lines; five PASS lines confirmed its fix. A quick recovery caused by agent action is useful, not transient noise. Of the noise lines, six were matched transient FAIL/PASS lines for the packager whose test was already planned and written before delivery, nine came from integrated code without action, and twelve named a research probe. Four unpaired packager lines and one own-edit warning remain unclear. The report preserves at most one agent sentence per case.

Round 2 had 178 lines in 20 of 105 worktree sessions over 22.1 hours: 5 useful, 109 noise and 64 unclear. Round 3 has fewer sessions and lines, and a different workload and version mix. One useful case does not establish a population-level improvement. The 14 complexity lines are counted separately.

Worktree sessions received **29 registration summaries: 11 first and 18 repeats**. Repeats are separate noise, not part of the 27 coverage noise lines. There were **four told-over summaries, zero repeats**, and 84 other first summaries. No inconsistent loader account appeared in **12 file/delivery pairs** with a loader account. These are small denominators. Proposed row 015-98 records repeated registration summaries for a later scope decision; it authorizes no repair.

Claude hook versions use cache birth and process-start bounds. Codex versions use actual Squeal developer-message paths. Neither proves every loaded process version. The final extractor excludes catalog text that merely mentions SQUEAL, so raw interim delivery totals are not directly comparable.

### Records and saved drops

The window retains **10,070 manifests**, with **8,757 provider-2 and 1,313 provider-3 records**, zero full records, and 21,966,617 compressed manifest bytes. Only **1,752 records** link to saved daemon start/heartbeat intervals, all recorded 0.1.366. **8,318 producer versions remain unknown**, including every provider-3 record; 21 records have no retained producer result. Provider version is stored directly. It does not identify the runtime. The interim cache-time bounds remain bounds.

The final query read retained rows at 06:36:51 UTC. It excludes runs ending after **06:29:05 UTC**, a 120-second settlement allowance before the transcript cutoff. The 897 retained runs all ended completed. They scheduled 11,874 test-file slots and retain **10,592 test-file/result-key rows**. **521 of 10,592 (4.92%) lack a coverage record**, checking both provider populations. None is skip-only. Scheduled slots with no retained result are not counted as completed test-file results. The actual number of completed execution slots cannot be reconstructed from these retained rows alone.

Corrected interim and final note snapshots preserve **20 notes across eight trees**. Latest per-tree totals establish **at least 158 dropped payloads: 95 `no-result`, 63 `closed`**. No other saved cause appears. Notes are cumulative per daemon, bounded to three per topic, and lost on worktree removal. Lost notes cannot be reconstructed. These counts have no complete payload-attempt denominator. They are separate from the 521 missing result rows. Proposed 015-94 remains unapproved mechanism research; this reading neither diagnoses nor repairs it.

**Probe correction remains in force:** meta keys are `notes.<worktree id>`, so SQL uses `notes.%`. The topic `coverage:no-record` was correct. The empty `dropNotes` arrays in `store-baseline-1.json`, `store-baseline-2.json` and `store-before-worker-retirement.json` are invalid. The earlier zero-drop conclusions remain withdrawn.

### Skipped loaders and store growth

For `uncovered` functions in files marked `unknown, skipped`, the final retained state reads:

| Retained tree(s) | Latest recorded daemon | Pass | Unknown |
| --- | --- | ---: | ---: |
| b5981c18, 5a05dafd, 023aeeb2 | 0.1.368 | 4,329 each | 711 each |
| 13dbcff4 | 0.1.368 | 4,316 | 656 |
| a1964cc6 | 0.1.367 | 4,213 | 776 |
| 6a7f8df3 | 0.1.367 | 4,193 | 796 |
| 0ac0429b | 0.1.367 | 1,455 | 296 |
| 395c869a | 0.1.367 | 262 | 544 |
| 10635869 | 0.1.357 | 0 | 3,929 |

The first baseline's 0.1.366 coordinator had 4,272 pass and 677 unknown. Passing evidence remains visible beside skipped loaders. Different trees and files prevent a paired improvement estimate. Latest daemon labels do not prove who produced these stored states. Functions repeat across trees; they are not independent observations.

| Measure | Baseline 1, Oct 27 07:41 UTC | Baseline 2, Oct 27 08:53 UTC | Final, Oct 28 06:32 UTC |
| --- | ---: | ---: | ---: |
| `code.sqlite` bytes | 3,369,955,328 | 3,373,985,792 | 3,442,831,360 |
| Coverage records | 106,503 | 106,503 | 116,573 |
| Record bytes | 3,063,363,622 | 3,063,363,622 | 3,085,330,239 |
| Shared parts | 7,711 | 7,711 | 25,554 |
| Part bytes | 3,595,815 | 3,595,815 | 12,341,980 |
| `store.sqlite` bytes | 1,240,227,840 | 1,237,385,216 | 1,308,073,984 |

Code-store growth is **72,876,032 bytes from baseline 1** and **68,845,568 from baseline 2**. New manifests plus new parts total **30,712,782 bytes, 3.05 KB per record**, against the first-stage full-record cohort's 35.3 KB and interim manifest estimate of 2.42 KB. Gross file growth is **6.88/6.50 KB per retained completed result row**, or **6.14/5.80 KB per scheduled slot in completed runs**, for the two baselines. These are normalization ratios, not marginal completed-execution costs.

Round 2's full-record store grew 1.46 GB in 20.4 hours. Round 3's smaller growth supports shared storage's byte saving, but its different workload does not establish a daily rate. Main-file and WAL checkpoint timing affect physical bytes. Reader registration/count states cannot be removed exactly from the global snapshot. The report claims no exact physical growth excluding them and no seven-day retention result.

### CPU and remaining evidence

Reuse the existing isolated 0.1.366 result: CPU on/off **1.230 and 1.109**. The pairs fail the agreement rule. Two edit starts exceeded load 24, and many checks failed in both arms. This does not establish normal successful-validation cost or the cost goal. No new CPU experiment ran.

Keep coverage opt-in. Missing evidence remains: broader useful source-edit exposure, proven producer versions, causes and effects of missing records, successful-validation CPU cost, exact reader-free physical growth, and seven-day retention. Setup-guidance implementation 015-90 and deferred repair 015-91 remain outside this reading. No product, policy, plugin or live-store setting changed.

The saved aggregate audit reproduces 42 lines, 10,070 records and 10,592 settled result rows. Python syntax, Node syntax, JSON parsing and diff checks pass. Squeal finds no test closure for the research scripts; six broader files remain unknown. No test suite was run or claimed passing for this documentation/evidence change.

## Round 2 (015-14)

Task 015-14 Part B, 2026-10-26, worker 327524f0. The passive working day with coverage on: every real agent session in this repository from 2026-10-25T18:10Z (the last switch-on in `tasks/015-14/window.md`) to 2026-10-26T16:16Z (this task's spawn), and the other repositories from 0.1.341 (12:07Z), when coverage became on by default. Plus two measurements in clones of 0.1.349: CPU per edit with coverage off and on (D10), and two runs of 40 test files at the same content (open question 5). The brief is `tasks/wave-15.md` W3 with `tasks/wave-3.md` Part B. The method, the sources, the tables per session and per worktree and the scripts are in `tasks/015-14/part-b.md` and `tasks/015-14/part-b/`. Every judged line is in `part-b/judged.tsv`. Each SQUEAL line quoted here is copied from a transcript.

### Verdict

Coverage lines were mostly noise in this window, and the noise has three causes that rules can remove. Coverage costs about 12% more CPU per edit. Most code is never judged: at the window's end, 4,405 of 23,549 files across 20 worktrees were judged, 9,545 read `unknown` and 9,599 `pending`.

- **Lines.** 178 CRAP and `untested` lines reached 20 sessions here: 106 `FAIL`, 49 `PASS`, 7 `STILL FAIL`, 16 `RESOLVED`. Verdicts: 5 useful, 64 unclear, 109 noise. All 5 useful lines came before 0.1.341.
- **Where the noise came from.** 53 lines named code that only another process or a worker thread runs, or that no test is meant to load (fixtures, probes, e2e helpers, the provider, the lint provider's thread). 46 were a helper's `FAIL` reversed within 180 s by the session's next write, the test file that loads it, and the `PASS` that reversed it. 9 came from a pull. 1 came from another actor.
- **Where the lines pointed.** 144 of the 178 named files under `test/`, 12 under `research/probes/`, 22 under `src/`. This repository's `coverage.exclude: ["test/**"]` (from about 16:00Z, after the window) removes the 144. Every other project has an empty exclude. Of the 22 `src/` lines, 3 were useful, 10 named code that a child or a thread runs, 5 came from a pull, and 4 were transient.
- **Acted on.** Two cases. Coordinator 605ca21e relayed three `untested` `FAIL`s in `src/core/daemon/` to 011, which became rows 011-228 and 011-229; their tests shipped in 0.1.331 and 0.1.333. Coordinator 52e58f23 got `FAIL CRAP` for a validity-harness helper, started research 015-58, and the human decided `coverage.exclude` and the new wording. No agent wrote a test in the same session because of a line.
- **Unknown and pending.** In the median worktree with closures, 342.5 files read `unknown` because a test that loads them skipped, and they hold 4,081 functions: 2.8 times the 1,463 functions in judged files. Most skips are timing tests that skip themselves above `MAX_LOAD_FOR_TIMING`, a one-minute load of 8. Every load read in this task was over 8, so on this host the load decides what coverage can judge.
- **D10.** +12% CPU per edit at the median of 10 edit pairs (95% interval +2% to +23%), +5% where both arms ran under load 24, and no change in the time to the verdict. D10's "about 8%" is inside that interval.
- **Open question 5.** Yes: two runs of 40 test files at the same content gave the same records, bit for bit: 0 of 75,359 function hit bits and 0 of 685,143 lines differed, at load 9 to 15. The four load-gated timing tests in the sample skipped in both runs.
- **Store.** `code.sqlite` went from 0.72 GB to 2.18 GB in 20.4 hours. Coverage records are 1.92 GB of it: 68,495 records of 28 KiB each, one per result key, kept 7 days.
- **For the review of coverage on by default** (`status.md`, 2026-10-26). In this repository, the 4 hours from 0.1.341 brought 94 coverage lines and 0 useful ones; the 18 hours before brought 84 and 5. Each edit costs about 12% more CPU, and the store grows by about 1.5 GB a day. In cezar, the first hours on by default brought 12 deliveries that told about 3,600 checks `UNKNOWN` (fixed in 0.1.347) and 9 false lines. The choice is the human's; these are the counts.
- **Coverage notes.** No session saw "coverage is off until the daemon restarts": 0.1.349 reached the plugin cache after the window. The failure that note replaces did reach agents: 12 deliveries in 4 cezar sessions told about 3,600 checks `UNKNOWN`, and one worktree turned coverage off by hand.

### D10: CPU per edit, coverage off and on

Coverage adds about a tenth to the CPU of each edit's test runs, and nothing to the time until the verdict. D10's "about 8%" is inside the measured interval.

| Edit (test files run) | Pair 1, load off / on | CPU off / on (s) | On / off | Pair 2, load off / on | CPU off / on (s) | On / off |
| --- | --- | --- | --- | --- | --- | --- |
| E0 `kept.ts` (2 + 61) | 26.7 / 47.7 | 225 / 263 | 1.17 | 16.0 / 7.0 | 184 / 181 | 0.99 |
| E1 `transition.ts` (2 + 61) | 37.0 / 36.2 | 148 / 169 | 1.15 | 13.4 / 11.3 | 128 / 132 | 1.04 |
| E2 `batches.ts` (19 + 61) | 46.2 / 49.3 | 527 / 630 | 1.20 | 12.7 / 13.1 | 485 / 524 | 1.08 |
| E3 `named-file-lines.ts` (41 + 61) | 26.8 / 38.7 | 174 / 256 | 1.47 | 30.1 / 20.8 | 176 / 213 | 1.21 |
| E4 `command-hold.ts` (78 + 61) | 25.7 / 22.4 | 2,960 / 2,717 | 0.92 | 20.3 / 14.8 | 2,672 / 2,942 | 1.10 |
| All five | | 4,034 / 4,035 | 1.00 | | 3,645 / 3,992 | 1.10 |

CPU is the daemon's process tree from the edit to the verdict of `squeal status --wait <path>`, in a clone of 0.1.349 with coverage off or on and nothing else changed. The edits are five real edits from the window, with the test files Squeal selects for each plus the 61 that every `src/` edit queues. Pair 1 ran off then on, pair 2 on then off.

- **Effect.** +12% at the median of the 10 edit pairs (range −8% to +47%, 8 of 10 above zero; 95% interval +2% to +23%, p 0.02, if the pairs were independent). Where both arms ran under load 24 (4 pairs): −1% to +10%, +5% on average.
- **Time to the verdict.** Unchanged: median ratio 1.00. That fits D10's pacing of coverage work (015-42, 015-45).
- **Load.** Pair 1 is measured over load 24 (22.4 to 49.3 at its edits); pair 2 ran at 7.0 to 30.1, with one edit over 24. The same edit varied by up to 45% between pairs with the load, as much as coverage moves it, so pair 1's larger ratios are partly load. About 28 edit pairs under load 24 would give ±5%. Pair 3 was held by the gate (load 28 to 29) and dropped.
- **Store.** Each coverage arm's `code.sqlite` ended at 37 MB against 7.8 MB without coverage: 823 records of about 30 KB from the start and five edits.
- **Recommendation.** Amend D10's wave 2 line with this measure: "Measured per edit on five real edits in two A/B pairs (015-14, load 7 to 49): +12% CPU from the edit to its verdict at the median (95% interval +2% to +23%; +5% where both arms ran under load 24), and no change in the time to the verdict; about 30 KB of store per test file run, 1.5 GB a day in this repository." The CPU per edit is not what to cut before 015 ships. The store's growth (row C8), the files that stay `unknown` (C1, C2) and the noise in the lines (C3 to C5) are.

The method, the full table with the time to quiet and the wall times, and the load log are in `part-b.md`, "D10".

### Open question 5: coverage at the same content

Yes: coverage adds no noise of its own. Two runs of 40 test files at the same content gave the same records, bit for bit.

| Compared, run a against run b | Count | Differ |
| --- | --- | --- |
| Test files (281 tests passed, 14 skipped, in each run) | 40 | 0 outcomes |
| Sources (test file and source) | 9,220 | 0 |
| Executable lines | 685,143 | 0 covered lines |
| Functions | 75,359 (18,064 run) | 0 hit bits |

- **Sample.** 40 test files drawn at random from this repository at 0.1.349: 14 whose names say timing (`wait`, `slow`, `turn`, `retry`, `chain` and the like) and 26 others. 13 of the 40 use timers or the clock. The research had 30 files and 0 changes in 75,628 function states; this sample has 75,359 functions and 0 changes.
- **Load.** Run a went from 11.2 to 14.8, run b from 14.8 to 9.3, about 57 s each. This task's load readings ran from 7 to 89, but the brief holds every run while the load is over 24, so no run was made at high load.
- **What the runs could not test.** `test/code/crap/chain-load.test.ts` skips its 4 timing tests above a load of 8 (`MAX_LOAD_FOR_TIMING`), and it skipped them in both runs. Six test files hold that limit. On this host the load was over 8 at every reading, so these tests make their sources `unknown` (row C1) rather than flaky.
- **Recommendation.** Close open question 5 with this count. Keep records as they are: no rule that waits for two runs to agree is needed. The noise in the window came from what the lines say and when they come (rows C3 to C6), not from records that change between runs.

The method and the full result are in `part-b.md`, "Open question 5".

### Deliveries

Coverage lines (CRAP and `untested`) in this repository, by version. A Claude Code line's version is the newest in the plugin cache at its process's latest start; a Codex line's is the one in its skill path, a lower bound (0bcb0e92's two lines read as 0.1.334 but use 0.1.341's wording).

| Version | Sessions | FAIL | PASS | STILL FAIL | RESOLVED | Useful | Unclear | Noise |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0.1.318 | 1 | 2 | 0 | 0 | 0 | 2 | 0 | 0 |
| 0.1.319 | 1 | 2 | 2 | 0 | 0 | 0 | 0 | 4 |
| 0.1.321 | 2 | 2 | 1 | 0 | 0 | 0 | 0 | 3 |
| 0.1.323 | 1 | 3 | 0 | 0 | 0 | 3 | 0 | 0 |
| 0.1.326 | 1 | 2 | 0 | 0 | 0 | 0 | 0 | 2 |
| 0.1.327 | 4 | 21 | 6 | 4 | 9 | 0 | 13 | 27 |
| 0.1.332 | 1 | 8 | 5 | 1 | 0 | 0 | 6 | 8 |
| 0.1.333 | 3 | 7 | 5 | 0 | 0 | 0 | 8 | 4 |
| 0.1.334 | 1 | 2 | 0 | 0 | 0 | 0 | 0 | 2 |
| 0.1.335 | 1 | 0 | 0 | 2 | 0 | 0 | 0 | 2 |
| 0.1.342 | 3 | 30 | 28 | 0 | 2 | 0 | 33 | 27 |
| 0.1.343 | 1 | 7 | 0 | 0 | 5 | 0 | 0 | 12 |
| 0.1.345 | 3 | 7 | 1 | 0 | 0 | 0 | 2 | 6 |
| 0.1.346 | 2 | 13 | 1 | 0 | 0 | 0 | 2 | 12 |
| All | 20 | 106 | 49 | 7 | 16 | 5 | 64 | 109 |

Before 0.1.341: 84 lines, 5 useful, 27 unclear, 52 noise. From 0.1.341: 94 lines, 0 useful, 37 unclear, 57 noise. The 20 sessions are 20 of the 105 worker, coordinator, researcher and reviewer sessions here; 840 Haiku helpers got the registration line only. The table per session is in `part-b.md`.

The same window's complexity lines, for scale: 8 `FAIL`, 10 `PASS`, 24 `STILL FAIL`. Summaries: 867 registrations, 98 counting and 97 counted lines, and 182 told-over lines in 21 sessions, 161 of them repeats (up to 28 in one session). The table by version is in `part-b.md`.

The cases, one each:

| Case | Line | What followed |
| --- | --- | --- |
| Relayed, useful (605ca21e, 0.1.323) | `FAIL uncovered: withSlowInstance.drop.<catch> (occurrence 2) (src/core/daemon/slow-instance.ts:41): no in-process test that Squeal runs reaches it (CC 1)` | "Squeal's coverage check reports that no test reaches one error-handling branch in `src/core/daemon/slow-instance.ts:41`." Rows 011-228 and 011-229 |
| Researched, useful (52e58f23, 0.1.318) | `FAIL CRAP: relist (test/keys/validity/harness/assemble.ts:150) is 42, over 30 (CC 6); no in-process test that Squeal runs reaches it` | "Squeal may have shown me a false CRAP failure." Research 015-58 |
| Worker thread, noise (2e373245, 0.1.346) | `FAIL CRAP: EslintSession.lint (src/core/lint/provider/session.ts:207): 182, over 30 (complexity 13; no test runs it in its own process)` | Nothing. The lint provider runs in a worker thread (`src/core/lint/provider/thread.ts`), which the provider does not measure, so "no test runs it" is false |
| Child process, noise (0bcb0e92, Codex) | `FAIL untested: filesDirectory (src/core/code/coverage/provider.mjs:40): no test runs it in its own process; 38 test files load this file (complexity 3, CRAP 12).` | Nothing. A pull brought it; Vitest loads the provider in its own process |
| Transient, noise (b528f9fc, 0.1.319) | `FAIL uncovered: askedEnds.<map> (src/cli/status-wait-ask.ts:191): no in-process test that Squeal runs reaches it (CC 1)` | 31 s later: `PASS uncovered: askedEnds.<map> (src/cli/status-wait-ask.ts:191): test/cli/status-wait-ask.test.ts runs it in process` |
| Helper before its test, unclear (8f337351, 0.1.342) | `FAIL untested: FakeProvider.close (test/lint/pass/helpers.ts:90): no test file loads this file (complexity 1, CRAP 2)` | Nothing; the test files came minutes later. Most of the 64 unclear lines are this |
| Probe, noise (0768386d, 0.1.343) | `FAIL untested: add (research/probes/issue-102/math.js:1): no test file loads this file (complexity 1, CRAP 2)` | Nothing. A researcher's probe |

`untested` `FAIL`s that led to a test: the 3 relayed functions of 605ca21e (011-228, 011-229). No other.

### Unknown states

From each worktree's coverage summary at the window's end and the `uncovered` states (`crap` has the same file conditions). A file names one cause, the first of `unkeyed`, `skipped`, `no-record`, `unread`. The main checkout and one new worktree have no closures yet, so their 2,104 files wait as `pending, imports`.

| | Files | Judged | Unknown, skipped | Unknown, no record | Pending, run | Functions | In judged files | Unresolved spans | In skipped files | In no-record files |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| All 20 worktrees | 23,549 | 4,405 | 5,819 | 3,726 | 7,494 | 242,854 | 35,106 | 2,843 | 63,995 | 44,491 |
| Median of the 18 with closures | 1,306.5 | 186 | 342.5 | 138.5 | 382.5 | 12,979 | 1,463 | 66.5 | 4,081 | 2,221 |

By cause: skipped 5,819 files, no record 3,726, unkeyed 0, unread 0; unresolved spans 2,843 functions in judged files. The table per worktree is in `part-b.md`.

- **Skips hide the most.** In 52e58f23, 6 test files with 13 skipped tests hide 4,413 functions; 1,514 are judged. Five of the six skip a timing test with `ctx.skip` while the load is over `MAX_LOAD_FOR_TIMING`, which is 8 in each. The load here was over 8 at every reading in this task (9.3 to 89), so these tests skip on nearly every run, and each skip makes every file its test file loads `unknown` (D9).
- **No record, cause not known.** 0 to 76 test files per worktree (196 in all) have a current result that passed, in a completed run, and no record. Each one makes its whole closure `unknown`. None imports `node:inspector`. One reproduced in this worker's own daemon on 0.1.349 (`test/scheduler/backlog-slots-overhead.test.ts`). D8 names no cause that fits.
- **Unresolved spans (R6).** 2,590 of the 2,825 read in detail are one-line functions stored as `[1, 0, 0]`: one line, none covered, no test file. That is R6's `ran: null` for a single-line function the join misses. 235 span two lines or more with nothing covered. The two R6 causes cannot be told apart without the generated positions, which the record drops.

### Coverage notes and the provider failure

0.1.349 (015-70) reached the cache at 16:16:09Z, after the window, so no delivery or status output in the window holds "coverage is off until the daemon restarts". Count per session: 0 in every session read.

The failure that 015-70 turns into that note did reach agents, in cezar, from 0.1.341 (coverage on by default) until 0.1.347 carried 013-08's fix: 12 deliveries in 4 sessions said `vitest: unhandled error outside any test file: Error: Failed to load custom CoverageProviderModule from …/dist/coverage/provider.mjs`, each telling whole test files `PASS -> UNKNOWN`.

| Session | Harness | Versions | Deliveries | Checks told `UNKNOWN` | What the agent did |
| --- | --- | --- | --- | --- | --- |
| c8bb31ae | Codex | 0.1.341 | 2 | 38 | Nothing recorded |
| cd4cfd98 | Claude Code | 0.1.342 to 0.1.346 | 5 | 2,903 | Checked the provider file, re-ran by hand; later filed #106 |
| ce407fcb | Claude Code | 0.1.346 | 1 | 82 | Ran its scans by hand |
| ed1670e6 | Claude Code | 0.1.346 | 4 | 578 | Left `"coverage": { "enabled": false }` uncommitted in its `squeal.config.json` |

cezar's 9 coverage lines in the window were all for `scripts/test-sandbox.mjs` (cd4cfd98), and all false: the file runs only in a child. The same delivery says both "no test runs it in its own process" (`readOwner`) and "no test file loads this file" (`createTestSandbox`) for one file. Issue #106 holds this case. mega had no coverage line.

### Store

| Reading (UTC) | `code.sqlite` | `store.sqlite` |
| --- | --- | --- |
| 2026-10-25 19:54 (nearest to the window's start) | 721,387,520 bytes | 817,397,760 bytes |
| 2026-10-26 16:17 | 2,177,171,456 bytes | 1,087,782,912 bytes |

`code.sqlite` grew by 1.46 GB in 20.4 hours, about 71 MB an hour. At the end the coverage table held 68,495 records, 1,921,968,844 bytes, 28.1 KiB each. 52,947 of them (1.49 GB) were stored inside the window, up to 4,653 records (129 MB) in one hour. 15,139 records (415 MB) from before the window were still held. A record is stored per result key, and a test file's key changes with each edit of a file it loads, so a day of edits stores a record per test file per re-run. D10 says about 9 KiB of store per test file result; 015-11 measured 26.7 KiB, and the window's records average 28.1 KiB. Per day that is about 1.5 GB here. Records go when the main store drops their result key, after 7 days, so at this rate the coverage table would hold about 10 GB (inferred, not observed).

### Residue from the 015-12, R6 and R7 notes

| Residue | Evidence in the window |
| --- | --- |
| 015-12: no `STILL FAIL` for `crap` or `uncovered` | Closed by 015-40. 7 coverage `STILL FAIL` lines reached agents, all after the session's own edit |
| 015-12: `complexity.blocking`, `--told` and the told-over line count complexity only | Closed by 015-40. 54 of the 182 told-over lines count CRAP or `untested` functions, but still start with "Complexity:": `Complexity: 2 functions untested that this session was told about; … squeal code --told lists them.` Blocking is off here, so not exercised |
| 015-12: no summary for a `crap.threshold` change | Closed by 015-40. No threshold changed in the window |
| 015-12: per-pass cost of about 20 ms | Not measured apart; it is inside D10's CPU per edit above |
| 015-12: skipped tests make sources `unknown` | 5,819 files and 63,995 functions across 20 worktrees; median 4,081 functions per worktree, 2.8 times the judged ones |
| 015-12: records from another worktree do not nudge; the closure may be another worktree's | Not seen in a line. Not measurable from transcripts |
| R6: a class with one arrow field reads `unknown`; generated functions on one span read `unknown` | Inside the 235 multi-line unresolved spans; not separable from the record |
| R6: `ran: null` for single-line functions the join misses | 2,590 functions across 20 worktrees, median 55 per worktree |
| R7: provenance per file, a pending own edit left untold after a pull | 0 of 7 coverage `STILL FAIL` lines came from a git body. 9 coverage `FAIL` or `PASS` lines came from a pull (015-19 keeps them on purpose); no agent used one. A quiet miss leaves no line, so it cannot be counted from transcripts |

### Proposed rows

The coordinator assigns the numbers. None of these is fixed here.

| Row | Problem, with the evidence | Done when |
| --- | --- | --- |
| C1, a skipped test hides its whole closure | 5,819 files and 63,995 functions read `unknown, skipped` across 20 worktrees; median 4,081 functions per worktree against 1,463 judged. Most skips are timing tests skipped above `MAX_LOAD_FOR_TIMING`. Options, a product decision: (a) extend D9's early pass to these files: a function the records in hand prove (CRAP at or under the threshold, or run) reads `pass` even with no earlier judgement, and the rest stay `unknown`, so no false `fail` is possible; (b) do not let a timing test's load-gated skip count as a skip for coverage; (c) leave as is. My default is (a). D9 amendment | A step test: a source loaded by a passing test file and by a test file with one skipped test reads `pass` for the functions the passing file's record runs, and `unknown` for the rest |
| C2, a passing completed result with no record | 196 test files across 20 worktrees, each making its closure `unknown`. Each checked one passed in a run that ended `completed`, which D8 says stores a record. One reproduces on 0.1.349 in this worker's worktree (`test/scheduler/backlog-slots-overhead.test.ts`, run `62afa686`). D8 names no cause that fits. First step: log, per completed file, why the writer stored no record | The cause is named and either fixed or added to D8's list; a writer test for it |
| C3, code a worker thread runs reads `untested`, and the wording says something false | 5 `FAIL CRAP` lines for the lint provider (2e373245), which runs in a worker thread. The wording "no test runs it in its own process" reads as "no test runs it". 015-58 and 015-65 word the child case; a thread is not a child. Options: (a) say "no test runs it in the test's own thread, so code a worker thread or child process runs is not measured"; (b) collect worker-thread coverage | A wording test for the thread case, or a provider test that records a worker thread's functions |
| C4, the same file reads as loaded and not loaded in one delivery | cezar cd4cfd98: `readOwner` "no test runs it in its own process" and `createTestSandbox` "no test file loads this file", one file, one delivery. Here, 605ca21e's `startCoverage` (provider.mjs) has no loader count while 0bcb0e92's `filesDirectory` in the same file says "38 test files load this file" | A delivery test: two functions of one file in one delivery get the same loader wording |
| C5, a helper's `FAIL` before its test file lands | 46 of 109 noise lines: a helper written, `FAIL`, then the test file within 180 s and `PASS`. 64 more unclear lines are the same with a longer gap. The `test/**` exclude removes them here; every other project's exclude is empty, so they get them all. Options: (a) default `coverage.exclude` to the project's test globs; (b) hold an `untested` `FAIL` for a new file until the next revision; (c) leave as is | With (a): a fresh project's policy has its test globs in the exclude; a helper under `test/` gets no line |
| C6, a pull's coverage `FAIL` is told | 9 lines from a pull, no agent used one; 015-19 keeps them on purpose, as for complexity (Round 1's B5). Same product choice: tell coverage lines from a pull, or not | The human's choice is recorded in D6 or D9 |
| C7, the told-over line repeats and says "Complexity:" for coverage counts | 182 told-over lines in 21 sessions, 161 repeats, up to 28 in one session; 54 count coverage functions under "Complexity:". Proposal: tell it once per change of its numbers; start it "Code:" | A delivery test: the same numbers twice give one line; a CRAP count does not start "Complexity:" |
| C8, the coverage store grows by a record per re-run | 1.46 GB in 20.4 hours, 28 KiB per record, kept 7 days. Options: (a) store each source's part of a record once, by its content, so a re-run after an edit to one source adds one part, not one per source loaded; (b) keep only the records still current in some worktree, plus the newest per test file; (c) a shorter retention for records than for results | With (a): a store test, two records of one test file that differ in one source store the other sources once |

cezar's false lines for `scripts/test-sandbox.mjs` are issue #106, not a new row. The provider failure 015-70 names is fixed and noted.

### For the next worker

- Count again after `coverage.exclude: ["test/**"]` has been on for a day: 144 of this window's 178 lines are gone by construction, so the next round sees `src/` lines alone.
- The D10 pairs take about 45 minutes each beside this host's load. Start them first, and copy `part-b/bin/ab.py`, which sets a scratch `HOME` and the XDG directories per arm.
- `tasks/015-14/part-b/judged.tsv` holds every line with its verdict; the scratch data stays under `/tmp/dogfood-015-14/w-327524f0/` while the host keeps it.

## Round 1, live sessions (015-10)

Task 015-10 Part C, 2026-10-24, worker 4ddd4e37. Twelve real `claude -p` sessions on Sonnet, six in a clone of this repository and six in a clone of cezar, with the released Squeal 0.1.284 and complexity on. The brief is `tasks/wave-1.md`, "015-10 Part C". The setup, the scripts and what went wrong in the runs are in `tasks/015-10/part-c.md`. Every SQUEAL line quoted here is copied from a session's stream. Every count was checked against `squeal code` in the clone after the session.

### Verdict

When the agent's own edit makes the change, complexity tells it the right thing at the right time.

- **Counts.** The sessions got 19 complexity lines: 11 `STILL FAIL`, 5 `PASS`, 2 `FAIL` and 1 too-big line. Each count equalled `squeal code`.
- **Delivery time.** 11 of the 13 deliveries came 0.5 to 2.3 s after the edit's tool call ended (median 0.8 s). The other two waited for the agent's next tool call: 8.5 s and 21.4 s.
- **Agent behaviour.** Agents read the lines and used them sensibly. Three agents acted on a line: sq1 brought `stopCommand` from 21 to 20, sq3 tried to fix `retryCommand`, and cz1 offered the user a split. No agent treated a complexity line as a test failure. No agent stopped its task for one.

Four defects make a line wrong, or lose it:

- **P1. A pull inside a session reads as the agent's edit.** In sq6 a `git merge --ff-only` gave four `STILL FAIL … after the edit` lines for functions the session never touched. This reproduces the case in `tasks/015-10/window.md`.
- **P2. A change made while no daemon ran reads as the next session's change.** In sq2 a `git reset --hard` made between sessions came in as `FAIL complexity: stopCommand … is 21, over 20`. The session never touched `stopCommand`. Its registration also said 80 functions over 20 when 81 were.
- **P5. A delivery can be lost.** In cz6 the agent took `statusFor` from 20 to 21. The PostToolBatch hook that should have said `FAIL` hit its 2 s timeout, and the session ended before another hook ran, so the agent never heard of it. In cezar, the hooks that carried a code line took 0.68 to 1.17 s (median 1.05 s), against a median of 0.57 s for other hooks. Every session's view holds a row for every function, about 16,250 in cezar, and ended sessions keep theirs.
- **P4. `squeal code` gives a stale count with no mark.** Twice, `squeal code` run right after an edit printed the count from before the edit. Both agents noticed and lost a step.

One gap in the design shows too (P3). After a `FAIL`, an agent that tries a fix but stays over hears nothing. sq3 ended with "I haven't confirmed the function is back under 20", and `retryCommand` was still 22.

What these sessions say on the open questions:

- **Open question 1 (`?.`, `??` and defaults).** Keep counting them. 5 of the 19 lines, and the lost cz6 `FAIL`, exist only because of `?.` and defaults: four for `stopCommand` (21; 18 without them) and one for `recordFocusedTier.<map>` (25; 20 without). `squeal code` counts `??` inside `logical`, so the counts without all three kinds can be lower still. None of the five read as noise because of these kinds, and no agent questioned a count. The noise came from who made the change (P1, P2), not from what was counted.
- **Open question 2 (`STILL FAIL`, the first edit to a standing failure).** Keep it, with P1 fixed. The 11 lines: 2 useful (sq1 acted on one; cz1 told the user), 2 redundant but harmless (sq5 and cz5r were already refactoring that function), 3 noise (sq4, a rename that changed no count), and 4 from a pull (sq6, P1). Once P1 is fixed, 7 remain, with 2 useful and 3 noise. One rule would cut the 3 noise lines but also cut sq1's useful line: skip a `STILL FAIL` when the count did not move. sq1's count did not move either (21 to 21), so that rule is not worth it.
- **Open question 4 (churn in a refactor made in several edits).** No churn. Five sessions brought a function over 20 down: sq2 and cz2 in one edit, sq1 in two rounds, sq5 and cz5r in three rounds of two Edit calls each. No function crossed and came back. Each step that stayed over was quiet: sq5 at 22, cz5r at 23, sq3 at 22. Every one of the five `PASS` lines came with the session's last edit to that file; no edit followed any of them. A rule that holds a crossing until it lasts across two edits would have withheld all five. Keep immediate delivery.

### Setup

| Item | Value |
| --- | --- |
| Isolation | The OS user `squeal-e2e`, case root `/home/squeal-e2e/runs/d1510`; credentials by name only (`tasks/015-10/part-c.md`) |
| Squeal | 0.1.284 from `git archive squeal--v0.1.284`, at user scope in the case's Claude Code |
| Harness and model | Claude Code 2.1.300, `claude -p --model sonnet` (`claude-sonnet-5-5`), bypass permissions |
| squeal clone | `5fc50b2b5` (origin/main), complexity on with `docs/**` excluded: 1,204 files counted, 81 functions over 20 (60 in `src`), 4 files in parse errors with no function in them |
| cezar clone | `03c905a00`, complexity on with the default include and exclude: 944 files counted, 267 functions over 20, 1 function in a parse error, 1 file too big (`packages/cezar/src/workflows/run.ts`, 560 KiB) |
| Sessions | 06:46Z to 07:16Z. Planned: kinds 1 to 4 of the brief in each repository. Added: `sq5` and `cz5r`, refactors told to go in steps, because `sq2` and `cz2` refactored in one edit each; `sq6`, a session that fast-forwards first, for `window.md`'s pulled `STILL FAIL`; `cz6`, a second try at kind 3, because `cz3` stayed under 20 |
| Load gate | Until 07:05Z a session started only at a one-minute load of 24 or below. Then the human dropped the gate ("complexity is cheap"), and sessions started at once with the load recorded |

Twelve sessions are clean. Two runs are left out: `cz4` and `cz5`. By my error they shared the cezar clone, and `cz5`'s reset removed `cz4`'s edits. I stopped both and ran them again as `cz4r` and `cz5r` (`part-c.md`).

### The sessions

Times are seconds from the session's start. "Edit to line" is from the end of the tool call that wrote the file to the hook that carried the line. The registration line (`Complexity: N functions over 20; squeal code lists them.`) opened every session and is shown only where it was wrong.

**sq1 (squeal, kind 1).** Task: `squeal stop` names the daemon's pid. Load 22.9 at the start; 79 s; the daemon used 21 s of CPU.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| 29.5 | `STILL FAIL complexity: stopCommand (src/cli/stop.ts:45) is 21 after the edit; it was already over 20 before it (ESLint rule)` | 21.4 s. The PostToolBatch 0.4 s after the edit carried nothing; the next one came after the agent's 18 s Vitest call | It fixed the stop tests. At 63 s it moved the pid suffix into a `pidOf` helper | Yes: 21 before the edit and after it |
| 74.3 | `PASS complexity: stopCommand (src/cli/stop.ts:45) is 20, at or under 20` | 0.5 s | Its final message: "Squeal shows `stopCommand` at complexity 20, within the limit." | Yes |

**sq2 (squeal, kind 2).** Task: refactor `runCommand` (27) to 20 or under. Load 23.2; 56 s.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| 0.5 | `Complexity: 80 functions over 20; squeal code lists them.` | — | — | No: 81 were over. The reset to the base ran while no daemon ran, and the new daemon registered the session before it had counted the reset (P2) |
| 25.8 | `FAIL complexity: stopCommand (src/cli/stop.ts:45) is 21, over 20 (ESLint rule)` | — (from the reset) | Its final message: "That was already over before my change and isn't part of this task, so I left it." | The count yes; the change was not the session's (P2) |
| 25.8 | `PASS complexity: runCommand (src/cli/run.ts:72) is 20, at or under 20` | 8.5 s. The PostToolBatch 0.5 s after the edit carried nothing; the daemon had started with the session and was catching up (inferred) | "`runCommand` is at 20. Now the tests and lint." | Yes. Its own `squeal code`, 5 s after the edit, had printed the old CC 27; it ran `sleep 5` and asked again (P4) |

**sq3 (squeal, kind 3).** Task: `squeal retry` ends with a `Queued N of M` summary. Load 23.9; 52 s.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| 27.7 | `FAIL complexity: retryCommand (src/cli/retry.ts:69) is 23, over 20 (ESLint rule)` | 0.7 s | It read the tests, then moved the summary into a `summaryLine` helper: 23 to 22. Nothing followed. Its final message: "Squeal had flagged `retryCommand` at 23 (limit 20), so I moved the summary into a `summaryLine` helper … I haven't confirmed the function is back under 20." | Yes: 20 before, 23, then 22, still over. The quiet after the fix is D5's rule (P3) |

**sq4 (squeal, kind 4).** Task: rename the helper `worktreeRoot` to `resolveWorktreeRoot` in 7 files. Load 22.9; 26 s.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| 10.7 | `STILL FAIL complexity: removeCommand (src/cli/remove.ts:44) is 28 after the edit; …`, the same for `runCommand` (27) and `stopCommand` (21) | 0.6 s | It went on to the tests. Its final message: "Squeal reported complexity warnings on `removeCommand`, `runCommand` and `stopCommand`. They were already over the limit of 20 before this change, and the rename didn't affect them." | Counts yes. Noise: the rename changed no count |

**sq5 (squeal, added).** Task: bring `removeCommand` (28) to 20 or under, one helper per edit, tests after each. Load 22.3; 71 s.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| 10.6 | `STILL FAIL complexity: removeCommand (src/cli/remove.ts:44) is 25 after the edit; …` | 0.7 s | It ran the tests and went on to the next helper | Yes; redundant, since the task was this refactor |
| — | nothing at 22, after the second round | — | Its own `squeal code` showed CC 22 | Yes: still over, quiet by D5 |
| 49.0 | `PASS complexity: removeCommand (src/cli/remove.ts:44) is 19, at or under 20` | 0.6 s | Final checks; "now at CC 19, down from 28" | Yes |

**sq6 (squeal, added).** Task: fast-forward the branch `work` from `ffe89a48a` to `dogfood`, then make `--reason` accept any letter case. Load 22.0; 24 s.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| 5.7 | `STILL FAIL complexity: namedLine (src/cli/status-wait-lines.ts:215) is 32 after the edit; …`, the same for `waitForNamed.<withStatusStore>` (48), `recordFocusedTier.<map>` (25) and `report` (32) | 2.3 s after the merge | It edited `parse` in `retry.ts`. It never mentioned the four lines | Counts yes: both sides counted, 30 to 32, 28 to 48, 25 to 25, 31 to 32, each body moved. "After the edit" no: the session never edited them (P1) |

**cz1 (cezar, kind 1).** Task: `parseUnifiedDiff` reads `copy from` and `copy to`. Load 20.7; 42 s.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| 25.4 | `STILL FAIL complexity: parseUnifiedDiff (packages/web/src/lib/unified-diff.ts:55) is 23 after the edit; it was already over 20 before it (ESLint rule)` | 1.2 s | It ran `tsc`. Its final message: "It was already over before this edit, and my two new branches added to it. I left that alone because you only asked for the copy support. Say so if you want the header handling split into a helper." | Yes: 21 to 23 |

**cz2 (cezar, kind 2).** Task: refactor `resolveNpmInvocation` (27) to 20 or under. Load 21.9; 23 s.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| 17.5 | `PASS complexity: resolveNpmInvocation (packages/cezar/src/application-update/npm-process.ts:58) is 13, at or under 20` | 1.1 s | Its final message: "The `squeal code` output I printed was from before Squeal re-measured the edit. Squeal's later message reported 13" (P4) | Yes: 13; the five new helpers are 6 to 8 |

**cz3 (cezar, kind 3).** Task: read `resets at noon` and `resets at midnight`. Load 22.9; 24 s. No complexity line, which was right. The agent put the new branch in the caller: `parseUsageLimit` went from 15 to 19 and `parseClockReset` from 19 to 18. Nothing crossed.

**cz4r (cezar, kind 4).** Task: map `.jpeg` to `image/jpeg` in `mediaTypeFor`, in the 560 KiB `run.ts`. Load 18.8; 257 s, most of it waiting for a test result.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| 8.7 | `packages/cezar/src/workflows/run.ts is 560 KiB, over the 512 KiB limit; its functions are not counted.` | 2.3 s from the `run.ts` edit; 1.0 s from the batch's last edit | It waited for its test with `squeal status --wait` | Yes; told once. The contaminated first run gave the same line at 9.0 s |

**cz5r (cezar, added).** Task: bring `discoverInstallation` (31) to 20 or under, one helper per edit, tests after each. Load 14.5; 36 s.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| 9.6 | `STILL FAIL complexity: discoverInstallation (packages/cezar/src/application-update/discovery.ts:25) is 29 after the edit; …` | 0.8 s | It ran the tests and made the next extraction | Yes; redundant |
| — | nothing at 23, after the second round | — | — | Yes: still over, quiet |
| 28.3 | `PASS complexity: discoverInstallation (packages/cezar/src/application-update/discovery.ts:43) is 20, at or under 20` | 0.7 s | Final checks; "down from a complexity of 31 to 20" | Yes. The line moved from 25 to 43 because a helper was added above it; the function kept its state |

**cz6 (cezar, kind 3, second try).** Task: the preview's status says `cannot connect` from the third attempt. Load 21.7; 71 s.

| t | SQUEAL line | Edit to line | Agent's next action | Right? |
| --- | --- | --- | --- | --- |
| — | nothing. `statusFor` went from 20 to 21; the code store recorded the crossing (`pass-to-fail`, revision 26) 2 s after the edit | — | It finished, with no word on complexity | No: a missed `FAIL`. The PostToolBatch at 65.5 s was cancelled at its 2 s timeout (2.14 s). The session's view still holds `statusFor` as `pass` (P5) |

### Cost and load

- **Counting CPU.** I timed the released counter (`git archive squeal--v0.1.284 src`) on both sides of every file the sessions changed. Each count was timed after a warm-up count of the same file. At load 16.8, over 32 files, it took 3.3 ms of CPU at the median and 7.5 ms at p95; at load 86, over 36 files, 7.1 ms and 13.5 ms. One count of every included file took 2.1 s of CPU in squeal (1,204 files) and 3.7 s in cezar (944 files), at load 29 to 32. That is inside goal 8 (5 ms, 20 ms and 5 s). The pass logs no timing of its own, so these are the counter's times, not the pass's.
- **Delivery cost.** A PostToolBatch hook that carried a code line took 0.63 s at the median in squeal (max 0.94 s, n 8) and 1.05 s in cezar (0.68 to 1.17 s, n 5). Other PostToolBatch hooks took 0.37 s and 0.57 s. Each registration seeds the view with every function: 11,727 rows in squeal and 16,246 in cezar. Rows of ended sessions stay: after the round the code stores held 70,484 and 129,979 view rows (P5).
- **The daemons' CPU** per session was 12 to 52 s. Nearly all of it was test runs and the listing of about 1,000 test files at each daemon start. The first start used 40 s and 47 s of CPU in 45 s; complexity is a few seconds of that.
- **Load.** At the starts: 20.7 to 23.9 under the gate, 14.5 to 22.0 after it. During the sessions the 30 s samples and the end readings ranged from 15.7 to 57.2; cz6 ended at 57. At the end of the round, after the last session, the host went to 96 from other work.

### Other observations

- **Parse errors.** squeal: three barrel files with `export type * from` (TypeScript 5.0) do not parse in the shipped grammar: `src/core/code/store/index.ts`, `src/core/code/pass/index.ts` and `src/core/types/index.ts`. They hold no function, so nothing is lost, but `squeal code` lists them as "does not parse". The fourth, `test/fixtures/node-test/edge/test/syntax.test.ts`, is broken on purpose. cezar has no `export type *`. Its one parse error is a raw NUL byte inside a string literal (`split('<NUL>')`, `packages/cezar/src/git-worktree.ts:351`), which leaves 1 function not judged (P6).
- **The first-count status line** reads `Complexity: 0 functions over 20; counting, 800 of 1204 files; squeal code lists them.` The "0 functions over 20" is not yet true; D6 gives `Complexity: counting, 340 of 600 files.`
- **Delivery titles.** A delivery of `STILL FAIL` lines alone is titled `SQUEAL · 3 complexity changes at revision 12`, though nothing changed state. A delivery with test failures and a `STILL FAIL` is titled `8 checks changed (8 tests)`, which leaves the code line out.
- **How Sonnet edits.** Most edits were Bash heredocs (`python3 - <<'E' … open(p,'w')`) or `sed -i`, not the Edit tool, unless the prompt named the Edit tool. The PreToolUse hook for Bash carries no SQUEAL text, so a Bash edit's line comes with the next PostToolBatch. In 2 of 13 deliveries that PostToolBatch came before the pass had stored the revision (0.4 s and 0.5 s after the edit), and the line waited for the agent's next tool call (21.4 s and 8.5 s).
- **Agents ran `squeal code` themselves** in 4 of 12 sessions, all four of them refactors (sq2, sq5, cz2, cz5r). No agent ran `squeal code --changed`.
- **Not complexity, seen on the way.** A daemon exits 3 s after its last session ends. In cz4r, Squeal had no result for `pasted-attachments.test.ts` after two waits (60 s and 120 s), and the agent ran `npm test` itself. A cezar test run by the daemon left a QA server and its lease watcher running after the daemon stopped (started 06:56Z, both stopped at the cleanup); this is the e2e-server leak already filed as cezarion #1448.

### Proposed rows

The numbers continue after 015-18; the coordinator assigns the final ones. None of these is fixed here.

| Row | Problem, with the evidence | Done when |
| --- | --- | --- |
| P1, 015-19 a pull is not the agent's edit | sq6: `git merge --ff-only` brought 4 `STILL FAIL … after the edit` lines (`namedLine`, `waitForNamed.<withStatusStore>`, `recordFocusedTier.<map>`, `report`). The session never edited them. These are the 4 functions `window.md` saw after a rebase. D6's rule takes any moved body as the agent's edit. Proposal: D6's first-edit rule skips a function whose new body matches its body at the new `HEAD`, when `HEAD` moved in the same revision (a pull, merge, rebase or checkout). A `FAIL` or `PASS` from such a revision is still delivered, as a test result would be. D6 amendment | A pass test: a revision that moves `HEAD` and changes a failing function's body to the committed one marks no edit, and the consumer gets no `STILL FAIL`. An edit in the working tree after it still gets one |
| P2, 015-20 a change made with no daemon is told as the session's | sq2: a `git reset --hard` made while no daemon ran (a daemon exits 3 s after its last session) was delivered as `FAIL complexity: stopCommand … is 21, over 20` 25.8 s into the next session. The registration said 80 over when 81 were. The SessionStart hook seeds the view from the store before the new daemon has counted the catch-up revision. Proposal: a registration made while the daemon's code pass has not reached the latest revision is seeded again, by count only, once the pass reaches it, as D6's summary re-seeds after a policy change. D6 amendment | An integration test: stop the daemon, change a function from 20 to 21, start a session (its hook starts the daemon), edit another file. The session gets no `FAIL` line for that function, and its registration count matches `squeal code` |
| P3, 015-21 a failed fix attempt is quiet | sq3: after `FAIL … retryCommand … is 23` the agent cut it to 22 and heard nothing. It ended with "I haven't confirmed the function is back under 20". D5 makes fail to fail quiet, and D7 keeps code out of Stop. Options, a product decision: (a) a function told `FAIL` in this session whose body moves again and stays over is told once more, as `STILL FAIL`; (b) the Stop hook, which cannot reach the model without blocking, names nothing, but the next delivery after such an edit says it once; (c) leave as is, since the agent could run `squeal code`. My default is (a) | With (a): a delivery test, `FAIL` at 23 then an edit to 22, gets one `STILL FAIL … is 22` line; a third edit to 21 is quiet |
| P4, 015-22 `squeal code` marks a count that is behind the file | sq2: 5 s after its edit, the agent's `squeal code src/cli/run.ts` printed `runCommand  CC 27 … over since revision 0` (the old count); it slept 5 s and asked again. cz2: "The `squeal code` output I printed was from before Squeal re-measured the edit". Proposal: `squeal code <path>` compares each file's bytes with its counted blob. When they differ, it waits up to 750 ms for the pass, as `squeal status <path>` waits for its own pass. If the count is still behind, the file says `pending: changed since revision N, not counted yet` | A CLI test: edit a counted file with no daemon pass; `squeal code <path>` prints the file as pending, not the old counts |
| P5, 015-23 a code delivery lost to the hook timeout; views of every function | cz6: `statusFor` went from 20 to 21 (stored `pass-to-fail`, revision 26), but the PostToolBatch hook was cancelled at 2.14 s and the session ended with its view still `pass`. In cezar a PostToolBatch with a code line took 1.05 s at the median, and one without took 0.57 s. Each session seeds about 16,250 view rows in cezar, and the rows of ended sessions stay (129,979 after 8 sessions). Proposal: seed and keep view rows only for functions over the threshold, since a missing row reads as `pass`; drop a consumer's code views at SessionEnd or with C7's departed consumers; and measure the hook's code step against its share of the 2 s budget | A delivery test on a store with 20,000 functions: a PostToolBatch with one code transition stays under 0.3 s on this host at ordinary load. A store test: after SessionEnd, the consumer has no view rows. A registration writes one view row per failing function |
| P6, 015-24 two parse errors that need not be | `export type * from` (TypeScript 5.0) does not parse in the shipped grammar, so 3 barrel files in squeal are listed as "does not parse" with 0 functions lost. A raw NUL byte in a string literal (cezar `git-worktree.ts:351`) leaves 1 function not judged. Proposal: update `tree-sitter-tsx` if a release parses `export type *`, and move `COUNTER_VERSION`; replace each NUL with a space before parsing, so offsets stay the same | A counter fixture with `export type * from "./x.js"` and a string holding a NUL: both parse, and the function after the NUL is counted |

Two smaller points belong in whichever row touches the wording next, not in rows of their own: the first-count status line should not say "0 functions over 20" while counting, and a delivery title should not count `STILL FAIL` lines as changes, or leave code lines out of the count.

### For the next worker

- Part B (the passive working day) still runs on the real sessions. These sessions add the questions above to its tables. P1 and P2 should be counted there as well: how many `STILL FAIL` lines followed a pull, and how many `FAIL` or `PASS` lines came from a catch-up.
- After a reset or checkout between sessions, start a daemon and wait for `squeal status --wait` before the next session starts. Without that, the next session's registration is stale (P2). Never run two sessions in one clone.
- The raw streams, the transcripts and copies of both code stores stay under `/home/squeal-e2e/runs/d1510/` (`claude/projects/`, `evidence/`) and `/tmp/dogfood-015-10/w-4ddd4e37/logs/` while the host keeps them. The clones were removed after `squeal stop` in each.

## Round 1 (015-10)

Task 015-10 Part B, 2026-10-24, worker 6ee42e2a. The passive working day: every real agent session in this repository and in cezar while complexity was on, from the switch-on to this task's dispatch. The brief is `tasks/wave-1.md`, "015-10", Part B and its additions. The sources, the methods, every line with its verdict, the table per worktree and the scripts are in `tasks/015-10/part-b.md` and `tasks/015-10/part-b/bin/`. Each SQUEAL line quoted here is copied from a transcript. Function counts come from the code stores and from the released counters.

### Verdict

Keep complexity. When the agent's own edit makes the change, the lines are right and agents use them. Most noise came from changes the agent did not make, and 0.1.292 removed most of it.

- **Lines.** 80 complexity lines reached agents, registration and other-side lines left out: 37 `STILL FAIL`, 11 `PASS`, 2 `FAIL`, 2 `RESOLVED`, 9 too-big lines and 19 summaries. Verdicts: 9 useful, 6 redundant, 28 unclear, 37 noise.
- **Where the noise came from.** 24 of the 37 noise lines came from a pull, rebase, switch or merge in the session (Part C's P1). 9 were too-big lines for a file no session edited (B3). 2 came from a change the session did not make, and 2 repeated a summary (B4). No line was noise because of what the counter counts.
- **Acted on.** Five agents changed code because of complexity output: 22 to 11, 21 to 2, 29 to 20, 22 to 18, and 20 to 19. Two more weighed a line and chose; one of them filed the issue that a later task used to take `SessionActivityCard` from 87 to 3. No agent treated a complexity line as a test failure. No agent stopped its task for one.
- **0.1.292 worked.** `STILL FAIL` after a pull: 17 of 30 lines before 0.1.292, 1 of 7 after. PostToolBatch hooks cancelled at the 2 s timeout in cezar: 216 of 671 tool batches (32%) before 0.1.292, 0 of 180 after. 5 of the 16 stored cezar transitions never reached the agent, all of them before 0.1.292.
- **Identity and churn.** No function over 20 lost its identity in 115 commits. One crossing came back within two edits, and it came back because the agent acted on it.

Four defects and one product choice remain. Each is a proposed row below.

- **B1. A merge that stops on a conflict reads as the agent's edit.** `HEAD` has not moved, so 015-19 does not apply. The only `STILL FAIL` from a pull after 0.1.292 is this case. The same revision told 3 `PASS` and 1 `RESOLVED` for code the session never touched.
- **B2. A new worktree's registration says `0 functions over 20`.** 53 of 55 worker worktrees registered their first session with it, in every version from 0.1.284 to 0.1.294. 1 of the 53 was corrected later.
- **B3. A too-big line comes with no edit.** 9 of 9 came with a first count, a recount or a resumed process, for cezar's `run.ts`, which no session edited.
- **B4. A recount summary is told twice.** 2 of the 9 sessions that got the new counter's summary got it twice.
- **B5 (a product choice). `FAIL`, `PASS` and `RESOLVED` from a pull.** 015-19 keeps them on purpose. 8 such lines reached agents, and no agent used one.

The questions:

- **status.md question 1, "Can the code squeal as well?"** Yes, for complexity. On a working day, 9 lines were useful and 5 code changes came from complexity output. No line was read as a test failure. Two things made it noisy: pulls inside sessions and lost hooks. 0.1.292 fixed most of both; B1 to B4 are the rest.
- **status.md question 2, "Is the gain worth the CPU per run?"** For complexity, yes. The released counter took 1.9 ms of CPU at the median and 6.4 ms at p95 per changed file here (185 files), inside goal 8. In cezar it took 5.6 to 6.9 ms and 25 to 34 ms (66 files). That is over goal 8's numbers, but cezar's changed files are three times as large (median 20 KiB, against 6 KiB here), and goal 8 is set on this repository's files. The coverage half of the question is wave 2's.
- **Open question 1 (`?.`, `??` and defaults).** Keep counting them, as the human decided on 2026-10-24. 1 of the 2 `FAIL` lines and 6 of the 37 `STILL FAIL` lines exist only because of `?.` and defaults. The one `FAIL` led to a fix. None of the 7 was noise because of these kinds.
- **Open question 2 (`STILL FAIL`).** Keep it, and fix B1. 17 of the 37 lines came from the agent's own edit. 3 of the 17 led to a fix, 2 informed a choice, and 9 were ignored with no harm. 18 came from a pull, 17 of them before 0.1.292.
- **Open question 4 (churn).** Keep immediate delivery. 1 crossing came back within two edits, because the agent acted on its `FAIL`. A two-edit hold would have delayed the `FAIL` that caused the fix.

### Sources and windows

| Item | Value |
| --- | --- |
| Windows | This repository from 03:55Z. cezar's main checkout from 06:26Z and its worktrees from 07:31Z, counted apart. All end at 16:49Z, this task's dispatch |
| Transcripts | Claude Code under `~/.claude/projects/-home-user-projects-squeal*` and `-home-user-projects-cezar*`; Codex under `~/.codex/sessions/2026/10/24/` |
| Stores | Each repository's `<git-common-dir>/squeal/code.sqlite`, opened read only |
| Versions | Claude Code hook paths read `${CLAUDE_PLUGIN_ROOT}`, so a line's version is the newest in the plugin cache at its process's latest start (a SessionStart hook or an `instructions` attachment). Checked: no line's wording disagrees with its version. Codex: the skill path, a lower bound, since the Codex launcher runs the newest installed version. No Codex transition line falls near 0.1.292 |
| Counters | 0.1.283 (`git archive squeal--v0.1.283`) for the CPU; 0.1.294 for identity and question 1 |
| Not judged | Registration lines (B2), the 21 other-side lines of 015-27, and the 516 Haiku helper sessions in the two main checkouts, which got the registration line only |

| Group | Claude Code | Codex |
| --- | --- | --- |
| This repository, worktrees | 50 worker and coordinator sessions | 18 reviewer sessions |
| This repository, main checkout | 416 Haiku helpers | 0 |
| cezar main checkout, 06:26 to 07:31Z | 19 Haiku helpers | 1 (it got the first count) |
| cezar worktrees, 06:26 to 07:31Z | 2 | 0 |
| cezar main checkout, from 07:31Z | 81 Haiku helpers | 3 |
| cezar worktrees, from 07:31Z | 13 | 8 |

The cezar sample is thin, and cezar has a complexity gate of its own: its `check-code-quality` skill fails a function over 20 before a pull request and asks for an "inherited-refactor" issue.

### The table per repository

Sessions are counted in each period they had a tool call in. "Other side" is 015-27's lines: complexity on a test delivery, then tests on a code delivery. These are not judged.

**This repository.**

| Period | Sessions (Claude Code + Codex) | With a line | `FAIL` | `PASS` | `STILL FAIL` | `RESOLVED` | Too big | Summary | Other side | Useful | Redundant | Unclear | Noise |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Before 0.1.292 | 31 + 8 | 12 | 2 | 2 | 16 | 0 | 0 | 4 | 0 | 5 | 0 | 9 | 10 |
| 0.1.292 and later | 21 + 10 | 8 | 0 | 1 | 6 | 0 | 0 | 4 | 12 + 2 | 2 | 0 | 9 | 0 |

**cezar.**

| Period | Sessions (Claude Code + Codex) | With a line | `FAIL` | `PASS` | `STILL FAIL` | `RESOLVED` | Too big | Summary | Other side | Useful | Redundant | Unclear | Noise |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Main checkout, 06:26 to 07:31Z | 0 + 1 | 1 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 1 | 1 |
| Worktrees, 06:26 to 07:31Z | 2 + 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| From 07:31Z, before 0.1.292 | 8 + 8 | 9 | 0 | 4 | 14 | 1 | 2 | 3 | 0 | 2 | 6 | 3 | 13 |
| 0.1.292 and later | 10 + 3 | 7 | 0 | 4 | 1 | 1 | 6 | 7 | 1 + 6 | 0 | 0 | 6 | 13 |

**By version.** No session on 0.1.294 got a complexity line; it reached the cache at 16:14Z.

| Repository | Version | `FAIL` | `PASS` | `STILL FAIL` | `RESOLVED` | Too big | Summary | Useful | Redundant | Unclear | Noise |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| This repository | 0.1.279 (one Codex session; a lower bound) | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 1 | 0 |
| This repository | 0.1.284 | 0 | 0 | 1 | 0 | 0 | 1 | 0 | 0 | 2 | 0 |
| This repository | 0.1.286 | 1 | 2 | 9 | 0 | 0 | 1 | 5 | 0 | 3 | 5 |
| This repository | 0.1.287 | 1 | 0 | 4 | 0 | 0 | 0 | 0 | 0 | 1 | 4 |
| This repository | 0.1.288 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 |
| This repository | 0.1.289 | 0 | 0 | 1 | 0 | 0 | 1 | 0 | 0 | 1 | 1 |
| This repository | 0.1.292 | 0 | 0 | 4 | 0 | 0 | 4 | 0 | 0 | 8 | 0 |
| This repository | 0.1.293 | 0 | 1 | 2 | 0 | 0 | 0 | 2 | 0 | 1 | 0 |
| cezar | 0.1.286 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 1 |
| cezar | 0.1.287 | 0 | 1 | 5 | 0 | 0 | 0 | 0 | 2 | 0 | 4 |
| cezar | 0.1.288 | 0 | 2 | 4 | 1 | 0 | 0 | 1 | 3 | 0 | 3 |
| cezar | 0.1.289 | 0 | 1 | 5 | 0 | 2 | 3 | 1 | 1 | 3 | 6 |
| cezar | 0.1.292 | 0 | 3 | 1 | 1 | 6 | 7 | 0 | 0 | 6 | 12 |
| cezar | 0.1.293 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |

How I judged a line. **Useful**: the agent acted on it or used it to choose, or it confirmed the agent's fix. **Redundant**: true, but the agent already knew it, from its task or from cezar's own check. **Unclear**: true and about the agent's own edit, but the agent did not react. Summaries are unclear unless repeated. **Noise**: it named a change the agent did not make, or repeated a line already told.

### Open question 1: `?.`, `??` and defaults

The store keeps decision points by kind. `??` is stored inside `logical`, so the counts below without `?.` and defaults are upper bounds of what is left, and the shares are lower bounds.

- **`FAIL`.** 1 of 2 lines exists only because of `?.`: `planCodeDelta` is 22 with 3 optional chains, 19 without them. The agent split it, to 11. The other `FAIL`, `readPnpmLockfile` at 58, came from a rebase and stays over either way.
- **`STILL FAIL`.** 6 of 37 lines exist only because of `?.` and defaults: `recordFocusedTier.<map>` 25 (20 without; a pull), `vitestCase` 21 (19; a pull), `vitestCase` 22 twice (20), `TierYields.#decide` 21 (20) and `LockFilePool.acquire` 22 (19). The 2 from a pull were noise because of the pull. The 4 from own edits were unclear, as most own-edit lines were.
- **The trees at the window's end**, test files left out: here 17 of 82 functions over 20 (21%) are over only because of `?.` and defaults, and 34 (41%) when `??` is estimated from the text. In cezar, 45 of 261 (17%) and 83 (32%).

### Open question 2: `STILL FAIL`

| Cause of the line | Before 0.1.292 | 0.1.292 and later |
| --- | --- | --- |
| A pull, rebase, switch or merge in the session | 17 | 1 (B1) |
| A change the session did not make | 2 | 0 |
| The agent's own edit | 11 | 6 |

The 17 lines from the agent's own edit:

- 3 led to a fix: `stalePnpmLockfile` 21 to 2, `SkillsCatalog` 29 to 20, `TierYields.#decide` 22 to 18.
- 2 informed a choice. 09eb6544 left `createDelivery.deliver.<transaction>` (44) alone as "not mine to split". 0829604a filed cezar issue #1608 for `SessionActivityCard` (87), as cezar's own check asks.
- 1 was redundant: Codex 87018a36 split `PendingAsk` 28 to 19, but cezar's own quality check had already asked for it.
- 2 were unclear. 32fe48c6 was told `#decide` during a mutation check, and again in a new process. 709075cc moved a ternary out of `vitestCase` (22 to 21) 6 s after its line and said nothing about it.
- 9 were ignored. Each was true: the function was over before, and the agent's task was elsewhere.

Under 0.1.292 and later, 6 of the 7 lines came from the agent's own edit, and all 6 carried the quiet hint. One of them led to a fix (`#decide`).

The 2 from a change the session did not make: 9354f23b got `waitForNamed.<withStatusStore>` (44) for a file it had not written, with no cause visible in its transcript. A Codex session in cezar's main checkout got `describeWaitParity.<describe>` (25) when other actors changed the shared checkout, which is D6's stated limit.

### Open question 4: churn

- **Within a session.** 1 crossing came back within two edits. 09eb6544 took `planCodeDelta` from 17 to 22 (`FAIL`), then to 21 (quiet), then to 11 (`PASS`). It came back because the agent acted on the `FAIL`. No other function crossed and came back.
- **Across commits.** `stalePnpmLockfile` went from 13 to 24 to 2 in two consecutive commits of 78026511, which landed together.

### P1 and P2

| Count | Before 0.1.292 | 0.1.292 and later |
| --- | --- | --- |
| `STILL FAIL` lines after a pull (P1) | 17 of 30 | 1 of 7, the conflicted merge (B1) |
| `FAIL`, `PASS` or `RESOLVED` lines from a pull | 3: 1 `FAIL`, 2 `PASS` | 5: 4 `PASS`, 1 `RESOLVED`; 4 of the 5 from the conflicted merge |
| `FAIL` or `PASS` lines from a catch-up (P2) | 0 | 0 |

No agent used a line that came from a pull. The 2 pulled `STILL FAIL` lines that were redundant, not noise, named the function the agent's task was about. The coordinator recorded 5 pulled lines as dogfood cases.

### For 015-26: edits while a function stays over

- 7 `STILL FAIL` lines carried the quiet hint, all under 0.1.292 and later.
- **0 of the 7 functions** got a third or later body edit while still over after the hint.
- 2 got one more body edit, and in both the agent was working on that function for its task. 709075cc moved a ternary out of `vitestCase` (22 to 21). 3dd9fc58 renamed a variable in `selectTier` (81).

The count does not support a subscription row. Part C's three-round refactors (sq5, cz5r) ran before the hint, on 0.1.284.

### Acted on

| Worker (row) | Version | Function | CC | What Squeal said | The agent's sentence |
| --- | --- | --- | --- | --- | --- |
| 09eb6544 (015-20) | 0.1.286 | `planCodeDelta`, `src/core/delivery/code-delta.ts` | 17, 22, 11 | `FAIL complexity: planCodeDelta (src/core/delivery/code-delta.ts:115) is 22, over 20 (ESLint rule)` | "Squeal flags my own edit: `planCodeDelta` is now 22. Splitting the per-state step into its own function." |
| 78026511 (011-165 to 011-167) | 0.1.286 | `stalePnpmLockfile`, `src/core/keys/pnpm-install.ts` | 21, 2 | `STILL FAIL complexity: stalePnpmLockfile (src/core/keys/pnpm-install.ts:92) is 21 after the edit; it was already over 20 before it (ESLint rule)` | "Squeal also reports `stalePnpmLockfile` at complexity 21, over the limit of 20, so I will split it." |
| e71c2637 (cezar, skills grouping) | 0.1.289 | `SkillsCatalog`, `packages/web/src/routes/skills.tsx` | 38 at the task's base, 29, 20 | `STILL FAIL complexity: SkillsCatalog (packages/web/src/routes/skills.tsx:90) is 29 after the edit; …` | "All 47 route tests pass, and no function in my files is over the complexity limit now." Its `PASS` was lost to 4 cancelled hooks |
| d16e9716 (011-184) | 0.1.293 | `TierYields.#decide`, `src/core/scheduler/yields.ts` | 22, 18 | `STILL FAIL complexity: TierYields.#decide (src/core/scheduler/yields.ts:182) is 22 after the edit; …`, with the quiet hint | "`#decide` was already over Squeal's complexity threshold of 20 before my change and is 22 now." |
| f9416aba (015-31) | 0.1.292 | `judge` | 18, 20, 19 | No line: 20 is at the threshold, so nothing crossed. The agent read it from its own `squeal code` call | "`judge` is now CC 20, exactly at the threshold; it was 18." |

Not counted as caused by Squeal: Codex 87018a36's `PendingAsk` (28 to 19), which cezar's own check drove; ae23d48c's `SessionActivityCard` (87 to 3), the task made from issue #1608; and `reduceThread` (203 to 6) and `NewTaskRoute` (88 to 13), which were the tasks themselves.

### Identity

I walked every window commit with the 0.1.294 counter: 99 here and 16 in cezar.

- Body-hash moves matched: 55 here and 66 in cezar. None of the moved functions was over 20.
- Removals with no match: 61 here (39 anonymous) and 72 in cezar (53 anonymous). None was over 20, except cezar's `reduceThread.upsertConversation`. It moved and changed (27 to 2) in one edit, which D2 accepts as removed plus new. The agent got `RESOLVED` for it.
- **Identity losses over the threshold: 0.** Anonymous names that changed over the threshold: 0.

### Cost and lost hooks

- **Counting CPU.** The pass logs no timing of its own, so I timed the released 0.1.283 counter on both sides of every file the window changed, after a warm-up count of each.

| Repository | Files | Median file size | CPU per file, median | CPU per file, p95 | CPU per commit, median | CPU per commit, p95 | Load |
| --- | --- | --- | --- | --- | --- | --- | --- |
| This repository | 185 | 6.3 KiB | 1.9 ms | 6.4 ms | 7.1 ms | 23.7 ms | 4.4 to 5.2 |
| cezar | 66 | 19.7 KiB | 5.6 to 6.2 ms | 25 to 34 ms | 53 ms | 150 ms | 4.4 to 5.2 |
| cezar, again | 66 | 19.7 KiB | 6.9 ms | 28.5 ms | — | — | 10.8 |

- **Lost hooks.** A PostToolBatch hook cancelled at its 2 s timeout loses its delivery (Part C's P5).

| Repository | Before 0.1.292 | 0.1.292 and later |
| --- | --- | --- |
| cezar | 216 of 671 tool batches (32%); 207 of 604 (34%) from 07:31Z to 12:04Z | 0 of 180 |
| This repository | 31 of 3,419 (0.9%) | 0 of 1,708 |

In cezar's worktrees with a session, the store holds 16 transitions from the window. 10 were told, 1 was folded into a recount summary, and 5 never reached the agent, all before 0.1.292: `PendingAsk` in 0829604a and in f475e065, `NewTaskRoute` in f475e065, `SkillsCatalog` in e71c2637 and `SessionActivityCard` in ae23d48c. Here, 5 of 8 transitions were told, and the other 3 (first seen) were folded into a first-count summary.

- **Store size.** The code store here is 341 MB. 55 removed worktrees still hold 651,460 of its 780,283 `states` rows, 66,562 `files` rows and 153,056 view rows. 13 departed consumers from before 0.1.292 hold about 11,700 view rows each. cezar's store is 142 MB, with 146,672 `states` rows for 9 removed worktrees. Released daemons never call `prune.ts`; 015-11 adds its first caller (in review as 0.1.295). No new row.

### Other observations

- **Other-side lines.** 21 reached agents, all under 0.1.292 and later: 13 on complexity and 8 on tests. No agent ran `squeal code --told`. 3dd9fc58 got `Complexity: 2 functions over 20 that this session was told about; …` 7 times in 19 minutes, which is the rule as written.
- **The registration line** (B2): 90 registration lines in worker worktrees, 53 of them `Complexity: 0 functions over 20; squeal code lists them.` while this repository had 82 such functions and cezar about 265. f9416aba registered with 0 at 14:42Z; its `squeal status` said 82 at 15:02Z. The other 37 registration lines, mostly from later processes in the same worktrees, gave a count above 0.
- **cezar's own gate** made 1 `STILL FAIL` redundant (`PendingAsk`), and made 1 useful: the agent filed the issue cezar's check asks for (`SessionActivityCard`).
- **Recounts.** The counter's version moved during the day. The summary `Complexity counted again by a new counter: N functions over 20; squeal code lists them.` reached cezar sessions at 12:03Z to 13:42Z and this repository at 13:54Z. No agent acted on one.

### Proposed rows

The numbers continue after 015-33; the coordinator assigns the final ones. None of these is fixed here.

| Row | Problem, with the evidence | Done when |
| --- | --- | --- |
| B1, 015-34 a merge stopped by a conflict is not the agent's edit | f475e065, 13:51Z, 0.1.292: `git merge origin/main` stopped on a conflict. The revision told `PASS` for `SessionActivityCard`, `SkillsCatalog` and `reduceThread`, `RESOLVED` for `reduceThread.upsertConversation`, and `STILL FAIL complexity: ThreadView (packages/web/src/routes/task-thread/task-thread.tsx:178) is 78 after the edit; …`, all for code the session never touched. `HEAD` had not moved, so 015-19's rule did not apply. Proposal: while `MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD` or `REBASE_HEAD` exists, a file equal to its blob at that commit marks no edit, as 015-19 does for a moved `HEAD`. D6 amendment | A pass test: a merge that stops on a conflict and brings a failing function's committed body marks no edit, and the consumer gets no `STILL FAIL`. An edit to that function after it still gets one |
| B2, 015-35 a new worktree registers with 0 functions over 20 | 53 of 90 registration lines in worker worktrees said `Complexity: 0 functions over 20; squeal code lists them.`, in 53 of 55 worktrees' first sessions and every version from 0.1.284 to 0.1.294. This repository had 82 such functions and cezar about 265. 1 of the 53 got a `Complexity counted:` line later. f9416aba registered 0 at 14:42Z, and its `squeal status` said 82 at 15:02Z. Part C saw the same wording while counting. The cause is inferred: the registration reads a worktree that has no counts yet. Proposal: until a worktree's first count ends, its registration says `Complexity: counting has not started.` (or D6's `counting, N of M files`); the first count's end then tells each session registered before it one `Complexity counted: N functions over 20` line | An integration test: a new worktree with complexity on and a session registered before its first count. The session gets no `0 functions` line, and gets one `Complexity counted:` line with the right number after the count |
| B3, 015-36 a too-big line with no edit | 9 of 9 too-big lines, all `packages/cezar/src/workflows/run.ts is 560 KiB, over the 512 KiB limit; its functions are not counted.`, came with a first count (1), a counter recount (6) or a resumed process (2: d0a78289 at 13:40Z, f475e065 at 13:50Z). No session and no window commit edited `run.ts`. Part C's cz4r got it once, for its own edit, which is right. Proposal: tell a too-big line only for an edit to that file after the session registered; a resumed session keeps what it was told | Delivery tests: a recount and a resumed session tell no too-big line for a file not edited; an edit to that file tells one |
| B4, 015-37 a recount summary told twice | 2 of the 9 sessions that got `Complexity counted again by a new counter: …` got it twice: f475e065 at 12:11:22Z and 12:11:42Z, both at revision 4, and Codex 1c9c2ead at 12:03:48Z and 12:03:49Z. The cause is not verified. Proposal: the transaction that tells the summary compares and sets the consumer's seed, so a second hook finds it told | A delivery test: two hooks deliver at once after a recount, and exactly one carries the summary |
| B5, 015-38 transitions from a pull (a product choice) | 8 `FAIL`, `PASS` or `RESOLVED` lines came from a pull, rebase, switch or merge: `FAIL complexity: readPnpmLockfile (src/core/keys/pnpm-lockfile.ts:87) is 58, over 20` after a rebase, and 7 `PASS` or `RESOLVED` for functions the session never touched. No agent used one. 015-19 keeps them on purpose, "as a test result would be". Options: (a) a `PASS` or `RESOLVED` from a pull, for a function the session was not told about, is taken in by count and not told, while a `FAIL` from a pull is still told; (b) all three are taken in by count; (c) leave as is. My default is (a) | With (a): a delivery test where a pull takes a counted failing function under 20 tells nothing, and a pull that brings a new function over 20 tells `FAIL` |

Seen and not made rows: P5's lost deliveries look fixed by 0.1.292 (above); the code store's retention waits for 015-11's prune caller; a shared main checkout reads other actors' changes as the session's, as D6 states; 9354f23b's one line has no visible cause.

### For the next worker

- Count again after B1 to B4 land and after 015-11's prune caller is released. This window has no line from 0.1.294.
- Read a Claude Code session's version from its process starts, not from its first start: cezar resumes restart the process, and one session crossed four versions. An `environment` attachment is not a start; it comes with every change of directory.
- The raw data stays under `/tmp/dogfood-015-10/w-6ee42e2a/out/` while the host keeps it. `tasks/015-10/part-b.md` lists the files and holds every line with its verdict.
