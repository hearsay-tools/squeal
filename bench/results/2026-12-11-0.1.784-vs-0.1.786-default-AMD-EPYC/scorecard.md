# Squeal performance scorecard

Squeal 0.1.784 vs 0.1.786 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2287 MiB/s · 2026-12-11T04:44:49.438Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 80 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 71 | 88 | 97 | 78 | 69 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.784-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.784-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 63 | 75 | 100 | 83 | 100 |
| ref@0.1.784-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.786-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.786-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.786-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| size-l@0.1.784-r1 | 2000 | 1 | 0% | 0 | ✅ | 75 | 88 | 88 | 100 | 50 | 50 |
| size-l@0.1.784-r2 | 2000 | 1 | 0% | 0 | ✅ | 76 | 63 | 100 | 100 | 67 | 50 |
| size-l@0.1.784-r3 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.786-r1 | 2000 | 1 | 0% | 0 | ✅ | 76 | 75 | 88 | 100 | 67 | 50 |
| size-l@0.1.786-r2 | 2000 | 1 | 0% | 0 | ✅ | 78 | 88 | 88 | 100 | 67 | 50 |
| size-l@0.1.786-r3 | 2000 | 1 | 0% | 0 | ✅ | 79 | 88 | 100 | 90 | 67 | 50 |
| wt-3@0.1.784-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.784-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.784-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.786-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.786-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.786-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| load-50@0.1.784-r1 | 500 | 1 | 50% | 0 | ✅ | 74 | 50 | 63 | 100 | 83 | 75 |
| load-50@0.1.784-r2 | 500 | 1 | 50% | 0 | ✅ | 70 | 50 | 50 | 90 | 83 | 75 |
| load-50@0.1.784-r3 | 500 | 1 | 50% | 0 | ✅ | 72 | 50 | 63 | 90 | 83 | 75 |
| load-50@0.1.786-r1 | 500 | 1 | 50% | 0 | ✅ | 65 | 50 | 63 | 80 | 83 | 50 |
| load-50@0.1.786-r2 | 500 | 1 | 50% | 0 | ✅ | 69 | 50 | 63 | 90 | 67 | 75 |
| load-50@0.1.786-r3 | 500 | 1 | 50% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |

## 0.1.784 compared with 0.1.786 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.784 | 3 | ✅ | 88 (84–89) |  |  |  |  |  |  |
| ref | 0.1.786 | 3 | ✅ | 88 (87–89) | +0 noise | +4 | +13 | +0 | +0 | -17 |
| size-l | 0.1.784 | 3 | ✅ | 77 (75–81) |  |  |  |  |  |  |
| size-l | 0.1.786 | 3 | ✅ | 78 (76–79) | +0 noise | +4 | -4 | -3 | +6 | +0 |
| wt-3 | 0.1.784 | 3 | ✅ | 83 (82–87) |  |  |  |  |  |  |
| wt-3 | 0.1.786 | 3 | ✅ | 83 (82–87) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| load-50 | 0.1.784 | 3 | ✅ | 72 (70–74) |  |  |  |  |  |  |
| load-50 | 0.1.786 | 3 | ✅ | 75 (65–92) | +3 noise | +8 | +17 | -3 | -6 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.784 | 0.1.786 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 59 ms (53–72) | 65 ms (55–74) | +10% noise |
| ref | Hook before each tool call (slowest 5%) | 102 ms (91–122) | 107 ms (92–134) | +5% noise |
| ref | Hook after each batch of tool calls (median) | 81 ms (69–106) | 91 ms (78–103) | +12% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 146 ms (102–229) | 150 ms (117–193) | +2% noise |
| ref | Hook before each tool call (slowest 1%) | 116 ms (101–144) | 116 ms (93–152) | +0% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 163 ms (114–258) | 180 ms (125–208) | +10% noise |
| ref | Hook write wait for the daemon main thread (longest) | 10 ms (1–22) | 7.3 ms (1–15) | -27% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 123 ms (104–151) | 125 ms (110–155) | +2% noise |
| ref | `squeal status` (slowest 5%) | 225 ms (146–356) | 227 ms (185–278) | +1% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1213 ms (1160–1315) | 1209 ms (1177–1253) | -0% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.4) | 0.4 % core (0.2–0.5) | +37% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.1 s (0.9–1.6) | 1.2 s (1.0–1.4) | +4% noise |
| ref | Daemon memory, peak | 367 MiB (364–369) | 383 MiB (344–420) | +5% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1011 MiB (984–1030) | 1043 MiB (1023–1073) | +3% noise |
| ref | Store process memory, peak | 155 MiB (151–163) | 151 MiB (147–156) | -2% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 1 (0–2) |  |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | n/a | 266 ms (264–267) |  |
| ref | Logged lock holds, total | 0 s | 0.3 s (0–0.5) |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.3 s | +3% noise |
| ref | `squeal impact` memory, peak | 126 MiB (120–134) | 126 MiB (121–131) | -0% noise |
| size-l | Hook before each tool call (median) | 51 ms (47–53) | 55 ms (53–58) | +7% noise |
| size-l | Hook before each tool call (slowest 5%) | 84 ms (76–99) | 76 ms (75–77) | -10% noise |
| size-l | Hook after each batch of tool calls (median) | 82 ms (76–86) | 86 ms (82–89) | +6% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 233 ms (195–305) | 205 ms (192–223) | -12% noise |
| size-l | Hook before each tool call (slowest 1%) | 165 ms (152–188) | 154 ms (151–156) | -7% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 246 ms (206–321) | 226 ms (210–235) | -8% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 25 ms (4–47) | 2.7 ms (2–3) | -89% |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 231 ms (194–292) | 214 ms (192–240) | -8% noise |
| size-l | `squeal status` (slowest 5%) | 230 ms (198–247) | 233 ms (216–261) | +1% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1292 ms (1243–1367) | 1258 ms (1253–1262) | -3% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.4–0.5) | 0.5 % core (0.4–0.6) | +24% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 2.0 s (1.8–2.4) | 2.2 s (2.0–2.3) | +5% noise |
| size-l | Daemon memory, peak | 622 MiB (562–719) | 588 MiB (581–595) | -5% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1458 MiB (1332–1555) | 1379 MiB (1338–1402) | -5% noise |
| size-l | Store process memory, peak | 260 MiB (229–281) | 242 MiB (232–254) | -7% noise |
| size-l | Store writes that held the lock over 250 ms | 13 | 14 (13–16) | +8% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 2082 ms (1913–2258) | 1998 ms (1985–2017) | -4% noise |
| size-l | Logged lock holds, total | 5.7 s (5.5–5.8) | 6.0 s (5.7–6.4) | +6% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.6 s | 0.7 s (0.6–0.9) | +14% noise |
| size-l | `squeal impact` memory, peak | 232 MiB (224–237) | 230 MiB (220–238) | -1% noise |
| wt-3 | Hook before each tool call (median) | 55 ms (52–59) | 54 ms (49–57) | -2% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 111 ms (92–139) | 95 ms (87–101) | -14% noise |
| wt-3 | Hook after each batch of tool calls (median) | 80 ms (73–94) | 78 ms (68–84) | -3% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 147 ms (119–178) | 135 ms (112–164) | -8% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 135 ms (107–161) | 119 ms (111–133) | -12% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 178 ms (136–208) | 152 ms (131–183) | -15% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 13 ms (2–26) | 23 ms (4–37) | +77% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 106 ms (99–114) | 106 ms (90–124) | -0% noise |
| wt-3 | `squeal status` (slowest 5%) | 193 ms (163–238) | 183 ms (162–217) | -5% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1180 ms (1164–1208) | 1173 ms (1163–1181) | -1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.5) | 0.3 % core (0.3–0.4) | -14% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.4) | 0.3 s (0.2–0.3) | -5% noise |
| wt-3 | Daemon memory, peak | 417 MiB (406–434) | 413 MiB (412–414) | -1% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 690 MiB (659–715) | 699 MiB (685–713) | +1% noise |
| wt-3 | Store process memory, peak | 202 MiB (196–211) | 210 MiB (208–212) | +4% noise |
| wt-3 | Store writes that held the lock over 250 ms | 4.7 (3–6) | 3.3 (1–5) | -29% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 330 ms (267–384) | 314 ms (260–349) | -5% noise |
| wt-3 | Logged lock holds, total | 1.4 s (0.9–1.9) | 1.0 s (0.3–1.5) | -27% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.3 s (0.2–0.4) | +10% noise |
| wt-3 | `squeal impact` memory, peak | 129 MiB (124–134) | 134 MiB (129–146) | +4% noise |
| load-50 | Hook before each tool call (median) | 115 ms (93–153) | 117 ms (62–146) | +2% noise |
| load-50 | Hook before each tool call (slowest 5%) | 251 ms (235–264) | 196 ms (99–252) | -22% noise |
| load-50 | Hook after each batch of tool calls (median) | 173 ms (130–211) | 198 ms (87–276) | +14% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 365 ms (344–386) | 402 ms (183–538) | +10% noise |
| load-50 | Hook before each tool call (slowest 1%) | 335 ms (252–452) | 225 ms (144–281) | -33% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 434 ms (382–513) | 460 ms (251–597) | +6% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 105 ms (27–261) | 35 ms (3–60) | -66% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 0 | -100% noise |
| load-50 | Hook at session start (slowest) | 297 ms (284–314) | 311 ms (113–469) | +5% noise |
| load-50 | `squeal status` (slowest 5%) | 439 ms (397–511) | 420 ms (188–576) | -4% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1574 ms (1338–2028) | 2016 ms (1233–3008) | +28% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.7) | 0.8 % core (0.3–1.4) | +58% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 1.9 s (1.6–2.4) | 1.8 s (1.0–2.3) | -9% noise |
| load-50 | Daemon memory, peak | 387 MiB (349–431) | 413 MiB (385–449) | +7% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1022 MiB (999–1036) | 1026 MiB (1003–1054) | +0% noise |
| load-50 | Store process memory, peak | 146 MiB (142–149) | 149 MiB (143–153) | +2% noise |
| load-50 | Store writes that held the lock over 250 ms | 3 | 1.7 (0–4) | -44% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 434 ms (388–495) | 341 ms (295–387) | -21% |
| load-50 | Logged lock holds, total | 1.1 s (1.0–1.2) | 0.5 s (0–1.3) | -51% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.3–0.4) | 0.4 s (0.3–0.5) | +25% noise |
| load-50 | `squeal impact` memory, peak | 127 MiB (123–131) | 129 MiB (122–134) | +2% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 19 of 24 cells: ref@0.1.784-r1 91 ms ⚠️, ref@0.1.784-r2 122 ms ⚠️, ref@0.1.784-r3 93 ms ⚠️, ref@0.1.786-r1 134 ms ⚠️, ref@0.1.786-r2 92 ms ⚠️, ref@0.1.786-r3 94 ms ⚠️, size-l@0.1.784-r2 99 ms ⚠️, wt-3@0.1.784-r1 101 ms ⚠️, wt-3@0.1.784-r2 92 ms ⚠️, wt-3@0.1.784-r3 139 ms ⚠️, wt-3@0.1.786-r1 87 ms ⚠️, wt-3@0.1.786-r2 101 ms ⚠️, wt-3@0.1.786-r3 97 ms ⚠️, load-50@0.1.784-r1 235 ms ❌, load-50@0.1.784-r2 253 ms ❌, load-50@0.1.784-r3 264 ms ❌, load-50@0.1.786-r1 252 ms ❌, load-50@0.1.786-r2 238 ms ❌, load-50@0.1.786-r3 99 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.784-r1 107 ms ⚠️, ref@0.1.784-r2 229 ms ❌, ref@0.1.784-r3 102 ms ⚠️, ref@0.1.786-r1 193 ms ⚠️, ref@0.1.786-r2 117 ms ⚠️, ref@0.1.786-r3 139 ms ⚠️, size-l@0.1.784-r1 195 ms ⚠️, size-l@0.1.784-r2 305 ms ❌, size-l@0.1.784-r3 200 ms ⚠️, size-l@0.1.786-r1 223 ms ❌, size-l@0.1.786-r2 192 ms ⚠️, size-l@0.1.786-r3 198 ms ⚠️, wt-3@0.1.784-r1 143 ms ⚠️, wt-3@0.1.784-r2 119 ms ⚠️, wt-3@0.1.784-r3 178 ms ⚠️, wt-3@0.1.786-r1 112 ms ⚠️, wt-3@0.1.786-r2 164 ms ⚠️, wt-3@0.1.786-r3 129 ms ⚠️, load-50@0.1.784-r1 366 ms ❌, load-50@0.1.784-r2 386 ms ❌, load-50@0.1.784-r3 344 ms ❌, load-50@0.1.786-r1 538 ms ❌, load-50@0.1.786-r2 485 ms ❌, load-50@0.1.786-r3 183 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 6 of 24 cells: ref@0.1.784-r2 356 ms ⚠️, load-50@0.1.784-r1 397 ms ⚠️, load-50@0.1.784-r2 409 ms ⚠️, load-50@0.1.784-r3 511 ms ⚠️, load-50@0.1.786-r1 576 ms ⚠️, load-50@0.1.786-r2 496 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 5 of 24 cells: load-50@0.1.784-r1 321 ms ⚠️, load-50@0.1.784-r2 303 ms ⚠️, load-50@0.1.784-r3 437 ms ⚠️, load-50@0.1.786-r1 485 ms ⚠️, load-50@0.1.786-r2 336 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 12 of 24 cells: ref@0.1.784-r1 1.48 x ⚠️, ref@0.1.784-r2 1.32 x ⚠️, ref@0.1.784-r3 1.34 x ⚠️, ref@0.1.786-r2 1.31 x ⚠️, size-l@0.1.784-r1 1.32 x ⚠️, size-l@0.1.786-r1 1.61 x ⚠️, size-l@0.1.786-r2 1.31 x ⚠️, load-50@0.1.784-r1 1.53 x ⚠️, load-50@0.1.784-r2 2.76 x ❌, load-50@0.1.784-r3 1.68 x ⚠️, load-50@0.1.786-r1 1.64 x ⚠️, load-50@0.1.786-r2 1.81 x ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 1 of 24 cells: load-50@0.1.786-r1 3008 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 1 of 24 cells: load-50@0.1.784-r3 3210 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 3 of 24 cells: load-50@0.1.784-r2 10848 ms ⚠️, load-50@0.1.786-r1 10952 ms ⚠️, load-50@0.1.786-r2 11132 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 1 of 24 cells: size-l@0.1.786-r3 184 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 24 cells: load-50@0.1.786-r2 1.4 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.784-r1 367 MiB ⚠️, ref@0.1.784-r2 364 MiB ⚠️, ref@0.1.784-r3 369 MiB ⚠️, ref@0.1.786-r1 420 MiB ⚠️, ref@0.1.786-r2 344 MiB ⚠️, ref@0.1.786-r3 386 MiB ⚠️, size-l@0.1.784-r1 719 MiB ❌, size-l@0.1.784-r2 583 MiB ⚠️, size-l@0.1.784-r3 562 MiB ⚠️, size-l@0.1.786-r1 581 MiB ⚠️, size-l@0.1.786-r2 588 MiB ⚠️, size-l@0.1.786-r3 595 MiB ⚠️, wt-3@0.1.784-r1 406 MiB ⚠️, wt-3@0.1.784-r2 412 MiB ⚠️, wt-3@0.1.784-r3 434 MiB ⚠️, wt-3@0.1.786-r1 413 MiB ⚠️, wt-3@0.1.786-r2 414 MiB ⚠️, wt-3@0.1.786-r3 412 MiB ⚠️, load-50@0.1.784-r1 349 MiB ⚠️, load-50@0.1.784-r2 431 MiB ⚠️, load-50@0.1.784-r3 382 MiB ⚠️, load-50@0.1.786-r1 406 MiB ⚠️, load-50@0.1.786-r2 449 MiB ⚠️, load-50@0.1.786-r3 385 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.784-r1 1555 MiB ⚠️, size-l@0.1.784-r2 1485 MiB ⚠️, size-l@0.1.784-r3 1332 MiB ⚠️, size-l@0.1.786-r1 1338 MiB ⚠️, size-l@0.1.786-r2 1402 MiB ⚠️, size-l@0.1.786-r3 1398 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 19 of 24 cells: ref@0.1.786-r1 1 ⚠️, ref@0.1.786-r3 2 ⚠️, size-l@0.1.784-r1 13 ❌, size-l@0.1.784-r2 13 ❌, size-l@0.1.784-r3 13 ❌, size-l@0.1.786-r1 16 ❌, size-l@0.1.786-r2 13 ❌, size-l@0.1.786-r3 13 ❌, wt-3@0.1.784-r1 3 ⚠️, wt-3@0.1.784-r2 5 ❌, wt-3@0.1.784-r3 6 ❌, wt-3@0.1.786-r1 1 ⚠️, wt-3@0.1.786-r2 5 ❌, wt-3@0.1.786-r3 4 ❌, load-50@0.1.784-r1 3 ⚠️, load-50@0.1.784-r2 3 ⚠️, load-50@0.1.784-r3 3 ⚠️, load-50@0.1.786-r1 4 ❌, load-50@0.1.786-r2 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.784-r1: SHA-256 2195→2317 MiB/s, steal 0.2%
- ref@0.1.784-r2: SHA-256 2233→2259 MiB/s, steal 0.4%
- ref@0.1.784-r3: SHA-256 2279→2180 MiB/s, steal 0.1%
- ref@0.1.786-r1: SHA-256 2320→2122 MiB/s, steal 1.0%
- ref@0.1.786-r2: SHA-256 2150→2195 MiB/s, steal 0.5%
- ref@0.1.786-r3: SHA-256 2170→2204 MiB/s, steal 0.2%
- size-l@0.1.784-r1: SHA-256 2318→2287 MiB/s, steal 0.1%
- size-l@0.1.784-r2: SHA-256 2318→2248 MiB/s, steal 0.2%
- size-l@0.1.784-r3: SHA-256 2234→2315 MiB/s, steal 0.2%
- size-l@0.1.786-r1: SHA-256 2234→2302 MiB/s, steal 2.0%
- size-l@0.1.786-r2: SHA-256 2309→2257 MiB/s, steal 0.3%
- size-l@0.1.786-r3: SHA-256 2345→2179 MiB/s, steal 0.6%
- wt-3@0.1.784-r1: SHA-256 2316→2234 MiB/s, steal 0.1%
- wt-3@0.1.784-r2: SHA-256 2260→2324 MiB/s, steal 0.1%
- wt-3@0.1.784-r3: SHA-256 2302→2255 MiB/s, steal 0.7%
- wt-3@0.1.786-r1: SHA-256 2279→2346 MiB/s, steal 0.1%
- wt-3@0.1.786-r2: SHA-256 2372→2224 MiB/s, steal 1.1%
- wt-3@0.1.786-r3: SHA-256 2113→1999 MiB/s, steal 0.4%
- load-50@0.1.784-r1: SHA-256 1952→2159 MiB/s, steal 4.5%
- load-50@0.1.784-r2: SHA-256 2144→2214 MiB/s, steal 15.1%
- load-50@0.1.784-r3: SHA-256 2212→2072 MiB/s, steal 7.8%
- load-50@0.1.786-r1: SHA-256 1988→1924 MiB/s, steal 21.1%
- load-50@0.1.786-r2: SHA-256 2115→2044 MiB/s, steal 9.4%
- load-50@0.1.786-r3: SHA-256 2056→2242 MiB/s, steal 0.3%

## Every metric

| Metric | Healthy | Warn | ref@0.1.784-r1 | ref@0.1.784-r2 | ref@0.1.784-r3 | ref@0.1.786-r1 | ref@0.1.786-r2 | ref@0.1.786-r3 | size-l@0.1.784-r1 | size-l@0.1.784-r2 | size-l@0.1.784-r3 | size-l@0.1.786-r1 | size-l@0.1.786-r2 | size-l@0.1.786-r3 | wt-3@0.1.784-r1 | wt-3@0.1.784-r2 | wt-3@0.1.784-r3 | wt-3@0.1.786-r1 | wt-3@0.1.786-r2 | wt-3@0.1.786-r3 | load-50@0.1.784-r1 | load-50@0.1.784-r2 | load-50@0.1.784-r3 | load-50@0.1.786-r1 | load-50@0.1.786-r2 | load-50@0.1.786-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 53 ms | 72 ms | 53 ms | 74 ms | 55 ms | 65 ms | 47 ms | 53 ms | 53 ms | 54 ms | 53 ms | 58 ms | 52 ms | 52 ms | 59 ms | 49 ms | 57 ms | 55 ms | 93 ms | 100 ms | 153 ms | 146 ms | 143 ms | 62 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 91 ms ⚠️ | 122 ms ⚠️ | 93 ms ⚠️ | 134 ms ⚠️ | 92 ms ⚠️ | 94 ms ⚠️ | 76 ms ✅ | 99 ms ⚠️ | 77 ms ✅ | 75 ms ✅ | 77 ms ✅ | 75 ms ✅ | 101 ms ⚠️ | 92 ms ⚠️ | 139 ms ⚠️ | 87 ms ⚠️ | 101 ms ⚠️ | 97 ms ⚠️ | 235 ms ❌ | 253 ms ❌ | 264 ms ❌ | 252 ms ❌ | 238 ms ❌ | 99 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 69 ms | 106 ms | 69 ms | 103 ms | 78 ms | 91 ms | 76 ms | 86 ms | 83 ms | 88 ms | 82 ms | 89 ms | 74 ms | 73 ms | 94 ms | 68 ms | 84 ms | 80 ms | 130 ms | 179 ms | 211 ms | 276 ms | 231 ms | 87 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 107 ms ⚠️ | 229 ms ❌ | 102 ms ⚠️ | 193 ms ⚠️ | 117 ms ⚠️ | 139 ms ⚠️ | 195 ms ⚠️ | 305 ms ❌ | 200 ms ⚠️ | 223 ms ❌ | 192 ms ⚠️ | 198 ms ⚠️ | 143 ms ⚠️ | 119 ms ⚠️ | 178 ms ⚠️ | 112 ms ⚠️ | 164 ms ⚠️ | 129 ms ⚠️ | 366 ms ❌ | 386 ms ❌ | 344 ms ❌ | 538 ms ❌ | 485 ms ❌ | 183 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 102 ms | 144 ms | 101 ms | 152 ms | 93 ms | 103 ms | 152 ms | 188 ms | 155 ms | 156 ms | 155 ms | 151 ms | 136 ms | 107 ms | 161 ms | 113 ms | 133 ms | 111 ms | 252 ms | 301 ms | 452 ms | 281 ms | 249 ms | 144 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 104 ms | 150 ms | 103 ms | 157 ms | 93 ms | 106 ms | 171 ms | 210 ms | 175 ms | 176 ms | 175 ms | 170 ms | 141 ms | 116 ms | 165 ms | 122 ms | 170 ms | 111 ms | 257 ms | 313 ms | 500 ms | 288 ms | 252 ms | 156 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 117 ms | 258 ms | 114 ms | 208 ms | 125 ms | 206 ms | 206 ms | 321 ms | 211 ms | 233 ms | 210 ms | 235 ms | 189 ms | 136 ms | 208 ms | 131 ms | 183 ms | 141 ms | 382 ms | 407 ms | 513 ms | 597 ms | 532 ms | 251 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 120 ms | 268 ms | 118 ms | 209 ms | 128 ms | 228 ms | 207 ms | 324 ms | 214 ms | 234 ms | 214 ms | 247 ms | 204 ms | 139 ms | 210 ms | 133 ms | 188 ms | 141 ms | 384 ms | 411 ms | 578 ms | 613 ms | 550 ms | 274 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 22 ms | 7 ms | 1 ms | 6 ms | 15 ms | 1 ms | 4 ms | 47 ms | 23 ms | 3 ms | 2 ms | 3 ms | 2 ms | 26 ms | 11 ms | 4 ms | 28 ms | 37 ms | 27 ms | 27 ms | 261 ms | 60 ms | 43 ms | 3 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 22 ms | 7 ms | 1 ms | 6 ms | 15 ms | 1 ms | 4 ms | 47 ms | 23 ms | 3 ms | 2 ms | 3 ms | 2 ms | 26 ms | 11 ms | 4 ms | 28 ms | 37 ms | 27 ms | 27 ms | 261 ms | 60 ms | 43 ms | 3 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 114 ms ✅ | 151 ms ✅ | 104 ms ✅ | 155 ms ✅ | 110 ms ✅ | 110 ms ✅ | 207 ms ✅ | 292 ms ✅ | 194 ms ✅ | 209 ms ✅ | 240 ms ✅ | 192 ms ✅ | 104 ms ✅ | 114 ms ✅ | 99 ms ✅ | 102 ms ✅ | 90 ms ✅ | 124 ms ✅ | 314 ms ✅ | 293 ms ✅ | 284 ms ✅ | 469 ms ✅ | 352 ms ✅ | 113 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 123 ms ✅ | 128 ms ✅ | 132 ms ✅ | 130 ms ✅ | 149 ms ✅ | 100 ms ✅ | 191 ms ✅ | 266 ms ✅ | 271 ms ✅ | 219 ms ✅ | 206 ms ✅ | 285 ms ✅ | 119 ms ✅ | 147 ms ✅ | 152 ms ✅ | 114 ms ✅ | 246 ms ✅ | 185 ms ✅ | 130 ms ✅ | 147 ms ✅ | 267 ms ✅ | 166 ms ✅ | 236 ms ✅ | 136 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 146 ms ✅ | 356 ms ⚠️ | 173 ms ✅ | 278 ms ✅ | 219 ms ✅ | 185 ms ✅ | 198 ms ✅ | 247 ms ✅ | 245 ms ✅ | 216 ms ✅ | 261 ms ✅ | 222 ms ✅ | 176 ms ✅ | 163 ms ✅ | 238 ms ✅ | 162 ms ✅ | 217 ms ✅ | 170 ms ✅ | 397 ms ⚠️ | 409 ms ⚠️ | 511 ms ⚠️ | 576 ms ⚠️ | 496 ms ⚠️ | 188 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 141 ms ✅ | 248 ms ✅ | 167 ms ✅ | 242 ms ✅ | 215 ms ✅ | 184 ms ✅ | 184 ms ✅ | 211 ms ✅ | 281 ms ✅ | 214 ms ✅ | 256 ms ✅ | 222 ms ✅ | 176 ms ✅ | 166 ms ✅ | 196 ms ✅ | 172 ms ✅ | 226 ms ✅ | 160 ms ✅ | 321 ms ⚠️ | 303 ms ⚠️ | 437 ms ⚠️ | 485 ms ⚠️ | 336 ms ⚠️ | 198 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 572 ms ✅ | 409 ms ✅ | 474 ms ✅ | 398 ms ✅ | 498 ms ✅ | 464 ms ✅ | 511 ms ✅ | 386 ms ✅ | 500 ms ✅ | 462 ms ✅ | 465 ms ✅ | 487 ms ✅ | 380 ms ✅ | 380 ms ✅ | 396 ms ✅ | 469 ms ✅ | 373 ms ✅ | 555 ms ✅ | 724 ms ✅ | 1130 ms ✅ | 476 ms ✅ | 1354 ms ✅ | 491 ms ✅ | 395 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 303 ms ✅ | 288 ms ✅ | 293 ms ✅ | 300 ms ✅ | 287 ms ✅ | 295 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.48 x ⚠️ | 1.32 x ⚠️ | 1.34 x ⚠️ | 1.29 x ✅ | 1.31 x ⚠️ | 1.23 x ✅ | 1.32 x ⚠️ | 1.30 x ✅ | 1.22 x ✅ | 1.61 x ⚠️ | 1.31 x ⚠️ | 1.17 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1.53 x ⚠️ | 2.76 x ❌ | 1.68 x ⚠️ | 1.64 x ⚠️ | 1.81 x ⚠️ | 1.13 x ✅ |
| Full run with Squeal (`cmd.runAll`) | report |  | 58 s | 47 s | 47 s | 44 s | 48 s | 42 s | 169 s | 164 s | 163 s | 215 s | 188 s | 175 s | 40 s | 41 s | 41 s | 40 s | 41 s | 51 s | 77 s | 157 s | 76 s | 149 s | 86 s | 55 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1160 ms ✅ | 1315 ms ✅ | 1164 ms ✅ | 1253 ms ✅ | 1177 ms ✅ | 1197 ms ✅ | 1267 ms ✅ | 1367 ms ✅ | 1243 ms ✅ | 1260 ms ✅ | 1253 ms ✅ | 1262 ms ✅ | 1169 ms ✅ | 1164 ms ✅ | 1208 ms ✅ | 1163 ms ✅ | 1175 ms ✅ | 1181 ms ✅ | 1355 ms ✅ | 1338 ms ✅ | 2028 ms ✅ | 3008 ms ⚠️ | 1808 ms ✅ | 1233 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1522 ms ✅ | 1672 ms ✅ | 1019 ms ✅ | 1682 ms ✅ | 1497 ms ✅ | 1582 ms ✅ | 1622 ms ✅ | 2242 ms ✅ | 1671 ms ✅ | 1662 ms ✅ | 2200 ms ✅ | 1691 ms ✅ | 1476 ms ✅ | 1468 ms ✅ | 1474 ms ✅ | 1457 ms ✅ | 1495 ms ✅ | 1517 ms ✅ | 2294 ms ✅ | 2409 ms ✅ | 3210 ms ⚠️ | 2996 ms ✅ | 2098 ms ✅ | 1563 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4539 ms ✅ | 6268 ms ✅ | 4087 ms ✅ | 5778 ms ✅ | 4597 ms ✅ | 4657 ms ✅ | 4630 ms ✅ | 4787 ms ✅ | 3619 ms ✅ | 4687 ms ✅ | 4655 ms ✅ | 4705 ms ✅ | 4605 ms ✅ | 4531 ms ✅ | 5682 ms ✅ | 3525 ms ✅ | 5632 ms ✅ | 4546 ms ✅ | 7897 ms ✅ | 10848 ms ⚠️ | 9045 ms ✅ | 10952 ms ⚠️ | 11132 ms ⚠️ | 5672 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 39 s ✅ | 40 s ✅ | 42 s ✅ | 47 s ✅ | 43 s ✅ | 43 s ✅ | 158 s ✅ | 172 s ✅ | 164 s ✅ | 165 s ✅ | 159 s ✅ | 184 s ⚠️ | 120 s ✅ | 100 s ✅ | 141 s ✅ | 111 s ✅ | 116 s ✅ | 130 s ✅ | 139 s ✅ | 114 s ✅ | 171 s ✅ | 164 s ✅ | 141 s ✅ | 117 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.9 % core ✅ | 1.4 % core ⚠️ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 367 MiB ⚠️ | 364 MiB ⚠️ | 369 MiB ⚠️ | 420 MiB ⚠️ | 344 MiB ⚠️ | 386 MiB ⚠️ | 719 MiB ❌ | 583 MiB ⚠️ | 562 MiB ⚠️ | 581 MiB ⚠️ | 588 MiB ⚠️ | 595 MiB ⚠️ | 406 MiB ⚠️ | 412 MiB ⚠️ | 434 MiB ⚠️ | 413 MiB ⚠️ | 414 MiB ⚠️ | 412 MiB ⚠️ | 349 MiB ⚠️ | 431 MiB ⚠️ | 382 MiB ⚠️ | 406 MiB ⚠️ | 449 MiB ⚠️ | 385 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1030 MiB ✅ | 1020 MiB ✅ | 984 MiB ✅ | 1073 MiB ✅ | 1033 MiB ✅ | 1023 MiB ✅ | 1555 MiB ⚠️ | 1485 MiB ⚠️ | 1332 MiB ⚠️ | 1338 MiB ⚠️ | 1402 MiB ⚠️ | 1398 MiB ⚠️ | 659 MiB ✅ | 715 MiB ✅ | 698 MiB ✅ | 713 MiB ✅ | 698 MiB ✅ | 685 MiB ✅ | 1030 MiB ✅ | 999 MiB ✅ | 1036 MiB ✅ | 1003 MiB ✅ | 1054 MiB ✅ | 1023 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 1.6 s | 0.9 s | 1.4 s | 1.0 s | 1.1 s | 1.8 s | 2.4 s | 1.9 s | 2.2 s | 2.0 s | 2.3 s | 0.2 s | 0.2 s | 0.4 s | 0.2 s | 0.3 s | 0.3 s | 1.6 s | 1.8 s | 2.4 s | 2.3 s | 2.1 s | 1.0 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.7 s | 1.4 s | 0.8 s | 1.3 s | 0.9 s | 1.0 s | 2.4 s | 3.1 s | 2.4 s | 2.7 s | 2.6 s | 3.3 s | 2.2 s | 1.7 s | 2.2 s | 1.7 s | 2.2 s | 1.9 s | 1.5 s | 1.7 s | 2.1 s | 2.2 s | 1.8 s | 0.9 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 151 MiB | 163 MiB | 151 MiB | 147 MiB | 156 MiB | 151 MiB | 270 MiB | 281 MiB | 229 MiB | 232 MiB | 240 MiB | 254 MiB | 198 MiB | 196 MiB | 211 MiB | 211 MiB | 212 MiB | 208 MiB | 148 MiB | 142 MiB | 149 MiB | 143 MiB | 153 MiB | 150 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 2 ⚠️ | 13 ❌ | 13 ❌ | 13 ❌ | 16 ❌ | 13 ❌ | 13 ❌ | 3 ⚠️ | 5 ❌ | 6 ❌ | 1 ⚠️ | 5 ❌ | 4 ❌ | 3 ⚠️ | 3 ⚠️ | 3 ⚠️ | 4 ❌ | 1 ⚠️ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 22 MiB | 19 MiB | 19 MiB | 18 MiB | 20 MiB | 56 MiB | 56 MiB | 56 MiB | 56 MiB | 57 MiB | 57 MiB | 37 MiB | 39 MiB | 38 MiB | 40 MiB | 37 MiB | 39 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 2 ms | 1 ms | 2 ms | 1 ms | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 2 ms | 0 ms | 0 ms | 33 ms | 36 ms | 40 ms | 36 ms | 38 ms | 47 ms | 0 ms | 3 ms | 8 ms | 1 ms | 6 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.7 s | 1.8 s | 1.2 s | 1.8 s | 1.7 s | 1.5 s | 4.1 s | 4.0 s | 3.5 s | 5.2 s | 4.7 s | 5.4 s | 3.5 s | 2.5 s | 3.3 s | 2.5 s | 3.2 s | 3.0 s | 2.9 s | 4.9 s | 4.8 s | 5.6 s | 4.2 s | 1.9 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.6 s | 0.6 s | 0.6 s | 0.7 s | 0.6 s | 0.9 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s | 0.4 s | 0.4 s | 0.5 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 134 MiB | 124 MiB | 120 MiB | 126 MiB | 131 MiB | 121 MiB | 224 MiB | 234 MiB | 237 MiB | 233 MiB | 220 MiB | 238 MiB | 124 MiB | 134 MiB | 128 MiB | 146 MiB | 129 MiB | 129 MiB | 123 MiB | 127 MiB | 131 MiB | 134 MiB | 131 MiB | 122 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | 267 ms | n/a | 264 ms | 2076 ms | 1913 ms | 2258 ms | 2017 ms | 1993 ms | 1985 ms | 338 ms | 267 ms | 384 ms | 260 ms | 333 ms | 349 ms | 419 ms | 495 ms | 388 ms | 387 ms | 295 ms | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0.3 s | 0 s | 0.5 s | 5.5 s | 5.8 s | 5.8 s | 6.4 s | 5.7 s | 6.0 s | 0.9 s | 1.3 s | 1.9 s | 0.3 s | 1.5 s | 1.2 s | 1.1 s | 1.2 s | 1.0 s | 1.3 s | 0.3 s | 0 s |
