# Squeal performance scorecard

Squeal 0.1.707 vs 0.1.710 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1940 MiB/s · 2026-12-01T10:43:02.973Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 75 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 67 | 93 | 86 | 79 | 50 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.707-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.707-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.707-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.710-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.710-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.710-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-6@0.1.707-r1 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.707-r2 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.707-r3 | 500 | 6 | 0% | 0 | ✅ | 72 | 63 | 75 | 90 | 83 | 50 |
| wt-6@0.1.710-r1 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.710-r2 | 500 | 6 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-6@0.1.710-r3 | 500 | 6 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| stress@0.1.707-r1 | 500 | 6 | 100% | 0 | ✅ | 64 | 50 | 75 | 60 | 83 | 50 |
| stress@0.1.707-r2 | 500 | 6 | 100% | 0 | ✅ | 64 | 50 | 75 | 60 | 83 | 50 |
| stress@0.1.707-r3 | 500 | 6 | 100% | 0 | ✅ | 62 | 50 | 75 | 50 | 83 | 50 |
| stress@0.1.710-r1 | 500 | 6 | 100% | 0 | ✅ | 62 | 50 | 75 | 50 | 83 | 50 |
| stress@0.1.710-r2 | 500 | 6 | 100% | 0 | ✅ | 62 | 50 | 75 | 50 | 83 | 50 |
| stress@0.1.710-r3 | 500 | 6 | 100% | 0 | ✅ | 62 | 50 | 75 | 50 | 83 | 50 |
| store-7g-wt3@0.1.707-r1 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.707-r2 | 500 | 3 | 0% | 326 | ✅ | 76 | 63 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.707-r3 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.710-r1 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.710-r2 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.710-r3 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |

## 0.1.707 compared with 0.1.710 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.707 | 3 | ✅ | 82 (82–82) |  |  |  |  |  |  |
| wt-3 | 0.1.710 | 3 | ✅ | 82 (82–82) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| wt-6 | 0.1.707 | 3 | ✅ | 77 (72–80) |  |  |  |  |  |  |
| wt-6 | 0.1.710 | 3 | ✅ | 78 (77–80) | +1 noise | -4 | +8 | +0 | +0 | +0 |
| stress | 0.1.707 | 3 | ✅ | 63 (62–64) |  |  |  |  |  |  |
| stress | 0.1.710 | 3 | ✅ | 62 (62–62) | -1 noise | +0 | +0 | -7 | +0 | +0 |
| store-7g-wt3 | 0.1.707 | 3 | ✅ | 78 (76–78) |  |  |  |  |  |  |
| store-7g-wt3 | 0.1.710 | 3 | ✅ | 78 (78–78) | +1 noise | +4 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.707 | 0.1.710 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 61 ms (58–64) | 62 ms (56–72) | +2% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 101 ms (93–106) | 107 ms (101–112) | +6% noise |
| wt-3 | Hook after each batch of tool calls (median) | 84 ms (80–88) | 86 ms (79–91) | +3% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 151 ms (140–161) | 146 ms (136–156) | -4% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 123 ms (110–133) | 136 ms (130–139) | +11% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 184 ms (162–223) | 166 ms (150–191) | -10% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 19 ms (6–27) | 29 ms (16–52) | +55% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 124 ms (111–147) | 141 ms (126–165) | +13% noise |
| wt-3 | `squeal status` (slowest 5%) | 204 ms (177–226) | 210 ms (200–224) | +3% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1196 ms (1187–1202) | 1199 ms (1190–1213) | +0% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.4–0.5) | 0.6 % core (0.5–0.6) | +30% |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s | 0.4 s (0.3–0.4) | +4% noise |
| wt-3 | Daemon memory, peak | 434 MiB (421–446) | 433 MiB (396–475) | -0% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 708 MiB (696–714) | 710 MiB (694–731) | +0% noise |
| wt-3 | Store process memory, peak | 206 MiB (203–208) | 204 MiB (197–210) | -1% noise |
| wt-3 | Store writes that held the lock over 250 ms | 6 (5–7) | 4.7 (4–6) | -22% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 336 ms (295–393) | 314 ms (289–338) | -7% noise |
| wt-3 | Logged lock holds, total | 1.7 s (1.4–2.2) | 1.4 s (1.1–1.9) | -20% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.3–0.4) | 0.2 s | -24% |
| wt-3 | `squeal impact` memory, peak | 139 MiB (129–145) | 140 MiB (135–147) | +1% noise |
| wt-6 | Hook before each tool call (median) | 63 ms (55–73) | 66 ms (61–69) | +5% noise |
| wt-6 | Hook before each tool call (slowest 5%) | 135 ms (129–141) | 130 ms (121–136) | -4% noise |
| wt-6 | Hook after each batch of tool calls (median) | 96 ms (85–117) | 96 ms (91–100) | +0% noise |
| wt-6 | Hook after each batch of tool calls (slowest 5%) | 185 ms (158–230) | 203 ms (170–222) | +10% noise |
| wt-6 | Hook before each tool call (slowest 1%) | 195 ms (184–205) | 163 ms (153–175) | -16% |
| wt-6 | Hook after each batch of tool calls (slowest 1%) | 226 ms (178–310) | 242 ms (215–258) | +7% noise |
| wt-6 | Hook write wait for the daemon main thread (longest) | 104 ms (32–239) | 29 ms (23–34) | -73% noise |
| wt-6 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-6 | Hook at session start (slowest) | 125 ms (104–141) | 137 ms (127–146) | +10% noise |
| wt-6 | `squeal status` (slowest 5%) | 250 ms (201–342) | 259 ms (236–287) | +3% noise |
| wt-6 | Edit that breaks a test until the agent is told (median) | 1216 ms (1186–1267) | 1221 ms (1207–1232) | +0% noise |
| wt-6 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-6 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.7) | 0.6 % core | +9% noise |
| wt-6 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.5) | 0.5 s (0.4–0.6) | +34% noise |
| wt-6 | Daemon memory, peak | 438 MiB (425–448) | 356 MiB (335–382) | -19% |
| wt-6 | Daemon with its test runs, memory per worktree, peak | 641 MiB (627–649) | 634 MiB (620–644) | -1% noise |
| wt-6 | Store process memory, peak | 264 MiB (254–277) | 256 MiB (248–260) | -3% noise |
| wt-6 | Store writes that held the lock over 250 ms | 12 | 13 (13–14) | +11% |
| wt-6 | Longest logged lock hold (only holds over 250 ms are logged) | 373 ms (353–393) | 384 ms (374–392) | +3% noise |
| wt-6 | Logged lock holds, total | 3.8 s (3.6–4.0) | 4.3 s (4.1–4.6) | +15% |
| wt-6 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.3 s (0.2–0.3) | -7% noise |
| wt-6 | `squeal impact` memory, peak | 129 MiB (122–135) | 135 MiB (125–151) | +5% noise |
| stress | Hook before each tool call (median) | 136 ms (130–140) | 141 ms (138–145) | +4% noise |
| stress | Hook before each tool call (slowest 5%) | 239 ms (220–260) | 231 ms (221–245) | -3% noise |
| stress | Hook after each batch of tool calls (median) | 182 ms (168–190) | 186 ms (181–196) | +3% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 326 ms (301–350) | 331 ms (314–362) | +2% noise |
| stress | Hook before each tool call (slowest 1%) | 308 ms (303–311) | 299 ms (261–334) | -3% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 415 ms (364–442) | 508 ms (445–629) | +22% |
| stress | Hook write wait for the daemon main thread (longest) | 314 ms (303–331) | 395 ms (336–441) | +26% |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 1.3 (1–2) | 2.7 (1–4) | +100% noise |
| stress | Hook at session start (slowest) | 288 ms (253–315) | 282 ms (246–303) | -2% noise |
| stress | `squeal status` (slowest 5%) | 445 ms (418–465) | 447 ms (423–463) | +0% noise |
| stress | Edit that breaks a test until the agent is told (median) | 3763 ms (3679–3815) | 3805 ms (3735–3880) | +1% noise |
| stress | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core (0.5–0.8) | 0.5 % core (0.4–0.5) | -21% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 1.2 s (1.1–1.3) | 1.0 s (0.8–1.3) | -21% noise |
| stress | Daemon memory, peak | 337 MiB (322–348) | 312 MiB (302–319) | -7% |
| stress | Daemon with its test runs, memory per worktree, peak | 761 MiB (729–782) | 724 MiB (702–744) | -5% noise |
| stress | Store process memory, peak | 217 MiB (213–222) | 226 MiB (214–242) | +4% noise |
| stress | Store writes that held the lock over 250 ms | 6.3 (6–7) | 6.7 (6–7) | +5% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 468 ms (442–494) | 508 ms (467–563) | +9% noise |
| stress | Logged lock holds, total | 2.4 s (2.2–2.7) | 2.6 s (2.5–2.7) | +9% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.6 s (0.5–0.7) | 0.4 s (0.4–0.5) | -25% noise |
| stress | `squeal impact` memory, peak | 133 MiB (130–137) | 132 MiB (130–136) | -1% noise |
| store-7g-wt3 | Hook before each tool call (median) | 55 ms (52–56) | 56 ms (51–59) | +2% noise |
| store-7g-wt3 | Hook before each tool call (slowest 5%) | 112 ms (90–133) | 113 ms (104–129) | +1% noise |
| store-7g-wt3 | Hook after each batch of tool calls (median) | 82 ms (79–85) | 78 ms (74–81) | -5% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 5%) | 185 ms (153–233) | 143 ms (122–174) | -23% noise |
| store-7g-wt3 | Hook before each tool call (slowest 1%) | 144 ms (113–181) | 130 ms (124–138) | -10% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 1%) | 259 ms (208–351) | 216 ms (145–285) | -17% noise |
| store-7g-wt3 | Hook write wait for the daemon main thread (longest) | 64 ms (15–146) | 23 ms (11–40) | -64% noise |
| store-7g-wt3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| store-7g-wt3 | Hook at session start (slowest) | 112 ms (108–121) | 138 ms (102–203) | +23% noise |
| store-7g-wt3 | `squeal status` (slowest 5%) | 218 ms (170–272) | 205 ms (183–235) | -6% noise |
| store-7g-wt3 | Edit that breaks a test until the agent is told (median) | 1190 ms (1174–1210) | 1179 ms (1166–1189) | -1% noise |
| store-7g-wt3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| store-7g-wt3 | CPU with no edits: the busiest daemon, plus the store process | 1.6 % core (1.4–1.8) | 1.6 % core (1.4–1.6) | -4% noise |
| store-7g-wt3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.3–0.4) | 0.3 s (0.3–0.4) | -2% noise |
| store-7g-wt3 | Daemon memory, peak | 402 MiB (392–409) | 437 MiB (411–455) | +9% |
| store-7g-wt3 | Daemon with its test runs, memory per worktree, peak | 717 MiB (681–754) | 701 MiB (658–739) | -2% noise |
| store-7g-wt3 | Store process memory, peak | 204 MiB (199–208) | 199 MiB (189–205) | -2% noise |
| store-7g-wt3 | Store writes that held the lock over 250 ms | 6 | 6.7 (6–8) | +11% noise |
| store-7g-wt3 | Longest logged lock hold (only holds over 250 ms are logged) | 720 ms (604–787) | 719 ms (638–770) | -0% noise |
| store-7g-wt3 | Logged lock holds, total | 3.8 s (3.4–4.2) | 4.0 s (3.6–4.7) | +5% noise |
| store-7g-wt3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.3 s (0.2–0.3) | -3% noise |
| store-7g-wt3 | `squeal impact` memory, peak | 138 MiB (127–153) | 137 MiB (134–140) | -0% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: wt-3@0.1.707-r1 106 ms ⚠️, wt-3@0.1.707-r2 104 ms ⚠️, wt-3@0.1.707-r3 93 ms ⚠️, wt-3@0.1.710-r1 112 ms ⚠️, wt-3@0.1.710-r2 101 ms ⚠️, wt-3@0.1.710-r3 108 ms ⚠️, wt-6@0.1.707-r1 141 ms ⚠️, wt-6@0.1.707-r2 129 ms ⚠️, wt-6@0.1.707-r3 134 ms ⚠️, wt-6@0.1.710-r1 121 ms ⚠️, wt-6@0.1.710-r2 136 ms ⚠️, wt-6@0.1.710-r3 133 ms ⚠️, stress@0.1.707-r1 220 ms ❌, stress@0.1.707-r2 260 ms ❌, stress@0.1.707-r3 236 ms ❌, stress@0.1.710-r1 245 ms ❌, stress@0.1.710-r2 228 ms ❌, stress@0.1.710-r3 221 ms ❌, store-7g-wt3@0.1.707-r1 112 ms ⚠️, store-7g-wt3@0.1.707-r2 133 ms ⚠️, store-7g-wt3@0.1.707-r3 90 ms ⚠️, store-7g-wt3@0.1.710-r1 129 ms ⚠️, store-7g-wt3@0.1.710-r2 104 ms ⚠️, store-7g-wt3@0.1.710-r3 106 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: wt-3@0.1.707-r1 152 ms ⚠️, wt-3@0.1.707-r2 161 ms ⚠️, wt-3@0.1.707-r3 140 ms ⚠️, wt-3@0.1.710-r1 156 ms ⚠️, wt-3@0.1.710-r2 145 ms ⚠️, wt-3@0.1.710-r3 136 ms ⚠️, wt-6@0.1.707-r1 158 ms ⚠️, wt-6@0.1.707-r2 166 ms ⚠️, wt-6@0.1.707-r3 230 ms ❌, wt-6@0.1.710-r1 170 ms ⚠️, wt-6@0.1.710-r2 222 ms ❌, wt-6@0.1.710-r3 218 ms ❌, stress@0.1.707-r1 301 ms ❌, stress@0.1.707-r2 328 ms ❌, stress@0.1.707-r3 350 ms ❌, stress@0.1.710-r1 362 ms ❌, stress@0.1.710-r2 318 ms ❌, stress@0.1.710-r3 314 ms ❌, store-7g-wt3@0.1.707-r1 153 ms ⚠️, store-7g-wt3@0.1.707-r2 233 ms ❌, store-7g-wt3@0.1.707-r3 168 ms ⚠️, store-7g-wt3@0.1.710-r1 174 ms ⚠️, store-7g-wt3@0.1.710-r2 122 ms ⚠️, store-7g-wt3@0.1.710-r3 133 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 7 of 24 cells: wt-6@0.1.707-r3 342 ms ⚠️, stress@0.1.707-r1 454 ms ⚠️, stress@0.1.707-r2 418 ms ⚠️, stress@0.1.707-r3 465 ms ⚠️, stress@0.1.710-r1 463 ms ⚠️, stress@0.1.710-r2 423 ms ⚠️, stress@0.1.710-r3 455 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 7 of 24 cells: wt-6@0.1.707-r3 300 ms ⚠️, stress@0.1.707-r1 391 ms ⚠️, stress@0.1.707-r2 409 ms ⚠️, stress@0.1.707-r3 411 ms ⚠️, stress@0.1.710-r1 487 ms ⚠️, stress@0.1.710-r2 408 ms ⚠️, stress@0.1.710-r3 422 ms ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 6 of 24 cells: stress@0.1.707-r1 3679 ms ⚠️, stress@0.1.707-r2 3815 ms ⚠️, stress@0.1.707-r3 3795 ms ⚠️, stress@0.1.710-r1 3880 ms ⚠️, stress@0.1.710-r2 3735 ms ⚠️, stress@0.1.710-r3 3799 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 4 of 24 cells: stress@0.1.707-r3 3951 ms ⚠️, stress@0.1.710-r1 3027 ms ⚠️, stress@0.1.710-r2 3011 ms ⚠️, stress@0.1.710-r3 3107 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 6 of 24 cells: stress@0.1.707-r1 21059 ms ⚠️, stress@0.1.707-r2 26332 ms ⚠️, stress@0.1.707-r3 25475 ms ⚠️, stress@0.1.710-r1 28345 ms ⚠️, stress@0.1.710-r2 22369 ms ⚠️, stress@0.1.710-r3 23304 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 12 of 24 cells: wt-6@0.1.707-r1 257 s ⚠️, wt-6@0.1.707-r2 255 s ⚠️, wt-6@0.1.707-r3 269 s ⚠️, wt-6@0.1.710-r1 249 s ⚠️, wt-6@0.1.710-r2 275 s ⚠️, wt-6@0.1.710-r3 274 s ⚠️, stress@0.1.707-r1 late ❌, stress@0.1.707-r2 late ❌, stress@0.1.707-r3 late ❌, stress@0.1.710-r1 late ❌, stress@0.1.710-r2 late ❌, stress@0.1.710-r3 late ❌
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 6 of 24 cells: store-7g-wt3@0.1.707-r1 1.8 % core ⚠️, store-7g-wt3@0.1.707-r2 1.6 % core ⚠️, store-7g-wt3@0.1.707-r3 1.4 % core ⚠️, store-7g-wt3@0.1.710-r1 1.6 % core ⚠️, store-7g-wt3@0.1.710-r2 1.6 % core ⚠️, store-7g-wt3@0.1.710-r3 1.4 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: wt-3@0.1.707-r1 446 MiB ⚠️, wt-3@0.1.707-r2 421 MiB ⚠️, wt-3@0.1.707-r3 434 MiB ⚠️, wt-3@0.1.710-r1 428 MiB ⚠️, wt-3@0.1.710-r2 396 MiB ⚠️, wt-3@0.1.710-r3 475 MiB ⚠️, wt-6@0.1.707-r1 448 MiB ⚠️, wt-6@0.1.707-r2 425 MiB ⚠️, wt-6@0.1.707-r3 440 MiB ⚠️, wt-6@0.1.710-r1 335 MiB ⚠️, wt-6@0.1.710-r2 382 MiB ⚠️, wt-6@0.1.710-r3 349 MiB ⚠️, stress@0.1.707-r1 341 MiB ⚠️, stress@0.1.707-r2 348 MiB ⚠️, stress@0.1.707-r3 322 MiB ⚠️, stress@0.1.710-r1 302 MiB ⚠️, stress@0.1.710-r2 316 MiB ⚠️, stress@0.1.710-r3 319 MiB ⚠️, store-7g-wt3@0.1.707-r1 409 MiB ⚠️, store-7g-wt3@0.1.707-r2 392 MiB ⚠️, store-7g-wt3@0.1.707-r3 406 MiB ⚠️, store-7g-wt3@0.1.710-r1 455 MiB ⚠️, store-7g-wt3@0.1.710-r2 411 MiB ⚠️, store-7g-wt3@0.1.710-r3 446 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 24 of 24 cells: wt-3@0.1.707-r1 7 ❌, wt-3@0.1.707-r2 6 ❌, wt-3@0.1.707-r3 5 ❌, wt-3@0.1.710-r1 6 ❌, wt-3@0.1.710-r2 4 ❌, wt-3@0.1.710-r3 4 ❌, wt-6@0.1.707-r1 12 ❌, wt-6@0.1.707-r2 12 ❌, wt-6@0.1.707-r3 12 ❌, wt-6@0.1.710-r1 13 ❌, wt-6@0.1.710-r2 14 ❌, wt-6@0.1.710-r3 13 ❌, stress@0.1.707-r1 7 ❌, stress@0.1.707-r2 6 ❌, stress@0.1.707-r3 6 ❌, stress@0.1.710-r1 7 ❌, stress@0.1.710-r2 6 ❌, stress@0.1.710-r3 7 ❌, store-7g-wt3@0.1.707-r1 6 ❌, store-7g-wt3@0.1.707-r2 6 ❌, store-7g-wt3@0.1.707-r3 6 ❌, store-7g-wt3@0.1.710-r1 6 ❌, store-7g-wt3@0.1.710-r2 8 ❌, store-7g-wt3@0.1.710-r3 6 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.707-r1: SHA-256 1886→1780 MiB/s, steal 0.1%
- wt-3@0.1.707-r2: SHA-256 1869→1923 MiB/s, steal 0.1%
- wt-3@0.1.707-r3: SHA-256 1921→1804 MiB/s, steal 0.2%
- wt-3@0.1.710-r1: SHA-256 1818→1907 MiB/s, steal 0.2%
- wt-3@0.1.710-r2: SHA-256 1922→1884 MiB/s, steal 0.1%
- wt-3@0.1.710-r3: SHA-256 1817→1887 MiB/s, steal 0.1%
- wt-6@0.1.707-r1: SHA-256 1920→1918 MiB/s, steal 0.1%
- wt-6@0.1.707-r2: SHA-256 1922→1847 MiB/s, steal 0.1%
- wt-6@0.1.707-r3: SHA-256 1942→1862 MiB/s, steal 0.3%
- wt-6@0.1.710-r1: SHA-256 1882→1934 MiB/s, steal 0.1%
- wt-6@0.1.710-r2: SHA-256 1859→1871 MiB/s, steal 0.3%
- wt-6@0.1.710-r3: SHA-256 1864→1946 MiB/s, steal 0.5%
- stress@0.1.707-r1: SHA-256 1860→1844 MiB/s, steal 0.1%
- stress@0.1.707-r2: SHA-256 1985→1837 MiB/s, steal 0.0%
- stress@0.1.707-r3: SHA-256 1936→1769 MiB/s, steal 0.0%
- stress@0.1.710-r1: SHA-256 1803→1858 MiB/s, steal 0.0%
- stress@0.1.710-r2: SHA-256 1850→1957 MiB/s, steal 0.0%
- stress@0.1.710-r3: SHA-256 1772→1828 MiB/s, steal 0.0%
- store-7g-wt3@0.1.707-r1: SHA-256 1938→1975 MiB/s, steal 0.0%
- store-7g-wt3@0.1.707-r2: SHA-256 1962→1912 MiB/s, steal 0.0%
- store-7g-wt3@0.1.707-r3: SHA-256 1939→1942 MiB/s, steal 0.0%
- store-7g-wt3@0.1.710-r1: SHA-256 1881→1941 MiB/s, steal 0.1%
- store-7g-wt3@0.1.710-r2: SHA-256 1968→1921 MiB/s, steal 0.0%
- store-7g-wt3@0.1.710-r3: SHA-256 1934→1926 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.707-r1 | wt-3@0.1.707-r2 | wt-3@0.1.707-r3 | wt-3@0.1.710-r1 | wt-3@0.1.710-r2 | wt-3@0.1.710-r3 | wt-6@0.1.707-r1 | wt-6@0.1.707-r2 | wt-6@0.1.707-r3 | wt-6@0.1.710-r1 | wt-6@0.1.710-r2 | wt-6@0.1.710-r3 | stress@0.1.707-r1 | stress@0.1.707-r2 | stress@0.1.707-r3 | stress@0.1.710-r1 | stress@0.1.710-r2 | stress@0.1.710-r3 | store-7g-wt3@0.1.707-r1 | store-7g-wt3@0.1.707-r2 | store-7g-wt3@0.1.707-r3 | store-7g-wt3@0.1.710-r1 | store-7g-wt3@0.1.710-r2 | store-7g-wt3@0.1.710-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 64 ms | 59 ms | 58 ms | 72 ms | 56 ms | 58 ms | 62 ms | 55 ms | 73 ms | 61 ms | 69 ms | 69 ms | 130 ms | 137 ms | 140 ms | 145 ms | 138 ms | 140 ms | 52 ms | 56 ms | 56 ms | 58 ms | 59 ms | 51 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 106 ms ⚠️ | 104 ms ⚠️ | 93 ms ⚠️ | 112 ms ⚠️ | 101 ms ⚠️ | 108 ms ⚠️ | 141 ms ⚠️ | 129 ms ⚠️ | 134 ms ⚠️ | 121 ms ⚠️ | 136 ms ⚠️ | 133 ms ⚠️ | 220 ms ❌ | 260 ms ❌ | 236 ms ❌ | 245 ms ❌ | 228 ms ❌ | 221 ms ❌ | 112 ms ⚠️ | 133 ms ⚠️ | 90 ms ⚠️ | 129 ms ⚠️ | 104 ms ⚠️ | 106 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 88 ms | 83 ms | 80 ms | 91 ms | 79 ms | 87 ms | 86 ms | 85 ms | 117 ms | 91 ms | 98 ms | 100 ms | 168 ms | 186 ms | 190 ms | 196 ms | 183 ms | 181 ms | 79 ms | 85 ms | 81 ms | 79 ms | 81 ms | 74 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 152 ms ⚠️ | 161 ms ⚠️ | 140 ms ⚠️ | 156 ms ⚠️ | 145 ms ⚠️ | 136 ms ⚠️ | 158 ms ⚠️ | 166 ms ⚠️ | 230 ms ❌ | 170 ms ⚠️ | 222 ms ❌ | 218 ms ❌ | 301 ms ❌ | 328 ms ❌ | 350 ms ❌ | 362 ms ❌ | 318 ms ❌ | 314 ms ❌ | 153 ms ⚠️ | 233 ms ❌ | 168 ms ⚠️ | 174 ms ⚠️ | 122 ms ⚠️ | 133 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 126 ms | 133 ms | 110 ms | 130 ms | 138 ms | 139 ms | 205 ms | 184 ms | 195 ms | 175 ms | 153 ms | 161 ms | 303 ms | 310 ms | 311 ms | 302 ms | 334 ms | 261 ms | 138 ms | 181 ms | 113 ms | 138 ms | 124 ms | 127 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 131 ms | 165 ms | 111 ms | 139 ms | 156 ms | 168 ms | 212 ms | 272 ms | 354 ms | 178 ms | 230 ms | 205 ms | 353 ms | 321 ms | 318 ms | 367 ms | 358 ms | 338 ms | 153 ms | 225 ms | 113 ms | 139 ms | 127 ms | 139 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 169 ms | 223 ms | 162 ms | 191 ms | 156 ms | 150 ms | 178 ms | 192 ms | 310 ms | 215 ms | 258 ms | 253 ms | 364 ms | 438 ms | 442 ms | 445 ms | 629 ms | 450 ms | 208 ms | 351 ms | 218 ms | 216 ms | 285 ms | 145 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 171 ms | 240 ms | 166 ms | 221 ms | 163 ms | 151 ms | 291 ms | 199 ms | 468 ms | 230 ms | 272 ms | 314 ms | 536 ms | 586 ms | 539 ms | 663 ms | 665 ms | 650 ms | 308 ms | 488 ms | 358 ms | 246 ms | 858 ms | 156 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 23 ms | 6 ms | 27 ms | 19 ms | 16 ms | 52 ms | 32 ms | 42 ms | 239 ms | 29 ms | 23 ms | 34 ms | 331 ms | 307 ms | 303 ms | 409 ms | 441 ms | 336 ms | 146 ms | 15 ms | 30 ms | 40 ms | 11 ms | 17 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 23 ms | 6 ms | 27 ms | 19 ms | 16 ms | 52 ms | 32 ms | 42 ms | 239 ms | 29 ms | 23 ms | 34 ms | 331 ms | 307 ms | 303 ms | 409 ms | 441 ms | 336 ms | 146 ms | 15 ms | 30 ms | 40 ms | 11 ms | 17 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 2 | 1 | 3 | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 111 ms ✅ | 147 ms ✅ | 115 ms ✅ | 165 ms ✅ | 126 ms ✅ | 131 ms ✅ | 129 ms ✅ | 104 ms ✅ | 141 ms ✅ | 127 ms ✅ | 140 ms ✅ | 146 ms ✅ | 253 ms ✅ | 295 ms ✅ | 315 ms ✅ | 295 ms ✅ | 303 ms ✅ | 246 ms ✅ | 121 ms ✅ | 108 ms ✅ | 108 ms ✅ | 109 ms ✅ | 203 ms ✅ | 102 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 176 ms ✅ | 132 ms ✅ | 179 ms ✅ | 149 ms ✅ | 159 ms ✅ | 211 ms ✅ | 223 ms ✅ | 177 ms ✅ | 286 ms ✅ | 149 ms ✅ | 148 ms ✅ | 228 ms ✅ | 338 ms ✅ | 282 ms ✅ | 294 ms ✅ | 301 ms ✅ | 238 ms ✅ | 303 ms ✅ | 474 ms ✅ | 127 ms ✅ | 162 ms ✅ | 142 ms ✅ | 158 ms ✅ | 237 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 226 ms ✅ | 177 ms ✅ | 207 ms ✅ | 224 ms ✅ | 200 ms ✅ | 206 ms ✅ | 201 ms ✅ | 208 ms ✅ | 342 ms ⚠️ | 236 ms ✅ | 287 ms ✅ | 252 ms ✅ | 454 ms ⚠️ | 418 ms ⚠️ | 465 ms ⚠️ | 463 ms ⚠️ | 423 ms ⚠️ | 455 ms ⚠️ | 272 ms ✅ | 213 ms ✅ | 170 ms ✅ | 183 ms ✅ | 235 ms ✅ | 197 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 225 ms ✅ | 157 ms ✅ | 221 ms ✅ | 204 ms ✅ | 182 ms ✅ | 201 ms ✅ | 194 ms ✅ | 213 ms ✅ | 300 ms ⚠️ | 239 ms ✅ | 254 ms ✅ | 247 ms ✅ | 391 ms ⚠️ | 409 ms ⚠️ | 411 ms ⚠️ | 487 ms ⚠️ | 408 ms ⚠️ | 422 ms ⚠️ | 209 ms ✅ | 222 ms ✅ | 181 ms ✅ | 174 ms ✅ | 247 ms ✅ | 201 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 401 ms ✅ | 476 ms ✅ | 394 ms ✅ | 557 ms ✅ | 451 ms ✅ | 522 ms ✅ | 559 ms ✅ | 516 ms ✅ | 410 ms ✅ | 405 ms ✅ | 517 ms ✅ | 519 ms ✅ | 976 ms ✅ | 768 ms ✅ | 903 ms ✅ | 920 ms ✅ | 665 ms ✅ | 806 ms ✅ | 344 ms ✅ | 348 ms ✅ | 335 ms ✅ | 341 ms ✅ | 326 ms ✅ | 315 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 287 ms ✅ | 369 ms ✅ | 309 ms ✅ | 294 ms ✅ | 371 ms ✅ | 363 ms ✅ | 381 ms ✅ | 464 ms ✅ | 404 ms ✅ | 496 ms ✅ | 532 ms ✅ | 505 ms ✅ | 901 ms ✅ | 736 ms ✅ | 715 ms ✅ | 789 ms ✅ | 731 ms ✅ | 928 ms ✅ | 323 ms ✅ | 303 ms ✅ | 342 ms ✅ | 335 ms ✅ | 301 ms ✅ | 344 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 42 s | 47 s | 44 s | 48 s | 47 s | 50 s | 45 s | 46 s | 48 s | 45 s | 48 s | 57 s | 302 s | 244 s | 297 s | 307 s | 301 s | 296 s | 46 s | 44 s | 44 s | 48 s | 42 s | 46 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1198 ms ✅ | 1202 ms ✅ | 1187 ms ✅ | 1213 ms ✅ | 1193 ms ✅ | 1190 ms ✅ | 1186 ms ✅ | 1193 ms ✅ | 1267 ms ✅ | 1207 ms ✅ | 1224 ms ✅ | 1232 ms ✅ | 3679 ms ⚠️ | 3815 ms ⚠️ | 3795 ms ⚠️ | 3880 ms ⚠️ | 3735 ms ⚠️ | 3799 ms ⚠️ | 1174 ms ✅ | 1185 ms ✅ | 1210 ms ✅ | 1189 ms ✅ | 1182 ms ✅ | 1166 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1562 ms ✅ | 1538 ms ✅ | 1499 ms ✅ | 1608 ms ✅ | 1518 ms ✅ | 1524 ms ✅ | 1565 ms ✅ | 1513 ms ✅ | 1657 ms ✅ | 1580 ms ✅ | 1635 ms ✅ | 1622 ms ✅ | 2914 ms ✅ | 2937 ms ✅ | 3951 ms ⚠️ | 3027 ms ⚠️ | 3011 ms ⚠️ | 3107 ms ⚠️ | 1504 ms ✅ | 1528 ms ✅ | 1502 ms ✅ | 1527 ms ✅ | 1581 ms ✅ | 1505 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4616 ms ✅ | 4571 ms ✅ | 4572 ms ✅ | 4623 ms ✅ | 4601 ms ✅ | 4619 ms ✅ | 4733 ms ✅ | 5603 ms ✅ | 6779 ms ✅ | 5749 ms ✅ | 5798 ms ✅ | 5863 ms ✅ | 21059 ms ⚠️ | 26332 ms ⚠️ | 25475 ms ⚠️ | 28345 ms ⚠️ | 22369 ms ⚠️ | 23304 ms ⚠️ | 4569 ms ✅ | 4595 ms ✅ | 5192 ms ✅ | 4625 ms ✅ | 4538 ms ✅ | 4580 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 130 s ✅ | 130 s ✅ | 141 s ✅ | 127 s ✅ | 134 s ✅ | 126 s ✅ | 257 s ⚠️ | 255 s ⚠️ | 269 s ⚠️ | 249 s ⚠️ | 275 s ⚠️ | 274 s ⚠️ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | 133 s ✅ | 135 s ✅ | 128 s ✅ | 134 s ✅ | 144 s ✅ | 132 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.5 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.7 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.8 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 1.8 % core ⚠️ | 1.6 % core ⚠️ | 1.4 % core ⚠️ | 1.6 % core ⚠️ | 1.6 % core ⚠️ | 1.4 % core ⚠️ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 446 MiB ⚠️ | 421 MiB ⚠️ | 434 MiB ⚠️ | 428 MiB ⚠️ | 396 MiB ⚠️ | 475 MiB ⚠️ | 448 MiB ⚠️ | 425 MiB ⚠️ | 440 MiB ⚠️ | 335 MiB ⚠️ | 382 MiB ⚠️ | 349 MiB ⚠️ | 341 MiB ⚠️ | 348 MiB ⚠️ | 322 MiB ⚠️ | 302 MiB ⚠️ | 316 MiB ⚠️ | 319 MiB ⚠️ | 409 MiB ⚠️ | 392 MiB ⚠️ | 406 MiB ⚠️ | 455 MiB ⚠️ | 411 MiB ⚠️ | 446 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 696 MiB ✅ | 714 MiB ✅ | 713 MiB ✅ | 731 MiB ✅ | 704 MiB ✅ | 694 MiB ✅ | 627 MiB ✅ | 649 MiB ✅ | 647 MiB ✅ | 637 MiB ✅ | 644 MiB ✅ | 620 MiB ✅ | 782 MiB ✅ | 729 MiB ✅ | 773 MiB ✅ | 726 MiB ✅ | 744 MiB ✅ | 702 MiB ✅ | 754 MiB ✅ | 716 MiB ✅ | 681 MiB ✅ | 658 MiB ✅ | 707 MiB ✅ | 739 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.4 s | 0.4 s | 0.4 s | 0.3 s | 0.4 s | 0.4 s | 0.4 s | 0.2 s | 0.5 s | 0.6 s | 0.4 s | 0.4 s | 1.1 s | 1.2 s | 1.3 s | 1.3 s | 0.8 s | 0.8 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s | 0.4 s | 0.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 2.4 s | 2.4 s | 2.3 s | 2.3 s | 2.3 s | 2.4 s | 3.8 s | 3.7 s | 4.4 s | 3.8 s | 4.3 s | 4.2 s | 3.1 s | 3.5 s | 3.5 s | 3.6 s | 3.5 s | 3.3 s | 2.2 s | 2.3 s | 2.2 s | 2.4 s | 2.4 s | 2.1 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 208 MiB | 207 MiB | 203 MiB | 206 MiB | 197 MiB | 210 MiB | 277 MiB | 254 MiB | 262 MiB | 258 MiB | 260 MiB | 248 MiB | 213 MiB | 222 MiB | 217 MiB | 214 MiB | 221 MiB | 242 MiB | 208 MiB | 204 MiB | 199 MiB | 205 MiB | 204 MiB | 189 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 7 ❌ | 6 ❌ | 5 ❌ | 6 ❌ | 4 ❌ | 4 ❌ | 12 ❌ | 12 ❌ | 12 ❌ | 13 ❌ | 14 ❌ | 13 ❌ | 7 ❌ | 6 ❌ | 6 ❌ | 7 ❌ | 6 ❌ | 7 ❌ | 6 ❌ | 6 ❌ | 6 ❌ | 6 ❌ | 8 ❌ | 6 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 39 MiB | 41 MiB | 38 MiB | 39 MiB | 39 MiB | 37 MiB | 64 MiB | 63 MiB | 62 MiB | 68 MiB | 59 MiB | 65 MiB | 44 MiB | 44 MiB | 47 MiB | 44 MiB | 44 MiB | 45 MiB | 2275 MiB | 2285 MiB | 2286 MiB | 2213 MiB | 2305 MiB | 2284 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 29414 | 29414 | 29414 | 29414 | 29414 | 29414 | 9912 | 9961 | 9800 | 9856 | 10500 | 10500 | 1157534 | 1157646 | 1157639 | 1157590 | 1157814 | 1157527 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 | 0 |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 | 0 |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 39 ms | 57 ms | 56 ms | 27 ms | 41 ms | 176 ms | 42 ms | 80 ms | 126 ms | 80 ms | 89 ms | 62 ms | 116 ms | 106 ms | 97 ms | 69 ms | 108 ms | 218 ms | 43 ms | 66 ms | 41 ms | 39 ms | 62 ms | 48 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 4.2 s | 4.0 s | 3.8 s | 4.2 s | 4.0 s | 4.3 s | 7.2 s | 7.4 s | 8.9 s | 7.6 s | 8.1 s | 8.9 s | 11 s | 11 s | 12 s | 11 s | 11 s | 11 s | 4.3 s | 4.6 s | 5.3 s | 5.0 s | 5.0 s | 4.2 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 10 | 22 | 19 | 2 | 3 | 17 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | 2 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.3 s | 0.4 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.3 s | 0.2 s | 0.3 s | 0.3 s | 0.5 s | 0.6 s | 0.7 s | 0.4 s | 0.4 s | 0.5 s | 0.3 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 144 MiB | 129 MiB | 145 MiB | 147 MiB | 135 MiB | 139 MiB | 135 MiB | 131 MiB | 122 MiB | 151 MiB | 125 MiB | 131 MiB | 130 MiB | 132 MiB | 137 MiB | 130 MiB | 136 MiB | 130 MiB | 133 MiB | 127 MiB | 153 MiB | 134 MiB | 140 MiB | 139 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 393 ms | 295 ms | 321 ms | 338 ms | 315 ms | 289 ms | 373 ms | 353 ms | 393 ms | 374 ms | 385 ms | 392 ms | 494 ms | 442 ms | 469 ms | 563 ms | 495 ms | 467 ms | 604 ms | 769 ms | 787 ms | 750 ms | 770 ms | 638 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 2.2 s | 1.6 s | 1.4 s | 1.9 s | 1.1 s | 1.1 s | 3.6 s | 3.7 s | 4.0 s | 4.1 s | 4.6 s | 4.4 s | 2.7 s | 2.2 s | 2.2 s | 2.7 s | 2.6 s | 2.5 s | 3.4 s | 4.2 s | 3.8 s | 3.6 s | 4.7 s | 3.6 s |
