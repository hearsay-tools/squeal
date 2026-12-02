# Squeal performance scorecard

Squeal 0.1.737 vs 0.1.739 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2256 MiB/s · 2026-12-02T17:43:32.538Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 84 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 73 | 100 | 100 | 83 | 63 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.737-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.737-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.737-r3 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.739-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.739-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.739-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |

## 0.1.737 compared with 0.1.739 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.737 | 3 | ✅ | 83 (79–87) |  |  |  |  |  |  |
| wt-3 | 0.1.739 | 3 | ✅ | 85 (82–87) | +3 noise | +4 | +0 | +0 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.737 | 0.1.739 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 59 ms (51–67) | 54 ms (51–57) | -7% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 108 ms (86–130) | 97 ms (93–100) | -10% noise |
| wt-3 | Hook after each batch of tool calls (median) | 81 ms (67–92) | 72 ms (71–74) | -11% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 163 ms (125–210) | 123 ms (120–124) | -25% |
| wt-3 | Hook before each tool call (slowest 1%) | 144 ms (96–208) | 123 ms (105–138) | -15% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 214 ms (158–288) | 160 ms (143–187) | -25% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 14 ms (13–15) | 21 ms (4–55) | +56% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 115 ms (97–129) | 128 ms (100–169) | +11% noise |
| wt-3 | `squeal status` (slowest 5%) | 211 ms (174–286) | 186 ms (175–209) | -12% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1207 ms (1169–1238) | 1177 ms (1170–1183) | -3% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.4 % core (0.3–0.4) | +8% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.3–0.4) | 0.3 s (0.3–0.4) | +2% noise |
| wt-3 | Daemon memory, peak | 409 MiB (395–423) | 387 MiB (368–411) | -5% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 733 MiB (716–755) | 685 MiB (672–696) | -7% |
| wt-3 | Store process memory, peak | 200 MiB (184–216) | 199 MiB (196–202) | -1% noise |
| wt-3 | Store writes that held the lock over 250 ms | 6 (3–8) | 3 (2–4) | -50% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 348 ms (262–448) | 285 ms (273–310) | -18% noise |
| wt-3 | Logged lock holds, total | 1.8 s (0.8–2.5) | 0.8 s (0.5–1.2) | -53% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.5) | 0.3 s (0.3–0.4) | -21% noise |
| wt-3 | `squeal impact` memory, peak | 133 MiB (122–153) | 133 MiB (130–136) | -0% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: wt-3@0.1.737-r1 86 ms ⚠️, wt-3@0.1.737-r2 107 ms ⚠️, wt-3@0.1.737-r3 130 ms ⚠️, wt-3@0.1.739-r1 100 ms ⚠️, wt-3@0.1.739-r2 96 ms ⚠️, wt-3@0.1.739-r3 93 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: wt-3@0.1.737-r1 125 ms ⚠️, wt-3@0.1.737-r2 155 ms ⚠️, wt-3@0.1.737-r3 210 ms ❌, wt-3@0.1.739-r1 124 ms ⚠️, wt-3@0.1.739-r2 120 ms ⚠️, wt-3@0.1.739-r3 124 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 6 of 6 cells: wt-3@0.1.737-r1 410 MiB ⚠️, wt-3@0.1.737-r2 395 MiB ⚠️, wt-3@0.1.737-r3 423 MiB ⚠️, wt-3@0.1.739-r1 368 MiB ⚠️, wt-3@0.1.739-r2 382 MiB ⚠️, wt-3@0.1.739-r3 411 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 6 of 6 cells: wt-3@0.1.737-r1 3 ⚠️, wt-3@0.1.737-r2 7 ❌, wt-3@0.1.737-r3 8 ❌, wt-3@0.1.739-r1 3 ⚠️, wt-3@0.1.739-r2 2 ⚠️, wt-3@0.1.739-r3 4 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.737-r1: SHA-256 2253→2213 MiB/s, steal 0.1%
- wt-3@0.1.737-r2: SHA-256 2318→2196 MiB/s, steal 0.8%
- wt-3@0.1.737-r3: SHA-256 2149→2120 MiB/s, steal 2.0%
- wt-3@0.1.739-r1: SHA-256 2213→2253 MiB/s, steal 0.1%
- wt-3@0.1.739-r2: SHA-256 2310→2290 MiB/s, steal 0.1%
- wt-3@0.1.739-r3: SHA-256 2129→2068 MiB/s, steal 0.7%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.737-r1 | wt-3@0.1.737-r2 | wt-3@0.1.737-r3 | wt-3@0.1.739-r1 | wt-3@0.1.739-r2 | wt-3@0.1.739-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 51 ms | 57 ms | 67 ms | 55 ms | 51 ms | 57 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 86 ms ⚠️ | 107 ms ⚠️ | 130 ms ⚠️ | 100 ms ⚠️ | 96 ms ⚠️ | 93 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 67 ms | 84 ms | 92 ms | 71 ms | 72 ms | 74 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 125 ms ⚠️ | 155 ms ⚠️ | 210 ms ❌ | 124 ms ⚠️ | 120 ms ⚠️ | 124 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 96 ms | 129 ms | 208 ms | 105 ms | 138 ms | 127 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 100 ms | 133 ms | 238 ms | 106 ms | 161 ms | 163 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 158 ms | 195 ms | 288 ms | 187 ms | 143 ms | 150 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 168 ms | 203 ms | 374 ms | 189 ms | 147 ms | 181 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 12 ms | 15 ms | 13 ms | 5 ms | 55 ms | 4 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 13 ms | 15 ms | 13 ms | 5 ms | 55 ms | 4 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 97 ms ✅ | 119 ms ✅ | 129 ms ✅ | 100 ms ✅ | 169 ms ✅ | 114 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 137 ms ✅ | 135 ms ✅ | 170 ms ✅ | 133 ms ✅ | 117 ms ✅ | 128 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 174 ms ✅ | 174 ms ✅ | 286 ms ✅ | 176 ms ✅ | 175 ms ✅ | 209 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 145 ms ✅ | 197 ms ✅ | 280 ms ✅ | 184 ms ✅ | 173 ms ✅ | 206 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 421 ms ✅ | 396 ms ✅ | 784 ms ✅ | 380 ms ✅ | 377 ms ✅ | 811 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 282 ms ✅ | 298 ms ✅ | 334 ms ✅ | 285 ms ✅ | 274 ms ✅ | 318 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 44 s | 41 s | 57 s | 42 s | 43 s | 54 s |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1169 ms ✅ | 1213 ms ✅ | 1238 ms ✅ | 1177 ms ✅ | 1170 ms ✅ | 1183 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1010 ms ✅ | 1520 ms ✅ | 1606 ms ✅ | 1482 ms ✅ | 1485 ms ✅ | 1514 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4506 ms ✅ | 4605 ms ✅ | 5795 ms ✅ | 4552 ms ✅ | 4531 ms ✅ | 4105 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 115 s ✅ | 131 s ✅ | 144 s ✅ | 120 s ✅ | 122 s ✅ | 135 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 410 MiB ⚠️ | 395 MiB ⚠️ | 423 MiB ⚠️ | 368 MiB ⚠️ | 382 MiB ⚠️ | 411 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 716 MiB ✅ | 755 MiB ✅ | 728 MiB ✅ | 696 MiB ✅ | 687 MiB ✅ | 672 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.3 s | 0.3 s | 0.4 s | 0.3 s | 0.4 s | 0.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.9 s | 2.3 s | 2.8 s | 2.1 s | 2.1 s | 2.1 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 200 MiB | 184 MiB | 216 MiB | 199 MiB | 196 MiB | 202 MiB |
| **Store** | | |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 3 ⚠️ | 7 ❌ | 8 ❌ | 3 ⚠️ | 2 ⚠️ | 4 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 39 MiB | 39 MiB | 39 MiB | 38 MiB | 36 MiB | 36 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 92 ms | 696 ms | 259 ms | 19 ms | 47 ms | 75 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 3.9 s | 6.9 s | 9.5 s | 4.1 s | 6.4 s | 4.8 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.3 s | 0.5 s | 0.3 s | 0.3 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 122 MiB | 125 MiB | 153 MiB | 130 MiB | 136 MiB | 133 MiB |
| **Store** | | |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 262 ms | 335 ms | 448 ms | 273 ms | 273 ms | 310 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.8 s | 2.0 s | 2.5 s | 0.8 s | 0.5 s | 1.2 s |
