# Squeal performance scorecard

Squeal 0.1.759 vs 0.1.761 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2053 MiB/s · 2026-12-05T23:41:27.514Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 86 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 81 | 96 | 100 | 76 | 76 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.759-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.759-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.759-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.761-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.761-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.761-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 88 | 100 | 100 | 83 | 75 |
| size-l@0.1.759-r1 | 2000 | 1 | 0% | 0 | ✅ | 75 | 75 | 100 | 100 | 50 | 50 |
| size-l@0.1.759-r2 | 2000 | 1 | 0% | 0 | ✅ | 75 | 75 | 100 | 100 | 50 | 50 |
| size-l@0.1.759-r3 | 2000 | 1 | 0% | 0 | ✅ | 78 | 88 | 100 | 100 | 50 | 50 |
| size-l@0.1.761-r1 | 2000 | 1 | 0% | 0 | ✅ | 76 | 75 | 88 | 100 | 67 | 50 |
| size-l@0.1.761-r2 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.761-r3 | 2000 | 1 | 0% | 0 | ✅ | 78 | 88 | 100 | 100 | 50 | 50 |
| wt-3@0.1.759-r1 | 500 | 3 | 0% | 0 | ✅ | 84 | 88 | 100 | 100 | 83 | 50 |
| wt-3@0.1.759-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.759-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.761-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.761-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.761-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| load-50@0.1.759-r1 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.759-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.759-r3 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.761-r1 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.761-r2 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.761-r3 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |

## 0.1.759 compared with 0.1.761 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.759 | 3 | ✅ | 93 (92–94) |  |  |  |  |  |  |
| ref | 0.1.761 | 3 | ✅ | 93 (89–94) | -1 noise | +4 | +0 | +0 | +0 | -8 |
| size-l | 0.1.759 | 3 | ✅ | 76 (75–78) |  |  |  |  |  |  |
| size-l | 0.1.761 | 3 | ✅ | 78 (76–81) | +2 noise | +4 | -4 | +0 | +11 | +0 |
| wt-3 | 0.1.759 | 3 | ✅ | 83 (82–84) |  |  |  |  |  |  |
| wt-3 | 0.1.761 | 3 | ✅ | 85 (82–87) | +3 noise | -4 | +0 | +0 | +0 | +17 |
| load-50 | 0.1.759 | 3 | ✅ | 89 (89–89) |  |  |  |  |  |  |
| load-50 | 0.1.761 | 3 | ✅ | 91 (89–92) | +2 noise | +8 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.759 | 0.1.761 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 46 ms (45–47) | 49 ms (46–53) | +6% noise |
| ref | Hook before each tool call (slowest 5%) | 79 ms (76–81) | 76 ms (74–80) | -4% noise |
| ref | Hook after each batch of tool calls (median) | 58 ms (57–59) | 60 ms (56–67) | +4% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 88 ms (81–92) | 92 ms (84–106) | +5% noise |
| ref | Hook before each tool call (slowest 1%) | 87 ms (83–91) | 87 ms (81–91) | +0% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 94 ms (85–100) | 276 ms (88–631) | +193% noise |
| ref | Hook write wait for the daemon main thread (longest) | 6 ms (1–16) | 1.3 ms (1–2) | -78% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 109 ms (91–140) | 113 ms (108–118) | +4% noise |
| ref | `squeal status` (slowest 5%) | 146 ms (131–166) | 134 ms (120–153) | -8% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1136 ms (1130–1142) | 1138 ms (1131–1143) | +0% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.4) | 0.3 % core | +5% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.8 s | 0.8 s (0.8–0.9) | +4% noise |
| ref | Daemon memory, peak | 414 MiB (406–423) | 449 MiB (411–507) | +8% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1054 MiB (1028–1068) | 1085 MiB (1059–1113) | +3% noise |
| ref | Store process memory, peak | 157 MiB (151–166) | 152 MiB (148–154) | -3% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0.3 (0–1) |  |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | n/a | 1413 ms |  |
| ref | Logged lock holds, total | 0 s | 0.5 s (0–1.4) |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.3 s (0.2–0.3) | +13% noise |
| ref | `squeal impact` memory, peak | 141 MiB (135–145) | 130 MiB (117–138) | -8% noise |
| size-l | Hook before each tool call (median) | 48 ms (45–52) | 48 ms (46–51) | +1% noise |
| size-l | Hook before each tool call (slowest 5%) | 81 ms (68–92) | 81 ms (73–97) | +0% noise |
| size-l | Hook after each batch of tool calls (median) | 69 ms (65–75) | 71 ms (69–73) | +2% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 183 ms (167–194) | 176 ms (161–191) | -4% noise |
| size-l | Hook before each tool call (slowest 1%) | 134 ms (123–143) | 149 ms (139–163) | +11% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 205 ms (176–225) | 183 ms (164–204) | -11% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 27 ms (6–54) | 3 ms (2–4) | -89% |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 221 ms (201–240) | 276 ms (182–403) | +25% noise |
| size-l | `squeal status` (slowest 5%) | 180 ms (158–204) | 170 ms (163–174) | -6% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1238 ms (1216–1255) | 1244 ms (1228–1259) | +1% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.7) | 0.6 % core (0.5–0.7) | +11% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 2.0 s (1.8–2.1) | 1.9 s (1.8–1.9) | -5% noise |
| size-l | Daemon memory, peak | 626 MiB (611–647) | 626 MiB (571–731) | +0% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1402 MiB (1353–1465) | 1394 MiB (1325–1480) | -1% noise |
| size-l | Store process memory, peak | 262 MiB (238–282) | 281 MiB (252–329) | +7% noise |
| size-l | Store writes that held the lock over 250 ms | 12 | 12 | +0% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1897 ms (1828–1985) | 1701 ms (1453–1908) | -10% noise |
| size-l | Logged lock holds, total | 5.5 s (5.2–5.8) | 5.2 s (4.8–5.4) | -6% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.7 s (0.5–1.0) | 0.6 s | -13% noise |
| size-l | `squeal impact` memory, peak | 239 MiB (233–244) | 237 MiB (232–246) | -1% noise |
| wt-3 | Hook before each tool call (median) | 48 ms (48–49) | 49 ms (47–51) | +2% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 82 ms (77–87) | 89 ms (84–94) | +8% noise |
| wt-3 | Hook after each batch of tool calls (median) | 63 ms (61–66) | 66 ms (59–71) | +4% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 107 ms (98–119) | 110 ms (107–117) | +3% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 100 ms (90–112) | 105 ms (95–111) | +5% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 138 ms (126–157) | 125 ms (121–130) | -9% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 2.7 ms (2–3) | 4.7 ms (3–8) | +75% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 108 ms (94–116) | 130 ms (111–159) | +20% noise |
| wt-3 | `squeal status` (slowest 5%) | 149 ms (144–151) | 160 ms (153–166) | +7% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1145 ms (1141–1150) | 1154 ms (1141–1167) | +1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.5) | 0.5 % core (0.3–0.6) | +25% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.5) | 0.2 s | -25% noise |
| wt-3 | Daemon memory, peak | 414 MiB (389–431) | 399 MiB (380–414) | -3% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 701 MiB (685–717) | 699 MiB (675–720) | -0% noise |
| wt-3 | Store process memory, peak | 204 MiB (203–205) | 200 MiB (198–203) | -2% |
| wt-3 | Store writes that held the lock over 250 ms | 4 | 3.7 (3–5) | -8% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 302 ms (289–326) | 300 ms (272–344) | -1% noise |
| wt-3 | Logged lock holds, total | 1.1 s | 1.1 s (0.8–1.6) | -4% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.3 s (0.2–0.3) | +5% noise |
| wt-3 | `squeal impact` memory, peak | 134 MiB (129–138) | 135 MiB (125–148) | +1% noise |
| load-50 | Hook before each tool call (median) | 51 ms (47–55) | 52 ms (51–53) | +2% noise |
| load-50 | Hook before each tool call (slowest 5%) | 82 ms (80–83) | 78 ms (74–85) | -4% noise |
| load-50 | Hook after each batch of tool calls (median) | 61 ms (60–63) | 65 ms (59–69) | +6% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 132 ms (131–134) | 120 ms (110–136) | -9% noise |
| load-50 | Hook before each tool call (slowest 1%) | 92 ms (84–97) | 81 ms (77–88) | -11% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 153 ms (135–163) | 137 ms (113–173) | -11% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 14 ms (1–23) | 6.7 ms (2–12) | -53% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 117 ms (111–122) | 111 ms (107–115) | -5% noise |
| load-50 | `squeal status` (slowest 5%) | 144 ms (141–148) | 152 ms (142–158) | +6% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1179 ms (1161–1188) | 1167 ms (1156–1177) | -1% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core | 0.4 % core | -8% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 0.8 s | 0.8 s | +0% noise |
| load-50 | Daemon memory, peak | 395 MiB (361–423) | 384 MiB (356–399) | -3% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1067 MiB (1059–1072) | 1054 MiB (1034–1064) | -1% noise |
| load-50 | Store process memory, peak | 153 MiB (149–155) | 150 MiB (147–155) | -2% noise |
| load-50 | Store writes that held the lock over 250 ms | 0 | 0 |  |
| load-50 | Logged lock holds, total | 0 s | 0 s |  |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.3 s | +6% noise |
| load-50 | `squeal impact` memory, peak | 134 MiB (129–139) | 133 MiB (129–136) | -0% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 13 of 24 cells: ref@0.1.759-r3 81 ms ⚠️, size-l@0.1.759-r1 83 ms ⚠️, size-l@0.1.759-r2 92 ms ⚠️, size-l@0.1.761-r1 97 ms ⚠️, wt-3@0.1.759-r2 87 ms ⚠️, wt-3@0.1.759-r3 83 ms ⚠️, wt-3@0.1.761-r1 88 ms ⚠️, wt-3@0.1.761-r2 94 ms ⚠️, wt-3@0.1.761-r3 84 ms ⚠️, load-50@0.1.759-r1 80 ms ⚠️, load-50@0.1.759-r2 83 ms ⚠️, load-50@0.1.759-r3 81 ms ⚠️, load-50@0.1.761-r3 85 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.759-r1 81 ms ⚠️, ref@0.1.759-r2 92 ms ⚠️, ref@0.1.759-r3 91 ms ⚠️, ref@0.1.761-r1 87 ms ⚠️, ref@0.1.761-r2 106 ms ⚠️, ref@0.1.761-r3 84 ms ⚠️, size-l@0.1.759-r1 167 ms ⚠️, size-l@0.1.759-r2 194 ms ⚠️, size-l@0.1.759-r3 187 ms ⚠️, size-l@0.1.761-r1 191 ms ⚠️, size-l@0.1.761-r2 177 ms ⚠️, size-l@0.1.761-r3 161 ms ⚠️, wt-3@0.1.759-r1 98 ms ⚠️, wt-3@0.1.759-r2 119 ms ⚠️, wt-3@0.1.759-r3 105 ms ⚠️, wt-3@0.1.761-r1 107 ms ⚠️, wt-3@0.1.761-r2 117 ms ⚠️, wt-3@0.1.761-r3 107 ms ⚠️, load-50@0.1.759-r1 134 ms ⚠️, load-50@0.1.759-r2 131 ms ⚠️, load-50@0.1.759-r3 131 ms ⚠️, load-50@0.1.761-r1 110 ms ⚠️, load-50@0.1.761-r2 113 ms ⚠️, load-50@0.1.761-r3 136 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 7 of 24 cells: size-l@0.1.761-r1 1.32 x ⚠️, load-50@0.1.759-r1 1.44 x ⚠️, load-50@0.1.759-r2 1.41 x ⚠️, load-50@0.1.759-r3 1.41 x ⚠️, load-50@0.1.761-r1 1.41 x ⚠️, load-50@0.1.761-r2 1.43 x ⚠️, load-50@0.1.761-r3 1.40 x ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.759-r1 406 MiB ⚠️, ref@0.1.759-r2 413 MiB ⚠️, ref@0.1.759-r3 423 MiB ⚠️, ref@0.1.761-r1 411 MiB ⚠️, ref@0.1.761-r2 429 MiB ⚠️, ref@0.1.761-r3 507 MiB ⚠️, size-l@0.1.759-r1 611 MiB ❌, size-l@0.1.759-r2 619 MiB ❌, size-l@0.1.759-r3 647 MiB ❌, size-l@0.1.761-r1 571 MiB ⚠️, size-l@0.1.761-r2 577 MiB ⚠️, size-l@0.1.761-r3 731 MiB ❌, wt-3@0.1.759-r1 422 MiB ⚠️, wt-3@0.1.759-r2 389 MiB ⚠️, wt-3@0.1.759-r3 431 MiB ⚠️, wt-3@0.1.761-r1 414 MiB ⚠️, wt-3@0.1.761-r2 380 MiB ⚠️, wt-3@0.1.761-r3 405 MiB ⚠️, load-50@0.1.759-r1 401 MiB ⚠️, load-50@0.1.759-r2 361 MiB ⚠️, load-50@0.1.759-r3 423 MiB ⚠️, load-50@0.1.761-r1 396 MiB ⚠️, load-50@0.1.761-r2 356 MiB ⚠️, load-50@0.1.761-r3 399 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.759-r1 1353 MiB ⚠️, size-l@0.1.759-r2 1389 MiB ⚠️, size-l@0.1.759-r3 1465 MiB ⚠️, size-l@0.1.761-r1 1325 MiB ⚠️, size-l@0.1.761-r2 1378 MiB ⚠️, size-l@0.1.761-r3 1480 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 13 of 24 cells: ref@0.1.761-r3 1 ⚠️, size-l@0.1.759-r1 12 ❌, size-l@0.1.759-r2 12 ❌, size-l@0.1.759-r3 12 ❌, size-l@0.1.761-r1 12 ❌, size-l@0.1.761-r2 12 ❌, size-l@0.1.761-r3 12 ❌, wt-3@0.1.759-r1 4 ❌, wt-3@0.1.759-r2 4 ❌, wt-3@0.1.759-r3 4 ❌, wt-3@0.1.761-r1 5 ❌, wt-3@0.1.761-r2 3 ⚠️, wt-3@0.1.761-r3 3 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.759-r1: SHA-256 2060→2008 MiB/s, steal 0.0%
- ref@0.1.759-r2: SHA-256 1968→1997 MiB/s, steal 0.0%
- ref@0.1.759-r3: SHA-256 1987→2041 MiB/s, steal 0.0%
- ref@0.1.761-r1: SHA-256 2031→2060 MiB/s, steal 0.0%
- ref@0.1.761-r2: SHA-256 2060→1964 MiB/s, steal 0.0%
- ref@0.1.761-r3: SHA-256 2036→2048 MiB/s, steal 0.0%
- size-l@0.1.759-r1: SHA-256 1964→1935 MiB/s, steal 0.0%
- size-l@0.1.759-r2: SHA-256 2006→1980 MiB/s, steal 0.0%
- size-l@0.1.759-r3: SHA-256 2031→2037 MiB/s, steal 0.0%
- size-l@0.1.761-r1: SHA-256 2049→1946 MiB/s, steal 0.0%
- size-l@0.1.761-r2: SHA-256 1982→2033 MiB/s, steal 0.0%
- size-l@0.1.761-r3: SHA-256 2011→2018 MiB/s, steal 0.0%
- wt-3@0.1.759-r1: SHA-256 2046→2033 MiB/s, steal 0.0%
- wt-3@0.1.759-r2: SHA-256 2041→1994 MiB/s, steal 0.0%
- wt-3@0.1.759-r3: SHA-256 2051→2052 MiB/s, steal 0.0%
- wt-3@0.1.761-r1: SHA-256 2041→1815 MiB/s, steal 0.0%
- wt-3@0.1.761-r2: SHA-256 1819→2009 MiB/s, steal 0.0%
- wt-3@0.1.761-r3: SHA-256 2040→2048 MiB/s, steal 0.0%
- load-50@0.1.759-r1: SHA-256 1997→2042 MiB/s, steal 0.0%
- load-50@0.1.759-r2: SHA-256 2051→2043 MiB/s, steal 0.0%
- load-50@0.1.759-r3: SHA-256 2054→2039 MiB/s, steal 0.0%
- load-50@0.1.761-r1: SHA-256 2046→2026 MiB/s, steal 0.0%
- load-50@0.1.761-r2: SHA-256 2055→2054 MiB/s, steal 0.0%
- load-50@0.1.761-r3: SHA-256 2044→2053 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.759-r1 | ref@0.1.759-r2 | ref@0.1.759-r3 | ref@0.1.761-r1 | ref@0.1.761-r2 | ref@0.1.761-r3 | size-l@0.1.759-r1 | size-l@0.1.759-r2 | size-l@0.1.759-r3 | size-l@0.1.761-r1 | size-l@0.1.761-r2 | size-l@0.1.761-r3 | wt-3@0.1.759-r1 | wt-3@0.1.759-r2 | wt-3@0.1.759-r3 | wt-3@0.1.761-r1 | wt-3@0.1.761-r2 | wt-3@0.1.761-r3 | load-50@0.1.759-r1 | load-50@0.1.759-r2 | load-50@0.1.759-r3 | load-50@0.1.761-r1 | load-50@0.1.761-r2 | load-50@0.1.761-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 47 ms | 46 ms | 45 ms | 46 ms | 53 ms | 46 ms | 45 ms | 52 ms | 46 ms | 51 ms | 47 ms | 46 ms | 48 ms | 48 ms | 49 ms | 48 ms | 51 ms | 47 ms | 50 ms | 55 ms | 47 ms | 51 ms | 51 ms | 53 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 80 ms ✅ | 76 ms ✅ | 81 ms ⚠️ | 74 ms ✅ | 80 ms ✅ | 74 ms ✅ | 83 ms ⚠️ | 92 ms ⚠️ | 68 ms ✅ | 97 ms ⚠️ | 74 ms ✅ | 73 ms ✅ | 77 ms ✅ | 87 ms ⚠️ | 83 ms ⚠️ | 88 ms ⚠️ | 94 ms ⚠️ | 84 ms ⚠️ | 80 ms ⚠️ | 83 ms ⚠️ | 81 ms ⚠️ | 76 ms ✅ | 74 ms ✅ | 85 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 57 ms | 59 ms | 57 ms | 57 ms | 67 ms | 56 ms | 65 ms | 75 ms | 68 ms | 73 ms | 72 ms | 69 ms | 66 ms | 64 ms | 61 ms | 66 ms | 71 ms | 59 ms | 60 ms | 63 ms | 61 ms | 69 ms | 66 ms | 59 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 81 ms ⚠️ | 92 ms ⚠️ | 91 ms ⚠️ | 87 ms ⚠️ | 106 ms ⚠️ | 84 ms ⚠️ | 167 ms ⚠️ | 194 ms ⚠️ | 187 ms ⚠️ | 191 ms ⚠️ | 177 ms ⚠️ | 161 ms ⚠️ | 98 ms ⚠️ | 119 ms ⚠️ | 105 ms ⚠️ | 107 ms ⚠️ | 117 ms ⚠️ | 107 ms ⚠️ | 134 ms ⚠️ | 131 ms ⚠️ | 131 ms ⚠️ | 110 ms ⚠️ | 113 ms ⚠️ | 136 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 86 ms | 91 ms | 83 ms | 81 ms | 91 ms | 89 ms | 143 ms | 137 ms | 123 ms | 146 ms | 163 ms | 139 ms | 90 ms | 112 ms | 100 ms | 109 ms | 111 ms | 95 ms | 84 ms | 93 ms | 97 ms | 77 ms | 78 ms | 88 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 88 ms | 94 ms | 84 ms | 83 ms | 94 ms | 92 ms | 158 ms | 148 ms | 136 ms | 158 ms | 185 ms | 156 ms | 98 ms | 122 ms | 109 ms | 110 ms | 115 ms | 96 ms | 85 ms | 96 ms | 101 ms | 77 ms | 80 ms | 89 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 85 ms | 100 ms | 97 ms | 88 ms | 109 ms | 631 ms | 176 ms | 212 ms | 225 ms | 204 ms | 180 ms | 164 ms | 157 ms | 126 ms | 131 ms | 121 ms | 130 ms | 125 ms | 163 ms | 135 ms | 161 ms | 113 ms | 124 ms | 173 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 86 ms | 102 ms | 98 ms | 88 ms | 109 ms | 822 ms | 178 ms | 216 ms | 239 ms | 207 ms | 180 ms | 165 ms | 280 ms | 133 ms | 138 ms | 141 ms | 143 ms | 132 ms | 172 ms | 136 ms | 167 ms | 114 ms | 128 ms | 182 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 1 ms | 16 ms | 1 ms | 2 ms | 1 ms | 20 ms | 6 ms | 54 ms | 4 ms | 2 ms | 3 ms | 3 ms | 2 ms | 3 ms | 8 ms | 3 ms | 3 ms | 23 ms | 19 ms | 1 ms | 12 ms | 6 ms | 2 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 1 ms | 16 ms | 1 ms | 2 ms | 1 ms | 20 ms | 6 ms | 54 ms | 4 ms | 2 ms | 3 ms | 3 ms | 2 ms | 3 ms | 8 ms | 3 ms | 3 ms | 23 ms | 19 ms | 1 ms | 12 ms | 6 ms | 2 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 91 ms ✅ | 140 ms ✅ | 96 ms ✅ | 112 ms ✅ | 118 ms ✅ | 108 ms ✅ | 221 ms ✅ | 240 ms ✅ | 201 ms ✅ | 403 ms ✅ | 242 ms ✅ | 182 ms ✅ | 113 ms ✅ | 116 ms ✅ | 94 ms ✅ | 119 ms ✅ | 159 ms ✅ | 111 ms ✅ | 119 ms ✅ | 122 ms ✅ | 111 ms ✅ | 112 ms ✅ | 107 ms ✅ | 115 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 97 ms ✅ | 111 ms ✅ | 94 ms ✅ | 103 ms ✅ | 131 ms ✅ | 104 ms ✅ | 300 ms ✅ | 225 ms ✅ | 241 ms ✅ | 214 ms ✅ | 197 ms ✅ | 203 ms ✅ | 144 ms ✅ | 115 ms ✅ | 290 ms ✅ | 167 ms ✅ | 403 ms ✅ | 404 ms ✅ | 108 ms ✅ | 101 ms ✅ | 121 ms ✅ | 141 ms ✅ | 160 ms ✅ | 148 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 131 ms ✅ | 166 ms ✅ | 140 ms ✅ | 128 ms ✅ | 153 ms ✅ | 120 ms ✅ | 177 ms ✅ | 204 ms ✅ | 158 ms ✅ | 174 ms ✅ | 173 ms ✅ | 163 ms ✅ | 151 ms ✅ | 151 ms ✅ | 144 ms ✅ | 160 ms ✅ | 153 ms ✅ | 166 ms ✅ | 141 ms ✅ | 143 ms ✅ | 148 ms ✅ | 158 ms ✅ | 142 ms ✅ | 155 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 118 ms ✅ | 146 ms ✅ | 142 ms ✅ | 123 ms ✅ | 138 ms ✅ | 128 ms ✅ | 162 ms ✅ | 203 ms ✅ | 158 ms ✅ | 214 ms ✅ | 163 ms ✅ | 159 ms ✅ | 134 ms ✅ | 172 ms ✅ | 147 ms ✅ | 147 ms ✅ | 157 ms ✅ | 161 ms ✅ | 127 ms ✅ | 130 ms ✅ | 138 ms ✅ | 156 ms ✅ | 130 ms ✅ | 137 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 362 ms ✅ | 508 ms ✅ | 369 ms ✅ | 433 ms ✅ | 388 ms ✅ | 459 ms ✅ | 431 ms ✅ | 381 ms ✅ | 398 ms ✅ | 455 ms ✅ | 453 ms ✅ | 384 ms ✅ | 574 ms ✅ | 437 ms ✅ | 445 ms ✅ | 390 ms ✅ | 511 ms ✅ | 403 ms ✅ | 340 ms ✅ | 384 ms ✅ | 417 ms ✅ | 386 ms ✅ | 436 ms ✅ | 397 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 277 ms ✅ | 295 ms ✅ | 280 ms ✅ | 289 ms ✅ | 335 ms ✅ | 279 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.20 x ✅ | 1.23 x ✅ | 1.23 x ✅ | 1.25 x ✅ | 1.30 x ✅ | 1.22 x ✅ | 1.23 x ✅ | 1.23 x ✅ | 1.25 x ✅ | 1.32 x ⚠️ | 1.24 x ✅ | 1.25 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1.44 x ⚠️ | 1.41 x ⚠️ | 1.41 x ⚠️ | 1.41 x ⚠️ | 1.43 x ⚠️ | 1.40 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 37 s | 42 s | 39 s | 39 s | 40 s | 38 s | 152 s | 155 s | 152 s | 164 s | 153 s | 154 s | 41 s | 40 s | 39 s | 40 s | 45 s | 39 s | 55 s | 53 s | 55 s | 55 s | 56 s | 53 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1130 ms ✅ | 1134 ms ✅ | 1142 ms ✅ | 1141 ms ✅ | 1143 ms ✅ | 1131 ms ✅ | 1216 ms ✅ | 1241 ms ✅ | 1255 ms ✅ | 1259 ms ✅ | 1245 ms ✅ | 1228 ms ✅ | 1143 ms ✅ | 1150 ms ✅ | 1141 ms ✅ | 1154 ms ✅ | 1167 ms ✅ | 1141 ms ✅ | 1186 ms ✅ | 1188 ms ✅ | 1161 ms ✅ | 1168 ms ✅ | 1177 ms ✅ | 1156 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1452 ms ✅ | 1502 ms ✅ | 984 ms ✅ | 1457 ms ✅ | 1485 ms ✅ | 1477 ms ✅ | 1610 ms ✅ | 2178 ms ✅ | 1606 ms ✅ | 2214 ms ✅ | 1610 ms ✅ | 1596 ms ✅ | 1458 ms ✅ | 1495 ms ✅ | 1468 ms ✅ | 1478 ms ✅ | 1488 ms ✅ | 1482 ms ✅ | 1511 ms ✅ | 1539 ms ✅ | 1496 ms ✅ | 1527 ms ✅ | 1512 ms ✅ | 1518 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3473 ms ✅ | 3527 ms ✅ | 3509 ms ✅ | 3496 ms ✅ | 3528 ms ✅ | 3516 ms ✅ | 3596 ms ✅ | 4639 ms ✅ | 3562 ms ✅ | 4683 ms ✅ | 4145 ms ✅ | 4156 ms ✅ | 3527 ms ✅ | 4525 ms ✅ | 4038 ms ✅ | 3516 ms ✅ | 4497 ms ✅ | 4037 ms ✅ | 4573 ms ✅ | 4556 ms ✅ | 4549 ms ✅ | 4573 ms ✅ | 4535 ms ✅ | 4542 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 38 s ✅ | 38 s ✅ | 37 s ✅ | 36 s ✅ | 39 s ✅ | 36 s ✅ | 158 s ✅ | 162 s ✅ | 151 s ✅ | 152 s ✅ | 152 s ✅ | 152 s ✅ | 107 s ✅ | 107 s ✅ | 109 s ✅ | 116 s ✅ | 110 s ✅ | 104 s ✅ | 82 s ✅ | 81 s ✅ | 66 s ✅ | 84 s ✅ | 82 s ✅ | 81 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 406 MiB ⚠️ | 413 MiB ⚠️ | 423 MiB ⚠️ | 411 MiB ⚠️ | 429 MiB ⚠️ | 507 MiB ⚠️ | 611 MiB ❌ | 619 MiB ❌ | 647 MiB ❌ | 571 MiB ⚠️ | 577 MiB ⚠️ | 731 MiB ❌ | 422 MiB ⚠️ | 389 MiB ⚠️ | 431 MiB ⚠️ | 414 MiB ⚠️ | 380 MiB ⚠️ | 405 MiB ⚠️ | 401 MiB ⚠️ | 361 MiB ⚠️ | 423 MiB ⚠️ | 396 MiB ⚠️ | 356 MiB ⚠️ | 399 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1066 MiB ✅ | 1068 MiB ✅ | 1028 MiB ✅ | 1081 MiB ✅ | 1059 MiB ✅ | 1113 MiB ✅ | 1353 MiB ⚠️ | 1389 MiB ⚠️ | 1465 MiB ⚠️ | 1325 MiB ⚠️ | 1378 MiB ⚠️ | 1480 MiB ⚠️ | 701 MiB ✅ | 685 MiB ✅ | 717 MiB ✅ | 704 MiB ✅ | 675 MiB ✅ | 720 MiB ✅ | 1059 MiB ✅ | 1068 MiB ✅ | 1072 MiB ✅ | 1064 MiB ✅ | 1034 MiB ✅ | 1064 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.9 s | 0.8 s | 1.8 s | 2.1 s | 2.0 s | 1.9 s | 1.9 s | 1.8 s | 0.2 s | 0.5 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.9 s | 0.8 s | 3.3 s | 3.1 s | 2.6 s | 3.0 s | 2.7 s | 2.6 s | 2.0 s | 2.0 s | 2.2 s | 2.0 s | 2.1 s | 2.0 s | 0.7 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.7 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 151 MiB | 166 MiB | 154 MiB | 148 MiB | 154 MiB | 153 MiB | 267 MiB | 282 MiB | 238 MiB | 252 MiB | 329 MiB | 264 MiB | 205 MiB | 203 MiB | 204 MiB | 203 MiB | 200 MiB | 198 MiB | 155 MiB | 155 MiB | 149 MiB | 148 MiB | 147 MiB | 155 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ⚠️ | 12 ❌ | 12 ❌ | 12 ❌ | 12 ❌ | 12 ❌ | 12 ❌ | 4 ❌ | 4 ❌ | 4 ❌ | 5 ❌ | 3 ⚠️ | 3 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 20 MiB | 18 MiB | 18 MiB | 19 MiB | 20 MiB | 63 MiB | 57 MiB | 58 MiB | 62 MiB | 73 MiB | 64 MiB | 37 MiB | 36 MiB | 43 MiB | 37 MiB | 38 MiB | 35 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms | 1 ms | 2 ms | 0 ms | 30 ms | 47 ms | 49 ms | 46 ms | 47 ms | 52 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms | 2 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.3 s | 1.4 s | 1.3 s | 1.3 s | 1.5 s | 2.8 s | 5.6 s | 5.3 s | 4.6 s | 6.9 s | 4.8 s | 4.8 s | 3.4 s | 3.6 s | 3.4 s | 3.6 s | 3.5 s | 3.5 s | 1.6 s | 1.6 s | 1.7 s | 1.6 s | 1.7 s | 1.6 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 3 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 1.0 s | 0.5 s | 0.5 s | 0.6 s | 0.6 s | 0.6 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.3 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 135 MiB | 145 MiB | 145 MiB | 136 MiB | 117 MiB | 138 MiB | 244 MiB | 240 MiB | 233 MiB | 246 MiB | 234 MiB | 232 MiB | 138 MiB | 129 MiB | 135 MiB | 125 MiB | 133 MiB | 148 MiB | 133 MiB | 139 MiB | 129 MiB | 136 MiB | 129 MiB | 135 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | 1413 ms | 1828 ms | 1985 ms | 1877 ms | 1743 ms | 1453 ms | 1908 ms | 292 ms | 289 ms | 326 ms | 344 ms | 272 ms | 284 ms | n/a | n/a | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 1.4 s | 5.2 s | 5.8 s | 5.3 s | 5.2 s | 4.8 s | 5.4 s | 1.1 s | 1.1 s | 1.1 s | 1.6 s | 0.8 s | 0.8 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s |
