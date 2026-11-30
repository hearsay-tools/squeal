# Squeal performance scorecard

Squeal 0.1.683 vs 0.1.686 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2489 MiB/s · 2026-11-30T20:22:51.991Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 90 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 88 | 100 | 90 | 83 | 88 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.683 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.686 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| wt-3@0.1.683 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.686 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| stress@0.1.683 | 500 | 6 | 100% | 0 | ✅ | 76 | 75 | 100 | 70 | 83 | 50 |
| stress@0.1.686 | 500 | 6 | 100% | 0 | ✅ | 81 | 75 | 100 | 70 | 83 | 75 |

## 0.1.683 compared with 0.1.686 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.683 | 1 | ✅ | 97 |  |  |  |  |  |  |
| ref | 0.1.686 | 1 | ✅ | 97 | +0 | +0 | +0 | +0 | +0 | +0 |
| wt-3 | 0.1.683 | 1 | ✅ | 94 |  |  |  |  |  |  |
| wt-3 | 0.1.686 | 1 | ✅ | 94 | +0 | +0 | +0 | +0 | +0 | +0 |
| stress | 0.1.683 | 1 | ✅ | 76 |  |  |  |  |  |  |
| stress | 0.1.686 | 1 | ✅ | 81 | +5 | +0 | +0 | +0 | +0 | +25 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.683 | 0.1.686 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 39 ms | 37 ms | -5% |
| ref | Hook before each tool call (slowest 5%) | 69 ms | 63 ms | -9% |
| ref | Hook after each batch of tool calls (median) | 48 ms | 50 ms | +4% |
| ref | Hook after each batch of tool calls (slowest 5%) | 74 ms | 77 ms | +4% |
| ref | Hook before each tool call (slowest 1%) | 76 ms | 66 ms | -13% |
| ref | Hook after each batch of tool calls (slowest 1%) | 77 ms | 78 ms | +1% |
| ref | Hook write wait for the daemon main thread (longest) | 1 ms | 5 ms | +400% |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 75 ms | 84 ms | +12% |
| ref | `squeal status` (slowest 5%) | 105 ms | 105 ms | +0% |
| ref | Edit that breaks a test until the agent is told (median) | 1117 ms | 1124 ms | +1% |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core | 0.2 % core | -25% |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.8 s | 0.7 s | -5% |
| ref | Daemon memory, peak | 460 MiB | 403 MiB | -12% |
| ref | Daemon with its test runs, memory per worktree, peak | 1085 MiB | 1078 MiB | -1% |
| ref | Store process memory, peak | 157 MiB | 146 MiB | -7% |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -4% |
| ref | `squeal impact` memory, peak | 100 MiB | 101 MiB | +1% |
| wt-3 | Hook before each tool call (median) | 38 ms | 37 ms | -3% |
| wt-3 | Hook before each tool call (slowest 5%) | 64 ms | 69 ms | +8% |
| wt-3 | Hook after each batch of tool calls (median) | 53 ms | 51 ms | -3% |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 84 ms | 83 ms | -1% |
| wt-3 | Hook before each tool call (slowest 1%) | 77 ms | 94 ms | +21% |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 94 ms | 111 ms | +18% |
| wt-3 | Hook write wait for the daemon main thread (longest) | 5 ms | 3 ms | -40% |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 76 ms | 77 ms | +1% |
| wt-3 | `squeal status` (slowest 5%) | 115 ms | 115 ms | +0% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1124 ms | 1121 ms | -0% |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core | 0.3 % core | +0% |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.2 s | 0.2 s | -12% |
| wt-3 | Daemon memory, peak | 436 MiB | 386 MiB | -11% |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 703 MiB | 751 MiB | +7% |
| wt-3 | Store process memory, peak | 202 MiB | 207 MiB | +3% |
| wt-3 | Store writes that held the lock over 250 ms | 0 | 0 |  |
| wt-3 | Logged lock holds, total | 0 s | 0 s |  |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -13% |
| wt-3 | `squeal impact` memory, peak | 106 MiB | 113 MiB | +7% |
| stress | Hook before each tool call (median) | 87 ms | 89 ms | +2% |
| stress | Hook before each tool call (slowest 5%) | 150 ms | 151 ms | +1% |
| stress | Hook after each batch of tool calls (median) | 113 ms | 112 ms | -1% |
| stress | Hook after each batch of tool calls (slowest 5%) | 194 ms | 188 ms | -3% |
| stress | Hook before each tool call (slowest 1%) | 161 ms | 167 ms | +4% |
| stress | Hook after each batch of tool calls (slowest 1%) | 321 ms | 229 ms | -29% |
| stress | Hook write wait for the daemon main thread (longest) | 27 ms | 67 ms | +148% |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| stress | Hook at session start (slowest) | 176 ms | 196 ms | +11% |
| stress | `squeal status` (slowest 5%) | 282 ms | 266 ms | -6% |
| stress | Edit that breaks a test until the agent is told (median) | 2371 ms | 2376 ms | +0% |
| stress | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core | 0.3 % core | -10% |
| stress | CPU per edit: daemons with their test runs, plus the store process | 0.5 s | 0.5 s | +3% |
| stress | Daemon memory, peak | 350 MiB | 363 MiB | +4% |
| stress | Daemon with its test runs, memory per worktree, peak | 646 MiB | 719 MiB | +11% |
| stress | Store process memory, peak | 219 MiB | 216 MiB | -1% |
| stress | Store writes that held the lock over 250 ms | 6 | 3 | -50% |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 298 ms | 290 ms | -3% |
| stress | Logged lock holds, total | 1.7 s | 0.8 s | -52% |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.3 s | +7% |
| stress | `squeal impact` memory, peak | 112 MiB | 133 MiB | +19% |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 2 of 6 cells: stress@0.1.683 150 ms ⚠️, stress@0.1.686 151 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 4 of 6 cells: wt-3@0.1.683 84 ms ⚠️, wt-3@0.1.686 83 ms ⚠️, stress@0.1.683 194 ms ⚠️, stress@0.1.686 188 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 2 of 6 cells: stress@0.1.683 13855 ms ⚠️, stress@0.1.686 15060 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 2 of 6 cells: stress@0.1.683 late ❌, stress@0.1.686 late ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 6 of 6 cells: ref@0.1.683 460 MiB ⚠️, ref@0.1.686 403 MiB ⚠️, wt-3@0.1.683 436 MiB ⚠️, wt-3@0.1.686 386 MiB ⚠️, stress@0.1.683 350 MiB ⚠️, stress@0.1.686 363 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 2 of 6 cells: stress@0.1.683 6 ❌, stress@0.1.686 3 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.683: SHA-256 2460→2455 MiB/s, steal 0.0%
- ref@0.1.686: SHA-256 2447→2456 MiB/s, steal 0.0%
- wt-3@0.1.683: SHA-256 2504→2469 MiB/s, steal 0.0%
- wt-3@0.1.686: SHA-256 2477→2502 MiB/s, steal 0.0%
- stress@0.1.683: SHA-256 2491→2459 MiB/s, steal 0.0%
- stress@0.1.686: SHA-256 2455→2477 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.683 | ref@0.1.686 | wt-3@0.1.683 | wt-3@0.1.686 | stress@0.1.683 | stress@0.1.686 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 39 ms | 37 ms | 38 ms | 37 ms | 87 ms | 89 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 69 ms ✅ | 63 ms ✅ | 64 ms ✅ | 69 ms ✅ | 150 ms ⚠️ | 151 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 48 ms | 50 ms | 53 ms | 51 ms | 113 ms | 112 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 74 ms ✅ | 77 ms ✅ | 84 ms ⚠️ | 83 ms ⚠️ | 194 ms ⚠️ | 188 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 76 ms | 66 ms | 77 ms | 94 ms | 161 ms | 167 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 78 ms | 67 ms | 81 ms | 119 ms | 197 ms | 221 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 77 ms | 78 ms | 94 ms | 111 ms | 321 ms | 229 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 78 ms | 78 ms | 104 ms | 125 ms | 452 ms | 256 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 5 ms | 5 ms | 3 ms | 27 ms | 67 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 5 ms | 5 ms | 3 ms | 27 ms | 67 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 75 ms ✅ | 84 ms ✅ | 76 ms ✅ | 77 ms ✅ | 176 ms ✅ | 196 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 84 ms ✅ | 79 ms ✅ | 98 ms ✅ | 105 ms ✅ | 179 ms ✅ | 190 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 105 ms ✅ | 105 ms ✅ | 115 ms ✅ | 115 ms ✅ | 282 ms ✅ | 266 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 102 ms ✅ | 96 ms ✅ | 110 ms ✅ | 121 ms ✅ | 259 ms ✅ | 267 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 286 ms ✅ | 295 ms ✅ | 289 ms ✅ | 295 ms ✅ | 574 ms ✅ | 701 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | 205 ms ✅ | 195 ms ✅ | 580 ms ✅ | 544 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.24 x ✅ | 1.24 x ✅ | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 35 s | 36 s | 36 s | 36 s | 164 s | 161 s |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1117 ms ✅ | 1124 ms ✅ | 1124 ms ✅ | 1121 ms ✅ | 2371 ms ✅ | 2376 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 931 ms ✅ | 927 ms ✅ | 1421 ms ✅ | 1411 ms ✅ | 1696 ms ✅ | 1700 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3457 ms ✅ | 3441 ms ✅ | 3454 ms ✅ | 3475 ms ✅ | 13855 ms ⚠️ | 15060 ms ⚠️ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 39 s ✅ | 34 s ✅ | 93 s ✅ | 98 s ✅ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 460 MiB ⚠️ | 403 MiB ⚠️ | 436 MiB ⚠️ | 386 MiB ⚠️ | 350 MiB ⚠️ | 363 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1085 MiB ✅ | 1078 MiB ✅ | 703 MiB ✅ | 751 MiB ✅ | 646 MiB ✅ | 719 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.8 s | 0.7 s | 0.2 s | 0.2 s | 0.5 s | 0.5 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.6 s | 0.6 s | 1.4 s | 1.4 s | 2.2 s | 2.4 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 157 MiB | 146 MiB | 202 MiB | 207 MiB | 219 MiB | 216 MiB |
| **Store** | | |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 6 ❌ | 3 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 18 MiB | 40 MiB | 41 MiB | 50 MiB | 49 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 17038 | 17038 | 11039 | 11179 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 2 ms | 30 ms | 38 ms | 99 ms | 63 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.1 s | 1.0 s | 2.6 s | 2.6 s | 7.1 s | 7.4 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 100 MiB | 101 MiB | 106 MiB | 113 MiB | 112 MiB | 133 MiB |
| **Store** | | |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | 298 ms | 290 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 1.7 s | 0.8 s |
