# Squeal performance scorecard

Squeal 0.1.757 vs 0.1.758 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2535 MiB/s · 2026-12-05T15:29:50.601Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 80 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 70 | 87 | 95 | 75 | 74 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.757-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.757-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.757-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.758-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 88 | 100 | 100 | 83 | 75 |
| ref@0.1.758-r2 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ref@0.1.758-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| size-l@0.1.757-r1 | 2000 | 1 | 0% | 0 | ✅ | 70 | 63 | 88 | 100 | 50 | 50 |
| size-l@0.1.757-r2 | 2000 | 1 | 0% | 0 | ✅ | 47 | 50 | 50 | 50 | 33 | 50 |
| size-l@0.1.757-r3 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.758-r1 | 2000 | 1 | 0% | 0 | ✅ | 65 | 63 | 63 | 100 | 50 | 50 |
| size-l@0.1.758-r2 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 88 | 90 | 67 | 50 |
| size-l@0.1.758-r3 | 2000 | 1 | 0% | 0 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| wt-3@0.1.757-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.757-r2 | 500 | 3 | 0% | 0 | ✅ | 62 | 50 | 75 | 70 | 67 | 50 |
| wt-3@0.1.757-r3 | 500 | 3 | 0% | 0 | ✅ | 64 | 50 | 75 | 80 | 67 | 50 |
| wt-3@0.1.758-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.758-r2 | 500 | 3 | 0% | 0 | ✅ | 72 | 63 | 75 | 90 | 83 | 50 |
| wt-3@0.1.758-r3 | 500 | 3 | 0% | 0 | ✅ | 72 | 63 | 75 | 90 | 83 | 50 |
| load-50@0.1.757-r1 | 500 | 1 | 50% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| load-50@0.1.757-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.757-r3 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.758-r1 | 500 | 1 | 50% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| load-50@0.1.758-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.758-r3 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |

## 0.1.757 compared with 0.1.758 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.757 | 3 | ✅ | 92 (92–92) |  |  |  |  |  |  |
| ref | 0.1.758 | 3 | ✅ | 87 (82–89) | -5 | +0 | -8 | +0 | +0 | -17 |
| size-l | 0.1.757 | 3 | ✅ | 66 (47–81) |  |  |  |  |  |  |
| size-l | 0.1.758 | 3 | ✅ | 72 (65–78) | +6 noise | +0 | +4 | +13 | +11 | +0 |
| wt-3 | 0.1.757 | 3 | ✅ | 71 (62–87) |  |  |  |  |  |  |
| wt-3 | 0.1.758 | 3 | ✅ | 75 (72–82) | +4 noise | +8 | +0 | +10 | +11 | -8 |
| load-50 | 0.1.757 | 3 | ✅ | 89 (87–92) |  |  |  |  |  |  |
| load-50 | 0.1.758 | 3 | ✅ | 89 (87–92) | +0 noise | +0 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.757 | 0.1.758 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 57 ms (49–66) | 64 ms (46–93) | +11% noise |
| ref | Hook before each tool call (slowest 5%) | 94 ms (82–112) | 106 ms (68–169) | +14% noise |
| ref | Hook after each batch of tool calls (median) | 78 ms (66–93) | 88 ms (59–142) | +13% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 137 ms (107–179) | 128 ms (86–207) | -6% noise |
| ref | Hook before each tool call (slowest 1%) | 121 ms (112–129) | 121 ms (75–195) | +0% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 157 ms (111–232) | 137 ms (99–212) | -13% noise |
| ref | Hook write wait for the daemon main thread (longest) | 4.7 ms (1–9) | 13 ms (3–27) | +186% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 102 ms (88–119) | 157 ms (98–187) | +53% noise |
| ref | `squeal status` (slowest 5%) | 180 ms (132–218) | 197 ms (125–300) | +9% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1178 ms (1142–1237) | 1200 ms (1137–1325) | +2% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.4) | 0.4 % core (0.4–0.5) | +12% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.1 s (0.9–1.4) | 1.3 s (0.9–1.9) | +18% noise |
| ref | Daemon memory, peak | 390 MiB (359–427) | 376 MiB (368–380) | -4% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1057 MiB (1036–1072) | 1044 MiB (1030–1057) | -1% noise |
| ref | Store process memory, peak | 153 MiB (151–154) | 152 MiB (151–154) | -0% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 1.3 (0–2) |  |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | n/a | 322 ms (315–328) |  |
| ref | Logged lock holds, total | 0 s | 0.4 s (0–0.6) |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.4 s (0.3–0.6) | +52% noise |
| ref | `squeal impact` memory, peak | 136 MiB (125–148) | 141 MiB (135–151) | +3% noise |
| size-l | Hook before each tool call (median) | 91 ms (51–160) | 69 ms (51–81) | -24% noise |
| size-l | Hook before each tool call (slowest 5%) | 147 ms (78–253) | 96 ms (73–111) | -35% noise |
| size-l | Hook after each batch of tool calls (median) | 158 ms (77–291) | 119 ms (85–152) | -25% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 394 ms (197–706) | 309 ms (213–432) | -22% noise |
| size-l | Hook before each tool call (slowest 1%) | 282 ms (170–501) | 150 ms (120–167) | -47% |
| size-l | Hook after each batch of tool calls (slowest 1%) | 434 ms (221–774) | 356 ms (229–487) | -18% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 48 ms (31–70) | 18 ms (3–46) | -63% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 371 ms (201–671) | 287 ms (217–322) | -23% noise |
| size-l | `squeal status` (slowest 5%) | 376 ms (210–693) | 277 ms (182–357) | -26% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1901 ms (1267–3104) | 1363 ms (1267–1462) | -28% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.8 % core (0.3–1.6) | 0.6 % core (0.2–1.0) | -22% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 3.9 s (2.1–7.0) | 2.8 s (2.1–3.5) | -28% noise |
| size-l | Daemon memory, peak | 616 MiB (531–662) | 565 MiB (559–575) | -8% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1402 MiB (1392–1411) | 1392 MiB (1382–1400) | -1% noise |
| size-l | Store process memory, peak | 266 MiB (261–276) | 271 MiB (208–340) | +2% noise |
| size-l | Store writes that held the lock over 250 ms | 13 (10–16) | 11 (10–13) | -11% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1600 ms (1366–1940) | 1745 ms (1423–2076) | +9% noise |
| size-l | Logged lock holds, total | 6.0 s (4.2–9.1) | 5.1 s (4.1–6.1) | -14% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.7 s (0.5–1.2) | 0.6 s (0.5–0.6) | -23% noise |
| size-l | `squeal impact` memory, peak | 236 MiB (221–248) | 235 MiB (228–246) | -0% noise |
| wt-3 | Hook before each tool call (median) | 127 ms (64–175) | 88 ms (57–113) | -30% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 272 ms (121–428) | 159 ms (111–194) | -42% noise |
| wt-3 | Hook after each batch of tool calls (median) | 182 ms (85–258) | 130 ms (84–158) | -29% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 366 ms (180–561) | 217 ms (135–278) | -41% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 325 ms (149–477) | 207 ms (126–274) | -36% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 420 ms (216–653) | 257 ms (188–315) | -39% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 116 ms (12–297) | 15 ms (3–23) | -87% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0.7 (0–2) | 0 | -100% noise |
| wt-3 | Hook at session start (slowest) | 313 ms (108–446) | 153 ms (92–231) | -51% noise |
| wt-3 | `squeal status` (slowest 5%) | 426 ms (239–546) | 302 ms (201–402) | -29% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1945 ms (1202–2559) | 1501 ms (1174–2002) | -23% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 1.0 % core (0.4–1.7) | 0.5 % core (0.4–0.6) | -52% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.4–1.2) | 0.5 s (0.3–0.7) | -39% noise |
| wt-3 | Daemon memory, peak | 382 MiB (356–399) | 372 MiB (350–410) | -3% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 708 MiB (695–726) | 695 MiB (670–719) | -2% noise |
| wt-3 | Store process memory, peak | 185 MiB (169–196) | 187 MiB (181–195) | +1% noise |
| wt-3 | Store writes that held the lock over 250 ms | 6.3 (2–9) | 5.7 (4–7) | -11% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 759 ms (276–1543) | 490 ms (315–706) | -35% noise |
| wt-3 | Logged lock holds, total | 2.7 s (0.6–4.9) | 2.1 s (1.2–2.8) | -24% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.3–0.7) | 0.3 s (0.3–0.4) | -35% noise |
| wt-3 | `squeal impact` memory, peak | 143 MiB (129–151) | 138 MiB (131–145) | -3% noise |
| load-50 | Hook before each tool call (median) | 55 ms (42–72) | 55 ms (45–73) | -0% noise |
| load-50 | Hook before each tool call (slowest 5%) | 101 ms (72–128) | 91 ms (71–113) | -10% noise |
| load-50 | Hook after each batch of tool calls (median) | 72 ms (58–93) | 75 ms (58–98) | +3% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 152 ms (81–228) | 149 ms (100–209) | -2% noise |
| load-50 | Hook before each tool call (slowest 1%) | 108 ms (73–144) | 106 ms (79–136) | -2% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 157 ms (84–230) | 181 ms (115–286) | +16% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 4.3 ms (2–7) | 4 ms (1–10) | -8% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 115 ms (91–148) | 125 ms (90–161) | +9% noise |
| load-50 | `squeal status` (slowest 5%) | 184 ms (113–260) | 183 ms (130–249) | -1% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1176 ms (1128–1219) | 1207 ms (1152–1287) | +3% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.5) | 0.5 % core (0.3–0.7) | +37% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.7–1.2) | 0.9 s (0.7–1.3) | +3% noise |
| load-50 | Daemon memory, peak | 406 MiB (384–427) | 382 MiB (353–435) | -6% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1059 MiB (1049–1068) | 1073 MiB (1031–1104) | +1% noise |
| load-50 | Store process memory, peak | 155 MiB (154–156) | 152 MiB (151–155) | -2% noise |
| load-50 | Store writes that held the lock over 250 ms | 0 | 0 |  |
| load-50 | Logged lock holds, total | 0 s | 0 s |  |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.3 s (0.2–0.3) | +19% noise |
| load-50 | `squeal impact` memory, peak | 137 MiB (111–155) | 129 MiB (127–132) | -6% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 19 of 24 cells: ref@0.1.757-r1 87 ms ⚠️, ref@0.1.757-r2 112 ms ⚠️, ref@0.1.757-r3 82 ms ⚠️, ref@0.1.758-r2 169 ms ⚠️, ref@0.1.758-r3 82 ms ⚠️, size-l@0.1.757-r1 111 ms ⚠️, size-l@0.1.757-r2 253 ms ❌, size-l@0.1.758-r1 111 ms ⚠️, size-l@0.1.758-r2 104 ms ⚠️, wt-3@0.1.757-r1 121 ms ⚠️, wt-3@0.1.757-r2 428 ms ❌, wt-3@0.1.757-r3 266 ms ❌, wt-3@0.1.758-r1 111 ms ⚠️, wt-3@0.1.758-r2 194 ms ⚠️, wt-3@0.1.758-r3 171 ms ⚠️, load-50@0.1.757-r1 128 ms ⚠️, load-50@0.1.757-r2 104 ms ⚠️, load-50@0.1.758-r1 113 ms ⚠️, load-50@0.1.758-r2 88 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.757-r1 107 ms ⚠️, ref@0.1.757-r2 179 ms ⚠️, ref@0.1.757-r3 125 ms ⚠️, ref@0.1.758-r1 86 ms ⚠️, ref@0.1.758-r2 207 ms ❌, ref@0.1.758-r3 92 ms ⚠️, size-l@0.1.757-r1 279 ms ❌, size-l@0.1.757-r2 706 ms ❌, size-l@0.1.757-r3 197 ms ⚠️, size-l@0.1.758-r1 432 ms ❌, size-l@0.1.758-r2 282 ms ❌, size-l@0.1.758-r3 213 ms ❌, wt-3@0.1.757-r1 180 ms ⚠️, wt-3@0.1.757-r2 561 ms ❌, wt-3@0.1.757-r3 358 ms ❌, wt-3@0.1.758-r1 135 ms ⚠️, wt-3@0.1.758-r2 278 ms ❌, wt-3@0.1.758-r3 237 ms ❌, load-50@0.1.757-r1 228 ms ❌, load-50@0.1.757-r2 145 ms ⚠️, load-50@0.1.757-r3 81 ms ⚠️, load-50@0.1.758-r1 209 ms ❌, load-50@0.1.758-r2 137 ms ⚠️, load-50@0.1.758-r3 100 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 7 of 24 cells: ref@0.1.758-r2 300 ms ⚠️, size-l@0.1.757-r2 693 ms ⚠️, size-l@0.1.758-r1 357 ms ⚠️, wt-3@0.1.757-r2 546 ms ⚠️, wt-3@0.1.757-r3 492 ms ⚠️, wt-3@0.1.758-r2 402 ms ⚠️, wt-3@0.1.758-r3 304 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 6 of 24 cells: size-l@0.1.757-r2 660 ms ⚠️, size-l@0.1.758-r1 326 ms ⚠️, wt-3@0.1.757-r2 471 ms ⚠️, wt-3@0.1.757-r3 464 ms ⚠️, wt-3@0.1.758-r2 363 ms ⚠️, wt-3@0.1.758-r3 355 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 11 of 24 cells: ref@0.1.758-r3 1.32 x ⚠️, size-l@0.1.757-r1 1.59 x ⚠️, size-l@0.1.757-r2 2.07 x ❌, size-l@0.1.758-r1 1.62 x ⚠️, size-l@0.1.758-r2 1.36 x ⚠️, load-50@0.1.757-r1 1.50 x ⚠️, load-50@0.1.757-r2 1.34 x ⚠️, load-50@0.1.757-r3 1.37 x ⚠️, load-50@0.1.758-r1 1.55 x ⚠️, load-50@0.1.758-r2 1.69 x ⚠️, load-50@0.1.758-r3 1.50 x ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 1 of 24 cells: size-l@0.1.757-r2 3104 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 1 of 24 cells: size-l@0.1.757-r2 4563 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 3 of 24 cells: size-l@0.1.757-r2 11993 ms ⚠️, wt-3@0.1.757-r2 13658 ms ⚠️, wt-3@0.1.757-r3 10252 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 24 cells: size-l@0.1.757-r2 late ❌, size-l@0.1.758-r2 245 s ⚠️, wt-3@0.1.757-r2 late ❌, wt-3@0.1.757-r3 203 s ⚠️, wt-3@0.1.758-r2 224 s ⚠️, wt-3@0.1.758-r3 185 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 4 of 24 cells: size-l@0.1.757-r2 1.6 % core ⚠️, size-l@0.1.758-r1 1.0 % core ⚠️, wt-3@0.1.757-r2 1.0 % core ⚠️, wt-3@0.1.757-r3 1.7 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.757-r1 359 MiB ⚠️, ref@0.1.757-r2 427 MiB ⚠️, ref@0.1.757-r3 385 MiB ⚠️, ref@0.1.758-r1 380 MiB ⚠️, ref@0.1.758-r2 380 MiB ⚠️, ref@0.1.758-r3 368 MiB ⚠️, size-l@0.1.757-r1 655 MiB ❌, size-l@0.1.757-r2 662 MiB ❌, size-l@0.1.757-r3 531 MiB ⚠️, size-l@0.1.758-r1 562 MiB ⚠️, size-l@0.1.758-r2 575 MiB ⚠️, size-l@0.1.758-r3 559 MiB ⚠️, wt-3@0.1.757-r1 399 MiB ⚠️, wt-3@0.1.757-r2 356 MiB ⚠️, wt-3@0.1.757-r3 391 MiB ⚠️, wt-3@0.1.758-r1 356 MiB ⚠️, wt-3@0.1.758-r2 410 MiB ⚠️, wt-3@0.1.758-r3 350 MiB ⚠️, load-50@0.1.757-r1 427 MiB ⚠️, load-50@0.1.757-r2 408 MiB ⚠️, load-50@0.1.757-r3 384 MiB ⚠️, load-50@0.1.758-r1 357 MiB ⚠️, load-50@0.1.758-r2 353 MiB ⚠️, load-50@0.1.758-r3 435 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.757-r1 1392 MiB ⚠️, size-l@0.1.757-r2 1411 MiB ⚠️, size-l@0.1.757-r3 1403 MiB ⚠️, size-l@0.1.758-r1 1400 MiB ⚠️, size-l@0.1.758-r2 1382 MiB ⚠️, size-l@0.1.758-r3 1394 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 14 of 24 cells: ref@0.1.758-r1 2 ⚠️, ref@0.1.758-r2 2 ⚠️, size-l@0.1.757-r1 12 ❌, size-l@0.1.757-r2 16 ❌, size-l@0.1.757-r3 10 ❌, size-l@0.1.758-r1 13 ❌, size-l@0.1.758-r2 11 ❌, size-l@0.1.758-r3 10 ❌, wt-3@0.1.757-r1 2 ⚠️, wt-3@0.1.757-r2 9 ❌, wt-3@0.1.757-r3 8 ❌, wt-3@0.1.758-r1 4 ❌, wt-3@0.1.758-r2 7 ❌, wt-3@0.1.758-r3 6 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.757-r1: SHA-256 2546→2492 MiB/s, steal 0.1%
- ref@0.1.757-r2: SHA-256 2167→2378 MiB/s, steal 2.3%
- ref@0.1.757-r3: SHA-256 2400→2263 MiB/s, steal 0.1%
- ref@0.1.758-r1: SHA-256 2556→2200 MiB/s, steal 1.6%
- ref@0.1.758-r2: SHA-256 2236→2078 MiB/s, steal 4.6%
- ref@0.1.758-r3: SHA-256 2335→2422 MiB/s, steal 0.1%
- size-l@0.1.757-r1: SHA-256 2405→2518 MiB/s, steal 1.1%
- size-l@0.1.757-r2: SHA-256 2541→2106 MiB/s, steal 11.0%
- size-l@0.1.757-r3: SHA-256 2460→2297 MiB/s, steal 0.1%
- size-l@0.1.758-r1: SHA-256 2489→2412 MiB/s, steal 1.8%
- size-l@0.1.758-r2: SHA-256 2110→2487 MiB/s, steal 1.4%
- size-l@0.1.758-r3: SHA-256 2475→2479 MiB/s, steal 0.1%
- wt-3@0.1.757-r1: SHA-256 2309→2491 MiB/s, steal 0.3%
- wt-3@0.1.757-r2: SHA-256 2121→2262 MiB/s, steal 16.7%
- wt-3@0.1.757-r3: SHA-256 2142→2334 MiB/s, steal 9.1%
- wt-3@0.1.758-r1: SHA-256 2492→2410 MiB/s, steal 0.5%
- wt-3@0.1.758-r2: SHA-256 2380→2157 MiB/s, steal 5.1%
- wt-3@0.1.758-r3: SHA-256 2335→2101 MiB/s, steal 2.5%
- load-50@0.1.757-r1: SHA-256 2269→2553 MiB/s, steal 0.1%
- load-50@0.1.757-r2: SHA-256 2588→2525 MiB/s, steal 0.0%
- load-50@0.1.757-r3: SHA-256 2537→2516 MiB/s, steal 0.0%
- load-50@0.1.758-r1: SHA-256 2094→2222 MiB/s, steal 0.3%
- load-50@0.1.758-r2: SHA-256 2498→2536 MiB/s, steal 0.0%
- load-50@0.1.758-r3: SHA-256 2566→2530 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.757-r1 | ref@0.1.757-r2 | ref@0.1.757-r3 | ref@0.1.758-r1 | ref@0.1.758-r2 | ref@0.1.758-r3 | size-l@0.1.757-r1 | size-l@0.1.757-r2 | size-l@0.1.757-r3 | size-l@0.1.758-r1 | size-l@0.1.758-r2 | size-l@0.1.758-r3 | wt-3@0.1.757-r1 | wt-3@0.1.757-r2 | wt-3@0.1.757-r3 | wt-3@0.1.758-r1 | wt-3@0.1.758-r2 | wt-3@0.1.758-r3 | load-50@0.1.757-r1 | load-50@0.1.757-r2 | load-50@0.1.757-r3 | load-50@0.1.758-r1 | load-50@0.1.758-r2 | load-50@0.1.758-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 49 ms | 66 ms | 57 ms | 46 ms | 93 ms | 52 ms | 62 ms | 160 ms | 51 ms | 81 ms | 76 ms | 51 ms | 64 ms | 175 ms | 142 ms | 57 ms | 113 ms | 94 ms | 72 ms | 52 ms | 42 ms | 73 ms | 48 ms | 45 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 87 ms ⚠️ | 112 ms ⚠️ | 82 ms ⚠️ | 68 ms ✅ | 169 ms ⚠️ | 82 ms ⚠️ | 111 ms ⚠️ | 253 ms ❌ | 78 ms ✅ | 111 ms ⚠️ | 104 ms ⚠️ | 73 ms ✅ | 121 ms ⚠️ | 428 ms ❌ | 266 ms ❌ | 111 ms ⚠️ | 194 ms ⚠️ | 171 ms ⚠️ | 128 ms ⚠️ | 104 ms ⚠️ | 72 ms ✅ | 113 ms ⚠️ | 88 ms ⚠️ | 71 ms ✅ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 66 ms | 93 ms | 76 ms | 59 ms | 142 ms | 64 ms | 106 ms | 291 ms | 77 ms | 152 ms | 121 ms | 85 ms | 85 ms | 258 ms | 203 ms | 84 ms | 158 ms | 146 ms | 93 ms | 66 ms | 58 ms | 98 ms | 68 ms | 58 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 107 ms ⚠️ | 179 ms ⚠️ | 125 ms ⚠️ | 86 ms ⚠️ | 207 ms ❌ | 92 ms ⚠️ | 279 ms ❌ | 706 ms ❌ | 197 ms ⚠️ | 432 ms ❌ | 282 ms ❌ | 213 ms ❌ | 180 ms ⚠️ | 561 ms ❌ | 358 ms ❌ | 135 ms ⚠️ | 278 ms ❌ | 237 ms ❌ | 228 ms ❌ | 145 ms ⚠️ | 81 ms ⚠️ | 209 ms ❌ | 137 ms ⚠️ | 100 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 112 ms | 121 ms | 129 ms | 75 ms | 195 ms | 93 ms | 175 ms | 501 ms | 170 ms | 120 ms | 167 ms | 164 ms | 149 ms | 477 ms | 347 ms | 126 ms | 274 ms | 221 ms | 144 ms | 107 ms | 73 ms | 136 ms | 103 ms | 79 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 118 ms | 123 ms | 141 ms | 76 ms | 202 ms | 96 ms | 190 ms | 563 ms | 193 ms | 122 ms | 182 ms | 187 ms | 155 ms | 502 ms | 384 ms | 140 ms | 352 ms | 236 ms | 149 ms | 108 ms | 73 ms | 142 ms | 106 ms | 81 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 111 ms | 232 ms | 126 ms | 100 ms | 212 ms | 99 ms | 308 ms | 774 ms | 221 ms | 487 ms | 351 ms | 229 ms | 216 ms | 653 ms | 389 ms | 188 ms | 315 ms | 268 ms | 230 ms | 157 ms | 84 ms | 286 ms | 143 ms | 115 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 112 ms | 250 ms | 126 ms | 105 ms | 213 ms | 100 ms | 313 ms | 792 ms | 229 ms | 502 ms | 371 ms | 233 ms | 219 ms | 728 ms | 392 ms | 235 ms | 361 ms | 298 ms | 231 ms | 158 ms | 85 ms | 314 ms | 144 ms | 121 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 4 ms | 9 ms | 27 ms | 10 ms | 3 ms | 42 ms | 70 ms | 31 ms | 46 ms | 4 ms | 3 ms | 12 ms | 297 ms | 38 ms | 3 ms | 19 ms | 23 ms | 7 ms | 4 ms | 2 ms | 10 ms | 1 ms | 1 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 4 ms | 9 ms | 27 ms | 10 ms | 3 ms | 42 ms | 70 ms | 31 ms | 46 ms | 4 ms | 3 ms | 12 ms | 297 ms | 38 ms | 3 ms | 19 ms | 23 ms | 7 ms | 4 ms | 2 ms | 10 ms | 1 ms | 1 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 88 ms ✅ | 119 ms ✅ | 100 ms ✅ | 186 ms ✅ | 187 ms ✅ | 98 ms ✅ | 243 ms ✅ | 671 ms ✅ | 201 ms ✅ | 322 ms ✅ | 321 ms ✅ | 217 ms ✅ | 108 ms ✅ | 446 ms ✅ | 383 ms ✅ | 135 ms ✅ | 92 ms ✅ | 231 ms ✅ | 148 ms ✅ | 104 ms ✅ | 91 ms ✅ | 161 ms ✅ | 125 ms ✅ | 90 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 90 ms ✅ | 111 ms ✅ | 124 ms ✅ | 326 ms ✅ | 233 ms ✅ | 119 ms ✅ | 285 ms ✅ | 461 ms ✅ | 272 ms ✅ | 257 ms ✅ | 236 ms ✅ | 209 ms ✅ | 152 ms ✅ | 367 ms ✅ | 257 ms ✅ | 171 ms ✅ | 398 ms ✅ | 224 ms ✅ | 91 ms ✅ | 93 ms ✅ | 125 ms ✅ | 147 ms ✅ | 92 ms ✅ | 115 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 132 ms ✅ | 218 ms ✅ | 191 ms ✅ | 125 ms ✅ | 300 ms ⚠️ | 166 ms ✅ | 226 ms ✅ | 693 ms ⚠️ | 210 ms ✅ | 357 ms ⚠️ | 293 ms ✅ | 182 ms ✅ | 239 ms ✅ | 546 ms ⚠️ | 492 ms ⚠️ | 201 ms ✅ | 402 ms ⚠️ | 304 ms ⚠️ | 260 ms ✅ | 180 ms ✅ | 113 ms ✅ | 249 ms ✅ | 169 ms ✅ | 130 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 140 ms ✅ | 215 ms ✅ | 169 ms ✅ | 119 ms ✅ | 278 ms ✅ | 167 ms ✅ | 225 ms ✅ | 660 ms ⚠️ | 188 ms ✅ | 326 ms ⚠️ | 282 ms ✅ | 188 ms ✅ | 215 ms ✅ | 471 ms ⚠️ | 464 ms ⚠️ | 176 ms ✅ | 363 ms ⚠️ | 355 ms ⚠️ | 248 ms ✅ | 138 ms ✅ | 112 ms ✅ | 278 ms ✅ | 175 ms ✅ | 127 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 468 ms ✅ | 753 ms ✅ | 387 ms ✅ | 381 ms ✅ | 618 ms ✅ | 298 ms ✅ | 387 ms ✅ | 606 ms ✅ | 372 ms ✅ | 399 ms ✅ | 494 ms ✅ | 302 ms ✅ | 395 ms ✅ | 704 ms ✅ | 1171 ms ✅ | 595 ms ✅ | 481 ms ✅ | 667 ms ✅ | 470 ms ✅ | 387 ms ✅ | 306 ms ✅ | 758 ms ✅ | 304 ms ✅ | 391 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 307 ms ✅ | 526 ms ✅ | 628 ms ✅ | 431 ms ✅ | 303 ms ✅ | 501 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.12 x ✅ | 0.89 x ✅ | 1.26 x ✅ | 1.18 x ✅ | 1.23 x ✅ | 1.32 x ⚠️ | 1.59 x ⚠️ | 2.07 x ❌ | 1.20 x ✅ | 1.62 x ⚠️ | 1.36 x ⚠️ | 1.17 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1.50 x ⚠️ | 1.34 x ⚠️ | 1.37 x ⚠️ | 1.55 x ⚠️ | 1.69 x ⚠️ | 1.50 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 39 s | 59 s | 46 s | 38 s | 71 s | 40 s | 225 s | 285 s | 156 s | 212 s | 189 s | 146 s | 44 s | 82 s | 108 s | 53 s | 45 s | 62 s | 69 s | 53 s | 50 s | 89 s | 63 s | 54 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1142 ms ✅ | 1237 ms ✅ | 1156 ms ✅ | 1137 ms ✅ | 1325 ms ✅ | 1138 ms ✅ | 1332 ms ✅ | 3104 ms ⚠️ | 1267 ms ✅ | 1462 ms ✅ | 1361 ms ✅ | 1267 ms ✅ | 1202 ms ✅ | 2073 ms ✅ | 2559 ms ✅ | 1174 ms ✅ | 2002 ms ✅ | 1326 ms ✅ | 1219 ms ✅ | 1181 ms ✅ | 1128 ms ✅ | 1287 ms ✅ | 1180 ms ✅ | 1152 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1023 ms ✅ | 1623 ms ✅ | 1592 ms ✅ | 1461 ms ✅ | 1761 ms ✅ | 1470 ms ✅ | 2258 ms ✅ | 4563 ms ⚠️ | 1608 ms ✅ | 2438 ms ✅ | 1821 ms ✅ | 1644 ms ✅ | 1548 ms ✅ | 2303 ms ✅ | 2121 ms ✅ | 1585 ms ✅ | 1911 ms ✅ | 1754 ms ✅ | 1623 ms ✅ | 1555 ms ✅ | 1505 ms ✅ | 2222 ms ✅ | 1596 ms ✅ | 1501 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4076 ms ✅ | 5764 ms ✅ | 3511 ms ✅ | 3455 ms ✅ | 6415 ms ✅ | 4153 ms ✅ | 6571 ms ✅ | 11993 ms ⚠️ | 4636 ms ✅ | 6067 ms ✅ | 5298 ms ✅ | 4759 ms ✅ | 5168 ms ✅ | 13658 ms ⚠️ | 10252 ms ⚠️ | 5148 ms ✅ | 7552 ms ✅ | 7477 ms ✅ | 6324 ms ✅ | 4576 ms ✅ | 4040 ms ✅ | 6740 ms ✅ | 5185 ms ✅ | 4510 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 39 s ✅ | 49 s ✅ | 45 s ✅ | 63 s ✅ | 76 s ✅ | 40 s ✅ | 173 s ✅ | late ❌ | 166 s ✅ | 173 s ✅ | 245 s ⚠️ | 168 s ✅ | 158 s ✅ | late ❌ | 203 s ⚠️ | 139 s ✅ | 224 s ⚠️ | 185 s ⚠️ | 85 s ✅ | 87 s ✅ | 78 s ✅ | 98 s ✅ | 78 s ✅ | 87 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 1.6 % core ⚠️ | 0.4 % core ✅ | 1.0 % core ⚠️ | 0.7 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 1.0 % core ⚠️ | 1.7 % core ⚠️ | 0.4 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.7 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 359 MiB ⚠️ | 427 MiB ⚠️ | 385 MiB ⚠️ | 380 MiB ⚠️ | 380 MiB ⚠️ | 368 MiB ⚠️ | 655 MiB ❌ | 662 MiB ❌ | 531 MiB ⚠️ | 562 MiB ⚠️ | 575 MiB ⚠️ | 559 MiB ⚠️ | 399 MiB ⚠️ | 356 MiB ⚠️ | 391 MiB ⚠️ | 356 MiB ⚠️ | 410 MiB ⚠️ | 350 MiB ⚠️ | 427 MiB ⚠️ | 408 MiB ⚠️ | 384 MiB ⚠️ | 357 MiB ⚠️ | 353 MiB ⚠️ | 435 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1036 MiB ✅ | 1064 MiB ✅ | 1072 MiB ✅ | 1057 MiB ✅ | 1030 MiB ✅ | 1045 MiB ✅ | 1392 MiB ⚠️ | 1411 MiB ⚠️ | 1403 MiB ⚠️ | 1400 MiB ⚠️ | 1382 MiB ⚠️ | 1394 MiB ⚠️ | 726 MiB ✅ | 704 MiB ✅ | 695 MiB ✅ | 670 MiB ✅ | 697 MiB ✅ | 719 MiB ✅ | 1061 MiB ✅ | 1049 MiB ✅ | 1068 MiB ✅ | 1031 MiB ✅ | 1104 MiB ✅ | 1084 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 1.4 s | 1.0 s | 1.0 s | 1.9 s | 0.9 s | 2.5 s | 7.0 s | 2.1 s | 2.8 s | 3.5 s | 2.1 s | 0.4 s | 1.2 s | 0.9 s | 0.3 s | 0.7 s | 0.5 s | 1.2 s | 0.9 s | 0.7 s | 1.3 s | 0.8 s | 0.7 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.9 s | 1.4 s | 0.9 s | 0.9 s | 2.1 s | 0.9 s | 4.1 s | 14 s | 2.7 s | 4.7 s | 5.9 s | 3.1 s | 3.0 s | 10.0 s | 6.6 s | 3.1 s | 5.3 s | 4.6 s | 1.2 s | 0.9 s | 0.6 s | 1.3 s | 0.8 s | 0.7 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 154 MiB | 151 MiB | 153 MiB | 154 MiB | 151 MiB | 151 MiB | 276 MiB | 262 MiB | 261 MiB | 266 MiB | 208 MiB | 340 MiB | 196 MiB | 169 MiB | 190 MiB | 186 MiB | 195 MiB | 181 MiB | 156 MiB | 155 MiB | 154 MiB | 151 MiB | 151 MiB | 155 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 2 ⚠️ | 2 ⚠️ | 0 ✅ | 12 ❌ | 16 ❌ | 10 ❌ | 13 ❌ | 11 ❌ | 10 ❌ | 2 ⚠️ | 9 ❌ | 8 ❌ | 4 ❌ | 7 ❌ | 6 ❌ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 19 MiB | 19 MiB | 22 MiB | 20 MiB | 18 MiB | 56 MiB | 55 MiB | 63 MiB | 57 MiB | 57 MiB | 63 MiB | 40 MiB | 35 MiB | 35 MiB | 37 MiB | 39 MiB | 39 MiB | 20 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 16310 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 1 ms | 0 ms | 1 ms | 0 ms | 1 ms | 5 ms | 1 ms | 2 ms | 1 ms | 0 ms | 64 ms | 155 ms | 146 ms | 52 ms | 49 ms | 69 ms | 4 ms | 1 ms | 0 ms | 1 ms | 0 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.3 s | 2.2 s | 1.5 s | 1.6 s | 4.6 s | 1.3 s | 7.7 s | 24 s | 4.4 s | 8.6 s | 9.1 s | 4.6 s | 4.5 s | 17 s | 13 s | 4.8 s | 8.1 s | 7.8 s | 2.0 s | 1.6 s | 1.2 s | 2.5 s | 1.6 s | 1.4 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.3 s | 0.3 s | 0.6 s | 0.4 s | 0.3 s | 0.5 s | 1.2 s | 0.5 s | 0.6 s | 0.5 s | 0.6 s | 0.3 s | 0.7 s | 0.5 s | 0.3 s | 0.3 s | 0.4 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 148 MiB | 136 MiB | 125 MiB | 151 MiB | 135 MiB | 136 MiB | 221 MiB | 248 MiB | 238 MiB | 228 MiB | 246 MiB | 230 MiB | 129 MiB | 149 MiB | 151 MiB | 131 MiB | 145 MiB | 138 MiB | 111 MiB | 146 MiB | 155 MiB | 132 MiB | 129 MiB | 127 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | 328 ms | 315 ms | n/a | 1494 ms | 1940 ms | 1366 ms | 1736 ms | 2076 ms | 1423 ms | 276 ms | 1543 ms | 458 ms | 315 ms | 706 ms | 448 ms | n/a | n/a | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0.6 s | 0.6 s | 0 s | 4.6 s | 9.1 s | 4.2 s | 5.2 s | 6.1 s | 4.1 s | 0.6 s | 4.9 s | 2.8 s | 1.2 s | 2.8 s | 2.2 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s |
