# Squeal performance scorecard

Squeal 0.1.717 vs 0.1.718 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1838 MiB/s · 2026-12-01T14:17:35.070Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 79 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 69 | 94 | 100 | 83 | 50 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.717-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.717-r2 | 500 | 3 | 0% | 0 | ✅ | 74 | 63 | 75 | 100 | 83 | 50 |
| wt-3@0.1.717-r3 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 88 | 100 | 83 | 50 |
| wt-3@0.1.717-r4 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.717-r5 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 88 | 100 | 83 | 50 |
| wt-3@0.1.718-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.718-r2 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.718-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.718-r4 | 500 | 3 | 0% | 0 | ✅ | 79 | 75 | 88 | 100 | 83 | 50 |
| wt-3@0.1.718-r5 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |

## 0.1.717 compared with 0.1.718 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.717 | 5 | ✅ | 78 (74–82) |  |  |  |  |  |  |
| wt-3 | 0.1.718 | 5 | ✅ | 81 (79–82) | +3 noise | +7 | +7 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.717 | 0.1.718 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 80 ms (70–92) | 75 ms (68–84) | -6% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 140 ms (123–173) | 143 ms (110–156) | +2% noise |
| wt-3 | Hook after each batch of tool calls (median) | 114 ms (99–132) | 105 ms (91–119) | -8% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 219 ms (184–244) | 201 ms (164–264) | -8% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 184 ms (154–207) | 183 ms (136–217) | -0% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 260 ms (205–337) | 260 ms (223–339) | +0% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 69 ms (11–274) | 94 ms (10–380) | +35% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0.2 (0–1) | 0.2 (0–1) | +0% noise |
| wt-3 | Hook at session start (slowest) | 166 ms (143–190) | 168 ms (138–202) | +2% noise |
| wt-3 | `squeal status` (slowest 5%) | 292 ms (216–330) | 266 ms (240–294) | -9% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1296 ms (1250–1362) | 1251 ms (1227–1275) | -3% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.5–1.0) | 0.7 % core (0.5–1.0) | +1% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.5 s (0.4–0.6) | 0.4 s (0.4–0.5) | -19% noise |
| wt-3 | Daemon memory, peak | 388 MiB (370–425) | 403 MiB (348–461) | +4% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 716 MiB (670–747) | 721 MiB (711–744) | +1% noise |
| wt-3 | Store process memory, peak | 197 MiB (177–206) | 204 MiB (191–219) | +4% noise |
| wt-3 | Store writes that held the lock over 250 ms | 7.6 (5–9) | 7.4 (6–9) | -3% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 470 ms (376–617) | 429 ms (350–456) | -9% noise |
| wt-3 | Logged lock holds, total | 2.8 s (1.7–3.3) | 2.6 s (2.2–2.9) | -6% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.5) | 0.4 s (0.3–0.4) | -7% noise |
| wt-3 | `squeal impact` memory, peak | 136 MiB (133–143) | 135 MiB (130–142) | -1% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 10 of 10 cells: wt-3@0.1.717-r1 123 ms ⚠️, wt-3@0.1.717-r2 133 ms ⚠️, wt-3@0.1.717-r3 148 ms ⚠️, wt-3@0.1.717-r4 124 ms ⚠️, wt-3@0.1.717-r5 173 ms ⚠️, wt-3@0.1.718-r1 154 ms ⚠️, wt-3@0.1.718-r2 143 ms ⚠️, wt-3@0.1.718-r3 156 ms ⚠️, wt-3@0.1.718-r4 153 ms ⚠️, wt-3@0.1.718-r5 110 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 10 of 10 cells: wt-3@0.1.717-r1 184 ms ⚠️, wt-3@0.1.717-r2 211 ms ❌, wt-3@0.1.717-r3 223 ms ❌, wt-3@0.1.717-r4 231 ms ❌, wt-3@0.1.717-r5 244 ms ❌, wt-3@0.1.718-r1 192 ms ⚠️, wt-3@0.1.718-r2 264 ms ❌, wt-3@0.1.718-r3 164 ms ⚠️, wt-3@0.1.718-r4 198 ms ⚠️, wt-3@0.1.718-r5 185 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 2 of 10 cells: wt-3@0.1.717-r2 330 ms ⚠️, wt-3@0.1.717-r3 321 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 3 of 10 cells: wt-3@0.1.717-r2 317 ms ⚠️, wt-3@0.1.717-r5 317 ms ⚠️, wt-3@0.1.718-r4 389 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 10 of 10 cells: wt-3@0.1.717-r1 425 MiB ⚠️, wt-3@0.1.717-r2 375 MiB ⚠️, wt-3@0.1.717-r3 370 MiB ⚠️, wt-3@0.1.717-r4 384 MiB ⚠️, wt-3@0.1.717-r5 384 MiB ⚠️, wt-3@0.1.718-r1 430 MiB ⚠️, wt-3@0.1.718-r2 461 MiB ⚠️, wt-3@0.1.718-r3 364 MiB ⚠️, wt-3@0.1.718-r4 348 MiB ⚠️, wt-3@0.1.718-r5 413 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 10 of 10 cells: wt-3@0.1.717-r1 5 ❌, wt-3@0.1.717-r2 9 ❌, wt-3@0.1.717-r3 8 ❌, wt-3@0.1.717-r4 7 ❌, wt-3@0.1.717-r5 9 ❌, wt-3@0.1.718-r1 7 ❌, wt-3@0.1.718-r2 9 ❌, wt-3@0.1.718-r3 7 ❌, wt-3@0.1.718-r4 8 ❌, wt-3@0.1.718-r5 6 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.717-r1: SHA-256 1829→1813 MiB/s, steal 0.2%
- wt-3@0.1.717-r2: SHA-256 1834→1840 MiB/s, steal 0.3%
- wt-3@0.1.717-r3: SHA-256 1838→1699 MiB/s, steal 0.8%
- wt-3@0.1.717-r4: SHA-256 1781→1683 MiB/s, steal 1.7%
- wt-3@0.1.717-r5: SHA-256 1658→1766 MiB/s, steal 1.0%
- wt-3@0.1.718-r1: SHA-256 1778→1798 MiB/s, steal 0.6%
- wt-3@0.1.718-r2: SHA-256 1760→1851 MiB/s, steal 0.4%
- wt-3@0.1.718-r3: SHA-256 1685→1823 MiB/s, steal 1.5%
- wt-3@0.1.718-r4: SHA-256 1818→1802 MiB/s, steal 0.9%
- wt-3@0.1.718-r5: SHA-256 1756→1801 MiB/s, steal 0.1%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.717-r1 | wt-3@0.1.717-r2 | wt-3@0.1.717-r3 | wt-3@0.1.717-r4 | wt-3@0.1.717-r5 | wt-3@0.1.718-r1 | wt-3@0.1.718-r2 | wt-3@0.1.718-r3 | wt-3@0.1.718-r4 | wt-3@0.1.718-r5 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 70 ms | 80 ms | 81 ms | 76 ms | 92 ms | 73 ms | 82 ms | 69 ms | 84 ms | 68 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 123 ms ⚠️ | 133 ms ⚠️ | 148 ms ⚠️ | 124 ms ⚠️ | 173 ms ⚠️ | 154 ms ⚠️ | 143 ms ⚠️ | 156 ms ⚠️ | 153 ms ⚠️ | 110 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 99 ms | 113 ms | 120 ms | 104 ms | 132 ms | 103 ms | 119 ms | 91 ms | 118 ms | 92 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 184 ms ⚠️ | 211 ms ❌ | 223 ms ❌ | 231 ms ❌ | 244 ms ❌ | 192 ms ⚠️ | 264 ms ❌ | 164 ms ⚠️ | 198 ms ⚠️ | 185 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 154 ms | 193 ms | 181 ms | 207 ms | 184 ms | 164 ms | 204 ms | 217 ms | 193 ms | 136 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 162 ms | 216 ms | 185 ms | 281 ms | 187 ms | 164 ms | 257 ms | 241 ms | 220 ms | 141 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 205 ms | 224 ms | 250 ms | 337 ms | 282 ms | 223 ms | 283 ms | 227 ms | 339 ms | 225 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 206 ms | 231 ms | 291 ms | 494 ms | 297 ms | 241 ms | 284 ms | 236 ms | 636 ms | 265 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 13 ms | 33 ms | 11 ms | 274 ms | 16 ms | 12 ms | 35 ms | 10 ms | 380 ms | 33 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 13 ms | 33 ms | 11 ms | 274 ms | 16 ms | 12 ms | 35 ms | 10 ms | 380 ms | 33 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 159 ms ✅ | 143 ms ✅ | 173 ms ✅ | 163 ms ✅ | 190 ms ✅ | 138 ms ✅ | 170 ms ✅ | 176 ms ✅ | 202 ms ✅ | 156 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 164 ms ✅ | 168 ms ✅ | 169 ms ✅ | 181 ms ✅ | 202 ms ✅ | 218 ms ✅ | 126 ms ✅ | 136 ms ✅ | 179 ms ✅ | 210 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 216 ms ✅ | 330 ms ⚠️ | 321 ms ⚠️ | 293 ms ✅ | 299 ms ✅ | 240 ms ✅ | 294 ms ✅ | 266 ms ✅ | 283 ms ✅ | 248 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 256 ms ✅ | 317 ms ⚠️ | 268 ms ✅ | 247 ms ✅ | 317 ms ⚠️ | 242 ms ✅ | 281 ms ✅ | 224 ms ✅ | 389 ms ⚠️ | 226 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 485 ms ✅ | 492 ms ✅ | 497 ms ✅ | 551 ms ✅ | 662 ms ✅ | 582 ms ✅ | 623 ms ✅ | 801 ms ✅ | 508 ms ✅ | 522 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 475 ms ✅ | 336 ms ✅ | 430 ms ✅ | 513 ms ✅ | 385 ms ✅ | 308 ms ✅ | 356 ms ✅ | 492 ms ✅ | 410 ms ✅ | 435 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 52 s | 48 s | 57 s | 62 s | 58 s | 51 s | 49 s | 67 s | 57 s | 49 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1250 ms ✅ | 1295 ms ✅ | 1319 ms ✅ | 1253 ms ✅ | 1362 ms ✅ | 1234 ms ✅ | 1264 ms ✅ | 1227 ms ✅ | 1275 ms ✅ | 1254 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1611 ms ✅ | 1686 ms ✅ | 1684 ms ✅ | 1629 ms ✅ | 1755 ms ✅ | 1661 ms ✅ | 1645 ms ✅ | 1602 ms ✅ | 1704 ms ✅ | 1581 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4678 ms ✅ | 5735 ms ✅ | 5737 ms ✅ | 5258 ms ✅ | 6361 ms ✅ | 5680 ms ✅ | 5711 ms ✅ | 4733 ms ✅ | 5791 ms ✅ | 5209 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 143 s ✅ | 150 s ✅ | 165 s ✅ | 171 s ✅ | 180 s ✅ | 162 s ✅ | 141 s ✅ | 149 s ✅ | 153 s ✅ | 142 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.6 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 1.0 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.7 % core ✅ | 1.0 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 425 MiB ⚠️ | 375 MiB ⚠️ | 370 MiB ⚠️ | 384 MiB ⚠️ | 384 MiB ⚠️ | 430 MiB ⚠️ | 461 MiB ⚠️ | 364 MiB ⚠️ | 348 MiB ⚠️ | 413 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 706 MiB ✅ | 712 MiB ✅ | 743 MiB ✅ | 747 MiB ✅ | 670 MiB ✅ | 719 MiB ✅ | 744 MiB ✅ | 717 MiB ✅ | 716 MiB ✅ | 711 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.4 s | 0.6 s | 0.5 s | 0.5 s | 0.6 s | 0.4 s | 0.4 s | 0.4 s | 0.5 s | 0.4 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 2.7 s | 3.0 s | 3.1 s | 3.1 s | 3.5 s | 2.8 s | 2.8 s | 2.7 s | 3.3 s | 2.7 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 199 MiB | 206 MiB | 197 MiB | 177 MiB | 206 MiB | 191 MiB | 203 MiB | 204 MiB | 204 MiB | 219 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 5 ❌ | 9 ❌ | 8 ❌ | 7 ❌ | 9 ❌ | 7 ❌ | 9 ❌ | 7 ❌ | 8 ❌ | 6 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 39 MiB | 39 MiB | 38 MiB | 39 MiB | 39 MiB | 39 MiB | 39 MiB | 39 MiB | 36 MiB | 38 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 43 ms | 50 ms | 72 ms | 64 ms | 47 ms | 125 ms | 124 ms | 126 ms | 46 ms | 46 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 5.0 s | 5.6 s | 5.7 s | 5.5 s | 6.2 s | 5.3 s | 5.5 s | 5.5 s | 5.8 s | 5.7 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.4 s | 0.3 s | 0.4 s | 0.5 s | 0.4 s | 0.4 s | 0.3 s | 0.4 s | 0.4 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 135 MiB | 143 MiB | 138 MiB | 134 MiB | 133 MiB | 134 MiB | 142 MiB | 133 MiB | 130 MiB | 138 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 423 ms | 452 ms | 376 ms | 617 ms | 483 ms | 450 ms | 350 ms | 433 ms | 455 ms | 456 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 1.7 s | 3.2 s | 2.8 s | 2.9 s | 3.3 s | 2.6 s | 2.8 s | 2.5 s | 2.9 s | 2.2 s |
