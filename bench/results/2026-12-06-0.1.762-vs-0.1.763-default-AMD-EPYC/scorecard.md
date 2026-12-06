# Squeal performance scorecard

Squeal 0.1.762 vs 0.1.763 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2539 MiB/s · 2026-12-06T00:47:04.428Z

**Correctness: FAILED** in wt-3@0.1.762-r2 (hook.overTimeout 1); load-50@0.1.763-r3 (hook.overTimeout 1)

**Overall score: 80 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 68 | 91 | 95 | 76 | 71 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.762-r1 | 500 | 1 | 0% | 0 | ✅ | 82 | 75 | 88 | 90 | 83 | 75 |
| ref@0.1.762-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.762-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.763-r1 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ref@0.1.763-r2 | 500 | 1 | 0% | 0 | ✅ | 82 | 75 | 88 | 90 | 83 | 75 |
| ref@0.1.763-r3 | 500 | 1 | 0% | 0 | ✅ | 85 | 63 | 88 | 90 | 83 | 100 |
| size-l@0.1.762-r1 | 2000 | 1 | 0% | 0 | ✅ | 76 | 75 | 88 | 100 | 67 | 50 |
| size-l@0.1.762-r2 | 2000 | 1 | 0% | 0 | ✅ | 73 | 63 | 88 | 100 | 67 | 50 |
| size-l@0.1.762-r3 | 2000 | 1 | 0% | 0 | ✅ | 70 | 63 | 88 | 100 | 50 | 50 |
| size-l@0.1.763-r1 | 2000 | 1 | 0% | 0 | ✅ | 68 | 63 | 88 | 90 | 50 | 50 |
| size-l@0.1.763-r2 | 2000 | 1 | 0% | 0 | ✅ | 69 | 63 | 100 | 80 | 50 | 50 |
| size-l@0.1.763-r3 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 88 | 90 | 67 | 50 |
| wt-3@0.1.762-r1 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| wt-3@0.1.762-r2 | 500 | 3 | 0% | 0 | ❌ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-3@0.1.762-r3 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-3@0.1.763-r1 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| wt-3@0.1.763-r2 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| wt-3@0.1.763-r3 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| load-50@0.1.762-r1 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.762-r2 | 500 | 1 | 50% | 0 | ✅ | 85 | 88 | 88 | 90 | 83 | 75 |
| load-50@0.1.762-r3 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.763-r1 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.763-r2 | 500 | 1 | 50% | 0 | ✅ | 87 | 75 | 88 | 90 | 83 | 100 |
| load-50@0.1.763-r3 | 500 | 1 | 50% | 0 | ❌ | 71 | 63 | 88 | 90 | 67 | 50 |

## 0.1.762 compared with 0.1.763 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.762 | 3 | ✅ | 84 (82–87) |  |  |  |  |  |  |
| ref | 0.1.763 | 3 | ✅ | 83 (82–85) | -2 noise | -4 | +0 | -3 | +0 | +0 |
| size-l | 0.1.762 | 3 | ✅ | 73 (70–76) |  |  |  |  |  |  |
| size-l | 0.1.763 | 3 | ✅ | 69 (68–71) | -4 noise | -4 | +4 | -13 | -6 | +0 |
| wt-3 | 0.1.762 | 3 | ❌ | 79 (77–84) |  |  |  |  |  |  |
| wt-3 | 0.1.763 | 3 | ✅ | 82 (77–84) | +2 noise | +0 | +0 | +3 | +0 | +8 |
| load-50 | 0.1.762 | 3 | ✅ | 89 (85–92) |  |  |  |  |  |  |
| load-50 | 0.1.763 | 3 | ❌ | 83 (71–89) | -6 noise | -13 | +0 | -3 | -6 | -8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.762 | 0.1.763 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 46 ms (44–48) | 47 ms (46–48) | +1% noise |
| ref | Hook before each tool call (slowest 5%) | 101 ms (85–112) | 122 ms (113–133) | +20% |
| ref | Hook after each batch of tool calls (median) | 60 ms (53–68) | 60 ms (57–62) | -1% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 366 ms (97–855) | 601 ms (114–946) | +64% noise |
| ref | Hook before each tool call (slowest 1%) | 112 ms (111–113) | 130 ms (115–140) | +16% |
| ref | Hook after each batch of tool calls (slowest 1%) | 470 ms (112–958) | 839 ms (394–1069) | +79% noise |
| ref | Hook write wait for the daemon main thread (longest) | 406 ms (17–893) | 1216 ms (393–1874) | +199% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 1.3 (0–3) | 2 (1–3) | +50% noise |
| ref | Hook at session start (slowest) | 216 ms (135–268) | 246 ms (136–354) | +14% noise |
| ref | `squeal status` (slowest 5%) | 131 ms (117–153) | 141 ms (121–181) | +8% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1391 ms (1141–1884) | 1565 ms (1160–1921) | +13% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.3) | 0.3 % core (0.2–0.3) | -6% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.8–0.9) | 0.8 s | -5% noise |
| ref | Daemon memory, peak | 403 MiB (393–419) | 383 MiB (373–389) | -5% |
| ref | Daemon with its test runs, memory per worktree, peak | 1040 MiB (1030–1048) | 1040 MiB (1025–1053) | -0% noise |
| ref | Store process memory, peak | 159 MiB (151–167) | 154 MiB (149–160) | -3% noise |
| ref | Store writes that held the lock over 250 ms | 1.7 (0–3) | 1 (0–2) | -40% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 675 ms (461–888) | 352 ms (267–436) | -48% |
| ref | Logged lock holds, total | 0.7 s (0–1.2) | 0.3 s (0–0.8) | -54% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s (0.2–0.3) | +15% noise |
| ref | `squeal impact` memory, peak | 113 MiB (94–146) | 131 MiB (113–147) | +16% noise |
| size-l | Hook before each tool call (median) | 42 ms (40–44) | 51 ms (42–67) | +21% noise |
| size-l | Hook before each tool call (slowest 5%) | 120 ms (64–159) | 147 ms (138–152) | +22% noise |
| size-l | Hook after each batch of tool calls (median) | 63 ms (62–63) | 77 ms (62–105) | +22% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 288 ms (200–352) | 519 ms (292–703) | +80% noise |
| size-l | Hook before each tool call (slowest 1%) | 147 ms (125–179) | 177 ms (156–198) | +21% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 494 ms (450–516) | 758 ms (355–1055) | +53% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 400 ms (323–455) | 596 ms (202–927) | +49% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 1.3 (1–2) | 1.3 (0–2) | +0% noise |
| size-l | Hook at session start (slowest) | 229 ms (202–271) | 260 ms (230–301) | +13% noise |
| size-l | `squeal status` (slowest 5%) | 157 ms (145–170) | 211 ms (139–293) | +34% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1323 ms (1259–1368) | 1476 ms (1330–1613) | +12% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.6) | 0.5 % core (0.4–0.5) | +15% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 1.8 s (1.7–1.8) | 1.9 s (1.7–2.3) | +8% noise |
| size-l | Daemon memory, peak | 568 MiB (501–604) | 636 MiB (549–683) | +12% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1405 MiB (1375–1436) | 1415 MiB (1359–1465) | +1% noise |
| size-l | Store process memory, peak | 289 MiB (259–316) | 274 MiB (267–278) | -5% noise |
| size-l | Store writes that held the lock over 250 ms | 10 (10–11) | 11 (8–14) | +6% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1405 ms (1343–1447) | 1658 ms (1422–2067) | +18% noise |
| size-l | Logged lock holds, total | 4.0 s (3.8–4.4) | 4.9 s (3.2–6.9) | +21% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s | 0.5 s | -0% noise |
| size-l | `squeal impact` memory, peak | 228 MiB (227–230) | 225 MiB (224–227) | -1% noise |
| wt-3 | Hook before each tool call (median) | 48 ms (48–49) | 38 ms (36–41) | -21% |
| wt-3 | Hook before each tool call (slowest 5%) | 137 ms (110–154) | 110 ms (98–132) | -20% noise |
| wt-3 | Hook after each batch of tool calls (median) | 63 ms (57–70) | 50 ms (48–53) | -21% |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 613 ms (250–964) | 572 ms (486–658) | -7% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 175 ms (157–185) | 167 ms (120–212) | -4% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 1009 ms (579–1369) | 1035 ms (991–1061) | +3% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 1307 ms (831–1577) | 1271 ms (1146–1428) | -3% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 4.3 (2–6) | 6 (5–7) | +38% noise |
| wt-3 | Hook at session start (slowest) | 368 ms (184–640) | 196 ms (150–250) | -47% noise |
| wt-3 | `squeal status` (slowest 5%) | 155 ms (138–176) | 119 ms (113–128) | -23% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1247 ms (1155–1406) | 1341 ms (1137–1554) | +8% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.4) | 0.2 % core | -39% |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.3–0.5) | 0.4 s (0.2–0.5) | +2% noise |
| wt-3 | Daemon memory, peak | 354 MiB (335–375) | 372 MiB (343–393) | +5% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 735 MiB (711–752) | 685 MiB (663–715) | -7% noise |
| wt-3 | Store process memory, peak | 229 MiB (212–239) | 203 MiB (196–209) | -11% |
| wt-3 | Store writes that held the lock over 250 ms | 7.3 (2–16) | 2.7 (1–4) | -64% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 908 ms (258–2187) | 315 ms (251–410) | -65% noise |
| wt-3 | Logged lock holds, total | 3.2 s (0.5–8.1) | 0.8 s (0.3–1.1) | -75% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -20% noise |
| wt-3 | `squeal impact` memory, peak | 129 MiB (112–158) | 109 MiB (103–113) | -16% noise |
| load-50 | Hook before each tool call (median) | 38 ms (37–40) | 39 ms (38–39) | +1% noise |
| load-50 | Hook before each tool call (slowest 5%) | 124 ms (79–156) | 117 ms (82–136) | -5% noise |
| load-50 | Hook after each batch of tool calls (median) | 50 ms (46–57) | 52 ms (46–56) | +3% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 129 ms (76–231) | 188 ms (90–376) | +46% noise |
| load-50 | Hook before each tool call (slowest 1%) | 157 ms (124–198) | 140 ms (83–177) | -11% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 481 ms (307–796) | 813 ms (108–1600) | +69% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 545 ms (237–1044) | 3165 ms (2–8624) | +481% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0.7 (0–1) | 1 (0–2) | +50% noise |
| load-50 | Hook at session start (slowest) | 207 ms (143–292) | 214 ms (127–257) | +3% noise |
| load-50 | `squeal status` (slowest 5%) | 116 ms (111–121) | 128 ms (99–159) | +10% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1123 ms (1116–1133) | 1187 ms (1128–1291) | +6% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.2–0.3) | 0.9 % core (0.3–2.1) | +343% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 0.6 s | 0.7 s (0.6–0.7) | +8% noise |
| load-50 | Daemon memory, peak | 381 MiB (371–393) | 384 MiB (378–389) | +1% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1035 MiB (1013–1062) | 1075 MiB (1039–1115) | +4% noise |
| load-50 | Store process memory, peak | 151 MiB (149–156) | 153 MiB (147–164) | +1% noise |
| load-50 | Store writes that held the lock over 250 ms | 0.7 (0–2) | 6 (0–18) | +800% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 339 ms | 3299 ms | +873% |
| load-50 | Logged lock holds, total | 0.2 s (0–0.6) | 6.7 s (0–20) | +3049% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | +3% noise |
| load-50 | `squeal impact` memory, peak | 117 MiB (113–120) | 109 MiB (94–127) | -7% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 22 of 24 cells: ref@0.1.762-r1 85 ms ⚠️, ref@0.1.762-r2 112 ms ⚠️, ref@0.1.762-r3 107 ms ⚠️, ref@0.1.763-r1 113 ms ⚠️, ref@0.1.763-r2 119 ms ⚠️, ref@0.1.763-r3 133 ms ⚠️, size-l@0.1.762-r2 136 ms ⚠️, size-l@0.1.762-r3 159 ms ⚠️, size-l@0.1.763-r1 151 ms ⚠️, size-l@0.1.763-r2 138 ms ⚠️, size-l@0.1.763-r3 152 ms ⚠️, wt-3@0.1.762-r1 110 ms ⚠️, wt-3@0.1.762-r2 154 ms ⚠️, wt-3@0.1.762-r3 147 ms ⚠️, wt-3@0.1.763-r1 98 ms ⚠️, wt-3@0.1.763-r2 100 ms ⚠️, wt-3@0.1.763-r3 132 ms ⚠️, load-50@0.1.762-r2 136 ms ⚠️, load-50@0.1.762-r3 156 ms ⚠️, load-50@0.1.763-r1 82 ms ⚠️, load-50@0.1.763-r2 134 ms ⚠️, load-50@0.1.763-r3 136 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 22 of 24 cells: ref@0.1.762-r1 146 ms ⚠️, ref@0.1.762-r2 97 ms ⚠️, ref@0.1.762-r3 855 ms ❌, ref@0.1.763-r1 946 ms ❌, ref@0.1.763-r2 114 ms ⚠️, ref@0.1.763-r3 744 ms ❌, size-l@0.1.762-r1 200 ms ❌, size-l@0.1.762-r2 312 ms ❌, size-l@0.1.762-r3 352 ms ❌, size-l@0.1.763-r1 703 ms ❌, size-l@0.1.763-r2 561 ms ❌, size-l@0.1.763-r3 292 ms ❌, wt-3@0.1.762-r1 250 ms ❌, wt-3@0.1.762-r2 624 ms ❌, wt-3@0.1.762-r3 964 ms ❌, wt-3@0.1.763-r1 658 ms ❌, wt-3@0.1.763-r2 486 ms ❌, wt-3@0.1.763-r3 573 ms ❌, load-50@0.1.762-r1 231 ms ❌, load-50@0.1.763-r1 90 ms ⚠️, load-50@0.1.763-r2 98 ms ⚠️, load-50@0.1.763-r3 376 ms ❌
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 17 of 24 cells: ref@0.1.762-r1 1.36 x ⚠️, ref@0.1.762-r2 1.39 x ⚠️, ref@0.1.762-r3 1.74 x ⚠️, ref@0.1.763-r1 1.31 x ⚠️, ref@0.1.763-r2 1.40 x ⚠️, ref@0.1.763-r3 1.40 x ⚠️, size-l@0.1.762-r1 1.34 x ⚠️, size-l@0.1.762-r2 1.33 x ⚠️, size-l@0.1.762-r3 1.47 x ⚠️, size-l@0.1.763-r1 1.34 x ⚠️, size-l@0.1.763-r3 1.35 x ⚠️, load-50@0.1.762-r1 1.48 x ⚠️, load-50@0.1.762-r2 1.54 x ⚠️, load-50@0.1.762-r3 1.49 x ⚠️, load-50@0.1.763-r1 1.51 x ⚠️, load-50@0.1.763-r2 1.39 x ⚠️, load-50@0.1.763-r3 1.74 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 12 of 24 cells: ref@0.1.762-r1 10729 ms ⚠️, ref@0.1.763-r2 10499 ms ⚠️, ref@0.1.763-r3 10171 ms ⚠️, size-l@0.1.763-r1 11696 ms ⚠️, size-l@0.1.763-r2 21676 ms ⚠️, size-l@0.1.763-r3 10840 ms ⚠️, wt-3@0.1.762-r2 10454 ms ⚠️, wt-3@0.1.762-r3 10480 ms ⚠️, wt-3@0.1.763-r3 10487 ms ⚠️, load-50@0.1.762-r2 11031 ms ⚠️, load-50@0.1.763-r2 10060 ms ⚠️, load-50@0.1.763-r3 10626 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 1 of 24 cells: size-l@0.1.763-r2 188 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 24 cells: load-50@0.1.763-r3 2.1 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.762-r1 419 MiB ⚠️, ref@0.1.762-r2 397 MiB ⚠️, ref@0.1.762-r3 393 MiB ⚠️, ref@0.1.763-r1 373 MiB ⚠️, ref@0.1.763-r2 389 MiB ⚠️, ref@0.1.763-r3 386 MiB ⚠️, size-l@0.1.762-r1 598 MiB ⚠️, size-l@0.1.762-r2 501 MiB ⚠️, size-l@0.1.762-r3 604 MiB ❌, size-l@0.1.763-r1 676 MiB ❌, size-l@0.1.763-r2 683 MiB ❌, size-l@0.1.763-r3 549 MiB ⚠️, wt-3@0.1.762-r1 352 MiB ⚠️, wt-3@0.1.762-r2 335 MiB ⚠️, wt-3@0.1.762-r3 375 MiB ⚠️, wt-3@0.1.763-r1 379 MiB ⚠️, wt-3@0.1.763-r2 343 MiB ⚠️, wt-3@0.1.763-r3 393 MiB ⚠️, load-50@0.1.762-r1 371 MiB ⚠️, load-50@0.1.762-r2 393 MiB ⚠️, load-50@0.1.762-r3 380 MiB ⚠️, load-50@0.1.763-r1 386 MiB ⚠️, load-50@0.1.763-r2 389 MiB ⚠️, load-50@0.1.763-r3 378 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.762-r1 1436 MiB ⚠️, size-l@0.1.762-r2 1404 MiB ⚠️, size-l@0.1.762-r3 1375 MiB ⚠️, size-l@0.1.763-r1 1465 MiB ⚠️, size-l@0.1.763-r2 1421 MiB ⚠️, size-l@0.1.763-r3 1359 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 18 of 24 cells: ref@0.1.762-r1 3 ⚠️, ref@0.1.762-r2 2 ⚠️, ref@0.1.763-r1 1 ⚠️, ref@0.1.763-r2 2 ⚠️, size-l@0.1.762-r1 11 ❌, size-l@0.1.762-r2 10 ❌, size-l@0.1.762-r3 10 ❌, size-l@0.1.763-r1 11 ❌, size-l@0.1.763-r2 14 ❌, size-l@0.1.763-r3 8 ❌, wt-3@0.1.762-r1 2 ⚠️, wt-3@0.1.762-r2 16 ❌, wt-3@0.1.762-r3 4 ❌, wt-3@0.1.763-r1 3 ⚠️, wt-3@0.1.763-r2 1 ⚠️, wt-3@0.1.763-r3 4 ❌, load-50@0.1.762-r2 2 ⚠️, load-50@0.1.763-r3 18 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.762-r1: SHA-256 2470→2513 MiB/s, steal 0.6%
- ref@0.1.762-r2: SHA-256 2495→2541 MiB/s, steal 0.1%
- ref@0.1.762-r3: SHA-256 2550→2555 MiB/s, steal 1.0%
- ref@0.1.763-r1: SHA-256 2516→2430 MiB/s, steal 0.1%
- ref@0.1.763-r2: SHA-256 2445→2509 MiB/s, steal 0.2%
- ref@0.1.763-r3: SHA-256 2551→2498 MiB/s, steal 0.0%
- size-l@0.1.762-r1: SHA-256 2550→2536 MiB/s, steal 0.1%
- size-l@0.1.762-r2: SHA-256 2557→2457 MiB/s, steal 0.0%
- size-l@0.1.762-r3: SHA-256 2359→2526 MiB/s, steal 0.4%
- size-l@0.1.763-r1: SHA-256 2479→2536 MiB/s, steal 0.3%
- size-l@0.1.763-r2: SHA-256 2432→2523 MiB/s, steal 2.6%
- size-l@0.1.763-r3: SHA-256 2541→2331 MiB/s, steal 0.0%
- wt-3@0.1.762-r1: SHA-256 2528→2574 MiB/s, steal 0.5%
- wt-3@0.1.762-r2: SHA-256 2530→2356 MiB/s, steal 0.9%
- wt-3@0.1.762-r3: SHA-256 2377→2539 MiB/s, steal 0.1%
- wt-3@0.1.763-r1: SHA-256 2579→2579 MiB/s, steal 0.0%
- wt-3@0.1.763-r2: SHA-256 2575→2583 MiB/s, steal 0.0%
- wt-3@0.1.763-r3: SHA-256 2569→2492 MiB/s, steal 0.1%
- load-50@0.1.762-r1: SHA-256 2583→2581 MiB/s, steal 0.0%
- load-50@0.1.762-r2: SHA-256 2582→2557 MiB/s, steal 0.0%
- load-50@0.1.762-r3: SHA-256 2549→2568 MiB/s, steal 0.0%
- load-50@0.1.763-r1: SHA-256 2512→2582 MiB/s, steal 0.0%
- load-50@0.1.763-r2: SHA-256 2572→2548 MiB/s, steal 0.0%
- load-50@0.1.763-r3: SHA-256 2550→2535 MiB/s, steal 0.3%

## Every metric

| Metric | Healthy | Warn | ref@0.1.762-r1 | ref@0.1.762-r2 | ref@0.1.762-r3 | ref@0.1.763-r1 | ref@0.1.763-r2 | ref@0.1.763-r3 | size-l@0.1.762-r1 | size-l@0.1.762-r2 | size-l@0.1.762-r3 | size-l@0.1.763-r1 | size-l@0.1.763-r2 | size-l@0.1.763-r3 | wt-3@0.1.762-r1 | wt-3@0.1.762-r2 | wt-3@0.1.762-r3 | wt-3@0.1.763-r1 | wt-3@0.1.763-r2 | wt-3@0.1.763-r3 | load-50@0.1.762-r1 | load-50@0.1.762-r2 | load-50@0.1.762-r3 | load-50@0.1.763-r1 | load-50@0.1.763-r2 | load-50@0.1.763-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 48 ms | 46 ms | 44 ms | 48 ms | 46 ms | 47 ms | 42 ms | 40 ms | 44 ms | 43 ms | 67 ms | 42 ms | 48 ms | 48 ms | 49 ms | 37 ms | 36 ms | 41 ms | 40 ms | 37 ms | 38 ms | 39 ms | 38 ms | 38 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 85 ms ⚠️ | 112 ms ⚠️ | 107 ms ⚠️ | 113 ms ⚠️ | 119 ms ⚠️ | 133 ms ⚠️ | 64 ms ✅ | 136 ms ⚠️ | 159 ms ⚠️ | 151 ms ⚠️ | 138 ms ⚠️ | 152 ms ⚠️ | 110 ms ⚠️ | 154 ms ⚠️ | 147 ms ⚠️ | 98 ms ⚠️ | 100 ms ⚠️ | 132 ms ⚠️ | 79 ms ✅ | 136 ms ⚠️ | 156 ms ⚠️ | 82 ms ⚠️ | 134 ms ⚠️ | 136 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 60 ms | 68 ms | 53 ms | 62 ms | 61 ms | 57 ms | 62 ms | 63 ms | 63 ms | 63 ms | 105 ms | 62 ms | 70 ms | 63 ms | 57 ms | 49 ms | 48 ms | 53 ms | 57 ms | 46 ms | 48 ms | 56 ms | 46 ms | 54 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 146 ms ⚠️ | 97 ms ⚠️ | 855 ms ❌ | 946 ms ❌ | 114 ms ⚠️ | 744 ms ❌ | 200 ms ❌ | 312 ms ❌ | 352 ms ❌ | 703 ms ❌ | 561 ms ❌ | 292 ms ❌ | 250 ms ❌ | 624 ms ❌ | 964 ms ❌ | 658 ms ❌ | 486 ms ❌ | 573 ms ❌ | 231 ms ❌ | 79 ms ✅ | 76 ms ✅ | 90 ms ⚠️ | 98 ms ⚠️ | 376 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 111 ms | 112 ms | 113 ms | 115 ms | 136 ms | 140 ms | 125 ms | 137 ms | 179 ms | 198 ms | 156 ms | 177 ms | 157 ms | 185 ms | 183 ms | 169 ms | 120 ms | 212 ms | 124 ms | 150 ms | 198 ms | 83 ms | 177 ms | 160 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 117 ms | 112 ms | 114 ms | 115 ms | 141 ms | 142 ms | 140 ms | 137 ms | 184 ms | 210 ms | 160 ms | 183 ms | 161 ms | 192 ms | 215 ms | 221 ms | 124 ms | 249 ms | 135 ms | 153 ms | 209 ms | 83 ms | 188 ms | 165 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 340 ms | 112 ms | 958 ms | 1069 ms | 394 ms | 1055 ms | 516 ms | 515 ms | 450 ms | 1055 ms | 864 ms | 355 ms | 579 ms | 1369 ms | 1079 ms | 1053 ms | 991 ms | 1061 ms | 307 ms | 796 ms | 339 ms | 108 ms | 730 ms | 1600 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 404 ms | 116 ms | 982 ms | 1074 ms | 491 ms | 1066 ms | 624 ms | 566 ms | 460 ms | 1096 ms | 939 ms | 363 ms | 985 ms | 2323 ms | 1085 ms | 1055 ms | 1035 ms | 1077 ms | 314 ms | 1047 ms | 431 ms | 114 ms | 952 ms | 2016 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 309 ms | 17 ms | 893 ms | 1874 ms | 393 ms | 1380 ms | 455 ms | 422 ms | 323 ms | 927 ms | 659 ms | 202 ms | 831 ms | 1513 ms | 1577 ms | 1428 ms | 1146 ms | 1239 ms | 237 ms | 1044 ms | 353 ms | 2 ms | 869 ms | 8624 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 309 ms | 17 ms | 893 ms | 1874 ms | 393 ms | 1380 ms | 455 ms | 422 ms | 323 ms | 927 ms | 659 ms | 202 ms | 831 ms | 1513 ms | 1577 ms | 1428 ms | 1146 ms | 1239 ms | 237 ms | 1044 ms | 353 ms | 2 ms | 869 ms | 8624 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 1 | 0 | 3 | 3 | 1 | 2 | 1 | 1 | 2 | 2 | 2 | 0 | 2 | 5 | 6 | 6 | 5 | 7 | 0 | 1 | 1 | 0 | 1 | 2 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 268 ms ✅ | 244 ms ✅ | 135 ms ✅ | 247 ms ✅ | 354 ms ✅ | 136 ms ✅ | 214 ms ✅ | 202 ms ✅ | 271 ms ✅ | 230 ms ✅ | 301 ms ✅ | 247 ms ✅ | 184 ms ✅ | 640 ms ✅ | 281 ms ✅ | 150 ms ✅ | 189 ms ✅ | 250 ms ✅ | 184 ms ✅ | 143 ms ✅ | 292 ms ✅ | 257 ms ✅ | 257 ms ✅ | 127 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 102 ms ✅ | 93 ms ✅ | 88 ms ✅ | 120 ms ✅ | 197 ms ✅ | 105 ms ✅ | 172 ms ✅ | 205 ms ✅ | 187 ms ✅ | 387 ms ✅ | 166 ms ✅ | 203 ms ✅ | 80 ms ✅ | 215 ms ✅ | 236 ms ✅ | 187 ms ✅ | 86 ms ✅ | 97 ms ✅ | 86 ms ✅ | 102 ms ✅ | 103 ms ✅ | 79 ms ✅ | 136 ms ✅ | 128 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 153 ms ✅ | 122 ms ✅ | 117 ms ✅ | 181 ms ✅ | 121 ms ✅ | 121 ms ✅ | 145 ms ✅ | 170 ms ✅ | 157 ms ✅ | 200 ms ✅ | 293 ms ✅ | 139 ms ✅ | 151 ms ✅ | 176 ms ✅ | 138 ms ✅ | 113 ms ✅ | 128 ms ✅ | 117 ms ✅ | 121 ms ✅ | 111 ms ✅ | 115 ms ✅ | 159 ms ✅ | 99 ms ✅ | 125 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 147 ms ✅ | 110 ms ✅ | 108 ms ✅ | 176 ms ✅ | 137 ms ✅ | 118 ms ✅ | 143 ms ✅ | 139 ms ✅ | 154 ms ✅ | 180 ms ✅ | 238 ms ✅ | 139 ms ✅ | 141 ms ✅ | 168 ms ✅ | 142 ms ✅ | 111 ms ✅ | 104 ms ✅ | 122 ms ✅ | 111 ms ✅ | 118 ms ✅ | 102 ms ✅ | 124 ms ✅ | 102 ms ✅ | 117 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 976 ms ✅ | 876 ms ✅ | 1110 ms ✅ | 856 ms ✅ | 1308 ms ✅ | 1006 ms ✅ | 693 ms ✅ | 861 ms ✅ | 728 ms ✅ | 1260 ms ✅ | 1060 ms ✅ | 1245 ms ✅ | 961 ms ✅ | 675 ms ✅ | 1356 ms ✅ | 1558 ms ✅ | 717 ms ✅ | 897 ms ✅ | 835 ms ✅ | 802 ms ✅ | 1336 ms ✅ | 1097 ms ✅ | 589 ms ✅ | 1055 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 312 ms ✅ | 198 ms ✅ | 202 ms ✅ | 256 ms ✅ | 194 ms ✅ | 240 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.36 x ⚠️ | 1.39 x ⚠️ | 1.74 x ⚠️ | 1.31 x ⚠️ | 1.40 x ⚠️ | 1.40 x ⚠️ | 1.34 x ⚠️ | 1.33 x ⚠️ | 1.47 x ⚠️ | 1.34 x ⚠️ | 1.29 x ✅ | 1.35 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | 1.48 x ⚠️ | 1.54 x ⚠️ | 1.49 x ⚠️ | 1.51 x ⚠️ | 1.39 x ⚠️ | 1.74 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 47 s | 44 s | 53 s | 40 s | 48 s | 43 s | 164 s | 162 s | 175 s | 172 s | 169 s | 164 s | 48 s | 39 s | 43 s | 38 s | 37 s | 40 s | 49 s | 53 s | 52 s | 59 s | 49 s | 68 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1148 ms ✅ | 1141 ms ✅ | 1884 ms ✅ | 1921 ms ✅ | 1160 ms ✅ | 1613 ms ✅ | 1259 ms ✅ | 1341 ms ✅ | 1368 ms ✅ | 1613 ms ✅ | 1485 ms ✅ | 1330 ms ✅ | 1178 ms ✅ | 1155 ms ✅ | 1406 ms ✅ | 1331 ms ✅ | 1137 ms ✅ | 1554 ms ✅ | 1133 ms ✅ | 1116 ms ✅ | 1121 ms ✅ | 1142 ms ✅ | 1128 ms ✅ | 1291 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1989 ms ✅ | 1984 ms ✅ | 1455 ms ✅ | 1956 ms ✅ | 1973 ms ✅ | 1957 ms ✅ | 2070 ms ✅ | 2094 ms ✅ | 2617 ms ✅ | 2570 ms ✅ | 2304 ms ✅ | 2062 ms ✅ | 1033 ms ✅ | 1519 ms ✅ | 1447 ms ✅ | 1410 ms ✅ | 953 ms ✅ | 1423 ms ✅ | 1973 ms ✅ | 1934 ms ✅ | 1951 ms ✅ | 2029 ms ✅ | 1953 ms ✅ | 2024 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 10729 ms ⚠️ | 8051 ms ✅ | 8060 ms ✅ | 9505 ms ✅ | 10499 ms ⚠️ | 10171 ms ⚠️ | 9583 ms ✅ | 9589 ms ✅ | 9119 ms ✅ | 11696 ms ⚠️ | 21676 ms ⚠️ | 10840 ms ⚠️ | 9066 ms ✅ | 10454 ms ⚠️ | 10480 ms ⚠️ | 7999 ms ✅ | 9003 ms ✅ | 10487 ms ⚠️ | 7484 ms ✅ | 11031 ms ⚠️ | 9480 ms ✅ | 8052 ms ✅ | 10060 ms ⚠️ | 10626 ms ⚠️ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ❌ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ❌ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 42 s ✅ | 40 s ✅ | 40 s ✅ | 40 s ✅ | 41 s ✅ | 38 s ✅ | 170 s ✅ | 161 s ✅ | 163 s ✅ | 174 s ✅ | 188 s ⚠️ | 157 s ✅ | 112 s ✅ | 123 s ✅ | 104 s ✅ | 101 s ✅ | 102 s ✅ | 106 s ✅ | 78 s ✅ | 75 s ✅ | 75 s ✅ | 74 s ✅ | 76 s ✅ | 80 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 2.1 % core ⚠️ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 419 MiB ⚠️ | 397 MiB ⚠️ | 393 MiB ⚠️ | 373 MiB ⚠️ | 389 MiB ⚠️ | 386 MiB ⚠️ | 598 MiB ⚠️ | 501 MiB ⚠️ | 604 MiB ❌ | 676 MiB ❌ | 683 MiB ❌ | 549 MiB ⚠️ | 352 MiB ⚠️ | 335 MiB ⚠️ | 375 MiB ⚠️ | 379 MiB ⚠️ | 343 MiB ⚠️ | 393 MiB ⚠️ | 371 MiB ⚠️ | 393 MiB ⚠️ | 380 MiB ⚠️ | 386 MiB ⚠️ | 389 MiB ⚠️ | 378 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1048 MiB ✅ | 1030 MiB ✅ | 1043 MiB ✅ | 1025 MiB ✅ | 1042 MiB ✅ | 1053 MiB ✅ | 1436 MiB ⚠️ | 1404 MiB ⚠️ | 1375 MiB ⚠️ | 1465 MiB ⚠️ | 1421 MiB ⚠️ | 1359 MiB ⚠️ | 752 MiB ✅ | 741 MiB ✅ | 711 MiB ✅ | 663 MiB ✅ | 715 MiB ✅ | 676 MiB ✅ | 1062 MiB ✅ | 1013 MiB ✅ | 1030 MiB ✅ | 1115 MiB ✅ | 1039 MiB ✅ | 1073 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 1.8 s | 1.8 s | 1.7 s | 1.8 s | 2.3 s | 1.7 s | 0.3 s | 0.3 s | 0.5 s | 0.4 s | 0.2 s | 0.5 s | 0.6 s | 0.6 s | 0.6 s | 0.7 s | 0.6 s | 0.7 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.1 s | 0.9 s | 0.8 s | 0.9 s | 0.9 s | 0.9 s | 2.3 s | 2.3 s | 2.4 s | 2.4 s | 3.9 s | 2.3 s | 2.0 s | 2.7 s | 2.0 s | 1.5 s | 1.7 s | 1.7 s | 0.7 s | 0.6 s | 0.7 s | 0.7 s | 0.7 s | 0.8 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 160 MiB | 167 MiB | 151 MiB | 149 MiB | 152 MiB | 160 MiB | 316 MiB | 293 MiB | 259 MiB | 278 MiB | 277 MiB | 267 MiB | 212 MiB | 239 MiB | 235 MiB | 204 MiB | 209 MiB | 196 MiB | 149 MiB | 156 MiB | 149 MiB | 147 MiB | 148 MiB | 164 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 3 ⚠️ | 2 ⚠️ | 0 ✅ | 1 ⚠️ | 2 ⚠️ | 0 ✅ | 11 ❌ | 10 ❌ | 10 ❌ | 11 ❌ | 14 ❌ | 8 ❌ | 2 ⚠️ | 16 ❌ | 4 ❌ | 3 ⚠️ | 1 ⚠️ | 4 ❌ | 0 ✅ | 2 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 18 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 19 MiB | 18 MiB | 19 MiB | 19 MiB | 19 MiB | 63 MiB | 56 MiB | 56 MiB | 57 MiB | 56 MiB | 56 MiB | 42 MiB | 42 MiB | 39 MiB | 46 MiB | 36 MiB | 38 MiB | 18 MiB | 17 MiB | 17 MiB | 19 MiB | 17 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 1 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms | 1 ms | 1 ms | 317 ms | 2672 ms | 332 ms | 261 ms | 182 ms | 380 ms | 0 ms | 1 ms | 0 ms | 2 ms | 0 ms | 1 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 20 s | 18 s | 15 s | 16 s | 23 s | 18 s | 27 s | 26 s | 26 s | 34 s | 41 s | 27 s | 42 s | 66 s | 49 s | 35 s | 30 s | 48 s | 14 s | 19 s | 15 s | 14 s | 18 s | 71 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 146 MiB | 94 MiB | 99 MiB | 134 MiB | 147 MiB | 113 MiB | 227 MiB | 230 MiB | 227 MiB | 224 MiB | 224 MiB | 227 MiB | 117 MiB | 158 MiB | 112 MiB | 103 MiB | 113 MiB | 110 MiB | 113 MiB | 120 MiB | 118 MiB | 127 MiB | 94 MiB | 105 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 461 ms | 888 ms | n/a | 267 ms | 436 ms | n/a | 1426 ms | 1343 ms | 1447 ms | 1486 ms | 2067 ms | 1422 ms | 258 ms | 2187 ms | 280 ms | 410 ms | 251 ms | 283 ms | n/a | 339 ms | n/a | n/a | n/a | 3299 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 1.1 s | 1.2 s | 0 s | 0.3 s | 0.8 s | 0 s | 4.4 s | 3.8 s | 3.9 s | 4.4 s | 6.9 s | 3.2 s | 0.5 s | 8.1 s | 1.1 s | 1.1 s | 0.3 s | 1.1 s | 0 s | 0.6 s | 0 s | 0 s | 0 s | 20 s |
