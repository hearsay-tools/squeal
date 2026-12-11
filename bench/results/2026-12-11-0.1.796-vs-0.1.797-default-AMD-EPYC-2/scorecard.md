# Squeal performance scorecard

Squeal 0.1.796 vs 0.1.797 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2138 MiB/s · 2026-12-11T14:58:33.105Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 70 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 57 | 80 | 77 | 85 | 50 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.796-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.796-r2 | 500 | 3 | 0% | 0 | ✅ | 72 | 63 | 75 | 90 | 83 | 50 |
| wt-3@0.1.796-r3 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.797-r1 | 500 | 3 | 0% | 0 | ✅ | 75 | 63 | 88 | 90 | 83 | 50 |
| wt-3@0.1.797-r2 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-3@0.1.797-r3 | 500 | 3 | 0% | 0 | ✅ | 74 | 50 | 88 | 100 | 83 | 50 |
| wt-6@0.1.796-r1 | 500 | 6 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-6@0.1.796-r2 | 500 | 6 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-6@0.1.796-r3 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.797-r1 | 500 | 6 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-6@0.1.797-r2 | 500 | 6 | 0% | 0 | ✅ | 75 | 63 | 100 | 80 | 83 | 50 |
| wt-6@0.1.797-r3 | 500 | 6 | 0% | 0 | ✅ | 75 | 63 | 88 | 90 | 83 | 50 |
| stress@0.1.796-r1 | 500 | 6 | 100% | 0 | ✅ | 63 | 50 | 75 | 40 | 100 | 50 |
| stress@0.1.796-r2 | 500 | 6 | 100% | 0 | ✅ | 58 | 50 | 50 | 40 | 100 | 50 |
| stress@0.1.796-r3 | 500 | 6 | 100% | 0 | ✅ | 54 | 50 | 38 | 30 | 100 | 50 |
| stress@0.1.797-r1 | 500 | 6 | 100% | 0 | ✅ | 57 | 50 | 50 | 50 | 83 | 50 |
| stress@0.1.797-r2 | 500 | 6 | 100% | 0 | ✅ | 61 | 50 | 63 | 40 | 100 | 50 |
| stress@0.1.797-r3 | 500 | 6 | 100% | 0 | ✅ | 61 | 50 | 63 | 40 | 100 | 50 |
| store-7g-wt3@0.1.796-r1 | 500 | 3 | 0% | 326 | ✅ | 70 | 50 | 75 | 90 | 83 | 50 |
| store-7g-wt3@0.1.796-r2 | 500 | 3 | 0% | 326 | ✅ | 64 | 50 | 75 | 80 | 67 | 50 |
| store-7g-wt3@0.1.796-r3 | 500 | 3 | 0% | 326 | ✅ | 66 | 50 | 75 | 90 | 67 | 50 |
| store-7g-wt3@0.1.797-r1 | 500 | 3 | 0% | 326 | ✅ | 71 | 50 | 75 | 80 | 100 | 50 |
| store-7g-wt3@0.1.797-r2 | 500 | 3 | 0% | 326 | ✅ | 68 | 50 | 75 | 80 | 83 | 50 |
| store-7g-wt3@0.1.797-r3 | 500 | 3 | 0% | 326 | ✅ | 66 | 50 | 75 | 90 | 67 | 50 |

## 0.1.796 compared with 0.1.797 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.796 | 3 | ✅ | 78 (72–82) |  |  |  |  |  |  |
| wt-3 | 0.1.797 | 3 | ✅ | 75 (74–77) | -2 noise | -8 | +0 | -3 | +0 | +0 |
| wt-6 | 0.1.796 | 3 | ✅ | 78 (77–80) |  |  |  |  |  |  |
| wt-6 | 0.1.797 | 3 | ✅ | 76 (75–77) | -2 noise | -4 | -4 | -3 | +0 | +0 |
| stress | 0.1.796 | 3 | ✅ | 58 (54–63) |  |  |  |  |  |  |
| stress | 0.1.797 | 3 | ✅ | 59 (57–61) | +1 noise | +0 | +4 | +7 | -6 | +0 |
| store-7g-wt3 | 0.1.796 | 3 | ✅ | 67 (64–70) |  |  |  |  |  |  |
| store-7g-wt3 | 0.1.797 | 3 | ✅ | 68 (66–71) | +2 noise | +0 | +0 | -3 | +11 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.796 | 0.1.797 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 81 ms (65–99) | 85 ms | +4% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 169 ms (118–194) | 175 ms (155–204) | +4% noise |
| wt-3 | Hook after each batch of tool calls (median) | 117 ms (94–143) | 117 ms (106–125) | +0% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 227 ms (171–286) | 225 ms (212–249) | -1% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 213 ms (160–246) | 235 ms (216–261) | +10% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 267 ms (227–320) | 267 ms (259–282) | +0% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 130 ms (14–291) | 52 ms (29–77) | -60% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 0 | -100% noise |
| wt-3 | Hook at session start (slowest) | 169 ms (103–270) | 195 ms (119–239) | +16% noise |
| wt-3 | `squeal status` (slowest 5%) | 281 ms (190–394) | 305 ms (299–313) | +8% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1297 ms (1212–1362) | 1300 ms (1277–1315) | +0% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.9) | 0.5 % core (0.3–0.7) | -4% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.3–0.5) | 0.5 s (0.4–0.6) | +16% noise |
| wt-3 | Daemon memory, peak | 321 MiB (315–326) | 339 MiB (320–356) | +6% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 649 MiB (628–671) | 643 MiB (640–647) | -1% noise |
| wt-3 | Store process memory, peak | 200 MiB (188–211) | 186 MiB (156–209) | -7% noise |
| wt-3 | Store writes that held the lock over 250 ms | 6 (5–7) | 6 | +0% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 483 ms (365–586) | 435 ms (379–471) | -10% noise |
| wt-3 | Logged lock holds, total | 2.4 s (1.5–3.0) | 2.2 s (1.7–2.5) | -9% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.2–0.6) | 0.4 s (0.2–0.6) | +7% noise |
| wt-3 | `squeal impact` memory, peak | 125 MiB (116–130) | 136 MiB (128–145) | +9% noise |
| wt-6 | Hook before each tool call (median) | 68 ms (63–78) | 80 ms (71–86) | +17% noise |
| wt-6 | Hook before each tool call (slowest 5%) | 143 ms (133–153) | 154 ms (129–181) | +8% noise |
| wt-6 | Hook after each batch of tool calls (median) | 96 ms (92–102) | 112 ms (103–121) | +16% |
| wt-6 | Hook after each batch of tool calls (slowest 5%) | 217 ms (194–241) | 225 ms (213–243) | +4% noise |
| wt-6 | Hook before each tool call (slowest 1%) | 223 ms (162–296) | 252 ms (185–305) | +13% noise |
| wt-6 | Hook after each batch of tool calls (slowest 1%) | 350 ms (291–455) | 302 ms (274–345) | -14% noise |
| wt-6 | Hook write wait for the daemon main thread (longest) | 48 ms (36–56) | 151 ms (12–264) | +212% noise |
| wt-6 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0.3 (0–1) |  |
| wt-6 | Hook at session start (slowest) | 195 ms (133–311) | 174 ms (142–236) | -11% noise |
| wt-6 | `squeal status` (slowest 5%) | 262 ms (236–288) | 294 ms (274–313) | +12% noise |
| wt-6 | Edit that breaks a test until the agent is told (median) | 1231 ms (1206–1263) | 1275 ms (1224–1310) | +4% noise |
| wt-6 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-6 | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core (0.5–0.6) | 0.7 % core (0.5–0.8) | +20% noise |
| wt-6 | CPU per edit: daemons with their test runs, plus the store process | 0.2 s (0.2–0.3) | 0.4 s (0.3–0.4) | +53% noise |
| wt-6 | Daemon memory, peak | 346 MiB (334–366) | 351 MiB (316–376) | +2% noise |
| wt-6 | Daemon with its test runs, memory per worktree, peak | 578 MiB (566–585) | 577 MiB (563–596) | -0% noise |
| wt-6 | Store process memory, peak | 222 MiB (210–235) | 246 MiB (226–263) | +11% noise |
| wt-6 | Store writes that held the lock over 250 ms | 13 (12–16) | 13 (13–14) | +0% noise |
| wt-6 | Longest logged lock hold (only holds over 250 ms are logged) | 493 ms (432–557) | 1090 ms (648–1955) | +121% |
| wt-6 | Logged lock holds, total | 4.5 s (3.8–5.6) | 5.7 s (5.0–6.4) | +26% noise |
| wt-6 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.4) | 0.3 s | -20% noise |
| wt-6 | `squeal impact` memory, peak | 123 MiB (113–129) | 119 MiB (112–126) | -3% noise |
| stress | Hook before each tool call (median) | 183 ms (124–245) | 170 ms (132–202) | -7% noise |
| stress | Hook before each tool call (slowest 5%) | 384 ms (236–568) | 335 ms (279–394) | -13% noise |
| stress | Hook after each batch of tool calls (median) | 243 ms (163–336) | 226 ms (190–265) | -7% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 564 ms (275–913) | 435 ms (387–487) | -23% noise |
| stress | Hook before each tool call (slowest 1%) | 495 ms (319–734) | 498 ms (419–647) | +1% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 800 ms (395–1267) | 646 ms (540–757) | -19% noise |
| stress | Hook write wait for the daemon main thread (longest) | 689 ms (300–1329) | 372 ms (280–495) | -46% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 3.7 (1–5) | 2.3 (1–5) | -36% noise |
| stress | Hook at session start (slowest) | 326 ms (262–404) | 523 ms (405–630) | +60% |
| stress | `squeal status` (slowest 5%) | 753 ms (405–1199) | 683 ms (565–771) | -9% noise |
| stress | Edit that breaks a test until the agent is told (median) | 6856 ms (4895–8554) | 7067 ms (5436–9173) | +3% noise |
| stress | Edits with a verdict within the 60 s agents wait | 95 % (91–99) | 97 % (95–98) | +1% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.5) | 0.8 % core | +104% |
| stress | CPU per edit: daemons with their test runs, plus the store process | 2.2 s (1.0–3.7) | 2.4 s (1.2–3.6) | +9% noise |
| stress | Daemon memory, peak | 281 MiB (277–287) | 284 MiB (274–300) | +1% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 635 MiB (612–652) | 644 MiB (640–649) | +1% noise |
| stress | Store process memory, peak | 203 MiB (200–206) | 204 MiB (183–242) | +0% noise |
| stress | Store writes that held the lock over 250 ms | 14 (6–24) | 15 (13–16) | +5% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 995 ms (382–1415) | 950 ms (736–1192) | -5% noise |
| stress | Logged lock holds, total | 7.2 s (1.9–12) | 6.1 s (5.0–6.9) | -16% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 1.2 s (0.7–1.6) | 1.0 s (0.7–1.1) | -17% noise |
| stress | `squeal impact` memory, peak | 146 MiB (144–147) | 145 MiB (140–148) | -1% noise |
| store-7g-wt3 | Hook before each tool call (median) | 125 ms (115–133) | 108 ms (99–117) | -14% noise |
| store-7g-wt3 | Hook before each tool call (slowest 5%) | 294 ms (227–425) | 246 ms (204–273) | -16% noise |
| store-7g-wt3 | Hook after each batch of tool calls (median) | 187 ms (160–205) | 174 ms (147–191) | -7% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 5%) | 407 ms (308–527) | 371 ms (323–443) | -9% noise |
| store-7g-wt3 | Hook before each tool call (slowest 1%) | 412 ms (249–649) | 353 ms (321–388) | -14% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 1%) | 774 ms (622–896) | 627 ms (521–768) | -19% noise |
| store-7g-wt3 | Hook write wait for the daemon main thread (longest) | 93 ms (40–142) | 65 ms (32–100) | -30% noise |
| store-7g-wt3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| store-7g-wt3 | Hook at session start (slowest) | 263 ms (209–317) | 283 ms (258–320) | +8% noise |
| store-7g-wt3 | `squeal status` (slowest 5%) | 490 ms (375–677) | 643 ms (400–896) | +31% noise |
| store-7g-wt3 | Edit that breaks a test until the agent is told (median) | 2142 ms (1938–2486) | 2164 ms (1399–2666) | +1% noise |
| store-7g-wt3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| store-7g-wt3 | CPU with no edits: the busiest daemon, plus the store process | 1.6 % core (0.9–2.6) | 1.5 % core (0.6–2.9) | -7% noise |
| store-7g-wt3 | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (0.6–1.5) | 1.4 s (0.7–2.0) | +40% noise |
| store-7g-wt3 | Daemon memory, peak | 357 MiB (331–382) | 334 MiB (291–364) | -7% noise |
| store-7g-wt3 | Daemon with its test runs, memory per worktree, peak | 664 MiB (636–699) | 646 MiB (634–657) | -3% noise |
| store-7g-wt3 | Store process memory, peak | 162 MiB (150–172) | 166 MiB (150–198) | +2% noise |
| store-7g-wt3 | Store writes that held the lock over 250 ms | 14 (10–16) | 10 (8–12) | -26% noise |
| store-7g-wt3 | Longest logged lock hold (only holds over 250 ms are logged) | 1982 ms (1561–2486) | 1093 ms (910–1402) | -45% |
| store-7g-wt3 | Logged lock holds, total | 11 s (10–12) | 7.9 s (5.5–10) | -30% |
| store-7g-wt3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.9 s (0.5–1.5) | 0.7 s (0.3–1.2) | -18% noise |
| store-7g-wt3 | `squeal impact` memory, peak | 173 MiB (137–241) | 177 MiB (130–251) | +2% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: wt-3@0.1.796-r1 118 ms ⚠️, wt-3@0.1.796-r2 194 ms ⚠️, wt-3@0.1.796-r3 194 ms ⚠️, wt-3@0.1.797-r1 166 ms ⚠️, wt-3@0.1.797-r2 155 ms ⚠️, wt-3@0.1.797-r3 204 ms ❌, wt-6@0.1.796-r1 144 ms ⚠️, wt-6@0.1.796-r2 133 ms ⚠️, wt-6@0.1.796-r3 153 ms ⚠️, wt-6@0.1.797-r1 154 ms ⚠️, wt-6@0.1.797-r2 129 ms ⚠️, wt-6@0.1.797-r3 181 ms ⚠️, stress@0.1.796-r1 236 ms ❌, stress@0.1.796-r2 349 ms ❌, stress@0.1.796-r3 568 ms ❌, stress@0.1.797-r1 279 ms ❌, stress@0.1.797-r2 331 ms ❌, stress@0.1.797-r3 394 ms ❌, store-7g-wt3@0.1.796-r1 227 ms ❌, store-7g-wt3@0.1.796-r2 425 ms ❌, store-7g-wt3@0.1.796-r3 231 ms ❌, store-7g-wt3@0.1.797-r1 261 ms ❌, store-7g-wt3@0.1.797-r2 273 ms ❌, store-7g-wt3@0.1.797-r3 204 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: wt-3@0.1.796-r1 171 ms ⚠️, wt-3@0.1.796-r2 286 ms ❌, wt-3@0.1.796-r3 225 ms ❌, wt-3@0.1.797-r1 249 ms ❌, wt-3@0.1.797-r2 212 ms ❌, wt-3@0.1.797-r3 213 ms ❌, wt-6@0.1.796-r1 216 ms ❌, wt-6@0.1.796-r2 241 ms ❌, wt-6@0.1.796-r3 194 ms ⚠️, wt-6@0.1.797-r1 213 ms ❌, wt-6@0.1.797-r2 220 ms ❌, wt-6@0.1.797-r3 243 ms ❌, stress@0.1.796-r1 275 ms ❌, stress@0.1.796-r2 505 ms ❌, stress@0.1.796-r3 913 ms ❌, stress@0.1.797-r1 387 ms ❌, stress@0.1.797-r2 432 ms ❌, stress@0.1.797-r3 487 ms ❌, store-7g-wt3@0.1.796-r1 308 ms ❌, store-7g-wt3@0.1.796-r2 527 ms ❌, store-7g-wt3@0.1.796-r3 387 ms ❌, store-7g-wt3@0.1.797-r1 348 ms ❌, store-7g-wt3@0.1.797-r2 443 ms ❌, store-7g-wt3@0.1.797-r3 323 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 16 of 24 cells: wt-3@0.1.796-r2 394 ms ⚠️, wt-3@0.1.797-r1 303 ms ⚠️, wt-3@0.1.797-r3 313 ms ⚠️, wt-6@0.1.797-r3 313 ms ⚠️, stress@0.1.796-r1 405 ms ⚠️, stress@0.1.796-r2 655 ms ⚠️, stress@0.1.796-r3 1199 ms ❌, stress@0.1.797-r1 565 ms ⚠️, stress@0.1.797-r2 712 ms ⚠️, stress@0.1.797-r3 771 ms ⚠️, store-7g-wt3@0.1.796-r1 418 ms ⚠️, store-7g-wt3@0.1.796-r2 375 ms ⚠️, store-7g-wt3@0.1.796-r3 677 ms ⚠️, store-7g-wt3@0.1.797-r1 631 ms ⚠️, store-7g-wt3@0.1.797-r2 896 ms ⚠️, store-7g-wt3@0.1.797-r3 400 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 13 of 24 cells: wt-3@0.1.796-r2 419 ms ⚠️, stress@0.1.796-r1 379 ms ⚠️, stress@0.1.796-r2 543 ms ⚠️, stress@0.1.796-r3 1307 ms ❌, stress@0.1.797-r1 552 ms ⚠️, stress@0.1.797-r2 644 ms ⚠️, stress@0.1.797-r3 745 ms ⚠️, store-7g-wt3@0.1.796-r1 389 ms ⚠️, store-7g-wt3@0.1.796-r2 460 ms ⚠️, store-7g-wt3@0.1.796-r3 815 ms ⚠️, store-7g-wt3@0.1.797-r1 384 ms ⚠️, store-7g-wt3@0.1.797-r2 539 ms ⚠️, store-7g-wt3@0.1.797-r3 433 ms ⚠️
- **Commands · `squeal start` in the main worktree** (healthy ≤ 2000 ms): 2 of 24 cells: stress@0.1.796-r3 2570 ms ⚠️, stress@0.1.797-r3 3402 ms ⚠️
- **Commands · `squeal start` in another worktree on the shared store** (healthy ≤ 2000 ms): 3 of 24 cells: stress@0.1.796-r2 10341 ms ❌, stress@0.1.797-r1 5422 ms ❌, stress@0.1.797-r2 4453 ms ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 6 of 24 cells: stress@0.1.796-r1 4895 ms ⚠️, stress@0.1.796-r2 7118 ms ⚠️, stress@0.1.796-r3 8554 ms ⚠️, stress@0.1.797-r1 5436 ms ⚠️, stress@0.1.797-r2 6593 ms ⚠️, stress@0.1.797-r3 9173 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 6 of 24 cells: stress@0.1.796-r1 3865 ms ⚠️, stress@0.1.796-r2 5205 ms ⚠️, stress@0.1.796-r3 7234 ms ⚠️, stress@0.1.797-r1 4294 ms ⚠️, stress@0.1.797-r2 5172 ms ⚠️, stress@0.1.797-r3 6310 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 10 of 24 cells: stress@0.1.796-r1 30306 ms ❌, stress@0.1.796-r2 51885 ms ❌, stress@0.1.796-r3 late ❌, stress@0.1.797-r1 29234 ms ⚠️, stress@0.1.797-r2 46569 ms ❌, stress@0.1.797-r3 56133 ms ❌, store-7g-wt3@0.1.796-r2 14597 ms ⚠️, store-7g-wt3@0.1.796-r3 15333 ms ⚠️, store-7g-wt3@0.1.797-r1 10438 ms ⚠️, store-7g-wt3@0.1.797-r2 10936 ms ⚠️
- **Verdicts · Edits with a verdict within the 60 s agents wait** (healthy ≥ 95 %): 1 of 24 cells: stress@0.1.796-r3 91 % ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 20 of 24 cells: wt-3@0.1.796-r2 215 s ⚠️, wt-3@0.1.797-r1 182 s ⚠️, wt-3@0.1.797-r2 183 s ⚠️, wt-6@0.1.796-r1 262 s ⚠️, wt-6@0.1.796-r2 287 s ⚠️, wt-6@0.1.796-r3 252 s ⚠️, wt-6@0.1.797-r1 264 s ⚠️, wt-6@0.1.797-r2 late ❌, wt-6@0.1.797-r3 275 s ⚠️, stress@0.1.796-r1 late ❌, stress@0.1.796-r2 late ❌, stress@0.1.796-r3 late ❌, stress@0.1.797-r1 late ❌, stress@0.1.797-r2 late ❌, stress@0.1.797-r3 late ❌, store-7g-wt3@0.1.796-r1 232 s ⚠️, store-7g-wt3@0.1.796-r2 194 s ⚠️, store-7g-wt3@0.1.797-r1 226 s ⚠️, store-7g-wt3@0.1.797-r2 250 s ⚠️, store-7g-wt3@0.1.797-r3 208 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 3 of 24 cells: store-7g-wt3@0.1.796-r2 1.3 % core ⚠️, store-7g-wt3@0.1.796-r3 2.6 % core ⚠️, store-7g-wt3@0.1.797-r3 2.9 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 24 cells: wt-3@0.1.796-r1 315 MiB ⚠️, wt-3@0.1.796-r2 326 MiB ⚠️, wt-3@0.1.796-r3 323 MiB ⚠️, wt-3@0.1.797-r1 320 MiB ⚠️, wt-3@0.1.797-r2 356 MiB ⚠️, wt-3@0.1.797-r3 342 MiB ⚠️, wt-6@0.1.796-r1 366 MiB ⚠️, wt-6@0.1.796-r2 337 MiB ⚠️, wt-6@0.1.796-r3 334 MiB ⚠️, wt-6@0.1.797-r1 361 MiB ⚠️, wt-6@0.1.797-r2 376 MiB ⚠️, wt-6@0.1.797-r3 316 MiB ⚠️, stress@0.1.797-r1 300 MiB ⚠️, store-7g-wt3@0.1.796-r1 359 MiB ⚠️, store-7g-wt3@0.1.796-r2 331 MiB ⚠️, store-7g-wt3@0.1.796-r3 382 MiB ⚠️, store-7g-wt3@0.1.797-r2 346 MiB ⚠️, store-7g-wt3@0.1.797-r3 364 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 24 of 24 cells: wt-3@0.1.796-r1 5 ❌, wt-3@0.1.796-r2 6 ❌, wt-3@0.1.796-r3 7 ❌, wt-3@0.1.797-r1 6 ❌, wt-3@0.1.797-r2 6 ❌, wt-3@0.1.797-r3 6 ❌, wt-6@0.1.796-r1 12 ❌, wt-6@0.1.796-r2 16 ❌, wt-6@0.1.796-r3 12 ❌, wt-6@0.1.797-r1 13 ❌, wt-6@0.1.797-r2 14 ❌, wt-6@0.1.797-r3 13 ❌, stress@0.1.796-r1 6 ❌, stress@0.1.796-r2 24 ❌, stress@0.1.796-r3 12 ❌, stress@0.1.797-r1 16 ❌, stress@0.1.797-r2 15 ❌, stress@0.1.797-r3 13 ❌, store-7g-wt3@0.1.796-r1 10 ❌, store-7g-wt3@0.1.796-r2 16 ❌, store-7g-wt3@0.1.796-r3 16 ❌, store-7g-wt3@0.1.797-r1 11 ❌, store-7g-wt3@0.1.797-r2 12 ❌, store-7g-wt3@0.1.797-r3 8 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.796-r1: SHA-256 2158→2267 MiB/s, steal 0.6%
- wt-3@0.1.796-r2: SHA-256 2099→2080 MiB/s, steal 7.5%
- wt-3@0.1.796-r3: SHA-256 2092→2130 MiB/s, steal 1.2%
- wt-3@0.1.797-r1: SHA-256 2269→2022 MiB/s, steal 1.8%
- wt-3@0.1.797-r2: SHA-256 2016→2057 MiB/s, steal 3.2%
- wt-3@0.1.797-r3: SHA-256 2105→2229 MiB/s, steal 1.2%
- wt-6@0.1.796-r1: SHA-256 2218→2013 MiB/s, steal 0.9%
- wt-6@0.1.796-r2: SHA-256 2143→2139 MiB/s, steal 1.1%
- wt-6@0.1.796-r3: SHA-256 2159→2094 MiB/s, steal 0.4%
- wt-6@0.1.797-r1: SHA-256 2222→2215 MiB/s, steal 1.7%
- wt-6@0.1.797-r2: SHA-256 2176→2115 MiB/s, steal 2.9%
- wt-6@0.1.797-r3: SHA-256 2157→2138 MiB/s, steal 1.2%
- stress@0.1.796-r1: SHA-256 2194→2127 MiB/s, steal 0.1%
- stress@0.1.796-r2: SHA-256 2300→2020 MiB/s, steal 1.2%
- stress@0.1.796-r3: SHA-256 2132→1875 MiB/s, steal 13.9%
- stress@0.1.797-r1: SHA-256 2195→1999 MiB/s, steal 0.4%
- stress@0.1.797-r2: SHA-256 2116→2249 MiB/s, steal 0.6%
- stress@0.1.797-r3: SHA-256 2017→1812 MiB/s, steal 6.5%
- store-7g-wt3@0.1.796-r1: SHA-256 2117→2096 MiB/s, steal 12.6%
- store-7g-wt3@0.1.796-r2: SHA-256 2089→1948 MiB/s, steal 13.8%
- store-7g-wt3@0.1.796-r3: SHA-256 2128→2028 MiB/s, steal 7.5%
- store-7g-wt3@0.1.797-r1: SHA-256 1992→2084 MiB/s, steal 15.1%
- store-7g-wt3@0.1.797-r2: SHA-256 1740→1976 MiB/s, steal 14.0%
- store-7g-wt3@0.1.797-r3: SHA-256 2045→2009 MiB/s, steal 8.0%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.796-r1 | wt-3@0.1.796-r2 | wt-3@0.1.796-r3 | wt-3@0.1.797-r1 | wt-3@0.1.797-r2 | wt-3@0.1.797-r3 | wt-6@0.1.796-r1 | wt-6@0.1.796-r2 | wt-6@0.1.796-r3 | wt-6@0.1.797-r1 | wt-6@0.1.797-r2 | wt-6@0.1.797-r3 | stress@0.1.796-r1 | stress@0.1.796-r2 | stress@0.1.796-r3 | stress@0.1.797-r1 | stress@0.1.797-r2 | stress@0.1.797-r3 | store-7g-wt3@0.1.796-r1 | store-7g-wt3@0.1.796-r2 | store-7g-wt3@0.1.796-r3 | store-7g-wt3@0.1.797-r1 | store-7g-wt3@0.1.797-r2 | store-7g-wt3@0.1.797-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 65 ms | 99 ms | 81 ms | 85 ms | 85 ms | 85 ms | 78 ms | 63 ms | 63 ms | 82 ms | 71 ms | 86 ms | 124 ms | 179 ms | 245 ms | 132 ms | 176 ms | 202 ms | 115 ms | 133 ms | 126 ms | 107 ms | 117 ms | 99 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 118 ms ⚠️ | 194 ms ⚠️ | 194 ms ⚠️ | 166 ms ⚠️ | 155 ms ⚠️ | 204 ms ❌ | 144 ms ⚠️ | 133 ms ⚠️ | 153 ms ⚠️ | 154 ms ⚠️ | 129 ms ⚠️ | 181 ms ⚠️ | 236 ms ❌ | 349 ms ❌ | 568 ms ❌ | 279 ms ❌ | 331 ms ❌ | 394 ms ❌ | 227 ms ❌ | 425 ms ❌ | 231 ms ❌ | 261 ms ❌ | 273 ms ❌ | 204 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 94 ms | 143 ms | 114 ms | 106 ms | 120 ms | 125 ms | 102 ms | 95 ms | 92 ms | 112 ms | 103 ms | 121 ms | 163 ms | 232 ms | 336 ms | 190 ms | 223 ms | 265 ms | 160 ms | 205 ms | 196 ms | 185 ms | 191 ms | 147 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 171 ms ⚠️ | 286 ms ❌ | 225 ms ❌ | 249 ms ❌ | 212 ms ❌ | 213 ms ❌ | 216 ms ❌ | 241 ms ❌ | 194 ms ⚠️ | 213 ms ❌ | 220 ms ❌ | 243 ms ❌ | 275 ms ❌ | 505 ms ❌ | 913 ms ❌ | 387 ms ❌ | 432 ms ❌ | 487 ms ❌ | 308 ms ❌ | 527 ms ❌ | 387 ms ❌ | 348 ms ❌ | 443 ms ❌ | 323 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 160 ms | 232 ms | 246 ms | 227 ms | 216 ms | 261 ms | 162 ms | 296 ms | 213 ms | 267 ms | 185 ms | 305 ms | 319 ms | 433 ms | 734 ms | 419 ms | 647 ms | 428 ms | 249 ms | 649 ms | 339 ms | 348 ms | 321 ms | 388 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 199 ms | 261 ms | 258 ms | 266 ms | 228 ms | 285 ms | 169 ms | 369 ms | 730 ms | 1581 ms | 495 ms | 326 ms | 418 ms | 469 ms | 863 ms | 663 ms | 665 ms | 502 ms | 250 ms | 809 ms | 392 ms | 388 ms | 365 ms | 554 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 227 ms | 320 ms | 253 ms | 282 ms | 260 ms | 259 ms | 291 ms | 455 ms | 304 ms | 274 ms | 345 ms | 286 ms | 395 ms | 737 ms | 1267 ms | 540 ms | 757 ms | 642 ms | 622 ms | 805 ms | 896 ms | 521 ms | 768 ms | 594 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 253 ms | 407 ms | 261 ms | 301 ms | 297 ms | 281 ms | 338 ms | 917 ms | 463 ms | 386 ms | 426 ms | 311 ms | 597 ms | 1268 ms | 1503 ms | 995 ms | 893 ms | 1287 ms | 642 ms | 869 ms | 1032 ms | 585 ms | 900 ms | 813 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 85 ms | 291 ms | 14 ms | 77 ms | 29 ms | 50 ms | 53 ms | 36 ms | 56 ms | 264 ms | 177 ms | 12 ms | 300 ms | 439 ms | 1329 ms | 280 ms | 342 ms | 495 ms | 40 ms | 97 ms | 142 ms | 32 ms | 100 ms | 64 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 85 ms | 291 ms | 14 ms | 77 ms | 29 ms | 50 ms | 53 ms | 36 ms | 56 ms | 264 ms | 177 ms | 12 ms | 300 ms | 439 ms | 1329 ms | 280 ms | 342 ms | 495 ms | 40 ms | 97 ms | 142 ms | 32 ms | 100 ms | 64 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 1 | 5 | 5 | 1 | 1 | 5 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 134 ms ✅ | 270 ms ✅ | 103 ms ✅ | 119 ms ✅ | 227 ms ✅ | 239 ms ✅ | 141 ms ✅ | 311 ms ✅ | 133 ms ✅ | 236 ms ✅ | 142 ms ✅ | 144 ms ✅ | 262 ms ✅ | 404 ms ✅ | 312 ms ✅ | 405 ms ✅ | 534 ms ✅ | 630 ms ✅ | 317 ms ✅ | 262 ms ✅ | 209 ms ✅ | 258 ms ✅ | 272 ms ✅ | 320 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 153 ms ✅ | 270 ms ✅ | 180 ms ✅ | 287 ms ✅ | 277 ms ✅ | 166 ms ✅ | 427 ms ✅ | 184 ms ✅ | 223 ms ✅ | 282 ms ✅ | 291 ms ✅ | 264 ms ✅ | 312 ms ✅ | 486 ms ✅ | 994 ms ✅ | 320 ms ✅ | 285 ms ✅ | 509 ms ✅ | 411 ms ✅ | 364 ms ✅ | 625 ms ✅ | 1058 ms ✅ | 569 ms ✅ | 273 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 190 ms ✅ | 394 ms ⚠️ | 259 ms ✅ | 303 ms ⚠️ | 299 ms ✅ | 313 ms ⚠️ | 288 ms ✅ | 262 ms ✅ | 236 ms ✅ | 274 ms ✅ | 295 ms ✅ | 313 ms ⚠️ | 405 ms ⚠️ | 655 ms ⚠️ | 1199 ms ❌ | 565 ms ⚠️ | 712 ms ⚠️ | 771 ms ⚠️ | 418 ms ⚠️ | 375 ms ⚠️ | 677 ms ⚠️ | 631 ms ⚠️ | 896 ms ⚠️ | 400 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 195 ms ✅ | 419 ms ⚠️ | 266 ms ✅ | 269 ms ✅ | 288 ms ✅ | 262 ms ✅ | 296 ms ✅ | 262 ms ✅ | 231 ms ✅ | 271 ms ✅ | 267 ms ✅ | 296 ms ✅ | 379 ms ⚠️ | 543 ms ⚠️ | 1307 ms ❌ | 552 ms ⚠️ | 644 ms ⚠️ | 745 ms ⚠️ | 389 ms ⚠️ | 460 ms ⚠️ | 815 ms ⚠️ | 384 ms ⚠️ | 539 ms ⚠️ | 433 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 593 ms ✅ | 689 ms ✅ | 454 ms ✅ | 382 ms ✅ | 778 ms ✅ | 770 ms ✅ | 471 ms ✅ | 613 ms ✅ | 1251 ms ✅ | 484 ms ✅ | 564 ms ✅ | 606 ms ✅ | 776 ms ✅ | 1188 ms ✅ | 2570 ms ⚠️ | 1552 ms ✅ | 1398 ms ✅ | 3402 ms ⚠️ | 516 ms ✅ | 671 ms ✅ | 380 ms ✅ | 505 ms ✅ | 454 ms ✅ | 664 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 320 ms ✅ | 529 ms ✅ | 289 ms ✅ | 276 ms ✅ | 528 ms ✅ | 302 ms ✅ | 662 ms ✅ | 639 ms ✅ | 1236 ms ✅ | 389 ms ✅ | 604 ms ✅ | 640 ms ✅ | 1155 ms ✅ | 10341 ms ❌ | 1384 ms ✅ | 5422 ms ❌ | 4453 ms ⚠️ | 1142 ms ✅ | 620 ms ✅ | 879 ms ✅ | 722 ms ✅ | 533 ms ✅ | 521 ms ✅ | 960 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 53 s | 66 s | 46 s | 43 s | 64 s | 48 s | 51 s | 55 s | 46 s | 46 s | 49 s | 48 s | 317 s | 338 s | 479 s | 372 s | 397 s | 632 s | 77 s | 73 s | 54 s | 104 s | 72 s | 57 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1212 ms ✅ | 1362 ms ✅ | 1317 ms ✅ | 1277 ms ✅ | 1310 ms ✅ | 1315 ms ✅ | 1263 ms ✅ | 1206 ms ✅ | 1222 ms ✅ | 1291 ms ✅ | 1224 ms ✅ | 1310 ms ✅ | 4895 ms ⚠️ | 7118 ms ⚠️ | 8554 ms ⚠️ | 5436 ms ⚠️ | 6593 ms ⚠️ | 9173 ms ⚠️ | 1938 ms ✅ | 2486 ms ✅ | 2002 ms ✅ | 2427 ms ✅ | 2666 ms ✅ | 1399 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1591 ms ✅ | 1820 ms ✅ | 1638 ms ✅ | 1631 ms ✅ | 1693 ms ✅ | 1701 ms ✅ | 1628 ms ✅ | 1547 ms ✅ | 1564 ms ✅ | 1690 ms ✅ | 1584 ms ✅ | 1675 ms ✅ | 3865 ms ⚠️ | 5205 ms ⚠️ | 7234 ms ⚠️ | 4294 ms ⚠️ | 5172 ms ⚠️ | 6310 ms ⚠️ | 1878 ms ✅ | 2009 ms ✅ | 1946 ms ✅ | 1831 ms ✅ | 2133 ms ✅ | 1822 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4641 ms ✅ | 7400 ms ✅ | 6281 ms ✅ | 6307 ms ✅ | 6833 ms ✅ | 6738 ms ✅ | 7814 ms ✅ | 6947 ms ✅ | 6810 ms ✅ | 7825 ms ✅ | 6777 ms ✅ | 7765 ms ✅ | 30306 ms ❌ | 51885 ms ❌ | late ❌ | 29234 ms ⚠️ | 46569 ms ❌ | 56133 ms ❌ | 9582 ms ✅ | 14597 ms ⚠️ | 15333 ms ⚠️ | 10438 ms ⚠️ | 10936 ms ⚠️ | 7926 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 99 % ✅ | 96 % ✅ | 91 % ⚠️ | 98 % ✅ | 96 % ✅ | 95 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 128 s ✅ | 215 s ⚠️ | 167 s ✅ | 182 s ⚠️ | 183 s ⚠️ | 139 s ✅ | 262 s ⚠️ | 287 s ⚠️ | 252 s ⚠️ | 264 s ⚠️ | late ❌ | 275 s ⚠️ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | 232 s ⚠️ | 194 s ⚠️ | 180 s ✅ | 226 s ⚠️ | 250 s ⚠️ | 208 s ⚠️ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 0.9 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.7 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.8 % core ✅ | 0.8 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.8 % core ✅ | 0.8 % core ✅ | 0.8 % core ✅ | 0.9 % core ✅ | 1.3 % core ⚠️ | 2.6 % core ⚠️ | 0.6 % core ✅ | 1.0 % core ✅ | 2.9 % core ⚠️ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 315 MiB ⚠️ | 326 MiB ⚠️ | 323 MiB ⚠️ | 320 MiB ⚠️ | 356 MiB ⚠️ | 342 MiB ⚠️ | 366 MiB ⚠️ | 337 MiB ⚠️ | 334 MiB ⚠️ | 361 MiB ⚠️ | 376 MiB ⚠️ | 316 MiB ⚠️ | 287 MiB ✅ | 280 MiB ✅ | 277 MiB ✅ | 300 MiB ⚠️ | 277 MiB ✅ | 274 MiB ✅ | 359 MiB ⚠️ | 331 MiB ⚠️ | 382 MiB ⚠️ | 291 MiB ✅ | 346 MiB ⚠️ | 364 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 671 MiB ✅ | 647 MiB ✅ | 628 MiB ✅ | 641 MiB ✅ | 640 MiB ✅ | 647 MiB ✅ | 566 MiB ✅ | 584 MiB ✅ | 585 MiB ✅ | 563 MiB ✅ | 596 MiB ✅ | 573 MiB ✅ | 612 MiB ✅ | 652 MiB ✅ | 641 MiB ✅ | 642 MiB ✅ | 649 MiB ✅ | 640 MiB ✅ | 636 MiB ✅ | 657 MiB ✅ | 699 MiB ✅ | 634 MiB ✅ | 657 MiB ✅ | 646 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.3 s | 0.5 s | 0.4 s | 0.4 s | 0.6 s | 0.4 s | 0.3 s | 0.2 s | 0.2 s | 0.4 s | 0.3 s | 0.4 s | 2.0 s | 1.0 s | 3.7 s | 1.2 s | 2.6 s | 3.6 s | 0.6 s | 0.9 s | 1.5 s | 2.0 s | 1.5 s | 0.7 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 2.3 s | 4.3 s | 3.5 s | 3.3 s | 3.6 s | 3.1 s | 4.5 s | 4.3 s | 4.1 s | 4.6 s | 5.4 s | 5.0 s | 2.9 s | 4.3 s | 7.8 s | 3.3 s | 4.0 s | 5.4 s | 5.1 s | 5.8 s | 6.1 s | 5.0 s | 7.0 s | 4.2 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 201 MiB | 188 MiB | 211 MiB | 209 MiB | 156 MiB | 192 MiB | 210 MiB | 220 MiB | 235 MiB | 248 MiB | 263 MiB | 226 MiB | 206 MiB | 200 MiB | 204 MiB | 183 MiB | 186 MiB | 242 MiB | 172 MiB | 150 MiB | 164 MiB | 150 MiB | 198 MiB | 150 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 5 ❌ | 6 ❌ | 7 ❌ | 6 ❌ | 6 ❌ | 6 ❌ | 12 ❌ | 16 ❌ | 12 ❌ | 13 ❌ | 14 ❌ | 13 ❌ | 6 ❌ | 24 ❌ | 12 ❌ | 16 ❌ | 15 ❌ | 13 ❌ | 10 ❌ | 16 ❌ | 16 ❌ | 11 ❌ | 12 ❌ | 8 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 37 MiB | 41 MiB | 40 MiB | 38 MiB | 41 MiB | 39 MiB | 62 MiB | 62 MiB | 62 MiB | 62 MiB | 61 MiB | 60 MiB | 42 MiB | 41 MiB | 41 MiB | 43 MiB | 42 MiB | 41 MiB | 2287 MiB | 2287 MiB | 2285 MiB | 2286 MiB | 2306 MiB | 2306 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 29414 | 29414 | 29414 | 29414 | 29414 | 29414 | 9870 | 9737 | 8806 | 9786 | 9667 | 9177 | 1158038 | 1158038 | 1157422 | 1158038 | 1158038 | 1157758 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 | 0 |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 | 0 |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 89 ms | 179 ms | 66 ms | 44 ms | 27 ms | 123 ms | 108 ms | 651 ms | 108 ms | 1518 ms | 411 ms | 328 ms | 125 ms | 609 ms | 140 ms | 354 ms | 355 ms | 259 ms | 276 ms | 1051 ms | 4885 ms | 65 ms | 2265 ms | 277 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 6.9 s | 13 s | 4.7 s | 5.9 s | 5.7 s | 5.6 s | 8.7 s | 15 s | 10 s | 14 s | 13 s | 13 s | 9.9 s | 22 s | 24 s | 16 s | 18 s | 21 s | 17 s | 27 s | 33 s | 16 s | 27 s | 14 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 3 | 2 | 2 | 2 | 2 | 2 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 1 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 2 | 2 | 2 | 2 | 2 | 2 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.6 s | 0.3 s | 0.6 s | 0.5 s | 0.2 s | 0.4 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s | 0.3 s | 0.7 s | 1.3 s | 1.6 s | 1.1 s | 0.7 s | 1.1 s | 0.5 s | 1.5 s | 0.7 s | 1.2 s | 0.7 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 130 MiB | 128 MiB | 116 MiB | 145 MiB | 136 MiB | 128 MiB | 126 MiB | 113 MiB | 129 MiB | 118 MiB | 112 MiB | 126 MiB | 147 MiB | 147 MiB | 144 MiB | 147 MiB | 140 MiB | 148 MiB | 140 MiB | 241 MiB | 137 MiB | 251 MiB | 130 MiB | 150 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 365 ms | 586 ms | 499 ms | 471 ms | 454 ms | 379 ms | 557 ms | 489 ms | 432 ms | 1955 ms | 668 ms | 648 ms | 382 ms | 1189 ms | 1415 ms | 1192 ms | 921 ms | 736 ms | 2486 ms | 1561 ms | 1899 ms | 966 ms | 1402 ms | 910 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 1.5 s | 3.0 s | 2.8 s | 2.5 s | 2.4 s | 1.7 s | 4.2 s | 5.6 s | 3.8 s | 6.4 s | 5.7 s | 5.0 s | 1.9 s | 12 s | 7.7 s | 6.3 s | 6.9 s | 5.0 s | 10 s | 12 s | 12 s | 8.1 s | 10 s | 5.5 s |
