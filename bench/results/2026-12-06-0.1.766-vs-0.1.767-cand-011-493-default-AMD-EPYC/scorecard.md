# Squeal performance scorecard

Squeal 0.1.766 vs 0.1.767 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2510 MiB/s · 2026-12-06T06:34:50.550Z

**Correctness: FAILED** in size-l@0.1.767-r1 (hook.overTimeout 1)

**Overall score: 83 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 74 | 95 | 99 | 77 | 72 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.766-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 88 | 88 | 100 | 83 | 75 |
| ref@0.1.766-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.766-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.767-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.767-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.767-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| size-l@0.1.766-r1 | 2000 | 1 | 0% | 0 | ✅ | 73 | 63 | 100 | 100 | 50 | 50 |
| size-l@0.1.766-r2 | 2000 | 1 | 0% | 0 | ✅ | 73 | 75 | 100 | 90 | 50 | 50 |
| size-l@0.1.766-r3 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 100 | 90 | 50 | 50 |
| size-l@0.1.767-r1 | 2000 | 1 | 0% | 0 | ❌ | 76 | 63 | 100 | 100 | 67 | 50 |
| size-l@0.1.767-r2 | 2000 | 1 | 0% | 0 | ✅ | 74 | 63 | 100 | 90 | 67 | 50 |
| size-l@0.1.767-r3 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| wt-3@0.1.766-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.766-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.766-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.767-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.767-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.767-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| load-50@0.1.766-r1 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.766-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.766-r3 | 500 | 1 | 50% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| load-50@0.1.767-r1 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.767-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.767-r3 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |

## 0.1.766 compared with 0.1.767 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.766 | 3 | ✅ | 88 (87–89) |  |  |  |  |  |  |
| ref | 0.1.767 | 3 | ✅ | 89 (87–92) | +1 noise | -4 | +8 | +0 | +0 | +0 |
| size-l | 0.1.766 | 3 | ✅ | 72 (71–73) |  |  |  |  |  |  |
| size-l | 0.1.767 | 3 | ❌ | 77 (74–81) | +5 | +4 | +0 | +3 | +17 | +0 |
| wt-3 | 0.1.766 | 3 | ✅ | 82 (82–82) |  |  |  |  |  |  |
| wt-3 | 0.1.767 | 3 | ✅ | 82 (82–82) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| load-50 | 0.1.766 | 3 | ✅ | 88 (84–92) |  |  |  |  |  |  |
| load-50 | 0.1.767 | 3 | ✅ | 89 (89–89) | +1 noise | +0 | -4 | +0 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.766 | 0.1.767 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 52 ms (40–60) | 52 ms (47–57) | -0% noise |
| ref | Hook before each tool call (slowest 5%) | 89 ms (65–107) | 97 ms (80–130) | +10% noise |
| ref | Hook after each batch of tool calls (median) | 68 ms (50–78) | 72 ms (66–78) | +5% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 119 ms (86–145) | 113 ms (97–129) | -5% noise |
| ref | Hook before each tool call (slowest 1%) | 98 ms (76–110) | 118 ms (81–158) | +20% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 125 ms (89–149) | 141 ms (105–184) | +13% noise |
| ref | Hook write wait for the daemon main thread (longest) | 3.7 ms (1–5) | 13 ms (1–31) | +255% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 98 ms (83–111) | 126 ms (102–154) | +30% noise |
| ref | `squeal status` (slowest 5%) | 156 ms (124–179) | 157 ms (144–168) | +1% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1169 ms (1130–1208) | 1164 ms (1154–1177) | -0% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.4–0.5) | 0.5 % core | +24% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.7–1.1) | 0.9 s (0.8–1.0) | +1% noise |
| ref | Daemon memory, peak | 412 MiB (394–422) | 397 MiB (393–402) | -4% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1074 MiB (1063–1085) | 1063 MiB (1051–1071) | -1% noise |
| ref | Store process memory, peak | 150 MiB (145–152) | 157 MiB (149–169) | +5% noise |
| ref | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0.3 (0–1) | +0% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 497 ms | 426 ms | -14% |
| ref | Logged lock holds, total | 0.2 s (0–0.5) | 0.1 s (0–0.4) | -14% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s (0.2–0.3) | -10% noise |
| ref | `squeal impact` memory, peak | 133 MiB (115–150) | 113 MiB (97–135) | -15% noise |
| size-l | Hook before each tool call (median) | 56 ms (48–60) | 46 ms (39–56) | -17% noise |
| size-l | Hook before each tool call (slowest 5%) | 88 ms (76–99) | 73 ms (62–85) | -17% noise |
| size-l | Hook after each batch of tool calls (median) | 88 ms (87–89) | 71 ms (60–90) | -20% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 230 ms (219–240) | 208 ms (160–279) | -10% noise |
| size-l | Hook before each tool call (slowest 1%) | 150 ms (118–181) | 146 ms (138–155) | -3% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 247 ms (228–271) | 243 ms (188–304) | -2% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 8 ms (3–18) | 34 ms (14–57) | +325% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 247 ms (216–277) | 1086 ms (173–2907) | +341% noise |
| size-l | `squeal status` (slowest 5%) | 219 ms (189–251) | 176 ms (146–208) | -20% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1300 ms (1282–1322) | 1245 ms (1196–1304) | -4% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.5–1.0) | 0.4 % core | -40% |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 2.3 s (2.1–2.5) | 2.2 s (1.6–2.5) | -6% noise |
| size-l | Daemon memory, peak | 597 MiB (545–624) | 566 MiB (560–575) | -5% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1370 MiB (1347–1390) | 1371 MiB (1343–1413) | +0% noise |
| size-l | Store process memory, peak | 245 MiB (235–251) | 243 MiB (231–263) | -1% noise |
| size-l | Store writes that held the lock over 250 ms | 13 (11–16) | 11 (10–12) | -15% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1897 ms (1662–2313) | 1710 ms (1418–2239) | -10% noise |
| size-l | Logged lock holds, total | 6.0 s (5.2–7.5) | 5.4 s (4.8–6.1) | -10% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.8 s (0.7–0.9) | 0.7 s (0.5–0.9) | -9% noise |
| size-l | `squeal impact` memory, peak | 230 MiB (222–237) | 233 MiB (228–237) | +1% noise |
| wt-3 | Hook before each tool call (median) | 62 ms (57–69) | 64 ms (59–69) | +4% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 121 ms (111–138) | 116 ms (104–125) | -4% noise |
| wt-3 | Hook after each batch of tool calls (median) | 88 ms (76–104) | 91 ms (78–98) | +4% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 152 ms (133–180) | 159 ms (135–172) | +5% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 159 ms (124–198) | 154 ms (113–192) | -3% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 181 ms (150–238) | 185 ms (150–206) | +3% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 14 ms (3–25) | 16 ms (9–28) | +14% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 158 ms (115–204) | 151 ms (127–172) | -5% noise |
| wt-3 | `squeal status` (slowest 5%) | 203 ms (184–228) | 219 ms (196–232) | +8% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1207 ms (1194–1232) | 1213 ms (1195–1229) | +0% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.5–0.9) | 0.6 % core (0.4–0.9) | -13% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s | 0.4 s | +38% |
| wt-3 | Daemon memory, peak | 420 MiB (353–476) | 412 MiB (398–429) | -2% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 694 MiB (660–753) | 691 MiB (667–707) | -1% noise |
| wt-3 | Store process memory, peak | 215 MiB (211–219) | 197 MiB (189–208) | -9% |
| wt-3 | Store writes that held the lock over 250 ms | 5.7 (5–6) | 5.3 (4–6) | -6% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 337 ms (318–347) | 340 ms (340–341) | +1% noise |
| wt-3 | Logged lock holds, total | 1.7 s (1.5–1.8) | 1.7 s (1.2–1.9) | -2% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.3 s (0.3–0.4) | +12% noise |
| wt-3 | `squeal impact` memory, peak | 147 MiB (135–155) | 134 MiB (122–146) | -9% noise |
| load-50 | Hook before each tool call (median) | 63 ms (59–69) | 63 ms (55–69) | +1% noise |
| load-50 | Hook before each tool call (slowest 5%) | 96 ms (83–113) | 114 ms (91–125) | +19% noise |
| load-50 | Hook after each batch of tool calls (median) | 85 ms (76–97) | 83 ms (76–90) | -2% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 168 ms (165–173) | 159 ms (116–184) | -5% noise |
| load-50 | Hook before each tool call (slowest 1%) | 110 ms (96–128) | 138 ms (114–170) | +26% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 203 ms (182–228) | 182 ms (133–207) | -10% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 15 ms (7–26) | 6.3 ms (4–10) | -57% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 132 ms (130–136) | 111 ms (81–136) | -16% noise |
| load-50 | `squeal status` (slowest 5%) | 187 ms (174–202) | 201 ms (179–234) | +7% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1225 ms (1207–1234) | 1221 ms (1178–1247) | -0% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.4) | 0.3 % core (0.2–0.4) | +4% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (0.9–1.0) | 1.0 s (0.9–1.2) | +5% noise |
| load-50 | Daemon memory, peak | 386 MiB (322–429) | 378 MiB (358–405) | -2% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1040 MiB (1010–1062) | 1038 MiB (1029–1051) | -0% noise |
| load-50 | Store process memory, peak | 152 MiB (147–155) | 151 MiB (149–153) | -0% noise |
| load-50 | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0 | -100% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 267 ms | n/a |  |
| load-50 | Logged lock holds, total | 0.1 s (0–0.3) | 0 s | -100% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.3–0.4) | 0.3 s (0.2–0.3) | -16% noise |
| load-50 | `squeal impact` memory, peak | 140 MiB (134–150) | 150 MiB (143–154) | +7% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 20 of 24 cells: ref@0.1.766-r2 95 ms ⚠️, ref@0.1.766-r3 107 ms ⚠️, ref@0.1.767-r1 81 ms ⚠️, ref@0.1.767-r2 80 ms ⚠️, ref@0.1.767-r3 130 ms ⚠️, size-l@0.1.766-r1 89 ms ⚠️, size-l@0.1.766-r3 99 ms ⚠️, size-l@0.1.767-r2 85 ms ⚠️, wt-3@0.1.766-r1 138 ms ⚠️, wt-3@0.1.766-r2 111 ms ⚠️, wt-3@0.1.766-r3 113 ms ⚠️, wt-3@0.1.767-r1 118 ms ⚠️, wt-3@0.1.767-r2 125 ms ⚠️, wt-3@0.1.767-r3 104 ms ⚠️, load-50@0.1.766-r1 113 ms ⚠️, load-50@0.1.766-r2 83 ms ⚠️, load-50@0.1.766-r3 91 ms ⚠️, load-50@0.1.767-r1 125 ms ⚠️, load-50@0.1.767-r2 91 ms ⚠️, load-50@0.1.767-r3 125 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.766-r1 86 ms ⚠️, ref@0.1.766-r2 127 ms ⚠️, ref@0.1.766-r3 145 ms ⚠️, ref@0.1.767-r1 97 ms ⚠️, ref@0.1.767-r2 129 ms ⚠️, ref@0.1.767-r3 114 ms ⚠️, size-l@0.1.766-r1 219 ms ❌, size-l@0.1.766-r2 231 ms ❌, size-l@0.1.766-r3 240 ms ❌, size-l@0.1.767-r1 160 ms ⚠️, size-l@0.1.767-r2 279 ms ❌, size-l@0.1.767-r3 184 ms ⚠️, wt-3@0.1.766-r1 180 ms ⚠️, wt-3@0.1.766-r2 133 ms ⚠️, wt-3@0.1.766-r3 143 ms ⚠️, wt-3@0.1.767-r1 172 ms ⚠️, wt-3@0.1.767-r2 169 ms ⚠️, wt-3@0.1.767-r3 135 ms ⚠️, load-50@0.1.766-r1 166 ms ⚠️, load-50@0.1.766-r2 165 ms ⚠️, load-50@0.1.766-r3 173 ms ⚠️, load-50@0.1.767-r1 184 ms ⚠️, load-50@0.1.767-r2 116 ms ⚠️, load-50@0.1.767-r3 178 ms ⚠️
- **Hooks · Hook at session start (slowest)** (healthy ≤ 750 ms): 1 of 24 cells: size-l@0.1.767-r1 2907 ms ❌
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 9 of 24 cells: ref@0.1.766-r1 1.32 x ⚠️, ref@0.1.766-r2 1.30 x ⚠️, ref@0.1.766-r3 1.32 x ⚠️, ref@0.1.767-r2 1.56 x ⚠️, load-50@0.1.766-r1 1.32 x ⚠️, load-50@0.1.766-r2 1.55 x ⚠️, load-50@0.1.767-r1 1.40 x ⚠️, load-50@0.1.767-r2 1.43 x ⚠️, load-50@0.1.767-r3 1.35 x ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 3 of 24 cells: size-l@0.1.766-r2 180 s ⚠️, size-l@0.1.766-r3 199 s ⚠️, size-l@0.1.767-r2 197 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 24 cells: size-l@0.1.766-r3 1.0 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.766-r1 419 MiB ⚠️, ref@0.1.766-r2 394 MiB ⚠️, ref@0.1.766-r3 422 MiB ⚠️, ref@0.1.767-r1 393 MiB ⚠️, ref@0.1.767-r2 397 MiB ⚠️, ref@0.1.767-r3 402 MiB ⚠️, size-l@0.1.766-r1 623 MiB ❌, size-l@0.1.766-r2 624 MiB ❌, size-l@0.1.766-r3 545 MiB ⚠️, size-l@0.1.767-r1 575 MiB ⚠️, size-l@0.1.767-r2 564 MiB ⚠️, size-l@0.1.767-r3 560 MiB ⚠️, wt-3@0.1.766-r1 476 MiB ⚠️, wt-3@0.1.766-r2 433 MiB ⚠️, wt-3@0.1.766-r3 353 MiB ⚠️, wt-3@0.1.767-r1 429 MiB ⚠️, wt-3@0.1.767-r2 409 MiB ⚠️, wt-3@0.1.767-r3 398 MiB ⚠️, load-50@0.1.766-r1 429 MiB ⚠️, load-50@0.1.766-r2 408 MiB ⚠️, load-50@0.1.766-r3 322 MiB ⚠️, load-50@0.1.767-r1 358 MiB ⚠️, load-50@0.1.767-r2 372 MiB ⚠️, load-50@0.1.767-r3 405 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.766-r1 1374 MiB ⚠️, size-l@0.1.766-r2 1390 MiB ⚠️, size-l@0.1.766-r3 1347 MiB ⚠️, size-l@0.1.767-r1 1358 MiB ⚠️, size-l@0.1.767-r2 1413 MiB ⚠️, size-l@0.1.767-r3 1343 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 15 of 24 cells: ref@0.1.766-r1 1 ⚠️, ref@0.1.767-r3 1 ⚠️, size-l@0.1.766-r1 12 ❌, size-l@0.1.766-r2 11 ❌, size-l@0.1.766-r3 16 ❌, size-l@0.1.767-r1 12 ❌, size-l@0.1.767-r2 11 ❌, size-l@0.1.767-r3 10 ❌, wt-3@0.1.766-r1 6 ❌, wt-3@0.1.766-r2 5 ❌, wt-3@0.1.766-r3 6 ❌, wt-3@0.1.767-r1 6 ❌, wt-3@0.1.767-r2 6 ❌, wt-3@0.1.767-r3 4 ❌, load-50@0.1.766-r1 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.766-r1: SHA-256 2490→2379 MiB/s, steal 0.0%
- ref@0.1.766-r2: SHA-256 2115→2208 MiB/s, steal 0.4%
- ref@0.1.766-r3: SHA-256 2213→2235 MiB/s, steal 0.8%
- ref@0.1.767-r1: SHA-256 2371→2347 MiB/s, steal 0.1%
- ref@0.1.767-r2: SHA-256 2367→2157 MiB/s, steal 1.4%
- ref@0.1.767-r3: SHA-256 2266→2385 MiB/s, steal 0.2%
- size-l@0.1.766-r1: SHA-256 2325→2327 MiB/s, steal 0.5%
- size-l@0.1.766-r2: SHA-256 2335→2053 MiB/s, steal 1.2%
- size-l@0.1.766-r3: SHA-256 2009→1920 MiB/s, steal 3.0%
- size-l@0.1.767-r1: SHA-256 2382→2352 MiB/s, steal 0.1%
- size-l@0.1.767-r2: SHA-256 2058→2045 MiB/s, steal 2.1%
- size-l@0.1.767-r3: SHA-256 2103→2070 MiB/s, steal 3.7%
- wt-3@0.1.766-r1: SHA-256 2033→2028 MiB/s, steal 3.2%
- wt-3@0.1.766-r2: SHA-256 1865→1928 MiB/s, steal 0.9%
- wt-3@0.1.766-r3: SHA-256 2060→1927 MiB/s, steal 0.4%
- wt-3@0.1.767-r1: SHA-256 2078→1942 MiB/s, steal 3.0%
- wt-3@0.1.767-r2: SHA-256 2028→1875 MiB/s, steal 3.4%
- wt-3@0.1.767-r3: SHA-256 1981→2145 MiB/s, steal 0.4%
- load-50@0.1.766-r1: SHA-256 2063→2091 MiB/s, steal 0.2%
- load-50@0.1.766-r2: SHA-256 2119→2361 MiB/s, steal 0.2%
- load-50@0.1.766-r3: SHA-256 2210→2316 MiB/s, steal 0.1%
- load-50@0.1.767-r1: SHA-256 2146→1885 MiB/s, steal 1.0%
- load-50@0.1.767-r2: SHA-256 2373→2275 MiB/s, steal 0.2%
- load-50@0.1.767-r3: SHA-256 2225→2227 MiB/s, steal 0.6%

## Every metric

| Metric | Healthy | Warn | ref@0.1.766-r1 | ref@0.1.766-r2 | ref@0.1.766-r3 | ref@0.1.767-r1 | ref@0.1.767-r2 | ref@0.1.767-r3 | size-l@0.1.766-r1 | size-l@0.1.766-r2 | size-l@0.1.766-r3 | size-l@0.1.767-r1 | size-l@0.1.767-r2 | size-l@0.1.767-r3 | wt-3@0.1.766-r1 | wt-3@0.1.766-r2 | wt-3@0.1.766-r3 | wt-3@0.1.767-r1 | wt-3@0.1.767-r2 | wt-3@0.1.767-r3 | load-50@0.1.766-r1 | load-50@0.1.766-r2 | load-50@0.1.766-r3 | load-50@0.1.767-r1 | load-50@0.1.767-r2 | load-50@0.1.767-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 40 ms | 57 ms | 60 ms | 47 ms | 57 ms | 53 ms | 48 ms | 58 ms | 60 ms | 39 ms | 56 ms | 44 ms | 69 ms | 57 ms | 60 ms | 64 ms | 69 ms | 59 ms | 61 ms | 59 ms | 69 ms | 67 ms | 55 ms | 69 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 65 ms ✅ | 95 ms ⚠️ | 107 ms ⚠️ | 81 ms ⚠️ | 80 ms ⚠️ | 130 ms ⚠️ | 89 ms ⚠️ | 76 ms ✅ | 99 ms ⚠️ | 62 ms ✅ | 85 ms ⚠️ | 71 ms ✅ | 138 ms ⚠️ | 111 ms ⚠️ | 113 ms ⚠️ | 118 ms ⚠️ | 125 ms ⚠️ | 104 ms ⚠️ | 113 ms ⚠️ | 83 ms ⚠️ | 91 ms ⚠️ | 125 ms ⚠️ | 91 ms ⚠️ | 125 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 50 ms | 78 ms | 77 ms | 66 ms | 78 ms | 71 ms | 89 ms | 87 ms | 88 ms | 60 ms | 90 ms | 62 ms | 104 ms | 76 ms | 83 ms | 98 ms | 96 ms | 78 ms | 81 ms | 76 ms | 97 ms | 82 ms | 76 ms | 90 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 86 ms ⚠️ | 127 ms ⚠️ | 145 ms ⚠️ | 97 ms ⚠️ | 129 ms ⚠️ | 114 ms ⚠️ | 219 ms ❌ | 231 ms ❌ | 240 ms ❌ | 160 ms ⚠️ | 279 ms ❌ | 184 ms ⚠️ | 180 ms ⚠️ | 133 ms ⚠️ | 143 ms ⚠️ | 172 ms ⚠️ | 169 ms ⚠️ | 135 ms ⚠️ | 166 ms ⚠️ | 165 ms ⚠️ | 173 ms ⚠️ | 184 ms ⚠️ | 116 ms ⚠️ | 178 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 76 ms | 110 ms | 110 ms | 81 ms | 116 ms | 158 ms | 150 ms | 118 ms | 181 ms | 145 ms | 155 ms | 138 ms | 198 ms | 154 ms | 124 ms | 156 ms | 192 ms | 113 ms | 128 ms | 105 ms | 96 ms | 170 ms | 114 ms | 130 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 79 ms | 113 ms | 110 ms | 81 ms | 124 ms | 164 ms | 165 ms | 129 ms | 201 ms | 166 ms | 172 ms | 155 ms | 266 ms | 197 ms | 134 ms | 167 ms | 238 ms | 118 ms | 132 ms | 111 ms | 97 ms | 181 ms | 120 ms | 131 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 89 ms | 136 ms | 149 ms | 105 ms | 133 ms | 184 ms | 228 ms | 242 ms | 271 ms | 188 ms | 304 ms | 236 ms | 238 ms | 150 ms | 154 ms | 200 ms | 206 ms | 150 ms | 199 ms | 182 ms | 228 ms | 207 ms | 133 ms | 205 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 89 ms | 138 ms | 150 ms | 107 ms | 134 ms | 206 ms | 231 ms | 243 ms | 281 ms | 195 ms | 312 ms | 253 ms | 280 ms | 151 ms | 164 ms | 204 ms | 209 ms | 184 ms | 210 ms | 187 ms | 245 ms | 215 ms | 139 ms | 214 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 5 ms | 5 ms | 31 ms | 7 ms | 1 ms | 3 ms | 18 ms | 3 ms | 31 ms | 57 ms | 14 ms | 25 ms | 15 ms | 3 ms | 9 ms | 28 ms | 12 ms | 26 ms | 7 ms | 11 ms | 10 ms | 5 ms | 4 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 5 ms | 5 ms | 31 ms | 7 ms | 1 ms | 3 ms | 18 ms | 3 ms | 31 ms | 57 ms | 14 ms | 25 ms | 15 ms | 3 ms | 9 ms | 28 ms | 12 ms | 26 ms | 7 ms | 11 ms | 10 ms | 5 ms | 4 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 83 ms ✅ | 111 ms ✅ | 99 ms ✅ | 123 ms ✅ | 102 ms ✅ | 154 ms ✅ | 246 ms ✅ | 216 ms ✅ | 277 ms ✅ | 2907 ms ❌ | 173 ms ✅ | 179 ms ✅ | 204 ms ✅ | 157 ms ✅ | 115 ms ✅ | 127 ms ✅ | 172 ms ✅ | 154 ms ✅ | 136 ms ✅ | 130 ms ✅ | 130 ms ✅ | 136 ms ✅ | 81 ms ✅ | 117 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 85 ms ✅ | 138 ms ✅ | 124 ms ✅ | 133 ms ✅ | 119 ms ✅ | 92 ms ✅ | 257 ms ✅ | 281 ms ✅ | 263 ms ✅ | 264 ms ✅ | 285 ms ✅ | 291 ms ✅ | 179 ms ✅ | 157 ms ✅ | 138 ms ✅ | 166 ms ✅ | 179 ms ✅ | 161 ms ✅ | 220 ms ✅ | 128 ms ✅ | 199 ms ✅ | 148 ms ✅ | 135 ms ✅ | 165 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 124 ms ✅ | 166 ms ✅ | 179 ms ✅ | 144 ms ✅ | 168 ms ✅ | 160 ms ✅ | 189 ms ✅ | 218 ms ✅ | 251 ms ✅ | 175 ms ✅ | 208 ms ✅ | 146 ms ✅ | 228 ms ✅ | 184 ms ✅ | 198 ms ✅ | 232 ms ✅ | 196 ms ✅ | 229 ms ✅ | 185 ms ✅ | 202 ms ✅ | 174 ms ✅ | 189 ms ✅ | 179 ms ✅ | 234 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 106 ms ✅ | 160 ms ✅ | 175 ms ✅ | 131 ms ✅ | 184 ms ✅ | 153 ms ✅ | 170 ms ✅ | 221 ms ✅ | 265 ms ✅ | 172 ms ✅ | 205 ms ✅ | 156 ms ✅ | 218 ms ✅ | 185 ms ✅ | 192 ms ✅ | 239 ms ✅ | 215 ms ✅ | 235 ms ✅ | 176 ms ✅ | 180 ms ✅ | 188 ms ✅ | 180 ms ✅ | 182 ms ✅ | 220 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 298 ms ✅ | 373 ms ✅ | 477 ms ✅ | 373 ms ✅ | 550 ms ✅ | 383 ms ✅ | 388 ms ✅ | 714 ms ✅ | 504 ms ✅ | 370 ms ✅ | 380 ms ✅ | 678 ms ✅ | 552 ms ✅ | 579 ms ✅ | 491 ms ✅ | 496 ms ✅ | 643 ms ✅ | 529 ms ✅ | 518 ms ✅ | 534 ms ✅ | 605 ms ✅ | 484 ms ✅ | 364 ms ✅ | 381 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 414 ms ✅ | 316 ms ✅ | 306 ms ✅ | 347 ms ✅ | 310 ms ✅ | 315 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.32 x ⚠️ | 1.30 x ⚠️ | 1.32 x ⚠️ | 1.23 x ✅ | 1.56 x ⚠️ | 1.26 x ✅ | 1.17 x ✅ | 1.24 x ✅ | 1.24 x ✅ | 1.24 x ✅ | 1.18 x ✅ | 1.15 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1.32 x ⚠️ | 1.55 x ⚠️ | 1.29 x ✅ | 1.40 x ⚠️ | 1.43 x ⚠️ | 1.35 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 39 s | 43 s | 50 s | 40 s | 54 s | 45 s | 165 s | 176 s | 191 s | 149 s | 162 s | 188 s | 54 s | 50 s | 46 s | 45 s | 53 s | 45 s | 62 s | 67 s | 62 s | 66 s | 53 s | 63 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1130 ms ✅ | 1170 ms ✅ | 1208 ms ✅ | 1154 ms ✅ | 1177 ms ✅ | 1160 ms ✅ | 1282 ms ✅ | 1295 ms ✅ | 1322 ms ✅ | 1196 ms ✅ | 1304 ms ✅ | 1234 ms ✅ | 1232 ms ✅ | 1194 ms ✅ | 1196 ms ✅ | 1214 ms ✅ | 1229 ms ✅ | 1195 ms ✅ | 1234 ms ✅ | 1207 ms ✅ | 1233 ms ✅ | 1247 ms ✅ | 1178 ms ✅ | 1238 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1427 ms ✅ | 1589 ms ✅ | 1529 ms ✅ | 1501 ms ✅ | 1505 ms ✅ | 1480 ms ✅ | 1670 ms ✅ | 1727 ms ✅ | 2294 ms ✅ | 1605 ms ✅ | 1666 ms ✅ | 1619 ms ✅ | 1595 ms ✅ | 1536 ms ✅ | 1553 ms ✅ | 1588 ms ✅ | 1606 ms ✅ | 1543 ms ✅ | 1627 ms ✅ | 2079 ms ✅ | 1641 ms ✅ | 1662 ms ✅ | 1549 ms ✅ | 1651 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3440 ms ✅ | 4117 ms ✅ | 4568 ms ✅ | 3499 ms ✅ | 4560 ms ✅ | 4557 ms ✅ | 4597 ms ✅ | 4703 ms ✅ | 4703 ms ✅ | 3533 ms ✅ | 4675 ms ✅ | 4609 ms ✅ | 5243 ms ✅ | 4575 ms ✅ | 4587 ms ✅ | 4600 ms ✅ | 5205 ms ✅ | 4557 ms ✅ | 5621 ms ✅ | 5666 ms ✅ | 5696 ms ✅ | 5710 ms ✅ | 4538 ms ✅ | 5754 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ❌ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 35 s ✅ | 45 s ✅ | 40 s ✅ | 37 s ✅ | 49 s ✅ | 37 s ✅ | 172 s ✅ | 180 s ⚠️ | 199 s ⚠️ | 147 s ✅ | 197 s ⚠️ | 179 s ✅ | 129 s ✅ | 129 s ✅ | 128 s ✅ | 156 s ✅ | 151 s ✅ | 131 s ✅ | 120 s ✅ | 81 s ✅ | 90 s ✅ | 128 s ✅ | 118 s ✅ | 125 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 1.0 % core ⚠️ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.9 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.9 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 419 MiB ⚠️ | 394 MiB ⚠️ | 422 MiB ⚠️ | 393 MiB ⚠️ | 397 MiB ⚠️ | 402 MiB ⚠️ | 623 MiB ❌ | 624 MiB ❌ | 545 MiB ⚠️ | 575 MiB ⚠️ | 564 MiB ⚠️ | 560 MiB ⚠️ | 476 MiB ⚠️ | 433 MiB ⚠️ | 353 MiB ⚠️ | 429 MiB ⚠️ | 409 MiB ⚠️ | 398 MiB ⚠️ | 429 MiB ⚠️ | 408 MiB ⚠️ | 322 MiB ⚠️ | 358 MiB ⚠️ | 372 MiB ⚠️ | 405 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1063 MiB ✅ | 1074 MiB ✅ | 1085 MiB ✅ | 1051 MiB ✅ | 1071 MiB ✅ | 1068 MiB ✅ | 1374 MiB ⚠️ | 1390 MiB ⚠️ | 1347 MiB ⚠️ | 1358 MiB ⚠️ | 1413 MiB ⚠️ | 1343 MiB ⚠️ | 753 MiB ✅ | 671 MiB ✅ | 660 MiB ✅ | 707 MiB ✅ | 698 MiB ✅ | 667 MiB ✅ | 1062 MiB ✅ | 1048 MiB ✅ | 1010 MiB ✅ | 1029 MiB ✅ | 1035 MiB ✅ | 1051 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 1.1 s | 1.0 s | 0.8 s | 1.0 s | 0.9 s | 2.1 s | 2.2 s | 2.5 s | 1.6 s | 2.5 s | 2.3 s | 0.3 s | 0.3 s | 0.3 s | 0.4 s | 0.4 s | 0.4 s | 1.0 s | 0.9 s | 1.0 s | 1.1 s | 0.9 s | 1.2 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.6 s | 1.0 s | 0.9 s | 0.8 s | 1.0 s | 0.9 s | 3.3 s | 3.3 s | 3.8 s | 2.1 s | 3.8 s | 3.1 s | 2.8 s | 2.3 s | 2.3 s | 2.5 s | 2.9 s | 2.2 s | 0.9 s | 0.8 s | 1.0 s | 1.1 s | 0.9 s | 1.2 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 152 MiB | 152 MiB | 145 MiB | 149 MiB | 152 MiB | 169 MiB | 251 MiB | 235 MiB | 248 MiB | 263 MiB | 231 MiB | 234 MiB | 211 MiB | 216 MiB | 219 MiB | 208 MiB | 189 MiB | 193 MiB | 147 MiB | 153 MiB | 155 MiB | 149 MiB | 152 MiB | 153 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ⚠️ | 12 ❌ | 11 ❌ | 16 ❌ | 12 ❌ | 11 ❌ | 10 ❌ | 6 ❌ | 5 ❌ | 6 ❌ | 6 ❌ | 6 ❌ | 4 ❌ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 20 MiB | 20 MiB | 19 MiB | 18 MiB | 18 MiB | 19 MiB | 56 MiB | 56 MiB | 57 MiB | 56 MiB | 61 MiB | 56 MiB | 38 MiB | 36 MiB | 41 MiB | 42 MiB | 39 MiB | 39 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 1 ms | 0 ms | 1 ms | 0 ms | 0 ms | 1 ms | 1 ms | 0 ms | 0 ms | 1 ms | 137 ms | 49 ms | 88 ms | 82 ms | 67 ms | 75 ms | 0 ms | 4 ms | 1 ms | 0 ms | 0 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.6 s | 3.1 s | 1.8 s | 1.2 s | 1.8 s | 4.8 s | 5.9 s | 6.2 s | 6.9 s | 7.7 s | 6.9 s | 6.2 s | 5.3 s | 4.0 s | 3.8 s | 4.5 s | 4.9 s | 3.7 s | 1.9 s | 1.9 s | 2.1 s | 2.2 s | 1.7 s | 2.4 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.7 s | 0.9 s | 0.8 s | 0.5 s | 0.8 s | 0.9 s | 0.3 s | 0.3 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s | 0.3 s | 0.2 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 115 MiB | 150 MiB | 135 MiB | 107 MiB | 135 MiB | 97 MiB | 222 MiB | 237 MiB | 232 MiB | 235 MiB | 228 MiB | 237 MiB | 155 MiB | 150 MiB | 135 MiB | 132 MiB | 122 MiB | 146 MiB | 138 MiB | 134 MiB | 150 MiB | 154 MiB | 153 MiB | 143 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 497 ms | n/a | n/a | n/a | n/a | 426 ms | 1662 ms | 1715 ms | 2313 ms | 1418 ms | 2239 ms | 1473 ms | 318 ms | 345 ms | 347 ms | 340 ms | 341 ms | 340 ms | 267 ms | n/a | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.5 s | 0 s | 0 s | 0 s | 0 s | 0.4 s | 5.2 s | 5.3 s | 7.5 s | 5.4 s | 6.1 s | 4.8 s | 1.8 s | 1.5 s | 1.8 s | 1.9 s | 1.9 s | 1.2 s | 0.3 s | 0 s | 0 s | 0 s | 0 s | 0 s |
