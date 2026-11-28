# Squeal performance scorecard

Squeal 0.1.668 vs 0.1.669 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2327 MiB/s · 2026-11-28T16:54:35.426Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 78 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 65 | 95 | 89 | 81 | 60 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.668-r1 | 500 | 1 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| ref@0.1.668-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.668-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.669-r1 | 500 | 1 | 0% | 0 | ✅ | 80 | 63 | 88 | 90 | 83 | 75 |
| ref@0.1.669-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.669-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| wt-3@0.1.668-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.668-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 63 | 100 | 90 | 83 | 75 |
| wt-3@0.1.668-r3 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-3@0.1.669-r1 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.669-r2 | 500 | 3 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| wt-3@0.1.669-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 63 | 100 | 90 | 83 | 75 |
| wt-6@0.1.668-r1 | 500 | 6 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-6@0.1.668-r2 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.668-r3 | 500 | 6 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-6@0.1.669-r1 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.669-r2 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.669-r3 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| stress@0.1.668-r1 | 500 | 6 | 100% | 0 | ✅ | 68 | 63 | 75 | 70 | 83 | 50 |
| stress@0.1.668-r2 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.668-r3 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.669-r1 | 500 | 6 | 100% | 0 | ✅ | 71 | 50 | 100 | 70 | 83 | 50 |
| stress@0.1.669-r2 | 500 | 6 | 100% | 0 | ✅ | 71 | 50 | 100 | 70 | 83 | 50 |
| stress@0.1.669-r3 | 500 | 6 | 100% | 0 | ✅ | 73 | 63 | 100 | 70 | 83 | 50 |
| store-7g-wt3@0.1.668-r1 | 500 | 3 | 0% | 326 | ✅ | 74 | 63 | 100 | 90 | 67 | 50 |
| store-7g-wt3@0.1.668-r2 | 500 | 3 | 0% | 326 | ✅ | 74 | 63 | 100 | 90 | 67 | 50 |
| store-7g-wt3@0.1.668-r3 | 500 | 3 | 0% | 326 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| store-7g-wt3@0.1.669-r1 | 500 | 3 | 0% | 326 | ✅ | 74 | 63 | 100 | 90 | 67 | 50 |
| store-7g-wt3@0.1.669-r2 | 500 | 3 | 0% | 326 | ✅ | 71 | 50 | 88 | 100 | 67 | 50 |
| store-7g-wt3@0.1.669-r3 | 500 | 3 | 0% | 326 | ✅ | 76 | 63 | 100 | 100 | 67 | 50 |

## 0.1.668 compared with 0.1.669 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.668 | 3 | ✅ | 84 (80–89) |  |  |  |  |  |  |
| ref | 0.1.669 | 3 | ✅ | 86 (80–89) | +2 noise | -4 | -4 | +0 | +0 | +17 |
| wt-3 | 0.1.668 | 3 | ✅ | 80 (77–82) |  |  |  |  |  |  |
| wt-3 | 0.1.669 | 3 | ✅ | 84 (79–89) | +3 noise | -4 | +0 | +3 | +0 | +17 |
| wt-6 | 0.1.668 | 3 | ✅ | 78 (77–80) |  |  |  |  |  |  |
| wt-6 | 0.1.669 | 3 | ✅ | 80 (80–80) | +2 noise | +8 | +0 | +0 | +0 | +0 |
| stress | 0.1.668 | 3 | ✅ | 66 (66–68) |  |  |  |  |  |  |
| stress | 0.1.669 | 3 | ✅ | 72 (71–73) | +5 | +0 | +25 | +0 | +0 | +0 |
| store-7g-wt3 | 0.1.668 | 3 | ✅ | 76 (74–82) |  |  |  |  |  |  |
| store-7g-wt3 | 0.1.669 | 3 | ✅ | 74 (71–76) | -3 noise | -8 | -4 | +3 | -6 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.668 | 0.1.669 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 58 ms (56–61) | 69 ms (52–91) | +18% noise |
| ref | Hook before each tool call (slowest 5%) | 134 ms (98–194) | 134 ms (103–172) | -0% noise |
| ref | Hook after each batch of tool calls (median) | 80 ms (74–85) | 84 ms (66–102) | +5% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 159 ms (147–172) | 204 ms (129–294) | +28% noise |
| ref | Hook before each tool call (slowest 1%) | 144 ms (100–210) | 147 ms (120–178) | +2% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 403 ms (160–868) | 316 ms (177–529) | -21% noise |
| ref | Hook write wait for the daemon main thread (longest) | 380 ms (4–1096) | 233 ms (111–471) | -39% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 0.3 (0–1) | +0% noise |
| ref | Hook at session start (slowest) | 335 ms (260–448) | 220 ms (161–292) | -34% noise |
| ref | `squeal status` (slowest 5%) | 194 ms (170–213) | 174 ms (124–220) | -10% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1202 ms (1179–1218) | 1259 ms (1184–1324) | +5% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.5) | 0.5 % core (0.2–0.7) | -6% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.3 s (1.2–1.4) | 1.3 s (1.0–1.5) | -1% noise |
| ref | Daemon memory, peak | 396 MiB (377–419) | 382 MiB (374–387) | -4% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1062 MiB (1048–1077) | 1045 MiB (1040–1052) | -2% noise |
| ref | Store process memory, peak | 154 MiB (148–162) | 153 MiB (145–165) | -0% noise |
| ref | Store writes that held the lock over 250 ms | 3.3 (0–9) | 0.3 (0–1) | -90% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 1003 ms (254–1751) | 355 ms | -65% |
| ref | Logged lock holds, total | 2.1 s (0–6.0) | 0.1 s (0–0.4) | -94% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.4) | 0.3 s (0.2–0.4) | -7% noise |
| ref | `squeal impact` memory, peak | 133 MiB (117–145) | 130 MiB (124–133) | -2% noise |
| wt-3 | Hook before each tool call (median) | 51 ms (48–54) | 45 ms (37–60) | -10% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 137 ms (118–155) | 153 ms (122–190) | +11% noise |
| wt-3 | Hook after each batch of tool calls (median) | 69 ms (66–74) | 62 ms (51–85) | -10% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 294 ms (195–447) | 388 ms (217–645) | +32% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 331 ms (212–529) | 214 ms (166–283) | -35% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 750 ms (669–824) | 856 ms (449–1063) | +14% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 1069 ms (742–1256) | 1164 ms (650–1569) | +9% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 3 (2–4) | 4 (1–7) | +33% noise |
| wt-3 | Hook at session start (slowest) | 195 ms (154–274) | 186 ms (157–240) | -5% noise |
| wt-3 | `squeal status` (slowest 5%) | 182 ms (174–193) | 157 ms (119–226) | -14% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1184 ms (1152–1229) | 1340 ms (1218–1533) | +13% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.5) | 0.3 % core (0.3–0.4) | -11% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s | 0.6 s (0.3–0.9) | +49% noise |
| wt-3 | Daemon memory, peak | 374 MiB (352–397) | 363 MiB (354–376) | -3% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 723 MiB (695–756) | 702 MiB (677–750) | -3% noise |
| wt-3 | Store process memory, peak | 206 MiB (201–215) | 212 MiB (206–220) | +3% noise |
| wt-3 | Store writes that held the lock over 250 ms | 5.7 (2–8) | 3 (0–7) | -47% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 561 ms (283–948) | 403 ms (355–450) | -28% noise |
| wt-3 | Logged lock holds, total | 2.0 s (0.6–3.2) | 1.0 s (0–2.5) | -48% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s (0.2–0.3) | +21% noise |
| wt-3 | `squeal impact` memory, peak | 111 MiB (105–115) | 116 MiB (96–142) | +5% noise |
| wt-6 | Hook before each tool call (median) | 48 ms (38–61) | 46 ms (45–48) | -5% noise |
| wt-6 | Hook before each tool call (slowest 5%) | 143 ms (111–161) | 131 ms (124–138) | -8% noise |
| wt-6 | Hook after each batch of tool calls (median) | 68 ms (57–84) | 66 ms (64–68) | -4% noise |
| wt-6 | Hook after each batch of tool calls (slowest 5%) | 189 ms (143–217) | 176 ms (169–186) | -7% noise |
| wt-6 | Hook before each tool call (slowest 1%) | 192 ms (140–250) | 204 ms (168–225) | +6% noise |
| wt-6 | Hook after each batch of tool calls (slowest 1%) | 628 ms (293–802) | 527 ms (382–777) | -16% noise |
| wt-6 | Hook write wait for the daemon main thread (longest) | 869 ms (233–1214) | 864 ms (475–1323) | -1% noise |
| wt-6 | Hook writes that waited over 250 ms for the daemon main thread | 3.7 (0–6) | 2 (1–3) | -45% noise |
| wt-6 | Hook at session start (slowest) | 194 ms (136–298) | 229 ms (176–263) | +18% noise |
| wt-6 | `squeal status` (slowest 5%) | 184 ms (136–227) | 168 ms (143–204) | -9% noise |
| wt-6 | Edit that breaks a test until the agent is told (median) | 1178 ms (1149–1233) | 1166 ms (1151–1178) | -1% noise |
| wt-6 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-6 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.5) | 0.4 % core (0.4–0.5) | -3% noise |
| wt-6 | CPU per edit: daemons with their test runs, plus the store process | 0.2 s (0.1–0.2) | 0.3 s (0.2–0.3) | +40% noise |
| wt-6 | Daemon memory, peak | 418 MiB (383–470) | 387 MiB (375–394) | -7% noise |
| wt-6 | Daemon with its test runs, memory per worktree, peak | 649 MiB (630–666) | 645 MiB (632–664) | -1% noise |
| wt-6 | Store process memory, peak | 285 MiB (275–301) | 279 MiB (253–307) | -2% noise |
| wt-6 | Store writes that held the lock over 250 ms | 9 (6–14) | 7.7 (7–8) | -15% noise |
| wt-6 | Longest logged lock hold (only holds over 250 ms are logged) | 414 ms (330–554) | 338 ms (296–387) | -18% noise |
| wt-6 | Logged lock holds, total | 2.7 s (1.7–4.2) | 2.2 s (2.0–2.4) | -19% noise |
| wt-6 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -7% noise |
| wt-6 | `squeal impact` memory, peak | 119 MiB (115–126) | 119 MiB (104–140) | +0% noise |
| stress | Hook before each tool call (median) | 106 ms (105–107) | 94 ms (92–96) | -12% |
| stress | Hook before each tool call (slowest 5%) | 220 ms (199–241) | 195 ms (169–215) | -11% noise |
| stress | Hook after each batch of tool calls (median) | 143 ms (138–146) | 125 ms (119–130) | -12% |
| stress | Hook after each batch of tool calls (slowest 5%) | 325 ms (262–419) | 238 ms (224–248) | -27% |
| stress | Hook before each tool call (slowest 1%) | 392 ms (247–633) | 262 ms (227–285) | -33% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 453 ms (359–636) | 324 ms (316–338) | -28% |
| stress | Hook write wait for the daemon main thread (longest) | 431 ms (216–804) | 246 ms (105–393) | -43% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 1.7 (0–4) | 0.3 (0–1) | -80% noise |
| stress | Hook at session start (slowest) | 329 ms (196–424) | 294 ms (214–341) | -11% noise |
| stress | `squeal status` (slowest 5%) | 389 ms (350–421) | 279 ms (271–286) | -28% |
| stress | Edit that breaks a test until the agent is told (median) | 2682 ms (2546–2927) | 2403 ms (2372–2427) | -10% |
| stress | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.4) | 0.3 % core (0.3–0.4) | -2% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.6–1.2) | 0.5 s | -46% |
| stress | Daemon memory, peak | 351 MiB (339–361) | 353 MiB (347–357) | +0% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 708 MiB (679–729) | 740 MiB (723–770) | +4% noise |
| stress | Store process memory, peak | 270 MiB (267–272) | 264 MiB (221–308) | -2% noise |
| stress | Store writes that held the lock over 250 ms | 12 (5–26) | 4.7 (4–5) | -62% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 618 ms (391–1045) | 365 ms (326–415) | -41% noise |
| stress | Logged lock holds, total | 5.0 s (1.6–12) | 1.4 s (1.2–1.7) | -71% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.3–0.4) | 0.4 s | +8% noise |
| stress | `squeal impact` memory, peak | 127 MiB (114–135) | 131 MiB (127–133) | +3% noise |
| store-7g-wt3 | Hook before each tool call (median) | 45 ms (37–51) | 51 ms (43–65) | +15% noise |
| store-7g-wt3 | Hook before each tool call (slowest 5%) | 136 ms (93–191) | 128 ms (120–138) | -5% noise |
| store-7g-wt3 | Hook after each batch of tool calls (median) | 64 ms (54–73) | 72 ms (62–89) | +12% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 5%) | 238 ms (132–379) | 237 ms (209–272) | -1% noise |
| store-7g-wt3 | Hook before each tool call (slowest 1%) | 232 ms (193–292) | 180 ms (154–210) | -22% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 1%) | 592 ms (373–723) | 653 ms (297–848) | +10% noise |
| store-7g-wt3 | Hook write wait for the daemon main thread (longest) | 719 ms (508–949) | 752 ms (395–1040) | +5% noise |
| store-7g-wt3 | Hook writes that waited over 250 ms for the daemon main thread | 2.3 (1–4) | 2 (1–3) | -14% noise |
| store-7g-wt3 | Hook at session start (slowest) | 287 ms (145–452) | 540 ms (175–1189) | +88% noise |
| store-7g-wt3 | `squeal status` (slowest 5%) | 183 ms (182–186) | 303 ms (180–466) | +65% noise |
| store-7g-wt3 | Edit that breaks a test until the agent is told (median) | 1178 ms (1151–1216) | 1192 ms (1131–1258) | +1% noise |
| store-7g-wt3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| store-7g-wt3 | CPU with no edits: the busiest daemon, plus the store process | 1.4 % core (0.9–2.0) | 1.6 % core (1.0–2.7) | +13% noise |
| store-7g-wt3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.2–0.7) | 1.6 s (0.4–4.0) | +259% noise |
| store-7g-wt3 | Daemon memory, peak | 393 MiB (389–397) | 391 MiB (378–409) | -1% noise |
| store-7g-wt3 | Daemon with its test runs, memory per worktree, peak | 693 MiB (647–733) | 713 MiB (702–719) | +3% noise |
| store-7g-wt3 | Store process memory, peak | 194 MiB (159–235) | 183 MiB (152–202) | -6% noise |
| store-7g-wt3 | Store writes that held the lock over 250 ms | 14 (6–28) | 13 (8–23) | -7% noise |
| store-7g-wt3 | Longest logged lock hold (only holds over 250 ms are logged) | 786 ms (532–1266) | 853 ms (604–1164) | +8% noise |
| store-7g-wt3 | Logged lock holds, total | 6.7 s (2.9–14) | 5.9 s (3.8–9.8) | -12% noise |
| store-7g-wt3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.4) | 0.3 s (0.2–0.5) | +39% noise |
| store-7g-wt3 | `squeal impact` memory, peak | 123 MiB (117–135) | 141 MiB (134–152) | +15% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 30 of 30 cells: ref@0.1.668-r1 194 ms ⚠️, ref@0.1.668-r2 98 ms ⚠️, ref@0.1.668-r3 111 ms ⚠️, ref@0.1.669-r1 103 ms ⚠️, ref@0.1.669-r2 172 ms ⚠️, ref@0.1.669-r3 127 ms ⚠️, wt-3@0.1.668-r1 155 ms ⚠️, wt-3@0.1.668-r2 139 ms ⚠️, wt-3@0.1.668-r3 118 ms ⚠️, wt-3@0.1.669-r1 148 ms ⚠️, wt-3@0.1.669-r2 122 ms ⚠️, wt-3@0.1.669-r3 190 ms ⚠️, wt-6@0.1.668-r1 156 ms ⚠️, wt-6@0.1.668-r2 111 ms ⚠️, wt-6@0.1.668-r3 161 ms ⚠️, wt-6@0.1.669-r1 132 ms ⚠️, wt-6@0.1.669-r2 124 ms ⚠️, wt-6@0.1.669-r3 138 ms ⚠️, stress@0.1.668-r1 199 ms ⚠️, stress@0.1.668-r2 220 ms ❌, stress@0.1.668-r3 241 ms ❌, stress@0.1.669-r1 201 ms ❌, stress@0.1.669-r2 215 ms ❌, stress@0.1.669-r3 169 ms ⚠️, store-7g-wt3@0.1.668-r1 191 ms ⚠️, store-7g-wt3@0.1.668-r2 123 ms ⚠️, store-7g-wt3@0.1.668-r3 93 ms ⚠️, store-7g-wt3@0.1.669-r1 128 ms ⚠️, store-7g-wt3@0.1.669-r2 120 ms ⚠️, store-7g-wt3@0.1.669-r3 138 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 30 of 30 cells: ref@0.1.668-r1 172 ms ⚠️, ref@0.1.668-r2 160 ms ⚠️, ref@0.1.668-r3 147 ms ⚠️, ref@0.1.669-r1 294 ms ❌, ref@0.1.669-r2 188 ms ⚠️, ref@0.1.669-r3 129 ms ⚠️, wt-3@0.1.668-r1 195 ms ⚠️, wt-3@0.1.668-r2 241 ms ❌, wt-3@0.1.668-r3 447 ms ❌, wt-3@0.1.669-r1 217 ms ❌, wt-3@0.1.669-r2 645 ms ❌, wt-3@0.1.669-r3 304 ms ❌, wt-6@0.1.668-r1 217 ms ❌, wt-6@0.1.668-r2 143 ms ⚠️, wt-6@0.1.668-r3 207 ms ❌, wt-6@0.1.669-r1 172 ms ⚠️, wt-6@0.1.669-r2 169 ms ⚠️, wt-6@0.1.669-r3 186 ms ⚠️, stress@0.1.668-r1 295 ms ❌, stress@0.1.668-r2 262 ms ❌, stress@0.1.668-r3 419 ms ❌, stress@0.1.669-r1 248 ms ❌, stress@0.1.669-r2 242 ms ❌, stress@0.1.669-r3 224 ms ❌, store-7g-wt3@0.1.668-r1 379 ms ❌, store-7g-wt3@0.1.668-r2 203 ms ❌, store-7g-wt3@0.1.668-r3 132 ms ⚠️, store-7g-wt3@0.1.669-r1 209 ms ❌, store-7g-wt3@0.1.669-r2 272 ms ❌, store-7g-wt3@0.1.669-r3 229 ms ❌
- **Hooks · Hook at session start (slowest)** (healthy ≤ 750 ms): 1 of 30 cells: store-7g-wt3@0.1.669-r2 1189 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 4 of 30 cells: stress@0.1.668-r1 421 ms ⚠️, stress@0.1.668-r2 350 ms ⚠️, stress@0.1.668-r3 396 ms ⚠️, store-7g-wt3@0.1.669-r2 466 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 3 of 30 cells: stress@0.1.668-r1 335 ms ⚠️, stress@0.1.668-r2 309 ms ⚠️, stress@0.1.668-r3 330 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 5 of 30 cells: ref@0.1.668-r2 1.50 x ⚠️, ref@0.1.668-r3 1.37 x ⚠️, ref@0.1.669-r1 1.52 x ⚠️, ref@0.1.669-r2 1.58 x ⚠️, ref@0.1.669-r3 1.41 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 14 of 30 cells: ref@0.1.668-r1 19174 ms ⚠️, ref@0.1.669-r1 11179 ms ⚠️, wt-3@0.1.668-r2 10062 ms ⚠️, wt-3@0.1.668-r3 10637 ms ⚠️, wt-3@0.1.669-r3 10477 ms ⚠️, stress@0.1.668-r1 21254 ms ⚠️, stress@0.1.668-r2 24325 ms ⚠️, stress@0.1.668-r3 24067 ms ⚠️, stress@0.1.669-r1 18868 ms ⚠️, stress@0.1.669-r2 18908 ms ⚠️, stress@0.1.669-r3 17887 ms ⚠️, store-7g-wt3@0.1.668-r1 16233 ms ⚠️, store-7g-wt3@0.1.668-r2 10006 ms ⚠️, store-7g-wt3@0.1.669-r1 10535 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 12 of 30 cells: wt-6@0.1.668-r1 276 s ⚠️, wt-6@0.1.668-r2 218 s ⚠️, wt-6@0.1.668-r3 227 s ⚠️, wt-6@0.1.669-r1 213 s ⚠️, wt-6@0.1.669-r2 241 s ⚠️, wt-6@0.1.669-r3 212 s ⚠️, stress@0.1.668-r1 late ❌, stress@0.1.668-r2 late ❌, stress@0.1.668-r3 late ❌, stress@0.1.669-r1 late ❌, stress@0.1.669-r2 late ❌, stress@0.1.669-r3 late ❌
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 5 of 30 cells: store-7g-wt3@0.1.668-r1 2.0 % core ⚠️, store-7g-wt3@0.1.668-r2 1.3 % core ⚠️, store-7g-wt3@0.1.669-r1 1.0 % core ⚠️, store-7g-wt3@0.1.669-r2 1.1 % core ⚠️, store-7g-wt3@0.1.669-r3 2.7 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 30 of 30 cells: ref@0.1.668-r1 393 MiB ⚠️, ref@0.1.668-r2 377 MiB ⚠️, ref@0.1.668-r3 419 MiB ⚠️, ref@0.1.669-r1 384 MiB ⚠️, ref@0.1.669-r2 374 MiB ⚠️, ref@0.1.669-r3 387 MiB ⚠️, wt-3@0.1.668-r1 352 MiB ⚠️, wt-3@0.1.668-r2 397 MiB ⚠️, wt-3@0.1.668-r3 371 MiB ⚠️, wt-3@0.1.669-r1 360 MiB ⚠️, wt-3@0.1.669-r2 376 MiB ⚠️, wt-3@0.1.669-r3 354 MiB ⚠️, wt-6@0.1.668-r1 399 MiB ⚠️, wt-6@0.1.668-r2 383 MiB ⚠️, wt-6@0.1.668-r3 470 MiB ⚠️, wt-6@0.1.669-r1 394 MiB ⚠️, wt-6@0.1.669-r2 391 MiB ⚠️, wt-6@0.1.669-r3 375 MiB ⚠️, stress@0.1.668-r1 355 MiB ⚠️, stress@0.1.668-r2 361 MiB ⚠️, stress@0.1.668-r3 339 MiB ⚠️, stress@0.1.669-r1 347 MiB ⚠️, stress@0.1.669-r2 357 MiB ⚠️, stress@0.1.669-r3 354 MiB ⚠️, store-7g-wt3@0.1.668-r1 397 MiB ⚠️, store-7g-wt3@0.1.668-r2 389 MiB ⚠️, store-7g-wt3@0.1.668-r3 394 MiB ⚠️, store-7g-wt3@0.1.669-r1 378 MiB ⚠️, store-7g-wt3@0.1.669-r2 409 MiB ⚠️, store-7g-wt3@0.1.669-r3 387 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 26 of 30 cells: ref@0.1.668-r1 9 ❌, ref@0.1.668-r2 1 ⚠️, ref@0.1.669-r1 1 ⚠️, wt-3@0.1.668-r1 7 ❌, wt-3@0.1.668-r2 2 ⚠️, wt-3@0.1.668-r3 8 ❌, wt-3@0.1.669-r1 7 ❌, wt-3@0.1.669-r3 2 ⚠️, wt-6@0.1.668-r1 14 ❌, wt-6@0.1.668-r2 6 ❌, wt-6@0.1.668-r3 7 ❌, wt-6@0.1.669-r1 8 ❌, wt-6@0.1.669-r2 7 ❌, wt-6@0.1.669-r3 8 ❌, stress@0.1.668-r1 5 ❌, stress@0.1.668-r2 6 ❌, stress@0.1.668-r3 26 ❌, stress@0.1.669-r1 4 ❌, stress@0.1.669-r2 5 ❌, stress@0.1.669-r3 5 ❌, store-7g-wt3@0.1.668-r1 28 ❌, store-7g-wt3@0.1.668-r2 6 ❌, store-7g-wt3@0.1.668-r3 9 ❌, store-7g-wt3@0.1.669-r1 8 ❌, store-7g-wt3@0.1.669-r2 23 ❌, store-7g-wt3@0.1.669-r3 9 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.668-r1: SHA-256 2271→2333 MiB/s, steal 1.2%
- ref@0.1.668-r2: SHA-256 2221→2241 MiB/s, steal 8.7%
- ref@0.1.668-r3: SHA-256 2222→2326 MiB/s, steal 3.1%
- ref@0.1.669-r1: SHA-256 2364→2252 MiB/s, steal 1.9%
- ref@0.1.669-r2: SHA-256 2289→2240 MiB/s, steal 4.1%
- ref@0.1.669-r3: SHA-256 2348→2238 MiB/s, steal 0.1%
- wt-3@0.1.668-r1: SHA-256 2313→2414 MiB/s, steal 0.4%
- wt-3@0.1.668-r2: SHA-256 2420→2536 MiB/s, steal 0.1%
- wt-3@0.1.668-r3: SHA-256 2548→2566 MiB/s, steal 0.2%
- wt-3@0.1.669-r1: SHA-256 2296→2299 MiB/s, steal 3.9%
- wt-3@0.1.669-r2: SHA-256 2564→2525 MiB/s, steal 0.0%
- wt-3@0.1.669-r3: SHA-256 2538→2501 MiB/s, steal 0.0%
- wt-6@0.1.668-r1: SHA-256 2562→2385 MiB/s, steal 1.6%
- wt-6@0.1.668-r2: SHA-256 2560→2540 MiB/s, steal 0.0%
- wt-6@0.1.668-r3: SHA-256 2523→2563 MiB/s, steal 0.0%
- wt-6@0.1.669-r1: SHA-256 2383→2527 MiB/s, steal 0.1%
- wt-6@0.1.669-r2: SHA-256 2515→2551 MiB/s, steal 0.0%
- wt-6@0.1.669-r3: SHA-256 2566→2528 MiB/s, steal 0.0%
- stress@0.1.668-r1: SHA-256 2560→2557 MiB/s, steal 0.0%
- stress@0.1.668-r2: SHA-256 2516→2561 MiB/s, steal 0.0%
- stress@0.1.668-r3: SHA-256 2564→2534 MiB/s, steal 0.0%
- stress@0.1.669-r1: SHA-256 2540→2548 MiB/s, steal 0.0%
- stress@0.1.669-r2: SHA-256 2559→2545 MiB/s, steal 0.0%
- stress@0.1.669-r3: SHA-256 2558→2565 MiB/s, steal 0.0%
- store-7g-wt3@0.1.668-r1: SHA-256 2552→2558 MiB/s, steal 0.1%
- store-7g-wt3@0.1.668-r2: SHA-256 2431→2539 MiB/s, steal 0.0%
- store-7g-wt3@0.1.668-r3: SHA-256 2498→2563 MiB/s, steal 0.0%
- store-7g-wt3@0.1.669-r1: SHA-256 2502→2551 MiB/s, steal 0.0%
- store-7g-wt3@0.1.669-r2: SHA-256 2534→2452 MiB/s, steal 0.1%
- store-7g-wt3@0.1.669-r3: SHA-256 2562→2559 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.668-r1 | ref@0.1.668-r2 | ref@0.1.668-r3 | ref@0.1.669-r1 | ref@0.1.669-r2 | ref@0.1.669-r3 | wt-3@0.1.668-r1 | wt-3@0.1.668-r2 | wt-3@0.1.668-r3 | wt-3@0.1.669-r1 | wt-3@0.1.669-r2 | wt-3@0.1.669-r3 | wt-6@0.1.668-r1 | wt-6@0.1.668-r2 | wt-6@0.1.668-r3 | wt-6@0.1.669-r1 | wt-6@0.1.669-r2 | wt-6@0.1.669-r3 | stress@0.1.668-r1 | stress@0.1.668-r2 | stress@0.1.668-r3 | stress@0.1.669-r1 | stress@0.1.669-r2 | stress@0.1.669-r3 | store-7g-wt3@0.1.668-r1 | store-7g-wt3@0.1.668-r2 | store-7g-wt3@0.1.668-r3 | store-7g-wt3@0.1.669-r1 | store-7g-wt3@0.1.669-r2 | store-7g-wt3@0.1.669-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 56 ms | 61 ms | 57 ms | 63 ms | 91 ms | 52 ms | 54 ms | 48 ms | 50 ms | 60 ms | 37 ms | 39 ms | 61 ms | 45 ms | 38 ms | 45 ms | 48 ms | 45 ms | 107 ms | 107 ms | 105 ms | 92 ms | 94 ms | 96 ms | 51 ms | 46 ms | 37 ms | 45 ms | 43 ms | 65 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 194 ms ⚠️ | 98 ms ⚠️ | 111 ms ⚠️ | 103 ms ⚠️ | 172 ms ⚠️ | 127 ms ⚠️ | 155 ms ⚠️ | 139 ms ⚠️ | 118 ms ⚠️ | 148 ms ⚠️ | 122 ms ⚠️ | 190 ms ⚠️ | 156 ms ⚠️ | 111 ms ⚠️ | 161 ms ⚠️ | 132 ms ⚠️ | 124 ms ⚠️ | 138 ms ⚠️ | 199 ms ⚠️ | 220 ms ❌ | 241 ms ❌ | 201 ms ❌ | 215 ms ❌ | 169 ms ⚠️ | 191 ms ⚠️ | 123 ms ⚠️ | 93 ms ⚠️ | 128 ms ⚠️ | 120 ms ⚠️ | 138 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 74 ms | 85 ms | 81 ms | 85 ms | 102 ms | 66 ms | 74 ms | 67 ms | 66 ms | 85 ms | 51 ms | 51 ms | 84 ms | 65 ms | 57 ms | 64 ms | 68 ms | 67 ms | 146 ms | 144 ms | 138 ms | 126 ms | 130 ms | 119 ms | 73 ms | 65 ms | 54 ms | 64 ms | 62 ms | 89 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 172 ms ⚠️ | 160 ms ⚠️ | 147 ms ⚠️ | 294 ms ❌ | 188 ms ⚠️ | 129 ms ⚠️ | 195 ms ⚠️ | 241 ms ❌ | 447 ms ❌ | 217 ms ❌ | 645 ms ❌ | 304 ms ❌ | 217 ms ❌ | 143 ms ⚠️ | 207 ms ❌ | 172 ms ⚠️ | 169 ms ⚠️ | 186 ms ⚠️ | 295 ms ❌ | 262 ms ❌ | 419 ms ❌ | 248 ms ❌ | 242 ms ❌ | 224 ms ❌ | 379 ms ❌ | 203 ms ❌ | 132 ms ⚠️ | 209 ms ❌ | 272 ms ❌ | 229 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 210 ms | 100 ms | 122 ms | 120 ms | 178 ms | 142 ms | 212 ms | 253 ms | 529 ms | 194 ms | 166 ms | 283 ms | 187 ms | 140 ms | 250 ms | 168 ms | 225 ms | 218 ms | 247 ms | 295 ms | 633 ms | 227 ms | 285 ms | 272 ms | 292 ms | 211 ms | 193 ms | 178 ms | 154 ms | 210 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 214 ms | 101 ms | 125 ms | 124 ms | 180 ms | 146 ms | 237 ms | 259 ms | 984 ms | 211 ms | 179 ms | 306 ms | 236 ms | 170 ms | 664 ms | 309 ms | 257 ms | 257 ms | 261 ms | 690 ms | 699 ms | 266 ms | 462 ms | 344 ms | 296 ms | 292 ms | 263 ms | 239 ms | 170 ms | 242 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 868 ms | 181 ms | 160 ms | 529 ms | 244 ms | 177 ms | 669 ms | 756 ms | 824 ms | 449 ms | 1063 ms | 1055 ms | 293 ms | 802 ms | 788 ms | 382 ms | 421 ms | 777 ms | 359 ms | 364 ms | 636 ms | 316 ms | 338 ms | 317 ms | 682 ms | 373 ms | 723 ms | 814 ms | 848 ms | 297 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 1109 ms | 184 ms | 163 ms | 611 ms | 263 ms | 193 ms | 843 ms | 1060 ms | 1078 ms | 749 ms | 1070 ms | 1063 ms | 436 ms | 1063 ms | 1075 ms | 691 ms | 881 ms | 1063 ms | 444 ms | 411 ms | 1203 ms | 388 ms | 605 ms | 420 ms | 776 ms | 598 ms | 1047 ms | 1047 ms | 899 ms | 305 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1096 ms | 4 ms | 41 ms | 471 ms | 111 ms | 116 ms | 742 ms | 1256 ms | 1208 ms | 650 ms | 1569 ms | 1274 ms | 233 ms | 1161 ms | 1214 ms | 475 ms | 793 ms | 1323 ms | 216 ms | 273 ms | 804 ms | 240 ms | 393 ms | 105 ms | 700 ms | 508 ms | 949 ms | 1040 ms | 821 ms | 395 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1096 ms | 4 ms | 41 ms | 471 ms | 111 ms | 116 ms | 742 ms | 1256 ms | 1208 ms | 650 ms | 1569 ms | 1274 ms | 233 ms | 1161 ms | 1214 ms | 475 ms | 793 ms | 1323 ms | 216 ms | 273 ms | 804 ms | 240 ms | 393 ms | 105 ms | 700 ms | 508 ms | 949 ms | 1040 ms | 821 ms | 395 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 1 | 0 | 0 | 1 | 0 | 0 | 3 | 2 | 4 | 1 | 7 | 4 | 0 | 5 | 6 | 1 | 2 | 3 | 0 | 1 | 4 | 0 | 1 | 0 | 4 | 1 | 2 | 2 | 3 | 1 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 448 ms ✅ | 298 ms ✅ | 260 ms ✅ | 292 ms ✅ | 207 ms ✅ | 161 ms ✅ | 158 ms ✅ | 274 ms ✅ | 154 ms ✅ | 160 ms ✅ | 157 ms ✅ | 240 ms ✅ | 136 ms ✅ | 298 ms ✅ | 148 ms ✅ | 176 ms ✅ | 263 ms ✅ | 248 ms ✅ | 367 ms ✅ | 424 ms ✅ | 196 ms ✅ | 214 ms ✅ | 327 ms ✅ | 341 ms ✅ | 452 ms ✅ | 265 ms ✅ | 145 ms ✅ | 257 ms ✅ | 1189 ms ⚠️ | 175 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 134 ms ✅ | 190 ms ✅ | 120 ms ✅ | 110 ms ✅ | 286 ms ✅ | 130 ms ✅ | 126 ms ✅ | 96 ms ✅ | 120 ms ✅ | 347 ms ✅ | 104 ms ✅ | 144 ms ✅ | 257 ms ✅ | 180 ms ✅ | 202 ms ✅ | 137 ms ✅ | 216 ms ✅ | 137 ms ✅ | 240 ms ✅ | 382 ms ✅ | 267 ms ✅ | 275 ms ✅ | 285 ms ✅ | 375 ms ✅ | 150 ms ✅ | 109 ms ✅ | 100 ms ✅ | 122 ms ✅ | 384 ms ✅ | 584 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 170 ms ✅ | 197 ms ✅ | 213 ms ✅ | 177 ms ✅ | 220 ms ✅ | 124 ms ✅ | 179 ms ✅ | 193 ms ✅ | 174 ms ✅ | 226 ms ✅ | 127 ms ✅ | 119 ms ✅ | 227 ms ✅ | 187 ms ✅ | 136 ms ✅ | 143 ms ✅ | 204 ms ✅ | 156 ms ✅ | 421 ms ⚠️ | 350 ms ⚠️ | 396 ms ⚠️ | 271 ms ✅ | 286 ms ✅ | 280 ms ✅ | 186 ms ✅ | 182 ms ✅ | 182 ms ✅ | 180 ms ✅ | 466 ms ⚠️ | 263 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 144 ms ✅ | 171 ms ✅ | 195 ms ✅ | 155 ms ✅ | 214 ms ✅ | 153 ms ✅ | 167 ms ✅ | 183 ms ✅ | 148 ms ✅ | 200 ms ✅ | 133 ms ✅ | 118 ms ✅ | 202 ms ✅ | 194 ms ✅ | 130 ms ✅ | 140 ms ✅ | 168 ms ✅ | 161 ms ✅ | 335 ms ⚠️ | 309 ms ⚠️ | 330 ms ⚠️ | 271 ms ✅ | 271 ms ✅ | 262 ms ✅ | 234 ms ✅ | 228 ms ✅ | 123 ms ✅ | 128 ms ✅ | 260 ms ✅ | 288 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 785 ms ✅ | 1199 ms ✅ | 1042 ms ✅ | 1327 ms ✅ | 1057 ms ✅ | 698 ms ✅ | 957 ms ✅ | 992 ms ✅ | 841 ms ✅ | 664 ms ✅ | 779 ms ✅ | 662 ms ✅ | 944 ms ✅ | 1151 ms ✅ | 745 ms ✅ | 1051 ms ✅ | 1025 ms ✅ | 1339 ms ✅ | 1119 ms ✅ | 1139 ms ✅ | 1010 ms ✅ | 1150 ms ✅ | 1144 ms ✅ | 1205 ms ✅ | 332 ms ✅ | 291 ms ✅ | 307 ms ✅ | 377 ms ✅ | 431 ms ✅ | 671 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 298 ms ✅ | 364 ms ✅ | 293 ms ✅ | 310 ms ✅ | 204 ms ✅ | 207 ms ✅ | 319 ms ✅ | 314 ms ✅ | 453 ms ✅ | 486 ms ✅ | 391 ms ✅ | 300 ms ✅ | 643 ms ✅ | 839 ms ✅ | 528 ms ✅ | 572 ms ✅ | 475 ms ✅ | 754 ms ✅ | 292 ms ✅ | 213 ms ✅ | 265 ms ✅ | 291 ms ✅ | 308 ms ✅ | 654 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.20 x ✅ | 1.50 x ⚠️ | 1.37 x ⚠️ | 1.52 x ⚠️ | 1.58 x ⚠️ | 1.41 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 45 s | 69 s | 54 s | 55 s | 56 s | 46 s | 42 s | 45 s | 45 s | 47 s | 43 s | 41 s | 41 s | 45 s | 43 s | 48 s | 43 s | 39 s | 183 s | 192 s | 181 s | 195 s | 164 s | 225 s | 43 s | 41 s | 37 s | 40 s | 42 s | 36 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1218 ms ✅ | 1210 ms ✅ | 1179 ms ✅ | 1324 ms ✅ | 1269 ms ✅ | 1184 ms ✅ | 1229 ms ✅ | 1152 ms ✅ | 1171 ms ✅ | 1218 ms ✅ | 1533 ms ✅ | 1268 ms ✅ | 1233 ms ✅ | 1150 ms ✅ | 1149 ms ✅ | 1167 ms ✅ | 1178 ms ✅ | 1151 ms ✅ | 2574 ms ✅ | 2546 ms ✅ | 2927 ms ✅ | 2409 ms ✅ | 2427 ms ✅ | 2372 ms ✅ | 1216 ms ✅ | 1151 ms ✅ | 1168 ms ✅ | 1186 ms ✅ | 1131 ms ✅ | 1258 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 2488 ms ✅ | 2119 ms ✅ | 2135 ms ✅ | 2144 ms ✅ | 2166 ms ✅ | 1942 ms ✅ | 1475 ms ✅ | 1448 ms ✅ | 1469 ms ✅ | 1473 ms ✅ | 931 ms ✅ | 1403 ms ✅ | 1557 ms ✅ | 1451 ms ✅ | 1421 ms ✅ | 1451 ms ✅ | 1479 ms ✅ | 1430 ms ✅ | 2698 ms ✅ | 2738 ms ✅ | 2406 ms ✅ | 1764 ms ✅ | 1750 ms ✅ | 1767 ms ✅ | 1509 ms ✅ | 1442 ms ✅ | 468 ms ✅ | 1482 ms ✅ | 1037 ms ✅ | 1589 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 19174 ms ⚠️ | 8652 ms ✅ | 7032 ms ✅ | 11179 ms ⚠️ | 9618 ms ✅ | 7098 ms ✅ | 9087 ms ✅ | 10062 ms ⚠️ | 10637 ms ⚠️ | 9132 ms ✅ | 9477 ms ✅ | 10477 ms ⚠️ | 8674 ms ✅ | 7466 ms ✅ | 8519 ms ✅ | 9530 ms ✅ | 9539 ms ✅ | 9463 ms ✅ | 21254 ms ⚠️ | 24325 ms ⚠️ | 24067 ms ⚠️ | 18868 ms ⚠️ | 18908 ms ⚠️ | 17887 ms ⚠️ | 16233 ms ⚠️ | 10006 ms ⚠️ | 7498 ms ✅ | 10535 ms ⚠️ | 7889 ms ✅ | 8671 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 51 s ✅ | 61 s ✅ | 56 s ✅ | 45 s ✅ | 57 s ✅ | 44 s ✅ | 119 s ✅ | 115 s ✅ | 118 s ✅ | 153 s ✅ | 99 s ✅ | 109 s ✅ | 276 s ⚠️ | 218 s ⚠️ | 227 s ⚠️ | 213 s ⚠️ | 241 s ⚠️ | 212 s ⚠️ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | 130 s ✅ | 112 s ✅ | 116 s ✅ | 114 s ✅ | 139 s ✅ | 129 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 2.0 % core ⚠️ | 1.3 % core ⚠️ | 0.9 % core ✅ | 1.0 % core ⚠️ | 1.1 % core ⚠️ | 2.7 % core ⚠️ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 393 MiB ⚠️ | 377 MiB ⚠️ | 419 MiB ⚠️ | 384 MiB ⚠️ | 374 MiB ⚠️ | 387 MiB ⚠️ | 352 MiB ⚠️ | 397 MiB ⚠️ | 371 MiB ⚠️ | 360 MiB ⚠️ | 376 MiB ⚠️ | 354 MiB ⚠️ | 399 MiB ⚠️ | 383 MiB ⚠️ | 470 MiB ⚠️ | 394 MiB ⚠️ | 391 MiB ⚠️ | 375 MiB ⚠️ | 355 MiB ⚠️ | 361 MiB ⚠️ | 339 MiB ⚠️ | 347 MiB ⚠️ | 357 MiB ⚠️ | 354 MiB ⚠️ | 397 MiB ⚠️ | 389 MiB ⚠️ | 394 MiB ⚠️ | 378 MiB ⚠️ | 409 MiB ⚠️ | 387 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1060 MiB ✅ | 1048 MiB ✅ | 1077 MiB ✅ | 1040 MiB ✅ | 1043 MiB ✅ | 1052 MiB ✅ | 695 MiB ✅ | 718 MiB ✅ | 756 MiB ✅ | 750 MiB ✅ | 680 MiB ✅ | 677 MiB ✅ | 651 MiB ✅ | 630 MiB ✅ | 666 MiB ✅ | 638 MiB ✅ | 664 MiB ✅ | 632 MiB ✅ | 729 MiB ✅ | 717 MiB ✅ | 679 MiB ✅ | 723 MiB ✅ | 726 MiB ✅ | 770 MiB ✅ | 700 MiB ✅ | 647 MiB ✅ | 733 MiB ✅ | 718 MiB ✅ | 702 MiB ✅ | 719 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.2 s | 1.4 s | 1.2 s | 1.3 s | 1.5 s | 1.0 s | 0.4 s | 0.4 s | 0.4 s | 0.9 s | 0.5 s | 0.3 s | 0.2 s | 0.1 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.6 s | 1.2 s | 1.0 s | 0.5 s | 0.5 s | 0.5 s | 0.7 s | 0.3 s | 0.2 s | 0.4 s | 0.4 s | 4.0 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.3 s | 1.4 s | 1.2 s | 1.3 s | 1.5 s | 0.9 s | 2.4 s | 2.1 s | 2.6 s | 2.7 s | 1.7 s | 1.9 s | 4.5 s | 3.3 s | 3.1 s | 3.3 s | 3.2 s | 3.3 s | 3.1 s | 3.3 s | 3.2 s | 2.7 s | 2.7 s | 2.6 s | 2.3 s | 2.2 s | 1.8 s | 2.2 s | 2.2 s | 2.8 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 162 MiB | 152 MiB | 148 MiB | 150 MiB | 145 MiB | 165 MiB | 201 MiB | 215 MiB | 204 MiB | 206 MiB | 209 MiB | 220 MiB | 275 MiB | 301 MiB | 280 MiB | 276 MiB | 253 MiB | 307 MiB | 271 MiB | 267 MiB | 272 MiB | 221 MiB | 264 MiB | 308 MiB | 159 MiB | 189 MiB | 235 MiB | 196 MiB | 202 MiB | 152 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 9 ❌ | 1 ⚠️ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 7 ❌ | 2 ⚠️ | 8 ❌ | 7 ❌ | 0 ✅ | 2 ⚠️ | 14 ❌ | 6 ❌ | 7 ❌ | 8 ❌ | 7 ❌ | 8 ❌ | 5 ❌ | 6 ❌ | 26 ❌ | 4 ❌ | 5 ❌ | 5 ❌ | 28 ❌ | 6 ❌ | 9 ❌ | 8 ❌ | 23 ❌ | 9 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 17 MiB | 19 MiB | 17 MiB | 18 MiB | 19 MiB | 18 MiB | 36 MiB | 39 MiB | 42 MiB | 36 MiB | 36 MiB | 37 MiB | 75 MiB | 74 MiB | 72 MiB | 72 MiB | 72 MiB | 74 MiB | 60 MiB | 62 MiB | 70 MiB | 58 MiB | 48 MiB | 49 MiB | 2314 MiB | 2205 MiB | 2098 MiB | 2070 MiB | 2286 MiB | 2305 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 29414 | 29414 | 29414 | 29414 | 29414 | 29414 | 11004 | 11067 | 11130 | 10969 | 11158 | 10822 | 1157590 | 1157506 | 1157142 | 1157702 | 1157870 | 1157758 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 | 0 |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 | 0 |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 371 ms | 328 ms | 1244 ms | 246 ms | 314 ms | 345 ms | 459 ms | 436 ms | 476 ms | 411 ms | 631 ms | 545 ms | 363 ms | 486 ms | 2935 ms | 404 ms | 498 ms | 340 ms | 1692 ms | 826 ms | 147 ms | 439 ms | 1051 ms | 169 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 38 s | 18 s | 15 s | 23 s | 21 s | 12 s | 43 s | 44 s | 49 s | 39 s | 39 s | 41 s | 57 s | 44 s | 66 s | 67 s | 73 s | 70 s | 70 s | 84 s | 102 s | 78 s | 63 s | 61 s | 53 s | 44 s | 24 s | 48 s | 51 s | 33 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 185 | 2 | 2 | 2 | 2 | 105 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 1 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | 2 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.4 s | 0.2 s | 0.2 s | 0.4 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.3 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.2 s | 0.2 s | 0.2 s | 0.5 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 117 MiB | 137 MiB | 145 MiB | 133 MiB | 133 MiB | 124 MiB | 105 MiB | 112 MiB | 115 MiB | 142 MiB | 96 MiB | 111 MiB | 126 MiB | 115 MiB | 115 MiB | 104 MiB | 140 MiB | 111 MiB | 135 MiB | 114 MiB | 132 MiB | 133 MiB | 132 MiB | 127 MiB | 135 MiB | 117 MiB | 117 MiB | 152 MiB | 134 MiB | 137 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 1751 ms | 254 ms | n/a | 355 ms | n/a | n/a | 452 ms | 283 ms | 948 ms | 450 ms | n/a | 355 ms | 358 ms | 330 ms | 554 ms | 330 ms | 387 ms | 296 ms | 391 ms | 417 ms | 1045 ms | 353 ms | 415 ms | 326 ms | 1266 ms | 532 ms | 561 ms | 791 ms | 1164 ms | 604 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 6.0 s | 0.3 s | 0 s | 0.4 s | 0 s | 0 s | 2.2 s | 0.6 s | 3.2 s | 2.5 s | 0 s | 0.6 s | 4.2 s | 1.7 s | 2.2 s | 2.4 s | 2.0 s | 2.2 s | 1.6 s | 1.9 s | 12 s | 1.2 s | 1.7 s | 1.4 s | 14 s | 2.9 s | 3.6 s | 3.8 s | 9.8 s | 4.0 s |
