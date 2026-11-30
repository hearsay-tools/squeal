# Squeal performance scorecard

Squeal 0.1.680 vs 0.1.683 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2570 MiB/s · 2026-11-30T19:22:01.806Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 87 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 78 | 91 | 100 | 83 | 81 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.680 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.683 | 500 | 1 | 0% | 0 | ✅ | 87 | 88 | 88 | 100 | 83 | 75 |
| wt-3@0.1.680 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.683 | 500 | 3 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |

## 0.1.680 compared with 0.1.683 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.680 | 1 | ✅ | 89 |  |  |  |  |  |  |
| ref | 0.1.683 | 1 | ✅ | 87 | -3 | +13 | +0 | +0 | +0 | -25 |
| wt-3 | 0.1.680 | 1 | ✅ | 87 |  |  |  |  |  |  |
| wt-3 | 0.1.683 | 1 | ✅ | 84 | -3 | +0 | -13 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.680 | 0.1.683 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 41 ms | 45 ms | +9% |
| ref | Hook before each tool call (slowest 5%) | 79 ms | 71 ms | -10% |
| ref | Hook after each batch of tool calls (median) | 54 ms | 59 ms | +10% |
| ref | Hook after each batch of tool calls (slowest 5%) | 262 ms | 98 ms | -63% |
| ref | Hook before each tool call (slowest 1%) | 87 ms | 75 ms | -14% |
| ref | Hook after each batch of tool calls (slowest 1%) | 429 ms | 101 ms | -77% |
| ref | Hook write wait for the daemon main thread (longest) | 392 ms | 4 ms | -99% |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 2 | 0 | -100% |
| ref | Hook at session start (slowest) | 117 ms | 153 ms | +31% |
| ref | `squeal status` (slowest 5%) | 127 ms | 115 ms | -10% |
| ref | Edit that breaks a test until the agent is told (median) | 1279 ms | 1144 ms | -11% |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core | 0.2 % core | +56% |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.8 s | 0.9 s | +13% |
| ref | Daemon memory, peak | 394 MiB | 389 MiB | -1% |
| ref | Daemon with its test runs, memory per worktree, peak | 1074 MiB | 1027 MiB | -4% |
| ref | Store process memory, peak | 147 MiB | 159 MiB | +8% |
| ref | Store writes that held the lock over 250 ms | 0 | 1 |  |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | n/a | 276 ms |  |
| ref | Logged lock holds, total | 0 s | 0.3 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.3 s | +38% |
| ref | `squeal impact` memory, peak | 100 MiB | 128 MiB | +28% |
| wt-3 | Hook before each tool call (median) | 35 ms | 44 ms | +28% |
| wt-3 | Hook before each tool call (slowest 5%) | 60 ms | 93 ms | +55% |
| wt-3 | Hook after each batch of tool calls (median) | 44 ms | 59 ms | +35% |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 337 ms | 123 ms | -63% |
| wt-3 | Hook before each tool call (slowest 1%) | 68 ms | 120 ms | +77% |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 570 ms | 306 ms | -46% |
| wt-3 | Hook write wait for the daemon main thread (longest) | 515 ms | 239 ms | -54% |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 5 | 0 | -100% |
| wt-3 | Hook at session start (slowest) | 203 ms | 207 ms | +2% |
| wt-3 | `squeal status` (slowest 5%) | 116 ms | 157 ms | +35% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1141 ms | 1170 ms | +3% |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core | 0.3 % core | +43% |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s | 0.2 s | -16% |
| wt-3 | Daemon memory, peak | 394 MiB | 352 MiB | -11% |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 661 MiB | 684 MiB | +4% |
| wt-3 | Store process memory, peak | 200 MiB | 234 MiB | +17% |
| wt-3 | Store writes that held the lock over 250 ms | 2 | 1 | -50% |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 316 ms | 259 ms | -18% |
| wt-3 | Logged lock holds, total | 0.6 s | 0.3 s | -56% |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.2 s | -31% |
| wt-3 | `squeal impact` memory, peak | 134 MiB | 111 MiB | -17% |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 1 of 4 cells: wt-3@0.1.683 93 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 4 of 4 cells: ref@0.1.680 262 ms ❌, ref@0.1.683 98 ms ⚠️, wt-3@0.1.680 337 ms ❌, wt-3@0.1.683 123 ms ⚠️
- **Commands · `squeal start` in the main worktree** (healthy ≤ 2000 ms): 1 of 4 cells: wt-3@0.1.683 2157 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 2 of 4 cells: ref@0.1.680 1.44 x ⚠️, ref@0.1.683 1.39 x ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 4 of 4 cells: ref@0.1.680 394 MiB ⚠️, ref@0.1.683 389 MiB ⚠️, wt-3@0.1.680 394 MiB ⚠️, wt-3@0.1.683 352 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 3 of 4 cells: ref@0.1.683 1 ⚠️, wt-3@0.1.680 2 ⚠️, wt-3@0.1.683 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.680: SHA-256 2568→2544 MiB/s, steal 0.0%
- ref@0.1.683: SHA-256 2526→2485 MiB/s, steal 0.2%
- wt-3@0.1.680: SHA-256 2567→2531 MiB/s, steal 0.1%
- wt-3@0.1.683: SHA-256 2528→2567 MiB/s, steal 0.1%

## Every metric

| Metric | Healthy | Warn | ref@0.1.680 | ref@0.1.683 | wt-3@0.1.680 | wt-3@0.1.683 |
|---|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 41 ms | 45 ms | 35 ms | 44 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 79 ms ✅ | 71 ms ✅ | 60 ms ✅ | 93 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 54 ms | 59 ms | 44 ms | 59 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 262 ms ❌ | 98 ms ⚠️ | 337 ms ❌ | 123 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 87 ms | 75 ms | 68 ms | 120 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 90 ms | 76 ms | 72 ms | 149 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 429 ms | 101 ms | 570 ms | 306 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 463 ms | 102 ms | 603 ms | 311 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 392 ms | 4 ms | 515 ms | 239 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 392 ms | 4 ms | 515 ms | 239 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 2 | 0 | 5 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 117 ms ✅ | 153 ms ✅ | 203 ms ✅ | 207 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 88 ms ✅ | 128 ms ✅ | 119 ms ✅ | 103 ms ✅ |
| **Commands** | | |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 127 ms ✅ | 115 ms ✅ | 116 ms ✅ | 157 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 115 ms ✅ | 112 ms ✅ | 100 ms ✅ | 130 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 584 ms ✅ | 623 ms ✅ | 529 ms ✅ | 2157 ms ⚠️ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | 202 ms ✅ | 296 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.44 x ⚠️ | 1.39 x ⚠️ | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 41 s | 40 s | 36 s | 47 s |
| **Verdicts** | | |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1279 ms ✅ | 1144 ms ✅ | 1141 ms ✅ | 1170 ms ✅ |
| **Correctness** | | |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1916 ms ✅ | 1469 ms ✅ | 432 ms ✅ | 978 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 9006 ms ✅ | 7028 ms ✅ | 5449 ms ✅ | 6494 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 37 s ✅ | 45 s ✅ | 110 s ✅ | 107 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 394 MiB ⚠️ | 389 MiB ⚠️ | 394 MiB ⚠️ | 352 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1074 MiB ✅ | 1027 MiB ✅ | 661 MiB ✅ | 684 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.8 s | 0.9 s | 0.3 s | 0.2 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.7 s | 0.8 s | 1.5 s | 2.0 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 147 MiB | 159 MiB | 200 MiB | 234 MiB |
| **Store** | | |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 1 ⚠️ | 2 ⚠️ | 1 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 17 MiB | 39 MiB | 39 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 121 ms | 785 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 14 s | 14 s | 16 s | 19 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.3 s | 0.3 s | 0.2 s |
| **Resources** | | |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 100 MiB | 128 MiB | 134 MiB | 111 MiB |
| **Store** | | |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | 276 ms | 316 ms | 259 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0.3 s | 0.6 s | 0.3 s |
