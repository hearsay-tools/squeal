# Squeal performance scorecard

Squeal 0.1.704 vs 0.1.706 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2591 MiB/s · 2026-12-01T08:23:46.126Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 84 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 72 | 93 | 98 | 78 | 78 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.704-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.704-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.704-r3 | 500 | 1 | 0% | 0 | ✅ | 85 | 63 | 88 | 90 | 83 | 100 |
| ref@0.1.706-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.706-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| ref@0.1.706-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| size-l@0.1.704-r1 | 2000 | 1 | 0% | 0 | ✅ | 76 | 63 | 88 | 90 | 67 | 75 |
| size-l@0.1.704-r2 | 2000 | 1 | 0% | 0 | ✅ | 70 | 63 | 88 | 100 | 50 | 50 |
| size-l@0.1.704-r3 | 2000 | 1 | 0% | 0 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| size-l@0.1.706-r1 | 2000 | 1 | 0% | 0 | ✅ | 69 | 50 | 88 | 90 | 67 | 50 |
| size-l@0.1.706-r2 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 100 | 90 | 50 | 50 |
| size-l@0.1.706-r3 | 2000 | 1 | 0% | 0 | ✅ | 83 | 75 | 100 | 100 | 67 | 75 |
| wt-3@0.1.704-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.704-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.704-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.706-r1 | 500 | 3 | 0% | 0 | ✅ | 84 | 88 | 100 | 100 | 83 | 50 |
| wt-3@0.1.706-r2 | 500 | 3 | 0% | 0 | ✅ | 85 | 75 | 100 | 90 | 83 | 75 |
| wt-3@0.1.706-r3 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| load-50@0.1.704-r1 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.704-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.704-r3 | 500 | 1 | 50% | 0 | ✅ | 80 | 75 | 75 | 90 | 83 | 75 |
| load-50@0.1.706-r1 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.706-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.706-r3 | 500 | 1 | 50% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |

## 0.1.704 compared with 0.1.706 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.704 | 3 | ✅ | 90 (85–94) |  |  |  |  |  |  |
| ref | 0.1.706 | 3 | ✅ | 89 (87–92) | -1 noise | +0 | -8 | +3 | +0 | +0 |
| size-l | 0.1.704 | 3 | ✅ | 75 (70–78) |  |  |  |  |  |  |
| size-l | 0.1.706 | 3 | ✅ | 74 (69–83) | -1 noise | -4 | +4 | -3 | +0 | +0 |
| wt-3 | 0.1.704 | 3 | ✅ | 85 (82–87) |  |  |  |  |  |  |
| wt-3 | 0.1.706 | 3 | ✅ | 84 (84–85) | -1 noise | +0 | +0 | -3 | +0 | +0 |
| load-50 | 0.1.704 | 3 | ✅ | 87 (80–92) |  |  |  |  |  |  |
| load-50 | 0.1.706 | 3 | ✅ | 86 (84–89) | -1 noise | -8 | +8 | +3 | +0 | -8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.704 | 0.1.706 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 38 ms (34–41) | 37 ms (33–45) | -1% noise |
| ref | Hook before each tool call (slowest 5%) | 81 ms (67–103) | 91 ms (61–112) | +12% noise |
| ref | Hook after each batch of tool calls (median) | 49 ms (45–56) | 48 ms (41–60) | -2% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 436 ms (84–788) | 241 ms (87–541) | -45% noise |
| ref | Hook before each tool call (slowest 1%) | 95 ms (68–121) | 104 ms (62–126) | +9% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 767 ms (385–1043) | 403 ms (111–808) | -47% noise |
| ref | Hook write wait for the daemon main thread (longest) | 763 ms (407–988) | 341 ms (1–754) | -55% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 1.7 (1–2) | 1 (0–2) | -40% noise |
| ref | Hook at session start (slowest) | 316 ms (244–456) | 150 ms (106–174) | -53% |
| ref | `squeal status` (slowest 5%) | 103 ms (86–134) | 106 ms (87–132) | +3% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1395 ms (1135–1676) | 1247 ms (1138–1456) | -11% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core | 0.2 % core (0.1–0.3) | -8% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.6–0.9) | 0.7 s (0.7–0.9) | -3% noise |
| ref | Daemon memory, peak | 400 MiB (381–418) | 410 MiB (374–454) | +3% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1077 MiB (1064–1099) | 1090 MiB (1046–1136) | +1% noise |
| ref | Store process memory, peak | 153 MiB (149–155) | 148 MiB (147–151) | -3% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.1 s (0.1–0.2) | 0.2 s (0.1–0.2) | +11% noise |
| ref | `squeal impact` memory, peak | 123 MiB (118–126) | 117 MiB (111–124) | -5% noise |
| size-l | Hook before each tool call (median) | 36 ms (33–41) | 39 ms (37–43) | +9% noise |
| size-l | Hook before each tool call (slowest 5%) | 104 ms (51–162) | 157 ms (104–215) | +51% noise |
| size-l | Hook after each batch of tool calls (median) | 62 ms (54–76) | 64 ms (63–66) | +4% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 393 ms (285–481) | 550 ms (149–1077) | +40% noise |
| size-l | Hook before each tool call (slowest 1%) | 131 ms (108–163) | 198 ms (132–308) | +51% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 665 ms (535–735) | 753 ms (204–1113) | +13% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 603 ms (457–722) | 779 ms (7–1181) | +29% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 2 (1–3) | 1.7 (0–3) | -17% noise |
| size-l | Hook at session start (slowest) | 322 ms (194–406) | 340 ms (310–399) | +6% noise |
| size-l | `squeal status` (slowest 5%) | 141 ms (112–196) | 184 ms (144–244) | +31% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1408 ms (1303–1466) | 1567 ms (1195–2109) | +11% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.0–0.7) | 0.3 % core | -2% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 1.8 s (1.7–1.9) | 1.8 s (1.8–1.9) | +0% noise |
| size-l | Daemon memory, peak | 611 MiB (582–651) | 598 MiB (572–636) | -2% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1480 MiB (1448–1507) | 1453 MiB (1393–1513) | -2% noise |
| size-l | Store process memory, peak | 263 MiB (244–278) | 278 MiB (258–312) | +6% noise |
| size-l | Store writes that held the lock over 250 ms | 7 (3–9) | 5 (3–7) | -29% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1322 ms (1277–1380) | 1312 ms (1250–1360) | -1% noise |
| size-l | Logged lock holds, total | 3.1 s (2.0–3.7) | 2.4 s (1.8–3.0) | -22% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.4–0.5) | 0.4 s | -19% noise |
| size-l | `squeal impact` memory, peak | 229 MiB (227–234) | 222 MiB (217–228) | -3% noise |
| wt-3 | Hook before each tool call (median) | 39 ms (35–43) | 48 ms (39–57) | +22% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 98 ms (78–117) | 109 ms (79–135) | +11% noise |
| wt-3 | Hook after each batch of tool calls (median) | 52 ms (46–60) | 64 ms (54–79) | +23% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 196 ms (107–352) | 192 ms (176–208) | -2% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 159 ms (158–161) | 151 ms (125–172) | -5% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 655 ms (345–893) | 685 ms (446–868) | +5% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 782 ms (654–924) | 1000 ms (794–1298) | +28% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 3.3 (1–6) | 2.7 (1–4) | -20% noise |
| wt-3 | Hook at session start (slowest) | 161 ms (117–207) | 197 ms (173–217) | +22% noise |
| wt-3 | `squeal status` (slowest 5%) | 128 ms (119–142) | 153 ms (126–180) | +19% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1175 ms (1119–1257) | 1192 ms (1147–1226) | +1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core | 0.3 % core (0.2–0.5) | +32% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.5 s (0.3–0.8) | 0.3 s (0.3–0.4) | -35% noise |
| wt-3 | Daemon memory, peak | 393 MiB (365–433) | 390 MiB (369–414) | -1% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 691 MiB (677–705) | 722 MiB (714–729) | +4% |
| wt-3 | Store process memory, peak | 210 MiB (209–213) | 222 MiB (215–236) | +6% |
| wt-3 | Store writes that held the lock over 250 ms | 2.7 (1–5) | 2.3 (1–4) | -12% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 293 ms (274–305) | 299 ms (278–321) | +2% noise |
| wt-3 | Logged lock holds, total | 0.7 s (0.3–1.3) | 0.7 s (0.3–1.1) | -8% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -2% noise |
| wt-3 | `squeal impact` memory, peak | 119 MiB (113–129) | 136 MiB (112–151) | +14% noise |
| load-50 | Hook before each tool call (median) | 49 ms (37–57) | 50 ms (42–61) | +2% noise |
| load-50 | Hook before each tool call (slowest 5%) | 89 ms (62–125) | 151 ms (107–207) | +69% noise |
| load-50 | Hook after each batch of tool calls (median) | 67 ms (53–84) | 63 ms (56–73) | -5% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 140 ms (88–189) | 119 ms (83–159) | -16% noise |
| load-50 | Hook before each tool call (slowest 1%) | 93 ms (66–127) | 176 ms (118–238) | +88% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 387 ms (93–578) | 221 ms (170–278) | -43% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 383 ms (29–596) | 149 ms (77–215) | -61% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0.7 (0–1) | 0 | -100% noise |
| load-50 | Hook at session start (slowest) | 285 ms (247–334) | 144 ms (125–177) | -49% |
| load-50 | `squeal status` (slowest 5%) | 131 ms (105–159) | 129 ms (113–144) | -2% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1187 ms (1142–1224) | 1160 ms (1125–1192) | -2% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.2 % core (0.2–0.3) | -34% |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.7–1.1) | 0.9 s (0.8–1.0) | +4% noise |
| load-50 | Daemon memory, peak | 412 MiB (403–418) | 396 MiB (387–411) | -4% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1056 MiB (1056–1057) | 1060 MiB (1053–1065) | +0% noise |
| load-50 | Store process memory, peak | 150 MiB (149–151) | 152 MiB (149–154) | +1% noise |
| load-50 | Store writes that held the lock over 250 ms | 0.7 (0–2) | 1.3 (0–2) | +100% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 423 ms | 311 ms (285–337) | -26% |
| load-50 | Logged lock holds, total | 0.2 s (0–0.7) | 0.4 s (0–0.7) | +75% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.3 s (0.2–0.3) | +54% noise |
| load-50 | `squeal impact` memory, peak | 130 MiB (114–148) | 147 MiB (142–151) | +13% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 17 of 24 cells: ref@0.1.704-r3 103 ms ⚠️, ref@0.1.706-r1 112 ms ⚠️, ref@0.1.706-r3 99 ms ⚠️, size-l@0.1.704-r1 162 ms ⚠️, size-l@0.1.704-r2 100 ms ⚠️, size-l@0.1.706-r1 215 ms ❌, size-l@0.1.706-r2 152 ms ⚠️, size-l@0.1.706-r3 104 ms ⚠️, wt-3@0.1.704-r2 117 ms ⚠️, wt-3@0.1.704-r3 99 ms ⚠️, wt-3@0.1.706-r2 114 ms ⚠️, wt-3@0.1.706-r3 135 ms ⚠️, load-50@0.1.704-r2 125 ms ⚠️, load-50@0.1.704-r3 82 ms ⚠️, load-50@0.1.706-r1 107 ms ⚠️, load-50@0.1.706-r2 141 ms ⚠️, load-50@0.1.706-r3 207 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.704-r1 84 ms ⚠️, ref@0.1.704-r2 436 ms ❌, ref@0.1.704-r3 788 ms ❌, ref@0.1.706-r1 87 ms ⚠️, ref@0.1.706-r2 95 ms ⚠️, ref@0.1.706-r3 541 ms ❌, size-l@0.1.704-r1 481 ms ❌, size-l@0.1.704-r2 412 ms ❌, size-l@0.1.704-r3 285 ms ❌, size-l@0.1.706-r1 1077 ms ❌, size-l@0.1.706-r2 423 ms ❌, size-l@0.1.706-r3 149 ms ⚠️, wt-3@0.1.704-r1 352 ms ❌, wt-3@0.1.704-r2 107 ms ⚠️, wt-3@0.1.704-r3 129 ms ⚠️, wt-3@0.1.706-r1 176 ms ⚠️, wt-3@0.1.706-r2 193 ms ⚠️, wt-3@0.1.706-r3 208 ms ❌, load-50@0.1.704-r1 88 ms ⚠️, load-50@0.1.704-r2 144 ms ⚠️, load-50@0.1.704-r3 189 ms ⚠️, load-50@0.1.706-r1 83 ms ⚠️, load-50@0.1.706-r2 114 ms ⚠️, load-50@0.1.706-r3 159 ms ⚠️
- **Commands · `squeal start` in the main worktree** (healthy ≤ 2000 ms): 1 of 24 cells: load-50@0.1.704-r3 2216 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 12 of 24 cells: ref@0.1.704-r3 1.33 x ⚠️, ref@0.1.706-r1 1.40 x ⚠️, ref@0.1.706-r2 1.42 x ⚠️, ref@0.1.706-r3 1.33 x ⚠️, size-l@0.1.704-r1 1.37 x ⚠️, size-l@0.1.704-r2 1.32 x ⚠️, size-l@0.1.706-r1 1.36 x ⚠️, load-50@0.1.704-r1 1.67 x ⚠️, load-50@0.1.704-r2 1.55 x ⚠️, load-50@0.1.704-r3 1.33 x ⚠️, load-50@0.1.706-r1 1.39 x ⚠️, load-50@0.1.706-r2 1.48 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 6 of 24 cells: ref@0.1.704-r3 10002 ms ⚠️, size-l@0.1.704-r1 10613 ms ⚠️, size-l@0.1.706-r1 10535 ms ⚠️, size-l@0.1.706-r2 10731 ms ⚠️, wt-3@0.1.706-r2 11515 ms ⚠️, load-50@0.1.704-r3 14617 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.704-r1 418 MiB ⚠️, ref@0.1.704-r2 381 MiB ⚠️, ref@0.1.704-r3 400 MiB ⚠️, ref@0.1.706-r1 402 MiB ⚠️, ref@0.1.706-r2 454 MiB ⚠️, ref@0.1.706-r3 374 MiB ⚠️, size-l@0.1.704-r1 600 MiB ⚠️, size-l@0.1.704-r2 651 MiB ❌, size-l@0.1.704-r3 582 MiB ⚠️, size-l@0.1.706-r1 588 MiB ⚠️, size-l@0.1.706-r2 636 MiB ❌, size-l@0.1.706-r3 572 MiB ⚠️, wt-3@0.1.704-r1 433 MiB ⚠️, wt-3@0.1.704-r2 380 MiB ⚠️, wt-3@0.1.704-r3 365 MiB ⚠️, wt-3@0.1.706-r1 386 MiB ⚠️, wt-3@0.1.706-r2 414 MiB ⚠️, wt-3@0.1.706-r3 369 MiB ⚠️, load-50@0.1.704-r1 417 MiB ⚠️, load-50@0.1.704-r2 403 MiB ⚠️, load-50@0.1.704-r3 418 MiB ⚠️, load-50@0.1.706-r1 387 MiB ⚠️, load-50@0.1.706-r2 392 MiB ⚠️, load-50@0.1.706-r3 411 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.704-r1 1507 MiB ⚠️, size-l@0.1.704-r2 1486 MiB ⚠️, size-l@0.1.704-r3 1448 MiB ⚠️, size-l@0.1.706-r1 1393 MiB ⚠️, size-l@0.1.706-r2 1513 MiB ⚠️, size-l@0.1.706-r3 1454 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 15 of 24 cells: size-l@0.1.704-r1 3 ⚠️, size-l@0.1.704-r2 9 ❌, size-l@0.1.704-r3 9 ❌, size-l@0.1.706-r1 5 ❌, size-l@0.1.706-r2 7 ❌, size-l@0.1.706-r3 3 ⚠️, wt-3@0.1.704-r1 5 ❌, wt-3@0.1.704-r2 2 ⚠️, wt-3@0.1.704-r3 1 ⚠️, wt-3@0.1.706-r1 4 ❌, wt-3@0.1.706-r2 1 ⚠️, wt-3@0.1.706-r3 2 ⚠️, load-50@0.1.704-r3 2 ⚠️, load-50@0.1.706-r1 2 ⚠️, load-50@0.1.706-r3 2 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.704-r1: SHA-256 2581→2576 MiB/s, steal 0.0%
- ref@0.1.704-r2: SHA-256 2591→2588 MiB/s, steal 0.0%
- ref@0.1.704-r3: SHA-256 2587→2540 MiB/s, steal 0.0%
- ref@0.1.706-r1: SHA-256 2547→2489 MiB/s, steal 0.0%
- ref@0.1.706-r2: SHA-256 2499→2588 MiB/s, steal 0.0%
- ref@0.1.706-r3: SHA-256 2552→2584 MiB/s, steal 0.0%
- size-l@0.1.704-r1: SHA-256 2564→2589 MiB/s, steal 0.1%
- size-l@0.1.704-r2: SHA-256 2591→2469 MiB/s, steal 0.0%
- size-l@0.1.704-r3: SHA-256 2573→2535 MiB/s, steal 0.0%
- size-l@0.1.706-r1: SHA-256 2592→2587 MiB/s, steal 0.0%
- size-l@0.1.706-r2: SHA-256 2420→2582 MiB/s, steal 0.3%
- size-l@0.1.706-r3: SHA-256 2585→2567 MiB/s, steal 0.0%
- wt-3@0.1.704-r1: SHA-256 2504→2502 MiB/s, steal 0.0%
- wt-3@0.1.704-r2: SHA-256 2550→2560 MiB/s, steal 0.0%
- wt-3@0.1.704-r3: SHA-256 2560→2537 MiB/s, steal 0.0%
- wt-3@0.1.706-r1: SHA-256 2497→2379 MiB/s, steal 0.1%
- wt-3@0.1.706-r2: SHA-256 2384→2542 MiB/s, steal 0.0%
- wt-3@0.1.706-r3: SHA-256 2542→2491 MiB/s, steal 0.4%
- load-50@0.1.704-r1: SHA-256 2463→2494 MiB/s, steal 0.1%
- load-50@0.1.704-r2: SHA-256 2482→2547 MiB/s, steal 0.0%
- load-50@0.1.704-r3: SHA-256 2341→2448 MiB/s, steal 0.3%
- load-50@0.1.706-r1: SHA-256 2448→2495 MiB/s, steal 0.1%
- load-50@0.1.706-r2: SHA-256 2570→2370 MiB/s, steal 0.0%
- load-50@0.1.706-r3: SHA-256 2322→2345 MiB/s, steal 0.1%

## Every metric

| Metric | Healthy | Warn | ref@0.1.704-r1 | ref@0.1.704-r2 | ref@0.1.704-r3 | ref@0.1.706-r1 | ref@0.1.706-r2 | ref@0.1.706-r3 | size-l@0.1.704-r1 | size-l@0.1.704-r2 | size-l@0.1.704-r3 | size-l@0.1.706-r1 | size-l@0.1.706-r2 | size-l@0.1.706-r3 | wt-3@0.1.704-r1 | wt-3@0.1.704-r2 | wt-3@0.1.704-r3 | wt-3@0.1.706-r1 | wt-3@0.1.706-r2 | wt-3@0.1.706-r3 | load-50@0.1.704-r1 | load-50@0.1.704-r2 | load-50@0.1.704-r3 | load-50@0.1.706-r1 | load-50@0.1.706-r2 | load-50@0.1.706-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 41 ms | 34 ms | 38 ms | 45 ms | 33 ms | 33 ms | 41 ms | 33 ms | 34 ms | 37 ms | 43 ms | 38 ms | 35 ms | 39 ms | 43 ms | 39 ms | 47 ms | 57 ms | 37 ms | 57 ms | 52 ms | 42 ms | 45 ms | 61 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 67 ms ✅ | 73 ms ✅ | 103 ms ⚠️ | 112 ms ⚠️ | 61 ms ✅ | 99 ms ⚠️ | 162 ms ⚠️ | 100 ms ⚠️ | 51 ms ✅ | 215 ms ❌ | 152 ms ⚠️ | 104 ms ⚠️ | 78 ms ✅ | 117 ms ⚠️ | 99 ms ⚠️ | 79 ms ✅ | 114 ms ⚠️ | 135 ms ⚠️ | 62 ms ✅ | 125 ms ⚠️ | 82 ms ⚠️ | 107 ms ⚠️ | 141 ms ⚠️ | 207 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 56 ms | 45 ms | 45 ms | 60 ms | 42 ms | 41 ms | 76 ms | 54 ms | 56 ms | 63 ms | 66 ms | 64 ms | 46 ms | 51 ms | 60 ms | 54 ms | 60 ms | 79 ms | 53 ms | 64 ms | 84 ms | 56 ms | 61 ms | 73 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 84 ms ⚠️ | 436 ms ❌ | 788 ms ❌ | 87 ms ⚠️ | 95 ms ⚠️ | 541 ms ❌ | 481 ms ❌ | 412 ms ❌ | 285 ms ❌ | 1077 ms ❌ | 423 ms ❌ | 149 ms ⚠️ | 352 ms ❌ | 107 ms ⚠️ | 129 ms ⚠️ | 176 ms ⚠️ | 193 ms ⚠️ | 208 ms ❌ | 88 ms ⚠️ | 144 ms ⚠️ | 189 ms ⚠️ | 83 ms ⚠️ | 114 ms ⚠️ | 159 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 68 ms | 95 ms | 121 ms | 126 ms | 62 ms | 123 ms | 163 ms | 120 ms | 108 ms | 308 ms | 153 ms | 132 ms | 159 ms | 158 ms | 161 ms | 125 ms | 172 ms | 156 ms | 66 ms | 127 ms | 86 ms | 118 ms | 171 ms | 238 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 68 ms | 101 ms | 126 ms | 130 ms | 62 ms | 129 ms | 164 ms | 125 ms | 123 ms | 331 ms | 154 ms | 139 ms | 180 ms | 199 ms | 225 ms | 149 ms | 202 ms | 174 ms | 68 ms | 128 ms | 88 ms | 121 ms | 179 ms | 246 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 385 ms | 874 ms | 1043 ms | 111 ms | 291 ms | 808 ms | 735 ms | 724 ms | 535 ms | 1113 ms | 943 ms | 204 ms | 727 ms | 893 ms | 345 ms | 868 ms | 742 ms | 446 ms | 93 ms | 491 ms | 578 ms | 214 ms | 170 ms | 278 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 490 ms | 972 ms | 1051 ms | 119 ms | 357 ms | 834 ms | 781 ms | 834 ms | 603 ms | 1114 ms | 1095 ms | 223 ms | 838 ms | 1008 ms | 744 ms | 1061 ms | 864 ms | 1053 ms | 94 ms | 607 ms | 713 ms | 259 ms | 188 ms | 318 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 407 ms | 895 ms | 988 ms | 1 ms | 269 ms | 754 ms | 631 ms | 722 ms | 457 ms | 1148 ms | 1181 ms | 7 ms | 769 ms | 924 ms | 654 ms | 1298 ms | 794 ms | 909 ms | 29 ms | 525 ms | 596 ms | 156 ms | 77 ms | 215 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 407 ms | 895 ms | 988 ms | 1 ms | 269 ms | 754 ms | 631 ms | 722 ms | 457 ms | 1148 ms | 1181 ms | 7 ms | 769 ms | 924 ms | 654 ms | 1298 ms | 794 ms | 909 ms | 29 ms | 525 ms | 596 ms | 156 ms | 77 ms | 215 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 1 | 2 | 2 | 0 | 1 | 2 | 2 | 3 | 1 | 3 | 2 | 0 | 6 | 3 | 1 | 4 | 3 | 1 | 0 | 1 | 1 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 456 ms ✅ | 244 ms ✅ | 249 ms ✅ | 170 ms ✅ | 174 ms ✅ | 106 ms ✅ | 365 ms ✅ | 406 ms ✅ | 194 ms ✅ | 310 ms ✅ | 313 ms ✅ | 399 ms ✅ | 159 ms ✅ | 207 ms ✅ | 117 ms ✅ | 173 ms ✅ | 200 ms ✅ | 217 ms ✅ | 273 ms ✅ | 247 ms ✅ | 334 ms ✅ | 177 ms ✅ | 125 ms ✅ | 132 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 67 ms ✅ | 66 ms ✅ | 81 ms ✅ | 129 ms ✅ | 67 ms ✅ | 67 ms ✅ | 131 ms ✅ | 237 ms ✅ | 202 ms ✅ | 216 ms ✅ | 131 ms ✅ | 162 ms ✅ | 114 ms ✅ | 190 ms ✅ | 136 ms ✅ | 284 ms ✅ | 103 ms ✅ | 97 ms ✅ | 170 ms ✅ | 93 ms ✅ | 142 ms ✅ | 98 ms ✅ | 123 ms ✅ | 117 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 134 ms ✅ | 86 ms ✅ | 89 ms ✅ | 132 ms ✅ | 99 ms ✅ | 87 ms ✅ | 196 ms ✅ | 115 ms ✅ | 112 ms ✅ | 144 ms ✅ | 244 ms ✅ | 164 ms ✅ | 119 ms ✅ | 124 ms ✅ | 142 ms ✅ | 126 ms ✅ | 154 ms ✅ | 180 ms ✅ | 105 ms ✅ | 129 ms ✅ | 159 ms ✅ | 113 ms ✅ | 128 ms ✅ | 144 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 128 ms ✅ | 86 ms ✅ | 91 ms ✅ | 116 ms ✅ | 93 ms ✅ | 83 ms ✅ | 155 ms ✅ | 111 ms ✅ | 110 ms ✅ | 135 ms ✅ | 197 ms ✅ | 153 ms ✅ | 116 ms ✅ | 115 ms ✅ | 119 ms ✅ | 132 ms ✅ | 145 ms ✅ | 180 ms ✅ | 100 ms ✅ | 142 ms ✅ | 180 ms ✅ | 112 ms ✅ | 132 ms ✅ | 147 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 545 ms ✅ | 596 ms ✅ | 632 ms ✅ | 610 ms ✅ | 839 ms ✅ | 607 ms ✅ | 1021 ms ✅ | 825 ms ✅ | 961 ms ✅ | 559 ms ✅ | 1000 ms ✅ | 525 ms ✅ | 536 ms ✅ | 583 ms ✅ | 825 ms ✅ | 716 ms ✅ | 1096 ms ✅ | 1002 ms ✅ | 1389 ms ✅ | 771 ms ✅ | 2216 ms ⚠️ | 546 ms ✅ | 1075 ms ✅ | 557 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 197 ms ✅ | 196 ms ✅ | 190 ms ✅ | 274 ms ✅ | 215 ms ✅ | 309 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.25 x ✅ | 1.29 x ✅ | 1.33 x ⚠️ | 1.40 x ⚠️ | 1.42 x ⚠️ | 1.33 x ⚠️ | 1.37 x ⚠️ | 1.32 x ⚠️ | 1.27 x ✅ | 1.36 x ⚠️ | 1.13 x ✅ | 1.27 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1.67 x ⚠️ | 1.55 x ⚠️ | 1.33 x ⚠️ | 1.39 x ⚠️ | 1.48 x ⚠️ | 1.19 x ✅ |
| Full run with Squeal (`cmd.runAll`) | report |  | 35 s | 35 s | 36 s | 39 s | 40 s | 36 s | 158 s | 144 s | 144 s | 147 s | 147 s | 136 s | 38 s | 36 s | 38 s | 43 s | 47 s | 40 s | 60 s | 53 s | 55 s | 50 s | 53 s | 46 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1135 ms ✅ | 1373 ms ✅ | 1676 ms ✅ | 1146 ms ✅ | 1138 ms ✅ | 1456 ms ✅ | 1455 ms ✅ | 1466 ms ✅ | 1303 ms ✅ | 2109 ms ✅ | 1396 ms ✅ | 1195 ms ✅ | 1257 ms ✅ | 1119 ms ✅ | 1150 ms ✅ | 1147 ms ✅ | 1226 ms ✅ | 1204 ms ✅ | 1142 ms ✅ | 1196 ms ✅ | 1224 ms ✅ | 1125 ms ✅ | 1162 ms ✅ | 1192 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 949 ms ✅ | 1434 ms ✅ | 1412 ms ✅ | 1457 ms ✅ | 930 ms ✅ | 1911 ms ✅ | 2134 ms ✅ | 2008 ms ✅ | 1507 ms ✅ | 2539 ms ✅ | 2604 ms ✅ | 2094 ms ✅ | 1397 ms ✅ | 1423 ms ✅ | 1434 ms ✅ | 985 ms ✅ | 563 ms ✅ | 1498 ms ✅ | 1954 ms ✅ | 2070 ms ✅ | 2101 ms ✅ | 1497 ms ✅ | 2005 ms ✅ | 2058 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 6471 ms ✅ | 5426 ms ✅ | 10002 ms ⚠️ | 7060 ms ✅ | 5434 ms ✅ | 8533 ms ✅ | 10613 ms ⚠️ | 8052 ms ✅ | 6049 ms ✅ | 10535 ms ⚠️ | 10731 ms ⚠️ | 8097 ms ✅ | 7425 ms ✅ | 8456 ms ✅ | 7452 ms ✅ | 8465 ms ✅ | 11515 ms ⚠️ | 9631 ms ✅ | 6011 ms ✅ | 7510 ms ✅ | 14617 ms ⚠️ | 7700 ms ✅ | 8191 ms ✅ | 9662 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 40 s ✅ | 35 s ✅ | 37 s ✅ | 35 s ✅ | 33 s ✅ | 34 s ✅ | 148 s ✅ | 161 s ✅ | 151 s ✅ | 154 s ✅ | 146 s ✅ | 138 s ✅ | 118 s ✅ | 105 s ✅ | 113 s ✅ | 129 s ✅ | 111 s ✅ | 102 s ✅ | 52 s ✅ | 58 s ✅ | 58 s ✅ | 59 s ✅ | 65 s ✅ | 66 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.7 % core ✅ | 0.0 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 418 MiB ⚠️ | 381 MiB ⚠️ | 400 MiB ⚠️ | 402 MiB ⚠️ | 454 MiB ⚠️ | 374 MiB ⚠️ | 600 MiB ⚠️ | 651 MiB ❌ | 582 MiB ⚠️ | 588 MiB ⚠️ | 636 MiB ❌ | 572 MiB ⚠️ | 433 MiB ⚠️ | 380 MiB ⚠️ | 365 MiB ⚠️ | 386 MiB ⚠️ | 414 MiB ⚠️ | 369 MiB ⚠️ | 417 MiB ⚠️ | 403 MiB ⚠️ | 418 MiB ⚠️ | 387 MiB ⚠️ | 392 MiB ⚠️ | 411 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1099 MiB ✅ | 1064 MiB ✅ | 1068 MiB ✅ | 1088 MiB ✅ | 1136 MiB ✅ | 1046 MiB ✅ | 1507 MiB ⚠️ | 1486 MiB ⚠️ | 1448 MiB ⚠️ | 1393 MiB ⚠️ | 1513 MiB ⚠️ | 1454 MiB ⚠️ | 690 MiB ✅ | 705 MiB ✅ | 677 MiB ✅ | 729 MiB ✅ | 714 MiB ✅ | 722 MiB ✅ | 1056 MiB ✅ | 1057 MiB ✅ | 1056 MiB ✅ | 1053 MiB ✅ | 1062 MiB ✅ | 1065 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 0.6 s | 0.7 s | 0.9 s | 0.7 s | 0.7 s | 1.7 s | 1.9 s | 1.9 s | 1.8 s | 1.8 s | 1.9 s | 0.5 s | 0.3 s | 0.8 s | 0.3 s | 0.3 s | 0.4 s | 0.7 s | 0.9 s | 1.1 s | 0.8 s | 0.9 s | 1.0 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.8 s | 0.6 s | 0.7 s | 0.8 s | 0.6 s | 0.6 s | 2.0 s | 1.9 s | 1.8 s | 1.9 s | 1.9 s | 1.7 s | 1.5 s | 1.6 s | 1.7 s | 1.9 s | 1.9 s | 2.3 s | 0.6 s | 0.8 s | 1.0 s | 0.7 s | 0.8 s | 1.0 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 155 MiB | 149 MiB | 155 MiB | 147 MiB | 148 MiB | 151 MiB | 267 MiB | 278 MiB | 244 MiB | 263 MiB | 312 MiB | 258 MiB | 209 MiB | 213 MiB | 209 MiB | 216 MiB | 236 MiB | 215 MiB | 151 MiB | 151 MiB | 149 MiB | 154 MiB | 149 MiB | 154 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 3 ⚠️ | 9 ❌ | 9 ❌ | 5 ❌ | 7 ❌ | 3 ⚠️ | 5 ❌ | 2 ⚠️ | 1 ⚠️ | 4 ❌ | 1 ⚠️ | 2 ⚠️ | 0 ✅ | 0 ✅ | 2 ⚠️ | 2 ⚠️ | 0 ✅ | 2 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 18 MiB | 17 MiB | 20 MiB | 18 MiB | 18 MiB | 57 MiB | 56 MiB | 56 MiB | 56 MiB | 63 MiB | 63 MiB | 39 MiB | 37 MiB | 39 MiB | 41 MiB | 41 MiB | 36 MiB | 20 MiB | 18 MiB | 19 MiB | 18 MiB | 17 MiB | 17 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 2 ms | 0 ms | 0 ms | 1 ms | 151 ms | 294 ms | 443 ms | 376 ms | 266 ms | 369 ms | 0 ms | 0 ms | 0 ms | 2 ms | 0 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 8.5 s | 9.5 s | 16 s | 11 s | 7.7 s | 14 s | 34 s | 26 s | 18 s | 28 s | 28 s | 16 s | 29 s | 37 s | 23 s | 37 s | 40 s | 42 s | 10 s | 12 s | 26 s | 15 s | 14 s | 17 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.1 s | 0.1 s | 0.2 s | 0.2 s | 0.2 s | 0.1 s | 0.4 s | 0.5 s | 0.5 s | 0.4 s | 0.4 s | 0.4 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 126 MiB | 126 MiB | 118 MiB | 111 MiB | 118 MiB | 124 MiB | 228 MiB | 234 MiB | 227 MiB | 217 MiB | 222 MiB | 228 MiB | 129 MiB | 113 MiB | 117 MiB | 145 MiB | 151 MiB | 112 MiB | 129 MiB | 148 MiB | 114 MiB | 151 MiB | 148 MiB | 142 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 1277 ms | 1380 ms | 1308 ms | 1360 ms | 1327 ms | 1250 ms | 305 ms | 274 ms | 299 ms | 321 ms | 297 ms | 278 ms | n/a | n/a | 423 ms | 337 ms | n/a | 285 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 2.0 s | 3.6 s | 3.7 s | 2.5 s | 3.0 s | 1.8 s | 1.3 s | 0.5 s | 0.3 s | 1.1 s | 0.3 s | 0.6 s | 0 s | 0 s | 0.7 s | 0.7 s | 0 s | 0.6 s |
