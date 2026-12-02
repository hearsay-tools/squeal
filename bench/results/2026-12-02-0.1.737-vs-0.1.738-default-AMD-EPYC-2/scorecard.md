# Squeal performance scorecard

Squeal 0.1.737 vs 0.1.738 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1836 MiB/s · 2026-12-02T18:19:36.472Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 79 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 69 | 96 | 97 | 83 | 50 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.737-r1 | 500 | 3 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-3@0.1.737-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.737-r3 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-3@0.1.738-r1 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 88 | 100 | 83 | 50 |
| wt-3@0.1.738-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.738-r3 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 88 | 100 | 83 | 50 |

## 0.1.737 compared with 0.1.738 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.737 | 3 | ✅ | 79 (77–82) |  |  |  |  |  |  |
| wt-3 | 0.1.738 | 3 | ✅ | 78 (77–82) | -1 noise | -4 | -8 | +7 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.737 | 0.1.738 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 77 ms (70–89) | 82 ms (77–88) | +7% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 141 ms (114–169) | 152 ms (144–166) | +7% noise |
| wt-3 | Hook after each batch of tool calls (median) | 105 ms (96–122) | 109 ms (100–121) | +4% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 200 ms (185–225) | 215 ms (198–239) | +8% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 189 ms (130–271) | 174 ms (169–177) | -8% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 239 ms (232–244) | 277 ms (241–298) | +16% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 31 ms (10–56) | 36 ms (19–66) | +15% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 161 ms (153–167) | 178 ms (173–187) | +11% |
| wt-3 | `squeal status` (slowest 5%) | 251 ms (212–288) | 297 ms (286–303) | +18% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1274 ms (1241–1319) | 1307 ms (1292–1338) | +3% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core (0.5–0.8) | 0.7 % core (0.5–0.8) | +8% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.5 s (0.4–0.6) | 0.5 s (0.4–0.6) | +5% noise |
| wt-3 | Daemon memory, peak | 393 MiB (386–399) | 421 MiB (406–445) | +7% |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 710 MiB (677–740) | 705 MiB (692–712) | -1% noise |
| wt-3 | Store process memory, peak | 202 MiB (193–218) | 206 MiB (187–222) | +2% noise |
| wt-3 | Store writes that held the lock over 250 ms | 7.3 (7–8) | 7 | -5% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 394 ms (345–441) | 375 ms (367–385) | -5% noise |
| wt-3 | Logged lock holds, total | 2.4 s (2.2–2.9) | 2.2 s (2.2–2.3) | -8% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.4) | 0.3 s (0.3–0.4) | -6% noise |
| wt-3 | `squeal impact` memory, peak | 140 MiB (135–149) | 135 MiB (124–152) | -4% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: wt-3@0.1.737-r1 114 ms ⚠️, wt-3@0.1.737-r2 141 ms ⚠️, wt-3@0.1.737-r3 169 ms ⚠️, wt-3@0.1.738-r1 146 ms ⚠️, wt-3@0.1.738-r2 144 ms ⚠️, wt-3@0.1.738-r3 166 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: wt-3@0.1.737-r1 190 ms ⚠️, wt-3@0.1.737-r2 185 ms ⚠️, wt-3@0.1.737-r3 225 ms ❌, wt-3@0.1.738-r1 209 ms ❌, wt-3@0.1.738-r2 198 ms ⚠️, wt-3@0.1.738-r3 239 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 2 of 6 cells: wt-3@0.1.738-r1 303 ms ⚠️, wt-3@0.1.738-r3 302 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 2 of 6 cells: wt-3@0.1.737-r1 183 s ⚠️, wt-3@0.1.737-r3 187 s ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 6 of 6 cells: wt-3@0.1.737-r1 394 MiB ⚠️, wt-3@0.1.737-r2 386 MiB ⚠️, wt-3@0.1.737-r3 399 MiB ⚠️, wt-3@0.1.738-r1 406 MiB ⚠️, wt-3@0.1.738-r2 411 MiB ⚠️, wt-3@0.1.738-r3 445 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 6 of 6 cells: wt-3@0.1.737-r1 7 ❌, wt-3@0.1.737-r2 7 ❌, wt-3@0.1.737-r3 8 ❌, wt-3@0.1.738-r1 7 ❌, wt-3@0.1.738-r2 7 ❌, wt-3@0.1.738-r3 7 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.737-r1: SHA-256 1795→1763 MiB/s, steal 2.2%
- wt-3@0.1.737-r2: SHA-256 1772→1780 MiB/s, steal 1.3%
- wt-3@0.1.737-r3: SHA-256 1864→1800 MiB/s, steal 5.5%
- wt-3@0.1.738-r1: SHA-256 1773→1789 MiB/s, steal 2.1%
- wt-3@0.1.738-r2: SHA-256 1816→1788 MiB/s, steal 1.3%
- wt-3@0.1.738-r3: SHA-256 1815→1786 MiB/s, steal 3.6%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.737-r1 | wt-3@0.1.737-r2 | wt-3@0.1.737-r3 | wt-3@0.1.738-r1 | wt-3@0.1.738-r2 | wt-3@0.1.738-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 70 ms | 71 ms | 89 ms | 80 ms | 77 ms | 88 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 114 ms ⚠️ | 141 ms ⚠️ | 169 ms ⚠️ | 146 ms ⚠️ | 144 ms ⚠️ | 166 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 96 ms | 99 ms | 122 ms | 107 ms | 100 ms | 121 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 190 ms ⚠️ | 185 ms ⚠️ | 225 ms ❌ | 209 ms ❌ | 198 ms ⚠️ | 239 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 130 ms | 167 ms | 271 ms | 169 ms | 175 ms | 177 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 143 ms | 187 ms | 366 ms | 176 ms | 180 ms | 187 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 232 ms | 241 ms | 244 ms | 298 ms | 241 ms | 293 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 256 ms | 260 ms | 290 ms | 306 ms | 328 ms | 307 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 56 ms | 10 ms | 28 ms | 23 ms | 66 ms | 19 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 56 ms | 10 ms | 28 ms | 23 ms | 66 ms | 19 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 153 ms ✅ | 167 ms ✅ | 163 ms ✅ | 175 ms ✅ | 187 ms ✅ | 173 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 291 ms ✅ | 226 ms ✅ | 223 ms ✅ | 208 ms ✅ | 191 ms ✅ | 254 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 212 ms ✅ | 252 ms ✅ | 288 ms ✅ | 303 ms ⚠️ | 286 ms ✅ | 302 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 246 ms ✅ | 258 ms ✅ | 272 ms ✅ | 248 ms ✅ | 278 ms ✅ | 260 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 614 ms ✅ | 561 ms ✅ | 606 ms ✅ | 666 ms ✅ | 424 ms ✅ | 592 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 400 ms ✅ | 443 ms ✅ | 390 ms ✅ | 394 ms ✅ | 413 ms ✅ | 372 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 53 s | 57 s | 57 s | 56 s | 52 s | 54 s |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1260 ms ✅ | 1241 ms ✅ | 1319 ms ✅ | 1293 ms ✅ | 1292 ms ✅ | 1338 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1583 ms ✅ | 1612 ms ✅ | 1733 ms ✅ | 1631 ms ✅ | 1611 ms ✅ | 1745 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 5230 ms ✅ | 5236 ms ✅ | 5811 ms ✅ | 5777 ms ✅ | 5723 ms ✅ | 5813 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 183 s ⚠️ | 141 s ✅ | 187 s ⚠️ | 145 s ✅ | 157 s ✅ | 164 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.7 % core ✅ | 0.8 % core ✅ | 0.5 % core ✅ | 0.8 % core ✅ | 0.5 % core ✅ | 0.8 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 394 MiB ⚠️ | 386 MiB ⚠️ | 399 MiB ⚠️ | 406 MiB ⚠️ | 411 MiB ⚠️ | 445 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 711 MiB ✅ | 740 MiB ✅ | 677 MiB ✅ | 712 MiB ✅ | 692 MiB ✅ | 710 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.5 s | 0.4 s | 0.6 s | 0.4 s | 0.5 s | 0.6 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 2.7 s | 2.8 s | 3.4 s | 3.0 s | 3.0 s | 3.4 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 218 MiB | 195 MiB | 193 MiB | 187 MiB | 210 MiB | 222 MiB |
| **Store** | | |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 7 ❌ | 7 ❌ | 8 ❌ | 7 ❌ | 7 ❌ | 7 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 38 MiB | 39 MiB | 39 MiB | 39 MiB | 39 MiB | 39 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 62 ms | 32 ms | 63 ms | 42 ms | 75 ms | 65 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 4.9 s | 5.3 s | 6.5 s | 5.4 s | 5.0 s | 6.2 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.4 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 135 MiB | 149 MiB | 138 MiB | 124 MiB | 131 MiB | 152 MiB |
| **Store** | | |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 397 ms | 345 ms | 441 ms | 367 ms | 372 ms | 385 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 2.3 s | 2.2 s | 2.9 s | 2.2 s | 2.3 s | 2.2 s |
