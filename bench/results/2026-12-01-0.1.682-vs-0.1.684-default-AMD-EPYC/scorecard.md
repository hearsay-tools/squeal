# Squeal performance scorecard

Squeal 0.1.682 vs 0.1.684 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2507 MiB/s · 2026-11-30T19:46:18.616Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 81 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 71 | 93 | 91 | 77 | 71 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.682-r1 | 500 | 1 | 0% | 0 | ✅ | 75 | 75 | 88 | 80 | 83 | 50 |
| ref@0.1.682-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.682-r3 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.684-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.684-r2 | 500 | 1 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| ref@0.1.684-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| size-l@0.1.682-r1 | 2000 | 1 | 0% | 0 | ✅ | 70 | 63 | 88 | 100 | 50 | 50 |
| size-l@0.1.682-r2 | 2000 | 1 | 0% | 0 | ✅ | 75 | 63 | 88 | 100 | 50 | 75 |
| size-l@0.1.682-r3 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 100 | 90 | 50 | 50 |
| size-l@0.1.684-r1 | 2000 | 1 | 0% | 0 | ✅ | 75 | 75 | 100 | 100 | 50 | 50 |
| size-l@0.1.684-r2 | 2000 | 1 | 0% | 0 | ✅ | 70 | 63 | 88 | 100 | 50 | 50 |
| size-l@0.1.684-r3 | 2000 | 1 | 0% | 0 | ✅ | 76 | 75 | 88 | 100 | 67 | 50 |
| wt-3@0.1.682-r1 | 500 | 3 | 0% | 0 | ✅ | 89 | 88 | 100 | 100 | 83 | 75 |
| wt-3@0.1.682-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.682-r3 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| wt-3@0.1.684-r1 | 500 | 3 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| wt-3@0.1.684-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.684-r3 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| load-50@0.1.682-r1 | 500 | 1 | 50% | 0 | ✅ | 73 | 63 | 88 | 80 | 83 | 50 |
| load-50@0.1.682-r2 | 500 | 1 | 50% | 0 | ✅ | 75 | 75 | 88 | 80 | 83 | 50 |
| load-50@0.1.682-r3 | 500 | 1 | 50% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| load-50@0.1.684-r1 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.684-r2 | 500 | 1 | 50% | 0 | ✅ | 85 | 75 | 75 | 90 | 83 | 100 |
| load-50@0.1.684-r3 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| stress@0.1.682-r1 | 500 | 6 | 100% | 0 | ✅ | 81 | 75 | 100 | 70 | 83 | 75 |
| stress@0.1.682-r2 | 500 | 6 | 100% | 0 | ✅ | 71 | 63 | 88 | 70 | 83 | 50 |
| stress@0.1.682-r3 | 500 | 6 | 100% | 0 | ✅ | 73 | 63 | 100 | 70 | 83 | 50 |
| stress@0.1.684-r1 | 500 | 6 | 100% | 0 | ✅ | 78 | 63 | 100 | 70 | 83 | 75 |
| stress@0.1.684-r2 | 500 | 6 | 100% | 0 | ✅ | 81 | 75 | 100 | 70 | 83 | 75 |
| stress@0.1.684-r3 | 500 | 6 | 100% | 0 | ✅ | 73 | 63 | 100 | 70 | 83 | 50 |

## 0.1.682 compared with 0.1.684 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.682 | 3 | ✅ | 83 (75–89) |  |  |  |  |  |  |
| ref | 0.1.684 | 3 | ✅ | 86 (82–89) | +3 noise | -4 | +4 | +7 | +0 | +8 |
| size-l | 0.1.682 | 3 | ✅ | 72 (70–75) |  |  |  |  |  |  |
| size-l | 0.1.684 | 3 | ✅ | 74 (70–76) | +2 noise | +8 | +0 | +3 | +6 | -8 |
| wt-3 | 0.1.682 | 3 | ✅ | 85 (82–89) |  |  |  |  |  |  |
| wt-3 | 0.1.684 | 3 | ✅ | 89 (87–92) | +4 noise | -4 | +0 | +0 | +0 | +25 |
| load-50 | 0.1.682 | 3 | ✅ | 81 (73–94) |  |  |  |  |  |  |
| load-50 | 0.1.684 | 3 | ✅ | 86 (84–89) | +5 noise | +0 | -8 | +10 | +0 | +25 |
| stress | 0.1.682 | 3 | ✅ | 75 (71–81) |  |  |  |  |  |  |
| stress | 0.1.684 | 3 | ✅ | 77 (73–81) | +3 noise | +0 | +4 | +0 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.682 | 0.1.684 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 48 ms (42–53) | 52 ms (51–55) | +8% noise |
| ref | Hook before each tool call (slowest 5%) | 106 ms (95–111) | 101 ms (94–105) | -4% noise |
| ref | Hook after each batch of tool calls (median) | 68 ms (63–73) | 68 ms (61–74) | -1% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 124 ms (103–136) | 168 ms (112–253) | +36% noise |
| ref | Hook before each tool call (slowest 1%) | 130 ms (108–169) | 108 ms (104–116) | -17% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 238 ms (119–440) | 481 ms (179–825) | +102% noise |
| ref | Hook write wait for the daemon main thread (longest) | 168 ms (1–476) | 565 ms (88–1200) | +235% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 0.7 (0–1) | +100% noise |
| ref | Hook at session start (slowest) | 192 ms (125–284) | 283 ms (138–479) | +47% noise |
| ref | `squeal status` (slowest 5%) | 150 ms (132–165) | 139 ms (124–149) | -7% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1163 ms (1150–1171) | 1221 ms (1175–1293) | +5% |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.1–0.2) | 0.2 % core (0.2–0.3) | +34% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (1.0–1.1) | 1.1 s (1.0–1.3) | +12% noise |
| ref | Daemon memory, peak | 384 MiB (363–408) | 422 MiB (394–475) | +10% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1033 MiB (1010–1045) | 1052 MiB (1020–1078) | +2% noise |
| ref | Store process memory, peak | 152 MiB (151–152) | 159 MiB (151–164) | +4% noise |
| ref | Store writes that held the lock over 250 ms | 2.3 (0–6) | 2.3 (0–7) | +0% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 733 ms (343–1122) | 944 ms | +29% |
| ref | Logged lock holds, total | 1.3 s (0–3.6) | 1.0 s (0–3.1) | -22% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.3 s (0.2–0.3) | +11% noise |
| ref | `squeal impact` memory, peak | 135 MiB (127–145) | 140 MiB (126–149) | +3% noise |
| size-l | Hook before each tool call (median) | 39 ms (35–46) | 36 ms (34–37) | -9% noise |
| size-l | Hook before each tool call (slowest 5%) | 134 ms (124–149) | 106 ms (103–108) | -21% |
| size-l | Hook after each batch of tool calls (median) | 77 ms (55–115) | 62 ms (60–63) | -20% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 551 ms (450–625) | 291 ms (163–519) | -47% noise |
| size-l | Hook before each tool call (slowest 1%) | 154 ms (130–182) | 140 ms (119–177) | -9% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 880 ms (682–983) | 430 ms (195–877) | -51% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 1063 ms (553–1398) | 293 ms (3–854) | -72% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 2.7 (2–3) | 1 (0–3) | -63% noise |
| size-l | Hook at session start (slowest) | 238 ms (198–275) | 263 ms (223–307) | +10% noise |
| size-l | `squeal status` (slowest 5%) | 168 ms (126–245) | 146 ms (136–163) | -13% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1600 ms (1519–1669) | 1329 ms (1203–1562) | -17% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.5) | 0.6 % core (0.4–0.9) | +28% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 2.1 s (1.7–3.0) | 1.9 s (1.8–2.0) | -10% noise |
| size-l | Daemon memory, peak | 642 MiB (620–660) | 602 MiB (555–630) | -6% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1483 MiB (1408–1584) | 1478 MiB (1439–1513) | -0% noise |
| size-l | Store process memory, peak | 268 MiB (258–284) | 277 MiB (251–307) | +3% noise |
| size-l | Store writes that held the lock over 250 ms | 6 (2–11) | 8 (5–10) | +33% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1497 ms (1280–1858) | 1339 ms (1302–1405) | -11% noise |
| size-l | Logged lock holds, total | 3.2 s (1.6–5.3) | 3.6 s (2.9–4.0) | +13% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.4–0.6) | 0.5 s (0.4–0.6) | -4% noise |
| size-l | `squeal impact` memory, peak | 222 MiB (210–228) | 223 MiB (213–230) | +1% noise |
| wt-3 | Hook before each tool call (median) | 41 ms (36–45) | 50 ms (38–67) | +22% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 95 ms (77–110) | 141 ms (94–186) | +48% noise |
| wt-3 | Hook after each batch of tool calls (median) | 57 ms (54–63) | 68 ms (46–95) | +19% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 154 ms (111–215) | 324 ms (131–666) | +111% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 134 ms (90–172) | 163 ms (135–197) | +22% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 442 ms (342–582) | 551 ms (258–1048) | +25% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 455 ms (369–567) | 854 ms (509–1476) | +88% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 2.3 (1–4) | 3 (1–7) | +29% noise |
| wt-3 | Hook at session start (slowest) | 229 ms (206–272) | 231 ms (146–296) | +1% noise |
| wt-3 | `squeal status` (slowest 5%) | 137 ms (103–154) | 178 ms (136–240) | +30% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1157 ms (1136–1185) | 1322 ms (1158–1582) | +14% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.4 % core (0.3–0.6) | +22% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.2 s (0.2–0.3) | 0.4 s (0.3–0.5) | +50% |
| wt-3 | Daemon memory, peak | 429 MiB (399–480) | 393 MiB (384–410) | -8% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 730 MiB (707–769) | 715 MiB (712–720) | -2% noise |
| wt-3 | Store process memory, peak | 212 MiB (204–223) | 216 MiB (207–223) | +1% noise |
| wt-3 | Store writes that held the lock over 250 ms | 3.3 (1–6) | 0.7 (0–2) | -80% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 400 ms (302–457) | 276 ms | -31% |
| wt-3 | Logged lock holds, total | 1.1 s (0.3–1.9) | 0.2 s (0–0.5) | -84% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | +4% noise |
| wt-3 | `squeal impact` memory, peak | 110 MiB (94–120) | 124 MiB (117–137) | +13% noise |
| load-50 | Hook before each tool call (median) | 50 ms (42–59) | 45 ms (43–46) | -9% noise |
| load-50 | Hook before each tool call (slowest 5%) | 116 ms (70–172) | 131 ms (118–139) | +13% noise |
| load-50 | Hook after each batch of tool calls (median) | 68 ms (62–75) | 59 ms (54–66) | -12% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 251 ms (108–516) | 134 ms (106–163) | -47% noise |
| load-50 | Hook before each tool call (slowest 1%) | 145 ms (83–198) | 154 ms (141–170) | +6% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 543 ms (178–946) | 470 ms (378–518) | -13% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 569 ms (112–1037) | 475 ms (332–560) | -17% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 1 (0–2) | 1 | +0% noise |
| load-50 | Hook at session start (slowest) | 263 ms (109–360) | 161 ms (120–190) | -39% noise |
| load-50 | `squeal status` (slowest 5%) | 138 ms (114–153) | 120 ms (106–134) | -13% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1282 ms (1140–1536) | 1178 ms (1166–1197) | -8% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.4) | 0.3 % core (0.2–0.3) | +11% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.9–1.1) | 0.9 s (0.8–0.9) | -9% noise |
| load-50 | Daemon memory, peak | 397 MiB (379–427) | 393 MiB (371–408) | -1% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1031 MiB (1016–1058) | 1062 MiB (1024–1093) | +3% noise |
| load-50 | Store process memory, peak | 151 MiB (149–153) | 152 MiB (149–155) | +0% noise |
| load-50 | Store writes that held the lock over 250 ms | 4.3 (0–8) | 0.3 (0–1) | -92% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 1079 ms (565–1592) | 827 ms | -23% |
| load-50 | Logged lock holds, total | 2.4 s (0–4.5) | 0.3 s (0–0.8) | -88% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -20% noise |
| load-50 | `squeal impact` memory, peak | 128 MiB (105–148) | 125 MiB (104–152) | -2% noise |
| stress | Hook before each tool call (median) | 83 ms (81–84) | 86 ms (85–88) | +4% |
| stress | Hook before each tool call (slowest 5%) | 163 ms (160–168) | 162 ms (160–165) | -1% noise |
| stress | Hook after each batch of tool calls (median) | 113 ms (110–117) | 111 ms (110–112) | -2% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 236 ms (197–278) | 217 ms (197–248) | -8% noise |
| stress | Hook before each tool call (slowest 1%) | 231 ms (194–301) | 193 ms (179–209) | -17% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 363 ms (275–528) | 342 ms (258–389) | -6% noise |
| stress | Hook write wait for the daemon main thread (longest) | 312 ms (109–549) | 429 ms (239–731) | +38% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 1.3 (0–3) | 1.3 (0–2) | +0% noise |
| stress | Hook at session start (slowest) | 305 ms (219–406) | 233 ms (188–258) | -24% noise |
| stress | `squeal status` (slowest 5%) | 288 ms (263–311) | 248 ms (246–254) | -14% |
| stress | Edit that breaks a test until the agent is told (median) | 2365 ms (2347–2379) | 2362 ms (2359–2364) | -0% noise |
| stress | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core | 0.3 % core | -11% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 0.5 s | 0.7 s (0.5–0.9) | +54% |
| stress | Daemon memory, peak | 346 MiB (333–356) | 354 MiB (352–356) | +2% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 727 MiB (683–785) | 718 MiB (690–735) | -1% noise |
| stress | Store process memory, peak | 260 MiB (233–295) | 238 MiB (218–260) | -8% noise |
| stress | Store writes that held the lock over 250 ms | 5 (3–7) | 4.3 (3–7) | -13% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 367 ms (328–390) | 313 ms (294–338) | -15% noise |
| stress | Logged lock holds, total | 1.5 s (0.9–2.1) | 1.2 s (0.9–1.9) | -18% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.3–0.4) | 0.3 s (0.3–0.4) | +4% noise |
| stress | `squeal impact` memory, peak | 123 MiB (119–131) | 120 MiB (118–122) | -3% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 28 of 30 cells: ref@0.1.682-r1 111 ms ⚠️, ref@0.1.682-r2 110 ms ⚠️, ref@0.1.682-r3 95 ms ⚠️, ref@0.1.684-r1 105 ms ⚠️, ref@0.1.684-r2 104 ms ⚠️, ref@0.1.684-r3 94 ms ⚠️, size-l@0.1.682-r1 129 ms ⚠️, size-l@0.1.682-r2 124 ms ⚠️, size-l@0.1.682-r3 149 ms ⚠️, size-l@0.1.684-r1 108 ms ⚠️, size-l@0.1.684-r2 103 ms ⚠️, size-l@0.1.684-r3 107 ms ⚠️, wt-3@0.1.682-r2 99 ms ⚠️, wt-3@0.1.682-r3 110 ms ⚠️, wt-3@0.1.684-r1 143 ms ⚠️, wt-3@0.1.684-r2 94 ms ⚠️, wt-3@0.1.684-r3 186 ms ⚠️, load-50@0.1.682-r1 172 ms ⚠️, load-50@0.1.682-r2 106 ms ⚠️, load-50@0.1.684-r1 136 ms ⚠️, load-50@0.1.684-r2 139 ms ⚠️, load-50@0.1.684-r3 118 ms ⚠️, stress@0.1.682-r1 160 ms ⚠️, stress@0.1.682-r2 168 ms ⚠️, stress@0.1.682-r3 161 ms ⚠️, stress@0.1.684-r1 165 ms ⚠️, stress@0.1.684-r2 160 ms ⚠️, stress@0.1.684-r3 161 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 30 of 30 cells: ref@0.1.682-r1 136 ms ⚠️, ref@0.1.682-r2 131 ms ⚠️, ref@0.1.682-r3 103 ms ⚠️, ref@0.1.684-r1 253 ms ❌, ref@0.1.684-r2 141 ms ⚠️, ref@0.1.684-r3 112 ms ⚠️, size-l@0.1.682-r1 625 ms ❌, size-l@0.1.682-r2 577 ms ❌, size-l@0.1.682-r3 450 ms ❌, size-l@0.1.684-r1 163 ms ⚠️, size-l@0.1.684-r2 519 ms ❌, size-l@0.1.684-r3 190 ms ⚠️, wt-3@0.1.682-r1 135 ms ⚠️, wt-3@0.1.682-r2 111 ms ⚠️, wt-3@0.1.682-r3 215 ms ❌, wt-3@0.1.684-r1 666 ms ❌, wt-3@0.1.684-r2 131 ms ⚠️, wt-3@0.1.684-r3 174 ms ⚠️, load-50@0.1.682-r1 516 ms ❌, load-50@0.1.682-r2 108 ms ⚠️, load-50@0.1.682-r3 131 ms ⚠️, load-50@0.1.684-r1 106 ms ⚠️, load-50@0.1.684-r2 134 ms ⚠️, load-50@0.1.684-r3 163 ms ⚠️, stress@0.1.682-r1 197 ms ⚠️, stress@0.1.682-r2 233 ms ❌, stress@0.1.682-r3 278 ms ❌, stress@0.1.684-r1 205 ms ❌, stress@0.1.684-r2 197 ms ⚠️, stress@0.1.684-r3 248 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 1 of 30 cells: stress@0.1.682-r2 311 ms ⚠️
- **Commands · `squeal start` in the main worktree** (healthy ≤ 2000 ms): 1 of 30 cells: load-50@0.1.684-r2 2527 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 14 of 30 cells: ref@0.1.682-r1 1.34 x ⚠️, ref@0.1.682-r2 1.36 x ⚠️, ref@0.1.682-r3 1.33 x ⚠️, ref@0.1.684-r1 1.42 x ⚠️, ref@0.1.684-r3 1.36 x ⚠️, size-l@0.1.682-r1 1.31 x ⚠️, size-l@0.1.682-r2 1.38 x ⚠️, size-l@0.1.684-r2 1.40 x ⚠️, size-l@0.1.684-r3 1.67 x ⚠️, load-50@0.1.682-r1 1.37 x ⚠️, load-50@0.1.682-r2 1.38 x ⚠️, load-50@0.1.684-r1 1.62 x ⚠️, load-50@0.1.684-r2 1.42 x ⚠️, load-50@0.1.684-r3 1.60 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 3 of 30 cells: ref@0.1.682-r1 4535 ms ⚠️, load-50@0.1.682-r1 3124 ms ⚠️, load-50@0.1.682-r2 3470 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 10 of 30 cells: ref@0.1.682-r1 12194 ms ⚠️, load-50@0.1.682-r1 14186 ms ⚠️, load-50@0.1.682-r2 19510 ms ⚠️, load-50@0.1.684-r2 11232 ms ⚠️, stress@0.1.682-r1 15772 ms ⚠️, stress@0.1.682-r2 14837 ms ⚠️, stress@0.1.682-r3 19000 ms ⚠️, stress@0.1.684-r1 14866 ms ⚠️, stress@0.1.684-r2 14924 ms ⚠️, stress@0.1.684-r3 16810 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 7 of 30 cells: size-l@0.1.682-r3 217 s ⚠️, stress@0.1.682-r1 late ❌, stress@0.1.682-r2 late ❌, stress@0.1.682-r3 late ❌, stress@0.1.684-r1 late ❌, stress@0.1.684-r2 late ❌, stress@0.1.684-r3 late ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 30 of 30 cells: ref@0.1.682-r1 381 MiB ⚠️, ref@0.1.682-r2 363 MiB ⚠️, ref@0.1.682-r3 408 MiB ⚠️, ref@0.1.684-r1 397 MiB ⚠️, ref@0.1.684-r2 475 MiB ⚠️, ref@0.1.684-r3 394 MiB ⚠️, size-l@0.1.682-r1 645 MiB ❌, size-l@0.1.682-r2 660 MiB ❌, size-l@0.1.682-r3 620 MiB ❌, size-l@0.1.684-r1 630 MiB ❌, size-l@0.1.684-r2 621 MiB ❌, size-l@0.1.684-r3 555 MiB ⚠️, wt-3@0.1.682-r1 407 MiB ⚠️, wt-3@0.1.682-r2 399 MiB ⚠️, wt-3@0.1.682-r3 480 MiB ⚠️, wt-3@0.1.684-r1 384 MiB ⚠️, wt-3@0.1.684-r2 410 MiB ⚠️, wt-3@0.1.684-r3 386 MiB ⚠️, load-50@0.1.682-r1 385 MiB ⚠️, load-50@0.1.682-r2 427 MiB ⚠️, load-50@0.1.682-r3 379 MiB ⚠️, load-50@0.1.684-r1 400 MiB ⚠️, load-50@0.1.684-r2 371 MiB ⚠️, load-50@0.1.684-r3 408 MiB ⚠️, stress@0.1.682-r1 333 MiB ⚠️, stress@0.1.682-r2 356 MiB ⚠️, stress@0.1.682-r3 349 MiB ⚠️, stress@0.1.684-r1 354 MiB ⚠️, stress@0.1.684-r2 352 MiB ⚠️, stress@0.1.684-r3 356 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 30 cells: size-l@0.1.682-r1 1456 MiB ⚠️, size-l@0.1.682-r2 1408 MiB ⚠️, size-l@0.1.682-r3 1584 MiB ⚠️, size-l@0.1.684-r1 1482 MiB ⚠️, size-l@0.1.684-r2 1513 MiB ⚠️, size-l@0.1.684-r3 1439 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 22 of 30 cells: ref@0.1.682-r1 6 ❌, ref@0.1.682-r3 1 ⚠️, ref@0.1.684-r2 7 ❌, size-l@0.1.682-r1 5 ❌, size-l@0.1.682-r2 2 ⚠️, size-l@0.1.682-r3 11 ❌, size-l@0.1.684-r1 9 ❌, size-l@0.1.684-r2 5 ❌, size-l@0.1.684-r3 10 ❌, wt-3@0.1.682-r1 3 ⚠️, wt-3@0.1.682-r2 6 ❌, wt-3@0.1.682-r3 1 ⚠️, wt-3@0.1.684-r2 2 ⚠️, load-50@0.1.682-r1 8 ❌, load-50@0.1.682-r2 5 ❌, load-50@0.1.684-r1 1 ⚠️, stress@0.1.682-r1 3 ⚠️, stress@0.1.682-r2 5 ❌, stress@0.1.682-r3 7 ❌, stress@0.1.684-r1 3 ⚠️, stress@0.1.684-r2 3 ⚠️, stress@0.1.684-r3 7 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.682-r1: SHA-256 2464→2245 MiB/s, steal 0.7%
- ref@0.1.682-r2: SHA-256 2248→2335 MiB/s, steal 0.3%
- ref@0.1.682-r3: SHA-256 2380→2250 MiB/s, steal 0.6%
- ref@0.1.684-r1: SHA-256 2268→2383 MiB/s, steal 0.8%
- ref@0.1.684-r2: SHA-256 2304→2281 MiB/s, steal 3.3%
- ref@0.1.684-r3: SHA-256 2228→2222 MiB/s, steal 0.5%
- size-l@0.1.682-r1: SHA-256 2475→2559 MiB/s, steal 0.1%
- size-l@0.1.682-r2: SHA-256 2555→2573 MiB/s, steal 0.0%
- size-l@0.1.682-r3: SHA-256 2413→2339 MiB/s, steal 5.5%
- size-l@0.1.684-r1: SHA-256 2261→2531 MiB/s, steal 0.6%
- size-l@0.1.684-r2: SHA-256 2568→2574 MiB/s, steal 0.0%
- size-l@0.1.684-r3: SHA-256 2568→2400 MiB/s, steal 0.6%
- wt-3@0.1.682-r1: SHA-256 2428→2519 MiB/s, steal 0.1%
- wt-3@0.1.682-r2: SHA-256 2305→2557 MiB/s, steal 0.1%
- wt-3@0.1.682-r3: SHA-256 2568→2556 MiB/s, steal 0.0%
- wt-3@0.1.684-r1: SHA-256 2521→2568 MiB/s, steal 0.0%
- wt-3@0.1.684-r2: SHA-256 2547→2336 MiB/s, steal 0.1%
- wt-3@0.1.684-r3: SHA-256 2555→2553 MiB/s, steal 2.3%
- load-50@0.1.682-r1: SHA-256 2528→2438 MiB/s, steal 0.3%
- load-50@0.1.682-r2: SHA-256 2506→2494 MiB/s, steal 0.1%
- load-50@0.1.682-r3: SHA-256 2539→2431 MiB/s, steal 0.0%
- load-50@0.1.684-r1: SHA-256 2527→2553 MiB/s, steal 0.0%
- load-50@0.1.684-r2: SHA-256 2487→2394 MiB/s, steal 0.0%
- load-50@0.1.684-r3: SHA-256 2416→2524 MiB/s, steal 0.2%
- stress@0.1.682-r1: SHA-256 2450→2515 MiB/s, steal 0.0%
- stress@0.1.682-r2: SHA-256 2512→2508 MiB/s, steal 0.0%
- stress@0.1.682-r3: SHA-256 2528→2574 MiB/s, steal 0.0%
- stress@0.1.684-r1: SHA-256 2538→2467 MiB/s, steal 0.0%
- stress@0.1.684-r2: SHA-256 2502→2500 MiB/s, steal 0.0%
- stress@0.1.684-r3: SHA-256 2579→2504 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.682-r1 | ref@0.1.682-r2 | ref@0.1.682-r3 | ref@0.1.684-r1 | ref@0.1.684-r2 | ref@0.1.684-r3 | size-l@0.1.682-r1 | size-l@0.1.682-r2 | size-l@0.1.682-r3 | size-l@0.1.684-r1 | size-l@0.1.684-r2 | size-l@0.1.684-r3 | wt-3@0.1.682-r1 | wt-3@0.1.682-r2 | wt-3@0.1.682-r3 | wt-3@0.1.684-r1 | wt-3@0.1.684-r2 | wt-3@0.1.684-r3 | load-50@0.1.682-r1 | load-50@0.1.682-r2 | load-50@0.1.682-r3 | load-50@0.1.684-r1 | load-50@0.1.684-r2 | load-50@0.1.684-r3 | stress@0.1.682-r1 | stress@0.1.682-r2 | stress@0.1.682-r3 | stress@0.1.684-r1 | stress@0.1.684-r2 | stress@0.1.684-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 51 ms | 42 ms | 53 ms | 51 ms | 55 ms | 51 ms | 37 ms | 35 ms | 46 ms | 37 ms | 34 ms | 36 ms | 45 ms | 42 ms | 36 ms | 38 ms | 46 ms | 67 ms | 59 ms | 47 ms | 42 ms | 46 ms | 43 ms | 45 ms | 83 ms | 81 ms | 84 ms | 85 ms | 88 ms | 86 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 111 ms ⚠️ | 110 ms ⚠️ | 95 ms ⚠️ | 105 ms ⚠️ | 104 ms ⚠️ | 94 ms ⚠️ | 129 ms ⚠️ | 124 ms ⚠️ | 149 ms ⚠️ | 108 ms ⚠️ | 103 ms ⚠️ | 107 ms ⚠️ | 77 ms ✅ | 99 ms ⚠️ | 110 ms ⚠️ | 143 ms ⚠️ | 94 ms ⚠️ | 186 ms ⚠️ | 172 ms ⚠️ | 106 ms ⚠️ | 70 ms ✅ | 136 ms ⚠️ | 139 ms ⚠️ | 118 ms ⚠️ | 160 ms ⚠️ | 168 ms ⚠️ | 161 ms ⚠️ | 165 ms ⚠️ | 160 ms ⚠️ | 161 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 73 ms | 63 ms | 68 ms | 61 ms | 74 ms | 67 ms | 55 ms | 60 ms | 115 ms | 61 ms | 60 ms | 63 ms | 63 ms | 55 ms | 54 ms | 46 ms | 65 ms | 95 ms | 75 ms | 65 ms | 62 ms | 54 ms | 57 ms | 66 ms | 111 ms | 110 ms | 117 ms | 112 ms | 110 ms | 110 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 136 ms ⚠️ | 131 ms ⚠️ | 103 ms ⚠️ | 253 ms ❌ | 141 ms ⚠️ | 112 ms ⚠️ | 625 ms ❌ | 577 ms ❌ | 450 ms ❌ | 163 ms ⚠️ | 519 ms ❌ | 190 ms ⚠️ | 135 ms ⚠️ | 111 ms ⚠️ | 215 ms ❌ | 666 ms ❌ | 131 ms ⚠️ | 174 ms ⚠️ | 516 ms ❌ | 108 ms ⚠️ | 131 ms ⚠️ | 106 ms ⚠️ | 134 ms ⚠️ | 163 ms ⚠️ | 197 ms ⚠️ | 233 ms ❌ | 278 ms ❌ | 205 ms ❌ | 197 ms ⚠️ | 248 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 114 ms | 169 ms | 108 ms | 116 ms | 105 ms | 104 ms | 149 ms | 130 ms | 182 ms | 124 ms | 119 ms | 177 ms | 90 ms | 172 ms | 139 ms | 156 ms | 135 ms | 197 ms | 198 ms | 153 ms | 83 ms | 141 ms | 170 ms | 149 ms | 301 ms | 194 ms | 199 ms | 179 ms | 209 ms | 191 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 115 ms | 184 ms | 111 ms | 119 ms | 106 ms | 106 ms | 154 ms | 131 ms | 190 ms | 129 ms | 123 ms | 194 ms | 97 ms | 206 ms | 143 ms | 161 ms | 158 ms | 201 ms | 205 ms | 165 ms | 87 ms | 143 ms | 177 ms | 157 ms | 334 ms | 212 ms | 209 ms | 219 ms | 444 ms | 198 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 440 ms | 154 ms | 119 ms | 438 ms | 825 ms | 179 ms | 983 ms | 977 ms | 682 ms | 195 ms | 877 ms | 217 ms | 403 ms | 342 ms | 582 ms | 1048 ms | 258 ms | 346 ms | 946 ms | 505 ms | 178 ms | 515 ms | 378 ms | 518 ms | 285 ms | 275 ms | 528 ms | 258 ms | 380 ms | 389 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 543 ms | 158 ms | 124 ms | 489 ms | 1064 ms | 203 ms | 1102 ms | 1107 ms | 742 ms | 202 ms | 996 ms | 224 ms | 440 ms | 537 ms | 646 ms | 1063 ms | 604 ms | 688 ms | 1053 ms | 644 ms | 190 ms | 658 ms | 455 ms | 639 ms | 471 ms | 448 ms | 704 ms | 481 ms | 412 ms | 872 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 476 ms | 28 ms | 1 ms | 406 ms | 1200 ms | 88 ms | 1238 ms | 1398 ms | 553 ms | 21 ms | 854 ms | 3 ms | 369 ms | 430 ms | 567 ms | 1476 ms | 509 ms | 578 ms | 1037 ms | 558 ms | 112 ms | 560 ms | 332 ms | 532 ms | 277 ms | 109 ms | 549 ms | 318 ms | 239 ms | 731 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 476 ms | 28 ms | 1 ms | 406 ms | 1200 ms | 88 ms | 1238 ms | 1398 ms | 553 ms | 21 ms | 854 ms | 3 ms | 369 ms | 430 ms | 567 ms | 1476 ms | 509 ms | 578 ms | 1037 ms | 558 ms | 112 ms | 560 ms | 332 ms | 532 ms | 277 ms | 109 ms | 549 ms | 318 ms | 239 ms | 731 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 1 | 0 | 0 | 1 | 1 | 0 | 3 | 3 | 2 | 0 | 3 | 0 | 2 | 1 | 4 | 7 | 1 | 1 | 2 | 1 | 0 | 1 | 1 | 1 | 1 | 0 | 3 | 2 | 0 | 2 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 284 ms ✅ | 166 ms ✅ | 125 ms ✅ | 479 ms ✅ | 232 ms ✅ | 138 ms ✅ | 242 ms ✅ | 198 ms ✅ | 275 ms ✅ | 223 ms ✅ | 307 ms ✅ | 258 ms ✅ | 208 ms ✅ | 272 ms ✅ | 206 ms ✅ | 251 ms ✅ | 146 ms ✅ | 296 ms ✅ | 360 ms ✅ | 109 ms ✅ | 321 ms ✅ | 190 ms ✅ | 173 ms ✅ | 120 ms ✅ | 219 ms ✅ | 292 ms ✅ | 406 ms ✅ | 253 ms ✅ | 258 ms ✅ | 188 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 136 ms ✅ | 98 ms ✅ | 116 ms ✅ | 90 ms ✅ | 162 ms ✅ | 121 ms ✅ | 269 ms ✅ | 151 ms ✅ | 194 ms ✅ | 179 ms ✅ | 153 ms ✅ | 218 ms ✅ | 106 ms ✅ | 95 ms ✅ | 83 ms ✅ | 119 ms ✅ | 184 ms ✅ | 103 ms ✅ | 165 ms ✅ | 166 ms ✅ | 118 ms ✅ | 83 ms ✅ | 89 ms ✅ | 93 ms ✅ | 165 ms ✅ | 167 ms ✅ | 246 ms ✅ | 265 ms ✅ | 171 ms ✅ | 177 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 153 ms ✅ | 132 ms ✅ | 165 ms ✅ | 124 ms ✅ | 149 ms ✅ | 144 ms ✅ | 132 ms ✅ | 126 ms ✅ | 245 ms ✅ | 139 ms ✅ | 136 ms ✅ | 163 ms ✅ | 154 ms ✅ | 154 ms ✅ | 103 ms ✅ | 136 ms ✅ | 157 ms ✅ | 240 ms ✅ | 153 ms ✅ | 146 ms ✅ | 114 ms ✅ | 106 ms ✅ | 120 ms ✅ | 134 ms ✅ | 289 ms ✅ | 311 ms ⚠️ | 263 ms ✅ | 246 ms ✅ | 246 ms ✅ | 254 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 134 ms ✅ | 143 ms ✅ | 142 ms ✅ | 110 ms ✅ | 150 ms ✅ | 136 ms ✅ | 136 ms ✅ | 119 ms ✅ | 222 ms ✅ | 133 ms ✅ | 122 ms ✅ | 186 ms ✅ | 155 ms ✅ | 133 ms ✅ | 96 ms ✅ | 141 ms ✅ | 143 ms ✅ | 240 ms ✅ | 150 ms ✅ | 141 ms ✅ | 113 ms ✅ | 110 ms ✅ | 125 ms ✅ | 134 ms ✅ | 272 ms ✅ | 240 ms ✅ | 283 ms ✅ | 273 ms ✅ | 268 ms ✅ | 251 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 1616 ms ✅ | 622 ms ✅ | 830 ms ✅ | 1180 ms ✅ | 910 ms ✅ | 1010 ms ✅ | 1993 ms ✅ | 1106 ms ✅ | 871 ms ✅ | 581 ms ✅ | 864 ms ✅ | 1189 ms ✅ | 531 ms ✅ | 594 ms ✅ | 665 ms ✅ | 815 ms ✅ | 496 ms ✅ | 720 ms ✅ | 628 ms ✅ | 770 ms ✅ | 561 ms ✅ | 1852 ms ✅ | 2527 ms ⚠️ | 691 ms ✅ | 1625 ms ✅ | 1879 ms ✅ | 820 ms ✅ | 926 ms ✅ | 1107 ms ✅ | 776 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 204 ms ✅ | 202 ms ✅ | 295 ms ✅ | 195 ms ✅ | 195 ms ✅ | 315 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1525 ms ✅ | 586 ms ✅ | 598 ms ✅ | 541 ms ✅ | 782 ms ✅ | 500 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.34 x ⚠️ | 1.36 x ⚠️ | 1.33 x ⚠️ | 1.42 x ⚠️ | 1.24 x ✅ | 1.36 x ⚠️ | 1.31 x ⚠️ | 1.38 x ⚠️ | 1.27 x ✅ | 1.23 x ✅ | 1.40 x ⚠️ | 1.67 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | 1.37 x ⚠️ | 1.38 x ⚠️ | 1.29 x ✅ | 1.62 x ⚠️ | 1.42 x ⚠️ | 1.60 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 43 s | 47 s | 41 s | 49 s | 44 s | 46 s | 154 s | 161 s | 159 s | 165 s | 155 s | 190 s | 41 s | 37 s | 41 s | 40 s | 37 s | 40 s | 51 s | 53 s | 48 s | 63 s | 51 s | 62 s | 177 s | 153 s | 159 s | 179 s | 162 s | 138 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1167 ms ✅ | 1150 ms ✅ | 1171 ms ✅ | 1293 ms ✅ | 1194 ms ✅ | 1175 ms ✅ | 1669 ms ✅ | 1613 ms ✅ | 1519 ms ✅ | 1221 ms ✅ | 1562 ms ✅ | 1203 ms ✅ | 1151 ms ✅ | 1136 ms ✅ | 1185 ms ✅ | 1582 ms ✅ | 1158 ms ✅ | 1226 ms ✅ | 1536 ms ✅ | 1140 ms ✅ | 1169 ms ✅ | 1166 ms ✅ | 1173 ms ✅ | 1197 ms ✅ | 2347 ms ✅ | 2379 ms ✅ | 2367 ms ✅ | 2364 ms ✅ | 2362 ms ✅ | 2359 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 4535 ms ⚠️ | 1453 ms ✅ | 2010 ms ✅ | 1475 ms ✅ | 2071 ms ✅ | 1989 ms ✅ | 2532 ms ✅ | 2009 ms ✅ | 2165 ms ✅ | 2045 ms ✅ | 2015 ms ✅ | 2164 ms ✅ | 1458 ms ✅ | 1438 ms ✅ | 957 ms ✅ | 1413 ms ✅ | 1452 ms ✅ | 1590 ms ✅ | 3124 ms ⚠️ | 3470 ms ⚠️ | 1989 ms ✅ | 1981 ms ✅ | 1983 ms ✅ | 2011 ms ✅ | 1707 ms ✅ | 1681 ms ✅ | 1686 ms ✅ | 1703 ms ✅ | 1709 ms ✅ | 1684 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 12194 ms ⚠️ | 7121 ms ✅ | 7108 ms ✅ | 9194 ms ✅ | 8632 ms ✅ | 9116 ms ✅ | 9539 ms ✅ | 9077 ms ✅ | 9137 ms ✅ | 8195 ms ✅ | 9085 ms ✅ | 6623 ms ✅ | 6583 ms ✅ | 6489 ms ✅ | 5444 ms ✅ | 9435 ms ✅ | 6526 ms ✅ | 9709 ms ✅ | 14186 ms ⚠️ | 19510 ms ⚠️ | 7058 ms ✅ | 9086 ms ✅ | 11232 ms ⚠️ | 9159 ms ✅ | 15772 ms ⚠️ | 14837 ms ⚠️ | 19000 ms ⚠️ | 14866 ms ⚠️ | 14924 ms ⚠️ | 16810 ms ⚠️ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 50 s ✅ | 40 s ✅ | 47 s ✅ | 46 s ✅ | 63 s ✅ | 44 s ✅ | 157 s ✅ | 148 s ✅ | 217 s ⚠️ | 164 s ✅ | 151 s ✅ | 155 s ✅ | 116 s ✅ | 115 s ✅ | 102 s ✅ | 108 s ✅ | 118 s ✅ | 106 s ✅ | 65 s ✅ | 58 s ✅ | 61 s ✅ | 63 s ✅ | 51 s ✅ | 53 s ✅ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.9 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 381 MiB ⚠️ | 363 MiB ⚠️ | 408 MiB ⚠️ | 397 MiB ⚠️ | 475 MiB ⚠️ | 394 MiB ⚠️ | 645 MiB ❌ | 660 MiB ❌ | 620 MiB ❌ | 630 MiB ❌ | 621 MiB ❌ | 555 MiB ⚠️ | 407 MiB ⚠️ | 399 MiB ⚠️ | 480 MiB ⚠️ | 384 MiB ⚠️ | 410 MiB ⚠️ | 386 MiB ⚠️ | 385 MiB ⚠️ | 427 MiB ⚠️ | 379 MiB ⚠️ | 400 MiB ⚠️ | 371 MiB ⚠️ | 408 MiB ⚠️ | 333 MiB ⚠️ | 356 MiB ⚠️ | 349 MiB ⚠️ | 354 MiB ⚠️ | 352 MiB ⚠️ | 356 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1045 MiB ✅ | 1010 MiB ✅ | 1043 MiB ✅ | 1020 MiB ✅ | 1078 MiB ✅ | 1060 MiB ✅ | 1456 MiB ⚠️ | 1408 MiB ⚠️ | 1584 MiB ⚠️ | 1482 MiB ⚠️ | 1513 MiB ⚠️ | 1439 MiB ⚠️ | 707 MiB ✅ | 715 MiB ✅ | 769 MiB ✅ | 720 MiB ✅ | 712 MiB ✅ | 713 MiB ✅ | 1020 MiB ✅ | 1016 MiB ✅ | 1058 MiB ✅ | 1093 MiB ✅ | 1024 MiB ✅ | 1068 MiB ✅ | 785 MiB ✅ | 683 MiB ✅ | 714 MiB ✅ | 690 MiB ✅ | 728 MiB ✅ | 735 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.0 s | 1.0 s | 1.1 s | 1.0 s | 1.3 s | 1.1 s | 1.8 s | 1.7 s | 3.0 s | 2.0 s | 1.8 s | 2.0 s | 0.3 s | 0.2 s | 0.2 s | 0.3 s | 0.4 s | 0.5 s | 1.1 s | 0.9 s | 0.9 s | 0.8 s | 0.8 s | 0.9 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.9 s | 0.7 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.0 s | 0.9 s | 0.9 s | 0.9 s | 1.3 s | 1.0 s | 1.8 s | 1.7 s | 3.9 s | 2.2 s | 1.8 s | 2.2 s | 1.9 s | 1.9 s | 1.5 s | 1.6 s | 1.9 s | 2.8 s | 1.0 s | 0.8 s | 0.8 s | 0.8 s | 0.7 s | 0.8 s | 2.3 s | 2.3 s | 2.5 s | 2.4 s | 2.2 s | 2.3 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 151 MiB | 152 MiB | 152 MiB | 151 MiB | 161 MiB | 164 MiB | 258 MiB | 263 MiB | 284 MiB | 251 MiB | 307 MiB | 273 MiB | 210 MiB | 204 MiB | 223 MiB | 223 MiB | 207 MiB | 217 MiB | 153 MiB | 149 MiB | 152 MiB | 155 MiB | 149 MiB | 151 MiB | 233 MiB | 251 MiB | 295 MiB | 260 MiB | 235 MiB | 218 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 6 ❌ | 0 ✅ | 1 ⚠️ | 0 ✅ | 7 ❌ | 0 ✅ | 5 ❌ | 2 ⚠️ | 11 ❌ | 9 ❌ | 5 ❌ | 10 ❌ | 3 ⚠️ | 6 ❌ | 1 ⚠️ | 0 ✅ | 2 ⚠️ | 0 ✅ | 8 ❌ | 5 ❌ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 3 ⚠️ | 5 ❌ | 7 ❌ | 3 ⚠️ | 3 ⚠️ | 7 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 19 MiB | 19 MiB | 18 MiB | 19 MiB | 18 MiB | 63 MiB | 56 MiB | 56 MiB | 56 MiB | 56 MiB | 56 MiB | 45 MiB | 39 MiB | 36 MiB | 42 MiB | 39 MiB | 37 MiB | 18 MiB | 19 MiB | 18 MiB | 17 MiB | 18 MiB | 18 MiB | 49 MiB | 48 MiB | 49 MiB | 50 MiB | 51 MiB | 47 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 11235 | 11200 | 11151 | 11137 | 11235 | 10619 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 2 ms | 0 ms | 3 ms | 0 ms | 1 ms | 1 ms | 0 ms | 2 ms | 0 ms | 1 ms | 159 ms | 188 ms | 205 ms | 293 ms | 240 ms | 300 ms | 1 ms | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 225 ms | 264 ms | 476 ms | 240 ms | 188 ms | 364 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 30 s | 11 s | 14 s | 14 s | 25 s | 13 s | 30 s | 28 s | 28 s | 20 s | 30 s | 26 s | 26 s | 21 s | 18 s | 36 s | 26 s | 30 s | 31 s | 27 s | 13 s | 18 s | 16 s | 15 s | 35 s | 38 s | 68 s | 34 s | 36 s | 54 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.3 s | 0.5 s | 0.4 s | 0.6 s | 0.5 s | 0.4 s | 0.6 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.4 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 127 MiB | 145 MiB | 134 MiB | 144 MiB | 149 MiB | 126 MiB | 227 MiB | 210 MiB | 228 MiB | 227 MiB | 213 MiB | 230 MiB | 115 MiB | 94 MiB | 120 MiB | 117 MiB | 137 MiB | 117 MiB | 148 MiB | 105 MiB | 129 MiB | 120 MiB | 152 MiB | 104 MiB | 120 MiB | 131 MiB | 119 MiB | 122 MiB | 118 MiB | 120 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 1122 ms | n/a | 343 ms | n/a | 944 ms | n/a | 1354 ms | 1280 ms | 1858 ms | 1310 ms | 1405 ms | 1302 ms | 457 ms | 441 ms | 302 ms | n/a | 276 ms | n/a | 565 ms | 1592 ms | n/a | 827 ms | n/a | n/a | 328 ms | 390 ms | 384 ms | 308 ms | 338 ms | 294 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 3.6 s | 0 s | 0.3 s | 0 s | 3.1 s | 0 s | 2.5 s | 1.6 s | 5.3 s | 3.9 s | 2.9 s | 4.0 s | 1.1 s | 1.9 s | 0.3 s | 0 s | 0.5 s | 0 s | 2.6 s | 4.5 s | 0 s | 0.8 s | 0 s | 0 s | 0.9 s | 1.5 s | 2.1 s | 0.9 s | 0.9 s | 1.9 s |
