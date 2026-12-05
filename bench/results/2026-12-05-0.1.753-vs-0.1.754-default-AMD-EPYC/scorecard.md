# Squeal performance scorecard

Squeal 0.1.753 vs 0.1.754 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1377 MiB/s · 2026-12-05T07:36:41.726Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 77 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 66 | 80 | 88 | 83 | 71 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ff@0.1.753-r1 | 500 | 1 | 0% | 0 | ✅ | 79 | 63 | 100 | 75 | 83 | 75 |
| ff@0.1.753-r2 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 88 | 75 | 83 | 75 |
| ff@0.1.753-r3 | 500 | 1 | 0% | 0 | ✅ | 79 | 75 | 88 | 75 | 83 | 75 |
| ff@0.1.754-r1 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 88 | 75 | 83 | 75 |
| ff@0.1.754-r2 | 500 | 1 | 0% | 0 | ✅ | 79 | 75 | 88 | 75 | 83 | 75 |
| ff@0.1.754-r3 | 500 | 1 | 0% | 0 | ✅ | 79 | 75 | 88 | 75 | 83 | 75 |
| ff-ci@0.1.753-r1 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 63 | 100 | 83 | 75 |
| ff-ci@0.1.753-r2 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ff-ci@0.1.753-r3 | 500 | 1 | 0% | 0 | ✅ | 72 | 63 | 63 | 100 | 83 | 50 |
| ff-ci@0.1.754-r1 | 500 | 1 | 0% | 0 | ✅ | 74 | 63 | 75 | 100 | 83 | 50 |
| ff-ci@0.1.754-r2 | 500 | 1 | 0% | 0 | ✅ | 79 | 63 | 75 | 100 | 83 | 75 |
| ff-ci@0.1.754-r3 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 63 | 100 | 83 | 75 |

## 0.1.753 compared with 0.1.754 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ff | 0.1.753 | 3 | ✅ | 78 (77–79) |  |  |  |  |  |  |
| ff | 0.1.754 | 3 | ✅ | 78 (77–79) | +0 noise | +4 | -4 | +0 | +0 | +0 |
| ff-ci | 0.1.753 | 3 | ✅ | 77 (72–82) |  |  |  |  |  |  |
| ff-ci | 0.1.754 | 3 | ✅ | 77 (74–79) | +0 noise | +0 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.753 | 0.1.754 | Δ% |
|---|---|---:|---:|---:|
| ff | Hook before each tool call (median) | 81 ms (78–85) | 86 ms (74–92) | +6% noise |
| ff | Hook before each tool call (slowest 5%) | 115 ms (108–121) | 121 ms (118–123) | +6% noise |
| ff | Hook after each batch of tool calls (median) | 132 ms (123–137) | 145 ms (138–149) | +10% |
| ff | Hook after each batch of tool calls (slowest 5%) | 204 ms (194–212) | 198 ms (195–200) | -3% noise |
| ff | Hook before each tool call (slowest 1%) | 135 ms (122–153) | 125 ms (125–126) | -7% noise |
| ff | Hook after each batch of tool calls (slowest 1%) | 412 ms (399–420) | 416 ms (385–435) | +1% noise |
| ff | Hook write wait for the daemon main thread (longest) | 37 ms (6–95) | 31 ms (10–61) | -16% noise |
| ff | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff | Hook at session start (slowest) | 178 ms (163–202) | 219 ms (191–240) | +23% noise |
| ff | `squeal status` (slowest 5%) | 232 ms (222–241) | 264 ms (246–283) | +14% |
| ff | Fast-forward: test files queued 3 s after it | 350 | 350 | +0% noise |
| ff | Fast-forward: hook outputs after it that report its files as not run yet | 8 | 8 | +0% noise |
| ff | Fast-forward: the agent's own edits after it until their verdict (median) | 1709 ms (1684–1740) | 1709 ms (1690–1730) | +0% noise |
| ff | Edit that breaks a test until the agent is told (median) | 1287 ms (1278–1295) | 1299 ms (1284–1316) | +1% noise |
| ff | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.6–0.8) | 0.4 % core (0.4–0.5) | -35% |
| ff | CPU per edit: daemons with their test runs, plus the store process | 1.1 s | 1.1 s (1.1–1.2) | +4% |
| ff | Daemon memory, peak | 420 MiB (401–445) | 408 MiB (377–451) | -3% noise |
| ff | Daemon with its test runs, memory per worktree, peak | 975 MiB (975–976) | 1011 MiB (959–1067) | +4% noise |
| ff | Store process memory, peak | 150 MiB (147–153) | 152 MiB (151–153) | +1% noise |
| ff | Store writes that held the lock over 250 ms | 2 | 2 | +0% noise |
| ff | Longest logged lock hold (only holds over 250 ms are logged) | 321 ms (316–328) | 341 ms (334–348) | +6% |
| ff | Logged lock holds, total | 0.6 s | 0.6 s (0.6–0.7) | +4% noise |
| ff | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.4–0.5) | 0.4 s | -4% noise |
| ff | `squeal impact` memory, peak | 144 MiB (140–148) | 142 MiB (132–147) | -1% noise |
| ff-ci | Hook before each tool call (median) | 99 ms (89–108) | 101 ms (99–103) | +2% noise |
| ff-ci | Hook before each tool call (slowest 5%) | 142 ms (130–166) | 143 ms (136–152) | +0% noise |
| ff-ci | Hook after each batch of tool calls (median) | 145 ms (137–153) | 151 ms (143–160) | +4% noise |
| ff-ci | Hook after each batch of tool calls (slowest 5%) | 265 ms (252–279) | 243 ms (228–254) | -8% noise |
| ff-ci | Hook before each tool call (slowest 1%) | 175 ms (131–202) | 184 ms (157–224) | +5% noise |
| ff-ci | Hook after each batch of tool calls (slowest 1%) | 543 ms (501–584) | 527 ms (494–561) | -3% noise |
| ff-ci | Hook write wait for the daemon main thread (longest) | 32 ms (20–41) | 27 ms (10–35) | -16% noise |
| ff-ci | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff-ci | Hook at session start (slowest) | 236 ms (198–256) | 225 ms (194–274) | -5% noise |
| ff-ci | `squeal status` (slowest 5%) | 336 ms (275–375) | 323 ms (316–334) | -4% noise |
| ff-ci | Fast-forward: test files queued 3 s after it | 0 | 0 |  |
| ff-ci | Fast-forward: until no test file waits (polled before each later step) | 9.8 s (9.6–9.9) | 9.7 s (9.7–9.8) | -0% noise |
| ff-ci | Fast-forward: hook outputs after it that report its files as not run yet | 0 | 0 |  |
| ff-ci | Fast-forward: the agent's own edits after it until their verdict (median) | 1780 ms (1733–1849) | 1796 ms (1783–1821) | +1% noise |
| ff-ci | Edit that breaks a test until the agent is told (median) | 1340 ms (1311–1366) | 1358 ms (1334–1382) | +1% noise |
| ff-ci | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff-ci | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core | 0.3 % core (0.2–0.4) | +78% |
| ff-ci | CPU per edit: daemons with their test runs, plus the store process | 1.2 s (1.1–1.3) | 1.2 s (1.2–1.3) | +1% noise |
| ff-ci | Daemon memory, peak | 382 MiB (356–412) | 402 MiB (365–436) | +5% noise |
| ff-ci | Daemon with its test runs, memory per worktree, peak | 937 MiB (917–953) | 1000 MiB (930–1079) | +7% noise |
| ff-ci | Store process memory, peak | 144 MiB (141–150) | 146 MiB (141–149) | +1% noise |
| ff-ci | Store writes that held the lock over 250 ms | 3 (2–4) | 3 (2–4) | +0% noise |
| ff-ci | Longest logged lock hold (only holds over 250 ms are logged) | 447 ms (385–485) | 425 ms (395–484) | -5% noise |
| ff-ci | Logged lock holds, total | 1.1 s (0.7–1.6) | 1.0 s (0.8–1.3) | -10% noise |
| ff-ci | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.5–0.6) | 0.5 s (0.5–0.6) | +1% noise |
| ff-ci | `squeal impact` memory, peak | 139 MiB (130–145) | 139 MiB (130–146) | -0% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 12 of 12 cells: ff@0.1.753-r1 108 ms ⚠️, ff@0.1.753-r2 121 ms ⚠️, ff@0.1.753-r3 115 ms ⚠️, ff@0.1.754-r1 122 ms ⚠️, ff@0.1.754-r2 123 ms ⚠️, ff@0.1.754-r3 118 ms ⚠️, ff-ci@0.1.753-r1 166 ms ⚠️, ff-ci@0.1.753-r2 130 ms ⚠️, ff-ci@0.1.753-r3 130 ms ⚠️, ff-ci@0.1.754-r1 136 ms ⚠️, ff-ci@0.1.754-r2 140 ms ⚠️, ff-ci@0.1.754-r3 152 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 12 of 12 cells: ff@0.1.753-r1 212 ms ❌, ff@0.1.753-r2 207 ms ❌, ff@0.1.753-r3 194 ms ⚠️, ff@0.1.754-r1 200 ms ❌, ff@0.1.754-r2 195 ms ⚠️, ff@0.1.754-r3 197 ms ⚠️, ff-ci@0.1.753-r1 263 ms ❌, ff-ci@0.1.753-r2 252 ms ❌, ff-ci@0.1.753-r3 279 ms ❌, ff-ci@0.1.754-r1 228 ms ❌, ff-ci@0.1.754-r2 246 ms ❌, ff-ci@0.1.754-r3 254 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 5 of 12 cells: ff-ci@0.1.753-r1 358 ms ⚠️, ff-ci@0.1.753-r3 375 ms ⚠️, ff-ci@0.1.754-r1 318 ms ⚠️, ff-ci@0.1.754-r2 316 ms ⚠️, ff-ci@0.1.754-r3 334 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 3 of 12 cells: ff-ci@0.1.753-r1 329 ms ⚠️, ff-ci@0.1.753-r3 312 ms ⚠️, ff-ci@0.1.754-r3 329 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 11 of 12 cells: ff@0.1.753-r2 1.32 x ⚠️, ff@0.1.753-r3 1.36 x ⚠️, ff@0.1.754-r1 1.34 x ⚠️, ff@0.1.754-r2 1.35 x ⚠️, ff@0.1.754-r3 1.37 x ⚠️, ff-ci@0.1.753-r1 1.34 x ⚠️, ff-ci@0.1.753-r2 1.31 x ⚠️, ff-ci@0.1.753-r3 1.45 x ⚠️, ff-ci@0.1.754-r1 1.33 x ⚠️, ff-ci@0.1.754-r2 1.35 x ⚠️, ff-ci@0.1.754-r3 1.44 x ⚠️
- **Verdicts · Fast-forward: until no test file waits (polled before each later step)** (healthy ≤ 120 s): 6 of 12 cells: ff@0.1.753-r1 late ❌, ff@0.1.753-r2 late ❌, ff@0.1.753-r3 late ❌, ff@0.1.754-r1 late ❌, ff@0.1.754-r2 late ❌, ff@0.1.754-r3 late ❌
- **Verdicts · Fast-forward: hook outputs after it that report its files as not run yet** (healthy ≤ 0): 6 of 12 cells: ff@0.1.753-r1 8 ❌, ff@0.1.753-r2 8 ❌, ff@0.1.753-r3 8 ❌, ff@0.1.754-r1 8 ❌, ff@0.1.754-r2 8 ❌, ff@0.1.754-r3 8 ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 12 cells: ff@0.1.753-r1 413 MiB ⚠️, ff@0.1.753-r2 401 MiB ⚠️, ff@0.1.753-r3 445 MiB ⚠️, ff@0.1.754-r1 377 MiB ⚠️, ff@0.1.754-r2 451 MiB ⚠️, ff@0.1.754-r3 398 MiB ⚠️, ff-ci@0.1.753-r1 377 MiB ⚠️, ff-ci@0.1.753-r2 356 MiB ⚠️, ff-ci@0.1.753-r3 412 MiB ⚠️, ff-ci@0.1.754-r1 405 MiB ⚠️, ff-ci@0.1.754-r2 436 MiB ⚠️, ff-ci@0.1.754-r3 365 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 12 of 12 cells: ff@0.1.753-r1 2 ⚠️, ff@0.1.753-r2 2 ⚠️, ff@0.1.753-r3 2 ⚠️, ff@0.1.754-r1 2 ⚠️, ff@0.1.754-r2 2 ⚠️, ff@0.1.754-r3 2 ⚠️, ff-ci@0.1.753-r1 3 ⚠️, ff-ci@0.1.753-r2 2 ⚠️, ff-ci@0.1.753-r3 4 ❌, ff-ci@0.1.754-r1 4 ❌, ff-ci@0.1.754-r2 2 ⚠️, ff-ci@0.1.754-r3 3 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ff@0.1.753-r1: SHA-256 1368→1376 MiB/s, steal 0.0%
- ff@0.1.753-r2: SHA-256 1380→1367 MiB/s, steal 0.0%
- ff@0.1.753-r3: SHA-256 1379→1374 MiB/s, steal 0.0%
- ff@0.1.754-r1: SHA-256 1377→1375 MiB/s, steal 0.0%
- ff@0.1.754-r2: SHA-256 1381→1375 MiB/s, steal 0.0%
- ff@0.1.754-r3: SHA-256 1378→1380 MiB/s, steal 0.0%
- ff-ci@0.1.753-r1: SHA-256 1336→1338 MiB/s, steal 0.0%
- ff-ci@0.1.753-r2: SHA-256 1337→1360 MiB/s, steal 0.0%
- ff-ci@0.1.753-r3: SHA-256 1306→1216 MiB/s, steal 0.1%
- ff-ci@0.1.754-r1: SHA-256 1386→1343 MiB/s, steal 0.0%
- ff-ci@0.1.754-r2: SHA-256 1371→1308 MiB/s, steal 0.1%
- ff-ci@0.1.754-r3: SHA-256 1324→1344 MiB/s, steal 0.1%

## Every metric

| Metric | Healthy | Warn | ff@0.1.753-r1 | ff@0.1.753-r2 | ff@0.1.753-r3 | ff@0.1.754-r1 | ff@0.1.754-r2 | ff@0.1.754-r3 | ff-ci@0.1.753-r1 | ff-ci@0.1.753-r2 | ff-ci@0.1.753-r3 | ff-ci@0.1.754-r1 | ff-ci@0.1.754-r2 | ff-ci@0.1.754-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 85 ms | 78 ms | 80 ms | 92 ms | 91 ms | 74 ms | 100 ms | 89 ms | 108 ms | 99 ms | 101 ms | 103 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 108 ms ⚠️ | 121 ms ⚠️ | 115 ms ⚠️ | 122 ms ⚠️ | 123 ms ⚠️ | 118 ms ⚠️ | 166 ms ⚠️ | 130 ms ⚠️ | 130 ms ⚠️ | 136 ms ⚠️ | 140 ms ⚠️ | 152 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 123 ms | 136 ms | 137 ms | 148 ms | 138 ms | 149 ms | 153 ms | 137 ms | 146 ms | 143 ms | 160 ms | 149 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 212 ms ❌ | 207 ms ❌ | 194 ms ⚠️ | 200 ms ❌ | 195 ms ⚠️ | 197 ms ⚠️ | 263 ms ❌ | 252 ms ❌ | 279 ms ❌ | 228 ms ❌ | 246 ms ❌ | 254 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 122 ms | 129 ms | 153 ms | 126 ms | 125 ms | 125 ms | 202 ms | 192 ms | 131 ms | 157 ms | 224 ms | 170 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 126 ms | 131 ms | 163 ms | 127 ms | 125 ms | 127 ms | 211 ms | 207 ms | 131 ms | 163 ms | 245 ms | 174 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 417 ms | 420 ms | 399 ms | 429 ms | 435 ms | 385 ms | 584 ms | 501 ms | 544 ms | 561 ms | 494 ms | 527 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 493 ms | 493 ms | 472 ms | 512 ms | 520 ms | 455 ms | 699 ms | 591 ms | 643 ms | 682 ms | 587 ms | 627 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 95 ms | 9 ms | 6 ms | 10 ms | 21 ms | 61 ms | 41 ms | 34 ms | 20 ms | 35 ms | 10 ms | 35 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 95 ms | 9 ms | 6 ms | 10 ms | 21 ms | 61 ms | 41 ms | 34 ms | 20 ms | 35 ms | 10 ms | 35 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 163 ms ✅ | 169 ms ✅ | 202 ms ✅ | 191 ms ✅ | 225 ms ✅ | 240 ms ✅ | 256 ms ✅ | 198 ms ✅ | 253 ms ✅ | 194 ms ✅ | 274 ms ✅ | 206 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 312 ms ✅ | 213 ms ✅ | 173 ms ✅ | 246 ms ✅ | 182 ms ✅ | 164 ms ✅ | 179 ms ✅ | 255 ms ✅ | 231 ms ✅ | 219 ms ✅ | 199 ms ✅ | 196 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 234 ms ✅ | 241 ms ✅ | 222 ms ✅ | 246 ms ✅ | 283 ms ✅ | 262 ms ✅ | 358 ms ⚠️ | 275 ms ✅ | 375 ms ⚠️ | 318 ms ⚠️ | 316 ms ⚠️ | 334 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 228 ms ✅ | 215 ms ✅ | 218 ms ✅ | 225 ms ✅ | 234 ms ✅ | 251 ms ✅ | 329 ms ⚠️ | 265 ms ✅ | 312 ms ⚠️ | 284 ms ✅ | 290 ms ✅ | 329 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 663 ms ✅ | 646 ms ✅ | 609 ms ✅ | 756 ms ✅ | 668 ms ✅ | 706 ms ✅ | 725 ms ✅ | 740 ms ✅ | 701 ms ✅ | 726 ms ✅ | 748 ms ✅ | 940 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.30 x ✅ | 1.32 x ⚠️ | 1.36 x ⚠️ | 1.34 x ⚠️ | 1.35 x ⚠️ | 1.37 x ⚠️ | 1.34 x ⚠️ | 1.31 x ⚠️ | 1.45 x ⚠️ | 1.33 x ⚠️ | 1.35 x ⚠️ | 1.44 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 56 s | 57 s | 57 s | 57 s | 57 s | 58 s | 62 s | 62 s | 67 s | 58 s | 63 s | 72 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1286 ms ✅ | 1295 ms ✅ | 1278 ms ✅ | 1284 ms ✅ | 1298 ms ✅ | 1316 ms ✅ | 1344 ms ✅ | 1311 ms ✅ | 1366 ms ✅ | 1334 ms ✅ | 1360 ms ✅ | 1382 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1687 ms ✅ | 1705 ms ✅ | 1680 ms ✅ | 1705 ms ✅ | 1697 ms ✅ | 1698 ms ✅ | 1757 ms ✅ | 1712 ms ✅ | 1785 ms ✅ | 1784 ms ✅ | 1810 ms ✅ | 1817 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 2275 ms ✅ | 2366 ms ✅ | 2248 ms ✅ | 2276 ms ✅ | 2286 ms ✅ | 2346 ms ✅ | 2414 ms ✅ | 2312 ms ✅ | 2363 ms ✅ | 2344 ms ✅ | 3023 ms ✅ | 2485 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 70 s ✅ | 71 s ✅ | 72 s ✅ | 71 s ✅ | 71 s ✅ | 73 s ✅ | 61 s ✅ | 57 s ✅ | 69 s ✅ | 59 s ✅ | 63 s ✅ | 62 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | 350 | 350 | 350 | 350 | 350 | 350 | 0 | 0 | 0 | 0 | 0 | 0 |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.7 s | 0.7 s |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | 9.8 s ✅ | 9.6 s ✅ | 9.9 s ✅ | 9.8 s ✅ | 9.7 s ✅ | 9.8 s ✅ |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | 1703 ms ✅ | 1740 ms ✅ | 1684 ms ✅ | 1709 ms ✅ | 1730 ms ✅ | 1690 ms ✅ | 1759 ms ✅ | 1733 ms ✅ | 1849 ms ✅ | 1785 ms ✅ | 1821 ms ✅ | 1783 ms ✅ |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.6 % core ✅ | 0.7 % core ✅ | 0.8 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 413 MiB ⚠️ | 401 MiB ⚠️ | 445 MiB ⚠️ | 377 MiB ⚠️ | 451 MiB ⚠️ | 398 MiB ⚠️ | 377 MiB ⚠️ | 356 MiB ⚠️ | 412 MiB ⚠️ | 405 MiB ⚠️ | 436 MiB ⚠️ | 365 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 975 MiB ✅ | 976 MiB ✅ | 975 MiB ✅ | 959 MiB ✅ | 1007 MiB ✅ | 1067 MiB ✅ | 940 MiB ✅ | 917 MiB ✅ | 953 MiB ✅ | 1079 MiB ✅ | 990 MiB ✅ | 930 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.1 s | 1.1 s | 1.1 s | 1.2 s | 1.1 s | 1.1 s | 1.3 s | 1.1 s | 1.3 s | 1.2 s | 1.3 s | 1.2 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.2 s | 1.3 s | 1.3 s | 1.4 s | 1.3 s | 1.3 s | 1.5 s | 1.3 s | 1.5 s | 1.5 s | 1.6 s | 1.4 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 153 MiB | 151 MiB | 147 MiB | 153 MiB | 151 MiB | 151 MiB | 150 MiB | 141 MiB | 141 MiB | 146 MiB | 149 MiB | 141 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 3 ⚠️ | 2 ⚠️ | 4 ❌ | 4 ❌ | 2 ⚠️ | 3 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 19 MiB | 19 MiB | 17 MiB | 19 MiB | 17 MiB | 19 MiB | 19 MiB | 19 MiB | 19 MiB | 19 MiB | 21 MiB |
| Result rows in the store (`store.results`) | report |  | 8561 | 8512 | 8547 | 8533 | 8498 | 8512 | 9863 | 9863 | 9863 | 9863 | 9863 | 9863 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms | 0 ms | 1 ms | 1 ms | 0 ms | 4 ms | 1 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.1 s | 2.1 s | 2.2 s | 2.2 s | 2.2 s | 2.2 s | 2.3 s | 2.2 s | 2.5 s | 2.2 s | 2.5 s | 2.4 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.4 s | 0.5 s | 0.5 s | 0.4 s | 0.4 s | 0.4 s | 0.5 s | 0.5 s | 0.6 s | 0.5 s | 0.6 s | 0.6 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 148 MiB | 140 MiB | 144 MiB | 147 MiB | 132 MiB | 147 MiB | 143 MiB | 130 MiB | 145 MiB | 140 MiB | 146 MiB | 130 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 316 ms | 318 ms | 328 ms | 334 ms | 348 ms | 342 ms | 471 ms | 385 ms | 485 ms | 395 ms | 397 ms | 484 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.7 s | 1.2 s | 0.7 s | 1.6 s | 1.3 s | 0.8 s | 1.1 s |
