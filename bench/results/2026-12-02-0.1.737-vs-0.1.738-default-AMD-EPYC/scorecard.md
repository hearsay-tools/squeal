# Squeal performance scorecard

Squeal 0.1.737 vs 0.1.738 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2415 MiB/s · 2026-12-02T13:00:38.635Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 71 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 60 | 84 | 82 | 79 | 52 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.737-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.737-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.737-r3 | 500 | 3 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-3@0.1.738-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.738-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.738-r3 | 500 | 3 | 0% | 0 | ✅ | 70 | 50 | 75 | 90 | 83 | 50 |
| wt-6@0.1.737-r1 | 500 | 6 | 0% | 0 | ✅ | 62 | 50 | 75 | 70 | 67 | 50 |
| wt-6@0.1.737-r2 | 500 | 6 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-6@0.1.737-r3 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.738-r1 | 500 | 6 | 0% | 0 | ✅ | 62 | 50 | 75 | 70 | 67 | 50 |
| wt-6@0.1.738-r2 | 500 | 6 | 0% | 0 | ✅ | 75 | 63 | 88 | 90 | 83 | 50 |
| wt-6@0.1.738-r3 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| stress@0.1.737-r1 | 500 | 6 | 100% | 0 | ✅ | 64 | 50 | 75 | 60 | 83 | 50 |
| stress@0.1.737-r2 | 500 | 6 | 100% | 0 | ✅ | 68 | 63 | 75 | 70 | 83 | 50 |
| stress@0.1.737-r3 | 500 | 6 | 100% | 0 | ✅ | 60 | 50 | 75 | 40 | 83 | 50 |
| stress@0.1.738-r1 | 500 | 6 | 100% | 0 | ✅ | 64 | 50 | 75 | 60 | 83 | 50 |
| stress@0.1.738-r2 | 500 | 6 | 100% | 0 | ✅ | 64 | 50 | 75 | 60 | 83 | 50 |
| stress@0.1.738-r3 | 500 | 6 | 100% | 0 | ✅ | 64 | 50 | 75 | 60 | 83 | 50 |
| store-7g-wt3@0.1.737-r1 | 500 | 3 | 0% | 326 | ✅ | 70 | 50 | 75 | 90 | 83 | 50 |
| store-7g-wt3@0.1.737-r2 | 500 | 3 | 0% | 326 | ✅ | 64 | 50 | 75 | 80 | 67 | 50 |
| store-7g-wt3@0.1.737-r3 | 500 | 3 | 0% | 326 | ✅ | 72 | 63 | 75 | 90 | 83 | 50 |
| store-7g-wt3@0.1.738-r1 | 500 | 3 | 0% | 326 | ✅ | 66 | 63 | 75 | 90 | 50 | 50 |
| store-7g-wt3@0.1.738-r2 | 500 | 3 | 0% | 326 | ✅ | 70 | 50 | 75 | 90 | 83 | 50 |
| store-7g-wt3@0.1.738-r3 | 500 | 3 | 0% | 326 | ✅ | 69 | 63 | 75 | 90 | 67 | 50 |

## 0.1.737 compared with 0.1.738 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.737 | 3 | ✅ | 83 (80–87) |  |  |  |  |  |  |
| wt-3 | 0.1.738 | 3 | ✅ | 79 (70–87) | -3 noise | -8 | -8 | +0 | +0 | +0 |
| wt-6 | 0.1.737 | 3 | ✅ | 73 (62–80) |  |  |  |  |  |  |
| wt-6 | 0.1.738 | 3 | ✅ | 72 (62–80) | -1 noise | +0 | -4 | +0 | +0 | +0 |
| stress | 0.1.737 | 3 | ✅ | 64 (60–68) |  |  |  |  |  |  |
| stress | 0.1.738 | 3 | ✅ | 64 (64–64) | -0 noise | -4 | +0 | +3 | +0 | +0 |
| store-7g-wt3 | 0.1.737 | 3 | ✅ | 69 (64–72) |  |  |  |  |  |  |
| store-7g-wt3 | 0.1.738 | 3 | ✅ | 68 (66–70) | -1 noise | +4 | +0 | +3 | -11 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.737 | 0.1.738 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 60 ms (57–62) | 81 ms (65–112) | +34% |
| wt-3 | Hook before each tool call (slowest 5%) | 109 ms (105–113) | 157 ms (116–237) | +44% |
| wt-3 | Hook after each batch of tool calls (median) | 83 ms (82–85) | 108 ms (84–154) | +29% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 155 ms (147–159) | 201 ms (139–304) | +30% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 160 ms (117–203) | 185 ms (131–272) | +16% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 212 ms (191–233) | 242 ms (180–356) | +14% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 31 ms (9–61) | 30 ms (14–50) | -3% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 121 ms (100–152) | 179 ms (111–263) | +47% noise |
| wt-3 | `squeal status` (slowest 5%) | 226 ms (199–255) | 273 ms (189–404) | +20% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1192 ms (1179–1209) | 1264 ms (1186–1407) | +6% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.4) | 0.7 % core (0.4–1.0) | +81% |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.3–0.5) | 0.5 s (0.3–0.7) | +24% noise |
| wt-3 | Daemon memory, peak | 378 MiB (343–415) | 364 MiB (347–381) | -4% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 697 MiB (661–740) | 722 MiB (658–792) | +4% noise |
| wt-3 | Store process memory, peak | 208 MiB (201–212) | 195 MiB (177–208) | -7% noise |
| wt-3 | Store writes that held the lock over 250 ms | 3.7 (3–4) | 5.3 (3–8) | +45% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 332 ms (280–397) | 346 ms (282–429) | +4% noise |
| wt-3 | Logged lock holds, total | 1.1 s (0.8–1.4) | 1.7 s (0.8–2.8) | +49% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.2–0.6) | 0.4 s (0.2–0.6) | -3% noise |
| wt-3 | `squeal impact` memory, peak | 146 MiB (139–151) | 141 MiB (119–153) | -4% noise |
| wt-6 | Hook before each tool call (median) | 82 ms (55–121) | 106 ms (56–192) | +28% noise |
| wt-6 | Hook before each tool call (slowest 5%) | 155 ms (95–228) | 224 ms (126–395) | +45% noise |
| wt-6 | Hook after each batch of tool calls (median) | 120 ms (75–183) | 154 ms (77–288) | +28% noise |
| wt-6 | Hook after each batch of tool calls (slowest 5%) | 251 ms (162–369) | 351 ms (164–657) | +40% noise |
| wt-6 | Hook before each tool call (slowest 1%) | 199 ms (120–304) | 324 ms (225–507) | +63% noise |
| wt-6 | Hook after each batch of tool calls (slowest 1%) | 367 ms (217–592) | 461 ms (231–794) | +26% noise |
| wt-6 | Hook write wait for the daemon main thread (longest) | 147 ms (28–337) | 187 ms (20–447) | +27% noise |
| wt-6 | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 2 (0–6) | +500% noise |
| wt-6 | Hook at session start (slowest) | 275 ms (99–429) | 365 ms (127–640) | +33% noise |
| wt-6 | `squeal status` (slowest 5%) | 315 ms (187–476) | 417 ms (217–755) | +32% noise |
| wt-6 | Edit that breaks a test until the agent is told (median) | 1303 ms (1163–1486) | 1779 ms (1193–2897) | +37% noise |
| wt-6 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-6 | CPU with no edits: the busiest daemon, plus the store process | 0.8 % core (0.4–1.3) | 0.8 % core (0.6–1.2) | +6% noise |
| wt-6 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.4) | 0.5 s (0.2–1.1) | +65% noise |
| wt-6 | Daemon memory, peak | 396 MiB (384–410) | 371 MiB (351–394) | -6% noise |
| wt-6 | Daemon with its test runs, memory per worktree, peak | 642 MiB (610–664) | 656 MiB (632–703) | +2% noise |
| wt-6 | Store process memory, peak | 281 MiB (263–298) | 271 MiB (264–280) | -4% noise |
| wt-6 | Store writes that held the lock over 250 ms | 13 (9–18) | 12 (10–14) | -10% noise |
| wt-6 | Longest logged lock hold (only holds over 250 ms are logged) | 373 ms (315–479) | 614 ms (380–741) | +65% noise |
| wt-6 | Logged lock holds, total | 4.2 s (2.5–6.2) | 4.4 s (3.1–6.2) | +3% noise |
| wt-6 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.3 s (0.2–0.4) | -1% noise |
| wt-6 | `squeal impact` memory, peak | 131 MiB (119–146) | 145 MiB (130–160) | +11% noise |
| stress | Hook before each tool call (median) | 140 ms (108–185) | 129 ms (121–135) | -8% noise |
| stress | Hook before each tool call (slowest 5%) | 250 ms (195–337) | 240 ms (219–274) | -4% noise |
| stress | Hook after each batch of tool calls (median) | 190 ms (153–248) | 169 ms (156–178) | -11% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 350 ms (269–456) | 290 ms (250–315) | -17% noise |
| stress | Hook before each tool call (slowest 1%) | 368 ms (266–549) | 340 ms (294–392) | -7% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 469 ms (339–656) | 418 ms (393–448) | -11% noise |
| stress | Hook write wait for the daemon main thread (longest) | 387 ms (122–543) | 184 ms (56–296) | -53% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 0.7 (0–1) | 0.7 (0–2) | +0% noise |
| stress | Hook at session start (slowest) | 295 ms (260–340) | 324 ms (290–369) | +10% noise |
| stress | `squeal status` (slowest 5%) | 489 ms (329–688) | 433 ms (384–469) | -11% noise |
| stress | Edit that breaks a test until the agent is told (median) | 3835 ms (2604–5309) | 3509 ms (3113–3749) | -8% noise |
| stress | Edits with a verdict within the 60 s agents wait | 99 % (98–100) | 100 % | +1% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.6) | 0.4 % core (0.3–0.5) | -5% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.6–1.2) | 1.1 s (0.6–1.5) | +17% noise |
| stress | Daemon memory, peak | 324 MiB (308–349) | 319 MiB (308–326) | -2% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 719 MiB (701–744) | 726 MiB (719–735) | +1% noise |
| stress | Store process memory, peak | 215 MiB (211–217) | 221 MiB (218–223) | +3% |
| stress | Store writes that held the lock over 250 ms | 6.3 (4–9) | 6.3 (6–7) | +0% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 483 ms (339–583) | 453 ms (356–545) | -6% noise |
| stress | Logged lock holds, total | 2.3 s (1.2–3.2) | 2.1 s (2.0–2.1) | -7% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.5) | 0.5 s (0.3–0.7) | +21% noise |
| stress | `squeal impact` memory, peak | 123 MiB (107–131) | 132 MiB (130–134) | +7% noise |
| store-7g-wt3 | Hook before each tool call (median) | 93 ms (73–126) | 87 ms (74–94) | -6% noise |
| store-7g-wt3 | Hook before each tool call (slowest 5%) | 225 ms (179–266) | 195 ms (183–217) | -13% noise |
| store-7g-wt3 | Hook after each batch of tool calls (median) | 147 ms (125–190) | 117 ms (95–141) | -21% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 5%) | 426 ms (310–628) | 361 ms (321–435) | -15% noise |
| store-7g-wt3 | Hook before each tool call (slowest 1%) | 317 ms (265–409) | 281 ms (224–318) | -11% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 1%) | 705 ms (424–1195) | 482 ms (409–561) | -32% noise |
| store-7g-wt3 | Hook write wait for the daemon main thread (longest) | 195 ms (175–232) | 177 ms (125–228) | -9% noise |
| store-7g-wt3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| store-7g-wt3 | Hook at session start (slowest) | 304 ms (169–452) | 216 ms (130–348) | -29% noise |
| store-7g-wt3 | `squeal status` (slowest 5%) | 494 ms (347–569) | 443 ms (333–499) | -10% noise |
| store-7g-wt3 | Edit that breaks a test until the agent is told (median) | 1519 ms (1243–1976) | 1313 ms (1216–1466) | -14% noise |
| store-7g-wt3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| store-7g-wt3 | CPU with no edits: the busiest daemon, plus the store process | 0.8 % core (0.4–1.4) | 2.7 % core (0.8–5.6) | +218% noise |
| store-7g-wt3 | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.6–1.1) | 0.6 s (0.4–0.7) | -29% noise |
| store-7g-wt3 | Daemon memory, peak | 428 MiB (413–453) | 416 MiB (394–442) | -3% noise |
| store-7g-wt3 | Daemon with its test runs, memory per worktree, peak | 696 MiB (681–705) | 740 MiB (724–761) | +6% |
| store-7g-wt3 | Store process memory, peak | 187 MiB (163–201) | 201 MiB (199–203) | +7% noise |
| store-7g-wt3 | Store writes that held the lock over 250 ms | 12 (9–14) | 11 (8–15) | -8% noise |
| store-7g-wt3 | Longest logged lock hold (only holds over 250 ms are logged) | 2003 ms (1522–2894) | 1179 ms (852–1406) | -41% |
| store-7g-wt3 | Logged lock holds, total | 9.7 s (9.0–10) | 6.7 s (5.9–7.3) | -31% |
| store-7g-wt3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.7 s (0.4–1.0) | 0.4 s (0.4–0.5) | -38% noise |
| store-7g-wt3 | `squeal impact` memory, peak | 143 MiB (137–153) | 143 MiB (137–147) | +0% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: wt-3@0.1.737-r1 113 ms ⚠️, wt-3@0.1.737-r2 105 ms ⚠️, wt-3@0.1.737-r3 110 ms ⚠️, wt-3@0.1.738-r1 119 ms ⚠️, wt-3@0.1.738-r2 116 ms ⚠️, wt-3@0.1.738-r3 237 ms ❌, wt-6@0.1.737-r1 228 ms ❌, wt-6@0.1.737-r2 141 ms ⚠️, wt-6@0.1.737-r3 95 ms ⚠️, wt-6@0.1.738-r1 395 ms ❌, wt-6@0.1.738-r2 153 ms ⚠️, wt-6@0.1.738-r3 126 ms ⚠️, stress@0.1.737-r1 217 ms ❌, stress@0.1.737-r2 195 ms ⚠️, stress@0.1.737-r3 337 ms ❌, stress@0.1.738-r1 274 ms ❌, stress@0.1.738-r2 219 ms ❌, stress@0.1.738-r3 227 ms ❌, store-7g-wt3@0.1.737-r1 232 ms ❌, store-7g-wt3@0.1.737-r2 266 ms ❌, store-7g-wt3@0.1.737-r3 179 ms ⚠️, store-7g-wt3@0.1.738-r1 185 ms ⚠️, store-7g-wt3@0.1.738-r2 217 ms ❌, store-7g-wt3@0.1.738-r3 183 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: wt-3@0.1.737-r1 147 ms ⚠️, wt-3@0.1.737-r2 159 ms ⚠️, wt-3@0.1.737-r3 158 ms ⚠️, wt-3@0.1.738-r1 139 ms ⚠️, wt-3@0.1.738-r2 162 ms ⚠️, wt-3@0.1.738-r3 304 ms ❌, wt-6@0.1.737-r1 369 ms ❌, wt-6@0.1.737-r2 223 ms ❌, wt-6@0.1.737-r3 162 ms ⚠️, wt-6@0.1.738-r1 657 ms ❌, wt-6@0.1.738-r2 231 ms ❌, wt-6@0.1.738-r3 164 ms ⚠️, stress@0.1.737-r1 326 ms ❌, stress@0.1.737-r2 269 ms ❌, stress@0.1.737-r3 456 ms ❌, stress@0.1.738-r1 315 ms ❌, stress@0.1.738-r2 250 ms ❌, stress@0.1.738-r3 304 ms ❌, store-7g-wt3@0.1.737-r1 310 ms ❌, store-7g-wt3@0.1.737-r2 628 ms ❌, store-7g-wt3@0.1.737-r3 340 ms ❌, store-7g-wt3@0.1.738-r1 321 ms ❌, store-7g-wt3@0.1.738-r2 435 ms ❌, store-7g-wt3@0.1.738-r3 328 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 15 of 24 cells: wt-3@0.1.738-r3 404 ms ⚠️, wt-6@0.1.737-r1 476 ms ⚠️, wt-6@0.1.738-r1 755 ms ⚠️, stress@0.1.737-r1 450 ms ⚠️, stress@0.1.737-r2 329 ms ⚠️, stress@0.1.737-r3 688 ms ⚠️, stress@0.1.738-r1 469 ms ⚠️, stress@0.1.738-r2 384 ms ⚠️, stress@0.1.738-r3 445 ms ⚠️, store-7g-wt3@0.1.737-r1 567 ms ⚠️, store-7g-wt3@0.1.737-r2 569 ms ⚠️, store-7g-wt3@0.1.737-r3 347 ms ⚠️, store-7g-wt3@0.1.738-r1 496 ms ⚠️, store-7g-wt3@0.1.738-r2 333 ms ⚠️, store-7g-wt3@0.1.738-r3 499 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 16 of 24 cells: wt-3@0.1.738-r3 377 ms ⚠️, wt-6@0.1.737-r1 439 ms ⚠️, wt-6@0.1.738-r1 797 ms ⚠️, wt-6@0.1.738-r2 405 ms ⚠️, stress@0.1.737-r1 482 ms ⚠️, stress@0.1.737-r2 328 ms ⚠️, stress@0.1.737-r3 635 ms ⚠️, stress@0.1.738-r1 478 ms ⚠️, stress@0.1.738-r2 428 ms ⚠️, stress@0.1.738-r3 429 ms ⚠️, store-7g-wt3@0.1.737-r1 541 ms ⚠️, store-7g-wt3@0.1.737-r2 669 ms ⚠️, store-7g-wt3@0.1.737-r3 331 ms ⚠️, store-7g-wt3@0.1.738-r1 361 ms ⚠️, store-7g-wt3@0.1.738-r2 423 ms ⚠️, store-7g-wt3@0.1.738-r3 461 ms ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 5 of 24 cells: stress@0.1.737-r1 3591 ms ⚠️, stress@0.1.737-r3 5309 ms ⚠️, stress@0.1.738-r1 3666 ms ⚠️, stress@0.1.738-r2 3113 ms ⚠️, stress@0.1.738-r3 3749 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 1 of 24 cells: stress@0.1.737-r3 4434 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 9 of 24 cells: wt-6@0.1.737-r1 10422 ms ⚠️, wt-6@0.1.738-r1 16919 ms ⚠️, stress@0.1.737-r1 25149 ms ⚠️, stress@0.1.737-r2 20111 ms ⚠️, stress@0.1.737-r3 37930 ms ❌, stress@0.1.738-r1 22222 ms ⚠️, stress@0.1.738-r2 18115 ms ⚠️, stress@0.1.738-r3 19386 ms ⚠️, store-7g-wt3@0.1.737-r2 10151 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 20 of 24 cells: wt-3@0.1.737-r3 195 s ⚠️, wt-3@0.1.738-r3 231 s ⚠️, wt-6@0.1.737-r1 late ❌, wt-6@0.1.737-r2 263 s ⚠️, wt-6@0.1.737-r3 253 s ⚠️, wt-6@0.1.738-r1 late ❌, wt-6@0.1.738-r2 254 s ⚠️, wt-6@0.1.738-r3 239 s ⚠️, stress@0.1.737-r1 late ❌, stress@0.1.737-r2 late ❌, stress@0.1.737-r3 late ❌, stress@0.1.738-r1 late ❌, stress@0.1.738-r2 late ❌, stress@0.1.738-r3 late ❌, store-7g-wt3@0.1.737-r1 198 s ⚠️, store-7g-wt3@0.1.737-r2 228 s ⚠️, store-7g-wt3@0.1.737-r3 216 s ⚠️, store-7g-wt3@0.1.738-r1 185 s ⚠️, store-7g-wt3@0.1.738-r2 225 s ⚠️, store-7g-wt3@0.1.738-r3 189 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 5 of 24 cells: wt-6@0.1.737-r1 1.3 % core ⚠️, wt-6@0.1.738-r1 1.2 % core ⚠️, store-7g-wt3@0.1.737-r2 1.4 % core ⚠️, store-7g-wt3@0.1.738-r1 5.6 % core ❌, store-7g-wt3@0.1.738-r3 1.7 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: wt-3@0.1.737-r1 375 MiB ⚠️, wt-3@0.1.737-r2 343 MiB ⚠️, wt-3@0.1.737-r3 415 MiB ⚠️, wt-3@0.1.738-r1 381 MiB ⚠️, wt-3@0.1.738-r2 365 MiB ⚠️, wt-3@0.1.738-r3 347 MiB ⚠️, wt-6@0.1.737-r1 410 MiB ⚠️, wt-6@0.1.737-r2 393 MiB ⚠️, wt-6@0.1.737-r3 384 MiB ⚠️, wt-6@0.1.738-r1 367 MiB ⚠️, wt-6@0.1.738-r2 351 MiB ⚠️, wt-6@0.1.738-r3 394 MiB ⚠️, stress@0.1.737-r1 308 MiB ⚠️, stress@0.1.737-r2 349 MiB ⚠️, stress@0.1.737-r3 315 MiB ⚠️, stress@0.1.738-r1 308 MiB ⚠️, stress@0.1.738-r2 326 MiB ⚠️, stress@0.1.738-r3 323 MiB ⚠️, store-7g-wt3@0.1.737-r1 453 MiB ⚠️, store-7g-wt3@0.1.737-r2 418 MiB ⚠️, store-7g-wt3@0.1.737-r3 413 MiB ⚠️, store-7g-wt3@0.1.738-r1 442 MiB ⚠️, store-7g-wt3@0.1.738-r2 394 MiB ⚠️, store-7g-wt3@0.1.738-r3 411 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 24 of 24 cells: wt-3@0.1.737-r1 3 ⚠️, wt-3@0.1.737-r2 4 ❌, wt-3@0.1.737-r3 4 ❌, wt-3@0.1.738-r1 3 ⚠️, wt-3@0.1.738-r2 5 ❌, wt-3@0.1.738-r3 8 ❌, wt-6@0.1.737-r1 18 ❌, wt-6@0.1.737-r2 13 ❌, wt-6@0.1.737-r3 9 ❌, wt-6@0.1.738-r1 14 ❌, wt-6@0.1.738-r2 10 ❌, wt-6@0.1.738-r3 12 ❌, stress@0.1.737-r1 6 ❌, stress@0.1.737-r2 4 ❌, stress@0.1.737-r3 9 ❌, stress@0.1.738-r1 6 ❌, stress@0.1.738-r2 7 ❌, stress@0.1.738-r3 6 ❌, store-7g-wt3@0.1.737-r1 14 ❌, store-7g-wt3@0.1.737-r2 14 ❌, store-7g-wt3@0.1.737-r3 9 ❌, store-7g-wt3@0.1.738-r1 15 ❌, store-7g-wt3@0.1.738-r2 8 ❌, store-7g-wt3@0.1.738-r3 11 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.737-r1: SHA-256 2327→2091 MiB/s, steal 0.5%
- wt-3@0.1.737-r2: SHA-256 2139→2245 MiB/s, steal 0.7%
- wt-3@0.1.737-r3: SHA-256 2300→2283 MiB/s, steal 0.7%
- wt-3@0.1.738-r1: SHA-256 2096→2369 MiB/s, steal 0.3%
- wt-3@0.1.738-r2: SHA-256 2419→2113 MiB/s, steal 0.8%
- wt-3@0.1.738-r3: SHA-256 2088→2179 MiB/s, steal 4.0%
- wt-6@0.1.737-r1: SHA-256 2133→1996 MiB/s, steal 5.8%
- wt-6@0.1.737-r2: SHA-256 2134→2338 MiB/s, steal 0.5%
- wt-6@0.1.737-r3: SHA-256 2403→2400 MiB/s, steal 0.2%
- wt-6@0.1.738-r1: SHA-256 2272→2087 MiB/s, steal 10.5%
- wt-6@0.1.738-r2: SHA-256 2331→2357 MiB/s, steal 0.4%
- wt-6@0.1.738-r3: SHA-256 2391→2379 MiB/s, steal 0.2%
- stress@0.1.737-r1: SHA-256 2357→2297 MiB/s, steal 0.1%
- stress@0.1.737-r2: SHA-256 2355→2417 MiB/s, steal 0.0%
- stress@0.1.737-r3: SHA-256 2299→2492 MiB/s, steal 0.2%
- stress@0.1.738-r1: SHA-256 2252→2248 MiB/s, steal 0.0%
- stress@0.1.738-r2: SHA-256 2343→2307 MiB/s, steal 0.0%
- stress@0.1.738-r3: SHA-256 2470→2325 MiB/s, steal 0.1%
- store-7g-wt3@0.1.737-r1: SHA-256 2214→1979 MiB/s, steal 11.5%
- store-7g-wt3@0.1.737-r2: SHA-256 2077→2097 MiB/s, steal 17.5%
- store-7g-wt3@0.1.737-r3: SHA-256 2114→2064 MiB/s, steal 4.7%
- store-7g-wt3@0.1.738-r1: SHA-256 2299→2193 MiB/s, steal 11.6%
- store-7g-wt3@0.1.738-r2: SHA-256 2100→2072 MiB/s, steal 6.2%
- store-7g-wt3@0.1.738-r3: SHA-256 2079→2196 MiB/s, steal 2.8%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.737-r1 | wt-3@0.1.737-r2 | wt-3@0.1.737-r3 | wt-3@0.1.738-r1 | wt-3@0.1.738-r2 | wt-3@0.1.738-r3 | wt-6@0.1.737-r1 | wt-6@0.1.737-r2 | wt-6@0.1.737-r3 | wt-6@0.1.738-r1 | wt-6@0.1.738-r2 | wt-6@0.1.738-r3 | stress@0.1.737-r1 | stress@0.1.737-r2 | stress@0.1.737-r3 | stress@0.1.738-r1 | stress@0.1.738-r2 | stress@0.1.738-r3 | store-7g-wt3@0.1.737-r1 | store-7g-wt3@0.1.737-r2 | store-7g-wt3@0.1.737-r3 | store-7g-wt3@0.1.738-r1 | store-7g-wt3@0.1.738-r2 | store-7g-wt3@0.1.738-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 62 ms | 62 ms | 57 ms | 65 ms | 65 ms | 112 ms | 121 ms | 72 ms | 55 ms | 192 ms | 69 ms | 56 ms | 126 ms | 108 ms | 185 ms | 131 ms | 121 ms | 135 ms | 73 ms | 126 ms | 80 ms | 94 ms | 94 ms | 74 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 113 ms ⚠️ | 105 ms ⚠️ | 110 ms ⚠️ | 119 ms ⚠️ | 116 ms ⚠️ | 237 ms ❌ | 228 ms ❌ | 141 ms ⚠️ | 95 ms ⚠️ | 395 ms ❌ | 153 ms ⚠️ | 126 ms ⚠️ | 217 ms ❌ | 195 ms ⚠️ | 337 ms ❌ | 274 ms ❌ | 219 ms ❌ | 227 ms ❌ | 232 ms ❌ | 266 ms ❌ | 179 ms ⚠️ | 185 ms ⚠️ | 217 ms ❌ | 183 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 83 ms | 85 ms | 82 ms | 85 ms | 84 ms | 154 ms | 183 ms | 103 ms | 75 ms | 288 ms | 96 ms | 77 ms | 170 ms | 153 ms | 248 ms | 178 ms | 156 ms | 172 ms | 125 ms | 190 ms | 126 ms | 114 ms | 141 ms | 95 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 147 ms ⚠️ | 159 ms ⚠️ | 158 ms ⚠️ | 139 ms ⚠️ | 162 ms ⚠️ | 304 ms ❌ | 369 ms ❌ | 223 ms ❌ | 162 ms ⚠️ | 657 ms ❌ | 231 ms ❌ | 164 ms ⚠️ | 326 ms ❌ | 269 ms ❌ | 456 ms ❌ | 315 ms ❌ | 250 ms ❌ | 304 ms ❌ | 310 ms ❌ | 628 ms ❌ | 340 ms ❌ | 321 ms ❌ | 435 ms ❌ | 328 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 158 ms | 117 ms | 203 ms | 131 ms | 153 ms | 272 ms | 304 ms | 173 ms | 120 ms | 507 ms | 240 ms | 225 ms | 289 ms | 266 ms | 549 ms | 392 ms | 334 ms | 294 ms | 265 ms | 409 ms | 276 ms | 224 ms | 302 ms | 318 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 209 ms | 129 ms | 227 ms | 136 ms | 185 ms | 276 ms | 310 ms | 175 ms | 176 ms | 648 ms | 253 ms | 321 ms | 300 ms | 361 ms | 624 ms | 432 ms | 391 ms | 312 ms | 275 ms | 498 ms | 287 ms | 260 ms | 346 ms | 488 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 191 ms | 213 ms | 233 ms | 190 ms | 180 ms | 356 ms | 592 ms | 293 ms | 217 ms | 794 ms | 359 ms | 231 ms | 412 ms | 339 ms | 656 ms | 393 ms | 413 ms | 448 ms | 496 ms | 1195 ms | 424 ms | 409 ms | 561 ms | 477 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 208 ms | 217 ms | 249 ms | 222 ms | 199 ms | 412 ms | 632 ms | 353 ms | 230 ms | 824 ms | 454 ms | 299 ms | 849 ms | 409 ms | 843 ms | 530 ms | 618 ms | 552 ms | 724 ms | 1785 ms | 493 ms | 428 ms | 594 ms | 483 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 22 ms | 9 ms | 61 ms | 14 ms | 25 ms | 50 ms | 337 ms | 77 ms | 28 ms | 447 ms | 95 ms | 20 ms | 543 ms | 122 ms | 495 ms | 199 ms | 56 ms | 296 ms | 232 ms | 179 ms | 175 ms | 125 ms | 228 ms | 179 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 22 ms | 9 ms | 61 ms | 14 ms | 25 ms | 50 ms | 337 ms | 77 ms | 28 ms | 447 ms | 95 ms | 20 ms | 543 ms | 122 ms | 495 ms | 199 ms | 56 ms | 296 ms | 232 ms | 179 ms | 175 ms | 125 ms | 228 ms | 179 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 6 | 0 | 0 | 1 | 0 | 1 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 152 ms ✅ | 112 ms ✅ | 100 ms ✅ | 161 ms ✅ | 111 ms ✅ | 263 ms ✅ | 429 ms ✅ | 296 ms ✅ | 99 ms ✅ | 640 ms ✅ | 327 ms ✅ | 127 ms ✅ | 260 ms ✅ | 286 ms ✅ | 340 ms ✅ | 290 ms ✅ | 313 ms ✅ | 369 ms ✅ | 452 ms ✅ | 289 ms ✅ | 169 ms ✅ | 348 ms ✅ | 171 ms ✅ | 130 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 196 ms ✅ | 139 ms ✅ | 414 ms ✅ | 138 ms ✅ | 225 ms ✅ | 310 ms ✅ | 170 ms ✅ | 186 ms ✅ | 270 ms ✅ | 527 ms ✅ | 190 ms ✅ | 139 ms ✅ | 371 ms ✅ | 292 ms ✅ | 213 ms ✅ | 264 ms ✅ | 225 ms ✅ | 322 ms ✅ | 655 ms ✅ | 611 ms ✅ | 360 ms ✅ | 322 ms ✅ | 363 ms ✅ | 169 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 255 ms ✅ | 225 ms ✅ | 199 ms ✅ | 225 ms ✅ | 189 ms ✅ | 404 ms ⚠️ | 476 ms ⚠️ | 284 ms ✅ | 187 ms ✅ | 755 ms ⚠️ | 280 ms ✅ | 217 ms ✅ | 450 ms ⚠️ | 329 ms ⚠️ | 688 ms ⚠️ | 469 ms ⚠️ | 384 ms ⚠️ | 445 ms ⚠️ | 567 ms ⚠️ | 569 ms ⚠️ | 347 ms ⚠️ | 496 ms ⚠️ | 333 ms ⚠️ | 499 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 212 ms ✅ | 205 ms ✅ | 185 ms ✅ | 270 ms ✅ | 174 ms ✅ | 377 ms ⚠️ | 439 ms ⚠️ | 283 ms ✅ | 158 ms ✅ | 797 ms ⚠️ | 405 ms ⚠️ | 203 ms ✅ | 482 ms ⚠️ | 328 ms ⚠️ | 635 ms ⚠️ | 478 ms ⚠️ | 428 ms ⚠️ | 429 ms ⚠️ | 541 ms ⚠️ | 669 ms ⚠️ | 331 ms ⚠️ | 361 ms ⚠️ | 423 ms ⚠️ | 461 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 371 ms ✅ | 474 ms ✅ | 380 ms ✅ | 397 ms ✅ | 396 ms ✅ | 801 ms ✅ | 459 ms ✅ | 569 ms ✅ | 368 ms ✅ | 752 ms ✅ | 515 ms ✅ | 406 ms ✅ | 902 ms ✅ | 680 ms ✅ | 813 ms ✅ | 908 ms ✅ | 744 ms ✅ | 821 ms ✅ | 440 ms ✅ | 1522 ms ✅ | 423 ms ✅ | 744 ms ✅ | 356 ms ✅ | 320 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 386 ms ✅ | 379 ms ✅ | 275 ms ✅ | 327 ms ✅ | 303 ms ✅ | 638 ms ✅ | 710 ms ✅ | 488 ms ✅ | 393 ms ✅ | 929 ms ✅ | 586 ms ✅ | 786 ms ✅ | 825 ms ✅ | 976 ms ✅ | 1472 ms ✅ | 1104 ms ✅ | 1078 ms ✅ | 983 ms ✅ | 439 ms ✅ | 1016 ms ✅ | 393 ms ✅ | 701 ms ✅ | 400 ms ✅ | 300 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 51 s | 52 s | 47 s | 50 s | 43 s | 82 s | 57 s | 54 s | 39 s | 85 s | 58 s | 50 s | 317 s | 284 s | 351 s | 311 s | 271 s | 242 s | 69 s | 63 s | 61 s | 56 s | 61 s | 50 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1188 ms ✅ | 1179 ms ✅ | 1209 ms ✅ | 1186 ms ✅ | 1199 ms ✅ | 1407 ms ✅ | 1486 ms ✅ | 1260 ms ✅ | 1163 ms ✅ | 2897 ms ✅ | 1248 ms ✅ | 1193 ms ✅ | 3591 ms ⚠️ | 2604 ms ✅ | 5309 ms ⚠️ | 3666 ms ⚠️ | 3113 ms ⚠️ | 3749 ms ⚠️ | 1243 ms ✅ | 1976 ms ✅ | 1338 ms ✅ | 1256 ms ✅ | 1466 ms ✅ | 1216 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1524 ms ✅ | 1506 ms ✅ | 1511 ms ✅ | 1569 ms ✅ | 1510 ms ✅ | 1900 ms ✅ | 1999 ms ✅ | 1637 ms ✅ | 1499 ms ✅ | 2534 ms ✅ | 1624 ms ✅ | 1546 ms ✅ | 2934 ms ✅ | 2867 ms ✅ | 4434 ms ⚠️ | 2963 ms ✅ | 2896 ms ✅ | 2957 ms ✅ | 1729 ms ✅ | 1975 ms ✅ | 1645 ms ✅ | 1739 ms ✅ | 1764 ms ✅ | 1657 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4608 ms ✅ | 5197 ms ✅ | 4594 ms ✅ | 5156 ms ✅ | 4661 ms ✅ | 8149 ms ✅ | 10422 ms ⚠️ | 5786 ms ✅ | 4624 ms ✅ | 16919 ms ⚠️ | 5952 ms ✅ | 5698 ms ✅ | 25149 ms ⚠️ | 20111 ms ⚠️ | 37930 ms ❌ | 22222 ms ⚠️ | 18115 ms ⚠️ | 19386 ms ⚠️ | 5245 ms ✅ | 10151 ms ⚠️ | 5346 ms ✅ | 8356 ms ✅ | 6892 ms ✅ | 5852 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 98 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 132 s ✅ | 124 s ✅ | 195 s ⚠️ | 124 s ✅ | 153 s ✅ | 231 s ⚠️ | late ❌ | 263 s ⚠️ | 253 s ⚠️ | late ❌ | 254 s ⚠️ | 239 s ⚠️ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | 198 s ⚠️ | 228 s ⚠️ | 216 s ⚠️ | 185 s ⚠️ | 225 s ⚠️ | 189 s ⚠️ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 1.0 % core ✅ | 1.3 % core ⚠️ | 0.4 % core ✅ | 0.5 % core ✅ | 1.2 % core ⚠️ | 0.7 % core ✅ | 0.6 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.7 % core ✅ | 1.4 % core ⚠️ | 0.4 % core ✅ | 5.6 % core ❌ | 0.8 % core ✅ | 1.7 % core ⚠️ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 375 MiB ⚠️ | 343 MiB ⚠️ | 415 MiB ⚠️ | 381 MiB ⚠️ | 365 MiB ⚠️ | 347 MiB ⚠️ | 410 MiB ⚠️ | 393 MiB ⚠️ | 384 MiB ⚠️ | 367 MiB ⚠️ | 351 MiB ⚠️ | 394 MiB ⚠️ | 308 MiB ⚠️ | 349 MiB ⚠️ | 315 MiB ⚠️ | 308 MiB ⚠️ | 326 MiB ⚠️ | 323 MiB ⚠️ | 453 MiB ⚠️ | 418 MiB ⚠️ | 413 MiB ⚠️ | 442 MiB ⚠️ | 394 MiB ⚠️ | 411 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 740 MiB ✅ | 661 MiB ✅ | 690 MiB ✅ | 792 MiB ✅ | 658 MiB ✅ | 716 MiB ✅ | 664 MiB ✅ | 653 MiB ✅ | 610 MiB ✅ | 703 MiB ✅ | 633 MiB ✅ | 632 MiB ✅ | 744 MiB ✅ | 701 MiB ✅ | 712 MiB ✅ | 719 MiB ✅ | 724 MiB ✅ | 735 MiB ✅ | 681 MiB ✅ | 702 MiB ✅ | 705 MiB ✅ | 761 MiB ✅ | 724 MiB ✅ | 735 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.3 s | 0.3 s | 0.5 s | 0.3 s | 0.5 s | 0.7 s | 0.4 s | 0.2 s | 0.3 s | 1.1 s | 0.2 s | 0.2 s | 1.2 s | 0.6 s | 1.0 s | 1.5 s | 0.6 s | 1.1 s | 1.1 s | 0.7 s | 0.6 s | 0.5 s | 0.7 s | 0.4 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 2.2 s | 2.5 s | 3.2 s | 2.6 s | 2.7 s | 5.8 s | 7.2 s | 4.7 s | 3.7 s | 12 s | 4.7 s | 3.8 s | 3.4 s | 2.9 s | 4.8 s | 3.5 s | 3.0 s | 3.4 s | 3.9 s | 6.5 s | 4.9 s | 3.8 s | 3.9 s | 3.4 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 212 MiB | 212 MiB | 201 MiB | 198 MiB | 208 MiB | 177 MiB | 263 MiB | 298 MiB | 282 MiB | 264 MiB | 268 MiB | 280 MiB | 217 MiB | 211 MiB | 217 MiB | 218 MiB | 223 MiB | 221 MiB | 201 MiB | 163 MiB | 197 MiB | 199 MiB | 203 MiB | 201 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 3 ⚠️ | 4 ❌ | 4 ❌ | 3 ⚠️ | 5 ❌ | 8 ❌ | 18 ❌ | 13 ❌ | 9 ❌ | 14 ❌ | 10 ❌ | 12 ❌ | 6 ❌ | 4 ❌ | 9 ❌ | 6 ❌ | 7 ❌ | 6 ❌ | 14 ❌ | 14 ❌ | 9 ❌ | 15 ❌ | 8 ❌ | 11 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 39 MiB | 39 MiB | 38 MiB | 36 MiB | 38 MiB | 36 MiB | 63 MiB | 65 MiB | 64 MiB | 54 MiB | 64 MiB | 64 MiB | 43 MiB | 46 MiB | 42 MiB | 44 MiB | 44 MiB | 45 MiB | 2306 MiB | 2171 MiB | 2154 MiB | 2302 MiB | 2286 MiB | 2305 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 29414 | 29414 | 29414 | 22162 | 29414 | 29414 | 9884 | 10535 | 10346 | 10416 | 10675 | 9982 | 1158038 | 1158038 | 1158038 | 1156806 | 1158038 | 1157310 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 | 0 |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 | 0 |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 70 ms | 83 ms | 31 ms | 35 ms | 58 ms | 40 ms | 299 ms | 87 ms | 62 ms | 225 ms | 63 ms | 1122 ms | 98 ms | 164 ms | 266 ms | 161 ms | 105 ms | 162 ms | 189 ms | 1703 ms | 51 ms | 543 ms | 105 ms | 360 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 4.6 s | 5.0 s | 5.8 s | 4.5 s | 5.2 s | 11 s | 19 s | 9.5 s | 7.4 s | 27 s | 9.2 s | 20 s | 12 s | 11 s | 18 s | 13 s | 11 s | 14 s | 12 s | 23 s | 18 s | 14 s | 10 s | 12 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 2 | 3 | 3 | 3 | 3 | 26 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 1 | 1 | 1 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | 2 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.2 s | 0.6 s | 0.2 s | 0.3 s | 0.6 s | 0.3 s | 0.3 s | 0.3 s | 0.4 s | 0.3 s | 0.2 s | 0.5 s | 0.4 s | 0.3 s | 0.3 s | 0.4 s | 0.7 s | 0.7 s | 0.4 s | 1.0 s | 0.5 s | 0.5 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 148 MiB | 139 MiB | 151 MiB | 153 MiB | 119 MiB | 150 MiB | 119 MiB | 146 MiB | 128 MiB | 130 MiB | 145 MiB | 160 MiB | 131 MiB | 131 MiB | 107 MiB | 134 MiB | 131 MiB | 130 MiB | 153 MiB | 138 MiB | 137 MiB | 147 MiB | 145 MiB | 137 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 280 ms | 319 ms | 397 ms | 282 ms | 326 ms | 429 ms | 479 ms | 325 ms | 315 ms | 720 ms | 380 ms | 741 ms | 583 ms | 339 ms | 528 ms | 545 ms | 356 ms | 459 ms | 1592 ms | 1522 ms | 2894 ms | 852 ms | 1406 ms | 1280 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.8 s | 1.2 s | 1.4 s | 0.8 s | 1.5 s | 2.8 s | 6.2 s | 3.9 s | 2.5 s | 6.2 s | 3.1 s | 3.8 s | 2.3 s | 1.2 s | 3.2 s | 2.1 s | 2.1 s | 2.0 s | 9.0 s | 9.9 s | 10 s | 7.3 s | 5.9 s | 6.9 s |
