# Squeal performance scorecard

Squeal 0.1.702 vs 0.1.703 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1973 MiB/s · 2026-12-01T02:29:32.192Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 84 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 76 | 95 | 100 | 76 | 74 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.702-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.702-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.702-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.703-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.703-r2 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.703-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| size-l@0.1.702-r1 | 2000 | 1 | 0% | 0 | ✅ | 73 | 63 | 88 | 100 | 67 | 50 |
| size-l@0.1.702-r2 | 2000 | 1 | 0% | 0 | ✅ | 76 | 75 | 100 | 90 | 67 | 50 |
| size-l@0.1.702-r3 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.703-r1 | 2000 | 1 | 0% | 0 | ✅ | 75 | 75 | 100 | 100 | 50 | 50 |
| size-l@0.1.703-r2 | 2000 | 1 | 0% | 0 | ✅ | 74 | 88 | 100 | 100 | 33 | 50 |
| size-l@0.1.703-r3 | 2000 | 1 | 0% | 0 | ✅ | 75 | 75 | 100 | 100 | 50 | 50 |
| wt-3@0.1.702-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.702-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.702-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.703-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.703-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.703-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| load-50@0.1.702-r1 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.702-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.702-r3 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.703-r1 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.703-r2 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.703-r3 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |

## 0.1.702 compared with 0.1.703 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.702 | 3 | ✅ | 91 (89–92) |  |  |  |  |  |  |
| ref | 0.1.703 | 3 | ✅ | 89 (87–92) | -2 noise | +0 | +0 | +0 | +0 | -8 |
| size-l | 0.1.702 | 3 | ✅ | 77 (73–81) |  |  |  |  |  |  |
| size-l | 0.1.703 | 3 | ✅ | 75 (74–75) | -2 noise | +4 | +4 | +3 | -22 | +0 |
| wt-3 | 0.1.702 | 3 | ✅ | 83 (82–87) |  |  |  |  |  |  |
| wt-3 | 0.1.703 | 3 | ✅ | 83 (82–87) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| load-50 | 0.1.702 | 3 | ✅ | 88 (84–89) |  |  |  |  |  |  |
| load-50 | 0.1.703 | 3 | ✅ | 88 (84–89) | +0 noise | +0 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.702 | 0.1.703 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 60 ms (58–61) | 63 ms (57–67) | +5% noise |
| ref | Hook before each tool call (slowest 5%) | 109 ms (96–122) | 99 ms (92–106) | -10% noise |
| ref | Hook after each batch of tool calls (median) | 77 ms (71–82) | 79 ms (78–80) | +3% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 125 ms (119–132) | 124 ms (112–131) | -1% noise |
| ref | Hook before each tool call (slowest 1%) | 120 ms (109–128) | 116 ms (93–130) | -3% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 150 ms (140–168) | 134 ms (125–140) | -11% noise |
| ref | Hook write wait for the daemon main thread (longest) | 2 ms (1–4) | 1 ms | -50% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 136 ms (115–146) | 114 ms (96–142) | -16% noise |
| ref | `squeal status` (slowest 5%) | 174 ms (172–177) | 169 ms (156–179) | -3% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1170 ms (1157–1177) | 1173 ms (1155–1191) | +0% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.6) | 0.5 % core (0.3–0.8) | +48% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.3 s (1.2–1.3) | 1.2 s (1.2–1.3) | -2% noise |
| ref | Daemon memory, peak | 448 MiB (441–453) | 401 MiB (369–448) | -10% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1091 MiB (1043–1152) | 1055 MiB (1027–1070) | -3% noise |
| ref | Store process memory, peak | 158 MiB (152–166) | 159 MiB (153–164) | +1% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0.3 (0–1) |  |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | n/a | 317 ms |  |
| ref | Logged lock holds, total | 0 s | 0.1 s (0–0.3) |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.3 s (0.2–0.3) | -5% noise |
| ref | `squeal impact` memory, peak | 139 MiB (133–145) | 133 MiB (123–147) | -5% noise |
| size-l | Hook before each tool call (median) | 52 ms (46–56) | 54 ms (53–56) | +3% noise |
| size-l | Hook before each tool call (slowest 5%) | 80 ms (66–96) | 74 ms (72–77) | -7% noise |
| size-l | Hook after each batch of tool calls (median) | 91 ms (76–105) | 88 ms (85–90) | -4% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 220 ms (185–240) | 211 ms (199–226) | -4% noise |
| size-l | Hook before each tool call (slowest 1%) | 166 ms (134–210) | 138 ms (137–142) | -17% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 247 ms (219–264) | 234 ms (225–244) | -5% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 36 ms (27–43) | 14 ms (4–21) | -61% |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 242 ms (184–277) | 186 ms (169–203) | -23% noise |
| size-l | `squeal status` (slowest 5%) | 206 ms (165–227) | 188 ms (180–198) | -9% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1276 ms (1252–1290) | 1269 ms (1267–1271) | -1% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.8 % core (0.7–0.9) | 0.8 % core (0.6–1.0) | -2% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 2.6 s (2.4–2.7) | 2.6 s (2.5–2.6) | -0% noise |
| size-l | Daemon memory, peak | 562 MiB (539–579) | 639 MiB (631–653) | +14% |
| size-l | Daemon with its test runs, memory per worktree, peak | 1392 MiB (1366–1414) | 1450 MiB (1412–1476) | +4% noise |
| size-l | Store process memory, peak | 255 MiB (237–288) | 255 MiB (230–279) | +0% noise |
| size-l | Store writes that held the lock over 250 ms | 12 (11–13) | 13 (13–14) | +14% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1860 ms (1751–2036) | 1756 ms (1669–1828) | -6% noise |
| size-l | Logged lock holds, total | 5.3 s (5.0–5.5) | 5.6 s (5.3–5.8) | +5% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.7 s (0.6–0.7) | 0.6 s (0.5–0.6) | -16% noise |
| size-l | `squeal impact` memory, peak | 231 MiB (227–236) | 236 MiB (233–241) | +2% noise |
| wt-3 | Hook before each tool call (median) | 66 ms (55–72) | 60 ms (56–69) | -9% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 114 ms (102–127) | 105 ms (95–113) | -8% noise |
| wt-3 | Hook after each batch of tool calls (median) | 89 ms (77–99) | 84 ms (76–95) | -5% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 161 ms (128–185) | 160 ms (147–179) | -0% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 152 ms (138–161) | 142 ms (118–167) | -7% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 191 ms (155–221) | 199 ms (166–252) | +4% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 15 ms (10–25) | 20 ms (11–26) | +33% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 138 ms (112–159) | 128 ms (116–149) | -7% noise |
| wt-3 | `squeal status` (slowest 5%) | 259 ms (240–287) | 188 ms (171–203) | -27% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1215 ms (1177–1235) | 1199 ms (1171–1220) | -1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core (0.6–0.7) | 0.6 % core (0.6–0.7) | +3% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.3–0.4) | 0.3 s (0.3–0.4) | -10% noise |
| wt-3 | Daemon memory, peak | 404 MiB (375–443) | 394 MiB (375–414) | -2% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 714 MiB (686–740) | 709 MiB (679–744) | -1% noise |
| wt-3 | Store process memory, peak | 212 MiB (200–225) | 204 MiB (198–216) | -4% noise |
| wt-3 | Store writes that held the lock over 250 ms | 5 (3–6) | 4.3 (3–6) | -13% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 309 ms (287–323) | 319 ms (308–335) | +3% noise |
| wt-3 | Logged lock holds, total | 1.4 s (0.8–1.8) | 1.2 s (0.9–1.7) | -14% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.4) | 0.2 s | -31% |
| wt-3 | `squeal impact` memory, peak | 142 MiB (134–148) | 126 MiB (93–149) | -11% noise |
| load-50 | Hook before each tool call (median) | 61 ms (55–65) | 61 ms (55–73) | +1% noise |
| load-50 | Hook before each tool call (slowest 5%) | 108 ms (98–115) | 95 ms (83–106) | -12% noise |
| load-50 | Hook after each batch of tool calls (median) | 89 ms (80–96) | 87 ms (72–112) | -3% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 159 ms (139–170) | 161 ms (136–189) | +1% noise |
| load-50 | Hook before each tool call (slowest 1%) | 123 ms (102–142) | 110 ms (95–129) | -10% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 202 ms (186–216) | 193 ms (164–232) | -4% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 17 ms (7–34) | 10 ms (4–15) | -38% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 114 ms (110–117) | 147 ms (137–161) | +29% |
| load-50 | `squeal status` (slowest 5%) | 182 ms (171–189) | 196 ms (169–241) | +8% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1200 ms (1190–1212) | 1217 ms (1193–1253) | +1% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.3–0.6) | 0.4 % core (0.3–0.7) | -5% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 1.1 s (1.1–1.2) | 1.2 s (1.0–1.4) | +3% noise |
| load-50 | Daemon memory, peak | 419 MiB (389–456) | 409 MiB (380–427) | -2% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1055 MiB (1014–1082) | 1046 MiB (1029–1066) | -1% noise |
| load-50 | Store process memory, peak | 153 MiB (148–163) | 153 MiB (152–154) | -0% noise |
| load-50 | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0.3 (0–1) | +0% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 253 ms | 282 ms | +11% |
| load-50 | Logged lock holds, total | 0.1 s (0–0.3) | 0.1 s (0–0.3) | +11% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.3 s (0.2–0.4) | +17% noise |
| load-50 | `squeal impact` memory, peak | 137 MiB (126–149) | 146 MiB (142–153) | +6% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 19 of 24 cells: ref@0.1.702-r1 122 ms ⚠️, ref@0.1.702-r2 96 ms ⚠️, ref@0.1.702-r3 109 ms ⚠️, ref@0.1.703-r1 106 ms ⚠️, ref@0.1.703-r2 98 ms ⚠️, ref@0.1.703-r3 92 ms ⚠️, size-l@0.1.702-r1 96 ms ⚠️, wt-3@0.1.702-r1 102 ms ⚠️, wt-3@0.1.702-r2 114 ms ⚠️, wt-3@0.1.702-r3 127 ms ⚠️, wt-3@0.1.703-r1 106 ms ⚠️, wt-3@0.1.703-r2 95 ms ⚠️, wt-3@0.1.703-r3 113 ms ⚠️, load-50@0.1.702-r1 98 ms ⚠️, load-50@0.1.702-r2 111 ms ⚠️, load-50@0.1.702-r3 115 ms ⚠️, load-50@0.1.703-r1 83 ms ⚠️, load-50@0.1.703-r2 95 ms ⚠️, load-50@0.1.703-r3 106 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.702-r1 119 ms ⚠️, ref@0.1.702-r2 132 ms ⚠️, ref@0.1.702-r3 124 ms ⚠️, ref@0.1.703-r1 131 ms ⚠️, ref@0.1.703-r2 128 ms ⚠️, ref@0.1.703-r3 112 ms ⚠️, size-l@0.1.702-r1 234 ms ❌, size-l@0.1.702-r2 240 ms ❌, size-l@0.1.702-r3 185 ms ⚠️, size-l@0.1.703-r1 226 ms ❌, size-l@0.1.703-r2 199 ms ⚠️, size-l@0.1.703-r3 208 ms ❌, wt-3@0.1.702-r1 128 ms ⚠️, wt-3@0.1.702-r2 185 ms ⚠️, wt-3@0.1.702-r3 169 ms ⚠️, wt-3@0.1.703-r1 147 ms ⚠️, wt-3@0.1.703-r2 179 ms ⚠️, wt-3@0.1.703-r3 154 ms ⚠️, load-50@0.1.702-r1 168 ms ⚠️, load-50@0.1.702-r2 139 ms ⚠️, load-50@0.1.702-r3 170 ms ⚠️, load-50@0.1.703-r1 136 ms ⚠️, load-50@0.1.703-r2 158 ms ⚠️, load-50@0.1.703-r3 189 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 9 of 24 cells: ref@0.1.702-r2 1.39 x ⚠️, ref@0.1.703-r1 1.34 x ⚠️, size-l@0.1.702-r1 1.33 x ⚠️, load-50@0.1.702-r1 1.40 x ⚠️, load-50@0.1.702-r2 1.46 x ⚠️, load-50@0.1.702-r3 1.32 x ⚠️, load-50@0.1.703-r1 1.37 x ⚠️, load-50@0.1.703-r2 1.37 x ⚠️, load-50@0.1.703-r3 1.64 x ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 1 of 24 cells: size-l@0.1.702-r2 187 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 24 cells: size-l@0.1.703-r2 1.0 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.702-r1 449 MiB ⚠️, ref@0.1.702-r2 441 MiB ⚠️, ref@0.1.702-r3 453 MiB ⚠️, ref@0.1.703-r1 369 MiB ⚠️, ref@0.1.703-r2 386 MiB ⚠️, ref@0.1.703-r3 448 MiB ⚠️, size-l@0.1.702-r1 579 MiB ⚠️, size-l@0.1.702-r2 568 MiB ⚠️, size-l@0.1.702-r3 539 MiB ⚠️, size-l@0.1.703-r1 631 MiB ❌, size-l@0.1.703-r2 632 MiB ❌, size-l@0.1.703-r3 653 MiB ❌, wt-3@0.1.702-r1 393 MiB ⚠️, wt-3@0.1.702-r2 443 MiB ⚠️, wt-3@0.1.702-r3 375 MiB ⚠️, wt-3@0.1.703-r1 392 MiB ⚠️, wt-3@0.1.703-r2 375 MiB ⚠️, wt-3@0.1.703-r3 414 MiB ⚠️, load-50@0.1.702-r1 456 MiB ⚠️, load-50@0.1.702-r2 389 MiB ⚠️, load-50@0.1.702-r3 412 MiB ⚠️, load-50@0.1.703-r1 420 MiB ⚠️, load-50@0.1.703-r2 380 MiB ⚠️, load-50@0.1.703-r3 427 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.702-r1 1366 MiB ⚠️, size-l@0.1.702-r2 1414 MiB ⚠️, size-l@0.1.702-r3 1396 MiB ⚠️, size-l@0.1.703-r1 1460 MiB ⚠️, size-l@0.1.703-r2 1412 MiB ⚠️, size-l@0.1.703-r3 1476 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 15 of 24 cells: ref@0.1.703-r2 1 ⚠️, size-l@0.1.702-r1 11 ❌, size-l@0.1.702-r2 11 ❌, size-l@0.1.702-r3 13 ❌, size-l@0.1.703-r1 14 ❌, size-l@0.1.703-r2 13 ❌, size-l@0.1.703-r3 13 ❌, wt-3@0.1.702-r1 6 ❌, wt-3@0.1.702-r2 6 ❌, wt-3@0.1.702-r3 3 ⚠️, wt-3@0.1.703-r1 4 ❌, wt-3@0.1.703-r2 3 ⚠️, wt-3@0.1.703-r3 6 ❌, load-50@0.1.702-r3 1 ⚠️, load-50@0.1.703-r2 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.702-r1: SHA-256 1962→1959 MiB/s, steal 0.3%
- ref@0.1.702-r2: SHA-256 1819→1923 MiB/s, steal 1.4%
- ref@0.1.702-r3: SHA-256 1935→1972 MiB/s, steal 0.2%
- ref@0.1.703-r1: SHA-256 1928→1936 MiB/s, steal 0.4%
- ref@0.1.703-r2: SHA-256 1911→1876 MiB/s, steal 1.0%
- ref@0.1.703-r3: SHA-256 1949→1886 MiB/s, steal 0.2%
- size-l@0.1.702-r1: SHA-256 2016→1942 MiB/s, steal 0.2%
- size-l@0.1.702-r2: SHA-256 1950→1942 MiB/s, steal 0.3%
- size-l@0.1.702-r3: SHA-256 1967→1971 MiB/s, steal 0.0%
- size-l@0.1.703-r1: SHA-256 1938→2031 MiB/s, steal 0.3%
- size-l@0.1.703-r2: SHA-256 1907→2010 MiB/s, steal 0.1%
- size-l@0.1.703-r3: SHA-256 1998→1956 MiB/s, steal 0.2%
- wt-3@0.1.702-r1: SHA-256 1997→1868 MiB/s, steal 1.2%
- wt-3@0.1.702-r2: SHA-256 1973→1866 MiB/s, steal 0.7%
- wt-3@0.1.702-r3: SHA-256 1871→1929 MiB/s, steal 0.6%
- wt-3@0.1.703-r1: SHA-256 1872→2007 MiB/s, steal 1.3%
- wt-3@0.1.703-r2: SHA-256 2035→1955 MiB/s, steal 0.2%
- wt-3@0.1.703-r3: SHA-256 1955→1983 MiB/s, steal 0.8%
- load-50@0.1.702-r1: SHA-256 2043→2004 MiB/s, steal 0.1%
- load-50@0.1.702-r2: SHA-256 2025→2016 MiB/s, steal 0.2%
- load-50@0.1.702-r3: SHA-256 1921→1988 MiB/s, steal 0.6%
- load-50@0.1.703-r1: SHA-256 1974→2030 MiB/s, steal 0.1%
- load-50@0.1.703-r2: SHA-256 1995→2020 MiB/s, steal 0.2%
- load-50@0.1.703-r3: SHA-256 1904→1705 MiB/s, steal 1.3%

## Every metric

| Metric | Healthy | Warn | ref@0.1.702-r1 | ref@0.1.702-r2 | ref@0.1.702-r3 | ref@0.1.703-r1 | ref@0.1.703-r2 | ref@0.1.703-r3 | size-l@0.1.702-r1 | size-l@0.1.702-r2 | size-l@0.1.702-r3 | size-l@0.1.703-r1 | size-l@0.1.703-r2 | size-l@0.1.703-r3 | wt-3@0.1.702-r1 | wt-3@0.1.702-r2 | wt-3@0.1.702-r3 | wt-3@0.1.703-r1 | wt-3@0.1.703-r2 | wt-3@0.1.703-r3 | load-50@0.1.702-r1 | load-50@0.1.702-r2 | load-50@0.1.702-r3 | load-50@0.1.703-r1 | load-50@0.1.703-r2 | load-50@0.1.703-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 61 ms | 61 ms | 58 ms | 64 ms | 67 ms | 57 ms | 56 ms | 56 ms | 46 ms | 56 ms | 53 ms | 53 ms | 55 ms | 71 ms | 72 ms | 56 ms | 57 ms | 69 ms | 55 ms | 63 ms | 65 ms | 56 ms | 55 ms | 73 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 122 ms ⚠️ | 96 ms ⚠️ | 109 ms ⚠️ | 106 ms ⚠️ | 98 ms ⚠️ | 92 ms ⚠️ | 96 ms ⚠️ | 77 ms ✅ | 66 ms ✅ | 77 ms ✅ | 74 ms ✅ | 72 ms ✅ | 102 ms ⚠️ | 114 ms ⚠️ | 127 ms ⚠️ | 106 ms ⚠️ | 95 ms ⚠️ | 113 ms ⚠️ | 98 ms ⚠️ | 111 ms ⚠️ | 115 ms ⚠️ | 83 ms ⚠️ | 95 ms ⚠️ | 106 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 82 ms | 78 ms | 71 ms | 79 ms | 80 ms | 78 ms | 105 ms | 93 ms | 76 ms | 90 ms | 88 ms | 85 ms | 77 ms | 90 ms | 99 ms | 76 ms | 81 ms | 95 ms | 80 ms | 91 ms | 96 ms | 72 ms | 76 ms | 112 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 119 ms ⚠️ | 132 ms ⚠️ | 124 ms ⚠️ | 131 ms ⚠️ | 128 ms ⚠️ | 112 ms ⚠️ | 234 ms ❌ | 240 ms ❌ | 185 ms ⚠️ | 226 ms ❌ | 199 ms ⚠️ | 208 ms ❌ | 128 ms ⚠️ | 185 ms ⚠️ | 169 ms ⚠️ | 147 ms ⚠️ | 179 ms ⚠️ | 154 ms ⚠️ | 168 ms ⚠️ | 139 ms ⚠️ | 170 ms ⚠️ | 136 ms ⚠️ | 158 ms ⚠️ | 189 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 128 ms | 109 ms | 122 ms | 130 ms | 126 ms | 93 ms | 210 ms | 154 ms | 134 ms | 142 ms | 137 ms | 137 ms | 138 ms | 158 ms | 161 ms | 167 ms | 118 ms | 143 ms | 102 ms | 125 ms | 142 ms | 95 ms | 107 ms | 129 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 130 ms | 113 ms | 126 ms | 136 ms | 133 ms | 93 ms | 239 ms | 173 ms | 151 ms | 158 ms | 152 ms | 153 ms | 144 ms | 185 ms | 181 ms | 169 ms | 121 ms | 143 ms | 103 ms | 128 ms | 149 ms | 98 ms | 110 ms | 135 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 143 ms | 168 ms | 140 ms | 140 ms | 137 ms | 125 ms | 264 ms | 257 ms | 219 ms | 244 ms | 225 ms | 233 ms | 155 ms | 221 ms | 197 ms | 177 ms | 252 ms | 166 ms | 216 ms | 203 ms | 186 ms | 183 ms | 164 ms | 232 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 151 ms | 180 ms | 145 ms | 141 ms | 140 ms | 129 ms | 274 ms | 262 ms | 230 ms | 250 ms | 234 ms | 240 ms | 196 ms | 232 ms | 226 ms | 218 ms | 265 ms | 171 ms | 231 ms | 225 ms | 189 ms | 199 ms | 165 ms | 245 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 4 ms | 1 ms | 1 ms | 1 ms | 1 ms | 1 ms | 39 ms | 43 ms | 27 ms | 17 ms | 4 ms | 21 ms | 25 ms | 10 ms | 10 ms | 26 ms | 23 ms | 11 ms | 7 ms | 9 ms | 34 ms | 4 ms | 12 ms | 15 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 4 ms | 1 ms | 1 ms | 1 ms | 1 ms | 1 ms | 39 ms | 43 ms | 27 ms | 17 ms | 4 ms | 21 ms | 25 ms | 10 ms | 10 ms | 26 ms | 23 ms | 11 ms | 7 ms | 9 ms | 34 ms | 4 ms | 12 ms | 15 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 146 ms ✅ | 145 ms ✅ | 115 ms ✅ | 142 ms ✅ | 104 ms ✅ | 96 ms ✅ | 277 ms ✅ | 263 ms ✅ | 184 ms ✅ | 169 ms ✅ | 203 ms ✅ | 185 ms ✅ | 112 ms ✅ | 159 ms ✅ | 143 ms ✅ | 120 ms ✅ | 116 ms ✅ | 149 ms ✅ | 115 ms ✅ | 110 ms ✅ | 117 ms ✅ | 137 ms ✅ | 161 ms ✅ | 143 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 99 ms ✅ | 123 ms ✅ | 119 ms ✅ | 148 ms ✅ | 145 ms ✅ | 99 ms ✅ | 232 ms ✅ | 218 ms ✅ | 206 ms ✅ | 206 ms ✅ | 199 ms ✅ | 223 ms ✅ | 250 ms ✅ | 168 ms ✅ | 144 ms ✅ | 246 ms ✅ | 157 ms ✅ | 127 ms ✅ | 145 ms ✅ | 95 ms ✅ | 166 ms ✅ | 129 ms ✅ | 129 ms ✅ | 142 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 173 ms ✅ | 177 ms ✅ | 172 ms ✅ | 156 ms ✅ | 173 ms ✅ | 179 ms ✅ | 227 ms ✅ | 226 ms ✅ | 165 ms ✅ | 198 ms ✅ | 180 ms ✅ | 186 ms ✅ | 240 ms ✅ | 287 ms ✅ | 250 ms ✅ | 171 ms ✅ | 203 ms ✅ | 189 ms ✅ | 184 ms ✅ | 171 ms ✅ | 189 ms ✅ | 169 ms ✅ | 179 ms ✅ | 241 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 158 ms ✅ | 163 ms ✅ | 162 ms ✅ | 158 ms ✅ | 177 ms ✅ | 166 ms ✅ | 210 ms ✅ | 187 ms ✅ | 169 ms ✅ | 226 ms ✅ | 174 ms ✅ | 188 ms ✅ | 194 ms ✅ | 246 ms ✅ | 252 ms ✅ | 165 ms ✅ | 198 ms ✅ | 195 ms ✅ | 166 ms ✅ | 163 ms ✅ | 178 ms ✅ | 145 ms ✅ | 170 ms ✅ | 239 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 422 ms ✅ | 577 ms ✅ | 376 ms ✅ | 457 ms ✅ | 405 ms ✅ | 387 ms ✅ | 383 ms ✅ | 390 ms ✅ | 307 ms ✅ | 506 ms ✅ | 555 ms ✅ | 386 ms ✅ | 445 ms ✅ | 497 ms ✅ | 491 ms ✅ | 611 ms ✅ | 383 ms ✅ | 515 ms ✅ | 391 ms ✅ | 378 ms ✅ | 524 ms ✅ | 447 ms ✅ | 507 ms ✅ | 460 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 275 ms ✅ | 309 ms ✅ | 405 ms ✅ | 420 ms ✅ | 283 ms ✅ | 292 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.24 x ✅ | 1.39 x ⚠️ | 1.27 x ✅ | 1.34 x ⚠️ | 1.28 x ✅ | 1.29 x ✅ | 1.33 x ⚠️ | 1.23 x ✅ | 1.26 x ✅ | 1.29 x ✅ | 1.25 x ✅ | 1.28 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1.40 x ⚠️ | 1.46 x ⚠️ | 1.32 x ⚠️ | 1.37 x ⚠️ | 1.37 x ⚠️ | 1.64 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 46 s | 54 s | 42 s | 48 s | 47 s | 44 s | 178 s | 171 s | 161 s | 179 s | 174 s | 174 s | 42 s | 49 s | 50 s | 56 s | 45 s | 46 s | 57 s | 59 s | 65 s | 58 s | 58 s | 69 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1177 ms ✅ | 1157 ms ✅ | 1176 ms ✅ | 1191 ms ✅ | 1155 ms ✅ | 1173 ms ✅ | 1287 ms ✅ | 1290 ms ✅ | 1252 ms ✅ | 1268 ms ✅ | 1271 ms ✅ | 1267 ms ✅ | 1177 ms ✅ | 1235 ms ✅ | 1232 ms ✅ | 1171 ms ✅ | 1220 ms ✅ | 1205 ms ✅ | 1212 ms ✅ | 1198 ms ✅ | 1190 ms ✅ | 1193 ms ✅ | 1205 ms ✅ | 1253 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1534 ms ✅ | 1586 ms ✅ | 1524 ms ✅ | 1589 ms ✅ | 1036 ms ✅ | 1508 ms ✅ | 1788 ms ✅ | 1729 ms ✅ | 1663 ms ✅ | 1711 ms ✅ | 1687 ms ✅ | 1700 ms ✅ | 1491 ms ✅ | 1640 ms ✅ | 1602 ms ✅ | 1518 ms ✅ | 1496 ms ✅ | 1555 ms ✅ | 1562 ms ✅ | 1608 ms ✅ | 1728 ms ✅ | 1562 ms ✅ | 1599 ms ✅ | 1709 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4583 ms ✅ | 4625 ms ✅ | 4567 ms ✅ | 4612 ms ✅ | 4576 ms ✅ | 4565 ms ✅ | 4746 ms ✅ | 4626 ms ✅ | 3572 ms ✅ | 4691 ms ✅ | 4666 ms ✅ | 4600 ms ✅ | 4528 ms ✅ | 4692 ms ✅ | 4680 ms ✅ | 4519 ms ✅ | 4616 ms ✅ | 4683 ms ✅ | 5607 ms ✅ | 4645 ms ✅ | 4657 ms ✅ | 4594 ms ✅ | 4686 ms ✅ | 5769 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 44 s ✅ | 46 s ✅ | 44 s ✅ | 45 s ✅ | 50 s ✅ | 42 s ✅ | 178 s ✅ | 187 s ⚠️ | 163 s ✅ | 179 s ✅ | 165 s ✅ | 175 s ✅ | 147 s ✅ | 144 s ✅ | 127 s ✅ | 129 s ✅ | 126 s ✅ | 133 s ✅ | 59 s ✅ | 59 s ✅ | 78 s ✅ | 68 s ✅ | 63 s ✅ | 69 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.6 % core ✅ | 0.2 % core ✅ | 0.8 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.7 % core ✅ | 0.9 % core ✅ | 0.9 % core ✅ | 0.6 % core ✅ | 1.0 % core ⚠️ | 0.8 % core ✅ | 0.6 % core ✅ | 0.7 % core ✅ | 0.7 % core ✅ | 0.7 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.7 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 449 MiB ⚠️ | 441 MiB ⚠️ | 453 MiB ⚠️ | 369 MiB ⚠️ | 386 MiB ⚠️ | 448 MiB ⚠️ | 579 MiB ⚠️ | 568 MiB ⚠️ | 539 MiB ⚠️ | 631 MiB ❌ | 632 MiB ❌ | 653 MiB ❌ | 393 MiB ⚠️ | 443 MiB ⚠️ | 375 MiB ⚠️ | 392 MiB ⚠️ | 375 MiB ⚠️ | 414 MiB ⚠️ | 456 MiB ⚠️ | 389 MiB ⚠️ | 412 MiB ⚠️ | 420 MiB ⚠️ | 380 MiB ⚠️ | 427 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1078 MiB ✅ | 1043 MiB ✅ | 1152 MiB ✅ | 1027 MiB ✅ | 1070 MiB ✅ | 1069 MiB ✅ | 1366 MiB ⚠️ | 1414 MiB ⚠️ | 1396 MiB ⚠️ | 1460 MiB ⚠️ | 1412 MiB ⚠️ | 1476 MiB ⚠️ | 716 MiB ✅ | 740 MiB ✅ | 686 MiB ✅ | 679 MiB ✅ | 703 MiB ✅ | 744 MiB ✅ | 1082 MiB ✅ | 1014 MiB ✅ | 1069 MiB ✅ | 1066 MiB ✅ | 1029 MiB ✅ | 1044 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.3 s | 1.3 s | 1.2 s | 1.2 s | 1.3 s | 1.2 s | 2.7 s | 2.7 s | 2.4 s | 2.6 s | 2.5 s | 2.6 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s | 0.3 s | 0.4 s | 1.1 s | 1.1 s | 1.2 s | 1.0 s | 1.1 s | 1.4 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.0 s | 0.9 s | 0.9 s | 1.0 s | 1 s | 0.9 s | 3.1 s | 3.2 s | 2.3 s | 2.9 s | 2.5 s | 2.8 s | 2.4 s | 2.5 s | 2.7 s | 2.3 s | 2.3 s | 2.4 s | 0.8 s | 0.8 s | 1.0 s | 0.8 s | 0.9 s | 1.0 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 166 MiB | 154 MiB | 152 MiB | 164 MiB | 153 MiB | 161 MiB | 237 MiB | 288 MiB | 240 MiB | 279 MiB | 257 MiB | 230 MiB | 200 MiB | 211 MiB | 225 MiB | 198 MiB | 199 MiB | 216 MiB | 148 MiB | 148 MiB | 163 MiB | 152 MiB | 152 MiB | 154 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 11 ❌ | 11 ❌ | 13 ❌ | 14 ❌ | 13 ❌ | 13 ❌ | 6 ❌ | 6 ❌ | 3 ⚠️ | 4 ❌ | 3 ⚠️ | 6 ❌ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 1 ⚠️ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 19 MiB | 22 MiB | 18 MiB | 19 MiB | 19 MiB | 56 MiB | 63 MiB | 56 MiB | 56 MiB | 62 MiB | 63 MiB | 37 MiB | 37 MiB | 41 MiB | 37 MiB | 39 MiB | 41 MiB | 21 MiB | 19 MiB | 18 MiB | 19 MiB | 20 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms | 1 ms | 1 ms | 1 ms | 59 ms | 64 ms | 180 ms | 40 ms | 73 ms | 39 ms | 1 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.6 s | 1.8 s | 1.4 s | 1.6 s | 1.7 s | 1.4 s | 5.7 s | 5.6 s | 4.5 s | 5.5 s | 5.8 s | 5.4 s | 4.2 s | 4.5 s | 4.7 s | 5.0 s | 4.7 s | 4.6 s | 2.3 s | 1.8 s | 2.3 s | 1.8 s | 2.1 s | 2.1 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.2 s | 0.7 s | 0.7 s | 0.6 s | 0.6 s | 0.5 s | 0.6 s | 0.4 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 140 MiB | 133 MiB | 145 MiB | 128 MiB | 123 MiB | 147 MiB | 236 MiB | 227 MiB | 230 MiB | 233 MiB | 241 MiB | 234 MiB | 134 MiB | 148 MiB | 143 MiB | 137 MiB | 149 MiB | 93 MiB | 126 MiB | 149 MiB | 137 MiB | 142 MiB | 153 MiB | 143 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | 317 ms | n/a | 1793 ms | 2036 ms | 1751 ms | 1771 ms | 1669 ms | 1828 ms | 323 ms | 318 ms | 287 ms | 335 ms | 313 ms | 308 ms | n/a | n/a | 253 ms | n/a | 282 ms | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0.3 s | 0 s | 5.0 s | 5.5 s | 5.4 s | 5.8 s | 5.3 s | 5.7 s | 1.8 s | 1.7 s | 0.8 s | 1.1 s | 0.9 s | 1.7 s | 0 s | 0 s | 0.3 s | 0 s | 0.3 s | 0 s |
