# Squeal performance scorecard

Squeal 0.1.757 vs 0.1.758 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1723 MiB/s · 2026-12-05T15:12:08.431Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 83 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 74 | 91 | 92 | 83 | 74 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.757-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.757-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.757-r3 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.758-r1 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.758-r2 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.758-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ff@0.1.757-r1 | 500 | 1 | 0% | 0 | ✅ | 79 | 75 | 88 | 75 | 83 | 75 |
| ff@0.1.757-r2 | 500 | 1 | 0% | 0 | ✅ | 82 | 75 | 100 | 75 | 83 | 75 |
| ff@0.1.757-r3 | 500 | 1 | 0% | 0 | ✅ | 79 | 75 | 88 | 75 | 83 | 75 |
| ff@0.1.758-r1 | 500 | 1 | 0% | 0 | ✅ | 82 | 75 | 100 | 75 | 83 | 75 |
| ff@0.1.758-r2 | 500 | 1 | 0% | 0 | ✅ | 79 | 75 | 88 | 75 | 83 | 75 |
| ff@0.1.758-r3 | 500 | 1 | 0% | 0 | ✅ | 79 | 75 | 88 | 75 | 83 | 75 |
| ff-ci@0.1.757-r1 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ff-ci@0.1.757-r2 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 88 | 100 | 83 | 50 |
| ff-ci@0.1.757-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ff-ci@0.1.758-r1 | 500 | 1 | 0% | 0 | ✅ | 79 | 63 | 75 | 100 | 83 | 75 |
| ff-ci@0.1.758-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ff-ci@0.1.758-r3 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |

## 0.1.757 compared with 0.1.758 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.757 | 3 | ✅ | 85 (84–87) |  |  |  |  |  |  |
| ref | 0.1.758 | 3 | ✅ | 86 (84–87) | +1 noise | +0 | +4 | +0 | +0 | +0 |
| ff | 0.1.757 | 3 | ✅ | 80 (79–82) |  |  |  |  |  |  |
| ff | 0.1.758 | 3 | ✅ | 80 (79–82) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| ff-ci | 0.1.757 | 3 | ✅ | 83 (77–87) |  |  |  |  |  |  |
| ff-ci | 0.1.758 | 3 | ✅ | 83 (79–84) | +0 noise | +0 | -8 | +0 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.757 | 0.1.758 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 74 ms (72–76) | 71 ms (68–76) | -4% noise |
| ref | Hook before each tool call (slowest 5%) | 120 ms (113–126) | 127 ms (109–143) | +6% noise |
| ref | Hook after each batch of tool calls (median) | 101 ms (98–105) | 95 ms (87–103) | -6% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 161 ms (156–171) | 157 ms (145–164) | -3% noise |
| ref | Hook before each tool call (slowest 1%) | 131 ms (115–146) | 132 ms (116–144) | +1% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 178 ms (165–199) | 165 ms (154–174) | -7% noise |
| ref | Hook write wait for the daemon main thread (longest) | 5 ms (2–9) | 4 ms (3–5) | -20% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 188 ms (167–219) | 143 ms (126–158) | -24% |
| ref | `squeal status` (slowest 5%) | 237 ms (225–254) | 220 ms (200–236) | -7% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1227 ms (1222–1233) | 1215 ms (1199–1230) | -1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.6) | 0.5 % core (0.5–0.6) | +26% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.2 s (1.2–1.3) | 1.2 s (1.1–1.2) | -6% |
| ref | Daemon memory, peak | 385 MiB (373–393) | 393 MiB (374–407) | +2% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1041 MiB (1026–1053) | 1038 MiB (1026–1053) | -0% noise |
| ref | Store process memory, peak | 154 MiB (145–167) | 156 MiB (155–157) | +1% noise |
| ref | Store writes that held the lock over 250 ms | 1.3 (1–2) | 1.3 (1–2) | +0% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 293 ms (250–357) | 290 ms (259–321) | -1% noise |
| ref | Logged lock holds, total | 0.4 s (0.3–0.7) | 0.4 s (0.3–0.6) | -5% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.5) | 0.4 s (0.3–0.5) | -8% noise |
| ref | `squeal impact` memory, peak | 140 MiB (135–147) | 137 MiB (120–146) | -2% noise |
| ff | Hook before each tool call (median) | 67 ms (63–69) | 64 ms (59–67) | -5% noise |
| ff | Hook before each tool call (slowest 5%) | 91 ms (88–93) | 88 ms (83–94) | -4% noise |
| ff | Hook after each batch of tool calls (median) | 106 ms (102–109) | 99 ms (85–109) | -7% noise |
| ff | Hook after each batch of tool calls (slowest 5%) | 171 ms (158–187) | 142 ms (133–150) | -17% |
| ff | Hook before each tool call (slowest 1%) | 116 ms (108–123) | 104 ms (99–109) | -10% noise |
| ff | Hook after each batch of tool calls (slowest 1%) | 304 ms (298–314) | 305 ms (268–366) | +0% noise |
| ff | Hook write wait for the daemon main thread (longest) | 6 ms (5–8) | 4.3 ms (3–5) | -28% noise |
| ff | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff | Hook at session start (slowest) | 138 ms (129–142) | 143 ms (133–164) | +4% noise |
| ff | `squeal status` (slowest 5%) | 232 ms (217–241) | 221 ms (202–235) | -5% noise |
| ff | Fast-forward: test files queued 3 s after it | 350 | 350 | +0% noise |
| ff | Fast-forward: hook outputs after it that report its files as not run yet | 8 | 8 | +0% noise |
| ff | Fast-forward: the agent's own edits after it until their verdict (median) | 1645 ms (1618–1658) | 1615 ms (1582–1654) | -2% noise |
| ff | Edit that breaks a test until the agent is told (median) | 1234 ms (1221–1241) | 1207 ms (1187–1231) | -2% noise |
| ff | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.2–0.6) | 0.5 % core (0.4–0.5) | +6% noise |
| ff | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.8–1.0) | 0.8 s | -9% noise |
| ff | Daemon memory, peak | 401 MiB (369–438) | 375 MiB (346–394) | -6% noise |
| ff | Daemon with its test runs, memory per worktree, peak | 976 MiB (933–1016) | 952 MiB (931–971) | -2% noise |
| ff | Store process memory, peak | 154 MiB (146–164) | 148 MiB (145–150) | -4% noise |
| ff | Store writes that held the lock over 250 ms | 1.3 (1–2) | 1.7 (1–2) | +25% noise |
| ff | Longest logged lock hold (only holds over 250 ms are logged) | 297 ms (268–313) | 285 ms (281–291) | -4% noise |
| ff | Logged lock holds, total | 0.4 s (0.3–0.6) | 0.5 s (0.3–0.6) | +16% noise |
| ff | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.5) | 0.3 s (0.3–0.4) | -14% noise |
| ff | `squeal impact` memory, peak | 134 MiB (132–135) | 141 MiB (138–144) | +5% |
| ff-ci | Hook before each tool call (median) | 68 ms (64–75) | 74 ms (64–83) | +9% noise |
| ff-ci | Hook before each tool call (slowest 5%) | 103 ms (86–118) | 103 ms (93–109) | +1% noise |
| ff-ci | Hook after each batch of tool calls (median) | 98 ms (82–114) | 106 ms (84–130) | +8% noise |
| ff-ci | Hook after each batch of tool calls (slowest 5%) | 180 ms (162–207) | 190 ms (159–212) | +5% noise |
| ff-ci | Hook before each tool call (slowest 1%) | 138 ms (112–161) | 124 ms (119–132) | -10% noise |
| ff-ci | Hook after each batch of tool calls (slowest 1%) | 443 ms (364–553) | 433 ms (352–504) | -2% noise |
| ff-ci | Hook write wait for the daemon main thread (longest) | 10 ms (6–15) | 31 ms (21–41) | +210% |
| ff-ci | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff-ci | Hook at session start (slowest) | 157 ms (144–177) | 147 ms (145–152) | -6% noise |
| ff-ci | `squeal status` (slowest 5%) | 229 ms (223–241) | 273 ms (222–341) | +19% noise |
| ff-ci | Fast-forward: test files queued 3 s after it | 0 | 0 |  |
| ff-ci | Fast-forward: until no test file waits (polled before each later step) | 9.5 s (9.4–9.7) | 9.5 s (9.4–9.7) | +1% noise |
| ff-ci | Fast-forward: hook outputs after it that report its files as not run yet | 0 | 0 |  |
| ff-ci | Fast-forward: the agent's own edits after it until their verdict (median) | 987 ms (641–1631) | 1652 ms (1601–1731) | +67% noise |
| ff-ci | Edit that breaks a test until the agent is told (median) | 1240 ms (1228–1256) | 1259 ms (1224–1284) | +2% noise |
| ff-ci | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff-ci | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.5) | 0.3 % core (0.1–0.3) | -16% noise |
| ff-ci | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.8–1.0) | 0.9 s (0.7–1.0) | +2% noise |
| ff-ci | Daemon memory, peak | 380 MiB (352–416) | 352 MiB (338–359) | -7% noise |
| ff-ci | Daemon with its test runs, memory per worktree, peak | 969 MiB (937–1015) | 936 MiB (930–940) | -3% noise |
| ff-ci | Store process memory, peak | 154 MiB (149–163) | 150 MiB (148–152) | -3% noise |
| ff-ci | Store writes that held the lock over 250 ms | 2.7 (2–4) | 1.7 (1–2) | -37% noise |
| ff-ci | Longest logged lock hold (only holds over 250 ms are logged) | 337 ms (316–350) | 312 ms (288–332) | -7% noise |
| ff-ci | Logged lock holds, total | 0.8 s (0.6–1.2) | 0.5 s (0.3–0.7) | -37% noise |
| ff-ci | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s | 0.4 s (0.3–0.4) | -9% noise |
| ff-ci | `squeal impact` memory, peak | 141 MiB (135–145) | 135 MiB (127–144) | -4% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.757-r1 126 ms ⚠️, ref@0.1.757-r2 113 ms ⚠️, ref@0.1.757-r3 122 ms ⚠️, ref@0.1.758-r1 143 ms ⚠️, ref@0.1.758-r2 129 ms ⚠️, ref@0.1.758-r3 109 ms ⚠️, ff@0.1.757-r1 93 ms ⚠️, ff@0.1.757-r2 92 ms ⚠️, ff@0.1.757-r3 88 ms ⚠️, ff@0.1.758-r1 94 ms ⚠️, ff@0.1.758-r2 86 ms ⚠️, ff@0.1.758-r3 83 ms ⚠️, ff-ci@0.1.757-r1 104 ms ⚠️, ff-ci@0.1.757-r2 118 ms ⚠️, ff-ci@0.1.757-r3 86 ms ⚠️, ff-ci@0.1.758-r1 108 ms ⚠️, ff-ci@0.1.758-r2 109 ms ⚠️, ff-ci@0.1.758-r3 93 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.757-r1 158 ms ⚠️, ref@0.1.757-r2 156 ms ⚠️, ref@0.1.757-r3 171 ms ⚠️, ref@0.1.758-r1 164 ms ⚠️, ref@0.1.758-r2 163 ms ⚠️, ref@0.1.758-r3 145 ms ⚠️, ff@0.1.757-r1 187 ms ⚠️, ff@0.1.757-r2 167 ms ⚠️, ff@0.1.757-r3 158 ms ⚠️, ff@0.1.758-r1 143 ms ⚠️, ff@0.1.758-r2 150 ms ⚠️, ff@0.1.758-r3 133 ms ⚠️, ff-ci@0.1.757-r1 162 ms ⚠️, ff-ci@0.1.757-r2 207 ms ❌, ff-ci@0.1.757-r3 172 ms ⚠️, ff-ci@0.1.758-r1 212 ms ❌, ff-ci@0.1.758-r2 199 ms ⚠️, ff-ci@0.1.758-r3 159 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 1 of 18 cells: ff-ci@0.1.758-r1 341 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 1 of 18 cells: ff-ci@0.1.758-r1 306 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 11 of 18 cells: ref@0.1.757-r2 1.33 x ⚠️, ref@0.1.757-r3 1.36 x ⚠️, ref@0.1.758-r1 1.36 x ⚠️, ff@0.1.757-r1 1.38 x ⚠️, ff@0.1.757-r3 1.34 x ⚠️, ff@0.1.758-r2 1.34 x ⚠️, ff@0.1.758-r3 1.39 x ⚠️, ff-ci@0.1.757-r1 1.40 x ⚠️, ff-ci@0.1.757-r2 1.35 x ⚠️, ff-ci@0.1.758-r2 1.34 x ⚠️, ff-ci@0.1.758-r3 1.31 x ⚠️
- **Verdicts · Fast-forward: until no test file waits (polled before each later step)** (healthy ≤ 120 s): 6 of 18 cells: ff@0.1.757-r1 late ❌, ff@0.1.757-r2 late ❌, ff@0.1.757-r3 late ❌, ff@0.1.758-r1 late ❌, ff@0.1.758-r2 late ❌, ff@0.1.758-r3 late ❌
- **Verdicts · Fast-forward: hook outputs after it that report its files as not run yet** (healthy ≤ 0): 6 of 18 cells: ff@0.1.757-r1 8 ❌, ff@0.1.757-r2 8 ❌, ff@0.1.757-r3 8 ❌, ff@0.1.758-r1 8 ❌, ff@0.1.758-r2 8 ❌, ff@0.1.758-r3 8 ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 18 cells: ref@0.1.757-r1 393 MiB ⚠️, ref@0.1.757-r2 388 MiB ⚠️, ref@0.1.757-r3 373 MiB ⚠️, ref@0.1.758-r1 407 MiB ⚠️, ref@0.1.758-r2 400 MiB ⚠️, ref@0.1.758-r3 374 MiB ⚠️, ff@0.1.757-r1 438 MiB ⚠️, ff@0.1.757-r2 395 MiB ⚠️, ff@0.1.757-r3 369 MiB ⚠️, ff@0.1.758-r1 384 MiB ⚠️, ff@0.1.758-r2 346 MiB ⚠️, ff@0.1.758-r3 394 MiB ⚠️, ff-ci@0.1.757-r1 352 MiB ⚠️, ff-ci@0.1.757-r2 371 MiB ⚠️, ff-ci@0.1.757-r3 416 MiB ⚠️, ff-ci@0.1.758-r1 359 MiB ⚠️, ff-ci@0.1.758-r2 338 MiB ⚠️, ff-ci@0.1.758-r3 357 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 18 of 18 cells: ref@0.1.757-r1 1 ⚠️, ref@0.1.757-r2 2 ⚠️, ref@0.1.757-r3 1 ⚠️, ref@0.1.758-r1 1 ⚠️, ref@0.1.758-r2 1 ⚠️, ref@0.1.758-r3 2 ⚠️, ff@0.1.757-r1 1 ⚠️, ff@0.1.757-r2 2 ⚠️, ff@0.1.757-r3 1 ⚠️, ff@0.1.758-r1 1 ⚠️, ff@0.1.758-r2 2 ⚠️, ff@0.1.758-r3 2 ⚠️, ff-ci@0.1.757-r1 2 ⚠️, ff-ci@0.1.757-r2 4 ❌, ff-ci@0.1.757-r3 2 ⚠️, ff-ci@0.1.758-r1 2 ⚠️, ff-ci@0.1.758-r2 2 ⚠️, ff-ci@0.1.758-r3 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.757-r1: SHA-256 1705→1673 MiB/s, steal 0.4%
- ref@0.1.757-r2: SHA-256 1713→1716 MiB/s, steal 0.6%
- ref@0.1.757-r3: SHA-256 1704→1722 MiB/s, steal 1.0%
- ref@0.1.758-r1: SHA-256 1647→1742 MiB/s, steal 0.7%
- ref@0.1.758-r2: SHA-256 1747→1718 MiB/s, steal 0.2%
- ref@0.1.758-r3: SHA-256 1729→1633 MiB/s, steal 0.3%
- ff@0.1.757-r1: SHA-256 1738→1713 MiB/s, steal 0.2%
- ff@0.1.757-r2: SHA-256 1726→1702 MiB/s, steal 0.9%
- ff@0.1.757-r3: SHA-256 1731→1734 MiB/s, steal 0.3%
- ff@0.1.758-r1: SHA-256 1628→1731 MiB/s, steal 0.4%
- ff@0.1.758-r2: SHA-256 1714→1737 MiB/s, steal 0.4%
- ff@0.1.758-r3: SHA-256 1729→1727 MiB/s, steal 0.2%
- ff-ci@0.1.757-r1: SHA-256 1732→1689 MiB/s, steal 0.3%
- ff-ci@0.1.757-r2: SHA-256 1730→1720 MiB/s, steal 0.8%
- ff-ci@0.1.757-r3: SHA-256 1729→1706 MiB/s, steal 0.3%
- ff-ci@0.1.758-r1: SHA-256 1704→1692 MiB/s, steal 1.9%
- ff-ci@0.1.758-r2: SHA-256 1689→1737 MiB/s, steal 3.2%
- ff-ci@0.1.758-r3: SHA-256 1686→1735 MiB/s, steal 0.7%

## Every metric

| Metric | Healthy | Warn | ref@0.1.757-r1 | ref@0.1.757-r2 | ref@0.1.757-r3 | ref@0.1.758-r1 | ref@0.1.758-r2 | ref@0.1.758-r3 | ff@0.1.757-r1 | ff@0.1.757-r2 | ff@0.1.757-r3 | ff@0.1.758-r1 | ff@0.1.758-r2 | ff@0.1.758-r3 | ff-ci@0.1.757-r1 | ff-ci@0.1.757-r2 | ff-ci@0.1.757-r3 | ff-ci@0.1.758-r1 | ff-ci@0.1.758-r2 | ff-ci@0.1.758-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 72 ms | 73 ms | 76 ms | 76 ms | 70 ms | 68 ms | 69 ms | 69 ms | 63 ms | 65 ms | 67 ms | 59 ms | 64 ms | 75 ms | 64 ms | 83 ms | 74 ms | 64 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 126 ms ⚠️ | 113 ms ⚠️ | 122 ms ⚠️ | 143 ms ⚠️ | 129 ms ⚠️ | 109 ms ⚠️ | 93 ms ⚠️ | 92 ms ⚠️ | 88 ms ⚠️ | 94 ms ⚠️ | 86 ms ⚠️ | 83 ms ⚠️ | 104 ms ⚠️ | 118 ms ⚠️ | 86 ms ⚠️ | 108 ms ⚠️ | 109 ms ⚠️ | 93 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 98 ms | 99 ms | 105 ms | 95 ms | 103 ms | 87 ms | 109 ms | 106 ms | 102 ms | 103 ms | 109 ms | 85 ms | 98 ms | 114 ms | 82 ms | 130 ms | 104 ms | 84 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 158 ms ⚠️ | 156 ms ⚠️ | 171 ms ⚠️ | 164 ms ⚠️ | 163 ms ⚠️ | 145 ms ⚠️ | 187 ms ⚠️ | 167 ms ⚠️ | 158 ms ⚠️ | 143 ms ⚠️ | 150 ms ⚠️ | 133 ms ⚠️ | 162 ms ⚠️ | 207 ms ❌ | 172 ms ⚠️ | 212 ms ❌ | 199 ms ⚠️ | 159 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 132 ms | 115 ms | 146 ms | 144 ms | 135 ms | 116 ms | 117 ms | 123 ms | 108 ms | 104 ms | 109 ms | 99 ms | 140 ms | 161 ms | 112 ms | 132 ms | 119 ms | 120 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 134 ms | 116 ms | 151 ms | 145 ms | 137 ms | 118 ms | 123 ms | 130 ms | 112 ms | 107 ms | 115 ms | 103 ms | 149 ms | 171 ms | 119 ms | 138 ms | 122 ms | 127 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 169 ms | 165 ms | 199 ms | 167 ms | 174 ms | 154 ms | 314 ms | 298 ms | 301 ms | 366 ms | 283 ms | 268 ms | 364 ms | 553 ms | 410 ms | 443 ms | 504 ms | 352 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 173 ms | 165 ms | 206 ms | 167 ms | 177 ms | 154 ms | 360 ms | 345 ms | 352 ms | 448 ms | 332 ms | 316 ms | 438 ms | 677 ms | 497 ms | 526 ms | 614 ms | 423 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 4 ms | 9 ms | 2 ms | 4 ms | 5 ms | 3 ms | 8 ms | 5 ms | 5 ms | 3 ms | 5 ms | 5 ms | 6 ms | 9 ms | 15 ms | 41 ms | 31 ms | 21 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 4 ms | 9 ms | 2 ms | 4 ms | 5 ms | 3 ms | 8 ms | 5 ms | 5 ms | 3 ms | 5 ms | 5 ms | 6 ms | 9 ms | 15 ms | 41 ms | 31 ms | 21 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 177 ms ✅ | 167 ms ✅ | 219 ms ✅ | 126 ms ✅ | 145 ms ✅ | 158 ms ✅ | 129 ms ✅ | 142 ms ✅ | 141 ms ✅ | 164 ms ✅ | 133 ms ✅ | 133 ms ✅ | 148 ms ✅ | 144 ms ✅ | 177 ms ✅ | 152 ms ✅ | 145 ms ✅ | 145 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 171 ms ✅ | 168 ms ✅ | 124 ms ✅ | 122 ms ✅ | 138 ms ✅ | 198 ms ✅ | 125 ms ✅ | 167 ms ✅ | 126 ms ✅ | 147 ms ✅ | 125 ms ✅ | 151 ms ✅ | 157 ms ✅ | 191 ms ✅ | 158 ms ✅ | 157 ms ✅ | 132 ms ✅ | 178 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 254 ms ✅ | 225 ms ✅ | 232 ms ✅ | 236 ms ✅ | 225 ms ✅ | 200 ms ✅ | 217 ms ✅ | 241 ms ✅ | 237 ms ✅ | 235 ms ✅ | 226 ms ✅ | 202 ms ✅ | 224 ms ✅ | 241 ms ✅ | 223 ms ✅ | 341 ms ⚠️ | 255 ms ✅ | 222 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 228 ms ✅ | 225 ms ✅ | 236 ms ✅ | 227 ms ✅ | 202 ms ✅ | 191 ms ✅ | 216 ms ✅ | 223 ms ✅ | 231 ms ✅ | 208 ms ✅ | 207 ms ✅ | 188 ms ✅ | 265 ms ✅ | 239 ms ✅ | 201 ms ✅ | 306 ms ⚠️ | 233 ms ✅ | 206 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 491 ms ✅ | 480 ms ✅ | 575 ms ✅ | 597 ms ✅ | 544 ms ✅ | 562 ms ✅ | 544 ms ✅ | 475 ms ✅ | 517 ms ✅ | 537 ms ✅ | 654 ms ✅ | 513 ms ✅ | 578 ms ✅ | 482 ms ✅ | 480 ms ✅ | 567 ms ✅ | 602 ms ✅ | 609 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.20 x ✅ | 1.33 x ⚠️ | 1.36 x ⚠️ | 1.36 x ⚠️ | 1.26 x ✅ | 1.25 x ✅ | 1.38 x ⚠️ | 1.26 x ✅ | 1.34 x ⚠️ | 1.27 x ✅ | 1.34 x ⚠️ | 1.39 x ⚠️ | 1.40 x ⚠️ | 1.35 x ⚠️ | 1.24 x ✅ | 1.25 x ✅ | 1.34 x ⚠️ | 1.31 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 48 s | 52 s | 57 s | 59 s | 49 s | 50 s | 51 s | 48 s | 53 s | 53 s | 56 s | 54 s | 52 s | 51 s | 50 s | 52 s | 63 s | 55 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1233 ms ✅ | 1227 ms ✅ | 1222 ms ✅ | 1216 ms ✅ | 1230 ms ✅ | 1199 ms ✅ | 1240 ms ✅ | 1241 ms ✅ | 1221 ms ✅ | 1204 ms ✅ | 1231 ms ✅ | 1187 ms ✅ | 1228 ms ✅ | 1256 ms ✅ | 1235 ms ✅ | 1284 ms ✅ | 1269 ms ✅ | 1224 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1668 ms ✅ | 1653 ms ✅ | 1650 ms ✅ | 1633 ms ✅ | 1142 ms ✅ | 1554 ms ✅ | 1600 ms ✅ | 1621 ms ✅ | 1611 ms ✅ | 1599 ms ✅ | 1599 ms ✅ | 1569 ms ✅ | 1147 ms ✅ | 1622 ms ✅ | 1124 ms ✅ | 1703 ms ✅ | 1621 ms ✅ | 1601 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4692 ms ✅ | 4632 ms ✅ | 5256 ms ✅ | 4657 ms ✅ | 4659 ms ✅ | 4647 ms ✅ | 2209 ms ✅ | 2219 ms ✅ | 2286 ms ✅ | 1816 ms ✅ | 1661 ms ✅ | 2129 ms ✅ | 2168 ms ✅ | 2292 ms ✅ | 1643 ms ✅ | 2318 ms ✅ | 2230 ms ✅ | 2183 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 52 s ✅ | 56 s ✅ | 45 s ✅ | 47 s ✅ | 48 s ✅ | 50 s ✅ | 69 s ✅ | 74 s ✅ | 65 s ✅ | 64 s ✅ | 68 s ✅ | 66 s ✅ | 51 s ✅ | 52 s ✅ | 51 s ✅ | 57 s ✅ | 48 s ✅ | 48 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 350 | 350 | 350 | 350 | 350 | 350 | 0 | 0 | 0 | 0 | 0 | 0 |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.6 s |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | 9.4 s ✅ | 9.7 s ✅ | 9.4 s ✅ | 9.6 s ✅ | 9.7 s ✅ | 9.4 s ✅ |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | 1658 ms ✅ | 1658 ms ✅ | 1618 ms ✅ | 1609 ms ✅ | 1654 ms ✅ | 1582 ms ✅ | 641 ms ✅ | 1631 ms ✅ | 688 ms ✅ | 1731 ms ✅ | 1624 ms ✅ | 1601 ms ✅ |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.6 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 393 MiB ⚠️ | 388 MiB ⚠️ | 373 MiB ⚠️ | 407 MiB ⚠️ | 400 MiB ⚠️ | 374 MiB ⚠️ | 438 MiB ⚠️ | 395 MiB ⚠️ | 369 MiB ⚠️ | 384 MiB ⚠️ | 346 MiB ⚠️ | 394 MiB ⚠️ | 352 MiB ⚠️ | 371 MiB ⚠️ | 416 MiB ⚠️ | 359 MiB ⚠️ | 338 MiB ⚠️ | 357 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1043 MiB ✅ | 1053 MiB ✅ | 1026 MiB ✅ | 1053 MiB ✅ | 1036 MiB ✅ | 1026 MiB ✅ | 1016 MiB ✅ | 979 MiB ✅ | 933 MiB ✅ | 971 MiB ✅ | 931 MiB ✅ | 955 MiB ✅ | 937 MiB ✅ | 956 MiB ✅ | 1015 MiB ✅ | 938 MiB ✅ | 940 MiB ✅ | 930 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.2 s | 1.3 s | 1.2 s | 1.2 s | 1.2 s | 1.1 s | 0.9 s | 1.0 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 1.0 s | 0.8 s | 1.0 s | 0.9 s | 0.7 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.2 s | 1.2 s | 1.1 s | 1.1 s | 1.1 s | 1.0 s | 1.0 s | 1.1 s | 0.9 s | 0.9 s | 0.9 s | 0.8 s | 0.9 s | 1.1 s | 0.9 s | 1.1 s | 1.0 s | 0.8 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 167 MiB | 145 MiB | 148 MiB | 157 MiB | 155 MiB | 155 MiB | 146 MiB | 164 MiB | 152 MiB | 150 MiB | 145 MiB | 149 MiB | 151 MiB | 149 MiB | 163 MiB | 152 MiB | 148 MiB | 150 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 1 ⚠️ | 2 ⚠️ | 1 ⚠️ | 1 ⚠️ | 1 ⚠️ | 2 ⚠️ | 1 ⚠️ | 2 ⚠️ | 1 ⚠️ | 1 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 4 ❌ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 1 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 20 MiB | 18 MiB | 20 MiB | 19 MiB | 18 MiB | 18 MiB | 22 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 22 MiB | 19 MiB | 21 MiB | 19 MiB | 19 MiB | 21 MiB | 19 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 8575 | 8603 | 8575 | 8526 | 8652 | 8687 | 9863 | 9863 | 9863 | 9863 | 9863 | 9863 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 1 ms | 0 ms | 2 ms | 1 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 2 ms | 0 ms | 0 ms | 0 ms | 0 ms | 2 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.7 s | 2.0 s | 2.2 s | 1.9 s | 1.8 s | 1.8 s | 1.7 s | 1.7 s | 1.7 s | 1.6 s | 1.5 s | 1.4 s | 1.7 s | 1.8 s | 1.4 s | 1.8 s | 1.8 s | 1.6 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.5 s | 0.5 s | 0.3 s | 0.3 s | 0.3 s | 0.5 s | 0.3 s | 0.5 s | 0.4 s | 0.4 s | 0.3 s | 0.3 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.3 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 139 MiB | 135 MiB | 147 MiB | 120 MiB | 145 MiB | 146 MiB | 135 MiB | 132 MiB | 135 MiB | 138 MiB | 144 MiB | 140 MiB | 135 MiB | 144 MiB | 145 MiB | 127 MiB | 144 MiB | 135 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 271 ms | 357 ms | 250 ms | 321 ms | 259 ms | 291 ms | 268 ms | 313 ms | 309 ms | 281 ms | 284 ms | 291 ms | 346 ms | 316 ms | 350 ms | 332 ms | 288 ms | 317 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.3 s | 0.7 s | 0.3 s | 0.3 s | 0.3 s | 0.6 s | 0.3 s | 0.6 s | 0.3 s | 0.3 s | 0.6 s | 0.6 s | 0.6 s | 1.2 s | 0.6 s | 0.7 s | 0.6 s | 0.3 s |
