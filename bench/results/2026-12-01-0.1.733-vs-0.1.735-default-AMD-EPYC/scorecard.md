# Squeal performance scorecard

Squeal 0.1.733 vs 0.1.735 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2467 MiB/s · 2026-12-01T21:16:48.764Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 78 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 65 | 85 | 95 | 83 | 63 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.733-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| wt-3@0.1.733-r2 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 75 | 100 | 83 | 75 |
| wt-3@0.1.733-r3 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| wt-3@0.1.735-r1 | 500 | 3 | 0% | 0 | ✅ | 72 | 63 | 75 | 90 | 83 | 50 |
| wt-3@0.1.735-r2 | 500 | 3 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-3@0.1.735-r3 | 500 | 3 | 0% | 0 | ✅ | 72 | 63 | 75 | 90 | 83 | 50 |

## 0.1.733 compared with 0.1.735 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.733 | 3 | ✅ | 82 (79–84) |  |  |  |  |  |  |
| wt-3 | 0.1.735 | 3 | ✅ | 75 (72–80) | -7 noise | +4 | -4 | -10 | +0 | -25 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.733 | 0.1.735 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 68 ms (65–72) | 76 ms (73–81) | +13% |
| wt-3 | Hook before each tool call (slowest 5%) | 130 ms (125–135) | 170 ms (141–189) | +31% |
| wt-3 | Hook after each batch of tool calls (median) | 97 ms (93–103) | 115 ms (110–121) | +18% |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 220 ms (207–231) | 231 ms (190–272) | +5% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 174 ms (164–188) | 198 ms (146–249) | +14% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 303 ms (252–382) | 289 ms (232–369) | -5% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 45 ms (20–64) | 87 ms (11–217) | +93% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 150 ms (101–182) | 137 ms (93–161) | -9% noise |
| wt-3 | `squeal status` (slowest 5%) | 318 ms (237–359) | 305 ms (250–359) | -4% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1235 ms (1208–1265) | 1273 ms (1242–1297) | +3% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.5–0.9) | 0.6 % core (0.4–0.8) | -13% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.5 s (0.4–0.6) | 0.8 s (0.5–1.3) | +65% noise |
| wt-3 | Daemon memory, peak | 424 MiB (385–466) | 395 MiB (388–408) | -7% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 712 MiB (692–730) | 750 MiB (695–816) | +5% noise |
| wt-3 | Store process memory, peak | 206 MiB (204–211) | 194 MiB (185–200) | -6% |
| wt-3 | Store writes that held the lock over 250 ms | 2.3 (1–3) | 7 (6–8) | +200% |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 284 ms (268–306) | 499 ms (413–569) | +75% |
| wt-3 | Logged lock holds, total | 0.6 s (0.3–0.8) | 2.6 s (2.1–3.0) | +309% |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.4 s (0.3–0.6) | +67% noise |
| wt-3 | `squeal impact` memory, peak | 143 MiB (132–150) | 144 MiB (135–149) | +1% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: wt-3@0.1.733-r1 130 ms ⚠️, wt-3@0.1.733-r2 135 ms ⚠️, wt-3@0.1.733-r3 125 ms ⚠️, wt-3@0.1.735-r1 179 ms ⚠️, wt-3@0.1.735-r2 141 ms ⚠️, wt-3@0.1.735-r3 189 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: wt-3@0.1.733-r1 231 ms ❌, wt-3@0.1.733-r2 223 ms ❌, wt-3@0.1.733-r3 207 ms ❌, wt-3@0.1.735-r1 230 ms ❌, wt-3@0.1.735-r2 190 ms ⚠️, wt-3@0.1.735-r3 272 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 4 of 6 cells: wt-3@0.1.733-r1 357 ms ⚠️, wt-3@0.1.733-r2 359 ms ⚠️, wt-3@0.1.735-r1 307 ms ⚠️, wt-3@0.1.735-r3 359 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 3 of 6 cells: wt-3@0.1.733-r2 338 ms ⚠️, wt-3@0.1.735-r1 314 ms ⚠️, wt-3@0.1.735-r3 325 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 3 of 6 cells: wt-3@0.1.735-r1 241 s ⚠️, wt-3@0.1.735-r2 186 s ⚠️, wt-3@0.1.735-r3 215 s ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 6 of 6 cells: wt-3@0.1.733-r1 466 MiB ⚠️, wt-3@0.1.733-r2 385 MiB ⚠️, wt-3@0.1.733-r3 421 MiB ⚠️, wt-3@0.1.735-r1 389 MiB ⚠️, wt-3@0.1.735-r2 388 MiB ⚠️, wt-3@0.1.735-r3 408 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 6 of 6 cells: wt-3@0.1.733-r1 3 ⚠️, wt-3@0.1.733-r2 3 ⚠️, wt-3@0.1.733-r3 1 ⚠️, wt-3@0.1.735-r1 8 ❌, wt-3@0.1.735-r2 6 ❌, wt-3@0.1.735-r3 7 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.733-r1: SHA-256 2176→2481 MiB/s, steal 0.1%
- wt-3@0.1.733-r2: SHA-256 2416→2422 MiB/s, steal 0.4%
- wt-3@0.1.733-r3: SHA-256 2458→2354 MiB/s, steal 0.1%
- wt-3@0.1.735-r1: SHA-256 2487→2389 MiB/s, steal 3.4%
- wt-3@0.1.735-r2: SHA-256 2385→2390 MiB/s, steal 1.6%
- wt-3@0.1.735-r3: SHA-256 2442→2312 MiB/s, steal 4.0%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.733-r1 | wt-3@0.1.733-r2 | wt-3@0.1.733-r3 | wt-3@0.1.735-r1 | wt-3@0.1.735-r2 | wt-3@0.1.735-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 66 ms | 72 ms | 65 ms | 73 ms | 76 ms | 81 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 130 ms ⚠️ | 135 ms ⚠️ | 125 ms ⚠️ | 179 ms ⚠️ | 141 ms ⚠️ | 189 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 93 ms | 103 ms | 95 ms | 113 ms | 110 ms | 121 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 231 ms ❌ | 223 ms ❌ | 207 ms ❌ | 230 ms ❌ | 190 ms ⚠️ | 272 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 188 ms | 170 ms | 164 ms | 199 ms | 146 ms | 249 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 236 ms | 181 ms | 178 ms | 211 ms | 146 ms | 250 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 382 ms | 274 ms | 252 ms | 265 ms | 232 ms | 369 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 383 ms | 343 ms | 300 ms | 266 ms | 286 ms | 467 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 64 ms | 20 ms | 52 ms | 34 ms | 11 ms | 217 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 64 ms | 20 ms | 52 ms | 34 ms | 11 ms | 217 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 101 ms ✅ | 168 ms ✅ | 182 ms ✅ | 156 ms ✅ | 161 ms ✅ | 93 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 150 ms ✅ | 151 ms ✅ | 165 ms ✅ | 366 ms ✅ | 256 ms ✅ | 352 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 357 ms ⚠️ | 359 ms ⚠️ | 237 ms ✅ | 307 ms ⚠️ | 250 ms ✅ | 359 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 274 ms ✅ | 338 ms ⚠️ | 296 ms ✅ | 314 ms ⚠️ | 253 ms ✅ | 325 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 479 ms ✅ | 602 ms ✅ | 387 ms ✅ | 485 ms ✅ | 765 ms ✅ | 382 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 370 ms ✅ | 436 ms ✅ | 290 ms ✅ | 221 ms ✅ | 546 ms ✅ | 254 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 49 s | 67 s | 46 s | 49 s | 76 s | 47 s |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1208 ms ✅ | 1265 ms ✅ | 1231 ms ✅ | 1242 ms ✅ | 1279 ms ✅ | 1297 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1589 ms ✅ | 1623 ms ✅ | 1652 ms ✅ | 1777 ms ✅ | 1652 ms ✅ | 1792 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 5673 ms ✅ | 6413 ms ✅ | 5712 ms ✅ | 6218 ms ✅ | 5748 ms ✅ | 6342 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 138 s ✅ | 122 s ✅ | 128 s ✅ | 241 s ⚠️ | 186 s ⚠️ | 215 s ⚠️ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.5 % core ✅ | 0.7 % core ✅ | 0.9 % core ✅ | 0.6 % core ✅ | 0.8 % core ✅ | 0.4 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 466 MiB ⚠️ | 385 MiB ⚠️ | 421 MiB ⚠️ | 389 MiB ⚠️ | 388 MiB ⚠️ | 408 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 714 MiB ✅ | 692 MiB ✅ | 730 MiB ✅ | 695 MiB ✅ | 737 MiB ✅ | 816 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.6 s | 0.4 s | 0.4 s | 1.3 s | 0.5 s | 0.6 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 3.2 s | 3.2 s | 2.9 s | 4.4 s | 3.7 s | 4.5 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 204 MiB | 211 MiB | 204 MiB | 200 MiB | 185 MiB | 198 MiB |
| **Store** | | |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 3 ⚠️ | 3 ⚠️ | 1 ⚠️ | 8 ❌ | 6 ❌ | 7 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 39 MiB | 38 MiB | 39 MiB | 36 MiB | 39 MiB | 39 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 42 ms | 78 ms | 54 ms | 36 ms | 60 ms | 59 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 5.8 s | 6.2 s | 5.2 s | 7.4 s | 6.8 s | 8.2 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.3 s | 0.6 s | 0.4 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 145 MiB | 150 MiB | 132 MiB | 147 MiB | 149 MiB | 135 MiB |
| **Store** | | |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 306 ms | 279 ms | 268 ms | 569 ms | 413 ms | 515 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.8 s | 0.8 s | 0.3 s | 3.0 s | 2.1 s | 2.7 s |
