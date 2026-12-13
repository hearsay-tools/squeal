# Squeal performance scorecard

Squeal 0.1.810 vs 0.1.811 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2577 MiB/s · 2026-12-13T20:48:39.217Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 83 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 79 | 94 | 100 | 67 | 75 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| store-7g@0.1.810-r1 | 500 | 1 | 0% | 326 | ✅ | 86 | 88 | 100 | 100 | 67 | 75 |
| store-7g@0.1.810-r2 | 500 | 1 | 0% | 326 | ✅ | 88 | 100 | 100 | 100 | 67 | 75 |
| store-7g@0.1.810-r3 | 500 | 1 | 0% | 326 | ✅ | 83 | 75 | 100 | 100 | 67 | 75 |
| store-7g@0.1.811-r1 | 500 | 1 | 0% | 326 | ✅ | 76 | 75 | 63 | 100 | 67 | 75 |
| store-7g@0.1.811-r2 | 500 | 1 | 0% | 326 | ✅ | 83 | 75 | 100 | 100 | 67 | 75 |
| store-7g@0.1.811-r3 | 500 | 1 | 0% | 326 | ✅ | 81 | 63 | 100 | 100 | 67 | 75 |

## 0.1.810 compared with 0.1.811 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| store-7g | 0.1.810 | 3 | ✅ | 86 (83–88) |  |  |  |  |  |  |
| store-7g | 0.1.811 | 3 | ✅ | 80 (76–83) | -6 noise | -17 | -13 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.810 | 0.1.811 | Δ% |
|---|---|---:|---:|---:|
| store-7g | Hook before each tool call (median) | 48 ms (44–56) | 60 ms (47–76) | +24% noise |
| store-7g | Hook before each tool call (slowest 5%) | 92 ms (74–128) | 125 ms (99–163) | +36% noise |
| store-7g | Hook after each batch of tool calls (median) | 66 ms (51–83) | 79 ms (66–96) | +19% noise |
| store-7g | Hook after each batch of tool calls (slowest 5%) | 116 ms (79–178) | 156 ms (108–215) | +34% noise |
| store-7g | Hook before each tool call (slowest 1%) | 111 ms (76–166) | 162 ms (124–198) | +45% noise |
| store-7g | Hook after each batch of tool calls (slowest 1%) | 142 ms (86–246) | 196 ms (151–230) | +38% noise |
| store-7g | Hook write wait for the daemon main thread (longest) | 19 ms (14–25) | 6.3 ms (1–12) | -67% |
| store-7g | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| store-7g | Hook at session start (slowest) | 134 ms (82–234) | 108 ms (83–140) | -20% noise |
| store-7g | `squeal status` (slowest 5%) | 157 ms (124–215) | 261 ms (112–384) | +66% noise |
| store-7g | Edit that breaks a test until the agent is told (median) | 1151 ms (1126–1188) | 1183 ms (1148–1233) | +3% noise |
| store-7g | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| store-7g | CPU with no edits: the busiest daemon, plus the store process | 1.3 % core (1.1–1.7) | 1.5 % core (1.0–2.1) | +15% noise |
| store-7g | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (0.9–1.2) | 1.1 s (0.8–1.3) | +11% noise |
| store-7g | Daemon memory, peak | 339 MiB (326–365) | 338 MiB (318–349) | -0% noise |
| store-7g | Daemon with its test runs, memory per worktree, peak | 925 MiB (902–940) | 942 MiB (936–946) | +2% noise |
| store-7g | Store process memory, peak | 148 MiB (144–156) | 153 MiB (145–163) | +3% noise |
| store-7g | Store writes that held the lock over 250 ms | 2 | 2.3 (2–3) | +17% noise |
| store-7g | Longest logged lock hold (only holds over 250 ms are logged) | 423 ms (381–458) | 415 ms (342–485) | -2% noise |
| store-7g | Logged lock holds, total | 0.8 s (0.8–0.9) | 0.9 s (0.7–1.2) | +10% noise |
| store-7g | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.2–0.8) | 0.2 s (0.2–0.3) | -48% noise |
| store-7g | `squeal impact` memory, peak | 159 MiB (106–227) | 129 MiB (107–149) | -19% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 4 of 6 cells: store-7g@0.1.810-r3 128 ms ⚠️, store-7g@0.1.811-r1 114 ms ⚠️, store-7g@0.1.811-r2 99 ms ⚠️, store-7g@0.1.811-r3 163 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 5 of 6 cells: store-7g@0.1.810-r1 92 ms ⚠️, store-7g@0.1.810-r3 178 ms ⚠️, store-7g@0.1.811-r1 145 ms ⚠️, store-7g@0.1.811-r2 108 ms ⚠️, store-7g@0.1.811-r3 215 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 1 of 6 cells: store-7g@0.1.811-r1 384 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 1 of 6 cells: store-7g@0.1.811-r1 330 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 1 of 6 cells: store-7g@0.1.811-r1 1.41 x ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 6 of 6 cells: store-7g@0.1.810-r1 1.7 % core ⚠️, store-7g@0.1.810-r2 1.1 % core ⚠️, store-7g@0.1.810-r3 1.1 % core ⚠️, store-7g@0.1.811-r1 1.3 % core ⚠️, store-7g@0.1.811-r2 1.0 % core ⚠️, store-7g@0.1.811-r3 2.1 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 6 of 6 cells: store-7g@0.1.810-r1 326 MiB ⚠️, store-7g@0.1.810-r2 365 MiB ⚠️, store-7g@0.1.810-r3 326 MiB ⚠️, store-7g@0.1.811-r1 349 MiB ⚠️, store-7g@0.1.811-r2 347 MiB ⚠️, store-7g@0.1.811-r3 318 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 6 of 6 cells: store-7g@0.1.810-r1 2 ⚠️, store-7g@0.1.810-r2 2 ⚠️, store-7g@0.1.810-r3 2 ⚠️, store-7g@0.1.811-r1 3 ⚠️, store-7g@0.1.811-r2 2 ⚠️, store-7g@0.1.811-r3 2 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- store-7g@0.1.810-r1: SHA-256 2567→2424 MiB/s, steal 0.0%
- store-7g@0.1.810-r2: SHA-256 2498→2419 MiB/s, steal 0.1%
- store-7g@0.1.810-r3: SHA-256 2394→2118 MiB/s, steal 0.2%
- store-7g@0.1.811-r1: SHA-256 2480→2385 MiB/s, steal 0.2%
- store-7g@0.1.811-r2: SHA-256 2414→2479 MiB/s, steal 0.1%
- store-7g@0.1.811-r3: SHA-256 2161→2120 MiB/s, steal 0.5%

## Every metric

| Metric | Healthy | Warn | store-7g@0.1.810-r1 | store-7g@0.1.810-r2 | store-7g@0.1.810-r3 | store-7g@0.1.811-r1 | store-7g@0.1.811-r2 | store-7g@0.1.811-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 44 ms | 44 ms | 56 ms | 55 ms | 47 ms | 76 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 74 ms ✅ | 74 ms ✅ | 128 ms ⚠️ | 114 ms ⚠️ | 99 ms ⚠️ | 163 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 64 ms | 51 ms | 83 ms | 73 ms | 66 ms | 96 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 92 ms ⚠️ | 79 ms ✅ | 178 ms ⚠️ | 145 ms ⚠️ | 108 ms ⚠️ | 215 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 92 ms | 76 ms | 166 ms | 124 ms | 198 ms | 164 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 96 ms | 77 ms | 176 ms | 127 ms | 222 ms | 165 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 95 ms | 86 ms | 246 ms | 206 ms | 151 ms | 230 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 96 ms | 88 ms | 265 ms | 227 ms | 165 ms | 233 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 18 ms | 25 ms | 14 ms | 12 ms | 1 ms | 6 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 18 ms | 25 ms | 14 ms | 12 ms | 1 ms | 6 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 234 ms ✅ | 87 ms ✅ | 82 ms ✅ | 101 ms ✅ | 83 ms ✅ | 140 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 91 ms ✅ | 195 ms ✅ | 109 ms ✅ | 162 ms ✅ | 112 ms ✅ | 103 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 215 ms ✅ | 131 ms ✅ | 124 ms ✅ | 384 ms ⚠️ | 112 ms ✅ | 288 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 163 ms ✅ | 136 ms ✅ | 117 ms ✅ | 330 ms ⚠️ | 115 ms ✅ | 205 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 281 ms ✅ | 261 ms ✅ | 251 ms ✅ | 227 ms ✅ | 270 ms ✅ | 336 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.24 x ✅ | 1.22 x ✅ | 1.29 x ✅ | 1.41 x ⚠️ | 1.14 x ✅ | 1.15 x ✅ |
| Full run with Squeal (`cmd.runAll`) | report |  | 36 s | 39 s | 42 s | 44 s | 42 s | 48 s |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1141 ms ✅ | 1126 ms ✅ | 1188 ms ✅ | 1167 ms ✅ | 1148 ms ✅ | 1233 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1534 ms ✅ | 1445 ms ✅ | 1467 ms ✅ | 1665 ms ✅ | 1458 ms ✅ | 1645 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3483 ms ✅ | 4032 ms ✅ | 6432 ms ✅ | 4624 ms ✅ | 4066 ms ✅ | 4759 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 47 s ✅ | 44 s ✅ | 50 s ✅ | 55 s ✅ | 43 s ✅ | 47 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 1.7 % core ⚠️ | 1.1 % core ⚠️ | 1.1 % core ⚠️ | 1.3 % core ⚠️ | 1.0 % core ⚠️ | 2.1 % core ⚠️ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 326 MiB ⚠️ | 365 MiB ⚠️ | 326 MiB ⚠️ | 349 MiB ⚠️ | 347 MiB ⚠️ | 318 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 940 MiB ✅ | 932 MiB ✅ | 902 MiB ✅ | 936 MiB ✅ | 946 MiB ✅ | 945 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 0.9 s | 1.2 s | 1.1 s | 0.8 s | 1.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.9 s | 0.8 s | 1.1 s | 1.1 s | 0.8 s | 1.3 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 145 MiB | 144 MiB | 156 MiB | 151 MiB | 163 MiB | 145 MiB |
| **Store** | | |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 3 ⚠️ | 2 ⚠️ | 2 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 2261 MiB | 2262 MiB | 2261 MiB | 2253 MiB | 2260 MiB | 2251 MiB |
| Result rows in the store (`store.results`) | report |  | 1149078 | 1149022 | 1149022 | 1149078 | 1148798 | 1148630 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Module lists left at the cell's end (`store.lists.left`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 1 ms | 1 ms | 1 ms | 6 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 0.9 s | 1.1 s | 1.3 s | 1.8 s | 1.5 s | 1.7 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 2 | 5 | 3 | 4 | 4 | 5 |
| Store process: times it stopped (`store.process.stops`) | report |  | 2 | 2 | 2 | 2 | 2 | 2 |
| **Commands** | | |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.8 s | 0.3 s | 0.3 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 106 MiB | 227 MiB | 145 MiB | 131 MiB | 107 MiB | 149 MiB |
| **Store** | | |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 381 ms | 430 ms | 458 ms | 485 ms | 342 ms | 418 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.8 s | 0.8 s | 0.9 s | 1.2 s | 0.7 s | 0.8 s |
