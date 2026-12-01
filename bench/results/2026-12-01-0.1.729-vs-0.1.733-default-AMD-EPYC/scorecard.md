# Squeal performance scorecard

Squeal 0.1.729 vs 0.1.733 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1367 MiB/s · 2026-12-01T15:58:46.536Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 60 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 50 | 73 | 43 | 83 | 50 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| stress@0.1.729-r1 | 500 | 6 | 100% | 0 | ✅ | 60 | 50 | 75 | 40 | 83 | 50 |
| stress@0.1.729-r2 | 500 | 6 | 100% | 0 | ✅ | 60 | 50 | 75 | 40 | 83 | 50 |
| stress@0.1.729-r3 | 500 | 6 | 100% | 0 | ✅ | 57 | 50 | 63 | 40 | 83 | 50 |
| stress@0.1.733-r1 | 500 | 6 | 100% | 0 | ✅ | 62 | 50 | 75 | 50 | 83 | 50 |
| stress@0.1.733-r2 | 500 | 6 | 100% | 0 | ✅ | 62 | 50 | 75 | 50 | 83 | 50 |
| stress@0.1.733-r3 | 500 | 6 | 100% | 0 | ✅ | 60 | 50 | 75 | 40 | 83 | 50 |

## 0.1.729 compared with 0.1.733 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| stress | 0.1.729 | 3 | ✅ | 59 (57–60) |  |  |  |  |  |  |
| stress | 0.1.733 | 3 | ✅ | 61 (60–62) | +2 noise | +0 | +4 | +7 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.729 | 0.1.733 | Δ% |
|---|---|---:|---:|---:|
| stress | Hook before each tool call (median) | 189 ms (182–198) | 183 ms (173–192) | -3% noise |
| stress | Hook before each tool call (slowest 5%) | 343 ms (322–356) | 326 ms (324–328) | -5% noise |
| stress | Hook after each batch of tool calls (median) | 256 ms (245–268) | 251 ms (243–266) | -2% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 469 ms (446–490) | 438 ms (402–474) | -7% noise |
| stress | Hook before each tool call (slowest 1%) | 400 ms (371–436) | 413 ms (392–433) | +3% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 830 ms (728–960) | 727 ms (662–764) | -12% noise |
| stress | Hook write wait for the daemon main thread (longest) | 730 ms (566–833) | 613 ms (601–629) | -16% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 5.3 (4–6) | 4.3 (4–5) | -19% noise |
| stress | Hook at session start (slowest) | 429 ms (355–540) | 354 ms (346–366) | -18% noise |
| stress | `squeal status` (slowest 5%) | 674 ms (554–839) | 612 ms (557–671) | -9% noise |
| stress | Edit that breaks a test until the agent is told (median) | 4901 ms (4101–5401) | 4556 ms (4098–5277) | -7% noise |
| stress | Edits with a verdict within the 60 s agents wait | 99 % (97–100) | 99 % (98–100) | +0% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core | 0.6 % core (0.6–0.7) | -3% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 2.4 s (1.0–3.2) | 1.5 s (1.5–1.6) | -37% noise |
| stress | Daemon memory, peak | 305 MiB (300–308) | 308 MiB (303–316) | +1% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 694 MiB (672–712) | 700 MiB (698–704) | +1% noise |
| stress | Store process memory, peak | 221 MiB (210–245) | 211 MiB (205–215) | -5% noise |
| stress | Store writes that held the lock over 250 ms | 12 (8–15) | 10 (8–12) | -11% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 794 ms (745–834) | 721 ms (618–896) | -9% noise |
| stress | Logged lock holds, total | 5.5 s (4.1–7.3) | 4.6 s (3.7–5.5) | -16% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.7 s (0.5–0.8) | 0.7 s | -4% noise |
| stress | `squeal impact` memory, peak | 130 MiB (129–131) | 133 MiB (131–136) | +2% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: stress@0.1.729-r1 322 ms ❌, stress@0.1.729-r2 356 ms ❌, stress@0.1.729-r3 351 ms ❌, stress@0.1.733-r1 327 ms ❌, stress@0.1.733-r2 328 ms ❌, stress@0.1.733-r3 324 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: stress@0.1.729-r1 446 ms ❌, stress@0.1.729-r2 490 ms ❌, stress@0.1.729-r3 471 ms ❌, stress@0.1.733-r1 402 ms ❌, stress@0.1.733-r2 439 ms ❌, stress@0.1.733-r3 474 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 6 of 6 cells: stress@0.1.729-r1 554 ms ⚠️, stress@0.1.729-r2 631 ms ⚠️, stress@0.1.729-r3 839 ms ⚠️, stress@0.1.733-r1 609 ms ⚠️, stress@0.1.733-r2 557 ms ⚠️, stress@0.1.733-r3 671 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 6 of 6 cells: stress@0.1.729-r1 535 ms ⚠️, stress@0.1.729-r2 553 ms ⚠️, stress@0.1.729-r3 620 ms ⚠️, stress@0.1.733-r1 614 ms ⚠️, stress@0.1.733-r2 565 ms ⚠️, stress@0.1.733-r3 666 ms ⚠️
- **Commands · `squeal start` in another worktree on the shared store** (healthy ≤ 2000 ms): 1 of 6 cells: stress@0.1.729-r3 2103 ms ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 6 of 6 cells: stress@0.1.729-r1 4101 ms ⚠️, stress@0.1.729-r2 5401 ms ⚠️, stress@0.1.729-r3 5203 ms ⚠️, stress@0.1.733-r1 4098 ms ⚠️, stress@0.1.733-r2 4291 ms ⚠️, stress@0.1.733-r3 5277 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 6 of 6 cells: stress@0.1.729-r1 4133 ms ⚠️, stress@0.1.729-r2 4315 ms ⚠️, stress@0.1.729-r3 4266 ms ⚠️, stress@0.1.733-r1 4129 ms ⚠️, stress@0.1.733-r2 4206 ms ⚠️, stress@0.1.733-r3 4222 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 6 of 6 cells: stress@0.1.729-r1 30587 ms ❌, stress@0.1.729-r2 31927 ms ❌, stress@0.1.729-r3 31797 ms ❌, stress@0.1.733-r1 28585 ms ⚠️, stress@0.1.733-r2 29559 ms ⚠️, stress@0.1.733-r3 33843 ms ❌
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 6 cells: stress@0.1.729-r1 late ❌, stress@0.1.729-r2 late ❌, stress@0.1.729-r3 late ❌, stress@0.1.733-r1 late ❌, stress@0.1.733-r2 late ❌, stress@0.1.733-r3 late ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 6 of 6 cells: stress@0.1.729-r1 300 MiB ⚠️, stress@0.1.729-r2 308 MiB ⚠️, stress@0.1.729-r3 307 MiB ⚠️, stress@0.1.733-r1 303 MiB ⚠️, stress@0.1.733-r2 306 MiB ⚠️, stress@0.1.733-r3 316 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 6 of 6 cells: stress@0.1.729-r1 12 ❌, stress@0.1.729-r2 8 ❌, stress@0.1.729-r3 15 ❌, stress@0.1.733-r1 11 ❌, stress@0.1.733-r2 12 ❌, stress@0.1.733-r3 8 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- stress@0.1.729-r1: SHA-256 1369→1335 MiB/s, steal 0.0%
- stress@0.1.729-r2: SHA-256 1372→1354 MiB/s, steal 0.0%
- stress@0.1.729-r3: SHA-256 1355→1381 MiB/s, steal 0.0%
- stress@0.1.733-r1: SHA-256 1371→1370 MiB/s, steal 0.0%
- stress@0.1.733-r2: SHA-256 1374→1375 MiB/s, steal 0.0%
- stress@0.1.733-r3: SHA-256 1381→1378 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | stress@0.1.729-r1 | stress@0.1.729-r2 | stress@0.1.729-r3 | stress@0.1.733-r1 | stress@0.1.733-r2 | stress@0.1.733-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 182 ms | 198 ms | 187 ms | 173 ms | 183 ms | 192 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 322 ms ❌ | 356 ms ❌ | 351 ms ❌ | 327 ms ❌ | 328 ms ❌ | 324 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 245 ms | 268 ms | 255 ms | 243 ms | 246 ms | 266 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 446 ms ❌ | 490 ms ❌ | 471 ms ❌ | 402 ms ❌ | 439 ms ❌ | 474 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 371 ms | 436 ms | 392 ms | 415 ms | 392 ms | 433 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 382 ms | 535 ms | 451 ms | 461 ms | 515 ms | 449 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 728 ms | 803 ms | 960 ms | 662 ms | 764 ms | 755 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 846 ms | 1129 ms | 1063 ms | 871 ms | 874 ms | 879 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 566 ms | 792 ms | 833 ms | 609 ms | 601 ms | 629 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 566 ms | 792 ms | 833 ms | 609 ms | 601 ms | 629 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 4 | 6 | 6 | 4 | 4 | 5 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 540 ms ✅ | 355 ms ✅ | 393 ms ✅ | 346 ms ✅ | 349 ms ✅ | 366 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 775 ms ✅ | 457 ms ✅ | 368 ms ✅ | 358 ms ✅ | 348 ms ✅ | 332 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 554 ms ⚠️ | 631 ms ⚠️ | 839 ms ⚠️ | 609 ms ⚠️ | 557 ms ⚠️ | 671 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 535 ms ⚠️ | 553 ms ⚠️ | 620 ms ⚠️ | 614 ms ⚠️ | 565 ms ⚠️ | 666 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 1069 ms ✅ | 976 ms ✅ | 1119 ms ✅ | 1880 ms ✅ | 1257 ms ✅ | 949 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 1529 ms ✅ | 1100 ms ✅ | 2103 ms ⚠️ | 1897 ms ✅ | 1207 ms ✅ | 982 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 374 s | 344 s | 444 s | 321 s | 330 s | 346 s |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 4101 ms ⚠️ | 5401 ms ⚠️ | 5203 ms ⚠️ | 4098 ms ⚠️ | 4291 ms ⚠️ | 5277 ms ⚠️ |
| **Correctness** | | |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 4133 ms ⚠️ | 4315 ms ⚠️ | 4266 ms ⚠️ | 4129 ms ⚠️ | 4206 ms ⚠️ | 4222 ms ⚠️ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 30587 ms ❌ | 31927 ms ❌ | 31797 ms ❌ | 28585 ms ⚠️ | 29559 ms ⚠️ | 33843 ms ❌ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 97 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 98 % ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.6 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.7 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 300 MiB ⚠️ | 308 MiB ⚠️ | 307 MiB ⚠️ | 303 MiB ⚠️ | 306 MiB ⚠️ | 316 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 672 MiB ✅ | 698 MiB ✅ | 712 MiB ✅ | 699 MiB ✅ | 698 MiB ✅ | 704 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 3.1 s | 3.2 s | 1.0 s | 1.5 s | 1.5 s | 1.6 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 4.2 s | 4.6 s | 4.5 s | 4.2 s | 4.2 s | 4.5 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 210 MiB | 245 MiB | 210 MiB | 215 MiB | 213 MiB | 205 MiB |
| **Store** | | |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 12 ❌ | 8 ❌ | 15 ❌ | 11 ❌ | 12 ❌ | 8 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 42 MiB | 42 MiB | 42 MiB | 43 MiB | 42 MiB | 42 MiB |
| Result rows in the store (`store.results`) | report |  | 9618 | 9716 | 10136 | 9765 | 9779 | 10304 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 198 ms | 99 ms | 232 ms | 156 ms | 137 ms | 185 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 16 s | 18 s | 19 s | 17 s | 18 s | 17 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 2 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 0 | 1 |
| **Commands** | | |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.8 s | 0.8 s | 0.5 s | 0.7 s | 0.7 s | 0.7 s |
| **Resources** | | |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 131 MiB | 129 MiB | 129 MiB | 136 MiB | 132 MiB | 131 MiB |
| **Store** | | |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 745 ms | 804 ms | 834 ms | 618 ms | 896 ms | 649 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 5.3 s | 4.1 s | 7.3 s | 4.8 s | 5.5 s | 3.7 s |
