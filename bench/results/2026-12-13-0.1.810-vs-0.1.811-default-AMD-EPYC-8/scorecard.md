# Squeal performance scorecard

Squeal 0.1.810 vs 0.1.811 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.7 GiB · SHA-256 2047 MiB/s · 2026-12-13T16:21:37.969Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 89 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 88 | 96 | 100 | 67 | 96 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ff-known@0.1.810-r1 | 500 | 1 | 0% | 0 | ✅ | 91 | 88 | 100 | 100 | 67 | 100 |
| ff-known@0.1.810-r2 | 500 | 1 | 0% | 0 | ✅ | 86 | 88 | 100 | 100 | 67 | 75 |
| ff-known@0.1.810-r3 | 500 | 1 | 0% | 0 | ✅ | 88 | 88 | 88 | 100 | 67 | 100 |
| ff-known@0.1.811-r1 | 500 | 1 | 0% | 0 | ✅ | 91 | 88 | 100 | 100 | 67 | 100 |
| ff-known@0.1.811-r2 | 500 | 1 | 0% | 0 | ✅ | 91 | 88 | 100 | 100 | 67 | 100 |
| ff-known@0.1.811-r3 | 500 | 1 | 0% | 0 | ✅ | 88 | 88 | 88 | 100 | 67 | 100 |

## 0.1.810 compared with 0.1.811 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ff-known | 0.1.810 | 3 | ✅ | 88 (86–91) |  |  |  |  |  |  |
| ff-known | 0.1.811 | 3 | ✅ | 90 (88–91) | +2 noise | +0 | +0 | +0 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.810 | 0.1.811 | Δ% |
|---|---|---:|---:|---:|
| ff-known | Hook before each tool call (median) | 48 ms (47–49) | 47 ms (43–51) | -2% noise |
| ff-known | Hook before each tool call (slowest 5%) | 71 ms (63–80) | 62 ms (57–68) | -12% noise |
| ff-known | Hook after each batch of tool calls (median) | 65 ms (64–66) | 61 ms (56–66) | -6% noise |
| ff-known | Hook after each batch of tool calls (slowest 5%) | 108 ms (103–117) | 104 ms (100–106) | -4% noise |
| ff-known | Hook before each tool call (slowest 1%) | 92 ms (73–120) | 74 ms (68–81) | -19% noise |
| ff-known | Hook after each batch of tool calls (slowest 1%) | 262 ms (232–281) | 250 ms (236–260) | -4% noise |
| ff-known | Hook write wait for the daemon main thread (longest) | 18 ms (9–27) | 3 ms (1–4) | -83% |
| ff-known | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff-known | Hook at session start (slowest) | 112 ms (93–142) | 105 ms (101–114) | -6% noise |
| ff-known | `squeal status` (slowest 5%) | 136 ms (121–155) | 139 ms (129–145) | +2% noise |
| ff-known | Fast-forward: test files queued 3 s after it | 0 | 0 |  |
| ff-known | Fast-forward: until no test file waits (polled before each later step) | 9.1 s (9.0–9.1) | 9.1 s | -0% noise |
| ff-known | Fast-forward: hook outputs after it that report its files as not run yet | 0 | 0 |  |
| ff-known | Fast-forward: the agent's own edits after it until their verdict (median) | 1467 ms (1457–1473) | 807 ms (453–1493) | -45% noise |
| ff-known | Edit that breaks a test until the agent is told (median) | 1157 ms (1154–1160) | 1151 ms (1147–1154) | -1% |
| ff-known | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff-known | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.3–0.6) | 0.5 % core (0.4–0.7) | +18% noise |
| ff-known | CPU per edit: daemons with their test runs, plus the store process | 0.6 s | 0.6 s (0.5–0.6) | -3% noise |
| ff-known | Daemon memory, peak | 353 MiB (340–376) | 366 MiB (351–383) | +4% noise |
| ff-known | Daemon with its test runs, memory per worktree, peak | 1410 MiB (1398–1429) | 1434 MiB (1430–1438) | +2% |
| ff-known | Store process memory, peak | 168 MiB (158–177) | 151 MiB (146–155) | -10% |
| ff-known | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0 | -100% noise |
| ff-known | Longest logged lock hold (only holds over 250 ms are logged) | 269 ms | n/a |  |
| ff-known | Logged lock holds, total | 0.1 s (0–0.3) | 0 s | -100% noise |
| ff-known | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | +1% noise |
| ff-known | `squeal impact` memory, peak | 111 MiB (102–125) | 135 MiB (129–142) | +21% |

## What is not healthy

- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: ff-known@0.1.810-r1 117 ms ⚠️, ff-known@0.1.810-r2 106 ms ⚠️, ff-known@0.1.810-r3 103 ms ⚠️, ff-known@0.1.811-r1 106 ms ⚠️, ff-known@0.1.811-r2 106 ms ⚠️, ff-known@0.1.811-r3 100 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 2 of 6 cells: ff-known@0.1.810-r3 1.37 x ⚠️, ff-known@0.1.811-r3 1.31 x ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 6 of 6 cells: ff-known@0.1.810-r1 376 MiB ⚠️, ff-known@0.1.810-r2 344 MiB ⚠️, ff-known@0.1.810-r3 340 MiB ⚠️, ff-known@0.1.811-r1 363 MiB ⚠️, ff-known@0.1.811-r2 351 MiB ⚠️, ff-known@0.1.811-r3 383 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 6 cells: ff-known@0.1.810-r1 1398 MiB ⚠️, ff-known@0.1.810-r2 1402 MiB ⚠️, ff-known@0.1.810-r3 1429 MiB ⚠️, ff-known@0.1.811-r1 1438 MiB ⚠️, ff-known@0.1.811-r2 1430 MiB ⚠️, ff-known@0.1.811-r3 1435 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 1 of 6 cells: ff-known@0.1.810-r2 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ff-known@0.1.810-r1: SHA-256 2052→2046 MiB/s, steal 0.1%
- ff-known@0.1.810-r2: SHA-256 2034→1961 MiB/s, steal 0.1%
- ff-known@0.1.810-r3: SHA-256 1946→2036 MiB/s, steal 0.2%
- ff-known@0.1.811-r1: SHA-256 2020→2043 MiB/s, steal 0.1%
- ff-known@0.1.811-r2: SHA-256 2047→2011 MiB/s, steal 0.0%
- ff-known@0.1.811-r3: SHA-256 1964→2047 MiB/s, steal 0.4%

## Every metric

| Metric | Healthy | Warn | ff-known@0.1.810-r1 | ff-known@0.1.810-r2 | ff-known@0.1.810-r3 | ff-known@0.1.811-r1 | ff-known@0.1.811-r2 | ff-known@0.1.811-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 49 ms | 48 ms | 47 ms | 51 ms | 47 ms | 43 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 69 ms ✅ | 80 ms ✅ | 63 ms ✅ | 68 ms ✅ | 62 ms ✅ | 57 ms ✅ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 64 ms | 64 ms | 66 ms | 66 ms | 61 ms | 56 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 117 ms ⚠️ | 106 ms ⚠️ | 103 ms ⚠️ | 106 ms ⚠️ | 106 ms ⚠️ | 100 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 120 ms | 82 ms | 73 ms | 81 ms | 73 ms | 68 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 132 ms | 83 ms | 75 ms | 84 ms | 76 ms | 71 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 232 ms | 272 ms | 281 ms | 260 ms | 254 ms | 236 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 274 ms | 332 ms | 345 ms | 315 ms | 308 ms | 285 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 17 ms | 27 ms | 9 ms | 1 ms | 4 ms | 4 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 17 ms | 27 ms | 9 ms | 1 ms | 4 ms | 4 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 142 ms ✅ | 100 ms ✅ | 93 ms ✅ | 101 ms ✅ | 114 ms ✅ | 101 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 104 ms ✅ | 158 ms ✅ | 110 ms ✅ | 108 ms ✅ | 99 ms ✅ | 95 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 132 ms ✅ | 155 ms ✅ | 121 ms ✅ | 142 ms ✅ | 129 ms ✅ | 145 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 133 ms ✅ | 143 ms ✅ | 126 ms ✅ | 132 ms ✅ | 130 ms ✅ | 123 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 378 ms ✅ | 575 ms ✅ | 535 ms ✅ | 375 ms ✅ | 377 ms ✅ | 535 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.28 x ✅ | 1.27 x ✅ | 1.37 x ⚠️ | 1.24 x ✅ | 1.27 x ✅ | 1.31 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 40 s | 42 s | 48 s | 39 s | 41 s | 49 s |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1154 ms ✅ | 1160 ms ✅ | 1156 ms ✅ | 1154 ms ✅ | 1152 ms ✅ | 1147 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1471 ms ✅ | 1481 ms ✅ | 1465 ms ✅ | 1485 ms ✅ | 982 ms ✅ | 1442 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 1497 ms ✅ | 1498 ms ✅ | 1526 ms ✅ | 1522 ms ✅ | 1490 ms ✅ | 1486 ms ✅ |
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
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 38 s ✅ | 44 s ✅ | 40 s ✅ | 39 s ✅ | 39 s ✅ | 38 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | 9.0 s ✅ | 9.1 s ✅ | 9.1 s ✅ | 9.1 s ✅ | 9.1 s ✅ | 9.1 s ✅ |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | 1470 ms ✅ | 1473 ms ✅ | 1457 ms ✅ | 1493 ms ✅ | 474 ms ✅ | 453 ms ✅ |
| **Resources** | | |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.7 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 376 MiB ⚠️ | 344 MiB ⚠️ | 340 MiB ⚠️ | 363 MiB ⚠️ | 351 MiB ⚠️ | 383 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1398 MiB ⚠️ | 1402 MiB ⚠️ | 1429 MiB ⚠️ | 1438 MiB ⚠️ | 1430 MiB ⚠️ | 1435 MiB ⚠️ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.5 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.7 s | 0.7 s | 0.6 s | 0.7 s | 0.6 s | 0.6 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 168 MiB | 177 MiB | 158 MiB | 151 MiB | 146 MiB | 155 MiB |
| **Store** | | |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 24 MiB | 23 MiB | 24 MiB | 24 MiB | 24 MiB | 24 MiB |
| Result rows in the store (`store.results`) | report |  | 9863 | 9863 | 9863 | 9863 | 9863 | 9863 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.1 s | 1.1 s | 1.2 s | 1.1 s | 1.1 s | 1.1 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 107 MiB | 125 MiB | 102 MiB | 129 MiB | 142 MiB | 132 MiB |
| **Store** | | |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | 269 ms | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0.3 s | 0 s | 0 s | 0 s | 0 s |
