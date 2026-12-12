# Squeal performance scorecard

Squeal 0.1.806 vs 0.1.807 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2341 MiB/s · 2026-12-12T20:27:51.278Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 87 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 76 | 96 | 100 | 80 | 83 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.806-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.806-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.806-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.807-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.807-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.807-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| size-l@0.1.806-r1 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 75 | 100 | 67 | 50 |
| size-l@0.1.806-r2 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.806-r3 | 2000 | 1 | 0% | 0 | ✅ | 74 | 63 | 100 | 90 | 67 | 50 |
| size-l@0.1.807-r1 | 2000 | 1 | 0% | 0 | ✅ | 76 | 75 | 88 | 100 | 67 | 50 |
| size-l@0.1.807-r2 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.807-r3 | 2000 | 1 | 0% | 0 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| wt-3@0.1.806-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.806-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.806-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.807-r1 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.807-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.807-r3 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| load-50@0.1.806-r1 | 500 | 1 | 50% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| load-50@0.1.806-r2 | 500 | 1 | 50% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| load-50@0.1.806-r3 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.807-r1 | 500 | 1 | 50% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| load-50@0.1.807-r2 | 500 | 1 | 50% | 0 | ✅ | 93 | 75 | 88 | 100 | 100 | 100 |
| load-50@0.1.807-r3 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |

## 0.1.806 compared with 0.1.807 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.806 | 3 | ✅ | 92 (89–94) |  |  |  |  |  |  |
| ref | 0.1.807 | 3 | ✅ | 91 (89–92) | -1 noise | -4 | +0 | +0 | +0 | +0 |
| size-l | 0.1.806 | 3 | ✅ | 75 (71–81) |  |  |  |  |  |  |
| size-l | 0.1.807 | 3 | ✅ | 78 (76–81) | +3 noise | +8 | +4 | +3 | +0 | +0 |
| wt-3 | 0.1.806 | 3 | ✅ | 87 (87–87) |  |  |  |  |  |  |
| wt-3 | 0.1.807 | 3 | ✅ | 90 (87–92) | +3 noise | +0 | +0 | +0 | +0 | +17 |
| load-50 | 0.1.806 | 3 | ✅ | 92 (89–94) |  |  |  |  |  |  |
| load-50 | 0.1.807 | 3 | ✅ | 91 (89–93) | -1 noise | -4 | -4 | +0 | +6 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.806 | 0.1.807 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 55 ms (50–60) | 58 ms (52–66) | +5% noise |
| ref | Hook before each tool call (slowest 5%) | 100 ms (77–117) | 99 ms (89–116) | -2% noise |
| ref | Hook after each batch of tool calls (median) | 71 ms (65–77) | 78 ms (74–84) | +10% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 113 ms (107–120) | 113 ms (101–130) | +0% noise |
| ref | Hook before each tool call (slowest 1%) | 123 ms (85–165) | 105 ms (90–126) | -15% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 121 ms (110–138) | 144 ms (128–166) | +18% noise |
| ref | Hook write wait for the daemon main thread (longest) | 2.3 ms (1–5) | 3.3 ms (1–6) | +43% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 102 ms (93–113) | 131 ms (118–151) | +29% |
| ref | `squeal status` (slowest 5%) | 160 ms (156–166) | 165 ms (141–186) | +4% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1166 ms (1156–1187) | 1174 ms (1156–1194) | +1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.4) | 0.3 % core (0.2–0.5) | -9% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (0.9–1.1) | 1.0 s (0.9–1.2) | +8% noise |
| ref | Daemon memory, peak | 335 MiB (317–357) | 340 MiB (310–370) | +1% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 967 MiB (951–991) | 993 MiB (980–1007) | +3% noise |
| ref | Store process memory, peak | 146 MiB (138–159) | 144 MiB (142–146) | -2% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.3 s (0.2–0.3) | +32% noise |
| ref | `squeal impact` memory, peak | 109 MiB (95–123) | 130 MiB (101–148) | +19% noise |
| size-l | Hook before each tool call (median) | 75 ms (51–107) | 45 ms (42–51) | -39% |
| size-l | Hook before each tool call (slowest 5%) | 118 ms (77–145) | 92 ms (61–140) | -22% noise |
| size-l | Hook after each batch of tool calls (median) | 115 ms (77–163) | 69 ms (64–78) | -40% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 303 ms (176–443) | 203 ms (179–236) | -33% noise |
| size-l | Hook before each tool call (slowest 1%) | 196 ms (134–271) | 140 ms (119–155) | -29% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 328 ms (184–497) | 227 ms (195–282) | -31% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 24 ms (3–45) | 34 ms (11–50) | +41% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 259 ms (166–403) | 178 ms (154–210) | -31% noise |
| size-l | `squeal status` (slowest 5%) | 300 ms (179–518) | 161 ms (152–177) | -46% |
| size-l | Edit that breaks a test until the agent is told (median) | 1352 ms (1251–1500) | 1236 ms (1215–1262) | -9% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.5–1.0) | 0.6 % core (0.5–0.6) | -16% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 2.6 s (1.9–3.1) | 1.9 s (1.6–2.4) | -26% noise |
| size-l | Daemon memory, peak | 563 MiB (531–583) | 563 MiB (530–582) | +0% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1323 MiB (1303–1354) | 1351 MiB (1320–1369) | +2% noise |
| size-l | Store process memory, peak | 257 MiB (234–295) | 249 MiB (244–253) | -3% noise |
| size-l | Store writes that held the lock over 250 ms | 12 (11–12) | 12 (11–13) | +3% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1020 ms (890–1264) | 974 ms (882–1089) | -5% noise |
| size-l | Logged lock holds, total | 4.3 s (4.0–4.9) | 4.2 s (3.9–4.6) | -4% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.5–0.6) | 0.6 s (0.4–1.1) | +21% noise |
| size-l | `squeal impact` memory, peak | 223 MiB (206–232) | 229 MiB (224–233) | +3% noise |
| wt-3 | Hook before each tool call (median) | 65 ms (60–75) | 55 ms (49–62) | -16% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 115 ms (106–127) | 106 ms (82–120) | -8% noise |
| wt-3 | Hook after each batch of tool calls (median) | 90 ms (81–103) | 75 ms (70–81) | -16% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 169 ms (145–199) | 148 ms (128–173) | -12% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 142 ms (119–160) | 216 ms (118–391) | +52% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 200 ms (185–220) | 257 ms (152–387) | +29% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 41 ms (9–82) | 477 ms (6–1418) | +1072% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0.7 (0–2) |  |
| wt-3 | Hook at session start (slowest) | 138 ms (117–155) | 86 ms (74–101) | -38% |
| wt-3 | `squeal status` (slowest 5%) | 217 ms (196–255) | 198 ms (173–217) | -9% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1208 ms (1193–1237) | 1181 ms (1159–1221) | -2% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.8 % core (0.7–0.8) | 0.3 % core (0.3–0.4) | -56% |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s | 0.3 s | -17% |
| wt-3 | Daemon memory, peak | 348 MiB (321–369) | 352 MiB (329–384) | +1% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 652 MiB (641–662) | 657 MiB (643–675) | +1% noise |
| wt-3 | Store process memory, peak | 202 MiB (194–215) | 200 MiB (192–207) | -1% noise |
| wt-3 | Store writes that held the lock over 250 ms | 2.7 (2–3) | 1 (0–3) | -63% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 419 ms (289–535) | 595 ms | +42% |
| wt-3 | Logged lock holds, total | 1.0 s (0.5–1.2) | 0.5 s (0–1.4) | -52% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.3 s (0.3–0.4) | +9% noise |
| wt-3 | `squeal impact` memory, peak | 134 MiB (126–147) | 129 MiB (118–144) | -4% noise |
| load-50 | Hook before each tool call (median) | 48 ms (38–54) | 61 ms (55–70) | +29% |
| load-50 | Hook before each tool call (slowest 5%) | 80 ms (67–87) | 102 ms (82–136) | +27% noise |
| load-50 | Hook after each batch of tool calls (median) | 64 ms (50–75) | 85 ms (72–100) | +32% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 130 ms (92–159) | 165 ms (131–199) | +26% noise |
| load-50 | Hook before each tool call (slowest 1%) | 84 ms (73–90) | 126 ms (104–164) | +50% |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 140 ms (101–172) | 212 ms (149–293) | +51% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 6.7 ms (1–18) | 9.3 ms (7–13) | +40% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 124 ms (112–144) | 113 ms (103–120) | -9% noise |
| load-50 | `squeal status` (slowest 5%) | 144 ms (127–156) | 188 ms (138–248) | +30% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1163 ms (1125–1187) | 1222 ms (1211–1246) | +5% |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.5) | 0.4 % core (0.3–0.6) | -0% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.7–0.9) | 1.0 s (0.9–1.1) | +18% noise |
| load-50 | Daemon memory, peak | 331 MiB (306–365) | 327 MiB (295–364) | -1% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 990 MiB (964–1007) | 1003 MiB (962–1062) | +1% noise |
| load-50 | Store process memory, peak | 143 MiB (141–146) | 144 MiB (140–146) | +0% noise |
| load-50 | Store writes that held the lock over 250 ms | 0 | 0 |  |
| load-50 | Logged lock holds, total | 0 s | 0 s |  |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.3–0.4) | 0.2 s | -26% |
| load-50 | `squeal impact` memory, peak | 132 MiB (122–140) | 141 MiB (137–146) | +7% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 19 of 24 cells: ref@0.1.806-r1 107 ms ⚠️, ref@0.1.806-r2 117 ms ⚠️, ref@0.1.807-r1 116 ms ⚠️, ref@0.1.807-r2 89 ms ⚠️, ref@0.1.807-r3 91 ms ⚠️, size-l@0.1.806-r1 145 ms ⚠️, size-l@0.1.806-r3 131 ms ⚠️, size-l@0.1.807-r3 140 ms ⚠️, wt-3@0.1.806-r1 127 ms ⚠️, wt-3@0.1.806-r2 113 ms ⚠️, wt-3@0.1.806-r3 106 ms ⚠️, wt-3@0.1.807-r1 116 ms ⚠️, wt-3@0.1.807-r2 120 ms ⚠️, wt-3@0.1.807-r3 82 ms ⚠️, load-50@0.1.806-r2 87 ms ⚠️, load-50@0.1.806-r3 86 ms ⚠️, load-50@0.1.807-r1 88 ms ⚠️, load-50@0.1.807-r2 82 ms ⚠️, load-50@0.1.807-r3 136 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.806-r1 120 ms ⚠️, ref@0.1.806-r2 112 ms ⚠️, ref@0.1.806-r3 107 ms ⚠️, ref@0.1.807-r1 130 ms ⚠️, ref@0.1.807-r2 109 ms ⚠️, ref@0.1.807-r3 101 ms ⚠️, size-l@0.1.806-r1 443 ms ❌, size-l@0.1.806-r2 176 ms ⚠️, size-l@0.1.806-r3 291 ms ❌, size-l@0.1.807-r1 236 ms ❌, size-l@0.1.807-r2 179 ms ⚠️, size-l@0.1.807-r3 194 ms ⚠️, wt-3@0.1.806-r1 162 ms ⚠️, wt-3@0.1.806-r2 199 ms ⚠️, wt-3@0.1.806-r3 145 ms ⚠️, wt-3@0.1.807-r1 143 ms ⚠️, wt-3@0.1.807-r2 173 ms ⚠️, wt-3@0.1.807-r3 128 ms ⚠️, load-50@0.1.806-r1 92 ms ⚠️, load-50@0.1.806-r2 159 ms ⚠️, load-50@0.1.806-r3 141 ms ⚠️, load-50@0.1.807-r1 131 ms ⚠️, load-50@0.1.807-r2 163 ms ⚠️, load-50@0.1.807-r3 199 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 1 of 24 cells: size-l@0.1.806-r1 518 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 1 of 24 cells: size-l@0.1.806-r1 375 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 6 of 24 cells: ref@0.1.806-r1 1.32 x ⚠️, ref@0.1.807-r1 1.36 x ⚠️, size-l@0.1.807-r1 1.35 x ⚠️, load-50@0.1.806-r3 1.35 x ⚠️, load-50@0.1.807-r2 1.31 x ⚠️, load-50@0.1.807-r3 1.43 x ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 1 of 24 cells: size-l@0.1.806-r3 192 s ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 23 of 24 cells: ref@0.1.806-r1 317 MiB ⚠️, ref@0.1.806-r2 331 MiB ⚠️, ref@0.1.806-r3 357 MiB ⚠️, ref@0.1.807-r1 340 MiB ⚠️, ref@0.1.807-r2 370 MiB ⚠️, ref@0.1.807-r3 310 MiB ⚠️, size-l@0.1.806-r1 583 MiB ⚠️, size-l@0.1.806-r2 574 MiB ⚠️, size-l@0.1.806-r3 531 MiB ⚠️, size-l@0.1.807-r1 530 MiB ⚠️, size-l@0.1.807-r2 577 MiB ⚠️, size-l@0.1.807-r3 582 MiB ⚠️, wt-3@0.1.806-r1 355 MiB ⚠️, wt-3@0.1.806-r2 369 MiB ⚠️, wt-3@0.1.806-r3 321 MiB ⚠️, wt-3@0.1.807-r1 384 MiB ⚠️, wt-3@0.1.807-r2 329 MiB ⚠️, wt-3@0.1.807-r3 342 MiB ⚠️, load-50@0.1.806-r1 306 MiB ⚠️, load-50@0.1.806-r2 322 MiB ⚠️, load-50@0.1.806-r3 365 MiB ⚠️, load-50@0.1.807-r1 364 MiB ⚠️, load-50@0.1.807-r3 322 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.806-r1 1354 MiB ⚠️, size-l@0.1.806-r2 1313 MiB ⚠️, size-l@0.1.806-r3 1303 MiB ⚠️, size-l@0.1.807-r1 1320 MiB ⚠️, size-l@0.1.807-r2 1366 MiB ⚠️, size-l@0.1.807-r3 1369 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 10 of 24 cells: size-l@0.1.806-r1 11 ❌, size-l@0.1.806-r2 12 ❌, size-l@0.1.806-r3 12 ❌, size-l@0.1.807-r1 12 ❌, size-l@0.1.807-r2 13 ❌, size-l@0.1.807-r3 11 ❌, wt-3@0.1.806-r1 2 ⚠️, wt-3@0.1.806-r2 3 ⚠️, wt-3@0.1.806-r3 3 ⚠️, wt-3@0.1.807-r2 3 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.806-r1: SHA-256 2386→2321 MiB/s, steal 0.2%
- ref@0.1.806-r2: SHA-256 2339→2416 MiB/s, steal 0.1%
- ref@0.1.806-r3: SHA-256 2399→2416 MiB/s, steal 0.1%
- ref@0.1.807-r1: SHA-256 2326→2239 MiB/s, steal 0.6%
- ref@0.1.807-r2: SHA-256 2154→2282 MiB/s, steal 0.3%
- ref@0.1.807-r3: SHA-256 2446→2379 MiB/s, steal 0.1%
- size-l@0.1.806-r1: SHA-256 2384→2345 MiB/s, steal 2.2%
- size-l@0.1.806-r2: SHA-256 2383→2441 MiB/s, steal 0.1%
- size-l@0.1.806-r3: SHA-256 2427→2393 MiB/s, steal 1.2%
- size-l@0.1.807-r1: SHA-256 2413→2348 MiB/s, steal 0.3%
- size-l@0.1.807-r2: SHA-256 2429→2489 MiB/s, steal 0.1%
- size-l@0.1.807-r3: SHA-256 2515→2443 MiB/s, steal 0.1%
- wt-3@0.1.806-r1: SHA-256 2443→2419 MiB/s, steal 0.2%
- wt-3@0.1.806-r2: SHA-256 2503→2121 MiB/s, steal 0.8%
- wt-3@0.1.806-r3: SHA-256 2348→2290 MiB/s, steal 1.5%
- wt-3@0.1.807-r1: SHA-256 2377→2373 MiB/s, steal 0.2%
- wt-3@0.1.807-r2: SHA-256 2335→2345 MiB/s, steal 0.4%
- wt-3@0.1.807-r3: SHA-256 2333→2206 MiB/s, steal 0.2%
- load-50@0.1.806-r1: SHA-256 2403→2318 MiB/s, steal 0.1%
- load-50@0.1.806-r2: SHA-256 2357→2430 MiB/s, steal 0.1%
- load-50@0.1.806-r3: SHA-256 2374→2313 MiB/s, steal 0.1%
- load-50@0.1.807-r1: SHA-256 2377→2398 MiB/s, steal 0.2%
- load-50@0.1.807-r2: SHA-256 2387→2396 MiB/s, steal 0.1%
- load-50@0.1.807-r3: SHA-256 2436→2249 MiB/s, steal 0.3%

## Every metric

| Metric | Healthy | Warn | ref@0.1.806-r1 | ref@0.1.806-r2 | ref@0.1.806-r3 | ref@0.1.807-r1 | ref@0.1.807-r2 | ref@0.1.807-r3 | size-l@0.1.806-r1 | size-l@0.1.806-r2 | size-l@0.1.806-r3 | size-l@0.1.807-r1 | size-l@0.1.807-r2 | size-l@0.1.807-r3 | wt-3@0.1.806-r1 | wt-3@0.1.806-r2 | wt-3@0.1.806-r3 | wt-3@0.1.807-r1 | wt-3@0.1.807-r2 | wt-3@0.1.807-r3 | load-50@0.1.806-r1 | load-50@0.1.806-r2 | load-50@0.1.806-r3 | load-50@0.1.807-r1 | load-50@0.1.807-r2 | load-50@0.1.807-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 60 ms | 55 ms | 50 ms | 66 ms | 55 ms | 52 ms | 107 ms | 51 ms | 65 ms | 51 ms | 43 ms | 42 ms | 60 ms | 75 ms | 61 ms | 54 ms | 62 ms | 49 ms | 38 ms | 54 ms | 51 ms | 59 ms | 55 ms | 70 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 107 ms ⚠️ | 117 ms ⚠️ | 77 ms ✅ | 116 ms ⚠️ | 89 ms ⚠️ | 91 ms ⚠️ | 145 ms ⚠️ | 77 ms ✅ | 131 ms ⚠️ | 75 ms ✅ | 61 ms ✅ | 140 ms ⚠️ | 127 ms ⚠️ | 113 ms ⚠️ | 106 ms ⚠️ | 116 ms ⚠️ | 120 ms ⚠️ | 82 ms ⚠️ | 67 ms ✅ | 87 ms ⚠️ | 86 ms ⚠️ | 88 ms ⚠️ | 82 ms ⚠️ | 136 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 77 ms | 65 ms | 70 ms | 84 ms | 76 ms | 74 ms | 163 ms | 77 ms | 104 ms | 78 ms | 65 ms | 64 ms | 86 ms | 103 ms | 81 ms | 70 ms | 81 ms | 75 ms | 50 ms | 75 ms | 67 ms | 82 ms | 72 ms | 100 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 120 ms ⚠️ | 112 ms ⚠️ | 107 ms ⚠️ | 130 ms ⚠️ | 109 ms ⚠️ | 101 ms ⚠️ | 443 ms ❌ | 176 ms ⚠️ | 291 ms ❌ | 236 ms ❌ | 179 ms ⚠️ | 194 ms ⚠️ | 162 ms ⚠️ | 199 ms ⚠️ | 145 ms ⚠️ | 143 ms ⚠️ | 173 ms ⚠️ | 128 ms ⚠️ | 92 ms ⚠️ | 159 ms ⚠️ | 141 ms ⚠️ | 131 ms ⚠️ | 163 ms ⚠️ | 199 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 119 ms | 165 ms | 85 ms | 126 ms | 90 ms | 98 ms | 271 ms | 134 ms | 184 ms | 144 ms | 119 ms | 155 ms | 148 ms | 160 ms | 119 ms | 139 ms | 391 ms | 118 ms | 73 ms | 90 ms | 90 ms | 109 ms | 104 ms | 164 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 122 ms | 177 ms | 87 ms | 128 ms | 90 ms | 100 ms | 303 ms | 148 ms | 198 ms | 162 ms | 134 ms | 159 ms | 154 ms | 184 ms | 133 ms | 145 ms | 726 ms | 124 ms | 74 ms | 91 ms | 91 ms | 114 ms | 110 ms | 171 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 138 ms | 117 ms | 110 ms | 138 ms | 166 ms | 128 ms | 497 ms | 184 ms | 303 ms | 282 ms | 195 ms | 205 ms | 185 ms | 220 ms | 195 ms | 233 ms | 387 ms | 152 ms | 101 ms | 172 ms | 148 ms | 149 ms | 194 ms | 293 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 143 ms | 118 ms | 111 ms | 140 ms | 185 ms | 136 ms | 515 ms | 187 ms | 304 ms | 296 ms | 198 ms | 208 ms | 236 ms | 239 ms | 196 ms | 253 ms | 1166 ms | 172 ms | 103 ms | 175 ms | 148 ms | 155 ms | 203 ms | 322 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 1 ms | 5 ms | 6 ms | 3 ms | 1 ms | 25 ms | 3 ms | 45 ms | 50 ms | 11 ms | 42 ms | 9 ms | 31 ms | 82 ms | 6 ms | 1418 ms | 6 ms | 1 ms | 1 ms | 18 ms | 7 ms | 13 ms | 8 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 1 ms | 5 ms | 6 ms | 3 ms | 1 ms | 25 ms | 3 ms | 45 ms | 50 ms | 11 ms | 42 ms | 9 ms | 31 ms | 82 ms | 6 ms | 1418 ms | 6 ms | 1 ms | 1 ms | 18 ms | 7 ms | 13 ms | 8 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 99 ms ✅ | 113 ms ✅ | 93 ms ✅ | 151 ms ✅ | 123 ms ✅ | 118 ms ✅ | 403 ms ✅ | 166 ms ✅ | 207 ms ✅ | 210 ms ✅ | 168 ms ✅ | 154 ms ✅ | 155 ms ✅ | 117 ms ✅ | 141 ms ✅ | 74 ms ✅ | 101 ms ✅ | 81 ms ✅ | 112 ms ✅ | 144 ms ✅ | 115 ms ✅ | 103 ms ✅ | 120 ms ✅ | 117 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 116 ms ✅ | 102 ms ✅ | 101 ms ✅ | 177 ms ✅ | 132 ms ✅ | 102 ms ✅ | 212 ms ✅ | 323 ms ✅ | 264 ms ✅ | 432 ms ✅ | 168 ms ✅ | 189 ms ✅ | 201 ms ✅ | 417 ms ✅ | 230 ms ✅ | 340 ms ✅ | 182 ms ✅ | 176 ms ✅ | 168 ms ✅ | 116 ms ✅ | 207 ms ✅ | 126 ms ✅ | 114 ms ✅ | 124 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 156 ms ✅ | 156 ms ✅ | 166 ms ✅ | 186 ms ✅ | 141 ms ✅ | 168 ms ✅ | 518 ms ⚠️ | 179 ms ✅ | 203 ms ✅ | 177 ms ✅ | 152 ms ✅ | 156 ms ✅ | 201 ms ✅ | 255 ms ✅ | 196 ms ✅ | 173 ms ✅ | 205 ms ✅ | 217 ms ✅ | 127 ms ✅ | 156 ms ✅ | 149 ms ✅ | 138 ms ✅ | 177 ms ✅ | 248 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 136 ms ✅ | 160 ms ✅ | 143 ms ✅ | 177 ms ✅ | 135 ms ✅ | 170 ms ✅ | 375 ms ⚠️ | 165 ms ✅ | 197 ms ✅ | 176 ms ✅ | 146 ms ✅ | 135 ms ✅ | 173 ms ✅ | 246 ms ✅ | 211 ms ✅ | 213 ms ✅ | 190 ms ✅ | 183 ms ✅ | 135 ms ✅ | 171 ms ✅ | 132 ms ✅ | 131 ms ✅ | 202 ms ✅ | 196 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 379 ms ✅ | 417 ms ✅ | 366 ms ✅ | 389 ms ✅ | 396 ms ✅ | 360 ms ✅ | 920 ms ✅ | 399 ms ✅ | 632 ms ✅ | 392 ms ✅ | 463 ms ✅ | 480 ms ✅ | 465 ms ✅ | 719 ms ✅ | 597 ms ✅ | 460 ms ✅ | 382 ms ✅ | 525 ms ✅ | 473 ms ✅ | 392 ms ✅ | 512 ms ✅ | 535 ms ✅ | 414 ms ✅ | 486 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 359 ms ✅ | 650 ms ✅ | 400 ms ✅ | 260 ms ✅ | 301 ms ✅ | 292 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.32 x ⚠️ | 1.27 x ✅ | 1.23 x ✅ | 1.36 x ⚠️ | 1.23 x ✅ | 1.29 x ✅ | 1.16 x ✅ | 1.28 x ✅ | 1.27 x ✅ | 1.35 x ⚠️ | 1.29 x ✅ | 1.28 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1.27 x ✅ | 1.25 x ✅ | 1.35 x ⚠️ | 1.28 x ✅ | 1.31 x ⚠️ | 1.43 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 43 s | 46 s | 40 s | 52 s | 47 s | 41 s | 183 s | 174 s | 164 s | 182 s | 165 s | 162 s | 50 s | 46 s | 49 s | 44 s | 45 s | 47 s | 50 s | 58 s | 56 s | 65 s | 54 s | 66 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1187 ms ✅ | 1156 ms ✅ | 1156 ms ✅ | 1194 ms ✅ | 1172 ms ✅ | 1156 ms ✅ | 1500 ms ✅ | 1251 ms ✅ | 1304 ms ✅ | 1262 ms ✅ | 1215 ms ✅ | 1231 ms ✅ | 1193 ms ✅ | 1237 ms ✅ | 1194 ms ✅ | 1164 ms ✅ | 1221 ms ✅ | 1159 ms ✅ | 1125 ms ✅ | 1187 ms ✅ | 1177 ms ✅ | 1211 ms ✅ | 1211 ms ✅ | 1246 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1494 ms ✅ | 1506 ms ✅ | 1508 ms ✅ | 1534 ms ✅ | 1546 ms ✅ | 1474 ms ✅ | 2477 ms ✅ | 2168 ms ✅ | 1773 ms ✅ | 1671 ms ✅ | 1600 ms ✅ | 2090 ms ✅ | 1546 ms ✅ | 1610 ms ✅ | 1537 ms ✅ | 1501 ms ✅ | 1510 ms ✅ | 1480 ms ✅ | 1545 ms ✅ | 1660 ms ✅ | 1555 ms ✅ | 1552 ms ✅ | 1572 ms ✅ | 1638 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4579 ms ✅ | 4511 ms ✅ | 3504 ms ✅ | 4591 ms ✅ | 3520 ms ✅ | 3494 ms ✅ | 8760 ms ✅ | 4608 ms ✅ | 4782 ms ✅ | 4168 ms ✅ | 3571 ms ✅ | 5121 ms ✅ | 4561 ms ✅ | 5680 ms ✅ | 5177 ms ✅ | 4528 ms ✅ | 6698 ms ✅ | 4519 ms ✅ | 4021 ms ✅ | 4557 ms ✅ | 4576 ms ✅ | 7666 ms ✅ | 4555 ms ✅ | 6673 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 44 s ✅ | 40 s ✅ | 39 s ✅ | 52 s ✅ | 44 s ✅ | 39 s ✅ | 161 s ✅ | 159 s ✅ | 192 s ⚠️ | 176 s ✅ | 147 s ✅ | 148 s ✅ | 121 s ✅ | 124 s ✅ | 160 s ✅ | 125 s ✅ | 127 s ✅ | 131 s ✅ | 83 s ✅ | 97 s ✅ | 91 s ✅ | 98 s ✅ | 88 s ✅ | 101 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 1.0 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.8 % core ✅ | 0.7 % core ✅ | 0.8 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 317 MiB ⚠️ | 331 MiB ⚠️ | 357 MiB ⚠️ | 340 MiB ⚠️ | 370 MiB ⚠️ | 310 MiB ⚠️ | 583 MiB ⚠️ | 574 MiB ⚠️ | 531 MiB ⚠️ | 530 MiB ⚠️ | 577 MiB ⚠️ | 582 MiB ⚠️ | 355 MiB ⚠️ | 369 MiB ⚠️ | 321 MiB ⚠️ | 384 MiB ⚠️ | 329 MiB ⚠️ | 342 MiB ⚠️ | 306 MiB ⚠️ | 322 MiB ⚠️ | 365 MiB ⚠️ | 364 MiB ⚠️ | 295 MiB ✅ | 322 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 951 MiB ✅ | 991 MiB ✅ | 959 MiB ✅ | 992 MiB ✅ | 1007 MiB ✅ | 980 MiB ✅ | 1354 MiB ⚠️ | 1313 MiB ⚠️ | 1303 MiB ⚠️ | 1320 MiB ⚠️ | 1366 MiB ⚠️ | 1369 MiB ⚠️ | 662 MiB ✅ | 641 MiB ✅ | 651 MiB ✅ | 675 MiB ✅ | 643 MiB ✅ | 653 MiB ✅ | 964 MiB ✅ | 999 MiB ✅ | 1007 MiB ✅ | 1062 MiB ✅ | 984 MiB ✅ | 962 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.1 s | 0.9 s | 0.9 s | 1.2 s | 1.0 s | 0.9 s | 3.1 s | 1.9 s | 2.7 s | 2.4 s | 1.6 s | 1.8 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.7 s | 0.9 s | 0.9 s | 0.9 s | 0.9 s | 1.1 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.0 s | 0.8 s | 0.8 s | 1.1 s | 0.9 s | 0.8 s | 4.6 s | 2.5 s | 3.4 s | 2.8 s | 2.1 s | 2.1 s | 2.3 s | 2.9 s | 2.7 s | 2.1 s | 2.7 s | 2.0 s | 0.6 s | 0.8 s | 0.8 s | 0.9 s | 0.8 s | 1.1 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 159 MiB | 138 MiB | 141 MiB | 143 MiB | 146 MiB | 142 MiB | 243 MiB | 234 MiB | 295 MiB | 253 MiB | 244 MiB | 249 MiB | 194 MiB | 198 MiB | 215 MiB | 201 MiB | 192 MiB | 207 MiB | 141 MiB | 143 MiB | 146 MiB | 146 MiB | 145 MiB | 140 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 11 ❌ | 12 ❌ | 12 ❌ | 12 ❌ | 13 ❌ | 11 ❌ | 2 ⚠️ | 3 ⚠️ | 3 ⚠️ | 0 ✅ | 3 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 18 MiB | 21 MiB | 22 MiB | 18 MiB | 21 MiB | 57 MiB | 57 MiB | 56 MiB | 57 MiB | 57 MiB | 57 MiB | 37 MiB | 37 MiB | 38 MiB | 40 MiB | 41 MiB | 39 MiB | 18 MiB | 19 MiB | 19 MiB | 18 MiB | 20 MiB | 22 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 0 ms | 1 ms | 1 ms | 1 ms | 0 ms | 0 ms | 1 ms | 1 ms | 6 ms | 0 ms | 1 ms | 161 ms | 313 ms | 400 ms | 156 ms | 278 ms | 127 ms | 0 ms | 6 ms | 1 ms | 2 ms | 1 ms | 1 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.4 s | 2.6 s | 1.2 s | 1.6 s | 1.0 s | 1.2 s | 8.0 s | 5.2 s | 5.6 s | 4.6 s | 3.4 s | 7.8 s | 4.0 s | 10 s | 9.3 s | 7.4 s | 10 s | 3.3 s | 1.3 s | 2.6 s | 1.3 s | 3.8 s | 1.3 s | 3.0 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.2 s | 0.5 s | 0.6 s | 0.5 s | 1.1 s | 0.4 s | 0.5 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.4 s | 0.4 s | 0.3 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 123 MiB | 95 MiB | 110 MiB | 141 MiB | 148 MiB | 101 MiB | 206 MiB | 232 MiB | 231 MiB | 231 MiB | 233 MiB | 224 MiB | 126 MiB | 147 MiB | 129 MiB | 118 MiB | 127 MiB | 144 MiB | 140 MiB | 122 MiB | 136 MiB | 137 MiB | 146 MiB | 142 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 907 ms | 890 ms | 1264 ms | 952 ms | 882 ms | 1089 ms | 289 ms | 535 ms | 434 ms | n/a | 595 ms | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 4.0 s | 4.1 s | 4.9 s | 4.6 s | 4.1 s | 3.9 s | 0.5 s | 1.2 s | 1.1 s | 0 s | 1.4 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s |
