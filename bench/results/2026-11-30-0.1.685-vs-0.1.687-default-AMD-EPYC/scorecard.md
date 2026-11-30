# Squeal performance scorecard

Squeal 0.1.685 vs 0.1.687 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2362 MiB/s · 2026-11-30T22:14:14.039Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 89 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 71 | 92 | 100 | 81 | 100 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.685-r1 | 500 | 1 | 0% | 0 | ✅ | 88 | 75 | 100 | 100 | 67 | 100 |
| ref@0.1.685-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 63 | 75 | 100 | 83 | 100 |
| ref@0.1.685-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.687-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.687-r2 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.687-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |

## 0.1.685 compared with 0.1.687 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.685 | 3 | ✅ | 87 (84–89) |  |  |  |  |  |  |
| ref | 0.1.687 | 3 | ✅ | 90 (87–92) | +3 noise | +0 | +8 | +0 | +6 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.685 | 0.1.687 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 65 ms (55–77) | 66 ms (52–86) | +1% noise |
| ref | Hook before each tool call (slowest 5%) | 123 ms (107–145) | 112 ms (83–160) | -8% noise |
| ref | Hook after each batch of tool calls (median) | 89 ms (76–101) | 88 ms (72–117) | -1% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 169 ms (121–262) | 170 ms (132–243) | +0% noise |
| ref | Hook before each tool call (slowest 1%) | 141 ms (127–163) | 117 ms (90–163) | -18% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 216 ms (134–374) | 193 ms (145–263) | -11% noise |
| ref | Hook write wait for the daemon main thread (longest) | 16 ms (2–28) | 31 ms (2–53) | +100% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 219 ms (142–292) | 118 ms (92–153) | -46% noise |
| ref | `squeal status` (slowest 5%) | 228 ms (162–299) | 251 ms (144–324) | +10% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1191 ms (1156–1212) | 1226 ms (1169–1321) | +3% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.9 % core (0.6–1.3) | 0.5 % core (0.4–0.7) | -43% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.4 s (1.1–1.7) | 1.5 s (1.1–2.0) | +6% noise |
| ref | Daemon memory, peak | 411 MiB (388–429) | 446 MiB (419–480) | +8% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1046 MiB (1022–1065) | 1080 MiB (1033–1124) | +3% noise |
| ref | Store process memory, peak | 152 MiB (151–153) | 149 MiB (146–151) | -2% |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.4) | 0.3 s (0.2–0.5) | +17% noise |
| ref | `squeal impact` memory, peak | 113 MiB (95–133) | 143 MiB (133–149) | +26% |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: ref@0.1.685-r1 116 ms ⚠️, ref@0.1.685-r2 145 ms ⚠️, ref@0.1.685-r3 107 ms ⚠️, ref@0.1.687-r1 83 ms ⚠️, ref@0.1.687-r2 160 ms ⚠️, ref@0.1.687-r3 95 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: ref@0.1.685-r1 121 ms ⚠️, ref@0.1.685-r2 262 ms ❌, ref@0.1.685-r3 125 ms ⚠️, ref@0.1.687-r1 132 ms ⚠️, ref@0.1.687-r2 243 ms ❌, ref@0.1.687-r3 135 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 1 of 6 cells: ref@0.1.687-r2 324 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 1 of 6 cells: ref@0.1.685-r2 323 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 2 of 6 cells: ref@0.1.685-r2 1.38 x ⚠️, ref@0.1.685-r3 1.60 x ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 6 cells: ref@0.1.685-r1 1.3 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 6 of 6 cells: ref@0.1.685-r1 388 MiB ⚠️, ref@0.1.685-r2 429 MiB ⚠️, ref@0.1.685-r3 418 MiB ⚠️, ref@0.1.687-r1 439 MiB ⚠️, ref@0.1.687-r2 419 MiB ⚠️, ref@0.1.687-r3 480 MiB ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.685-r1: SHA-256 2397→2422 MiB/s, steal 0.4%
- ref@0.1.685-r2: SHA-256 2242→2435 MiB/s, steal 2.0%
- ref@0.1.685-r3: SHA-256 2441→2180 MiB/s, steal 1.1%
- ref@0.1.687-r1: SHA-256 2431→2197 MiB/s, steal 0.5%
- ref@0.1.687-r2: SHA-256 2208→2360 MiB/s, steal 6.7%
- ref@0.1.687-r3: SHA-256 2178→2451 MiB/s, steal 0.2%

## Every metric

| Metric | Healthy | Warn | ref@0.1.685-r1 | ref@0.1.685-r2 | ref@0.1.685-r3 | ref@0.1.687-r1 | ref@0.1.687-r2 | ref@0.1.687-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 55 ms | 77 ms | 62 ms | 59 ms | 86 ms | 52 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 116 ms ⚠️ | 145 ms ⚠️ | 107 ms ⚠️ | 83 ms ⚠️ | 160 ms ⚠️ | 95 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 76 ms | 101 ms | 90 ms | 76 ms | 117 ms | 72 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 121 ms ⚠️ | 262 ms ❌ | 125 ms ⚠️ | 132 ms ⚠️ | 243 ms ❌ | 135 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 127 ms | 163 ms | 135 ms | 90 ms | 163 ms | 96 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 130 ms | 167 ms | 142 ms | 92 ms | 164 ms | 97 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 134 ms | 374 ms | 138 ms | 170 ms | 263 ms | 145 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 138 ms | 404 ms | 142 ms | 178 ms | 270 ms | 147 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 2 ms | 17 ms | 28 ms | 53 ms | 39 ms | 2 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 2 ms | 17 ms | 28 ms | 53 ms | 39 ms | 2 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 292 ms ✅ | 224 ms ✅ | 142 ms ✅ | 108 ms ✅ | 153 ms ✅ | 92 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 98 ms ✅ | 93 ms ✅ | 219 ms ✅ | 244 ms ✅ | 121 ms ✅ | 87 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 162 ms ✅ | 299 ms ✅ | 223 ms ✅ | 285 ms ✅ | 324 ms ⚠️ | 144 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 152 ms ✅ | 323 ms ⚠️ | 160 ms ✅ | 291 ms ✅ | 298 ms ✅ | 152 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 379 ms ✅ | 389 ms ✅ | 403 ms ✅ | 378 ms ✅ | 917 ms ✅ | 474 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.28 x ✅ | 1.38 x ⚠️ | 1.60 x ⚠️ | 1.22 x ✅ | 1.08 x ✅ | 1.25 x ✅ |
| Full run with Squeal (`cmd.runAll`) | report |  | 43 s | 50 s | 55 s | 39 s | 67 s | 46 s |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1156 ms ✅ | 1212 ms ✅ | 1204 ms ✅ | 1188 ms ✅ | 1321 ms ✅ | 1169 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1649 ms ✅ | 1735 ms ✅ | 1589 ms ✅ | 2117 ms ✅ | 1945 ms ✅ | 1567 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3492 ms ✅ | 5314 ms ✅ | 4621 ms ✅ | 4568 ms ✅ | 6361 ms ✅ | 4127 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 41 s ✅ | 42 s ✅ | 46 s ✅ | 50 s ✅ | 57 s ✅ | 39 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 1.3 % core ⚠️ | 0.7 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.7 % core ✅ | 0.4 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 388 MiB ⚠️ | 429 MiB ⚠️ | 418 MiB ⚠️ | 439 MiB ⚠️ | 419 MiB ⚠️ | 480 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1052 MiB ✅ | 1065 MiB ✅ | 1022 MiB ✅ | 1124 MiB ✅ | 1033 MiB ✅ | 1085 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.1 s | 1.7 s | 1.4 s | 1.4 s | 2.0 s | 1.1 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.0 s | 1.5 s | 1.1 s | 1.2 s | 1.7 s | 0.9 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 151 MiB | 153 MiB | 153 MiB | 150 MiB | 146 MiB | 151 MiB |
| **Store** | | |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 18 MiB | 18 MiB | 19 MiB | 19 MiB | 19 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 1 ms | 2 ms | 0 ms | 3 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.6 s | 2.9 s | 2.6 s | 1.9 s | 3.4 s | 1.6 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.4 s | 0.5 s | 0.3 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 95 MiB | 111 MiB | 133 MiB | 145 MiB | 133 MiB | 149 MiB |
| **Store** | | |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s |
