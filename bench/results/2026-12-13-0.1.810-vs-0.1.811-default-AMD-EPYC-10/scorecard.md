# Squeal performance scorecard

Squeal 0.1.810 vs 0.1.811 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2335 MiB/s · 2026-12-13T22:18:03.941Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 87 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 73 | 90 | 100 | 83 | 88 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ff-ci@0.1.810-r1 | 500 | 1 | 0% | 0 | ✅ | 74 | 50 | 63 | 100 | 83 | 75 |
| ff-ci@0.1.810-r2 | 500 | 1 | 0% | 0 | ✅ | 88 | 88 | 88 | 100 | 67 | 100 |
| ff-ci@0.1.810-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ff-ci@0.1.811-r1 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ff-ci@0.1.811-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ff-ci@0.1.811-r3 | 500 | 1 | 0% | 0 | ✅ | 90 | 75 | 100 | 100 | 100 | 75 |

## 0.1.810 compared with 0.1.811 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ff-ci | 0.1.810 | 3 | ✅ | 85 (74–92) |  |  |  |  |  |  |
| ff-ci | 0.1.811 | 3 | ✅ | 89 (84–92) | +4 noise | +4 | +13 | +0 | +11 | -8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.810 | 0.1.811 | Δ% |
|---|---|---:|---:|---:|
| ff-ci | Hook before each tool call (median) | 55 ms (43–61) | 54 ms (53–55) | -1% noise |
| ff-ci | Hook before each tool call (slowest 5%) | 127 ms (74–221) | 90 ms (82–98) | -29% noise |
| ff-ci | Hook after each batch of tool calls (median) | 80 ms (58–100) | 78 ms (77–80) | -2% noise |
| ff-ci | Hook after each batch of tool calls (slowest 5%) | 260 ms (94–513) | 152 ms (125–192) | -41% noise |
| ff-ci | Hook before each tool call (slowest 1%) | 132 ms (78–230) | 101 ms (90–113) | -24% noise |
| ff-ci | Hook after each batch of tool calls (slowest 1%) | 420 ms (231–741) | 350 ms (274–463) | -17% noise |
| ff-ci | Hook write wait for the daemon main thread (longest) | 126 ms (1–375) | 23 ms (1–62) | -82% noise |
| ff-ci | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 0 | -100% noise |
| ff-ci | Hook at session start (slowest) | 157 ms (133–201) | 103 ms (92–114) | -35% |
| ff-ci | `squeal status` (slowest 5%) | 286 ms (157–544) | 226 ms (190–281) | -21% noise |
| ff-ci | Fast-forward: test files queued 3 s after it | 0 | 0 |  |
| ff-ci | Fast-forward: until no test file waits (polled before each later step) | 9.2 s (9.1–9.2) | 9.4 s (9.2–9.6) | +2% noise |
| ff-ci | Fast-forward: hook outputs after it that report its files as not run yet | 0 | 0 |  |
| ff-ci | Fast-forward: the agent's own edits after it until their verdict (median) | 1471 ms (1430–1516) | 1501 ms (1479–1532) | +2% noise |
| ff-ci | Edit that breaks a test until the agent is told (median) | 1164 ms (1132–1181) | 1193 ms (1158–1212) | +3% noise |
| ff-ci | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff-ci | CPU with no edits: the busiest daemon, plus the store process | 0.9 % core (0.4–1.9) | 0.3 % core (0.2–0.5) | -65% noise |
| ff-ci | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (0.5–1.8) | 0.8 s (0.6–1.2) | -17% noise |
| ff-ci | Daemon memory, peak | 349 MiB (319–368) | 315 MiB (287–330) | -10% noise |
| ff-ci | Daemon with its test runs, memory per worktree, peak | 913 MiB (908–918) | 884 MiB (873–901) | -3% |
| ff-ci | Store process memory, peak | 138 MiB (135–141) | 145 MiB (133–159) | +5% noise |
| ff-ci | Store writes that held the lock over 250 ms | 1 (0–3) | 1 (0–2) | +0% noise |
| ff-ci | Longest logged lock hold (only holds over 250 ms are logged) | 625 ms | 631 ms (296–965) | +1% |
| ff-ci | Logged lock holds, total | 0.5 s (0–1.6) | 0.5 s (0–1.3) | +0% noise |
| ff-ci | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.6 s (0.2–1.4) | 0.3 s (0.2–0.4) | -50% noise |
| ff-ci | `squeal impact` memory, peak | 117 MiB (92–144) | 123 MiB (109–133) | +5% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 5 of 6 cells: ff-ci@0.1.810-r1 221 ms ❌, ff-ci@0.1.810-r3 86 ms ⚠️, ff-ci@0.1.811-r1 82 ms ⚠️, ff-ci@0.1.811-r2 98 ms ⚠️, ff-ci@0.1.811-r3 89 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: ff-ci@0.1.810-r1 513 ms ❌, ff-ci@0.1.810-r2 94 ms ⚠️, ff-ci@0.1.810-r3 173 ms ⚠️, ff-ci@0.1.811-r1 141 ms ⚠️, ff-ci@0.1.811-r2 125 ms ⚠️, ff-ci@0.1.811-r3 192 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 1 of 6 cells: ff-ci@0.1.810-r1 544 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 1 of 6 cells: ff-ci@0.1.810-r1 476 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 3 of 6 cells: ff-ci@0.1.810-r1 1.34 x ⚠️, ff-ci@0.1.810-r2 1.40 x ⚠️, ff-ci@0.1.811-r1 1.32 x ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 6 cells: ff-ci@0.1.810-r2 1.9 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 5 of 6 cells: ff-ci@0.1.810-r1 319 MiB ⚠️, ff-ci@0.1.810-r2 368 MiB ⚠️, ff-ci@0.1.810-r3 362 MiB ⚠️, ff-ci@0.1.811-r1 327 MiB ⚠️, ff-ci@0.1.811-r2 330 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 3 of 6 cells: ff-ci@0.1.810-r1 3 ⚠️, ff-ci@0.1.811-r1 1 ⚠️, ff-ci@0.1.811-r3 2 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ff-ci@0.1.810-r1: SHA-256 2261→1822 MiB/s, steal 12.1%
- ff-ci@0.1.810-r2: SHA-256 2403→2443 MiB/s, steal 0.1%
- ff-ci@0.1.810-r3: SHA-256 2416→2357 MiB/s, steal 0.2%
- ff-ci@0.1.811-r1: SHA-256 1808→2255 MiB/s, steal 17.8%
- ff-ci@0.1.811-r2: SHA-256 2183→2420 MiB/s, steal 0.3%
- ff-ci@0.1.811-r3: SHA-256 2411→2233 MiB/s, steal 2.5%

## Every metric

| Metric | Healthy | Warn | ff-ci@0.1.810-r1 | ff-ci@0.1.810-r2 | ff-ci@0.1.810-r3 | ff-ci@0.1.811-r1 | ff-ci@0.1.811-r2 | ff-ci@0.1.811-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 61 ms | 43 ms | 61 ms | 55 ms | 53 ms | 54 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 221 ms ❌ | 74 ms ✅ | 86 ms ⚠️ | 82 ms ⚠️ | 98 ms ⚠️ | 89 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 100 ms | 58 ms | 81 ms | 80 ms | 77 ms | 79 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 513 ms ❌ | 94 ms ⚠️ | 173 ms ⚠️ | 141 ms ⚠️ | 125 ms ⚠️ | 192 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 230 ms | 78 ms | 87 ms | 90 ms | 113 ms | 99 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 233 ms | 79 ms | 88 ms | 92 ms | 117 ms | 102 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 741 ms | 231 ms | 288 ms | 274 ms | 311 ms | 463 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 798 ms | 281 ms | 324 ms | 321 ms | 380 ms | 562 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 375 ms | 1 ms | 1 ms | 5 ms | 1 ms | 62 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 375 ms | 1 ms | 1 ms | 5 ms | 1 ms | 62 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 1 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 133 ms ✅ | 201 ms ✅ | 137 ms ✅ | 92 ms ✅ | 114 ms ✅ | 102 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 703 ms ✅ | 76 ms ✅ | 126 ms ✅ | 111 ms ✅ | 92 ms ✅ | 155 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 544 ms ⚠️ | 157 ms ✅ | 158 ms ✅ | 190 ms ✅ | 206 ms ✅ | 281 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 476 ms ⚠️ | 164 ms ✅ | 158 ms ✅ | 185 ms ✅ | 159 ms ✅ | 261 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 489 ms ✅ | 295 ms ✅ | 308 ms ✅ | 1262 ms ✅ | 492 ms ✅ | 637 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.34 x ⚠️ | 1.40 x ⚠️ | 1.27 x ✅ | 1.32 x ⚠️ | 1.25 x ✅ | 0.96 x ✅ |
| Full run with Squeal (`cmd.runAll`) | report |  | 56 s | 40 s | 41 s | 140 s | 50 s | 44 s |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1181 ms ✅ | 1132 ms ✅ | 1178 ms ✅ | 1210 ms ✅ | 1158 ms ✅ | 1212 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1510 ms ✅ | 1436 ms ✅ | 1490 ms ✅ | 1494 ms ✅ | 1494 ms ✅ | 1511 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 2678 ms ✅ | 1537 ms ✅ | 1580 ms ✅ | 2129 ms ✅ | 1600 ms ✅ | 2146 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run, store aging or CI setup did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 159 s ✅ | 35 s ✅ | 44 s ✅ | 44 s ✅ | 36 s ✅ | 68 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | 0.6 s | 0.6 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | 9.2 s ✅ | 9.1 s ✅ | 9.1 s ✅ | 9.2 s ✅ | 9.3 s ✅ | 9.6 s ✅ |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | 1516 ms ✅ | 1430 ms ✅ | 1467 ms ✅ | 1492 ms ✅ | 1479 ms ✅ | 1532 ms ✅ |
| **Resources** | | |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 1.9 % core ⚠️ | 0.5 % core ✅ | 0.2 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 319 MiB ⚠️ | 368 MiB ⚠️ | 362 MiB ⚠️ | 327 MiB ⚠️ | 330 MiB ⚠️ | 287 MiB ✅ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 918 MiB ✅ | 911 MiB ✅ | 908 MiB ✅ | 873 MiB ✅ | 901 MiB ✅ | 877 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.8 s | 0.5 s | 0.7 s | 0.7 s | 0.6 s | 1.2 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 2.8 s | 0.5 s | 0.8 s | 0.7 s | 0.7 s | 2.2 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 135 MiB | 139 MiB | 141 MiB | 133 MiB | 159 MiB | 143 MiB |
| **Store** | | |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 3 ⚠️ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 2 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 19 MiB | 21 MiB | 20 MiB | 22 MiB | 22 MiB |
| Result rows in the store (`store.results`) | report |  | 9863 | 9863 | 9863 | 9863 | 9863 | 9863 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 0 ms | 3 ms | 4 ms | 0 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 4.0 s | 0.8 s | 1.2 s | 3.2 s | 2.8 s | 3.7 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 1.4 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 144 MiB | 116 MiB | 92 MiB | 127 MiB | 109 MiB | 133 MiB |
| **Store** | | |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 625 ms | n/a | n/a | 296 ms | n/a | 965 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 1.6 s | 0 s | 0 s | 0.3 s | 0 s | 1.3 s |
