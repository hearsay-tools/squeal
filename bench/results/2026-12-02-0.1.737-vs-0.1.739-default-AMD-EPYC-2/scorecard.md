# Squeal performance scorecard

Squeal 0.1.737 vs 0.1.739 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2408 MiB/s · 2026-12-02T13:47:42.928Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 83 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 73 | 92 | 99 | 76 | 74 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.737-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.737-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.737-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| ref@0.1.739-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| ref@0.1.739-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.739-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| size-l@0.1.737-r1 | 2000 | 1 | 0% | 0 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| size-l@0.1.737-r2 | 2000 | 1 | 0% | 0 | ✅ | 70 | 63 | 88 | 100 | 50 | 50 |
| size-l@0.1.737-r3 | 2000 | 1 | 0% | 0 | ✅ | 73 | 75 | 100 | 90 | 50 | 50 |
| size-l@0.1.739-r1 | 2000 | 1 | 0% | 0 | ✅ | 71 | 75 | 88 | 90 | 50 | 50 |
| size-l@0.1.739-r2 | 2000 | 1 | 0% | 0 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| size-l@0.1.739-r3 | 2000 | 1 | 0% | 0 | ✅ | 68 | 63 | 75 | 100 | 50 | 50 |
| wt-3@0.1.737-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.737-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| wt-3@0.1.737-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.739-r1 | 500 | 3 | 0% | 0 | ✅ | 74 | 63 | 75 | 100 | 83 | 50 |
| wt-3@0.1.739-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.739-r3 | 500 | 3 | 0% | 0 | ✅ | 68 | 50 | 75 | 100 | 67 | 50 |
| load-50@0.1.737-r1 | 500 | 1 | 50% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| load-50@0.1.737-r2 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.737-r3 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.739-r1 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.739-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.739-r3 | 500 | 1 | 50% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |

## 0.1.737 compared with 0.1.739 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.737 | 3 | ✅ | 93 (92–94) |  |  |  |  |  |  |
| ref | 0.1.739 | 3 | ✅ | 93 (92–94) | +1 noise | +4 | +0 | +0 | +0 | +0 |
| size-l | 0.1.737 | 3 | ✅ | 74 (70–78) |  |  |  |  |  |  |
| size-l | 0.1.739 | 3 | ✅ | 72 (68–78) | -2 noise | +0 | -8 | +0 | +0 | +0 |
| wt-3 | 0.1.737 | 3 | ✅ | 85 (82–87) |  |  |  |  |  |  |
| wt-3 | 0.1.739 | 3 | ✅ | 76 (68–87) | -9 noise | -8 | -13 | +0 | -6 | -17 |
| load-50 | 0.1.737 | 3 | ✅ | 83 (82–87) |  |  |  |  |  |  |
| load-50 | 0.1.739 | 3 | ✅ | 87 (84–89) | +3 noise | +8 | +0 | +0 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.737 | 0.1.739 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 48 ms (47–50) | 44 ms (39–47) | -9% noise |
| ref | Hook before each tool call (slowest 5%) | 78 ms (75–84) | 73 ms (65–77) | -7% noise |
| ref | Hook after each batch of tool calls (median) | 63 ms (58–69) | 56 ms (49–62) | -12% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 97 ms (84–117) | 91 ms (84–102) | -6% noise |
| ref | Hook before each tool call (slowest 1%) | 87 ms (76–93) | 81 ms (67–89) | -6% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 117 ms (88–168) | 103 ms (101–108) | -12% noise |
| ref | Hook write wait for the daemon main thread (longest) | 14 ms (1–39) | 8 ms (1–13) | -41% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 103 ms (81–128) | 92 ms (84–104) | -10% noise |
| ref | `squeal status` (slowest 5%) | 166 ms (133–200) | 117 ms (101–127) | -29% |
| ref | Edit that breaks a test until the agent is told (median) | 1149 ms (1137–1169) | 1134 ms (1123–1141) | -1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.1–0.2) | 0.3 % core (0.1–0.3) | +47% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (0.9–1.1) | 0.8 s (0.7–0.9) | -17% noise |
| ref | Daemon memory, peak | 418 MiB (405–436) | 404 MiB (401–408) | -4% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1101 MiB (1078–1139) | 1083 MiB (1052–1106) | -2% noise |
| ref | Store process memory, peak | 153 MiB (152–155) | 151 MiB (148–155) | -2% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -3% noise |
| ref | `squeal impact` memory, peak | 114 MiB (103–129) | 132 MiB (101–152) | +16% noise |
| size-l | Hook before each tool call (median) | 51 ms (48–53) | 48 ms (38–56) | -6% noise |
| size-l | Hook before each tool call (slowest 5%) | 76 ms (70–81) | 95 ms (80–108) | +25% noise |
| size-l | Hook after each batch of tool calls (median) | 81 ms (74–88) | 77 ms (57–96) | -5% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 219 ms (203–231) | 216 ms (149–299) | -1% noise |
| size-l | Hook before each tool call (slowest 1%) | 143 ms (131–159) | 173 ms (152–207) | +21% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 244 ms (218–276) | 247 ms (191–338) | +1% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 8.3 ms (5–15) | 40 ms (31–56) | +376% |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 194 ms (183–205) | 225 ms (177–301) | +16% noise |
| size-l | `squeal status` (slowest 5%) | 193 ms (169–214) | 252 ms (192–346) | +31% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1274 ms (1257–1299) | 1282 ms (1190–1379) | +1% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.4–0.5) | 0.4 % core (0.1–0.8) | +7% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 2.4 s (2.2–2.9) | 2.3 s (1.9–2.6) | -7% noise |
| size-l | Daemon memory, peak | 628 MiB (594–670) | 597 MiB (561–627) | -5% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1503 MiB (1482–1526) | 1450 MiB (1355–1599) | -4% noise |
| size-l | Store process memory, peak | 283 MiB (261–312) | 279 MiB (247–327) | -2% noise |
| size-l | Store writes that held the lock over 250 ms | 10 (8–11) | 7 (5–10) | -30% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1465 ms (1310–1661) | 1381 ms (1315–1462) | -6% noise |
| size-l | Logged lock holds, total | 4.1 s (3.5–4.8) | 3.1 s (2.4–4.2) | -24% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.6 s (0.4–0.8) | 0.7 s (0.4–0.9) | +12% noise |
| size-l | `squeal impact` memory, peak | 227 MiB (209–236) | 231 MiB (208–244) | +2% noise |
| wt-3 | Hook before each tool call (median) | 61 ms (51–76) | 91 ms (64–121) | +50% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 119 ms (95–134) | 172 ms (120–238) | +45% noise |
| wt-3 | Hook after each batch of tool calls (median) | 85 ms (72–111) | 125 ms (87–162) | +47% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 171 ms (122–236) | 248 ms (189–306) | +45% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 141 ms (120–169) | 242 ms (170–366) | +71% |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 206 ms (149–264) | 286 ms (221–352) | +39% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 13 ms (4–26) | 26 ms (20–35) | +93% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 185 ms (152–215) | 429 ms (120–622) | +132% noise |
| wt-3 | `squeal status` (slowest 5%) | 227 ms (155–318) | 294 ms (202–364) | +29% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1206 ms (1163–1276) | 1314 ms (1237–1414) | +9% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.8 % core (0.6–0.8) | 1.7 % core (0.7–3.8) | +128% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.3–0.4) | 0.5 s | +44% |
| wt-3 | Daemon memory, peak | 418 MiB (401–430) | 387 MiB (345–413) | -8% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 714 MiB (707–720) | 718 MiB (703–732) | +0% noise |
| wt-3 | Store process memory, peak | 180 MiB (168–194) | 203 MiB (200–209) | +13% |
| wt-3 | Store writes that held the lock over 250 ms | 2.3 (2–3) | 7 (1–13) | +200% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 379 ms (286–564) | 799 ms (269–1668) | +111% noise |
| wt-3 | Logged lock holds, total | 0.7 s (0.5–1.1) | 2.9 s (0.3–5.8) | +284% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.3–0.4) | 0.3 s (0.2–0.4) | -3% noise |
| wt-3 | `squeal impact` memory, peak | 133 MiB (126–137) | 137 MiB (133–145) | +3% noise |
| load-50 | Hook before each tool call (median) | 73 ms (62–86) | 61 ms (56–67) | -16% noise |
| load-50 | Hook before each tool call (slowest 5%) | 123 ms (85–148) | 96 ms (83–105) | -22% noise |
| load-50 | Hook after each batch of tool calls (median) | 103 ms (87–120) | 81 ms (75–84) | -22% |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 220 ms (177–247) | 164 ms (120–198) | -26% noise |
| load-50 | Hook before each tool call (slowest 1%) | 166 ms (123–197) | 104 ms (95–112) | -38% |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 277 ms (231–349) | 190 ms (136–253) | -31% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 17 ms (9–23) | 16 ms (3–36) | -8% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 132 ms (117–160) | 109 ms (93–126) | -18% noise |
| load-50 | `squeal status` (slowest 5%) | 217 ms (190–249) | 186 ms (157–241) | -14% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1254 ms (1211–1329) | 1214 ms (1173–1236) | -3% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.5) | 0.3 % core (0.2–0.3) | -37% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 1.4 s (1.1–1.7) | 1.2 s (1.0–1.4) | -15% noise |
| load-50 | Daemon memory, peak | 403 MiB (386–413) | 365 MiB (358–372) | -9% |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1063 MiB (1043–1095) | 1021 MiB (1017–1026) | -4% |
| load-50 | Store process memory, peak | 150 MiB (147–154) | 155 MiB (149–164) | +3% noise |
| load-50 | Store writes that held the lock over 250 ms | 1.3 (1–2) | 0.7 (0–1) | -50% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 331 ms (257–456) | 305 ms (269–341) | -8% noise |
| load-50 | Logged lock holds, total | 0.4 s (0.3–0.7) | 0.2 s (0–0.3) | -51% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.5) | 0.3 s (0.3–0.4) | -17% noise |
| load-50 | `squeal impact` memory, peak | 143 MiB (138–149) | 144 MiB (130–154) | +1% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 17 of 24 cells: ref@0.1.737-r1 84 ms ⚠️, size-l@0.1.737-r2 81 ms ⚠️, size-l@0.1.739-r1 97 ms ⚠️, size-l@0.1.739-r2 80 ms ⚠️, size-l@0.1.739-r3 108 ms ⚠️, wt-3@0.1.737-r1 95 ms ⚠️, wt-3@0.1.737-r2 134 ms ⚠️, wt-3@0.1.737-r3 127 ms ⚠️, wt-3@0.1.739-r1 157 ms ⚠️, wt-3@0.1.739-r2 120 ms ⚠️, wt-3@0.1.739-r3 238 ms ❌, load-50@0.1.737-r1 85 ms ⚠️, load-50@0.1.737-r2 137 ms ⚠️, load-50@0.1.737-r3 148 ms ⚠️, load-50@0.1.739-r1 105 ms ⚠️, load-50@0.1.739-r2 101 ms ⚠️, load-50@0.1.739-r3 83 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.737-r1 117 ms ⚠️, ref@0.1.737-r2 84 ms ⚠️, ref@0.1.737-r3 89 ms ⚠️, ref@0.1.739-r1 102 ms ⚠️, ref@0.1.739-r2 84 ms ⚠️, ref@0.1.739-r3 87 ms ⚠️, size-l@0.1.737-r1 222 ms ❌, size-l@0.1.737-r2 203 ms ❌, size-l@0.1.737-r3 231 ms ❌, size-l@0.1.739-r1 199 ms ⚠️, size-l@0.1.739-r2 149 ms ⚠️, size-l@0.1.739-r3 299 ms ❌, wt-3@0.1.737-r1 122 ms ⚠️, wt-3@0.1.737-r2 236 ms ❌, wt-3@0.1.737-r3 154 ms ⚠️, wt-3@0.1.739-r1 248 ms ❌, wt-3@0.1.739-r2 189 ms ⚠️, wt-3@0.1.739-r3 306 ms ❌, load-50@0.1.737-r1 177 ms ⚠️, load-50@0.1.737-r2 236 ms ❌, load-50@0.1.737-r3 247 ms ❌, load-50@0.1.739-r1 174 ms ⚠️, load-50@0.1.739-r2 198 ms ⚠️, load-50@0.1.739-r3 120 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 4 of 24 cells: size-l@0.1.739-r3 346 ms ⚠️, wt-3@0.1.737-r2 318 ms ⚠️, wt-3@0.1.739-r1 314 ms ⚠️, wt-3@0.1.739-r3 364 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 2 of 24 cells: wt-3@0.1.739-r1 301 ms ⚠️, wt-3@0.1.739-r3 348 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 9 of 24 cells: ref@0.1.737-r3 1.42 x ⚠️, ref@0.1.739-r1 1.32 x ⚠️, size-l@0.1.737-r2 1.40 x ⚠️, size-l@0.1.739-r1 1.44 x ⚠️, size-l@0.1.739-r3 1.34 x ⚠️, load-50@0.1.737-r2 1.48 x ⚠️, load-50@0.1.737-r3 1.68 x ⚠️, load-50@0.1.739-r1 1.61 x ⚠️, load-50@0.1.739-r2 1.64 x ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 2 of 24 cells: size-l@0.1.737-r3 202 s ⚠️, size-l@0.1.739-r1 184 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 24 cells: wt-3@0.1.739-r3 3.8 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.737-r1 415 MiB ⚠️, ref@0.1.737-r2 405 MiB ⚠️, ref@0.1.737-r3 436 MiB ⚠️, ref@0.1.739-r1 402 MiB ⚠️, ref@0.1.739-r2 401 MiB ⚠️, ref@0.1.739-r3 408 MiB ⚠️, size-l@0.1.737-r1 594 MiB ⚠️, size-l@0.1.737-r2 670 MiB ❌, size-l@0.1.737-r3 621 MiB ❌, size-l@0.1.739-r1 602 MiB ❌, size-l@0.1.739-r2 561 MiB ⚠️, size-l@0.1.739-r3 627 MiB ❌, wt-3@0.1.737-r1 430 MiB ⚠️, wt-3@0.1.737-r2 425 MiB ⚠️, wt-3@0.1.737-r3 401 MiB ⚠️, wt-3@0.1.739-r1 413 MiB ⚠️, wt-3@0.1.739-r2 402 MiB ⚠️, wt-3@0.1.739-r3 345 MiB ⚠️, load-50@0.1.737-r1 411 MiB ⚠️, load-50@0.1.737-r2 413 MiB ⚠️, load-50@0.1.737-r3 386 MiB ⚠️, load-50@0.1.739-r1 372 MiB ⚠️, load-50@0.1.739-r2 358 MiB ⚠️, load-50@0.1.739-r3 366 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.737-r1 1482 MiB ⚠️, size-l@0.1.737-r2 1526 MiB ⚠️, size-l@0.1.737-r3 1500 MiB ⚠️, size-l@0.1.739-r1 1396 MiB ⚠️, size-l@0.1.739-r2 1355 MiB ⚠️, size-l@0.1.739-r3 1599 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 17 of 24 cells: size-l@0.1.737-r1 11 ❌, size-l@0.1.737-r2 8 ❌, size-l@0.1.737-r3 11 ❌, size-l@0.1.739-r1 10 ❌, size-l@0.1.739-r2 5 ❌, size-l@0.1.739-r3 6 ❌, wt-3@0.1.737-r1 2 ⚠️, wt-3@0.1.737-r2 2 ⚠️, wt-3@0.1.737-r3 3 ⚠️, wt-3@0.1.739-r1 7 ❌, wt-3@0.1.739-r2 1 ⚠️, wt-3@0.1.739-r3 13 ❌, load-50@0.1.737-r1 1 ⚠️, load-50@0.1.737-r2 1 ⚠️, load-50@0.1.737-r3 2 ⚠️, load-50@0.1.739-r1 1 ⚠️, load-50@0.1.739-r3 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.737-r1: SHA-256 2162→2393 MiB/s, steal 0.1%
- ref@0.1.737-r2: SHA-256 2539→2402 MiB/s, steal 0.0%
- ref@0.1.737-r3: SHA-256 2414→2509 MiB/s, steal 0.1%
- ref@0.1.739-r1: SHA-256 2347→2507 MiB/s, steal 0.1%
- ref@0.1.739-r2: SHA-256 2548→2565 MiB/s, steal 0.0%
- ref@0.1.739-r3: SHA-256 2515→2424 MiB/s, steal 0.0%
- size-l@0.1.737-r1: SHA-256 2375→2476 MiB/s, steal 0.1%
- size-l@0.1.737-r2: SHA-256 2538→2553 MiB/s, steal 0.1%
- size-l@0.1.737-r3: SHA-256 2459→2177 MiB/s, steal 0.2%
- size-l@0.1.739-r1: SHA-256 2457→2298 MiB/s, steal 0.4%
- size-l@0.1.739-r2: SHA-256 2557→2434 MiB/s, steal 0.0%
- size-l@0.1.739-r3: SHA-256 2440→2336 MiB/s, steal 0.4%
- wt-3@0.1.737-r1: SHA-256 2179→2433 MiB/s, steal 1.6%
- wt-3@0.1.737-r2: SHA-256 2315→2158 MiB/s, steal 2.2%
- wt-3@0.1.737-r3: SHA-256 2057→2344 MiB/s, steal 2.3%
- wt-3@0.1.739-r1: SHA-256 2447→2219 MiB/s, steal 2.3%
- wt-3@0.1.739-r2: SHA-256 2276→2210 MiB/s, steal 0.5%
- wt-3@0.1.739-r3: SHA-256 2414→2411 MiB/s, steal 6.7%
- load-50@0.1.737-r1: SHA-256 2313→2315 MiB/s, steal 0.1%
- load-50@0.1.737-r2: SHA-256 2317→2323 MiB/s, steal 0.5%
- load-50@0.1.737-r3: SHA-256 2385→2239 MiB/s, steal 1.9%
- load-50@0.1.739-r1: SHA-256 2449→2309 MiB/s, steal 0.1%
- load-50@0.1.739-r2: SHA-256 2269→2276 MiB/s, steal 0.2%
- load-50@0.1.739-r3: SHA-256 2255→2350 MiB/s, steal 0.4%

## Every metric

| Metric | Healthy | Warn | ref@0.1.737-r1 | ref@0.1.737-r2 | ref@0.1.737-r3 | ref@0.1.739-r1 | ref@0.1.739-r2 | ref@0.1.739-r3 | size-l@0.1.737-r1 | size-l@0.1.737-r2 | size-l@0.1.737-r3 | size-l@0.1.739-r1 | size-l@0.1.739-r2 | size-l@0.1.739-r3 | wt-3@0.1.737-r1 | wt-3@0.1.737-r2 | wt-3@0.1.737-r3 | wt-3@0.1.739-r1 | wt-3@0.1.739-r2 | wt-3@0.1.739-r3 | load-50@0.1.737-r1 | load-50@0.1.737-r2 | load-50@0.1.737-r3 | load-50@0.1.739-r1 | load-50@0.1.739-r2 | load-50@0.1.739-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 50 ms | 47 ms | 48 ms | 47 ms | 39 ms | 46 ms | 48 ms | 51 ms | 53 ms | 49 ms | 38 ms | 56 ms | 51 ms | 76 ms | 55 ms | 89 ms | 64 ms | 121 ms | 62 ms | 71 ms | 86 ms | 62 ms | 67 ms | 56 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 84 ms ⚠️ | 76 ms ✅ | 75 ms ✅ | 77 ms ✅ | 65 ms ✅ | 77 ms ✅ | 70 ms ✅ | 81 ms ⚠️ | 79 ms ✅ | 97 ms ⚠️ | 80 ms ⚠️ | 108 ms ⚠️ | 95 ms ⚠️ | 134 ms ⚠️ | 127 ms ⚠️ | 157 ms ⚠️ | 120 ms ⚠️ | 238 ms ❌ | 85 ms ⚠️ | 137 ms ⚠️ | 148 ms ⚠️ | 105 ms ⚠️ | 101 ms ⚠️ | 83 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 69 ms | 58 ms | 63 ms | 57 ms | 49 ms | 62 ms | 74 ms | 82 ms | 88 ms | 79 ms | 57 ms | 96 ms | 73 ms | 111 ms | 72 ms | 127 ms | 87 ms | 162 ms | 87 ms | 103 ms | 120 ms | 84 ms | 83 ms | 75 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 117 ms ⚠️ | 84 ms ⚠️ | 89 ms ⚠️ | 102 ms ⚠️ | 84 ms ⚠️ | 87 ms ⚠️ | 222 ms ❌ | 203 ms ❌ | 231 ms ❌ | 199 ms ⚠️ | 149 ms ⚠️ | 299 ms ❌ | 122 ms ⚠️ | 236 ms ❌ | 154 ms ⚠️ | 248 ms ❌ | 189 ms ⚠️ | 306 ms ❌ | 177 ms ⚠️ | 236 ms ❌ | 247 ms ❌ | 174 ms ⚠️ | 198 ms ⚠️ | 120 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 93 ms | 76 ms | 90 ms | 89 ms | 67 ms | 88 ms | 131 ms | 159 ms | 139 ms | 160 ms | 152 ms | 207 ms | 120 ms | 169 ms | 135 ms | 190 ms | 170 ms | 366 ms | 123 ms | 179 ms | 197 ms | 112 ms | 104 ms | 95 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 95 ms | 76 ms | 94 ms | 92 ms | 67 ms | 91 ms | 146 ms | 178 ms | 155 ms | 176 ms | 169 ms | 232 ms | 128 ms | 190 ms | 137 ms | 217 ms | 200 ms | 383 ms | 133 ms | 189 ms | 209 ms | 113 ms | 105 ms | 98 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 168 ms | 88 ms | 97 ms | 108 ms | 101 ms | 101 ms | 238 ms | 218 ms | 276 ms | 214 ms | 191 ms | 338 ms | 149 ms | 264 ms | 204 ms | 285 ms | 221 ms | 352 ms | 231 ms | 252 ms | 349 ms | 182 ms | 253 ms | 136 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 185 ms | 89 ms | 99 ms | 109 ms | 107 ms | 105 ms | 242 ms | 220 ms | 287 ms | 219 ms | 203 ms | 350 ms | 162 ms | 272 ms | 209 ms | 339 ms | 232 ms | 387 ms | 246 ms | 252 ms | 384 ms | 184 ms | 272 ms | 141 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 39 ms | 1 ms | 1 ms | 10 ms | 1 ms | 13 ms | 5 ms | 15 ms | 5 ms | 32 ms | 56 ms | 31 ms | 4 ms | 26 ms | 10 ms | 35 ms | 20 ms | 22 ms | 23 ms | 20 ms | 9 ms | 36 ms | 9 ms | 3 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 39 ms | 1 ms | 1 ms | 10 ms | 1 ms | 13 ms | 5 ms | 15 ms | 5 ms | 32 ms | 56 ms | 31 ms | 4 ms | 26 ms | 10 ms | 35 ms | 20 ms | 22 ms | 23 ms | 20 ms | 9 ms | 36 ms | 9 ms | 3 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 81 ms ✅ | 101 ms ✅ | 128 ms ✅ | 84 ms ✅ | 89 ms ✅ | 104 ms ✅ | 193 ms ✅ | 205 ms ✅ | 183 ms ✅ | 198 ms ✅ | 177 ms ✅ | 301 ms ✅ | 152 ms ✅ | 215 ms ✅ | 187 ms ✅ | 622 ms ✅ | 120 ms ✅ | 545 ms ✅ | 119 ms ✅ | 117 ms ✅ | 160 ms ✅ | 93 ms ✅ | 126 ms ✅ | 108 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 150 ms ✅ | 79 ms ✅ | 81 ms ✅ | 110 ms ✅ | 70 ms ✅ | 86 ms ✅ | 214 ms ✅ | 184 ms ✅ | 333 ms ✅ | 380 ms ✅ | 214 ms ✅ | 209 ms ✅ | 123 ms ✅ | 254 ms ✅ | 192 ms ✅ | 284 ms ✅ | 176 ms ✅ | 142 ms ✅ | 159 ms ✅ | 191 ms ✅ | 248 ms ✅ | 188 ms ✅ | 168 ms ✅ | 119 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 200 ms ✅ | 133 ms ✅ | 164 ms ✅ | 124 ms ✅ | 101 ms ✅ | 127 ms ✅ | 194 ms ✅ | 169 ms ✅ | 214 ms ✅ | 217 ms ✅ | 192 ms ✅ | 346 ms ⚠️ | 155 ms ✅ | 318 ms ⚠️ | 207 ms ✅ | 314 ms ⚠️ | 202 ms ✅ | 364 ms ⚠️ | 190 ms ✅ | 213 ms ✅ | 249 ms ✅ | 157 ms ✅ | 241 ms ✅ | 161 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 166 ms ✅ | 146 ms ✅ | 160 ms ✅ | 115 ms ✅ | 116 ms ✅ | 151 ms ✅ | 184 ms ✅ | 178 ms ✅ | 225 ms ✅ | 196 ms ✅ | 193 ms ✅ | 289 ms ✅ | 172 ms ✅ | 284 ms ✅ | 240 ms ✅ | 301 ms ⚠️ | 173 ms ✅ | 348 ms ⚠️ | 176 ms ✅ | 207 ms ✅ | 232 ms ✅ | 165 ms ✅ | 198 ms ✅ | 147 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 292 ms ✅ | 306 ms ✅ | 369 ms ✅ | 486 ms ✅ | 291 ms ✅ | 294 ms ✅ | 481 ms ✅ | 297 ms ✅ | 386 ms ✅ | 650 ms ✅ | 283 ms ✅ | 403 ms ✅ | 697 ms ✅ | 424 ms ✅ | 828 ms ✅ | 402 ms ✅ | 568 ms ✅ | 744 ms ✅ | 383 ms ✅ | 517 ms ✅ | 483 ms ✅ | 409 ms ✅ | 522 ms ✅ | 610 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 643 ms ✅ | 460 ms ✅ | 512 ms ✅ | 259 ms ✅ | 426 ms ✅ | 928 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.16 x ✅ | 1.29 x ✅ | 1.42 x ⚠️ | 1.32 x ⚠️ | 1.24 x ✅ | 1.26 x ✅ | 1.17 x ✅ | 1.40 x ⚠️ | 1.23 x ✅ | 1.44 x ⚠️ | 1.23 x ✅ | 1.34 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | 1.19 x ✅ | 1.48 x ⚠️ | 1.68 x ⚠️ | 1.61 x ⚠️ | 1.64 x ⚠️ | 1.30 x ✅ |
| Full run with Squeal (`cmd.runAll`) | report |  | 37 s | 37 s | 42 s | 50 s | 35 s | 38 s | 146 s | 160 s | 150 s | 187 s | 142 s | 188 s | 69 s | 44 s | 70 s | 42 s | 53 s | 72 s | 56 s | 76 s | 70 s | 67 s | 78 s | 76 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1169 ms ✅ | 1137 ms ✅ | 1140 ms ✅ | 1138 ms ✅ | 1123 ms ✅ | 1141 ms ✅ | 1299 ms ✅ | 1267 ms ✅ | 1257 ms ✅ | 1276 ms ✅ | 1190 ms ✅ | 1379 ms ✅ | 1163 ms ✅ | 1276 ms ✅ | 1181 ms ✅ | 1290 ms ✅ | 1237 ms ✅ | 1414 ms ✅ | 1211 ms ✅ | 1221 ms ✅ | 1329 ms ✅ | 1232 ms ✅ | 1236 ms ✅ | 1173 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1556 ms ✅ | 1454 ms ✅ | 1499 ms ✅ | 1448 ms ✅ | 1436 ms ✅ | 1454 ms ✅ | 1644 ms ✅ | 1642 ms ✅ | 1658 ms ✅ | 1669 ms ✅ | 1580 ms ✅ | 2254 ms ✅ | 1540 ms ✅ | 1638 ms ✅ | 1565 ms ✅ | 1770 ms ✅ | 1488 ms ✅ | 1804 ms ✅ | 1713 ms ✅ | 2255 ms ✅ | 2258 ms ✅ | 1588 ms ✅ | 1774 ms ✅ | 1564 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4093 ms ✅ | 3512 ms ✅ | 4545 ms ✅ | 3499 ms ✅ | 3454 ms ✅ | 3462 ms ✅ | 4165 ms ✅ | 4621 ms ✅ | 4671 ms ✅ | 4669 ms ✅ | 3571 ms ✅ | 6453 ms ✅ | 4058 ms ✅ | 6322 ms ✅ | 4575 ms ✅ | 5816 ms ✅ | 4625 ms ✅ | 8576 ms ✅ | 5682 ms ✅ | 4633 ms ✅ | 6776 ms ✅ | 5256 ms ✅ | 6776 ms ✅ | 4576 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 44 s ✅ | 35 s ✅ | 38 s ✅ | 40 s ✅ | 33 s ✅ | 37 s ✅ | 162 s ✅ | 166 s ✅ | 202 s ⚠️ | 184 s ⚠️ | 148 s ✅ | 150 s ✅ | 126 s ✅ | 148 s ✅ | 124 s ✅ | 172 s ✅ | 132 s ✅ | 160 s ✅ | 67 s ✅ | 154 s ✅ | 151 s ✅ | 67 s ✅ | 69 s ✅ | 81 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.1 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.1 % core ✅ | 0.8 % core ✅ | 0.8 % core ✅ | 0.6 % core ✅ | 0.8 % core ✅ | 0.8 % core ✅ | 0.7 % core ✅ | 3.8 % core ⚠️ | 0.3 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 415 MiB ⚠️ | 405 MiB ⚠️ | 436 MiB ⚠️ | 402 MiB ⚠️ | 401 MiB ⚠️ | 408 MiB ⚠️ | 594 MiB ⚠️ | 670 MiB ❌ | 621 MiB ❌ | 602 MiB ❌ | 561 MiB ⚠️ | 627 MiB ❌ | 430 MiB ⚠️ | 425 MiB ⚠️ | 401 MiB ⚠️ | 413 MiB ⚠️ | 402 MiB ⚠️ | 345 MiB ⚠️ | 411 MiB ⚠️ | 413 MiB ⚠️ | 386 MiB ⚠️ | 372 MiB ⚠️ | 358 MiB ⚠️ | 366 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1087 MiB ✅ | 1078 MiB ✅ | 1139 MiB ✅ | 1106 MiB ✅ | 1052 MiB ✅ | 1092 MiB ✅ | 1482 MiB ⚠️ | 1526 MiB ⚠️ | 1500 MiB ⚠️ | 1396 MiB ⚠️ | 1355 MiB ⚠️ | 1599 MiB ⚠️ | 716 MiB ✅ | 720 MiB ✅ | 707 MiB ✅ | 719 MiB ✅ | 703 MiB ✅ | 732 MiB ✅ | 1051 MiB ✅ | 1043 MiB ✅ | 1095 MiB ✅ | 1021 MiB ✅ | 1026 MiB ✅ | 1017 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.1 s | 0.9 s | 1.0 s | 0.9 s | 0.7 s | 0.9 s | 2.3 s | 2.2 s | 2.9 s | 2.6 s | 1.9 s | 2.3 s | 0.3 s | 0.4 s | 0.3 s | 0.5 s | 0.5 s | 0.5 s | 1.1 s | 1.4 s | 1.7 s | 1.1 s | 1.4 s | 1.0 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.9 s | 0.7 s | 0.8 s | 0.7 s | 0.6 s | 0.7 s | 2.6 s | 2.8 s | 3.9 s | 3.4 s | 2.1 s | 3.2 s | 2.3 s | 3.5 s | 2.5 s | 4.2 s | 2.8 s | 5.3 s | 1.0 s | 1.3 s | 1.5 s | 1.0 s | 1.2 s | 0.9 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 152 MiB | 155 MiB | 153 MiB | 155 MiB | 150 MiB | 148 MiB | 312 MiB | 261 MiB | 277 MiB | 263 MiB | 247 MiB | 327 MiB | 168 MiB | 179 MiB | 194 MiB | 209 MiB | 200 MiB | 200 MiB | 154 MiB | 151 MiB | 147 MiB | 164 MiB | 152 MiB | 149 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 11 ❌ | 8 ❌ | 11 ❌ | 10 ❌ | 5 ❌ | 6 ❌ | 2 ⚠️ | 2 ⚠️ | 3 ⚠️ | 7 ❌ | 1 ⚠️ | 13 ❌ | 1 ⚠️ | 1 ⚠️ | 2 ⚠️ | 1 ⚠️ | 0 ✅ | 1 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 22 MiB | 22 MiB | 21 MiB | 19 MiB | 18 MiB | 18 MiB | 56 MiB | 56 MiB | 63 MiB | 62 MiB | 56 MiB | 61 MiB | 37 MiB | 40 MiB | 36 MiB | 39 MiB | 35 MiB | 39 MiB | 20 MiB | 19 MiB | 20 MiB | 18 MiB | 18 MiB | 19 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 1 ms | 0 ms | 1 ms | 2 ms | 0 ms | 2 ms | 0 ms | 2 ms | 1 ms | 4 ms | 0 ms | 90 ms | 47 ms | 133 ms | 45 ms | 58 ms | 2715 ms | 0 ms | 2 ms | 1 ms | 2 ms | 3 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.2 s | 1.2 s | 1.5 s | 3.3 s | 1.2 s | 1.7 s | 4.9 s | 5.0 s | 7.4 s | 7.6 s | 4.1 s | 9.2 s | 5.5 s | 7.0 s | 7.5 s | 7.7 s | 4.9 s | 24 s | 4.1 s | 2.9 s | 4.2 s | 2.2 s | 2.7 s | 2.5 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.5 s | 0.4 s | 0.8 s | 0.9 s | 0.4 s | 0.6 s | 0.3 s | 0.4 s | 0.3 s | 0.4 s | 0.2 s | 0.3 s | 0.3 s | 0.4 s | 0.5 s | 0.4 s | 0.3 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 129 MiB | 111 MiB | 103 MiB | 145 MiB | 101 MiB | 152 MiB | 236 MiB | 209 MiB | 235 MiB | 241 MiB | 208 MiB | 244 MiB | 126 MiB | 137 MiB | 137 MiB | 134 MiB | 145 MiB | 133 MiB | 138 MiB | 141 MiB | 149 MiB | 148 MiB | 154 MiB | 130 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 1310 ms | 1661 ms | 1425 ms | 1367 ms | 1315 ms | 1462 ms | 286 ms | 287 ms | 564 ms | 460 ms | 269 ms | 1668 ms | 280 ms | 257 ms | 456 ms | 341 ms | n/a | 269 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 4.0 s | 3.5 s | 4.8 s | 4.2 s | 2.4 s | 2.8 s | 0.5 s | 0.5 s | 1.1 s | 2.5 s | 0.3 s | 5.8 s | 0.3 s | 0.3 s | 0.7 s | 0.3 s | 0 s | 0.3 s |
