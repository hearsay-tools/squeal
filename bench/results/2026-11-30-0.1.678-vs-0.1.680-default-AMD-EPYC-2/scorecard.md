# Squeal performance scorecard

Squeal 0.1.678 vs 0.1.680 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2323 MiB/s · 2026-11-30T18:25:35.976Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 81 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 73 | 100 | 100 | 83 | 50 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.678-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.678-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.678-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.678-r4 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.678-r5 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.680-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.680-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.680-r3 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.680-r4 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.680-r5 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |

## 0.1.678 compared with 0.1.680 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.678 | 5 | ✅ | 82 (82–82) |  |  |  |  |  |  |
| wt-3 | 0.1.680 | 5 | ✅ | 81 (79–82) | -1 noise | -5 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.678 | 0.1.680 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 53 ms (50–60) | 69 ms (55–78) | +30% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 103 ms (89–124) | 135 ms (117–182) | +30% noise |
| wt-3 | Hook after each batch of tool calls (median) | 77 ms (68–88) | 98 ms (87–114) | +27% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 139 ms (117–181) | 188 ms (161–232) | +36% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 123 ms (110–146) | 177 ms (149–246) | +45% |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 164 ms (132–225) | 261 ms (204–332) | +59% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 33 ms (19–49) | 60 ms (23–127) | +80% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 130 ms (93–180) | 134 ms (112–173) | +3% noise |
| wt-3 | `squeal status` (slowest 5%) | 191 ms (152–281) | 247 ms (209–287) | +29% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1186 ms (1165–1224) | 1239 ms (1216–1264) | +4% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.3–0.7) | 0.5 % core (0.3–0.8) | +6% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.3–0.5) | 0.4 s (0.3–0.5) | +16% noise |
| wt-3 | Daemon memory, peak | 412 MiB (367–450) | 376 MiB (328–412) | -9% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 709 MiB (682–745) | 720 MiB (691–749) | +1% noise |
| wt-3 | Store process memory, peak | 200 MiB (187–207) | 200 MiB (179–214) | +0% noise |
| wt-3 | Store writes that held the lock over 250 ms | 5 | 5.6 (4–7) | +12% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 416 ms (298–720) | 330 ms (305–357) | -21% noise |
| wt-3 | Logged lock holds, total | 1.7 s (1.4–2.4) | 1.7 s (1.1–2.3) | -1% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.3 s | +2% noise |
| wt-3 | `squeal impact` memory, peak | 126 MiB (123–131) | 134 MiB (123–145) | +6% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 10 of 10 cells: wt-3@0.1.678-r1 99 ms ⚠️, wt-3@0.1.678-r2 124 ms ⚠️, wt-3@0.1.678-r3 89 ms ⚠️, wt-3@0.1.678-r4 99 ms ⚠️, wt-3@0.1.678-r5 105 ms ⚠️, wt-3@0.1.680-r1 117 ms ⚠️, wt-3@0.1.680-r2 120 ms ⚠️, wt-3@0.1.680-r3 126 ms ⚠️, wt-3@0.1.680-r4 128 ms ⚠️, wt-3@0.1.680-r5 182 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 10 of 10 cells: wt-3@0.1.678-r1 137 ms ⚠️, wt-3@0.1.678-r2 181 ms ⚠️, wt-3@0.1.678-r3 121 ms ⚠️, wt-3@0.1.678-r4 137 ms ⚠️, wt-3@0.1.678-r5 117 ms ⚠️, wt-3@0.1.680-r1 165 ms ⚠️, wt-3@0.1.680-r2 161 ms ⚠️, wt-3@0.1.680-r3 205 ms ❌, wt-3@0.1.680-r4 177 ms ⚠️, wt-3@0.1.680-r5 232 ms ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 10 of 10 cells: wt-3@0.1.678-r1 450 MiB ⚠️, wt-3@0.1.678-r2 390 MiB ⚠️, wt-3@0.1.678-r3 422 MiB ⚠️, wt-3@0.1.678-r4 430 MiB ⚠️, wt-3@0.1.678-r5 367 MiB ⚠️, wt-3@0.1.680-r1 399 MiB ⚠️, wt-3@0.1.680-r2 412 MiB ⚠️, wt-3@0.1.680-r3 369 MiB ⚠️, wt-3@0.1.680-r4 328 MiB ⚠️, wt-3@0.1.680-r5 373 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 10 of 10 cells: wt-3@0.1.678-r1 5 ❌, wt-3@0.1.678-r2 5 ❌, wt-3@0.1.678-r3 5 ❌, wt-3@0.1.678-r4 5 ❌, wt-3@0.1.678-r5 5 ❌, wt-3@0.1.680-r1 6 ❌, wt-3@0.1.680-r2 5 ❌, wt-3@0.1.680-r3 4 ❌, wt-3@0.1.680-r4 6 ❌, wt-3@0.1.680-r5 7 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.678-r1: SHA-256 2351→2297 MiB/s, steal 1.0%
- wt-3@0.1.678-r2: SHA-256 2250→2299 MiB/s, steal 2.0%
- wt-3@0.1.678-r3: SHA-256 2307→2221 MiB/s, steal 0.2%
- wt-3@0.1.678-r4: SHA-256 2283→2295 MiB/s, steal 0.1%
- wt-3@0.1.678-r5: SHA-256 2316→2262 MiB/s, steal 0.4%
- wt-3@0.1.680-r1: SHA-256 2342→2215 MiB/s, steal 0.1%
- wt-3@0.1.680-r2: SHA-256 2241→2300 MiB/s, steal 0.3%
- wt-3@0.1.680-r3: SHA-256 2201→2281 MiB/s, steal 0.8%
- wt-3@0.1.680-r4: SHA-256 2275→2247 MiB/s, steal 1.4%
- wt-3@0.1.680-r5: SHA-256 2274→2286 MiB/s, steal 3.3%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.678-r1 | wt-3@0.1.678-r2 | wt-3@0.1.678-r3 | wt-3@0.1.678-r4 | wt-3@0.1.678-r5 | wt-3@0.1.680-r1 | wt-3@0.1.680-r2 | wt-3@0.1.680-r3 | wt-3@0.1.680-r4 | wt-3@0.1.680-r5 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 51 ms | 60 ms | 50 ms | 52 ms | 51 ms | 55 ms | 63 ms | 73 ms | 73 ms | 78 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 99 ms ⚠️ | 124 ms ⚠️ | 89 ms ⚠️ | 99 ms ⚠️ | 105 ms ⚠️ | 117 ms ⚠️ | 120 ms ⚠️ | 126 ms ⚠️ | 128 ms ⚠️ | 182 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 77 ms | 88 ms | 68 ms | 79 ms | 73 ms | 87 ms | 88 ms | 100 ms | 103 ms | 114 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 137 ms ⚠️ | 181 ms ⚠️ | 121 ms ⚠️ | 137 ms ⚠️ | 117 ms ⚠️ | 165 ms ⚠️ | 161 ms ⚠️ | 205 ms ❌ | 177 ms ⚠️ | 232 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 114 ms | 146 ms | 110 ms | 112 ms | 131 ms | 154 ms | 157 ms | 181 ms | 149 ms | 246 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 121 ms | 154 ms | 116 ms | 112 ms | 136 ms | 161 ms | 170 ms | 181 ms | 158 ms | 266 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 163 ms | 225 ms | 132 ms | 154 ms | 144 ms | 204 ms | 205 ms | 332 ms | 257 ms | 305 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 166 ms | 343 ms | 146 ms | 165 ms | 168 ms | 246 ms | 252 ms | 469 ms | 307 ms | 342 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 26 ms | 42 ms | 49 ms | 16 ms | 19 ms | 23 ms | 49 ms | 127 ms | 72 ms | 28 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 26 ms | 42 ms | 49 ms | 30 ms | 19 ms | 23 ms | 49 ms | 127 ms | 72 ms | 28 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 93 ms ✅ | 135 ms ✅ | 96 ms ✅ | 148 ms ✅ | 180 ms ✅ | 112 ms ✅ | 114 ms ✅ | 129 ms ✅ | 144 ms ✅ | 173 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 172 ms ✅ | 192 ms ✅ | 244 ms ✅ | 148 ms ✅ | 249 ms ✅ | 168 ms ✅ | 136 ms ✅ | 145 ms ✅ | 165 ms ✅ | 169 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 152 ms ✅ | 281 ms ✅ | 153 ms ✅ | 174 ms ✅ | 196 ms ✅ | 209 ms ✅ | 221 ms ✅ | 287 ms ✅ | 237 ms ✅ | 282 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 153 ms ✅ | 224 ms ✅ | 167 ms ✅ | 151 ms ✅ | 190 ms ✅ | 218 ms ✅ | 240 ms ✅ | 254 ms ✅ | 244 ms ✅ | 258 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 371 ms ✅ | 419 ms ✅ | 475 ms ✅ | 462 ms ✅ | 380 ms ✅ | 470 ms ✅ | 401 ms ✅ | 487 ms ✅ | 500 ms ✅ | 373 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 317 ms ✅ | 393 ms ✅ | 283 ms ✅ | 286 ms ✅ | 297 ms ✅ | 285 ms ✅ | 269 ms ✅ | 312 ms ✅ | 405 ms ✅ | 408 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 42 s | 61 s | 43 s | 45 s | 43 s | 44 s | 43 s | 47 s | 57 s | 48 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1182 ms ✅ | 1224 ms ✅ | 1165 ms ✅ | 1193 ms ✅ | 1166 ms ✅ | 1223 ms ✅ | 1216 ms ✅ | 1237 ms ✅ | 1255 ms ✅ | 1264 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1494 ms ✅ | 1543 ms ✅ | 1471 ms ✅ | 1524 ms ✅ | 1505 ms ✅ | 1536 ms ✅ | 1527 ms ✅ | 1644 ms ✅ | 1598 ms ✅ | 1660 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4540 ms ✅ | 5179 ms ✅ | 4077 ms ✅ | 4069 ms ✅ | 4534 ms ✅ | 4635 ms ✅ | 4601 ms ✅ | 5242 ms ✅ | 5190 ms ✅ | 5699 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 147 s ✅ | 129 s ✅ | 130 s ✅ | 108 s ✅ | 132 s ✅ | 121 s ✅ | 124 s ✅ | 124 s ✅ | 133 s ✅ | 144 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.7 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.3 % core ✅ | 0.8 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 450 MiB ⚠️ | 390 MiB ⚠️ | 422 MiB ⚠️ | 430 MiB ⚠️ | 367 MiB ⚠️ | 399 MiB ⚠️ | 412 MiB ⚠️ | 369 MiB ⚠️ | 328 MiB ⚠️ | 373 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 682 MiB ✅ | 745 MiB ✅ | 693 MiB ✅ | 733 MiB ✅ | 694 MiB ✅ | 703 MiB ✅ | 741 MiB ✅ | 716 MiB ✅ | 691 MiB ✅ | 749 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.4 s | 0.5 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.4 s | 0.4 s | 0.5 s | 0.5 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 2.7 s | 2.5 s | 2.2 s | 2.2 s | 2.2 s | 2.6 s | 2.5 s | 2.9 s | 2.5 s | 3.3 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 207 MiB | 187 MiB | 193 MiB | 205 MiB | 207 MiB | 198 MiB | 211 MiB | 214 MiB | 197 MiB | 179 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 5 ❌ | 5 ❌ | 5 ❌ | 5 ❌ | 5 ❌ | 6 ❌ | 5 ❌ | 4 ❌ | 6 ❌ | 7 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 39 MiB | 40 MiB | 39 MiB | 39 MiB | 37 MiB | 39 MiB | 40 MiB | 39 MiB | 39 MiB | 38 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 174 ms | 65 ms | 46 ms | 97 ms | 39 ms | 108 ms | 20 ms | 57 ms | 79 ms | 134 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 7.2 s | 5.8 s | 4.5 s | 6.3 s | 5.0 s | 4.5 s | 4.8 s | 6.6 s | 5.7 s | 7.8 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 123 MiB | 131 MiB | 126 MiB | 126 MiB | 126 MiB | 145 MiB | 132 MiB | 123 MiB | 143 MiB | 127 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 720 ms | 298 ms | 328 ms | 312 ms | 422 ms | 341 ms | 322 ms | 323 ms | 305 ms | 357 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 2.4 s | 1.4 s | 1.5 s | 1.4 s | 1.6 s | 1.7 s | 1.5 s | 1.1 s | 1.6 s | 2.3 s |
