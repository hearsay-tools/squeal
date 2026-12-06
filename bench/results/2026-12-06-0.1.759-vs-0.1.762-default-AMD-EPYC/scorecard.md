# Squeal performance scorecard

Squeal 0.1.759 vs 0.1.762 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1362 MiB/s · 2026-12-06T00:03:52.345Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 76 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 64 | 80 | 96 | 75 | 63 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.759-r1 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 63 | 100 | 83 | 75 |
| ref@0.1.759-r2 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.759-r3 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ref@0.1.762-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.762-r2 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ref@0.1.762-r3 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| size-l@0.1.759-r1 | 2000 | 1 | 0% | 0 | ✅ | 63 | 63 | 63 | 90 | 50 | 50 |
| size-l@0.1.759-r2 | 2000 | 1 | 0% | 0 | ✅ | 63 | 63 | 63 | 90 | 50 | 50 |
| size-l@0.1.759-r3 | 2000 | 1 | 0% | 0 | ✅ | 63 | 63 | 63 | 90 | 50 | 50 |
| size-l@0.1.762-r1 | 2000 | 1 | 0% | 0 | ✅ | 63 | 63 | 63 | 90 | 50 | 50 |
| size-l@0.1.762-r2 | 2000 | 1 | 0% | 0 | ✅ | 63 | 63 | 63 | 90 | 50 | 50 |
| size-l@0.1.762-r3 | 2000 | 1 | 0% | 0 | ✅ | 63 | 63 | 63 | 90 | 50 | 50 |
| wt-3@0.1.759-r1 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-3@0.1.759-r2 | 500 | 3 | 0% | 0 | ✅ | 75 | 63 | 88 | 90 | 83 | 50 |
| wt-3@0.1.759-r3 | 500 | 3 | 0% | 0 | ✅ | 72 | 50 | 75 | 100 | 83 | 50 |
| wt-3@0.1.762-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.762-r2 | 500 | 3 | 0% | 0 | ✅ | 70 | 50 | 75 | 90 | 83 | 50 |
| wt-3@0.1.762-r3 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| load-50@0.1.759-r1 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.759-r2 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.759-r3 | 500 | 1 | 50% | 0 | ✅ | 79 | 63 | 75 | 100 | 83 | 75 |
| load-50@0.1.762-r1 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.762-r2 | 500 | 1 | 50% | 0 | ✅ | 79 | 63 | 75 | 100 | 83 | 75 |
| load-50@0.1.762-r3 | 500 | 1 | 50% | 0 | ✅ | 79 | 63 | 75 | 100 | 83 | 75 |

## 0.1.759 compared with 0.1.762 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.759 | 3 | ✅ | 82 (77–87) |  |  |  |  |  |  |
| ref | 0.1.762 | 3 | ✅ | 84 (82–87) | +3 noise | +4 | +8 | +0 | +0 | +0 |
| size-l | 0.1.759 | 3 | ✅ | 63 (63–63) |  |  |  |  |  |  |
| size-l | 0.1.762 | 3 | ✅ | 63 (63–63) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| wt-3 | 0.1.759 | 3 | ✅ | 75 (72–77) |  |  |  |  |  |  |
| wt-3 | 0.1.762 | 3 | ✅ | 77 (70–82) | +2 noise | +4 | +4 | +3 | +0 | +0 |
| load-50 | 0.1.759 | 3 | ✅ | 81 (79–82) |  |  |  |  |  |  |
| load-50 | 0.1.762 | 3 | ✅ | 80 (79–82) | -1 noise | +0 | -4 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.759 | 0.1.762 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 104 ms (101–106) | 100 ms (95–105) | -3% noise |
| ref | Hook before each tool call (slowest 5%) | 184 ms (175–199) | 162 ms (158–169) | -12% |
| ref | Hook after each batch of tool calls (median) | 129 ms (122–133) | 129 ms (120–135) | +0% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 215 ms (196–225) | 192 ms (186–204) | -11% noise |
| ref | Hook before each tool call (slowest 1%) | 203 ms (188–232) | 171 ms (166–173) | -16% |
| ref | Hook after each batch of tool calls (slowest 1%) | 231 ms (228–233) | 212 ms (207–221) | -8% |
| ref | Hook write wait for the daemon main thread (longest) | 13 ms (5–24) | 35 ms (23–49) | +167% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 209 ms (196–218) | 186 ms (178–192) | -11% |
| ref | `squeal status` (slowest 5%) | 288 ms (252–316) | 264 ms (248–275) | -8% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1288 ms (1273–1306) | 1299 ms (1268–1318) | +1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.3–0.6) | 0.6 % core (0.6–0.7) | +30% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.6 s (1.5–1.6) | 1.5 s (1.5–1.6) | -1% noise |
| ref | Daemon memory, peak | 365 MiB (342–388) | 391 MiB (388–393) | +7% |
| ref | Daemon with its test runs, memory per worktree, peak | 1043 MiB (1030–1068) | 1042 MiB (1029–1059) | -0% noise |
| ref | Store process memory, peak | 149 MiB (147–153) | 147 MiB (144–148) | -2% noise |
| ref | Store writes that held the lock over 250 ms | 2 | 2 | +0% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 333 ms (298–353) | 348 ms (324–365) | +5% noise |
| ref | Logged lock holds, total | 0.6 s (0.6–0.7) | 0.6 s (0.6–0.7) | +3% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.4–0.5) | 0.5 s (0.4–0.6) | +12% noise |
| ref | `squeal impact` memory, peak | 144 MiB (134–152) | 140 MiB (133–147) | -2% noise |
| size-l | Hook before each tool call (median) | 100 ms (98–103) | 103 ms (102–105) | +4% noise |
| size-l | Hook before each tool call (slowest 5%) | 129 ms (117–139) | 155 ms (142–172) | +20% |
| size-l | Hook after each batch of tool calls (median) | 152 ms (143–158) | 158 ms (156–163) | +4% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 337 ms (316–347) | 385 ms (362–401) | +14% |
| size-l | Hook before each tool call (slowest 1%) | 215 ms (130–264) | 264 ms (263–264) | +23% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 357 ms (353–362) | 399 ms (392–410) | +12% |
| size-l | Hook write wait for the daemon main thread (longest) | 36 ms (23–46) | 63 ms (20–129) | +72% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 322 ms (296–341) | 338 ms (330–352) | +5% noise |
| size-l | `squeal status` (slowest 5%) | 363 ms (350–386) | 345 ms (311–381) | -5% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1465 ms (1442–1479) | 1496 ms (1475–1518) | +2% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.5–0.6) | 0.6 % core (0.5–0.8) | +10% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 3.8 s (3.3–4.2) | 3.6 s (3.5–3.8) | -4% noise |
| size-l | Daemon memory, peak | 624 MiB (601–636) | 671 MiB (635–702) | +7% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1339 MiB (1331–1345) | 1383 MiB (1348–1417) | +3% |
| size-l | Store process memory, peak | 233 MiB (207–252) | 211 MiB (200–229) | -10% noise |
| size-l | Store writes that held the lock over 250 ms | 18 (17–19) | 18 (17–18) | +0% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 3342 ms (3278–3435) | 3338 ms (3143–3469) | -0% noise |
| size-l | Logged lock holds, total | 12 s (11–12) | 11 s (11–12) | -2% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 1.2 s (1.1–1.3) | 1.2 s (1.1–1.4) | +2% noise |
| size-l | `squeal impact` memory, peak | 240 MiB (233–244) | 234 MiB (228–242) | -2% noise |
| wt-3 | Hook before each tool call (median) | 107 ms (103–113) | 102 ms (98–109) | -5% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 188 ms (171–206) | 184 ms (164–203) | -3% noise |
| wt-3 | Hook after each batch of tool calls (median) | 141 ms (125–159) | 136 ms (124–150) | -3% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 234 ms (211–268) | 225 ms (192–264) | -4% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 226 ms (206–260) | 232 ms (178–300) | +2% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 251 ms (222–296) | 253 ms (215–291) | +1% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 27 ms (17–33) | 46 ms (9–99) | +69% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 220 ms (195–249) | 212 ms (196–232) | -4% noise |
| wt-3 | `squeal status` (slowest 5%) | 292 ms (247–321) | 300 ms (257–369) | +3% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1336 ms (1308–1379) | 1320 ms (1292–1357) | -1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.8 % core (0.6–0.9) | 0.8 % core (0.7–1.0) | +4% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.7 s (0.5–1.0) | 0.5 s (0.4–0.6) | -28% noise |
| wt-3 | Daemon memory, peak | 373 MiB (352–401) | 411 MiB (402–418) | +10% |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 703 MiB (699–708) | 726 MiB (720–734) | +3% |
| wt-3 | Store process memory, peak | 191 MiB (186–194) | 196 MiB (181–206) | +3% noise |
| wt-3 | Store writes that held the lock over 250 ms | 8 (6–9) | 7.7 (7–8) | -4% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 534 ms (468–615) | 556 ms (472–681) | +4% noise |
| wt-3 | Logged lock holds, total | 3.2 s (2.8–3.5) | 3.3 s (2.9–3.7) | +3% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s | 0.5 s (0.4–0.5) | -4% noise |
| wt-3 | `squeal impact` memory, peak | 136 MiB (130–143) | 149 MiB (147–152) | +10% |
| load-50 | Hook before each tool call (median) | 105 ms (100–109) | 105 ms (97–113) | +1% noise |
| load-50 | Hook before each tool call (slowest 5%) | 157 ms (152–159) | 167 ms (159–177) | +7% noise |
| load-50 | Hook after each batch of tool calls (median) | 133 ms (126–142) | 134 ms (124–151) | +0% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 221 ms (213–227) | 238 ms (225–254) | +8% noise |
| load-50 | Hook before each tool call (slowest 1%) | 173 ms (169–179) | 182 ms (170–190) | +5% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 236 ms (215–260) | 274 ms (249–293) | +16% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 24 ms (13–44) | 24 ms (7–44) | -1% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 210 ms (180–241) | 208 ms (192–228) | -1% noise |
| load-50 | `squeal status` (slowest 5%) | 288 ms (276–306) | 300 ms (272–320) | +4% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1317 ms (1316–1320) | 1536 ms (1324–1961) | +17% |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core (0.5–0.7) | 0.4 % core | -29% |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 1.4 s | 1.4 s (1.3–1.5) | +0% noise |
| load-50 | Daemon memory, peak | 360 MiB (335–396) | 375 MiB (339–418) | +4% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1023 MiB (1018–1026) | 1019 MiB (1000–1045) | -0% noise |
| load-50 | Store process memory, peak | 150 MiB (144–156) | 149 MiB (145–152) | -0% noise |
| load-50 | Store writes that held the lock over 250 ms | 2 | 2.3 (2–3) | +17% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 423 ms (388–473) | 378 ms (328–469) | -11% noise |
| load-50 | Logged lock holds, total | 0.8 s (0.7–0.9) | 0.8 s (0.6–1.2) | +7% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.5–0.6) | 0.5 s | -10% noise |
| load-50 | `squeal impact` memory, peak | 145 MiB (140–150) | 142 MiB (136–149) | -2% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.759-r1 199 ms ⚠️, ref@0.1.759-r2 179 ms ⚠️, ref@0.1.759-r3 175 ms ⚠️, ref@0.1.762-r1 160 ms ⚠️, ref@0.1.762-r2 169 ms ⚠️, ref@0.1.762-r3 158 ms ⚠️, size-l@0.1.759-r1 131 ms ⚠️, size-l@0.1.759-r2 139 ms ⚠️, size-l@0.1.759-r3 117 ms ⚠️, size-l@0.1.762-r1 172 ms ⚠️, size-l@0.1.762-r2 151 ms ⚠️, size-l@0.1.762-r3 142 ms ⚠️, wt-3@0.1.759-r1 171 ms ⚠️, wt-3@0.1.759-r2 188 ms ⚠️, wt-3@0.1.759-r3 206 ms ❌, wt-3@0.1.762-r1 164 ms ⚠️, wt-3@0.1.762-r2 203 ms ❌, wt-3@0.1.762-r3 183 ms ⚠️, load-50@0.1.759-r1 159 ms ⚠️, load-50@0.1.759-r2 159 ms ⚠️, load-50@0.1.759-r3 152 ms ⚠️, load-50@0.1.762-r1 159 ms ⚠️, load-50@0.1.762-r2 165 ms ⚠️, load-50@0.1.762-r3 177 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.759-r1 224 ms ❌, ref@0.1.759-r2 196 ms ⚠️, ref@0.1.759-r3 225 ms ❌, ref@0.1.762-r1 186 ms ⚠️, ref@0.1.762-r2 204 ms ❌, ref@0.1.762-r3 187 ms ⚠️, size-l@0.1.759-r1 316 ms ❌, size-l@0.1.759-r2 347 ms ❌, size-l@0.1.759-r3 347 ms ❌, size-l@0.1.762-r1 401 ms ❌, size-l@0.1.762-r2 391 ms ❌, size-l@0.1.762-r3 362 ms ❌, wt-3@0.1.759-r1 223 ms ❌, wt-3@0.1.759-r2 211 ms ❌, wt-3@0.1.759-r3 268 ms ❌, wt-3@0.1.762-r1 192 ms ⚠️, wt-3@0.1.762-r2 264 ms ❌, wt-3@0.1.762-r3 219 ms ❌, load-50@0.1.759-r1 213 ms ❌, load-50@0.1.759-r2 223 ms ❌, load-50@0.1.759-r3 227 ms ❌, load-50@0.1.762-r1 225 ms ❌, load-50@0.1.762-r2 254 ms ❌, load-50@0.1.762-r3 236 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 13 of 24 cells: ref@0.1.759-r1 316 ms ⚠️, size-l@0.1.759-r1 352 ms ⚠️, size-l@0.1.759-r2 350 ms ⚠️, size-l@0.1.759-r3 386 ms ⚠️, size-l@0.1.762-r1 381 ms ⚠️, size-l@0.1.762-r2 344 ms ⚠️, size-l@0.1.762-r3 311 ms ⚠️, wt-3@0.1.759-r2 309 ms ⚠️, wt-3@0.1.759-r3 321 ms ⚠️, wt-3@0.1.762-r2 369 ms ⚠️, load-50@0.1.759-r3 306 ms ⚠️, load-50@0.1.762-r2 320 ms ⚠️, load-50@0.1.762-r3 307 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 9 of 24 cells: ref@0.1.759-r1 301 ms ⚠️, size-l@0.1.759-r1 317 ms ⚠️, size-l@0.1.759-r2 327 ms ⚠️, size-l@0.1.759-r3 377 ms ⚠️, size-l@0.1.762-r1 411 ms ⚠️, size-l@0.1.762-r2 323 ms ⚠️, size-l@0.1.762-r3 341 ms ⚠️, wt-3@0.1.759-r3 332 ms ⚠️, wt-3@0.1.762-r2 343 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 16 of 24 cells: ref@0.1.759-r1 1.31 x ⚠️, ref@0.1.759-r3 1.42 x ⚠️, ref@0.1.762-r2 1.31 x ⚠️, ref@0.1.762-r3 1.37 x ⚠️, size-l@0.1.759-r1 1.35 x ⚠️, size-l@0.1.759-r2 1.35 x ⚠️, size-l@0.1.759-r3 1.40 x ⚠️, size-l@0.1.762-r1 1.39 x ⚠️, size-l@0.1.762-r2 1.33 x ⚠️, size-l@0.1.762-r3 1.34 x ⚠️, load-50@0.1.759-r1 1.52 x ⚠️, load-50@0.1.759-r2 1.54 x ⚠️, load-50@0.1.759-r3 1.49 x ⚠️, load-50@0.1.762-r1 1.50 x ⚠️, load-50@0.1.762-r2 1.55 x ⚠️, load-50@0.1.762-r3 1.52 x ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 9 of 24 cells: size-l@0.1.759-r1 220 s ⚠️, size-l@0.1.759-r2 244 s ⚠️, size-l@0.1.759-r3 243 s ⚠️, size-l@0.1.762-r1 247 s ⚠️, size-l@0.1.762-r2 228 s ⚠️, size-l@0.1.762-r3 236 s ⚠️, wt-3@0.1.759-r1 185 s ⚠️, wt-3@0.1.759-r2 184 s ⚠️, wt-3@0.1.762-r2 199 s ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.759-r1 342 MiB ⚠️, ref@0.1.759-r2 365 MiB ⚠️, ref@0.1.759-r3 388 MiB ⚠️, ref@0.1.762-r1 388 MiB ⚠️, ref@0.1.762-r2 393 MiB ⚠️, ref@0.1.762-r3 393 MiB ⚠️, size-l@0.1.759-r1 635 MiB ❌, size-l@0.1.759-r2 601 MiB ❌, size-l@0.1.759-r3 636 MiB ❌, size-l@0.1.762-r1 702 MiB ❌, size-l@0.1.762-r2 635 MiB ❌, size-l@0.1.762-r3 675 MiB ❌, wt-3@0.1.759-r1 352 MiB ⚠️, wt-3@0.1.759-r2 401 MiB ⚠️, wt-3@0.1.759-r3 366 MiB ⚠️, wt-3@0.1.762-r1 418 MiB ⚠️, wt-3@0.1.762-r2 402 MiB ⚠️, wt-3@0.1.762-r3 412 MiB ⚠️, load-50@0.1.759-r1 396 MiB ⚠️, load-50@0.1.759-r2 335 MiB ⚠️, load-50@0.1.759-r3 347 MiB ⚠️, load-50@0.1.762-r1 369 MiB ⚠️, load-50@0.1.762-r2 339 MiB ⚠️, load-50@0.1.762-r3 418 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.759-r1 1341 MiB ⚠️, size-l@0.1.759-r2 1345 MiB ⚠️, size-l@0.1.759-r3 1331 MiB ⚠️, size-l@0.1.762-r1 1417 MiB ⚠️, size-l@0.1.762-r2 1348 MiB ⚠️, size-l@0.1.762-r3 1385 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 24 of 24 cells: ref@0.1.759-r1 2 ⚠️, ref@0.1.759-r2 2 ⚠️, ref@0.1.759-r3 2 ⚠️, ref@0.1.762-r1 2 ⚠️, ref@0.1.762-r2 2 ⚠️, ref@0.1.762-r3 2 ⚠️, size-l@0.1.759-r1 17 ❌, size-l@0.1.759-r2 17 ❌, size-l@0.1.759-r3 19 ❌, size-l@0.1.762-r1 18 ❌, size-l@0.1.762-r2 17 ❌, size-l@0.1.762-r3 18 ❌, wt-3@0.1.759-r1 6 ❌, wt-3@0.1.759-r2 9 ❌, wt-3@0.1.759-r3 9 ❌, wt-3@0.1.762-r1 7 ❌, wt-3@0.1.762-r2 8 ❌, wt-3@0.1.762-r3 8 ❌, load-50@0.1.759-r1 2 ⚠️, load-50@0.1.759-r2 2 ⚠️, load-50@0.1.759-r3 2 ⚠️, load-50@0.1.762-r1 2 ⚠️, load-50@0.1.762-r2 3 ⚠️, load-50@0.1.762-r3 2 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.759-r1: SHA-256 1357→1348 MiB/s, steal 0.0%
- ref@0.1.759-r2: SHA-256 1370→1366 MiB/s, steal 0.0%
- ref@0.1.759-r3: SHA-256 1379→1358 MiB/s, steal 0.0%
- ref@0.1.762-r1: SHA-256 1355→1335 MiB/s, steal 0.0%
- ref@0.1.762-r2: SHA-256 1339→1367 MiB/s, steal 0.0%
- ref@0.1.762-r3: SHA-256 1364→1354 MiB/s, steal 0.0%
- size-l@0.1.759-r1: SHA-256 1367→1365 MiB/s, steal 0.0%
- size-l@0.1.759-r2: SHA-256 1380→1368 MiB/s, steal 0.0%
- size-l@0.1.759-r3: SHA-256 1355→1335 MiB/s, steal 0.0%
- size-l@0.1.762-r1: SHA-256 1345→1327 MiB/s, steal 0.1%
- size-l@0.1.762-r2: SHA-256 1377→1301 MiB/s, steal 0.0%
- size-l@0.1.762-r3: SHA-256 1352→1335 MiB/s, steal 0.0%
- wt-3@0.1.759-r1: SHA-256 1344→1369 MiB/s, steal 0.0%
- wt-3@0.1.759-r2: SHA-256 1373→1352 MiB/s, steal 0.0%
- wt-3@0.1.759-r3: SHA-256 1355→1370 MiB/s, steal 0.1%
- wt-3@0.1.762-r1: SHA-256 1366→1344 MiB/s, steal 0.0%
- wt-3@0.1.762-r2: SHA-256 1380→1362 MiB/s, steal 0.0%
- wt-3@0.1.762-r3: SHA-256 1379→1370 MiB/s, steal 0.0%
- load-50@0.1.759-r1: SHA-256 1379→1363 MiB/s, steal 0.0%
- load-50@0.1.759-r2: SHA-256 1300→1362 MiB/s, steal 0.0%
- load-50@0.1.759-r3: SHA-256 1378→1336 MiB/s, steal 0.0%
- load-50@0.1.762-r1: SHA-256 1378→1369 MiB/s, steal 0.0%
- load-50@0.1.762-r2: SHA-256 1363→1365 MiB/s, steal 0.0%
- load-50@0.1.762-r3: SHA-256 1357→1367 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.759-r1 | ref@0.1.759-r2 | ref@0.1.759-r3 | ref@0.1.762-r1 | ref@0.1.762-r2 | ref@0.1.762-r3 | size-l@0.1.759-r1 | size-l@0.1.759-r2 | size-l@0.1.759-r3 | size-l@0.1.762-r1 | size-l@0.1.762-r2 | size-l@0.1.762-r3 | wt-3@0.1.759-r1 | wt-3@0.1.759-r2 | wt-3@0.1.759-r3 | wt-3@0.1.762-r1 | wt-3@0.1.762-r2 | wt-3@0.1.762-r3 | load-50@0.1.759-r1 | load-50@0.1.759-r2 | load-50@0.1.759-r3 | load-50@0.1.762-r1 | load-50@0.1.762-r2 | load-50@0.1.762-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 101 ms | 103 ms | 106 ms | 101 ms | 95 ms | 105 ms | 99 ms | 103 ms | 98 ms | 102 ms | 105 ms | 103 ms | 103 ms | 106 ms | 113 ms | 98 ms | 109 ms | 98 ms | 109 ms | 100 ms | 105 ms | 105 ms | 113 ms | 97 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 199 ms ⚠️ | 179 ms ⚠️ | 175 ms ⚠️ | 160 ms ⚠️ | 169 ms ⚠️ | 158 ms ⚠️ | 131 ms ⚠️ | 139 ms ⚠️ | 117 ms ⚠️ | 172 ms ⚠️ | 151 ms ⚠️ | 142 ms ⚠️ | 171 ms ⚠️ | 188 ms ⚠️ | 206 ms ❌ | 164 ms ⚠️ | 203 ms ❌ | 183 ms ⚠️ | 159 ms ⚠️ | 159 ms ⚠️ | 152 ms ⚠️ | 159 ms ⚠️ | 165 ms ⚠️ | 177 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 133 ms | 122 ms | 132 ms | 120 ms | 135 ms | 133 ms | 156 ms | 143 ms | 158 ms | 156 ms | 157 ms | 163 ms | 125 ms | 137 ms | 159 ms | 124 ms | 150 ms | 133 ms | 126 ms | 132 ms | 142 ms | 127 ms | 151 ms | 124 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 224 ms ❌ | 196 ms ⚠️ | 225 ms ❌ | 186 ms ⚠️ | 204 ms ❌ | 187 ms ⚠️ | 316 ms ❌ | 347 ms ❌ | 347 ms ❌ | 401 ms ❌ | 391 ms ❌ | 362 ms ❌ | 223 ms ❌ | 211 ms ❌ | 268 ms ❌ | 192 ms ⚠️ | 264 ms ❌ | 219 ms ❌ | 213 ms ❌ | 223 ms ❌ | 227 ms ❌ | 225 ms ❌ | 254 ms ❌ | 236 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 232 ms | 190 ms | 188 ms | 166 ms | 173 ms | 173 ms | 251 ms | 264 ms | 130 ms | 264 ms | 263 ms | 264 ms | 206 ms | 213 ms | 260 ms | 178 ms | 300 ms | 217 ms | 179 ms | 169 ms | 172 ms | 170 ms | 185 ms | 190 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 240 ms | 193 ms | 191 ms | 167 ms | 174 ms | 177 ms | 281 ms | 295 ms | 133 ms | 287 ms | 291 ms | 294 ms | 231 ms | 226 ms | 288 ms | 181 ms | 315 ms | 222 ms | 184 ms | 171 ms | 177 ms | 173 ms | 190 ms | 193 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 233 ms | 228 ms | 233 ms | 208 ms | 221 ms | 207 ms | 355 ms | 353 ms | 362 ms | 410 ms | 395 ms | 392 ms | 234 ms | 222 ms | 296 ms | 215 ms | 291 ms | 254 ms | 215 ms | 260 ms | 233 ms | 249 ms | 293 ms | 280 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 235 ms | 236 ms | 235 ms | 215 ms | 226 ms | 212 ms | 367 ms | 353 ms | 363 ms | 411 ms | 397 ms | 399 ms | 239 ms | 233 ms | 297 ms | 225 ms | 339 ms | 272 ms | 216 ms | 272 ms | 235 ms | 256 ms | 298 ms | 292 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 24 ms | 5 ms | 10 ms | 32 ms | 49 ms | 23 ms | 46 ms | 23 ms | 40 ms | 129 ms | 39 ms | 20 ms | 17 ms | 33 ms | 31 ms | 29 ms | 99 ms | 9 ms | 44 ms | 13 ms | 16 ms | 7 ms | 21 ms | 44 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 24 ms | 5 ms | 10 ms | 32 ms | 49 ms | 23 ms | 46 ms | 23 ms | 40 ms | 129 ms | 39 ms | 20 ms | 17 ms | 33 ms | 31 ms | 29 ms | 99 ms | 9 ms | 44 ms | 13 ms | 16 ms | 7 ms | 21 ms | 44 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 218 ms ✅ | 196 ms ✅ | 213 ms ✅ | 178 ms ✅ | 192 ms ✅ | 190 ms ✅ | 341 ms ✅ | 330 ms ✅ | 296 ms ✅ | 330 ms ✅ | 332 ms ✅ | 352 ms ✅ | 195 ms ✅ | 215 ms ✅ | 249 ms ✅ | 196 ms ✅ | 232 ms ✅ | 208 ms ✅ | 180 ms ✅ | 241 ms ✅ | 210 ms ✅ | 192 ms ✅ | 228 ms ✅ | 203 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 278 ms ✅ | 183 ms ✅ | 174 ms ✅ | 223 ms ✅ | 277 ms ✅ | 230 ms ✅ | 431 ms ✅ | 424 ms ✅ | 365 ms ✅ | 543 ms ✅ | 440 ms ✅ | 421 ms ✅ | 248 ms ✅ | 229 ms ✅ | 186 ms ✅ | 193 ms ✅ | 317 ms ✅ | 183 ms ✅ | 254 ms ✅ | 246 ms ✅ | 188 ms ✅ | 220 ms ✅ | 188 ms ✅ | 251 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 316 ms ⚠️ | 252 ms ✅ | 295 ms ✅ | 275 ms ✅ | 269 ms ✅ | 248 ms ✅ | 352 ms ⚠️ | 350 ms ⚠️ | 386 ms ⚠️ | 381 ms ⚠️ | 344 ms ⚠️ | 311 ms ⚠️ | 247 ms ✅ | 309 ms ⚠️ | 321 ms ⚠️ | 257 ms ✅ | 369 ms ⚠️ | 274 ms ✅ | 281 ms ✅ | 276 ms ✅ | 306 ms ⚠️ | 272 ms ✅ | 320 ms ⚠️ | 307 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 301 ms ⚠️ | 243 ms ✅ | 244 ms ✅ | 227 ms ✅ | 270 ms ✅ | 248 ms ✅ | 317 ms ⚠️ | 327 ms ⚠️ | 377 ms ⚠️ | 411 ms ⚠️ | 323 ms ⚠️ | 341 ms ⚠️ | 242 ms ✅ | 272 ms ✅ | 332 ms ⚠️ | 261 ms ✅ | 343 ms ⚠️ | 259 ms ✅ | 256 ms ✅ | 234 ms ✅ | 248 ms ✅ | 238 ms ✅ | 280 ms ✅ | 267 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 649 ms ✅ | 739 ms ✅ | 681 ms ✅ | 713 ms ✅ | 679 ms ✅ | 685 ms ✅ | 783 ms ✅ | 652 ms ✅ | 785 ms ✅ | 699 ms ✅ | 925 ms ✅ | 703 ms ✅ | 660 ms ✅ | 721 ms ✅ | 732 ms ✅ | 821 ms ✅ | 695 ms ✅ | 720 ms ✅ | 702 ms ✅ | 745 ms ✅ | 698 ms ✅ | 585 ms ✅ | 751 ms ✅ | 736 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 475 ms ✅ | 492 ms ✅ | 571 ms ✅ | 515 ms ✅ | 456 ms ✅ | 466 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.31 x ⚠️ | 1.27 x ✅ | 1.42 x ⚠️ | 1.30 x ✅ | 1.31 x ⚠️ | 1.37 x ⚠️ | 1.35 x ⚠️ | 1.35 x ⚠️ | 1.40 x ⚠️ | 1.39 x ⚠️ | 1.33 x ⚠️ | 1.34 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | 1.52 x ⚠️ | 1.54 x ⚠️ | 1.49 x ⚠️ | 1.50 x ⚠️ | 1.55 x ⚠️ | 1.52 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 59 s | 61 s | 62 s | 64 s | 60 s | 61 s | 240 s | 230 s | 258 s | 245 s | 240 s | 236 s | 61 s | 63 s | 68 s | 57 s | 59 s | 60 s | 82 s | 89 s | 88 s | 82 s | 91 s | 91 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1286 ms ✅ | 1273 ms ✅ | 1306 ms ✅ | 1268 ms ✅ | 1318 ms ✅ | 1311 ms ✅ | 1442 ms ✅ | 1479 ms ✅ | 1474 ms ✅ | 1518 ms ✅ | 1493 ms ✅ | 1475 ms ✅ | 1322 ms ✅ | 1308 ms ✅ | 1379 ms ✅ | 1292 ms ✅ | 1357 ms ✅ | 1311 ms ✅ | 1316 ms ✅ | 1317 ms ✅ | 1320 ms ✅ | 1324 ms ✅ | 1961 ms ✅ | 1325 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1707 ms ✅ | 1651 ms ✅ | 1217 ms ✅ | 1190 ms ✅ | 1713 ms ✅ | 1745 ms ✅ | 2448 ms ✅ | 2439 ms ✅ | 2488 ms ✅ | 2564 ms ✅ | 2499 ms ✅ | 2475 ms ✅ | 1695 ms ✅ | 1753 ms ✅ | 1788 ms ✅ | 1720 ms ✅ | 1805 ms ✅ | 1719 ms ✅ | 2285 ms ✅ | 2309 ms ✅ | 2241 ms ✅ | 2244 ms ✅ | 2362 ms ✅ | 2282 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 5831 ms ✅ | 5852 ms ✅ | 5883 ms ✅ | 5807 ms ✅ | 5791 ms ✅ | 5800 ms ✅ | 6014 ms ✅ | 5979 ms ✅ | 6008 ms ✅ | 6069 ms ✅ | 6570 ms ✅ | 6024 ms ✅ | 5776 ms ✅ | 6319 ms ✅ | 7025 ms ✅ | 5764 ms ✅ | 6829 ms ✅ | 5780 ms ✅ | 7392 ms ✅ | 6880 ms ✅ | 6847 ms ✅ | 6839 ms ✅ | 7425 ms ✅ | 6837 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 62 s ✅ | 55 s ✅ | 53 s ✅ | 56 s ✅ | 54 s ✅ | 57 s ✅ | 220 s ⚠️ | 244 s ⚠️ | 243 s ⚠️ | 247 s ⚠️ | 228 s ⚠️ | 236 s ⚠️ | 185 s ⚠️ | 184 s ⚠️ | 161 s ✅ | 168 s ✅ | 199 s ⚠️ | 175 s ✅ | 157 s ✅ | 163 s ✅ | 162 s ✅ | 150 s ✅ | 139 s ✅ | 131 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.6 % core ✅ | 0.6 % core ✅ | 0.3 % core ✅ | 0.7 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.8 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.8 % core ✅ | 0.9 % core ✅ | 1.0 % core ✅ | 0.7 % core ✅ | 0.7 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 342 MiB ⚠️ | 365 MiB ⚠️ | 388 MiB ⚠️ | 388 MiB ⚠️ | 393 MiB ⚠️ | 393 MiB ⚠️ | 635 MiB ❌ | 601 MiB ❌ | 636 MiB ❌ | 702 MiB ❌ | 635 MiB ❌ | 675 MiB ❌ | 352 MiB ⚠️ | 401 MiB ⚠️ | 366 MiB ⚠️ | 418 MiB ⚠️ | 402 MiB ⚠️ | 412 MiB ⚠️ | 396 MiB ⚠️ | 335 MiB ⚠️ | 347 MiB ⚠️ | 369 MiB ⚠️ | 339 MiB ⚠️ | 418 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1031 MiB ✅ | 1030 MiB ✅ | 1068 MiB ✅ | 1039 MiB ✅ | 1029 MiB ✅ | 1059 MiB ✅ | 1341 MiB ⚠️ | 1345 MiB ⚠️ | 1331 MiB ⚠️ | 1417 MiB ⚠️ | 1348 MiB ⚠️ | 1385 MiB ⚠️ | 708 MiB ✅ | 702 MiB ✅ | 699 MiB ✅ | 725 MiB ✅ | 720 MiB ✅ | 734 MiB ✅ | 1025 MiB ✅ | 1018 MiB ✅ | 1026 MiB ✅ | 1045 MiB ✅ | 1000 MiB ✅ | 1010 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.5 s | 1.6 s | 1.6 s | 1.5 s | 1.5 s | 1.6 s | 3.3 s | 4.2 s | 3.9 s | 3.8 s | 3.5 s | 3.5 s | 0.5 s | 0.6 s | 1.0 s | 0.4 s | 0.6 s | 0.5 s | 1.4 s | 1.4 s | 1.4 s | 1.3 s | 1.5 s | 1.4 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.4 s | 1.6 s | 1.5 s | 1.4 s | 1.4 s | 1.4 s | 5.3 s | 5.9 s | 5.9 s | 6.3 s | 5.7 s | 5.8 s | 3.8 s | 3.8 s | 4.2 s | 3.5 s | 4.3 s | 3.6 s | 1.3 s | 1.4 s | 1.4 s | 1.2 s | 1.4 s | 1.4 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 147 MiB | 148 MiB | 153 MiB | 148 MiB | 148 MiB | 144 MiB | 207 MiB | 252 MiB | 241 MiB | 229 MiB | 203 MiB | 200 MiB | 192 MiB | 194 MiB | 186 MiB | 206 MiB | 181 MiB | 201 MiB | 144 MiB | 150 MiB | 156 MiB | 151 MiB | 145 MiB | 152 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 17 ❌ | 17 ❌ | 19 ❌ | 18 ❌ | 17 ❌ | 18 ❌ | 6 ❌ | 9 ❌ | 9 ❌ | 7 ❌ | 8 ❌ | 8 ❌ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 3 ⚠️ | 2 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 19 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 57 MiB | 56 MiB | 56 MiB | 57 MiB | 57 MiB | 56 MiB | 39 MiB | 39 MiB | 36 MiB | 37 MiB | 39 MiB | 39 MiB | 20 MiB | 18 MiB | 19 MiB | 18 MiB | 17 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 12 ms | 1 ms | 1 ms | 0 ms | 4 ms | 1 ms | 0 ms | 0 ms | 3 ms | 1 ms | 0 ms | 44 ms | 90 ms | 53 ms | 57 ms | 48 ms | 100 ms | 0 ms | 1 ms | 3 ms | 4 ms | 1 ms | 1 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.6 s | 2.8 s | 3.4 s | 2.6 s | 2.5 s | 2.7 s | 10 s | 11 s | 11 s | 12 s | 11 s | 11 s | 6.5 s | 6.4 s | 7.7 s | 6.5 s | 7.1 s | 6.8 s | 3.1 s | 3.0 s | 3.1 s | 3.1 s | 3.2 s | 3.3 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.5 s | 0.4 s | 0.4 s | 0.6 s | 0.4 s | 0.5 s | 1.1 s | 1.2 s | 1.3 s | 1.1 s | 1.1 s | 1.4 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.4 s | 0.6 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 134 MiB | 152 MiB | 146 MiB | 133 MiB | 147 MiB | 140 MiB | 242 MiB | 244 MiB | 233 MiB | 242 MiB | 228 MiB | 233 MiB | 135 MiB | 130 MiB | 143 MiB | 147 MiB | 152 MiB | 149 MiB | 140 MiB | 150 MiB | 145 MiB | 149 MiB | 143 MiB | 136 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 353 ms | 347 ms | 298 ms | 324 ms | 365 ms | 355 ms | 3278 ms | 3312 ms | 3435 ms | 3469 ms | 3143 ms | 3402 ms | 615 ms | 518 ms | 468 ms | 472 ms | 681 ms | 515 ms | 388 ms | 409 ms | 473 ms | 336 ms | 469 ms | 328 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.7 s | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.7 s | 11 s | 11 s | 12 s | 12 s | 11 s | 11 s | 2.8 s | 3.4 s | 3.5 s | 2.9 s | 3.7 s | 3.3 s | 0.7 s | 0.7 s | 0.9 s | 0.6 s | 1.2 s | 0.7 s |
