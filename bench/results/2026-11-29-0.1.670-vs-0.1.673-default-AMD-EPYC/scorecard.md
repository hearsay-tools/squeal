# Squeal performance scorecard

Squeal 0.1.670 vs 0.1.673 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2617 MiB/s · 2026-11-29T21:28:10.823Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 95 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 97 | 100 | 95 | 83 | 100 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.670 | 500 | 1 | 0% | 0 | ✅ | 95 | 100 | 100 | 90 | 83 | 100 |
| ref@0.1.673 | 500 | 1 | 0% | 0 | ✅ | 95 | 100 | 100 | 90 | 83 | 100 |
| wt-3@0.1.670 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.673 | 500 | 3 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |

## 0.1.670 compared with 0.1.673 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.670 | 1 | ✅ | 95 |  |  |  |  |  |  |
| ref | 0.1.673 | 1 | ✅ | 95 | +0 | +0 | +0 | +0 | +0 | +0 |
| wt-3 | 0.1.670 | 1 | ✅ | 94 |  |  |  |  |  |  |
| wt-3 | 0.1.673 | 1 | ✅ | 97 | +3 | +13 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.670 | 0.1.673 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 34 ms | 34 ms | -2% |
| ref | Hook before each tool call (slowest 5%) | 51 ms | 51 ms | +0% |
| ref | Hook after each batch of tool calls (median) | 44 ms | 41 ms | -5% |
| ref | Hook after each batch of tool calls (slowest 5%) | 68 ms | 65 ms | -4% |
| ref | Hook before each tool call (slowest 1%) | 56 ms | 59 ms | +5% |
| ref | Hook after each batch of tool calls (slowest 1%) | 80 ms | 70 ms | -13% |
| ref | Hook write wait for the daemon main thread (longest) | 1 ms | 1 ms | +0% |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 73 ms | 72 ms | -2% |
| ref | `squeal status` (slowest 5%) | 89 ms | 84 ms | -5% |
| ref | Edit that breaks a test until the agent is told (median) | 1112 ms | 1106 ms | -1% |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core | 0.2 % core | -0% |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.9 s | 0.9 s | -1% |
| ref | Daemon memory, peak | 453 MiB | 397 MiB | -12% |
| ref | Daemon with its test runs, memory per worktree, peak | 1143 MiB | 1061 MiB | -7% |
| ref | Store process memory, peak | 149 MiB | 153 MiB | +3% |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | +1% |
| ref | `squeal impact` memory, peak | 119 MiB | 117 MiB | -1% |
| wt-3 | Hook before each tool call (median) | 34 ms | 35 ms | +1% |
| wt-3 | Hook before each tool call (slowest 5%) | 57 ms | 63 ms | +9% |
| wt-3 | Hook after each batch of tool calls (median) | 50 ms | 47 ms | -6% |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 90 ms | 76 ms | -16% |
| wt-3 | Hook before each tool call (slowest 1%) | 60 ms | 69 ms | +16% |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 153 ms | 89 ms | -42% |
| wt-3 | Hook write wait for the daemon main thread (longest) | 17 ms | 20 ms | +18% |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 73 ms | 72 ms | -2% |
| wt-3 | `squeal status` (slowest 5%) | 102 ms | 111 ms | +10% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1112 ms | 1109 ms | -0% |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core | 0.2 % core | -7% |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s | 0.2 s | -1% |
| wt-3 | Daemon memory, peak | 392 MiB | 368 MiB | -6% |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 729 MiB | 673 MiB | -8% |
| wt-3 | Store process memory, peak | 206 MiB | 209 MiB | +1% |
| wt-3 | Store writes that held the lock over 250 ms | 0 | 0 |  |
| wt-3 | Logged lock holds, total | 0 s | 0 s |  |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.1 s | 0.2 s | +1% |
| wt-3 | `squeal impact` memory, peak | 123 MiB | 124 MiB | +1% |

## What is not healthy

- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 1 of 4 cells: wt-3@0.1.670 90 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 2 of 4 cells: ref@0.1.670 3404 ms ⚠️, ref@0.1.673 3392 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 4 of 4 cells: ref@0.1.670 453 MiB ⚠️, ref@0.1.673 397 MiB ⚠️, wt-3@0.1.670 392 MiB ⚠️, wt-3@0.1.673 368 MiB ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.670: SHA-256 2608→2608 MiB/s, steal 0.0%
- ref@0.1.673: SHA-256 2611→2611 MiB/s, steal 0.0%
- wt-3@0.1.670: SHA-256 2614→2613 MiB/s, steal 0.0%
- wt-3@0.1.673: SHA-256 2619→2604 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.670 | ref@0.1.673 | wt-3@0.1.670 | wt-3@0.1.673 |
|---|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 34 ms | 34 ms | 34 ms | 35 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 51 ms ✅ | 51 ms ✅ | 57 ms ✅ | 63 ms ✅ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 44 ms | 41 ms | 50 ms | 47 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 68 ms ✅ | 65 ms ✅ | 90 ms ⚠️ | 76 ms ✅ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 56 ms | 59 ms | 60 ms | 69 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 58 ms | 61 ms | 60 ms | 70 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 80 ms | 70 ms | 153 ms | 89 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 83 ms | 71 ms | 191 ms | 93 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 1 ms | 17 ms | 20 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 1 ms | 17 ms | 20 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 73 ms ✅ | 72 ms ✅ | 73 ms ✅ | 72 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 66 ms ✅ | 70 ms ✅ | 83 ms ✅ | 103 ms ✅ |
| **Commands** | | |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 89 ms ✅ | 84 ms ✅ | 102 ms ✅ | 111 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 82 ms ✅ | 81 ms ✅ | 98 ms ✅ | 111 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 269 ms ✅ | 272 ms ✅ | 269 ms ✅ | 282 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | 190 ms ✅ | 187 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.22 x ✅ | 1.23 x ✅ | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 34 s | 34 s | 34 s | 34 s |
| **Verdicts** | | |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1112 ms ✅ | 1106 ms ✅ | 1112 ms ✅ | 1109 ms ✅ |
| **Correctness** | | |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 3404 ms ⚠️ | 3392 ms ⚠️ | 1398 ms ✅ | 423 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3419 ms ✅ | 3418 ms ✅ | 3420 ms ✅ | 3430 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 32 s ✅ | 32 s ✅ | 97 s ✅ | 94 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 453 MiB ⚠️ | 397 MiB ⚠️ | 392 MiB ⚠️ | 368 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1143 MiB ✅ | 1061 MiB ✅ | 729 MiB ✅ | 673 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 0.9 s | 0.3 s | 0.2 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.3 s | 0.3 s | 0.8 s | 0.8 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 149 MiB | 153 MiB | 206 MiB | 209 MiB |
| **Store** | | |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 18 MiB | 36 MiB | 37 MiB |
| Result rows in the store (`store.results`) | report |  | 7805 | 7805 | 15645 | 15645 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 1 ms | 27 ms | 32 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 0.7 s | 0.8 s | 1.7 s | 1.9 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.1 s | 0.2 s |
| **Resources** | | |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 119 MiB | 117 MiB | 123 MiB | 124 MiB |
| **Store** | | |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s |
