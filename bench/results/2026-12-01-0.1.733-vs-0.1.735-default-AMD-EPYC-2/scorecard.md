# Squeal performance scorecard

Squeal 0.1.733 vs 0.1.735 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2009 MiB/s · 2026-12-01T22:16:01.138Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 82 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 75 | 100 | 100 | 83 | 50 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.733-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.733-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.733-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.735-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.735-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.735-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |

## 0.1.733 compared with 0.1.735 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.733 | 3 | ✅ | 82 (82–82) |  |  |  |  |  |  |
| wt-3 | 0.1.735 | 3 | ✅ | 82 (82–82) | +0 noise | +0 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.733 | 0.1.735 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 54 ms (52–55) | 55 ms (53–59) | +2% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 100 ms (87–108) | 96 ms (90–100) | -4% noise |
| wt-3 | Hook after each batch of tool calls (median) | 75 ms (73–78) | 76 ms (71–80) | +2% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 121 ms (106–130) | 126 ms (122–133) | +4% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 118 ms (99–140) | 144 ms (124–171) | +22% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 153 ms (131–184) | 170 ms (136–208) | +10% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 26 ms (8–62) | 11 ms (9–15) | -58% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 116 ms (114–119) | 119 ms (111–127) | +3% noise |
| wt-3 | `squeal status` (slowest 5%) | 196 ms (144–228) | 177 ms (157–195) | -10% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1168 ms (1160–1177) | 1179 ms (1163–1194) | +1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.5) | 0.4 % core (0.3–0.5) | -14% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s | 0.3 s (0.3–0.4) | +7% noise |
| wt-3 | Daemon memory, peak | 422 MiB (402–443) | 411 MiB (388–423) | -3% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 732 MiB (715–760) | 707 MiB (678–735) | -3% noise |
| wt-3 | Store process memory, peak | 199 MiB (197–200) | 202 MiB (197–208) | +1% noise |
| wt-3 | Store writes that held the lock over 250 ms | 4.3 (4–5) | 4.7 (4–5) | +8% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 300 ms (294–304) | 298 ms (269–345) | -1% noise |
| wt-3 | Logged lock holds, total | 1.2 s (1.1–1.4) | 1.3 s (1.1–1.5) | +6% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.3 s | +12% |
| wt-3 | `squeal impact` memory, peak | 135 MiB (133–136) | 127 MiB (124–131) | -5% |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: wt-3@0.1.733-r1 105 ms ⚠️, wt-3@0.1.733-r2 108 ms ⚠️, wt-3@0.1.733-r3 87 ms ⚠️, wt-3@0.1.735-r1 97 ms ⚠️, wt-3@0.1.735-r2 100 ms ⚠️, wt-3@0.1.735-r3 90 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 6 of 6 cells: wt-3@0.1.733-r1 130 ms ⚠️, wt-3@0.1.733-r2 127 ms ⚠️, wt-3@0.1.733-r3 106 ms ⚠️, wt-3@0.1.735-r1 133 ms ⚠️, wt-3@0.1.735-r2 123 ms ⚠️, wt-3@0.1.735-r3 122 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 6 of 6 cells: wt-3@0.1.733-r1 443 MiB ⚠️, wt-3@0.1.733-r2 420 MiB ⚠️, wt-3@0.1.733-r3 402 MiB ⚠️, wt-3@0.1.735-r1 423 MiB ⚠️, wt-3@0.1.735-r2 421 MiB ⚠️, wt-3@0.1.735-r3 388 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 6 of 6 cells: wt-3@0.1.733-r1 4 ❌, wt-3@0.1.733-r2 5 ❌, wt-3@0.1.733-r3 4 ❌, wt-3@0.1.735-r1 5 ❌, wt-3@0.1.735-r2 5 ❌, wt-3@0.1.735-r3 4 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.733-r1: SHA-256 1969→1882 MiB/s, steal 0.0%
- wt-3@0.1.733-r2: SHA-256 1882→1864 MiB/s, steal 0.0%
- wt-3@0.1.733-r3: SHA-256 1971→1978 MiB/s, steal 0.0%
- wt-3@0.1.735-r1: SHA-256 2030→1979 MiB/s, steal 0.0%
- wt-3@0.1.735-r2: SHA-256 1847→1996 MiB/s, steal 0.0%
- wt-3@0.1.735-r3: SHA-256 1950→1897 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.733-r1 | wt-3@0.1.733-r2 | wt-3@0.1.733-r3 | wt-3@0.1.735-r1 | wt-3@0.1.735-r2 | wt-3@0.1.735-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 55 ms | 55 ms | 52 ms | 59 ms | 54 ms | 53 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 105 ms ⚠️ | 108 ms ⚠️ | 87 ms ⚠️ | 97 ms ⚠️ | 100 ms ⚠️ | 90 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 74 ms | 78 ms | 73 ms | 80 ms | 71 ms | 78 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 130 ms ⚠️ | 127 ms ⚠️ | 106 ms ⚠️ | 133 ms ⚠️ | 123 ms ⚠️ | 122 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 140 ms | 115 ms | 99 ms | 171 ms | 124 ms | 137 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 176 ms | 122 ms | 99 ms | 174 ms | 125 ms | 182 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 145 ms | 184 ms | 131 ms | 208 ms | 165 ms | 136 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 164 ms | 238 ms | 159 ms | 240 ms | 188 ms | 145 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 8 ms | 8 ms | 62 ms | 9 ms | 15 ms | 9 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 8 ms | 8 ms | 62 ms | 9 ms | 15 ms | 9 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 119 ms ✅ | 114 ms ✅ | 115 ms ✅ | 111 ms ✅ | 119 ms ✅ | 127 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 155 ms ✅ | 132 ms ✅ | 237 ms ✅ | 223 ms ✅ | 446 ms ✅ | 135 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 228 ms ✅ | 217 ms ✅ | 144 ms ✅ | 195 ms ✅ | 180 ms ✅ | 157 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 212 ms ✅ | 184 ms ✅ | 152 ms ✅ | 180 ms ✅ | 188 ms ✅ | 147 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 553 ms ✅ | 488 ms ✅ | 462 ms ✅ | 455 ms ✅ | 403 ms ✅ | 419 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 299 ms ✅ | 408 ms ✅ | 303 ms ✅ | 271 ms ✅ | 301 ms ✅ | 297 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 42 s | 40 s | 41 s | 40 s | 43 s | 41 s |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1177 ms ✅ | 1167 ms ✅ | 1160 ms ✅ | 1194 ms ✅ | 1178 ms ✅ | 1163 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1487 ms ✅ | 1507 ms ✅ | 1485 ms ✅ | 1518 ms ✅ | 1535 ms ✅ | 1498 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4559 ms ✅ | 4563 ms ✅ | 3552 ms ✅ | 4101 ms ✅ | 4091 ms ✅ | 4087 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 116 s ✅ | 116 s ✅ | 109 s ✅ | 135 s ✅ | 116 s ✅ | 121 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 443 MiB ⚠️ | 420 MiB ⚠️ | 402 MiB ⚠️ | 423 MiB ⚠️ | 421 MiB ⚠️ | 388 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 720 MiB ✅ | 715 MiB ✅ | 760 MiB ✅ | 678 MiB ✅ | 708 MiB ✅ | 735 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.3 s | 0.3 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 2.5 s | 2.4 s | 2.0 s | 2.4 s | 2.3 s | 2.2 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 200 MiB | 197 MiB | 200 MiB | 197 MiB | 208 MiB | 201 MiB |
| **Store** | | |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 4 ❌ | 5 ❌ | 4 ❌ | 5 ❌ | 5 ❌ | 4 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 39 MiB | 39 MiB | 37 MiB | 39 MiB | 38 MiB | 39 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 53 ms | 60 ms | 58 ms | 49 ms | 67 ms | 57 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 5.0 s | 4.1 s | 3.8 s | 4.1 s | 4.0 s | 3.9 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 133 MiB | 135 MiB | 136 MiB | 124 MiB | 131 MiB | 127 MiB |
| **Store** | | |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 304 ms | 303 ms | 294 ms | 345 ms | 269 ms | 281 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 1.1 s | 1.4 s | 1.1 s | 1.5 s | 1.3 s | 1.1 s |
