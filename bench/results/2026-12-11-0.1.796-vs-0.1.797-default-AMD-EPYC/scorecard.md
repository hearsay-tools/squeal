# Squeal performance scorecard

Squeal 0.1.796 vs 0.1.797 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1998 MiB/s · 2026-12-11T14:36:38.222Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 77 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 71 | 92 | 85 | 83 | 55 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.796-r1 | 500 | 3 | 0% | 0 | ✅ | 89 | 88 | 100 | 100 | 83 | 75 |
| wt-3@0.1.796-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.796-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.797-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.797-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.797-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-6@0.1.796-r1 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.796-r2 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.796-r3 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.797-r1 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.797-r2 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.797-r3 | 500 | 6 | 0% | 0 | ✅ | 83 | 75 | 100 | 90 | 100 | 50 |
| stress@0.1.796-r1 | 500 | 6 | 100% | 0 | ✅ | 65 | 50 | 75 | 50 | 100 | 50 |
| stress@0.1.796-r2 | 500 | 6 | 100% | 0 | ✅ | 68 | 63 | 75 | 50 | 100 | 50 |
| stress@0.1.796-r3 | 500 | 6 | 100% | 0 | ✅ | 64 | 63 | 63 | 60 | 83 | 50 |
| stress@0.1.797-r1 | 500 | 6 | 100% | 0 | ✅ | 63 | 50 | 75 | 40 | 100 | 50 |
| stress@0.1.797-r2 | 500 | 6 | 100% | 0 | ✅ | 58 | 50 | 50 | 40 | 100 | 50 |
| stress@0.1.797-r3 | 500 | 6 | 100% | 0 | ✅ | 66 | 63 | 75 | 60 | 83 | 50 |
| store-7g-wt3@0.1.796-r1 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.796-r2 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.796-r3 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.797-r1 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.797-r2 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.797-r3 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |

## 0.1.796 compared with 0.1.797 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.796 | 3 | ✅ | 86 (82–89) |  |  |  |  |  |  |
| wt-3 | 0.1.797 | 3 | ✅ | 87 (87–87) | +1 noise | -4 | +0 | +0 | +0 | +8 |
| wt-6 | 0.1.796 | 3 | ✅ | 80 (80–80) |  |  |  |  |  |  |
| wt-6 | 0.1.797 | 3 | ✅ | 81 (80–83) | +1 noise | +0 | +0 | +0 | +6 | +0 |
| stress | 0.1.796 | 3 | ✅ | 65 (64–68) |  |  |  |  |  |  |
| stress | 0.1.797 | 3 | ✅ | 62 (58–66) | -3 noise | -4 | -4 | -7 | +0 | +0 |
| store-7g-wt3 | 0.1.796 | 3 | ✅ | 78 (78–78) |  |  |  |  |  |  |
| store-7g-wt3 | 0.1.797 | 3 | ✅ | 78 (78–78) | +0 noise | +0 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.796 | 0.1.797 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 48 ms (46–52) | 52 ms (47–56) | +7% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 84 ms (78–89) | 90 ms (84–102) | +7% noise |
| wt-3 | Hook after each batch of tool calls (median) | 62 ms (58–66) | 68 ms (63–74) | +10% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 106 ms (96–121) | 121 ms (114–129) | +15% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 109 ms (90–125) | 119 ms (106–139) | +10% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 126 ms (115–141) | 135 ms (127–141) | +8% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 5.7 ms (3–11) | 23 ms (12–37) | +300% |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 107 ms (93–126) | 112 ms (90–125) | +5% noise |
| wt-3 | `squeal status` (slowest 5%) | 143 ms (139–147) | 157 ms (148–167) | +10% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1150 ms (1139–1171) | 1166 ms (1150–1184) | +1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.5) | 0.4 % core (0.4–0.5) | -7% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.2 s | 0.2 s | +3% noise |
| wt-3 | Daemon memory, peak | 343 MiB (321–383) | 342 MiB (320–377) | -0% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 627 MiB (622–630) | 643 MiB (628–654) | +3% noise |
| wt-3 | Store process memory, peak | 195 MiB (188–205) | 186 MiB (177–193) | -5% noise |
| wt-3 | Store writes that held the lock over 250 ms | 3 (2–4) | 3 | +0% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 295 ms (255–343) | 271 ms (259–282) | -8% noise |
| wt-3 | Logged lock holds, total | 0.8 s (0.5–1.2) | 0.8 s | -5% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -9% noise |
| wt-3 | `squeal impact` memory, peak | 132 MiB (122–142) | 114 MiB (95–142) | -14% noise |
| wt-6 | Hook before each tool call (median) | 59 ms (52–63) | 52 ms (49–54) | -12% noise |
| wt-6 | Hook before each tool call (slowest 5%) | 113 ms (99–123) | 101 ms (91–109) | -11% noise |
| wt-6 | Hook after each batch of tool calls (median) | 79 ms (71–83) | 73 ms (67–78) | -8% noise |
| wt-6 | Hook after each batch of tool calls (slowest 5%) | 140 ms (130–154) | 136 ms (117–157) | -3% noise |
| wt-6 | Hook before each tool call (slowest 1%) | 152 ms (117–194) | 128 ms (115–137) | -16% noise |
| wt-6 | Hook after each batch of tool calls (slowest 1%) | 160 ms (152–176) | 167 ms (145–192) | +4% noise |
| wt-6 | Hook write wait for the daemon main thread (longest) | 17 ms (12–20) | 11 ms (6–14) | -37% noise |
| wt-6 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-6 | Hook at session start (slowest) | 154 ms (134–174) | 216 ms (99–440) | +40% noise |
| wt-6 | `squeal status` (slowest 5%) | 225 ms (164–277) | 194 ms (166–250) | -14% noise |
| wt-6 | Edit that breaks a test until the agent is told (median) | 1190 ms (1173–1201) | 1173 ms (1154–1187) | -1% noise |
| wt-6 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-6 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.5–0.6) | 0.4 % core (0.3–0.5) | -35% |
| wt-6 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.4) | 0.3 s (0.2–0.4) | +6% noise |
| wt-6 | Daemon memory, peak | 359 MiB (332–375) | 337 MiB (297–372) | -6% noise |
| wt-6 | Daemon with its test runs, memory per worktree, peak | 571 MiB (558–581) | 568 MiB (555–587) | -1% noise |
| wt-6 | Store process memory, peak | 237 MiB (218–265) | 264 MiB (235–285) | +12% noise |
| wt-6 | Store writes that held the lock over 250 ms | 11 (10–12) | 10 (9–13) | -6% noise |
| wt-6 | Longest logged lock hold (only holds over 250 ms are logged) | 379 ms (334–432) | 495 ms (279–886) | +31% noise |
| wt-6 | Logged lock holds, total | 3.4 s (2.8–3.7) | 3.5 s (2.4–5.5) | +5% noise |
| wt-6 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.3 s (0.2–0.4) | +35% noise |
| wt-6 | `squeal impact` memory, peak | 110 MiB (89–141) | 146 MiB (144–149) | +33% |
| stress | Hook before each tool call (median) | 115 ms (108–122) | 124 ms (101–145) | +7% noise |
| stress | Hook before each tool call (slowest 5%) | 205 ms (185–246) | 220 ms (193–235) | +7% noise |
| stress | Hook after each batch of tool calls (median) | 140 ms (134–144) | 157 ms (129–185) | +12% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 242 ms (229–262) | 261 ms (208–302) | +8% noise |
| stress | Hook before each tool call (slowest 1%) | 267 ms (211–357) | 254 ms (217–278) | -5% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 317 ms (281–352) | 356 ms (275–407) | +12% noise |
| stress | Hook write wait for the daemon main thread (longest) | 33 ms (17–43) | 36 ms (13–56) | +9% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| stress | Hook at session start (slowest) | 385 ms (287–487) | 339 ms (267–403) | -12% noise |
| stress | `squeal status` (slowest 5%) | 353 ms (339–379) | 396 ms (308–445) | +12% noise |
| stress | Edit that breaks a test until the agent is told (median) | 4444 ms (4199–4845) | 4368 ms (3597–5123) | -2% noise |
| stress | Edits with a verdict within the 60 s agents wait | 99 % (99–100) | 99 % (98–100) | -1% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core | 0.5 % core (0.4–0.6) | -9% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (0.8–1.2) | 0.7 s (0.5–1.0) | -25% noise |
| stress | Daemon memory, peak | 295 MiB (285–301) | 289 MiB (278–306) | -2% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 611 MiB (583–639) | 649 MiB (634–662) | +6% noise |
| stress | Store process memory, peak | 241 MiB (209–282) | 224 MiB (205–255) | -7% noise |
| stress | Store writes that held the lock over 250 ms | 5 (4–7) | 7 (6–8) | +40% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 387 ms (274–500) | 403 ms (316–463) | +4% noise |
| stress | Logged lock holds, total | 1.5 s (1.0–2.1) | 2.1 s (1.9–2.3) | +38% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 1.0 s (0.9–1.1) | 0.6 s (0.3–0.8) | -35% |
| stress | `squeal impact` memory, peak | 144 MiB (140–147) | 149 MiB (148–150) | +4% |
| store-7g-wt3 | Hook before each tool call (median) | 49 ms (47–50) | 48 ms (47–50) | -0% noise |
| store-7g-wt3 | Hook before each tool call (slowest 5%) | 89 ms (85–95) | 99 ms (87–107) | +11% noise |
| store-7g-wt3 | Hook after each batch of tool calls (median) | 66 ms (64–70) | 69 ms (68–70) | +4% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 5%) | 124 ms (119–132) | 123 ms (112–140) | -0% noise |
| store-7g-wt3 | Hook before each tool call (slowest 1%) | 122 ms (102–149) | 164 ms (104–223) | +35% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 1%) | 197 ms (139–250) | 176 ms (141–195) | -11% noise |
| store-7g-wt3 | Hook write wait for the daemon main thread (longest) | 18 ms (8–25) | 12 ms (6–17) | -31% noise |
| store-7g-wt3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| store-7g-wt3 | Hook at session start (slowest) | 103 ms (92–116) | 114 ms (104–125) | +10% noise |
| store-7g-wt3 | `squeal status` (slowest 5%) | 155 ms (147–160) | 203 ms (149–260) | +31% noise |
| store-7g-wt3 | Edit that breaks a test until the agent is told (median) | 1153 ms (1145–1163) | 1155 ms (1146–1161) | +0% noise |
| store-7g-wt3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| store-7g-wt3 | CPU with no edits: the busiest daemon, plus the store process | 1.3 % core (1.2–1.4) | 1.5 % core (1.1–1.9) | +12% noise |
| store-7g-wt3 | CPU per edit: daemons with their test runs, plus the store process | 0.2 s (0.2–0.3) | 0.3 s (0.2–0.3) | +11% noise |
| store-7g-wt3 | Daemon memory, peak | 371 MiB (360–383) | 346 MiB (331–355) | -7% |
| store-7g-wt3 | Daemon with its test runs, memory per worktree, peak | 634 MiB (622–640) | 665 MiB (649–682) | +5% |
| store-7g-wt3 | Store process memory, peak | 184 MiB (177–190) | 178 MiB (168–186) | -3% noise |
| store-7g-wt3 | Store writes that held the lock over 250 ms | 6.7 (6–7) | 6.3 (6–7) | -5% noise |
| store-7g-wt3 | Longest logged lock hold (only holds over 250 ms are logged) | 617 ms (561–705) | 876 ms (536–1060) | +42% noise |
| store-7g-wt3 | Logged lock holds, total | 3.5 s (3.4–3.7) | 3.6 s (3.3–3.8) | +3% noise |
| store-7g-wt3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.4) | 0.2 s | -31% |
| store-7g-wt3 | `squeal impact` memory, peak | 141 MiB (132–147) | 111 MiB (96–137) | -21% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 23 of 24 cells: wt-3@0.1.796-r2 86 ms ⚠️, wt-3@0.1.796-r3 89 ms ⚠️, wt-3@0.1.797-r1 102 ms ⚠️, wt-3@0.1.797-r2 84 ms ⚠️, wt-3@0.1.797-r3 84 ms ⚠️, wt-6@0.1.796-r1 123 ms ⚠️, wt-6@0.1.796-r2 118 ms ⚠️, wt-6@0.1.796-r3 99 ms ⚠️, wt-6@0.1.797-r1 91 ms ⚠️, wt-6@0.1.797-r2 102 ms ⚠️, wt-6@0.1.797-r3 109 ms ⚠️, stress@0.1.796-r1 246 ms ❌, stress@0.1.796-r2 186 ms ⚠️, stress@0.1.796-r3 185 ms ⚠️, stress@0.1.797-r1 235 ms ❌, stress@0.1.797-r2 233 ms ❌, stress@0.1.797-r3 193 ms ⚠️, store-7g-wt3@0.1.796-r1 85 ms ⚠️, store-7g-wt3@0.1.796-r2 95 ms ⚠️, store-7g-wt3@0.1.796-r3 89 ms ⚠️, store-7g-wt3@0.1.797-r1 87 ms ⚠️, store-7g-wt3@0.1.797-r2 103 ms ⚠️, store-7g-wt3@0.1.797-r3 107 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: wt-3@0.1.796-r1 96 ms ⚠️, wt-3@0.1.796-r2 100 ms ⚠️, wt-3@0.1.796-r3 121 ms ⚠️, wt-3@0.1.797-r1 129 ms ⚠️, wt-3@0.1.797-r2 114 ms ⚠️, wt-3@0.1.797-r3 120 ms ⚠️, wt-6@0.1.796-r1 154 ms ⚠️, wt-6@0.1.796-r2 137 ms ⚠️, wt-6@0.1.796-r3 130 ms ⚠️, wt-6@0.1.797-r1 117 ms ⚠️, wt-6@0.1.797-r2 157 ms ⚠️, wt-6@0.1.797-r3 134 ms ⚠️, stress@0.1.796-r1 262 ms ❌, stress@0.1.796-r2 235 ms ❌, stress@0.1.796-r3 229 ms ❌, stress@0.1.797-r1 273 ms ❌, stress@0.1.797-r2 302 ms ❌, stress@0.1.797-r3 208 ms ❌, store-7g-wt3@0.1.796-r1 119 ms ⚠️, store-7g-wt3@0.1.796-r2 132 ms ⚠️, store-7g-wt3@0.1.796-r3 121 ms ⚠️, store-7g-wt3@0.1.797-r1 112 ms ⚠️, store-7g-wt3@0.1.797-r2 118 ms ⚠️, store-7g-wt3@0.1.797-r3 140 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 6 of 24 cells: stress@0.1.796-r1 342 ms ⚠️, stress@0.1.796-r2 379 ms ⚠️, stress@0.1.796-r3 339 ms ⚠️, stress@0.1.797-r1 434 ms ⚠️, stress@0.1.797-r2 445 ms ⚠️, stress@0.1.797-r3 308 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 6 of 24 cells: stress@0.1.796-r1 327 ms ⚠️, stress@0.1.796-r2 350 ms ⚠️, stress@0.1.796-r3 350 ms ⚠️, stress@0.1.797-r1 387 ms ⚠️, stress@0.1.797-r2 433 ms ⚠️, stress@0.1.797-r3 323 ms ⚠️
- **Commands · `squeal start` in the main worktree** (healthy ≤ 2000 ms): 2 of 24 cells: stress@0.1.796-r3 2165 ms ⚠️, stress@0.1.797-r2 2325 ms ⚠️
- **Commands · `squeal start` in another worktree on the shared store** (healthy ≤ 2000 ms): 1 of 24 cells: stress@0.1.797-r2 2397 ms ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 6 of 24 cells: stress@0.1.796-r1 4845 ms ⚠️, stress@0.1.796-r2 4287 ms ⚠️, stress@0.1.796-r3 4199 ms ⚠️, stress@0.1.797-r1 4385 ms ⚠️, stress@0.1.797-r2 5123 ms ⚠️, stress@0.1.797-r3 3597 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 4 of 24 cells: stress@0.1.796-r1 3736 ms ⚠️, stress@0.1.796-r2 3723 ms ⚠️, stress@0.1.797-r1 3828 ms ⚠️, stress@0.1.797-r2 4025 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 6 of 24 cells: stress@0.1.796-r1 28138 ms ⚠️, stress@0.1.796-r2 26001 ms ⚠️, stress@0.1.796-r3 25062 ms ⚠️, stress@0.1.797-r1 31210 ms ❌, stress@0.1.797-r2 38426 ms ❌, stress@0.1.797-r3 23997 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 12 of 24 cells: wt-6@0.1.796-r1 241 s ⚠️, wt-6@0.1.796-r2 222 s ⚠️, wt-6@0.1.796-r3 210 s ⚠️, wt-6@0.1.797-r1 227 s ⚠️, wt-6@0.1.797-r2 249 s ⚠️, wt-6@0.1.797-r3 214 s ⚠️, stress@0.1.796-r1 late ❌, stress@0.1.796-r2 late ❌, stress@0.1.796-r3 late ❌, stress@0.1.797-r1 late ❌, stress@0.1.797-r2 late ❌, stress@0.1.797-r3 late ❌
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 6 of 24 cells: store-7g-wt3@0.1.796-r1 1.3 % core ⚠️, store-7g-wt3@0.1.796-r2 1.4 % core ⚠️, store-7g-wt3@0.1.796-r3 1.2 % core ⚠️, store-7g-wt3@0.1.797-r1 1.9 % core ⚠️, store-7g-wt3@0.1.797-r2 1.3 % core ⚠️, store-7g-wt3@0.1.797-r3 1.1 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 19 of 24 cells: wt-3@0.1.796-r1 326 MiB ⚠️, wt-3@0.1.796-r2 321 MiB ⚠️, wt-3@0.1.796-r3 383 MiB ⚠️, wt-3@0.1.797-r1 377 MiB ⚠️, wt-3@0.1.797-r2 330 MiB ⚠️, wt-3@0.1.797-r3 320 MiB ⚠️, wt-6@0.1.796-r1 375 MiB ⚠️, wt-6@0.1.796-r2 332 MiB ⚠️, wt-6@0.1.796-r3 369 MiB ⚠️, wt-6@0.1.797-r1 342 MiB ⚠️, wt-6@0.1.797-r2 372 MiB ⚠️, stress@0.1.796-r3 301 MiB ⚠️, stress@0.1.797-r3 306 MiB ⚠️, store-7g-wt3@0.1.796-r1 369 MiB ⚠️, store-7g-wt3@0.1.796-r2 360 MiB ⚠️, store-7g-wt3@0.1.796-r3 383 MiB ⚠️, store-7g-wt3@0.1.797-r1 350 MiB ⚠️, store-7g-wt3@0.1.797-r2 331 MiB ⚠️, store-7g-wt3@0.1.797-r3 355 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 24 of 24 cells: wt-3@0.1.796-r1 2 ⚠️, wt-3@0.1.796-r2 4 ❌, wt-3@0.1.796-r3 3 ⚠️, wt-3@0.1.797-r1 3 ⚠️, wt-3@0.1.797-r2 3 ⚠️, wt-3@0.1.797-r3 3 ⚠️, wt-6@0.1.796-r1 11 ❌, wt-6@0.1.796-r2 12 ❌, wt-6@0.1.796-r3 10 ❌, wt-6@0.1.797-r1 9 ❌, wt-6@0.1.797-r2 13 ❌, wt-6@0.1.797-r3 9 ❌, stress@0.1.796-r1 7 ❌, stress@0.1.796-r2 4 ❌, stress@0.1.796-r3 4 ❌, stress@0.1.797-r1 8 ❌, stress@0.1.797-r2 7 ❌, stress@0.1.797-r3 6 ❌, store-7g-wt3@0.1.796-r1 7 ❌, store-7g-wt3@0.1.796-r2 6 ❌, store-7g-wt3@0.1.796-r3 7 ❌, store-7g-wt3@0.1.797-r1 6 ❌, store-7g-wt3@0.1.797-r2 6 ❌, store-7g-wt3@0.1.797-r3 7 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.796-r1: SHA-256 1995→1871 MiB/s, steal 0.0%
- wt-3@0.1.796-r2: SHA-256 1970→2007 MiB/s, steal 0.0%
- wt-3@0.1.796-r3: SHA-256 1952→1859 MiB/s, steal 0.0%
- wt-3@0.1.797-r1: SHA-256 1909→2054 MiB/s, steal 0.0%
- wt-3@0.1.797-r2: SHA-256 2052→1968 MiB/s, steal 0.0%
- wt-3@0.1.797-r3: SHA-256 1868→2049 MiB/s, steal 0.0%
- wt-6@0.1.796-r1: SHA-256 2057→1919 MiB/s, steal 0.0%
- wt-6@0.1.796-r2: SHA-256 2003→2033 MiB/s, steal 0.0%
- wt-6@0.1.796-r3: SHA-256 2011→2022 MiB/s, steal 0.0%
- wt-6@0.1.797-r1: SHA-256 2017→2047 MiB/s, steal 0.0%
- wt-6@0.1.797-r2: SHA-256 2035→1838 MiB/s, steal 0.1%
- wt-6@0.1.797-r3: SHA-256 1813→1958 MiB/s, steal 0.0%
- stress@0.1.796-r1: SHA-256 2014→1602 MiB/s, steal 0.0%
- stress@0.1.796-r2: SHA-256 1892→1920 MiB/s, steal 0.0%
- stress@0.1.796-r3: SHA-256 1918→1944 MiB/s, steal 0.0%
- stress@0.1.797-r1: SHA-256 1662→1584 MiB/s, steal 0.0%
- stress@0.1.797-r2: SHA-256 1649→1733 MiB/s, steal 0.0%
- stress@0.1.797-r3: SHA-256 1975→2047 MiB/s, steal 0.0%
- store-7g-wt3@0.1.796-r1: SHA-256 2044→1976 MiB/s, steal 0.0%
- store-7g-wt3@0.1.796-r2: SHA-256 1991→2017 MiB/s, steal 0.0%
- store-7g-wt3@0.1.796-r3: SHA-256 2035→2017 MiB/s, steal 0.0%
- store-7g-wt3@0.1.797-r1: SHA-256 2049→2037 MiB/s, steal 0.0%
- store-7g-wt3@0.1.797-r2: SHA-256 2027→2056 MiB/s, steal 0.0%
- store-7g-wt3@0.1.797-r3: SHA-256 2061→2037 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.796-r1 | wt-3@0.1.796-r2 | wt-3@0.1.796-r3 | wt-3@0.1.797-r1 | wt-3@0.1.797-r2 | wt-3@0.1.797-r3 | wt-6@0.1.796-r1 | wt-6@0.1.796-r2 | wt-6@0.1.796-r3 | wt-6@0.1.797-r1 | wt-6@0.1.797-r2 | wt-6@0.1.797-r3 | stress@0.1.796-r1 | stress@0.1.796-r2 | stress@0.1.796-r3 | stress@0.1.797-r1 | stress@0.1.797-r2 | stress@0.1.797-r3 | store-7g-wt3@0.1.796-r1 | store-7g-wt3@0.1.796-r2 | store-7g-wt3@0.1.796-r3 | store-7g-wt3@0.1.797-r1 | store-7g-wt3@0.1.797-r2 | store-7g-wt3@0.1.797-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 46 ms | 47 ms | 52 ms | 56 ms | 47 ms | 52 ms | 63 ms | 63 ms | 52 ms | 49 ms | 54 ms | 54 ms | 122 ms | 116 ms | 108 ms | 126 ms | 145 ms | 101 ms | 48 ms | 50 ms | 47 ms | 47 ms | 50 ms | 48 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 78 ms ✅ | 86 ms ⚠️ | 89 ms ⚠️ | 102 ms ⚠️ | 84 ms ⚠️ | 84 ms ⚠️ | 123 ms ⚠️ | 118 ms ⚠️ | 99 ms ⚠️ | 91 ms ⚠️ | 102 ms ⚠️ | 109 ms ⚠️ | 246 ms ❌ | 186 ms ⚠️ | 185 ms ⚠️ | 235 ms ❌ | 233 ms ❌ | 193 ms ⚠️ | 85 ms ⚠️ | 95 ms ⚠️ | 89 ms ⚠️ | 87 ms ⚠️ | 103 ms ⚠️ | 107 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 58 ms | 62 ms | 66 ms | 74 ms | 63 ms | 66 ms | 82 ms | 83 ms | 71 ms | 67 ms | 78 ms | 74 ms | 144 ms | 142 ms | 134 ms | 156 ms | 185 ms | 129 ms | 64 ms | 70 ms | 65 ms | 69 ms | 70 ms | 68 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 96 ms ⚠️ | 100 ms ⚠️ | 121 ms ⚠️ | 129 ms ⚠️ | 114 ms ⚠️ | 120 ms ⚠️ | 154 ms ⚠️ | 137 ms ⚠️ | 130 ms ⚠️ | 117 ms ⚠️ | 157 ms ⚠️ | 134 ms ⚠️ | 262 ms ❌ | 235 ms ❌ | 229 ms ❌ | 273 ms ❌ | 302 ms ❌ | 208 ms ❌ | 119 ms ⚠️ | 132 ms ⚠️ | 121 ms ⚠️ | 112 ms ⚠️ | 118 ms ⚠️ | 140 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 90 ms | 112 ms | 125 ms | 139 ms | 113 ms | 106 ms | 194 ms | 146 ms | 117 ms | 115 ms | 132 ms | 137 ms | 357 ms | 233 ms | 211 ms | 278 ms | 267 ms | 217 ms | 102 ms | 149 ms | 113 ms | 104 ms | 223 ms | 167 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 95 ms | 128 ms | 135 ms | 175 ms | 137 ms | 112 ms | 221 ms | 162 ms | 117 ms | 173 ms | 148 ms | 140 ms | 450 ms | 243 ms | 218 ms | 279 ms | 313 ms | 260 ms | 123 ms | 188 ms | 129 ms | 104 ms | 320 ms | 208 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 121 ms | 115 ms | 141 ms | 141 ms | 127 ms | 138 ms | 176 ms | 152 ms | 152 ms | 145 ms | 192 ms | 165 ms | 352 ms | 318 ms | 281 ms | 386 ms | 407 ms | 275 ms | 202 ms | 250 ms | 139 ms | 141 ms | 190 ms | 195 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 128 ms | 121 ms | 147 ms | 141 ms | 130 ms | 171 ms | 254 ms | 236 ms | 167 ms | 148 ms | 201 ms | 237 ms | 417 ms | 411 ms | 332 ms | 510 ms | 561 ms | 350 ms | 219 ms | 418 ms | 152 ms | 165 ms | 229 ms | 222 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 11 ms | 3 ms | 3 ms | 33 ms | 12 ms | 19 ms | 12 ms | 20 ms | 20 ms | 14 ms | 13 ms | 6 ms | 38 ms | 43 ms | 17 ms | 38 ms | 56 ms | 13 ms | 8 ms | 21 ms | 25 ms | 14 ms | 17 ms | 6 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 11 ms | 3 ms | 3 ms | 37 ms | 12 ms | 19 ms | 12 ms | 20 ms | 20 ms | 14 ms | 13 ms | 6 ms | 38 ms | 43 ms | 17 ms | 38 ms | 56 ms | 13 ms | 8 ms | 21 ms | 25 ms | 14 ms | 17 ms | 6 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 93 ms ✅ | 102 ms ✅ | 126 ms ✅ | 125 ms ✅ | 90 ms ✅ | 122 ms ✅ | 174 ms ✅ | 155 ms ✅ | 134 ms ✅ | 99 ms ✅ | 440 ms ✅ | 109 ms ✅ | 487 ms ✅ | 380 ms ✅ | 287 ms ✅ | 403 ms ✅ | 346 ms ✅ | 267 ms ✅ | 116 ms ✅ | 101 ms ✅ | 92 ms ✅ | 125 ms ✅ | 104 ms ✅ | 111 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 116 ms ✅ | 117 ms ✅ | 138 ms ✅ | 158 ms ✅ | 137 ms ✅ | 135 ms ✅ | 145 ms ✅ | 133 ms ✅ | 148 ms ✅ | 150 ms ✅ | 444 ms ✅ | 107 ms ✅ | 678 ms ✅ | 348 ms ✅ | 276 ms ✅ | 369 ms ✅ | 498 ms ✅ | 220 ms ✅ | 138 ms ✅ | 137 ms ✅ | 662 ms ✅ | 173 ms ✅ | 192 ms ✅ | 107 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 147 ms ✅ | 141 ms ✅ | 139 ms ✅ | 167 ms ✅ | 148 ms ✅ | 157 ms ✅ | 277 ms ✅ | 234 ms ✅ | 164 ms ✅ | 167 ms ✅ | 250 ms ✅ | 166 ms ✅ | 342 ms ⚠️ | 379 ms ⚠️ | 339 ms ⚠️ | 434 ms ⚠️ | 445 ms ⚠️ | 308 ms ⚠️ | 160 ms ✅ | 160 ms ✅ | 147 ms ✅ | 149 ms ✅ | 201 ms ✅ | 260 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 130 ms ✅ | 135 ms ✅ | 151 ms ✅ | 158 ms ✅ | 148 ms ✅ | 155 ms ✅ | 245 ms ✅ | 188 ms ✅ | 169 ms ✅ | 151 ms ✅ | 217 ms ✅ | 151 ms ✅ | 327 ms ⚠️ | 350 ms ⚠️ | 350 ms ⚠️ | 387 ms ⚠️ | 433 ms ⚠️ | 323 ms ⚠️ | 134 ms ✅ | 181 ms ✅ | 256 ms ✅ | 238 ms ✅ | 154 ms ✅ | 272 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 643 ms ✅ | 481 ms ✅ | 477 ms ✅ | 466 ms ✅ | 382 ms ✅ | 411 ms ✅ | 460 ms ✅ | 566 ms ✅ | 1394 ms ✅ | 378 ms ✅ | 453 ms ✅ | 680 ms ✅ | 873 ms ✅ | 1400 ms ✅ | 2165 ms ⚠️ | 1955 ms ✅ | 2325 ms ⚠️ | 696 ms ✅ | 232 ms ✅ | 235 ms ✅ | 243 ms ✅ | 260 ms ✅ | 291 ms ✅ | 227 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 208 ms ✅ | 260 ms ✅ | 283 ms ✅ | 292 ms ✅ | 270 ms ✅ | 275 ms ✅ | 510 ms ✅ | 504 ms ✅ | 682 ms ✅ | 416 ms ✅ | 417 ms ✅ | 1237 ms ✅ | 1040 ms ✅ | 1782 ms ✅ | 1465 ms ✅ | 1037 ms ✅ | 2397 ms ⚠️ | 1128 ms ✅ | 300 ms ✅ | 264 ms ✅ | 271 ms ✅ | 297 ms ✅ | 279 ms ✅ | 210 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 39 s | 40 s | 44 s | 41 s | 38 s | 41 s | 42 s | 41 s | 40 s | 38 s | 38 s | 43 s | 252 s | 289 s | 287 s | 298 s | 348 s | 261 s | 40 s | 38 s | 38 s | 38 s | 38 s | 38 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1141 ms ✅ | 1139 ms ✅ | 1171 ms ✅ | 1184 ms ✅ | 1150 ms ✅ | 1166 ms ✅ | 1201 ms ✅ | 1197 ms ✅ | 1173 ms ✅ | 1154 ms ✅ | 1187 ms ✅ | 1179 ms ✅ | 4845 ms ⚠️ | 4287 ms ⚠️ | 4199 ms ⚠️ | 4385 ms ⚠️ | 5123 ms ⚠️ | 3597 ms ⚠️ | 1151 ms ✅ | 1163 ms ✅ | 1145 ms ✅ | 1161 ms ✅ | 1146 ms ✅ | 1158 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1437 ms ✅ | 1454 ms ✅ | 1468 ms ✅ | 1493 ms ✅ | 1462 ms ✅ | 1469 ms ✅ | 1547 ms ✅ | 1525 ms ✅ | 1486 ms ✅ | 1463 ms ✅ | 1508 ms ✅ | 1494 ms ✅ | 3736 ms ⚠️ | 3723 ms ⚠️ | 2872 ms ✅ | 3828 ms ⚠️ | 4025 ms ⚠️ | 2768 ms ✅ | 1461 ms ✅ | 1463 ms ✅ | 1451 ms ✅ | 980 ms ✅ | 1471 ms ✅ | 1457 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3495 ms ✅ | 3483 ms ✅ | 4520 ms ✅ | 4542 ms ✅ | 4035 ms ✅ | 4514 ms ✅ | 5726 ms ✅ | 5590 ms ✅ | 4582 ms ✅ | 4621 ms ✅ | 6504 ms ✅ | 5530 ms ✅ | 28138 ms ⚠️ | 26001 ms ⚠️ | 25062 ms ⚠️ | 31210 ms ❌ | 38426 ms ❌ | 23997 ms ⚠️ | 3517 ms ✅ | 5052 ms ✅ | 4477 ms ✅ | 4540 ms ✅ | 4087 ms ✅ | 3474 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 99 % ✅ | 99 % ✅ | 100 % ✅ | 98 % ✅ | 98 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 111 s ✅ | 113 s ✅ | 116 s ✅ | 116 s ✅ | 107 s ✅ | 113 s ✅ | 241 s ⚠️ | 222 s ⚠️ | 210 s ⚠️ | 227 s ⚠️ | 249 s ⚠️ | 214 s ⚠️ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | 130 s ✅ | 123 s ✅ | 102 s ✅ | 119 s ✅ | 111 s ✅ | 122 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 1.3 % core ⚠️ | 1.4 % core ⚠️ | 1.2 % core ⚠️ | 1.9 % core ⚠️ | 1.3 % core ⚠️ | 1.1 % core ⚠️ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 326 MiB ⚠️ | 321 MiB ⚠️ | 383 MiB ⚠️ | 377 MiB ⚠️ | 330 MiB ⚠️ | 320 MiB ⚠️ | 375 MiB ⚠️ | 332 MiB ⚠️ | 369 MiB ⚠️ | 342 MiB ⚠️ | 372 MiB ⚠️ | 297 MiB ✅ | 298 MiB ✅ | 285 MiB ✅ | 301 MiB ⚠️ | 278 MiB ✅ | 284 MiB ✅ | 306 MiB ⚠️ | 369 MiB ⚠️ | 360 MiB ⚠️ | 383 MiB ⚠️ | 350 MiB ⚠️ | 331 MiB ⚠️ | 355 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 630 MiB ✅ | 628 MiB ✅ | 622 MiB ✅ | 648 MiB ✅ | 628 MiB ✅ | 654 MiB ✅ | 574 MiB ✅ | 581 MiB ✅ | 558 MiB ✅ | 587 MiB ✅ | 564 MiB ✅ | 555 MiB ✅ | 639 MiB ✅ | 583 MiB ✅ | 612 MiB ✅ | 650 MiB ✅ | 662 MiB ✅ | 634 MiB ✅ | 622 MiB ✅ | 638 MiB ✅ | 640 MiB ✅ | 649 MiB ✅ | 682 MiB ✅ | 665 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.4 s | 0.4 s | 0.2 s | 0.4 s | 1.2 s | 0.9 s | 0.8 s | 1.0 s | 0.7 s | 0.5 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.5 s | 1.8 s | 1.9 s | 1.9 s | 1.7 s | 1.8 s | 3.7 s | 3.3 s | 3.1 s | 3.0 s | 4.3 s | 3.3 s | 2.8 s | 2.8 s | 2.5 s | 2.8 s | 3.4 s | 2.3 s | 1.8 s | 1.9 s | 1.7 s | 1.9 s | 1.7 s | 1.8 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 205 MiB | 193 MiB | 188 MiB | 177 MiB | 193 MiB | 189 MiB | 265 MiB | 218 MiB | 227 MiB | 273 MiB | 285 MiB | 235 MiB | 282 MiB | 232 MiB | 209 MiB | 205 MiB | 212 MiB | 255 MiB | 177 MiB | 190 MiB | 184 MiB | 168 MiB | 186 MiB | 181 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 2 ⚠️ | 4 ❌ | 3 ⚠️ | 3 ⚠️ | 3 ⚠️ | 3 ⚠️ | 11 ❌ | 12 ❌ | 10 ❌ | 9 ❌ | 13 ❌ | 9 ❌ | 7 ❌ | 4 ❌ | 4 ❌ | 8 ❌ | 7 ❌ | 6 ❌ | 7 ❌ | 6 ❌ | 7 ❌ | 6 ❌ | 6 ❌ | 7 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 37 MiB | 37 MiB | 40 MiB | 38 MiB | 36 MiB | 38 MiB | 66 MiB | 64 MiB | 63 MiB | 65 MiB | 64 MiB | 64 MiB | 44 MiB | 42 MiB | 43 MiB | 43 MiB | 41 MiB | 44 MiB | 2277 MiB | 2277 MiB | 2287 MiB | 2297 MiB | 2278 MiB | 2306 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 29414 | 29414 | 29414 | 29414 | 29414 | 29414 | 10031 | 9954 | 9989 | 9891 | 10353 | 10766 | 1157982 | 1157534 | 1157814 | 1157842 | 1157646 | 1157814 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 | 0 |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 | 0 |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 34 ms | 63 ms | 40 ms | 41 ms | 51 ms | 57 ms | 89 ms | 97 ms | 49 ms | 55 ms | 2732 ms | 86 ms | 212 ms | 127 ms | 77 ms | 73 ms | 78 ms | 338 ms | 39 ms | 40 ms | 44 ms | 18 ms | 52 ms | 31 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.2 s | 2.5 s | 2.8 s | 2.5 s | 2.3 s | 2.5 s | 5.5 s | 5.3 s | 6.1 s | 4.6 s | 12 s | 5.7 s | 8.3 s | 8.1 s | 8.3 s | 8.8 s | 12 s | 9.2 s | 2.7 s | 3.6 s | 2.7 s | 2.9 s | 2.8 s | 2.9 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 3 | 1 | 2 | 3 | 26 | 23 | 26 | 63 | 21 | 26 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 0 | 0 | 0 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | 2 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.2 s | 1.1 s | 0.9 s | 0.9 s | 0.8 s | 0.8 s | 0.3 s | 0.4 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 142 MiB | 132 MiB | 122 MiB | 95 MiB | 142 MiB | 104 MiB | 141 MiB | 89 MiB | 99 MiB | 149 MiB | 145 MiB | 144 MiB | 144 MiB | 140 MiB | 147 MiB | 148 MiB | 148 MiB | 150 MiB | 147 MiB | 132 MiB | 144 MiB | 137 MiB | 96 MiB | 100 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 255 ms | 343 ms | 287 ms | 272 ms | 259 ms | 282 ms | 370 ms | 432 ms | 334 ms | 319 ms | 886 ms | 279 ms | 388 ms | 274 ms | 500 ms | 431 ms | 316 ms | 463 ms | 585 ms | 705 ms | 561 ms | 1032 ms | 1060 ms | 536 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.5 s | 1.2 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 3.5 s | 3.7 s | 2.8 s | 2.6 s | 5.5 s | 2.4 s | 2.1 s | 1.0 s | 1.4 s | 2.3 s | 2.0 s | 1.9 s | 3.7 s | 3.4 s | 3.4 s | 3.8 s | 3.6 s | 3.3 s |
