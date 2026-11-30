# Squeal performance scorecard

Squeal 0.1.673 vs 0.1.674 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2606 MiB/s · 2026-11-30T08:57:03.478Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 92 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 93 | 97 | 100 | 76 | 93 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.673-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.673-r2 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.673-r3 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.674-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 88 | 100 | 100 | 83 | 75 |
| ref@0.1.674-r2 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.674-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| size-l@0.1.673-r1 | 2000 | 1 | 0% | 0 | ✅ | 83 | 88 | 100 | 100 | 50 | 75 |
| size-l@0.1.673-r2 | 2000 | 1 | 0% | 0 | ✅ | 83 | 88 | 100 | 100 | 50 | 75 |
| size-l@0.1.673-r3 | 2000 | 1 | 0% | 0 | ✅ | 86 | 88 | 100 | 100 | 67 | 75 |
| size-l@0.1.674-r1 | 2000 | 1 | 0% | 0 | ✅ | 83 | 88 | 100 | 100 | 50 | 75 |
| size-l@0.1.674-r2 | 2000 | 1 | 0% | 0 | ✅ | 86 | 88 | 100 | 100 | 67 | 75 |
| size-l@0.1.674-r3 | 2000 | 1 | 0% | 0 | ✅ | 83 | 88 | 100 | 100 | 50 | 75 |
| wt-3@0.1.673-r1 | 500 | 3 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| wt-3@0.1.673-r2 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.673-r3 | 500 | 3 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| wt-3@0.1.674-r1 | 500 | 3 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| wt-3@0.1.674-r2 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.674-r3 | 500 | 3 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| load-50@0.1.673-r1 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.673-r2 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.673-r3 | 500 | 1 | 50% | 0 | ✅ | 94 | 100 | 88 | 100 | 83 | 100 |
| load-50@0.1.674-r1 | 500 | 1 | 50% | 0 | ✅ | 94 | 100 | 88 | 100 | 83 | 100 |
| load-50@0.1.674-r2 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.674-r3 | 500 | 1 | 50% | 0 | ✅ | 94 | 100 | 88 | 100 | 83 | 100 |

## 0.1.673 compared with 0.1.674 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.673 | 3 | ✅ | 96 (94–97) |  |  |  |  |  |  |
| ref | 0.1.674 | 3 | ✅ | 93 (89–97) | -3 noise | -4 | +0 | +0 | +0 | -8 |
| size-l | 0.1.673 | 3 | ✅ | 84 (83–86) |  |  |  |  |  |  |
| size-l | 0.1.674 | 3 | ✅ | 84 (83–86) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| wt-3 | 0.1.673 | 3 | ✅ | 96 (94–97) |  |  |  |  |  |  |
| wt-3 | 0.1.674 | 3 | ✅ | 96 (94–97) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| load-50 | 0.1.673 | 3 | ✅ | 93 (92–94) |  |  |  |  |  |  |
| load-50 | 0.1.674 | 3 | ✅ | 93 (92–94) | +1 noise | +4 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.673 | 0.1.674 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 37 ms (35–38) | 38 ms (37–40) | +4% noise |
| ref | Hook before each tool call (slowest 5%) | 62 ms (60–65) | 74 ms (58–97) | +19% noise |
| ref | Hook after each batch of tool calls (median) | 46 ms (44–47) | 46 ms (45–49) | +1% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 79 ms (74–88) | 77 ms (74–81) | -3% noise |
| ref | Hook before each tool call (slowest 1%) | 66 ms (63–72) | 138 ms (59–287) | +109% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 87 ms (81–95) | 83 ms (80–87) | -4% noise |
| ref | Hook write wait for the daemon main thread (longest) | 4 ms (1–10) | 7.7 ms (1–12) | +92% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 76 ms (73–80) | 74 ms (69–77) | -4% noise |
| ref | `squeal status` (slowest 5%) | 98 ms (94–102) | 97 ms (86–106) | -2% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1116 ms (1111–1123) | 1117 ms (1114–1119) | +0% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.1 % core (0.1–0.2) | 0.2 % core (0.1–0.2) | +35% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.7 s | 0.7 s (0.6–0.8) | +0% noise |
| ref | Daemon memory, peak | 394 MiB (379–420) | 391 MiB (370–414) | -1% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1083 MiB (1064–1109) | 1069 MiB (1053–1086) | -1% noise |
| ref | Store process memory, peak | 151 MiB (150–153) | 149 MiB (147–151) | -1% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0.3 (0–1) |  |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | n/a | 281 ms |  |
| ref | Logged lock holds, total | 0 s | 0.1 s (0–0.3) |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | +1% noise |
| ref | `squeal impact` memory, peak | 110 MiB (108–112) | 107 MiB (100–111) | -3% noise |
| size-l | Hook before each tool call (median) | 35 ms (33–36) | 37 ms (33–41) | +5% noise |
| size-l | Hook before each tool call (slowest 5%) | 43 ms (37–52) | 49 ms (39–57) | +15% noise |
| size-l | Hook after each batch of tool calls (median) | 54 ms (51–56) | 59 ms (51–72) | +9% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 140 ms (118–171) | 135 ms (120–152) | -3% noise |
| size-l | Hook before each tool call (slowest 1%) | 65 ms (39–116) | 85 ms (42–114) | +31% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 162 ms (140–191) | 202 ms (141–317) | +25% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 21 ms (2–60) | 16 ms (4–38) | -27% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 153 ms (146–158) | 162 ms (148–173) | +6% noise |
| size-l | `squeal status` (slowest 5%) | 154 ms (117–225) | 128 ms (119–133) | -17% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1180 ms (1170–1188) | 1184 ms (1160–1212) | +0% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.3 % core (0.1–0.3) | -23% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 1.6 s (1.5–1.8) | 1.6 s (1.5–1.8) | -2% noise |
| size-l | Daemon memory, peak | 605 MiB (584–627) | 600 MiB (541–639) | -1% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1404 MiB (1385–1424) | 1421 MiB (1377–1447) | +1% noise |
| size-l | Store process memory, peak | 256 MiB (237–269) | 255 MiB (235–265) | -1% noise |
| size-l | Store writes that held the lock over 250 ms | 1.7 (1–2) | 1.3 (1–2) | -20% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1296 ms (1201–1396) | 1289 ms (1213–1344) | -1% noise |
| size-l | Logged lock holds, total | 1.5 s (1.2–1.7) | 1.4 s (1.2–1.6) | -7% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.4–0.8) | 0.4 s (0.4–0.5) | -23% noise |
| size-l | `squeal impact` memory, peak | 229 MiB (209–246) | 224 MiB (222–228) | -2% noise |
| wt-3 | Hook before each tool call (median) | 37 ms (36–40) | 36 ms (35–36) | -4% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 62 ms (58–68) | 59 ms (57–61) | -5% noise |
| wt-3 | Hook after each batch of tool calls (median) | 53 ms (49–57) | 48 ms (47–50) | -10% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 78 ms (74–81) | 80 ms (75–89) | +3% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 74 ms (70–80) | 79 ms (72–88) | +6% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 95 ms (85–111) | 96 ms (88–110) | +1% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 3.7 ms (3–5) | 8 ms (6–10) | +118% |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 70 ms (68–71) | 71 ms (69–76) | +3% noise |
| wt-3 | `squeal status` (slowest 5%) | 115 ms (105–123) | 105 ms (99–108) | -9% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1117 ms (1116–1118) | 1116 ms (1114–1118) | -0% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core | 0.2 % core | -23% |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.2–0.5) | 0.2 s | -46% noise |
| wt-3 | Daemon memory, peak | 390 MiB (370–405) | 423 MiB (395–445) | +8% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 688 MiB (661–730) | 715 MiB (695–749) | +4% noise |
| wt-3 | Store process memory, peak | 198 MiB (196–199) | 210 MiB (206–213) | +6% |
| wt-3 | Store writes that held the lock over 250 ms | 0 | 0 |  |
| wt-3 | Logged lock holds, total | 0 s | 0 s |  |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -10% noise |
| wt-3 | `squeal impact` memory, peak | 113 MiB (109–114) | 121 MiB (119–122) | +7% |
| load-50 | Hook before each tool call (median) | 35 ms | 36 ms (34–37) | +1% noise |
| load-50 | Hook before each tool call (slowest 5%) | 61 ms (60–61) | 62 ms (61–63) | +2% noise |
| load-50 | Hook after each batch of tool calls (median) | 49 ms (47–50) | 48 ms (46–50) | -1% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 83 ms (78–87) | 79 ms (74–85) | -5% noise |
| load-50 | Hook before each tool call (slowest 1%) | 63 ms (62–64) | 67 ms (63–73) | +6% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 95 ms (90–106) | 85 ms (80–89) | -11% |
| load-50 | Hook write wait for the daemon main thread (longest) | 11 ms (3–15) | 3 ms (1–5) | -73% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 82 ms (73–95) | 73 ms (70–76) | -11% noise |
| load-50 | `squeal status` (slowest 5%) | 97 ms (93–101) | 96 ms (91–103) | -1% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1121 ms (1117–1126) | 1121 ms (1118–1125) | -0% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core | 0.2 % core | -0% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 0.7 s | 0.6 s | -4% |
| load-50 | Daemon memory, peak | 422 MiB (393–454) | 386 MiB (366–404) | -9% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1067 MiB (1060–1073) | 1051 MiB (1040–1060) | -2% noise |
| load-50 | Store process memory, peak | 158 MiB (153–165) | 154 MiB (151–159) | -3% noise |
| load-50 | Store writes that held the lock over 250 ms | 0 | 0 |  |
| load-50 | Logged lock holds, total | 0 s | 0 s |  |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -1% noise |
| load-50 | `squeal impact` memory, peak | 125 MiB (124–127) | 120 MiB (113–124) | -4% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 1 of 24 cells: ref@0.1.674-r1 97 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 13 of 24 cells: ref@0.1.673-r1 88 ms ⚠️, ref@0.1.674-r3 81 ms ⚠️, size-l@0.1.673-r1 171 ms ⚠️, size-l@0.1.673-r2 130 ms ⚠️, size-l@0.1.673-r3 118 ms ⚠️, size-l@0.1.674-r1 133 ms ⚠️, size-l@0.1.674-r2 152 ms ⚠️, size-l@0.1.674-r3 120 ms ⚠️, wt-3@0.1.673-r2 81 ms ⚠️, wt-3@0.1.674-r2 89 ms ⚠️, load-50@0.1.673-r1 84 ms ⚠️, load-50@0.1.673-r2 87 ms ⚠️, load-50@0.1.674-r2 85 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 6 of 24 cells: load-50@0.1.673-r1 1.36 x ⚠️, load-50@0.1.673-r2 1.34 x ⚠️, load-50@0.1.673-r3 1.33 x ⚠️, load-50@0.1.674-r1 1.32 x ⚠️, load-50@0.1.674-r2 1.31 x ⚠️, load-50@0.1.674-r3 1.33 x ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.673-r1 384 MiB ⚠️, ref@0.1.673-r2 379 MiB ⚠️, ref@0.1.673-r3 420 MiB ⚠️, ref@0.1.674-r1 389 MiB ⚠️, ref@0.1.674-r2 414 MiB ⚠️, ref@0.1.674-r3 370 MiB ⚠️, size-l@0.1.673-r1 605 MiB ❌, size-l@0.1.673-r2 627 MiB ❌, size-l@0.1.673-r3 584 MiB ⚠️, size-l@0.1.674-r1 639 MiB ❌, size-l@0.1.674-r2 541 MiB ⚠️, size-l@0.1.674-r3 618 MiB ❌, wt-3@0.1.673-r1 393 MiB ⚠️, wt-3@0.1.673-r2 405 MiB ⚠️, wt-3@0.1.673-r3 370 MiB ⚠️, wt-3@0.1.674-r1 445 MiB ⚠️, wt-3@0.1.674-r2 428 MiB ⚠️, wt-3@0.1.674-r3 395 MiB ⚠️, load-50@0.1.673-r1 454 MiB ⚠️, load-50@0.1.673-r2 420 MiB ⚠️, load-50@0.1.673-r3 393 MiB ⚠️, load-50@0.1.674-r1 389 MiB ⚠️, load-50@0.1.674-r2 404 MiB ⚠️, load-50@0.1.674-r3 366 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.673-r1 1402 MiB ⚠️, size-l@0.1.673-r2 1424 MiB ⚠️, size-l@0.1.673-r3 1385 MiB ⚠️, size-l@0.1.674-r1 1439 MiB ⚠️, size-l@0.1.674-r2 1447 MiB ⚠️, size-l@0.1.674-r3 1377 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 7 of 24 cells: ref@0.1.674-r1 1 ⚠️, size-l@0.1.673-r1 1 ⚠️, size-l@0.1.673-r2 2 ⚠️, size-l@0.1.673-r3 2 ⚠️, size-l@0.1.674-r1 1 ⚠️, size-l@0.1.674-r2 2 ⚠️, size-l@0.1.674-r3 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.673-r1: SHA-256 2558→2495 MiB/s, steal 0.0%
- ref@0.1.673-r2: SHA-256 2506→2500 MiB/s, steal 0.0%
- ref@0.1.673-r3: SHA-256 2509→2489 MiB/s, steal 0.0%
- ref@0.1.674-r1: SHA-256 2489→2510 MiB/s, steal 0.0%
- ref@0.1.674-r2: SHA-256 2524→2515 MiB/s, steal 0.0%
- ref@0.1.674-r3: SHA-256 2524→2600 MiB/s, steal 0.0%
- size-l@0.1.673-r1: SHA-256 2526→2512 MiB/s, steal 0.0%
- size-l@0.1.673-r2: SHA-256 2504→2443 MiB/s, steal 0.0%
- size-l@0.1.673-r3: SHA-256 2598→2503 MiB/s, steal 0.0%
- size-l@0.1.674-r1: SHA-256 2607→2512 MiB/s, steal 0.0%
- size-l@0.1.674-r2: SHA-256 2477→2553 MiB/s, steal 0.0%
- size-l@0.1.674-r3: SHA-256 2532→2603 MiB/s, steal 0.0%
- wt-3@0.1.673-r1: SHA-256 2521→2593 MiB/s, steal 0.0%
- wt-3@0.1.673-r2: SHA-256 2608→2583 MiB/s, steal 0.0%
- wt-3@0.1.673-r3: SHA-256 2568→2580 MiB/s, steal 0.0%
- wt-3@0.1.674-r1: SHA-256 2602→2589 MiB/s, steal 0.0%
- wt-3@0.1.674-r2: SHA-256 2595→2610 MiB/s, steal 0.0%
- wt-3@0.1.674-r3: SHA-256 2578→2575 MiB/s, steal 0.0%
- load-50@0.1.673-r1: SHA-256 2590→2598 MiB/s, steal 0.0%
- load-50@0.1.673-r2: SHA-256 2579→2579 MiB/s, steal 0.0%
- load-50@0.1.673-r3: SHA-256 2599→2615 MiB/s, steal 0.0%
- load-50@0.1.674-r1: SHA-256 2593→2583 MiB/s, steal 0.0%
- load-50@0.1.674-r2: SHA-256 2596→2604 MiB/s, steal 0.0%
- load-50@0.1.674-r3: SHA-256 2609→2601 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.673-r1 | ref@0.1.673-r2 | ref@0.1.673-r3 | ref@0.1.674-r1 | ref@0.1.674-r2 | ref@0.1.674-r3 | size-l@0.1.673-r1 | size-l@0.1.673-r2 | size-l@0.1.673-r3 | size-l@0.1.674-r1 | size-l@0.1.674-r2 | size-l@0.1.674-r3 | wt-3@0.1.673-r1 | wt-3@0.1.673-r2 | wt-3@0.1.673-r3 | wt-3@0.1.674-r1 | wt-3@0.1.674-r2 | wt-3@0.1.674-r3 | load-50@0.1.673-r1 | load-50@0.1.673-r2 | load-50@0.1.673-r3 | load-50@0.1.674-r1 | load-50@0.1.674-r2 | load-50@0.1.674-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 35 ms | 38 ms | 36 ms | 40 ms | 37 ms | 37 ms | 35 ms | 36 ms | 33 ms | 36 ms | 41 ms | 33 ms | 36 ms | 36 ms | 40 ms | 36 ms | 35 ms | 36 ms | 35 ms | 35 ms | 35 ms | 34 ms | 37 ms | 36 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 61 ms ✅ | 65 ms ✅ | 60 ms ✅ | 97 ms ⚠️ | 66 ms ✅ | 58 ms ✅ | 40 ms ✅ | 52 ms ✅ | 37 ms ✅ | 53 ms ✅ | 57 ms ✅ | 39 ms ✅ | 58 ms ✅ | 59 ms ✅ | 68 ms ✅ | 61 ms ✅ | 57 ms ✅ | 59 ms ✅ | 60 ms ✅ | 61 ms ✅ | 61 ms ✅ | 61 ms ✅ | 63 ms ✅ | 61 ms ✅ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 44 ms | 47 ms | 45 ms | 49 ms | 46 ms | 45 ms | 51 ms | 56 ms | 53 ms | 53 ms | 72 ms | 51 ms | 49 ms | 53 ms | 57 ms | 47 ms | 47 ms | 50 ms | 50 ms | 48 ms | 47 ms | 50 ms | 46 ms | 49 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 88 ms ⚠️ | 74 ms ✅ | 76 ms ✅ | 75 ms ✅ | 74 ms ✅ | 81 ms ⚠️ | 171 ms ⚠️ | 130 ms ⚠️ | 118 ms ⚠️ | 133 ms ⚠️ | 152 ms ⚠️ | 120 ms ⚠️ | 74 ms ✅ | 81 ms ⚠️ | 79 ms ✅ | 77 ms ✅ | 89 ms ⚠️ | 75 ms ✅ | 84 ms ⚠️ | 87 ms ⚠️ | 78 ms ✅ | 74 ms ✅ | 85 ms ⚠️ | 77 ms ✅ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 63 ms | 72 ms | 63 ms | 287 ms | 68 ms | 59 ms | 40 ms | 116 ms | 39 ms | 100 ms | 114 ms | 42 ms | 70 ms | 73 ms | 80 ms | 88 ms | 72 ms | 75 ms | 64 ms | 63 ms | 62 ms | 73 ms | 65 ms | 63 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 63 ms | 74 ms | 64 ms | 334 ms | 68 ms | 59 ms | 40 ms | 132 ms | 40 ms | 112 ms | 128 ms | 43 ms | 78 ms | 75 ms | 92 ms | 90 ms | 74 ms | 76 ms | 65 ms | 63 ms | 62 ms | 75 ms | 65 ms | 63 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 95 ms | 84 ms | 81 ms | 82 ms | 80 ms | 87 ms | 191 ms | 140 ms | 156 ms | 141 ms | 317 ms | 149 ms | 85 ms | 111 ms | 88 ms | 90 ms | 110 ms | 88 ms | 90 ms | 106 ms | 90 ms | 80 ms | 89 ms | 86 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 96 ms | 87 ms | 81 ms | 84 ms | 82 ms | 88 ms | 192 ms | 143 ms | 169 ms | 142 ms | 375 ms | 159 ms | 87 ms | 138 ms | 97 ms | 90 ms | 113 ms | 97 ms | 92 ms | 110 ms | 92 ms | 82 ms | 90 ms | 88 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 10 ms | 1 ms | 12 ms | 10 ms | 1 ms | 60 ms | 2 ms | 2 ms | 5 ms | 38 ms | 4 ms | 3 ms | 5 ms | 3 ms | 6 ms | 8 ms | 10 ms | 3 ms | 15 ms | 15 ms | 3 ms | 5 ms | 1 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 10 ms | 1 ms | 12 ms | 10 ms | 1 ms | 60 ms | 2 ms | 2 ms | 5 ms | 38 ms | 4 ms | 3 ms | 5 ms | 3 ms | 6 ms | 8 ms | 10 ms | 3 ms | 15 ms | 15 ms | 3 ms | 5 ms | 1 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 76 ms ✅ | 80 ms ✅ | 73 ms ✅ | 74 ms ✅ | 77 ms ✅ | 69 ms ✅ | 146 ms ✅ | 154 ms ✅ | 158 ms ✅ | 163 ms ✅ | 173 ms ✅ | 148 ms ✅ | 70 ms ✅ | 71 ms ✅ | 68 ms ✅ | 76 ms ✅ | 70 ms ✅ | 69 ms ✅ | 73 ms ✅ | 95 ms ✅ | 77 ms ✅ | 76 ms ✅ | 70 ms ✅ | 72 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 81 ms ✅ | 80 ms ✅ | 76 ms ✅ | 100 ms ✅ | 91 ms ✅ | 73 ms ✅ | 200 ms ✅ | 188 ms ✅ | 214 ms ✅ | 153 ms ✅ | 135 ms ✅ | 130 ms ✅ | 102 ms ✅ | 79 ms ✅ | 108 ms ✅ | 81 ms ✅ | 88 ms ✅ | 86 ms ✅ | 76 ms ✅ | 82 ms ✅ | 114 ms ✅ | 85 ms ✅ | 76 ms ✅ | 80 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 99 ms ✅ | 102 ms ✅ | 94 ms ✅ | 106 ms ✅ | 98 ms ✅ | 86 ms ✅ | 119 ms ✅ | 225 ms ✅ | 117 ms ✅ | 133 ms ✅ | 132 ms ✅ | 119 ms ✅ | 105 ms ✅ | 116 ms ✅ | 123 ms ✅ | 106 ms ✅ | 108 ms ✅ | 99 ms ✅ | 98 ms ✅ | 101 ms ✅ | 93 ms ✅ | 95 ms ✅ | 103 ms ✅ | 91 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 98 ms ✅ | 98 ms ✅ | 92 ms ✅ | 96 ms ✅ | 96 ms ✅ | 87 ms ✅ | 115 ms ✅ | 126 ms ✅ | 110 ms ✅ | 143 ms ✅ | 137 ms ✅ | 111 ms ✅ | 112 ms ✅ | 97 ms ✅ | 114 ms ✅ | 118 ms ✅ | 105 ms ✅ | 121 ms ✅ | 94 ms ✅ | 88 ms ✅ | 98 ms ✅ | 92 ms ✅ | 98 ms ✅ | 90 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 279 ms ✅ | 289 ms ✅ | 293 ms ✅ | 367 ms ✅ | 287 ms ✅ | 293 ms ✅ | 280 ms ✅ | 272 ms ✅ | 272 ms ✅ | 278 ms ✅ | 293 ms ✅ | 273 ms ✅ | 279 ms ✅ | 274 ms ✅ | 284 ms ✅ | 270 ms ✅ | 276 ms ✅ | 276 ms ✅ | 292 ms ✅ | 281 ms ✅ | 294 ms ✅ | 284 ms ✅ | 287 ms ✅ | 295 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 215 ms ✅ | 193 ms ✅ | 190 ms ✅ | 192 ms ✅ | 186 ms ✅ | 184 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.19 x ✅ | 1.26 x ✅ | 1.27 x ✅ | 1.28 x ✅ | 1.23 x ✅ | 1.21 x ✅ | 1.24 x ✅ | 1.23 x ✅ | 1.23 x ✅ | 1.23 x ✅ | 1.21 x ✅ | 1.21 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1.36 x ⚠️ | 1.34 x ⚠️ | 1.33 x ⚠️ | 1.32 x ⚠️ | 1.31 x ⚠️ | 1.33 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 35 s | 37 s | 37 s | 38 s | 36 s | 35 s | 135 s | 138 s | 133 s | 133 s | 141 s | 133 s | 35 s | 34 s | 34 s | 34 s | 34 s | 34 s | 45 s | 44 s | 44 s | 44 s | 43 s | 44 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1123 ms ✅ | 1114 ms ✅ | 1111 ms ✅ | 1118 ms ✅ | 1114 ms ✅ | 1119 ms ✅ | 1183 ms ✅ | 1188 ms ✅ | 1170 ms ✅ | 1180 ms ✅ | 1212 ms ✅ | 1160 ms ✅ | 1116 ms ✅ | 1117 ms ✅ | 1118 ms ✅ | 1118 ms ✅ | 1116 ms ✅ | 1114 ms ✅ | 1121 ms ✅ | 1126 ms ✅ | 1117 ms ✅ | 1119 ms ✅ | 1125 ms ✅ | 1118 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 918 ms ✅ | 1419 ms ✅ | 921 ms ✅ | 947 ms ✅ | 1419 ms ✅ | 1418 ms ✅ | 1503 ms ✅ | 1536 ms ✅ | 1511 ms ✅ | 1528 ms ✅ | 1569 ms ✅ | 1505 ms ✅ | 1404 ms ✅ | 1390 ms ✅ | 1412 ms ✅ | 1396 ms ✅ | 1394 ms ✅ | 1396 ms ✅ | 1442 ms ✅ | 1447 ms ✅ | 1448 ms ✅ | 1442 ms ✅ | 1436 ms ✅ | 1430 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3427 ms ✅ | 3435 ms ✅ | 3426 ms ✅ | 3459 ms ✅ | 3443 ms ✅ | 3422 ms ✅ | 3489 ms ✅ | 3514 ms ✅ | 3486 ms ✅ | 3494 ms ✅ | 3528 ms ✅ | 3483 ms ✅ | 3423 ms ✅ | 3423 ms ✅ | 3454 ms ✅ | 3433 ms ✅ | 3420 ms ✅ | 3427 ms ✅ | 3460 ms ✅ | 3460 ms ✅ | 3451 ms ✅ | 3453 ms ✅ | 3457 ms ✅ | 3459 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 35 s ✅ | 35 s ✅ | 34 s ✅ | 35 s ✅ | 35 s ✅ | 32 s ✅ | 134 s ✅ | 141 s ✅ | 134 s ✅ | 134 s ✅ | 138 s ✅ | 132 s ✅ | 88 s ✅ | 98 s ✅ | 98 s ✅ | 93 s ✅ | 96 s ✅ | 79 s ✅ | 46 s ✅ | 46 s ✅ | 46 s ✅ | 46 s ✅ | 46 s ✅ | 46 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.1 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 384 MiB ⚠️ | 379 MiB ⚠️ | 420 MiB ⚠️ | 389 MiB ⚠️ | 414 MiB ⚠️ | 370 MiB ⚠️ | 605 MiB ❌ | 627 MiB ❌ | 584 MiB ⚠️ | 639 MiB ❌ | 541 MiB ⚠️ | 618 MiB ❌ | 393 MiB ⚠️ | 405 MiB ⚠️ | 370 MiB ⚠️ | 445 MiB ⚠️ | 428 MiB ⚠️ | 395 MiB ⚠️ | 454 MiB ⚠️ | 420 MiB ⚠️ | 393 MiB ⚠️ | 389 MiB ⚠️ | 404 MiB ⚠️ | 366 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1075 MiB ✅ | 1064 MiB ✅ | 1109 MiB ✅ | 1068 MiB ✅ | 1086 MiB ✅ | 1053 MiB ✅ | 1402 MiB ⚠️ | 1424 MiB ⚠️ | 1385 MiB ⚠️ | 1439 MiB ⚠️ | 1447 MiB ⚠️ | 1377 MiB ⚠️ | 661 MiB ✅ | 730 MiB ✅ | 673 MiB ✅ | 749 MiB ✅ | 701 MiB ✅ | 695 MiB ✅ | 1060 MiB ✅ | 1073 MiB ✅ | 1069 MiB ✅ | 1051 MiB ✅ | 1060 MiB ✅ | 1040 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 0.7 s | 0.7 s | 0.8 s | 0.7 s | 0.6 s | 1.6 s | 1.8 s | 1.5 s | 1.6 s | 1.8 s | 1.5 s | 0.2 s | 0.4 s | 0.5 s | 0.2 s | 0.2 s | 0.2 s | 0.7 s | 0.7 s | 0.7 s | 0.6 s | 0.6 s | 0.6 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.6 s | 0.6 s | 0.5 s | 0.6 s | 0.6 s | 0.5 s | 1.6 s | 1.9 s | 1.6 s | 1.6 s | 2.1 s | 1.5 s | 1.3 s | 1.2 s | 1.4 s | 1.3 s | 1.2 s | 1.3 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 150 MiB | 153 MiB | 152 MiB | 147 MiB | 150 MiB | 151 MiB | 262 MiB | 269 MiB | 237 MiB | 265 MiB | 235 MiB | 264 MiB | 196 MiB | 199 MiB | 199 MiB | 213 MiB | 211 MiB | 206 MiB | 165 MiB | 153 MiB | 158 MiB | 151 MiB | 151 MiB | 159 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 1 ⚠️ | 2 ⚠️ | 2 ⚠️ | 1 ⚠️ | 2 ⚠️ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 19 MiB | 63 MiB | 56 MiB | 63 MiB | 63 MiB | 63 MiB | 63 MiB | 37 MiB | 39 MiB | 38 MiB | 38 MiB | 37 MiB | 39 MiB | 19 MiB | 20 MiB | 19 MiB | 20 MiB | 21 MiB | 17 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 39 ms | 29 ms | 28 ms | 26 ms | 26 ms | 28 ms | 3 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.0 s | 1.0 s | 1.0 s | 1.9 s | 1.1 s | 0.9 s | 3.5 s | 3.5 s | 3.3 s | 3.4 s | 3.8 s | 3.2 s | 2.7 s | 2.3 s | 2.5 s | 2.3 s | 2.2 s | 2.3 s | 1.2 s | 1.2 s | 1.3 s | 1.2 s | 1.2 s | 1.2 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.8 s | 0.4 s | 0.5 s | 0.4 s | 0.4 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 110 MiB | 112 MiB | 108 MiB | 111 MiB | 100 MiB | 110 MiB | 232 MiB | 246 MiB | 209 MiB | 228 MiB | 222 MiB | 223 MiB | 114 MiB | 109 MiB | 114 MiB | 120 MiB | 119 MiB | 122 MiB | 125 MiB | 127 MiB | 124 MiB | 124 MiB | 122 MiB | 113 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | 281 ms | n/a | n/a | 1201 ms | 1396 ms | 1291 ms | 1344 ms | 1311 ms | 1213 ms | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0.3 s | 0 s | 0 s | 1.2 s | 1.7 s | 1.6 s | 1.3 s | 1.6 s | 1.2 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s |
