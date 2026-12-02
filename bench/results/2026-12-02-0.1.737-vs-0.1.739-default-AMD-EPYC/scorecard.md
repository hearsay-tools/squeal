# Squeal performance scorecard

Squeal 0.1.737 vs 0.1.739 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2391 MiB/s · 2026-12-02T12:59:24.489Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 84 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 72 | 92 | 99 | 77 | 78 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.737-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.737-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.737-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 88 | 100 | 100 | 83 | 75 |
| ref@0.1.739-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.739-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.739-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| size-l@0.1.737-r1 | 2000 | 1 | 0% | 0 | ✅ | 66 | 63 | 75 | 90 | 50 | 50 |
| size-l@0.1.737-r2 | 2000 | 1 | 0% | 0 | ✅ | 73 | 63 | 100 | 100 | 50 | 50 |
| size-l@0.1.737-r3 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.739-r1 | 2000 | 1 | 0% | 0 | ✅ | 79 | 88 | 100 | 90 | 67 | 50 |
| size-l@0.1.739-r2 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 88 | 90 | 67 | 50 |
| size-l@0.1.739-r3 | 2000 | 1 | 0% | 0 | ✅ | 70 | 63 | 88 | 100 | 50 | 50 |
| wt-3@0.1.737-r1 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.737-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.737-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.739-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.739-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.739-r3 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 88 | 100 | 83 | 50 |
| load-50@0.1.737-r1 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.737-r2 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.737-r3 | 500 | 1 | 50% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| load-50@0.1.739-r1 | 500 | 1 | 50% | 0 | ✅ | 79 | 50 | 63 | 100 | 83 | 100 |
| load-50@0.1.739-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.739-r3 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |

## 0.1.737 compared with 0.1.739 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.737 | 3 | ✅ | 90 (89–92) |  |  |  |  |  |  |
| ref | 0.1.739 | 3 | ✅ | 90 (89–92) | +0 noise | -4 | -4 | +0 | +0 | +8 |
| size-l | 0.1.737 | 3 | ✅ | 73 (66–81) |  |  |  |  |  |  |
| size-l | 0.1.739 | 3 | ✅ | 73 (70–79) | +0 noise | +0 | +0 | -3 | +6 | +0 |
| wt-3 | 0.1.737 | 3 | ✅ | 88 (87–92) |  |  |  |  |  |  |
| wt-3 | 0.1.739 | 3 | ✅ | 83 (77–87) | -5 noise | -4 | -4 | +0 | +0 | -17 |
| load-50 | 0.1.737 | 3 | ✅ | 84 (82–87) |  |  |  |  |  |  |
| load-50 | 0.1.739 | 3 | ✅ | 87 (79–92) | +3 noise | +4 | -8 | +0 | +0 | +17 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.737 | 0.1.739 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 51 ms (47–58) | 58 ms (52–67) | +15% noise |
| ref | Hook before each tool call (slowest 5%) | 85 ms (76–95) | 96 ms (85–108) | +13% noise |
| ref | Hook after each batch of tool calls (median) | 67 ms (61–75) | 79 ms (74–87) | +17% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 104 ms (91–115) | 129 ms (119–135) | +25% |
| ref | Hook before each tool call (slowest 1%) | 103 ms (90–114) | 108 ms (99–118) | +4% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 137 ms (107–170) | 162 ms (135–214) | +19% noise |
| ref | Hook write wait for the daemon main thread (longest) | 4.3 ms (1–9) | 14 ms (1–36) | +223% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 87 ms (79–99) | 100 ms (84–130) | +16% noise |
| ref | `squeal status` (slowest 5%) | 132 ms (115–149) | 162 ms (140–181) | +23% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1144 ms (1123–1162) | 1186 ms (1174–1194) | +4% |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.4) | 0.2 % core (0.1–0.4) | -20% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.1 s (0.9–1.2) | 1.2 s (1.0–1.5) | +11% noise |
| ref | Daemon memory, peak | 449 MiB (401–474) | 390 MiB (356–416) | -13% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1110 MiB (1087–1155) | 1058 MiB (1049–1070) | -5% |
| ref | Store process memory, peak | 157 MiB (150–168) | 149 MiB (148–150) | -5% noise |
| ref | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0 | -100% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 251 ms | n/a |  |
| ref | Logged lock holds, total | 0.1 s (0–0.3) | 0 s | -100% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.4) | 0.3 s (0.2–0.4) | -2% noise |
| ref | `squeal impact` memory, peak | 146 MiB (141–151) | 145 MiB (133–151) | -1% noise |
| size-l | Hook before each tool call (median) | 62 ms (46–73) | 57 ms (52–65) | -7% noise |
| size-l | Hook before each tool call (slowest 5%) | 102 ms (76–130) | 81 ms (66–89) | -21% noise |
| size-l | Hook after each batch of tool calls (median) | 99 ms (68–126) | 82 ms (77–86) | -17% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 281 ms (196–363) | 230 ms (199–252) | -18% noise |
| size-l | Hook before each tool call (slowest 1%) | 211 ms (123–281) | 165 ms (121–197) | -22% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 308 ms (226–393) | 250 ms (228–262) | -19% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 34 ms (14–48) | 25 ms (19–31) | -25% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 219 ms (162–308) | 214 ms (195–232) | -2% noise |
| size-l | `squeal status` (slowest 5%) | 250 ms (216–290) | 189 ms (154–223) | -24% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1355 ms (1241–1478) | 1279 ms (1228–1309) | -6% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core (0.5–0.6) | 0.5 % core (0.4–0.6) | -14% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 2.8 s (2.2–3.4) | 2.9 s (2.4–3.2) | +4% noise |
| size-l | Daemon memory, peak | 611 MiB (548–674) | 594 MiB (555–630) | -3% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1446 MiB (1374–1537) | 1417 MiB (1384–1458) | -2% noise |
| size-l | Store process memory, peak | 254 MiB (245–272) | 256 MiB (244–270) | +1% noise |
| size-l | Store writes that held the lock over 250 ms | 11 (9–13) | 12 (11–13) | +9% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1704 ms (1461–1844) | 1653 ms (1551–1711) | -3% noise |
| size-l | Logged lock holds, total | 4.6 s (4.0–5.5) | 5.0 s (4.5–5.3) | +9% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.6 s (0.5–0.6) | 0.9 s (0.7–1.0) | +54% |
| size-l | `squeal impact` memory, peak | 235 MiB (228–245) | 231 MiB (228–236) | -2% noise |
| wt-3 | Hook before each tool call (median) | 62 ms (53–71) | 69 ms (57–84) | +12% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 114 ms (106–130) | 147 ms (107–194) | +29% noise |
| wt-3 | Hook after each batch of tool calls (median) | 81 ms (71–92) | 99 ms (76–124) | +23% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 174 ms (147–192) | 202 ms (160–276) | +16% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 146 ms (131–174) | 236 ms (142–345) | +62% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 191 ms (151–219) | 245 ms (185–346) | +28% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 18 ms (5–45) | 105 ms (30–252) | +475% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0.3 (0–1) |  |
| wt-3 | Hook at session start (slowest) | 144 ms (123–160) | 122 ms (111–139) | -15% noise |
| wt-3 | `squeal status` (slowest 5%) | 227 ms (214–246) | 250 ms (182–302) | +10% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1198 ms (1171–1224) | 1243 ms (1205–1298) | +4% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.7) | 0.4 % core (0.3–0.4) | -23% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.3–0.5) | 0.4 s (0.3–0.4) | -4% noise |
| wt-3 | Daemon memory, peak | 399 MiB (378–417) | 384 MiB (361–407) | -4% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 705 MiB (683–717) | 764 MiB (729–784) | +8% |
| wt-3 | Store process memory, peak | 201 MiB (195–205) | 209 MiB (199–219) | +4% noise |
| wt-3 | Store writes that held the lock over 250 ms | 1.7 (0–3) | 3.3 (3–4) | +100% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 324 ms (308–340) | 290 ms (272–314) | -11% noise |
| wt-3 | Logged lock holds, total | 0.5 s (0–0.9) | 0.9 s (0.8–1.1) | +88% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.4) | 0.2 s | -27% noise |
| wt-3 | `squeal impact` memory, peak | 135 MiB (124–151) | 128 MiB (106–143) | -5% noise |
| load-50 | Hook before each tool call (median) | 64 ms (61–67) | 71 ms (48–108) | +11% noise |
| load-50 | Hook before each tool call (slowest 5%) | 115 ms (92–134) | 140 ms (77–230) | +21% noise |
| load-50 | Hook after each batch of tool calls (median) | 91 ms (75–104) | 90 ms (62–130) | -1% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 196 ms (178–209) | 167 ms (125–218) | -15% noise |
| load-50 | Hook before each tool call (slowest 1%) | 135 ms (97–172) | 173 ms (78–320) | +28% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 229 ms (211–252) | 183 ms (132–249) | -20% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 9 ms (5–11) | 11 ms (1–23) | +26% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 131 ms (107–165) | 131 ms (100–189) | -0% noise |
| load-50 | `squeal status` (slowest 5%) | 209 ms (177–249) | 201 ms (139–311) | -4% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1212 ms (1185–1246) | 1233 ms (1158–1337) | +2% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core | 0.3 % core (0.2–0.5) | -17% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 1.2 s (1.1–1.4) | 1.2 s (0.9–1.7) | -2% noise |
| load-50 | Daemon memory, peak | 398 MiB (361–458) | 381 MiB (357–401) | -4% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1080 MiB (1059–1094) | 1065 MiB (1021–1091) | -1% noise |
| load-50 | Store process memory, peak | 153 MiB (150–155) | 161 MiB (150–167) | +5% noise |
| load-50 | Store writes that held the lock over 250 ms | 0.7 (0–1) | 0 | -100% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 302 ms (274–329) | n/a |  |
| load-50 | Logged lock holds, total | 0.2 s (0–0.3) | 0 s | -100% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.2 s (0.2–0.3) | -13% noise |
| load-50 | `squeal impact` memory, peak | 146 MiB (137–151) | 145 MiB (129–158) | -1% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 20 of 24 cells: ref@0.1.737-r1 84 ms ⚠️, ref@0.1.737-r2 95 ms ⚠️, ref@0.1.739-r1 85 ms ⚠️, ref@0.1.739-r2 94 ms ⚠️, ref@0.1.739-r3 108 ms ⚠️, size-l@0.1.737-r1 130 ms ⚠️, size-l@0.1.737-r2 100 ms ⚠️, size-l@0.1.739-r2 89 ms ⚠️, size-l@0.1.739-r3 88 ms ⚠️, wt-3@0.1.737-r1 107 ms ⚠️, wt-3@0.1.737-r2 106 ms ⚠️, wt-3@0.1.737-r3 130 ms ⚠️, wt-3@0.1.739-r1 107 ms ⚠️, wt-3@0.1.739-r2 140 ms ⚠️, wt-3@0.1.739-r3 194 ms ⚠️, load-50@0.1.737-r1 134 ms ⚠️, load-50@0.1.737-r2 121 ms ⚠️, load-50@0.1.737-r3 92 ms ⚠️, load-50@0.1.739-r1 230 ms ❌, load-50@0.1.739-r2 114 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.737-r1 91 ms ⚠️, ref@0.1.737-r2 104 ms ⚠️, ref@0.1.737-r3 115 ms ⚠️, ref@0.1.739-r1 119 ms ⚠️, ref@0.1.739-r2 134 ms ⚠️, ref@0.1.739-r3 135 ms ⚠️, size-l@0.1.737-r1 363 ms ❌, size-l@0.1.737-r2 285 ms ❌, size-l@0.1.737-r3 196 ms ⚠️, size-l@0.1.739-r1 199 ms ⚠️, size-l@0.1.739-r2 252 ms ❌, size-l@0.1.739-r3 240 ms ❌, wt-3@0.1.737-r1 183 ms ⚠️, wt-3@0.1.737-r2 147 ms ⚠️, wt-3@0.1.737-r3 192 ms ⚠️, wt-3@0.1.739-r1 160 ms ⚠️, wt-3@0.1.739-r2 170 ms ⚠️, wt-3@0.1.739-r3 276 ms ❌, load-50@0.1.737-r1 209 ms ❌, load-50@0.1.737-r2 178 ms ⚠️, load-50@0.1.737-r3 201 ms ❌, load-50@0.1.739-r1 218 ms ❌, load-50@0.1.739-r2 158 ms ⚠️, load-50@0.1.739-r3 125 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 2 of 24 cells: wt-3@0.1.739-r3 302 ms ⚠️, load-50@0.1.739-r1 311 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 2 of 24 cells: size-l@0.1.737-r1 324 ms ⚠️, load-50@0.1.739-r1 376 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 12 of 24 cells: ref@0.1.737-r1 1.32 x ⚠️, ref@0.1.739-r2 1.38 x ⚠️, ref@0.1.739-r3 1.42 x ⚠️, size-l@0.1.737-r1 1.51 x ⚠️, size-l@0.1.739-r2 1.76 x ⚠️, size-l@0.1.739-r3 1.30 x ⚠️, load-50@0.1.737-r1 1.36 x ⚠️, load-50@0.1.737-r2 1.68 x ⚠️, load-50@0.1.737-r3 1.62 x ⚠️, load-50@0.1.739-r1 1.46 x ⚠️, load-50@0.1.739-r2 1.47 x ⚠️, load-50@0.1.739-r3 1.38 x ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 3 of 24 cells: size-l@0.1.737-r1 195 s ⚠️, size-l@0.1.739-r1 228 s ⚠️, size-l@0.1.739-r2 202 s ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.737-r1 474 MiB ⚠️, ref@0.1.737-r2 401 MiB ⚠️, ref@0.1.737-r3 473 MiB ⚠️, ref@0.1.739-r1 399 MiB ⚠️, ref@0.1.739-r2 356 MiB ⚠️, ref@0.1.739-r3 416 MiB ⚠️, size-l@0.1.737-r1 674 MiB ❌, size-l@0.1.737-r2 613 MiB ❌, size-l@0.1.737-r3 548 MiB ⚠️, size-l@0.1.739-r1 599 MiB ⚠️, size-l@0.1.739-r2 555 MiB ⚠️, size-l@0.1.739-r3 630 MiB ❌, wt-3@0.1.737-r1 403 MiB ⚠️, wt-3@0.1.737-r2 417 MiB ⚠️, wt-3@0.1.737-r3 378 MiB ⚠️, wt-3@0.1.739-r1 386 MiB ⚠️, wt-3@0.1.739-r2 361 MiB ⚠️, wt-3@0.1.739-r3 407 MiB ⚠️, load-50@0.1.737-r1 458 MiB ⚠️, load-50@0.1.737-r2 361 MiB ⚠️, load-50@0.1.737-r3 375 MiB ⚠️, load-50@0.1.739-r1 385 MiB ⚠️, load-50@0.1.739-r2 357 MiB ⚠️, load-50@0.1.739-r3 401 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.737-r1 1537 MiB ⚠️, size-l@0.1.737-r2 1427 MiB ⚠️, size-l@0.1.737-r3 1374 MiB ⚠️, size-l@0.1.739-r1 1384 MiB ⚠️, size-l@0.1.739-r2 1410 MiB ⚠️, size-l@0.1.739-r3 1458 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 14 of 24 cells: ref@0.1.737-r3 1 ⚠️, size-l@0.1.737-r1 13 ❌, size-l@0.1.737-r2 9 ❌, size-l@0.1.737-r3 10 ❌, size-l@0.1.739-r1 11 ❌, size-l@0.1.739-r2 13 ❌, size-l@0.1.739-r3 11 ❌, wt-3@0.1.737-r2 2 ⚠️, wt-3@0.1.737-r3 3 ⚠️, wt-3@0.1.739-r1 3 ⚠️, wt-3@0.1.739-r2 3 ⚠️, wt-3@0.1.739-r3 4 ❌, load-50@0.1.737-r1 1 ⚠️, load-50@0.1.737-r2 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.737-r1: SHA-256 2391→2275 MiB/s, steal 0.1%
- ref@0.1.737-r2: SHA-256 2355→2105 MiB/s, steal 0.3%
- ref@0.1.737-r3: SHA-256 2294→2327 MiB/s, steal 0.1%
- ref@0.1.739-r1: SHA-256 2342→2408 MiB/s, steal 0.1%
- ref@0.1.739-r2: SHA-256 2414→2417 MiB/s, steal 0.2%
- ref@0.1.739-r3: SHA-256 2314→2288 MiB/s, steal 0.8%
- size-l@0.1.737-r1: SHA-256 2290→2265 MiB/s, steal 3.5%
- size-l@0.1.737-r2: SHA-256 2265→2073 MiB/s, steal 0.4%
- size-l@0.1.737-r3: SHA-256 2275→2367 MiB/s, steal 0.7%
- size-l@0.1.739-r1: SHA-256 2261→2076 MiB/s, steal 3.2%
- size-l@0.1.739-r2: SHA-256 2211→2169 MiB/s, steal 5.3%
- size-l@0.1.739-r3: SHA-256 2161→2075 MiB/s, steal 0.7%
- wt-3@0.1.737-r1: SHA-256 2355→2334 MiB/s, steal 0.2%
- wt-3@0.1.737-r2: SHA-256 2330→2397 MiB/s, steal 1.0%
- wt-3@0.1.737-r3: SHA-256 2439→2131 MiB/s, steal 1.7%
- wt-3@0.1.739-r1: SHA-256 2386→2418 MiB/s, steal 0.4%
- wt-3@0.1.739-r2: SHA-256 2399→2311 MiB/s, steal 0.7%
- wt-3@0.1.739-r3: SHA-256 2196→2422 MiB/s, steal 2.7%
- load-50@0.1.737-r1: SHA-256 2329→2194 MiB/s, steal 0.8%
- load-50@0.1.737-r2: SHA-256 2118→2245 MiB/s, steal 0.9%
- load-50@0.1.737-r3: SHA-256 2393→2425 MiB/s, steal 0.2%
- load-50@0.1.739-r1: SHA-256 2375→2446 MiB/s, steal 1.7%
- load-50@0.1.739-r2: SHA-256 2206→2505 MiB/s, steal 0.2%
- load-50@0.1.739-r3: SHA-256 2519→2371 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.737-r1 | ref@0.1.737-r2 | ref@0.1.737-r3 | ref@0.1.739-r1 | ref@0.1.739-r2 | ref@0.1.739-r3 | size-l@0.1.737-r1 | size-l@0.1.737-r2 | size-l@0.1.737-r3 | size-l@0.1.739-r1 | size-l@0.1.739-r2 | size-l@0.1.739-r3 | wt-3@0.1.737-r1 | wt-3@0.1.737-r2 | wt-3@0.1.737-r3 | wt-3@0.1.739-r1 | wt-3@0.1.739-r2 | wt-3@0.1.739-r3 | load-50@0.1.737-r1 | load-50@0.1.737-r2 | load-50@0.1.737-r3 | load-50@0.1.739-r1 | load-50@0.1.739-r2 | load-50@0.1.739-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 47 ms | 58 ms | 47 ms | 52 ms | 55 ms | 67 ms | 73 ms | 65 ms | 46 ms | 52 ms | 65 ms | 55 ms | 53 ms | 61 ms | 71 ms | 57 ms | 67 ms | 84 ms | 67 ms | 64 ms | 61 ms | 108 ms | 56 ms | 48 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 84 ms ⚠️ | 95 ms ⚠️ | 76 ms ✅ | 85 ms ⚠️ | 94 ms ⚠️ | 108 ms ⚠️ | 130 ms ⚠️ | 100 ms ⚠️ | 76 ms ✅ | 66 ms ✅ | 89 ms ⚠️ | 88 ms ⚠️ | 107 ms ⚠️ | 106 ms ⚠️ | 130 ms ⚠️ | 107 ms ⚠️ | 140 ms ⚠️ | 194 ms ⚠️ | 134 ms ⚠️ | 121 ms ⚠️ | 92 ms ⚠️ | 230 ms ❌ | 114 ms ⚠️ | 77 ms ✅ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 61 ms | 75 ms | 66 ms | 76 ms | 74 ms | 87 ms | 126 ms | 104 ms | 68 ms | 77 ms | 86 ms | 83 ms | 71 ms | 80 ms | 92 ms | 76 ms | 98 ms | 124 ms | 104 ms | 94 ms | 75 ms | 130 ms | 78 ms | 62 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 91 ms ⚠️ | 104 ms ⚠️ | 115 ms ⚠️ | 119 ms ⚠️ | 134 ms ⚠️ | 135 ms ⚠️ | 363 ms ❌ | 285 ms ❌ | 196 ms ⚠️ | 199 ms ⚠️ | 252 ms ❌ | 240 ms ❌ | 183 ms ⚠️ | 147 ms ⚠️ | 192 ms ⚠️ | 160 ms ⚠️ | 170 ms ⚠️ | 276 ms ❌ | 209 ms ❌ | 178 ms ⚠️ | 201 ms ❌ | 218 ms ❌ | 158 ms ⚠️ | 125 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 90 ms | 106 ms | 114 ms | 99 ms | 106 ms | 118 ms | 281 ms | 228 ms | 123 ms | 121 ms | 176 ms | 197 ms | 131 ms | 132 ms | 174 ms | 142 ms | 221 ms | 345 ms | 137 ms | 172 ms | 97 ms | 320 ms | 120 ms | 78 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 92 ms | 108 ms | 124 ms | 103 ms | 109 ms | 120 ms | 318 ms | 260 ms | 134 ms | 135 ms | 198 ms | 224 ms | 133 ms | 138 ms | 227 ms | 159 ms | 247 ms | 510 ms | 138 ms | 185 ms | 98 ms | 342 ms | 122 ms | 78 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 107 ms | 132 ms | 170 ms | 135 ms | 139 ms | 214 ms | 393 ms | 304 ms | 226 ms | 228 ms | 260 ms | 262 ms | 203 ms | 151 ms | 219 ms | 185 ms | 202 ms | 346 ms | 252 ms | 211 ms | 225 ms | 249 ms | 169 ms | 132 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 112 ms | 141 ms | 188 ms | 140 ms | 139 ms | 239 ms | 402 ms | 309 ms | 234 ms | 235 ms | 261 ms | 266 ms | 205 ms | 159 ms | 243 ms | 190 ms | 205 ms | 494 ms | 264 ms | 215 ms | 228 ms | 257 ms | 173 ms | 134 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 3 ms | 9 ms | 5 ms | 1 ms | 36 ms | 14 ms | 39 ms | 48 ms | 31 ms | 26 ms | 19 ms | 5 ms | 5 ms | 45 ms | 30 ms | 34 ms | 252 ms | 11 ms | 5 ms | 7 ms | 23 ms | 10 ms | 1 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 3 ms | 9 ms | 5 ms | 1 ms | 36 ms | 14 ms | 39 ms | 48 ms | 31 ms | 26 ms | 19 ms | 5 ms | 5 ms | 45 ms | 30 ms | 34 ms | 252 ms | 11 ms | 5 ms | 11 ms | 23 ms | 10 ms | 1 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 82 ms ✅ | 79 ms ✅ | 99 ms ✅ | 84 ms ✅ | 87 ms ✅ | 130 ms ✅ | 308 ms ✅ | 186 ms ✅ | 162 ms ✅ | 195 ms ✅ | 213 ms ✅ | 232 ms ✅ | 123 ms ✅ | 160 ms ✅ | 148 ms ✅ | 111 ms ✅ | 139 ms ✅ | 117 ms ✅ | 107 ms ✅ | 122 ms ✅ | 165 ms ✅ | 100 ms ✅ | 189 ms ✅ | 104 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 102 ms ✅ | 162 ms ✅ | 132 ms ✅ | 90 ms ✅ | 95 ms ✅ | 140 ms ✅ | 230 ms ✅ | 297 ms ✅ | 282 ms ✅ | 468 ms ✅ | 401 ms ✅ | 312 ms ✅ | 136 ms ✅ | 131 ms ✅ | 206 ms ✅ | 241 ms ✅ | 198 ms ✅ | 358 ms ✅ | 117 ms ✅ | 167 ms ✅ | 141 ms ✅ | 120 ms ✅ | 77 ms ✅ | 91 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 115 ms ✅ | 149 ms ✅ | 132 ms ✅ | 140 ms ✅ | 167 ms ✅ | 181 ms ✅ | 290 ms ✅ | 244 ms ✅ | 216 ms ✅ | 154 ms ✅ | 223 ms ✅ | 189 ms ✅ | 220 ms ✅ | 214 ms ✅ | 246 ms ✅ | 182 ms ✅ | 266 ms ✅ | 302 ms ⚠️ | 249 ms ✅ | 202 ms ✅ | 177 ms ✅ | 311 ms ⚠️ | 153 ms ✅ | 139 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 114 ms ✅ | 155 ms ✅ | 155 ms ✅ | 166 ms ✅ | 195 ms ✅ | 176 ms ✅ | 324 ms ⚠️ | 249 ms ✅ | 210 ms ✅ | 206 ms ✅ | 204 ms ✅ | 184 ms ✅ | 209 ms ✅ | 240 ms ✅ | 272 ms ✅ | 199 ms ✅ | 238 ms ✅ | 298 ms ✅ | 245 ms ✅ | 222 ms ✅ | 173 ms ✅ | 376 ms ⚠️ | 164 ms ✅ | 131 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 378 ms ✅ | 403 ms ✅ | 491 ms ✅ | 283 ms ✅ | 397 ms ✅ | 485 ms ✅ | 809 ms ✅ | 383 ms ✅ | 675 ms ✅ | 393 ms ✅ | 492 ms ✅ | 752 ms ✅ | 310 ms ✅ | 447 ms ✅ | 306 ms ✅ | 379 ms ✅ | 377 ms ✅ | 579 ms ✅ | 428 ms ✅ | 658 ms ✅ | 479 ms ✅ | 458 ms ✅ | 556 ms ✅ | 412 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 307 ms ✅ | 419 ms ✅ | 315 ms ✅ | 329 ms ✅ | 277 ms ✅ | 398 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.32 x ⚠️ | 1.19 x ✅ | 1.16 x ✅ | 1.26 x ✅ | 1.38 x ⚠️ | 1.42 x ⚠️ | 1.51 x ⚠️ | 1.23 x ✅ | 1.17 x ✅ | 1.20 x ✅ | 1.76 x ⚠️ | 1.30 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | 1.36 x ⚠️ | 1.68 x ⚠️ | 1.62 x ⚠️ | 1.46 x ⚠️ | 1.47 x ⚠️ | 1.38 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 40 s | 43 s | 43 s | 37 s | 44 s | 52 s | 264 s | 158 s | 172 s | 166 s | 264 s | 201 s | 42 s | 52 s | 41 s | 43 s | 42 s | 55 s | 68 s | 79 s | 73 s | 62 s | 67 s | 54 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1123 ms ✅ | 1162 ms ✅ | 1147 ms ✅ | 1174 ms ✅ | 1194 ms ✅ | 1190 ms ✅ | 1478 ms ✅ | 1344 ms ✅ | 1241 ms ✅ | 1228 ms ✅ | 1300 ms ✅ | 1309 ms ✅ | 1171 ms ✅ | 1200 ms ✅ | 1224 ms ✅ | 1205 ms ✅ | 1225 ms ✅ | 1298 ms ✅ | 1246 ms ✅ | 1185 ms ✅ | 1206 ms ✅ | 1337 ms ✅ | 1205 ms ✅ | 1158 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1459 ms ✅ | 1502 ms ✅ | 1557 ms ✅ | 1535 ms ✅ | 1500 ms ✅ | 1528 ms ✅ | 2401 ms ✅ | 2330 ms ✅ | 1696 ms ✅ | 1805 ms ✅ | 1789 ms ✅ | 2165 ms ✅ | 1475 ms ✅ | 1512 ms ✅ | 1547 ms ✅ | 1509 ms ✅ | 1577 ms ✅ | 1628 ms ✅ | 2278 ms ✅ | 2242 ms ✅ | 1568 ms ✅ | 2340 ms ✅ | 1654 ms ✅ | 1524 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3486 ms ✅ | 4569 ms ✅ | 3526 ms ✅ | 4095 ms ✅ | 4551 ms ✅ | 5639 ms ✅ | 7040 ms ✅ | 5876 ms ✅ | 4115 ms ✅ | 4160 ms ✅ | 4740 ms ✅ | 4715 ms ✅ | 5148 ms ✅ | 4574 ms ✅ | 5660 ms ✅ | 4657 ms ✅ | 5228 ms ✅ | 6801 ms ✅ | 6302 ms ✅ | 5265 ms ✅ | 5609 ms ✅ | 6912 ms ✅ | 5182 ms ✅ | 4532 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 39 s ✅ | 47 s ✅ | 44 s ✅ | 37 s ✅ | 41 s ✅ | 54 s ✅ | 195 s ⚠️ | 177 s ✅ | 169 s ✅ | 228 s ⚠️ | 202 s ⚠️ | 170 s ✅ | 122 s ✅ | 127 s ✅ | 158 s ✅ | 129 s ✅ | 130 s ✅ | 139 s ✅ | 124 s ✅ | 68 s ✅ | 55 s ✅ | 67 s ✅ | 59 s ✅ | 58 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.1 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.7 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 474 MiB ⚠️ | 401 MiB ⚠️ | 473 MiB ⚠️ | 399 MiB ⚠️ | 356 MiB ⚠️ | 416 MiB ⚠️ | 674 MiB ❌ | 613 MiB ❌ | 548 MiB ⚠️ | 599 MiB ⚠️ | 555 MiB ⚠️ | 630 MiB ❌ | 403 MiB ⚠️ | 417 MiB ⚠️ | 378 MiB ⚠️ | 386 MiB ⚠️ | 361 MiB ⚠️ | 407 MiB ⚠️ | 458 MiB ⚠️ | 361 MiB ⚠️ | 375 MiB ⚠️ | 385 MiB ⚠️ | 357 MiB ⚠️ | 401 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1155 MiB ✅ | 1089 MiB ✅ | 1087 MiB ✅ | 1070 MiB ✅ | 1049 MiB ✅ | 1056 MiB ✅ | 1537 MiB ⚠️ | 1427 MiB ⚠️ | 1374 MiB ⚠️ | 1384 MiB ⚠️ | 1410 MiB ⚠️ | 1458 MiB ⚠️ | 683 MiB ✅ | 714 MiB ✅ | 717 MiB ✅ | 729 MiB ✅ | 779 MiB ✅ | 784 MiB ✅ | 1087 MiB ✅ | 1094 MiB ✅ | 1059 MiB ✅ | 1091 MiB ✅ | 1021 MiB ✅ | 1083 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 1.2 s | 1.1 s | 1.0 s | 1.1 s | 1.5 s | 3.4 s | 2.7 s | 2.2 s | 3.2 s | 3.0 s | 2.4 s | 0.3 s | 0.3 s | 0.5 s | 0.3 s | 0.4 s | 0.4 s | 1.4 s | 1.2 s | 1.1 s | 1.7 s | 1.0 s | 0.9 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.7 s | 0.9 s | 1.0 s | 0.9 s | 1.0 s | 1.2 s | 4.7 s | 3.4 s | 2.8 s | 4.2 s | 3.8 s | 2.9 s | 2.1 s | 2.4 s | 2.7 s | 2.4 s | 2.8 s | 3.5 s | 1.2 s | 1.0 s | 1.0 s | 1.6 s | 0.9 s | 0.8 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 150 MiB | 168 MiB | 152 MiB | 150 MiB | 148 MiB | 148 MiB | 246 MiB | 245 MiB | 272 MiB | 244 MiB | 270 MiB | 255 MiB | 202 MiB | 195 MiB | 205 MiB | 219 MiB | 209 MiB | 199 MiB | 155 MiB | 150 MiB | 153 MiB | 165 MiB | 167 MiB | 150 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 13 ❌ | 9 ❌ | 10 ❌ | 11 ❌ | 13 ❌ | 11 ❌ | 0 ✅ | 2 ⚠️ | 3 ⚠️ | 3 ⚠️ | 3 ⚠️ | 4 ❌ | 1 ⚠️ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 18 MiB | 19 MiB | 18 MiB | 20 MiB | 18 MiB | 56 MiB | 61 MiB | 56 MiB | 61 MiB | 56 MiB | 56 MiB | 40 MiB | 34 MiB | 39 MiB | 37 MiB | 37 MiB | 36 MiB | 17 MiB | 18 MiB | 19 MiB | 18 MiB | 18 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms | 0 ms | 1 ms | 92 ms | 47 ms | 65 ms | 70 ms | 30 ms | 49 ms | 1 ms | 1 ms | 1 ms | 2 ms | 2 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.5 s | 1.7 s | 1.7 s | 1.4 s | 1.9 s | 2.3 s | 12 s | 6.1 s | 5.6 s | 10 s | 11 s | 7.0 s | 4.5 s | 4.6 s | 5.2 s | 4.4 s | 4.8 s | 7.6 s | 3.0 s | 3.2 s | 2.2 s | 4.4 s | 2.6 s | 1.7 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.4 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.6 s | 0.6 s | 0.5 s | 0.9 s | 1.0 s | 0.7 s | 0.3 s | 0.2 s | 0.4 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 141 MiB | 145 MiB | 151 MiB | 133 MiB | 150 MiB | 151 MiB | 228 MiB | 233 MiB | 245 MiB | 228 MiB | 236 MiB | 228 MiB | 124 MiB | 151 MiB | 129 MiB | 143 MiB | 136 MiB | 106 MiB | 137 MiB | 150 MiB | 151 MiB | 129 MiB | 148 MiB | 158 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | 251 ms | n/a | n/a | n/a | 1807 ms | 1844 ms | 1461 ms | 1698 ms | 1711 ms | 1551 ms | n/a | 308 ms | 340 ms | 272 ms | 314 ms | 283 ms | 274 ms | 329 ms | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0.3 s | 0 s | 0 s | 0 s | 5.5 s | 4.2 s | 4.0 s | 5.2 s | 5.3 s | 4.5 s | 0 s | 0.6 s | 0.9 s | 0.8 s | 0.9 s | 1.1 s | 0.3 s | 0.3 s | 0 s | 0 s | 0 s | 0 s |
