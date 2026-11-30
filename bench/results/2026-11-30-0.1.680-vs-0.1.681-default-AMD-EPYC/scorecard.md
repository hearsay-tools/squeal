# Squeal performance scorecard

Squeal 0.1.680 vs 0.1.681 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2041 MiB/s · 2026-11-30T18:37:24.779Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 91 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 84 | 100 | 100 | 83 | 88 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.680 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.681 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| wt-3@0.1.680 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.681 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |

## 0.1.680 compared with 0.1.681 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.680 | 1 | ✅ | 94 |  |  |  |  |  |  |
| ref | 0.1.681 | 1 | ✅ | 97 | +3 | +13 | +0 | +0 | +0 | +0 |
| wt-3 | 0.1.680 | 1 | ✅ | 87 |  |  |  |  |  |  |
| wt-3 | 0.1.681 | 1 | ✅ | 87 | +0 | +0 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.680 | 0.1.681 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 44 ms | 45 ms | +1% |
| ref | Hook before each tool call (slowest 5%) | 86 ms | 79 ms | -8% |
| ref | Hook after each batch of tool calls (median) | 60 ms | 56 ms | -7% |
| ref | Hook after each batch of tool calls (slowest 5%) | 80 ms | 79 ms | -1% |
| ref | Hook before each tool call (slowest 1%) | 86 ms | 97 ms | +13% |
| ref | Hook after each batch of tool calls (slowest 1%) | 83 ms | 86 ms | +4% |
| ref | Hook write wait for the daemon main thread (longest) | 1 ms | 1 ms | +0% |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 110 ms | 94 ms | -15% |
| ref | `squeal status` (slowest 5%) | 153 ms | 164 ms | +7% |
| ref | Edit that breaks a test until the agent is told (median) | 1124 ms | 1128 ms | +0% |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core | 0.3 % core | -20% |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.9 s | 0.9 s | -6% |
| ref | Daemon memory, peak | 404 MiB | 383 MiB | -5% |
| ref | Daemon with its test runs, memory per worktree, peak | 1101 MiB | 1060 MiB | -4% |
| ref | Store process memory, peak | 150 MiB | 150 MiB | +0% |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.3 s | -10% |
| ref | `squeal impact` memory, peak | 125 MiB | 134 MiB | +7% |
| wt-3 | Hook before each tool call (median) | 46 ms | 47 ms | +1% |
| wt-3 | Hook before each tool call (slowest 5%) | 82 ms | 89 ms | +9% |
| wt-3 | Hook after each batch of tool calls (median) | 65 ms | 64 ms | -1% |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 96 ms | 108 ms | +12% |
| wt-3 | Hook before each tool call (slowest 1%) | 133 ms | 98 ms | -26% |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 124 ms | 128 ms | +4% |
| wt-3 | Hook write wait for the daemon main thread (longest) | 4 ms | 14 ms | +250% |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 90 ms | 107 ms | +19% |
| wt-3 | `squeal status` (slowest 5%) | 166 ms | 153 ms | -7% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1141 ms | 1143 ms | +0% |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core | 0.3 % core | -14% |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s | 0.3 s | +7% |
| wt-3 | Daemon memory, peak | 468 MiB | 371 MiB | -21% |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 723 MiB | 729 MiB | +1% |
| wt-3 | Store process memory, peak | 201 MiB | 202 MiB | +0% |
| wt-3 | Store writes that held the lock over 250 ms | 2 | 1 | -50% |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 263 ms | 252 ms | -4% |
| wt-3 | Logged lock holds, total | 0.5 s | 0.3 s | -51% |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | +12% |
| wt-3 | `squeal impact` memory, peak | 148 MiB | 133 MiB | -10% |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 3 of 4 cells: ref@0.1.680 86 ms ⚠️, wt-3@0.1.680 82 ms ⚠️, wt-3@0.1.681 89 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 2 of 4 cells: wt-3@0.1.680 96 ms ⚠️, wt-3@0.1.681 108 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 4 of 4 cells: ref@0.1.680 404 MiB ⚠️, ref@0.1.681 383 MiB ⚠️, wt-3@0.1.680 468 MiB ⚠️, wt-3@0.1.681 371 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 2 of 4 cells: wt-3@0.1.680 2 ⚠️, wt-3@0.1.681 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.680: SHA-256 2055→2039 MiB/s, steal 0.0%
- ref@0.1.681: SHA-256 2047→2036 MiB/s, steal 0.0%
- wt-3@0.1.680: SHA-256 2062→2030 MiB/s, steal 0.0%
- wt-3@0.1.681: SHA-256 2031→2059 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.680 | ref@0.1.681 | wt-3@0.1.680 | wt-3@0.1.681 |
|---|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 44 ms | 45 ms | 46 ms | 47 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 86 ms ⚠️ | 79 ms ✅ | 82 ms ⚠️ | 89 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 60 ms | 56 ms | 65 ms | 64 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 80 ms ✅ | 79 ms ✅ | 96 ms ⚠️ | 108 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 86 ms | 97 ms | 133 ms | 98 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 86 ms | 102 ms | 180 ms | 99 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 83 ms | 86 ms | 124 ms | 128 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 83 ms | 88 ms | 139 ms | 144 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 1 ms | 4 ms | 14 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 1 ms | 4 ms | 14 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 110 ms ✅ | 94 ms ✅ | 90 ms ✅ | 107 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 100 ms ✅ | 104 ms ✅ | 133 ms ✅ | 131 ms ✅ |
| **Commands** | | |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 153 ms ✅ | 164 ms ✅ | 166 ms ✅ | 153 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 113 ms ✅ | 121 ms ✅ | 141 ms ✅ | 155 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 356 ms ✅ | 368 ms ✅ | 374 ms ✅ | 379 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | 261 ms ✅ | 281 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.25 x ✅ | 1.25 x ✅ | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 38 s | 38 s | 38 s | 40 s |
| **Verdicts** | | |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1124 ms ✅ | 1128 ms ✅ | 1141 ms ✅ | 1143 ms ✅ |
| **Correctness** | | |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1466 ms ✅ | 1469 ms ✅ | 1460 ms ✅ | 1466 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3510 ms ✅ | 3470 ms ✅ | 3507 ms ✅ | 4029 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 37 s ✅ | 36 s ✅ | 95 s ✅ | 97 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 404 MiB ⚠️ | 383 MiB ⚠️ | 468 MiB ⚠️ | 371 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1101 MiB ✅ | 1060 MiB ✅ | 723 MiB ✅ | 729 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 0.9 s | 0.3 s | 0.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.8 s | 0.7 s | 1.9 s | 1.9 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 150 MiB | 150 MiB | 201 MiB | 202 MiB |
| **Store** | | |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 2 ⚠️ | 1 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 20 MiB | 36 MiB | 37 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 1 ms | 48 ms | 43 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.3 s | 1.3 s | 3.4 s | 3.3 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.3 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 125 MiB | 134 MiB | 148 MiB | 133 MiB |
| **Store** | | |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | 263 ms | 252 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0.5 s | 0.3 s |
