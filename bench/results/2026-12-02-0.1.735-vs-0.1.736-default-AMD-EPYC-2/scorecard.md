# Squeal performance scorecard

Squeal 0.1.735 vs 0.1.736 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1745 MiB/s · 2026-12-02T07:36:27.631Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 78 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 66 | 88 | 93 | 83 | 61 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.735-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.735-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.735-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.736-r1 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.736-r2 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.736-r3 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| wt-3@0.1.735-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.735-r2 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.735-r3 | 500 | 3 | 0% | 0 | ✅ | 74 | 63 | 75 | 100 | 83 | 50 |
| wt-3@0.1.736-r1 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.736-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.736-r3 | 500 | 3 | 0% | 0 | ✅ | 70 | 50 | 75 | 90 | 83 | 50 |
| wt-6@0.1.735-r1 | 500 | 6 | 0% | 0 | ✅ | 70 | 63 | 75 | 80 | 83 | 50 |
| wt-6@0.1.735-r2 | 500 | 6 | 0% | 0 | ✅ | 68 | 50 | 75 | 80 | 83 | 50 |
| wt-6@0.1.735-r3 | 500 | 6 | 0% | 0 | ✅ | 68 | 50 | 75 | 80 | 83 | 50 |
| wt-6@0.1.736-r1 | 500 | 6 | 0% | 0 | ✅ | 78 | 75 | 100 | 80 | 83 | 50 |
| wt-6@0.1.736-r2 | 500 | 6 | 0% | 0 | ✅ | 70 | 63 | 75 | 80 | 83 | 50 |
| wt-6@0.1.736-r3 | 500 | 6 | 0% | 0 | ✅ | 68 | 50 | 75 | 80 | 83 | 50 |

## 0.1.735 compared with 0.1.736 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.735 | 3 | ✅ | 89 (84–92) |  |  |  |  |  |  |
| ref | 0.1.736 | 3 | ✅ | 85 (84–87) | -4 noise | +0 | -4 | +0 | +0 | -17 |
| wt-3 | 0.1.735 | 3 | ✅ | 78 (74–82) |  |  |  |  |  |  |
| wt-3 | 0.1.736 | 3 | ✅ | 77 (70–82) | -2 noise | -4 | +0 | -3 | +0 | +0 |
| wt-6 | 0.1.735 | 3 | ✅ | 68 (68–70) |  |  |  |  |  |  |
| wt-6 | 0.1.736 | 3 | ✅ | 72 (68–78) | +3 noise | +8 | +8 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.735 | 0.1.736 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 71 ms (67–76) | 72 ms (70–74) | +2% noise |
| ref | Hook before each tool call (slowest 5%) | 116 ms (110–124) | 127 ms (112–140) | +10% noise |
| ref | Hook after each batch of tool calls (median) | 94 ms (88–101) | 92 ms (88–95) | -2% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 153 ms (131–189) | 148 ms (141–151) | -4% noise |
| ref | Hook before each tool call (slowest 1%) | 123 ms (115–127) | 141 ms (136–148) | +14% |
| ref | Hook after each batch of tool calls (slowest 1%) | 167 ms (134–201) | 165 ms (153–181) | -1% noise |
| ref | Hook write wait for the daemon main thread (longest) | 11 ms (4–22) | 8.7 ms (2–21) | -19% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 134 ms (123–146) | 151 ms (145–159) | +12% noise |
| ref | `squeal status` (slowest 5%) | 216 ms (204–230) | 220 ms (208–239) | +2% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1239 ms (1208–1276) | 1221 ms (1219–1223) | -1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core (0.5–0.7) | 0.6 % core (0.5–0.7) | -6% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.4 s (1.3–1.5) | 1.3 s (1.3–1.4) | -3% noise |
| ref | Daemon memory, peak | 389 MiB (350–465) | 378 MiB (342–406) | -3% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1033 MiB (1001–1081) | 1047 MiB (1045–1050) | +1% noise |
| ref | Store process memory, peak | 151 MiB (145–154) | 148 MiB (146–151) | -2% noise |
| ref | Store writes that held the lock over 250 ms | 0.7 (0–2) | 1.7 (1–2) | +150% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 295 ms | 288 ms (283–298) | -2% |
| ref | Logged lock holds, total | 0.2 s (0–0.6) | 0.5 s (0.3–0.6) | +155% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.5) | 0.4 s | +10% noise |
| ref | `squeal impact` memory, peak | 140 MiB (134–143) | 140 MiB (127–147) | +0% noise |
| wt-3 | Hook before each tool call (median) | 81 ms (73–95) | 83 ms (68–104) | +2% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 145 ms (131–167) | 159 ms (133–209) | +10% noise |
| wt-3 | Hook after each batch of tool calls (median) | 115 ms (103–138) | 117 ms (102–146) | +1% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 212 ms (194–239) | 224 ms (174–271) | +5% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 211 ms (153–261) | 188 ms (145–239) | -11% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 246 ms (202–278) | 253 ms (199–297) | +3% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 29 ms (11–40) | 26 ms (10–42) | -9% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 166 ms (146–200) | 171 ms (144–202) | +3% noise |
| wt-3 | `squeal status` (slowest 5%) | 265 ms (225–303) | 283 ms (243–347) | +7% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1284 ms (1261–1307) | 1279 ms (1236–1336) | -0% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core (0.5–0.8) | 0.6 % core (0.4–0.7) | -8% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.5 s | 0.5 s (0.4–0.7) | +5% noise |
| wt-3 | Daemon memory, peak | 387 MiB (366–428) | 367 MiB (357–378) | -5% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 709 MiB (705–712) | 707 MiB (687–737) | -0% noise |
| wt-3 | Store process memory, peak | 200 MiB (192–215) | 213 MiB (198–229) | +7% noise |
| wt-3 | Store writes that held the lock over 250 ms | 7 (6–8) | 7.3 (6–9) | +5% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 448 ms (359–525) | 490 ms (468–506) | +10% noise |
| wt-3 | Logged lock holds, total | 2.6 s (2.0–2.9) | 2.8 s (2.2–3.6) | +10% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.4) | 0.5 s (0.4–0.6) | +36% |
| wt-3 | `squeal impact` memory, peak | 135 MiB (131–143) | 140 MiB (131–146) | +4% noise |
| wt-6 | Hook before each tool call (median) | 94 ms (87–102) | 88 ms (78–98) | -6% noise |
| wt-6 | Hook before each tool call (slowest 5%) | 193 ms (169–208) | 178 ms (157–215) | -7% noise |
| wt-6 | Hook after each batch of tool calls (median) | 148 ms (140–158) | 130 ms (112–154) | -12% noise |
| wt-6 | Hook after each batch of tool calls (slowest 5%) | 295 ms (287–304) | 260 ms (194–320) | -12% noise |
| wt-6 | Hook before each tool call (slowest 1%) | 238 ms (211–256) | 226 ms (191–288) | -5% noise |
| wt-6 | Hook after each batch of tool calls (slowest 1%) | 456 ms (403–492) | 358 ms (271–415) | -22% noise |
| wt-6 | Hook write wait for the daemon main thread (longest) | 272 ms (129–390) | 291 ms (28–428) | +7% noise |
| wt-6 | Hook writes that waited over 250 ms for the daemon main thread | 1 (0–2) | 1 (0–2) | +0% noise |
| wt-6 | Hook at session start (slowest) | 197 ms (178–224) | 211 ms (175–270) | +7% noise |
| wt-6 | `squeal status` (slowest 5%) | 387 ms (343–431) | 313 ms (287–339) | -19% |
| wt-6 | Edit that breaks a test until the agent is told (median) | 1339 ms (1301–1407) | 1324 ms (1251–1415) | -1% noise |
| wt-6 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-6 | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.6–0.8) | 0.6 % core (0.5–0.6) | -14% noise |
| wt-6 | CPU per edit: daemons with their test runs, plus the store process | 0.5 s (0.4–0.6) | 0.4 s (0.3–0.5) | -27% noise |
| wt-6 | Daemon memory, peak | 363 MiB (350–373) | 345 MiB (337–356) | -5% noise |
| wt-6 | Daemon with its test runs, memory per worktree, peak | 635 MiB (632–638) | 645 MiB (625–659) | +1% noise |
| wt-6 | Store process memory, peak | 229 MiB (216–250) | 219 MiB (210–225) | -5% noise |
| wt-6 | Store writes that held the lock over 250 ms | 18 (17–19) | 17 (16–18) | -6% noise |
| wt-6 | Longest logged lock hold (only holds over 250 ms are logged) | 496 ms (455–549) | 525 ms (484–594) | +6% noise |
| wt-6 | Logged lock holds, total | 7.2 s (6.6–7.5) | 7.0 s (6.8–7.5) | -2% noise |
| wt-6 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s | 0.5 s (0.4–0.6) | +1% noise |
| wt-6 | `squeal impact` memory, peak | 137 MiB (133–144) | 143 MiB (141–146) | +4% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.735-r1 114 ms ⚠️, ref@0.1.735-r2 110 ms ⚠️, ref@0.1.735-r3 124 ms ⚠️, ref@0.1.736-r1 112 ms ⚠️, ref@0.1.736-r2 129 ms ⚠️, ref@0.1.736-r3 140 ms ⚠️, wt-3@0.1.735-r1 135 ms ⚠️, wt-3@0.1.735-r2 131 ms ⚠️, wt-3@0.1.735-r3 167 ms ⚠️, wt-3@0.1.736-r1 135 ms ⚠️, wt-3@0.1.736-r2 133 ms ⚠️, wt-3@0.1.736-r3 209 ms ❌, wt-6@0.1.735-r1 169 ms ⚠️, wt-6@0.1.735-r2 208 ms ❌, wt-6@0.1.735-r3 201 ms ❌, wt-6@0.1.736-r1 157 ms ⚠️, wt-6@0.1.736-r2 163 ms ⚠️, wt-6@0.1.736-r3 215 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.735-r1 131 ms ⚠️, ref@0.1.735-r2 189 ms ⚠️, ref@0.1.735-r3 140 ms ⚠️, ref@0.1.736-r1 151 ms ⚠️, ref@0.1.736-r2 141 ms ⚠️, ref@0.1.736-r3 151 ms ⚠️, wt-3@0.1.735-r1 194 ms ⚠️, wt-3@0.1.735-r2 204 ms ❌, wt-3@0.1.735-r3 239 ms ❌, wt-3@0.1.736-r1 227 ms ❌, wt-3@0.1.736-r2 174 ms ⚠️, wt-3@0.1.736-r3 271 ms ❌, wt-6@0.1.735-r1 287 ms ❌, wt-6@0.1.735-r2 304 ms ❌, wt-6@0.1.735-r3 295 ms ❌, wt-6@0.1.736-r1 194 ms ⚠️, wt-6@0.1.736-r2 267 ms ❌, wt-6@0.1.736-r3 320 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 7 of 18 cells: wt-3@0.1.735-r3 303 ms ⚠️, wt-3@0.1.736-r3 347 ms ⚠️, wt-6@0.1.735-r1 389 ms ⚠️, wt-6@0.1.735-r2 431 ms ⚠️, wt-6@0.1.735-r3 343 ms ⚠️, wt-6@0.1.736-r2 314 ms ⚠️, wt-6@0.1.736-r3 339 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 7 of 18 cells: wt-3@0.1.735-r3 306 ms ⚠️, wt-3@0.1.736-r3 305 ms ⚠️, wt-6@0.1.735-r1 343 ms ⚠️, wt-6@0.1.735-r2 413 ms ⚠️, wt-6@0.1.735-r3 321 ms ⚠️, wt-6@0.1.736-r2 354 ms ⚠️, wt-6@0.1.736-r3 372 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 3 of 18 cells: ref@0.1.735-r2 1.34 x ⚠️, ref@0.1.736-r1 1.41 x ⚠️, ref@0.1.736-r3 1.32 x ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 7 of 18 cells: wt-3@0.1.736-r3 194 s ⚠️, wt-6@0.1.735-r1 late ❌, wt-6@0.1.735-r2 late ❌, wt-6@0.1.735-r3 late ❌, wt-6@0.1.736-r1 late ❌, wt-6@0.1.736-r2 late ❌, wt-6@0.1.736-r3 late ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 18 cells: ref@0.1.735-r1 465 MiB ⚠️, ref@0.1.735-r2 350 MiB ⚠️, ref@0.1.735-r3 354 MiB ⚠️, ref@0.1.736-r1 406 MiB ⚠️, ref@0.1.736-r2 342 MiB ⚠️, ref@0.1.736-r3 387 MiB ⚠️, wt-3@0.1.735-r1 428 MiB ⚠️, wt-3@0.1.735-r2 367 MiB ⚠️, wt-3@0.1.735-r3 366 MiB ⚠️, wt-3@0.1.736-r1 378 MiB ⚠️, wt-3@0.1.736-r2 366 MiB ⚠️, wt-3@0.1.736-r3 357 MiB ⚠️, wt-6@0.1.735-r1 366 MiB ⚠️, wt-6@0.1.735-r2 350 MiB ⚠️, wt-6@0.1.735-r3 373 MiB ⚠️, wt-6@0.1.736-r1 342 MiB ⚠️, wt-6@0.1.736-r2 337 MiB ⚠️, wt-6@0.1.736-r3 356 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 16 of 18 cells: ref@0.1.735-r2 2 ⚠️, ref@0.1.736-r1 2 ⚠️, ref@0.1.736-r2 2 ⚠️, ref@0.1.736-r3 1 ⚠️, wt-3@0.1.735-r1 8 ❌, wt-3@0.1.735-r2 6 ❌, wt-3@0.1.735-r3 7 ❌, wt-3@0.1.736-r1 6 ❌, wt-3@0.1.736-r2 7 ❌, wt-3@0.1.736-r3 9 ❌, wt-6@0.1.735-r1 17 ❌, wt-6@0.1.735-r2 18 ❌, wt-6@0.1.735-r3 19 ❌, wt-6@0.1.736-r1 17 ❌, wt-6@0.1.736-r2 18 ❌, wt-6@0.1.736-r3 16 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.735-r1: SHA-256 1744→1718 MiB/s, steal 0.1%
- ref@0.1.735-r2: SHA-256 1712→1651 MiB/s, steal 0.7%
- ref@0.1.735-r3: SHA-256 1658→1719 MiB/s, steal 0.3%
- ref@0.1.736-r1: SHA-256 1734→1707 MiB/s, steal 0.6%
- ref@0.1.736-r2: SHA-256 1692→1721 MiB/s, steal 0.5%
- ref@0.1.736-r3: SHA-256 1711→1722 MiB/s, steal 0.3%
- wt-3@0.1.735-r1: SHA-256 1722→1735 MiB/s, steal 0.2%
- wt-3@0.1.735-r2: SHA-256 1720→1745 MiB/s, steal 0.2%
- wt-3@0.1.735-r3: SHA-256 1648→1722 MiB/s, steal 2.2%
- wt-3@0.1.736-r1: SHA-256 1708→1715 MiB/s, steal 0.7%
- wt-3@0.1.736-r2: SHA-256 1738→1709 MiB/s, steal 0.6%
- wt-3@0.1.736-r3: SHA-256 1719→1621 MiB/s, steal 5.1%
- wt-6@0.1.735-r1: SHA-256 1723→1694 MiB/s, steal 0.5%
- wt-6@0.1.735-r2: SHA-256 1654→1600 MiB/s, steal 1.7%
- wt-6@0.1.735-r3: SHA-256 1542→1683 MiB/s, steal 1.0%
- wt-6@0.1.736-r1: SHA-256 1722→1713 MiB/s, steal 0.4%
- wt-6@0.1.736-r2: SHA-256 1710→1646 MiB/s, steal 0.6%
- wt-6@0.1.736-r3: SHA-256 1631→1565 MiB/s, steal 5.3%

## Every metric

| Metric | Healthy | Warn | ref@0.1.735-r1 | ref@0.1.735-r2 | ref@0.1.735-r3 | ref@0.1.736-r1 | ref@0.1.736-r2 | ref@0.1.736-r3 | wt-3@0.1.735-r1 | wt-3@0.1.735-r2 | wt-3@0.1.735-r3 | wt-3@0.1.736-r1 | wt-3@0.1.736-r2 | wt-3@0.1.736-r3 | wt-6@0.1.735-r1 | wt-6@0.1.735-r2 | wt-6@0.1.735-r3 | wt-6@0.1.736-r1 | wt-6@0.1.736-r2 | wt-6@0.1.736-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 69 ms | 76 ms | 67 ms | 72 ms | 74 ms | 70 ms | 76 ms | 73 ms | 95 ms | 77 ms | 68 ms | 104 ms | 87 ms | 102 ms | 92 ms | 78 ms | 87 ms | 98 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 114 ms ⚠️ | 110 ms ⚠️ | 124 ms ⚠️ | 112 ms ⚠️ | 129 ms ⚠️ | 140 ms ⚠️ | 135 ms ⚠️ | 131 ms ⚠️ | 167 ms ⚠️ | 135 ms ⚠️ | 133 ms ⚠️ | 209 ms ❌ | 169 ms ⚠️ | 208 ms ❌ | 201 ms ❌ | 157 ms ⚠️ | 163 ms ⚠️ | 215 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 92 ms | 101 ms | 88 ms | 93 ms | 95 ms | 88 ms | 103 ms | 105 ms | 138 ms | 102 ms | 103 ms | 146 ms | 140 ms | 158 ms | 145 ms | 112 ms | 125 ms | 154 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 131 ms ⚠️ | 189 ms ⚠️ | 140 ms ⚠️ | 151 ms ⚠️ | 141 ms ⚠️ | 151 ms ⚠️ | 194 ms ⚠️ | 204 ms ❌ | 239 ms ❌ | 227 ms ❌ | 174 ms ⚠️ | 271 ms ❌ | 287 ms ❌ | 304 ms ❌ | 295 ms ❌ | 194 ms ⚠️ | 267 ms ❌ | 320 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 115 ms | 127 ms | 127 ms | 136 ms | 138 ms | 148 ms | 153 ms | 261 ms | 218 ms | 145 ms | 180 ms | 239 ms | 211 ms | 256 ms | 247 ms | 191 ms | 197 ms | 288 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 116 ms | 132 ms | 127 ms | 142 ms | 140 ms | 150 ms | 167 ms | 317 ms | 241 ms | 150 ms | 181 ms | 270 ms | 219 ms | 447 ms | 283 ms | 200 ms | 262 ms | 373 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 134 ms | 201 ms | 165 ms | 153 ms | 161 ms | 181 ms | 202 ms | 258 ms | 278 ms | 264 ms | 199 ms | 297 ms | 492 ms | 473 ms | 403 ms | 271 ms | 387 ms | 415 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 134 ms | 202 ms | 174 ms | 154 ms | 168 ms | 190 ms | 214 ms | 266 ms | 307 ms | 268 ms | 213 ms | 379 ms | 598 ms | 565 ms | 521 ms | 277 ms | 687 ms | 684 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 6 ms | 22 ms | 4 ms | 21 ms | 2 ms | 3 ms | 11 ms | 35 ms | 40 ms | 42 ms | 10 ms | 26 ms | 390 ms | 296 ms | 129 ms | 28 ms | 428 ms | 416 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 6 ms | 22 ms | 4 ms | 21 ms | 2 ms | 3 ms | 11 ms | 35 ms | 40 ms | 42 ms | 10 ms | 26 ms | 390 ms | 296 ms | 129 ms | 28 ms | 428 ms | 416 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 1 | 0 | 0 | 1 | 2 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 123 ms ✅ | 146 ms ✅ | 133 ms ✅ | 145 ms ✅ | 148 ms ✅ | 159 ms ✅ | 146 ms ✅ | 151 ms ✅ | 200 ms ✅ | 166 ms ✅ | 144 ms ✅ | 202 ms ✅ | 224 ms ✅ | 189 ms ✅ | 178 ms ✅ | 175 ms ✅ | 186 ms ✅ | 270 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 131 ms ✅ | 184 ms ✅ | 140 ms ✅ | 197 ms ✅ | 140 ms ✅ | 157 ms ✅ | 165 ms ✅ | 188 ms ✅ | 194 ms ✅ | 200 ms ✅ | 237 ms ✅ | 260 ms ✅ | 250 ms ✅ | 245 ms ✅ | 290 ms ✅ | 216 ms ✅ | 221 ms ✅ | 398 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 204 ms ✅ | 230 ms ✅ | 214 ms ✅ | 239 ms ✅ | 211 ms ✅ | 208 ms ✅ | 268 ms ✅ | 225 ms ✅ | 303 ms ⚠️ | 258 ms ✅ | 243 ms ✅ | 347 ms ⚠️ | 389 ms ⚠️ | 431 ms ⚠️ | 343 ms ⚠️ | 287 ms ✅ | 314 ms ⚠️ | 339 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 184 ms ✅ | 223 ms ✅ | 200 ms ✅ | 245 ms ✅ | 190 ms ✅ | 216 ms ✅ | 242 ms ✅ | 228 ms ✅ | 306 ms ⚠️ | 260 ms ✅ | 211 ms ✅ | 305 ms ⚠️ | 343 ms ⚠️ | 413 ms ⚠️ | 321 ms ⚠️ | 270 ms ✅ | 354 ms ⚠️ | 372 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 550 ms ✅ | 634 ms ✅ | 480 ms ✅ | 615 ms ✅ | 579 ms ✅ | 580 ms ✅ | 483 ms ✅ | 511 ms ✅ | 638 ms ✅ | 630 ms ✅ | 491 ms ✅ | 533 ms ✅ | 551 ms ✅ | 491 ms ✅ | 741 ms ✅ | 504 ms ✅ | 547 ms ✅ | 570 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 387 ms ✅ | 322 ms ✅ | 440 ms ✅ | 479 ms ✅ | 308 ms ✅ | 457 ms ✅ | 599 ms ✅ | 825 ms ✅ | 516 ms ✅ | 484 ms ✅ | 843 ms ✅ | 721 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.28 x ✅ | 1.34 x ⚠️ | 1.25 x ✅ | 1.41 x ⚠️ | 1.29 x ✅ | 1.32 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 50 s | 54 s | 52 s | 54 s | 54 s | 50 s | 52 s | 51 s | 64 s | 57 s | 47 s | 60 s | 56 s | 49 s | 61 s | 54 s | 52 s | 57 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1208 ms ✅ | 1276 ms ✅ | 1233 ms ✅ | 1219 ms ✅ | 1222 ms ✅ | 1223 ms ✅ | 1284 ms ✅ | 1261 ms ✅ | 1307 ms ✅ | 1266 ms ✅ | 1236 ms ✅ | 1336 ms ✅ | 1301 ms ✅ | 1407 ms ✅ | 1310 ms ✅ | 1251 ms ✅ | 1308 ms ✅ | 1415 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1109 ms ✅ | 1146 ms ✅ | 1563 ms ✅ | 1641 ms ✅ | 1593 ms ✅ | 1580 ms ✅ | 1626 ms ✅ | 1580 ms ✅ | 1775 ms ✅ | 1630 ms ✅ | 1559 ms ✅ | 1829 ms ✅ | 1772 ms ✅ | 1806 ms ✅ | 1833 ms ✅ | 1646 ms ✅ | 1742 ms ✅ | 1854 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4664 ms ✅ | 4717 ms ✅ | 4635 ms ✅ | 4628 ms ✅ | 4665 ms ✅ | 4635 ms ✅ | 5248 ms ✅ | 5691 ms ✅ | 5826 ms ✅ | 5291 ms ✅ | 4689 ms ✅ | 6395 ms ✅ | 6892 ms ✅ | 7943 ms ✅ | 6955 ms ✅ | 5726 ms ✅ | 6746 ms ✅ | 8223 ms ✅ |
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
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 48 s ✅ | 55 s ✅ | 49 s ✅ | 55 s ✅ | 51 s ✅ | 52 s ✅ | 148 s ✅ | 147 s ✅ | 167 s ✅ | 155 s ✅ | 175 s ✅ | 194 s ⚠️ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.5 % core ✅ | 0.6 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.8 % core ✅ | 0.7 % core ✅ | 0.4 % core ✅ | 0.7 % core ✅ | 0.8 % core ✅ | 0.7 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 465 MiB ⚠️ | 350 MiB ⚠️ | 354 MiB ⚠️ | 406 MiB ⚠️ | 342 MiB ⚠️ | 387 MiB ⚠️ | 428 MiB ⚠️ | 367 MiB ⚠️ | 366 MiB ⚠️ | 378 MiB ⚠️ | 366 MiB ⚠️ | 357 MiB ⚠️ | 366 MiB ⚠️ | 350 MiB ⚠️ | 373 MiB ⚠️ | 342 MiB ⚠️ | 337 MiB ⚠️ | 356 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1081 MiB ✅ | 1001 MiB ✅ | 1018 MiB ✅ | 1045 MiB ✅ | 1047 MiB ✅ | 1050 MiB ✅ | 705 MiB ✅ | 712 MiB ✅ | 710 MiB ✅ | 696 MiB ✅ | 687 MiB ✅ | 737 MiB ✅ | 638 MiB ✅ | 636 MiB ✅ | 632 MiB ✅ | 659 MiB ✅ | 650 MiB ✅ | 625 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.3 s | 1.5 s | 1.3 s | 1.3 s | 1.4 s | 1.3 s | 0.5 s | 0.5 s | 0.5 s | 0.4 s | 0.5 s | 0.7 s | 0.4 s | 0.6 s | 0.5 s | 0.3 s | 0.5 s | 0.4 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.0 s | 1.1 s | 0.9 s | 1.1 s | 1.1 s | 1.0 s | 2.8 s | 2.6 s | 3.6 s | 3 s | 2.8 s | 4.2 s | 5.2 s | 5.6 s | 5.3 s | 4.8 s | 5.3 s | 5.6 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 145 MiB | 154 MiB | 154 MiB | 146 MiB | 147 MiB | 151 MiB | 192 MiB | 215 MiB | 194 MiB | 229 MiB | 214 MiB | 198 MiB | 216 MiB | 250 MiB | 221 MiB | 210 MiB | 225 MiB | 221 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 2 ⚠️ | 0 ✅ | 2 ⚠️ | 2 ⚠️ | 1 ⚠️ | 8 ❌ | 6 ❌ | 7 ❌ | 6 ❌ | 7 ❌ | 9 ❌ | 17 ❌ | 18 ❌ | 19 ❌ | 17 ❌ | 18 ❌ | 16 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 18 MiB | 18 MiB | 18 MiB | 17 MiB | 20 MiB | 39 MiB | 39 MiB | 39 MiB | 39 MiB | 39 MiB | 39 MiB | 63 MiB | 58 MiB | 62 MiB | 63 MiB | 58 MiB | 61 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 28070 | 28070 | 29414 | 29414 | 28742 | 26054 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 55 ms | 58 ms | 88 ms | 95 ms | 77 ms | 64 ms | 133 ms | 130 ms | 64 ms | 101 ms | 78 ms | 80 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.1 s | 2.4 s | 2.0 s | 2.6 s | 2.1 s | 2.2 s | 5.3 s | 5.8 s | 6.9 s | 6.2 s | 5.6 s | 7.8 s | 12 s | 11 s | 12 s | 10.0 s | 11 s | 13 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.4 s | 0.5 s | 0.3 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.3 s | 0.4 s | 0.4 s | 0.5 s | 0.6 s | 0.5 s | 0.5 s | 0.5 s | 0.4 s | 0.5 s | 0.6 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 134 MiB | 143 MiB | 141 MiB | 127 MiB | 145 MiB | 147 MiB | 131 MiB | 143 MiB | 132 MiB | 144 MiB | 131 MiB | 146 MiB | 133 MiB | 134 MiB | 144 MiB | 146 MiB | 143 MiB | 141 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | 295 ms | n/a | 298 ms | 283 ms | 284 ms | 459 ms | 359 ms | 525 ms | 468 ms | 497 ms | 506 ms | 455 ms | 549 ms | 485 ms | 496 ms | 484 ms | 594 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0.6 s | 0 s | 0.6 s | 0.6 s | 0.3 s | 2.7 s | 2.0 s | 2.9 s | 2.2 s | 2.6 s | 3.6 s | 6.6 s | 7.5 s | 7.5 s | 6.8 s | 7.5 s | 6.9 s |
