# Squeal performance scorecard

Squeal 0.1.810 vs 0.1.811 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.7 GiB · SHA-256 1356 MiB/s · 2026-12-13T13:02:36.674Z

**Correctness: FAILED** in ff-ci@0.1.810-r1 (cell.setupFailed 2); ff-ci@0.1.810-r2 (cell.setupFailed 2); ff-ci@0.1.810-r3 (cell.setupFailed 2); ff-ci@0.1.811-r1 (cell.setupFailed 2); ff-ci@0.1.811-r2 (cell.setupFailed 2); ff-ci@0.1.811-r3 (cell.setupFailed 2)

**Overall score: 74 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 64 | 84 | 75 | 73 | 75 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ff@0.1.810-r1 | 500 | 1 | 0% | 0 | ✅ | 79 | 63 | 100 | 75 | 83 | 75 |
| ff@0.1.810-r2 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 88 | 75 | 83 | 75 |
| ff@0.1.810-r3 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 88 | 75 | 83 | 75 |
| ff@0.1.811-r1 | 500 | 1 | 0% | 0 | ✅ | 80 | 63 | 88 | 75 | 100 | 75 |
| ff@0.1.811-r2 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 88 | 75 | 83 | 75 |
| ff@0.1.811-r3 | 500 | 1 | 0% | 0 | ✅ | 79 | 75 | 88 | 75 | 83 | 75 |
| ff-ci@0.1.810-r1 | 500 | 1 | 0% | 0 | ❌ | 73 | 75 | 88 | 75 | 50 | 75 |
| ff-ci@0.1.810-r2 | 500 | 1 | 0% | 0 | ❌ | 70 | 63 | 88 | 75 | 50 | 75 |
| ff-ci@0.1.810-r3 | 500 | 1 | 0% | 0 | ❌ | 65 | 63 | 63 | 75 | 50 | 75 |
| ff-ci@0.1.811-r1 | 500 | 1 | 0% | 0 | ❌ | 65 | 63 | 63 | 75 | 50 | 75 |
| ff-ci@0.1.811-r2 | 500 | 1 | 0% | 0 | ❌ | 70 | 63 | 88 | 75 | 50 | 75 |
| ff-ci@0.1.811-r3 | 500 | 1 | 0% | 0 | ❌ | 70 | 63 | 88 | 75 | 50 | 75 |
| ff-rebase@0.1.810-r1 | 500 | 1 | 0% | 0 | ✅ | 73 | 63 | 88 | 75 | 67 | 75 |
| ff-rebase@0.1.810-r2 | 500 | 1 | 0% | 0 | ✅ | 74 | 63 | 75 | 75 | 83 | 75 |
| ff-rebase@0.1.810-r3 | 500 | 1 | 0% | 0 | ✅ | 80 | 63 | 88 | 75 | 100 | 75 |
| ff-rebase@0.1.811-r1 | 500 | 1 | 0% | 0 | ✅ | 79 | 75 | 88 | 75 | 83 | 75 |
| ff-rebase@0.1.811-r2 | 500 | 1 | 0% | 0 | ✅ | 72 | 50 | 75 | 75 | 83 | 75 |
| ff-rebase@0.1.811-r3 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 88 | 75 | 83 | 75 |

## 0.1.810 compared with 0.1.811 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ff | 0.1.810 | 3 | ✅ | 78 (77–79) |  |  |  |  |  |  |
| ff | 0.1.811 | 3 | ✅ | 79 (77–80) | +1 noise | +4 | -4 | +0 | +6 | +0 |
| ff-ci | 0.1.810 | 3 | ❌ | 69 (65–73) |  |  |  |  |  |  |
| ff-ci | 0.1.811 | 3 | ❌ | 68 (65–70) | -1 noise | -4 | +0 | +0 | +0 | +0 |
| ff-rebase | 0.1.810 | 3 | ✅ | 76 (73–80) |  |  |  |  |  |  |
| ff-rebase | 0.1.811 | 3 | ✅ | 76 (72–79) | +0 noise | +0 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.810 | 0.1.811 | Δ% |
|---|---|---:|---:|---:|
| ff | Hook before each tool call (median) | 86 ms (79–90) | 82 ms (80–88) | -5% noise |
| ff | Hook before each tool call (slowest 5%) | 122 ms (117–128) | 126 ms (123–131) | +3% noise |
| ff | Hook after each batch of tool calls (median) | 133 ms (128–138) | 137 ms (127–148) | +3% noise |
| ff | Hook after each batch of tool calls (slowest 5%) | 214 ms (204–229) | 204 ms (193–216) | -5% noise |
| ff | Hook before each tool call (slowest 1%) | 150 ms (143–160) | 155 ms (151–161) | +4% noise |
| ff | Hook after each batch of tool calls (slowest 1%) | 398 ms (374–411) | 399 ms (378–417) | +0% noise |
| ff | Hook write wait for the daemon main thread (longest) | 27 ms (6–54) | 8.3 ms (5–12) | -69% noise |
| ff | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff | Hook at session start (slowest) | 206 ms (181–243) | 184 ms (181–189) | -11% noise |
| ff | `squeal status` (slowest 5%) | 248 ms (240–263) | 243 ms (231–259) | -2% noise |
| ff | Fast-forward: test files queued 3 s after it | 350 | 350 | +0% noise |
| ff | Fast-forward: hook outputs after it that report its files as not run yet | 8 | 8 | +0% noise |
| ff | Fast-forward: the agent's own edits after it until their verdict (median) | 1701 ms (1691–1718) | 1687 ms (1678–1693) | -1% noise |
| ff | Edit that breaks a test until the agent is told (median) | 1306 ms (1284–1334) | 1285 ms (1269–1314) | -2% noise |
| ff | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.6–0.7) | 0.8 % core (0.7–0.8) | +13% noise |
| ff | CPU per edit: daemons with their test runs, plus the store process | 1.1 s | 1.1 s (1.1–1.2) | +2% noise |
| ff | Daemon memory, peak | 340 MiB (304–386) | 313 MiB (294–339) | -8% noise |
| ff | Daemon with its test runs, memory per worktree, peak | 906 MiB (877–940) | 892 MiB (882–901) | -2% noise |
| ff | Store process memory, peak | 144 MiB (141–146) | 142 MiB (140–147) | -1% noise |
| ff | Store writes that held the lock over 250 ms | 2 | 2 | +0% noise |
| ff | Longest logged lock hold (only holds over 250 ms are logged) | 377 ms (345–401) | 351 ms (344–365) | -7% noise |
| ff | Logged lock holds, total | 0.7 s (0.6–0.7) | 0.6 s (0.6–0.7) | -4% noise |
| ff | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s | 0.4 s (0.4–0.5) | +14% noise |
| ff | `squeal impact` memory, peak | 127 MiB (125–129) | 133 MiB (127–145) | +5% noise |
| ff-ci | Hook before each tool call (median) | 91 ms (82–98) | 98 ms (92–110) | +8% noise |
| ff-ci | Hook before each tool call (slowest 5%) | 132 ms (130–134) | 134 ms (120–148) | +2% noise |
| ff-ci | Hook after each batch of tool calls (median) | 152 ms (143–167) | 155 ms (141–180) | +2% noise |
| ff-ci | Hook after each batch of tool calls (slowest 5%) | 214 ms (194–231) | 230 ms (207–263) | +7% noise |
| ff-ci | Hook before each tool call (slowest 1%) | 164 ms (151–182) | 172 ms (152–190) | +5% noise |
| ff-ci | Hook after each batch of tool calls (slowest 1%) | 397 ms (359–433) | 407 ms (344–502) | +3% noise |
| ff-ci | Hook write wait for the daemon main thread (longest) | 25 ms (6–59) | 31 ms (13–52) | +26% noise |
| ff-ci | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff-ci | Hook at session start (slowest) | 219 ms (175–251) | 199 ms (190–207) | -9% noise |
| ff-ci | `squeal status` (slowest 5%) | 265 ms (241–302) | 279 ms (252–330) | +5% noise |
| ff-ci | Fast-forward: test files queued 3 s after it | 350 | 350 | +0% noise |
| ff-ci | Fast-forward: hook outputs after it that report its files as not run yet | 8 | 8 | +0% noise |
| ff-ci | Fast-forward: the agent's own edits after it until their verdict (median) | 1746 ms (1717–1793) | 1738 ms (1689–1800) | -0% noise |
| ff-ci | Edit that breaks a test until the agent is told (median) | 1326 ms (1310–1337) | 1347 ms (1301–1435) | +2% noise |
| ff-ci | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff-ci | CPU with no edits: the busiest daemon, plus the store process | 284 % core (270–308) | 305 % core (292–326) | +7% noise |
| ff-ci | CPU per edit: daemons with their test runs, plus the store process | 1.2 s (1.1–1.3) | 1.2 s (1.1–1.3) | +1% noise |
| ff-ci | Daemon memory, peak | 316 MiB (309–322) | 337 MiB (336–339) | +7% |
| ff-ci | Daemon with its test runs, memory per worktree, peak | 882 MiB (870–889) | 901 MiB (892–913) | +2% |
| ff-ci | Store process memory, peak | 143 MiB (139–149) | 139 MiB (139–140) | -2% noise |
| ff-ci | Store writes that held the lock over 250 ms | 2 | 2 | +0% noise |
| ff-ci | Longest logged lock hold (only holds over 250 ms are logged) | 374 ms (346–403) | 374 ms (337–422) | +0% noise |
| ff-ci | Logged lock holds, total | 0.7 s (0.6–0.8) | 0.7 s (0.6–0.8) | -3% noise |
| ff-ci | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.4–0.5) | 0.4 s | -16% |
| ff-ci | `squeal impact` memory, peak | 134 MiB (126–139) | 127 MiB (126–128) | -5% noise |
| ff-rebase | Hook before each tool call (median) | 92 ms (85–96) | 92 ms (88–97) | -1% noise |
| ff-rebase | Hook before each tool call (slowest 5%) | 135 ms (117–156) | 163 ms (123–226) | +21% noise |
| ff-rebase | Hook after each batch of tool calls (median) | 152 ms (141–161) | 154 ms (141–174) | +1% noise |
| ff-rebase | Hook after each batch of tool calls (slowest 5%) | 268 ms (219–330) | 271 ms (195–368) | +1% noise |
| ff-rebase | Hook before each tool call (slowest 1%) | 169 ms (149–195) | 244 ms (134–443) | +45% noise |
| ff-rebase | Hook after each batch of tool calls (slowest 1%) | 406 ms (378–437) | 450 ms (368–562) | +11% noise |
| ff-rebase | Hook write wait for the daemon main thread (longest) | 18 ms (5–43) | 43 ms (21–60) | +136% noise |
| ff-rebase | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff-rebase | Hook at session start (slowest) | 271 ms (211–356) | 202 ms (188–215) | -25% noise |
| ff-rebase | `squeal status` (slowest 5%) | 278 ms (246–309) | 265 ms (241–299) | -5% noise |
| ff-rebase | Fast-forward: test files queued 3 s after it | 350 | 350 | +0% noise |
| ff-rebase | Fast-forward: hook outputs after it that report its files as not run yet | 7.3 (7–8) | 7.7 (7–8) | +5% noise |
| ff-rebase | Fast-forward: the agent's own edits after it until their verdict (median) | 1746 ms (1735–1759) | 1707 ms (1687–1734) | -2% |
| ff-rebase | Edit that breaks a test until the agent is told (median) | 1305 ms (1285–1330) | 1339 ms (1311–1354) | +3% noise |
| ff-rebase | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff-rebase | CPU with no edits: the busiest daemon, plus the store process | 0.8 % core (0.5–1.2) | 0.6 % core (0.6–0.7) | -22% noise |
| ff-rebase | CPU per edit: daemons with their test runs, plus the store process | 1.2 s (1.1–1.3) | 1.2 s (1.1–1.3) | +3% noise |
| ff-rebase | Daemon memory, peak | 312 MiB (298–324) | 342 MiB (330–350) | +10% |
| ff-rebase | Daemon with its test runs, memory per worktree, peak | 875 MiB (861–887) | 919 MiB (892–943) | +5% |
| ff-rebase | Store process memory, peak | 139 MiB (134–143) | 142 MiB (141–142) | +2% noise |
| ff-rebase | Store writes that held the lock over 250 ms | 2 | 2 | +0% noise |
| ff-rebase | Longest logged lock hold (only holds over 250 ms are logged) | 384 ms (354–421) | 347 ms (323–360) | -10% noise |
| ff-rebase | Logged lock holds, total | 0.7 s (0.6–0.7) | 0.7 s (0.6–0.7) | -5% noise |
| ff-rebase | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.4–0.6) | 0.4 s (0.4–0.5) | -4% noise |
| ff-rebase | `squeal impact` memory, peak | 128 MiB (125–134) | 130 MiB (128–133) | +2% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ff@0.1.810-r1 117 ms ⚠️, ff@0.1.810-r2 128 ms ⚠️, ff@0.1.810-r3 120 ms ⚠️, ff@0.1.811-r1 123 ms ⚠️, ff@0.1.811-r2 123 ms ⚠️, ff@0.1.811-r3 131 ms ⚠️, ff-ci@0.1.810-r1 131 ms ⚠️, ff-ci@0.1.810-r2 130 ms ⚠️, ff-ci@0.1.810-r3 134 ms ⚠️, ff-ci@0.1.811-r1 134 ms ⚠️, ff-ci@0.1.811-r2 148 ms ⚠️, ff-ci@0.1.811-r3 120 ms ⚠️, ff-rebase@0.1.810-r1 117 ms ⚠️, ff-rebase@0.1.810-r2 131 ms ⚠️, ff-rebase@0.1.810-r3 156 ms ⚠️, ff-rebase@0.1.811-r1 123 ms ⚠️, ff-rebase@0.1.811-r2 226 ms ❌, ff-rebase@0.1.811-r3 139 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ff@0.1.810-r1 210 ms ❌, ff@0.1.810-r2 204 ms ❌, ff@0.1.810-r3 229 ms ❌, ff@0.1.811-r1 216 ms ❌, ff@0.1.811-r2 204 ms ❌, ff@0.1.811-r3 193 ms ⚠️, ff-ci@0.1.810-r1 194 ms ⚠️, ff-ci@0.1.810-r2 231 ms ❌, ff-ci@0.1.810-r3 216 ms ❌, ff-ci@0.1.811-r1 263 ms ❌, ff-ci@0.1.811-r2 207 ms ❌, ff-ci@0.1.811-r3 219 ms ❌, ff-rebase@0.1.810-r1 219 ms ❌, ff-rebase@0.1.810-r2 256 ms ❌, ff-rebase@0.1.810-r3 330 ms ❌, ff-rebase@0.1.811-r1 195 ms ⚠️, ff-rebase@0.1.811-r2 368 ms ❌, ff-rebase@0.1.811-r3 251 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 3 of 18 cells: ff-ci@0.1.810-r3 302 ms ⚠️, ff-ci@0.1.811-r1 330 ms ⚠️, ff-rebase@0.1.810-r2 309 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 3 of 18 cells: ff-ci@0.1.810-r3 304 ms ⚠️, ff-ci@0.1.811-r1 353 ms ⚠️, ff-rebase@0.1.811-r2 366 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 17 of 18 cells: ff@0.1.810-r2 1.34 x ⚠️, ff@0.1.810-r3 1.36 x ⚠️, ff@0.1.811-r1 1.35 x ⚠️, ff@0.1.811-r2 1.40 x ⚠️, ff@0.1.811-r3 1.33 x ⚠️, ff-ci@0.1.810-r1 1.37 x ⚠️, ff-ci@0.1.810-r2 1.35 x ⚠️, ff-ci@0.1.810-r3 1.52 x ⚠️, ff-ci@0.1.811-r1 1.42 x ⚠️, ff-ci@0.1.811-r2 1.34 x ⚠️, ff-ci@0.1.811-r3 1.37 x ⚠️, ff-rebase@0.1.810-r1 1.36 x ⚠️, ff-rebase@0.1.810-r2 1.37 x ⚠️, ff-rebase@0.1.810-r3 1.32 x ⚠️, ff-rebase@0.1.811-r1 1.36 x ⚠️, ff-rebase@0.1.811-r2 1.35 x ⚠️, ff-rebase@0.1.811-r3 1.35 x ⚠️
- **Verdicts · Fast-forward: until no test file waits (polled before each later step)** (healthy ≤ 120 s): 18 of 18 cells: ff@0.1.810-r1 late ❌, ff@0.1.810-r2 late ❌, ff@0.1.810-r3 late ❌, ff@0.1.811-r1 late ❌, ff@0.1.811-r2 late ❌, ff@0.1.811-r3 late ❌, ff-ci@0.1.810-r1 late ❌, ff-ci@0.1.810-r2 late ❌, ff-ci@0.1.810-r3 late ❌, ff-ci@0.1.811-r1 late ❌, ff-ci@0.1.811-r2 late ❌, ff-ci@0.1.811-r3 late ❌, ff-rebase@0.1.810-r1 late ❌, ff-rebase@0.1.810-r2 late ❌, ff-rebase@0.1.810-r3 late ❌, ff-rebase@0.1.811-r1 late ❌, ff-rebase@0.1.811-r2 late ❌, ff-rebase@0.1.811-r3 late ❌
- **Verdicts · Fast-forward: hook outputs after it that report its files as not run yet** (healthy ≤ 0): 18 of 18 cells: ff@0.1.810-r1 8 ❌, ff@0.1.810-r2 8 ❌, ff@0.1.810-r3 8 ❌, ff@0.1.811-r1 8 ❌, ff@0.1.811-r2 8 ❌, ff@0.1.811-r3 8 ❌, ff-ci@0.1.810-r1 8 ❌, ff-ci@0.1.810-r2 8 ❌, ff-ci@0.1.810-r3 8 ❌, ff-ci@0.1.811-r1 8 ❌, ff-ci@0.1.811-r2 8 ❌, ff-ci@0.1.811-r3 8 ❌, ff-rebase@0.1.810-r1 7 ❌, ff-rebase@0.1.810-r2 8 ❌, ff-rebase@0.1.810-r3 7 ❌, ff-rebase@0.1.811-r1 8 ❌, ff-rebase@0.1.811-r2 8 ❌, ff-rebase@0.1.811-r3 7 ❌
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 7 of 18 cells: ff-ci@0.1.810-r1 275 % core ❌, ff-ci@0.1.810-r2 270 % core ❌, ff-ci@0.1.810-r3 308 % core ❌, ff-ci@0.1.811-r1 326 % core ❌, ff-ci@0.1.811-r2 297 % core ❌, ff-ci@0.1.811-r3 292 % core ❌, ff-rebase@0.1.810-r1 1.2 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 16 of 18 cells: ff@0.1.810-r1 304 MiB ⚠️, ff@0.1.810-r2 386 MiB ⚠️, ff@0.1.810-r3 329 MiB ⚠️, ff@0.1.811-r2 307 MiB ⚠️, ff@0.1.811-r3 339 MiB ⚠️, ff-ci@0.1.810-r1 322 MiB ⚠️, ff-ci@0.1.810-r2 317 MiB ⚠️, ff-ci@0.1.810-r3 309 MiB ⚠️, ff-ci@0.1.811-r1 337 MiB ⚠️, ff-ci@0.1.811-r2 336 MiB ⚠️, ff-ci@0.1.811-r3 339 MiB ⚠️, ff-rebase@0.1.810-r1 324 MiB ⚠️, ff-rebase@0.1.810-r2 315 MiB ⚠️, ff-rebase@0.1.811-r1 330 MiB ⚠️, ff-rebase@0.1.811-r2 347 MiB ⚠️, ff-rebase@0.1.811-r3 350 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 18 of 18 cells: ff@0.1.810-r1 2 ⚠️, ff@0.1.810-r2 2 ⚠️, ff@0.1.810-r3 2 ⚠️, ff@0.1.811-r1 2 ⚠️, ff@0.1.811-r2 2 ⚠️, ff@0.1.811-r3 2 ⚠️, ff-ci@0.1.810-r1 2 ⚠️, ff-ci@0.1.810-r2 2 ⚠️, ff-ci@0.1.810-r3 2 ⚠️, ff-ci@0.1.811-r1 2 ⚠️, ff-ci@0.1.811-r2 2 ⚠️, ff-ci@0.1.811-r3 2 ⚠️, ff-rebase@0.1.810-r1 2 ⚠️, ff-rebase@0.1.810-r2 2 ⚠️, ff-rebase@0.1.810-r3 2 ⚠️, ff-rebase@0.1.811-r1 2 ⚠️, ff-rebase@0.1.811-r2 2 ⚠️, ff-rebase@0.1.811-r3 2 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ff@0.1.810-r1: SHA-256 1311→1360 MiB/s, steal 0.0%
- ff@0.1.810-r2: SHA-256 1370→1366 MiB/s, steal 0.0%
- ff@0.1.810-r3: SHA-256 1379→1370 MiB/s, steal 0.1%
- ff@0.1.811-r1: SHA-256 1355→1372 MiB/s, steal 0.0%
- ff@0.1.811-r2: SHA-256 1376→1361 MiB/s, steal 0.0%
- ff@0.1.811-r3: SHA-256 1370→1354 MiB/s, steal 0.0%
- ff-ci@0.1.810-r1: SHA-256 1373→1356 MiB/s, steal 0.0%
- ff-ci@0.1.810-r2: SHA-256 1372→1345 MiB/s, steal 0.1%
- ff-ci@0.1.810-r3: SHA-256 1379→1313 MiB/s, steal 0.1%
- ff-ci@0.1.811-r1: SHA-256 1359→1372 MiB/s, steal 0.4%
- ff-ci@0.1.811-r2: SHA-256 1342→1349 MiB/s, steal 0.0%
- ff-ci@0.1.811-r3: SHA-256 1364→1368 MiB/s, steal 0.0%
- ff-rebase@0.1.810-r1: SHA-256 1359→1364 MiB/s, steal 0.0%
- ff-rebase@0.1.810-r2: SHA-256 1351→1331 MiB/s, steal 0.1%
- ff-rebase@0.1.810-r3: SHA-256 1361→1361 MiB/s, steal 0.0%
- ff-rebase@0.1.811-r1: SHA-256 1373→1368 MiB/s, steal 0.0%
- ff-rebase@0.1.811-r2: SHA-256 1369→1314 MiB/s, steal 0.1%
- ff-rebase@0.1.811-r3: SHA-256 1373→1368 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ff@0.1.810-r1 | ff@0.1.810-r2 | ff@0.1.810-r3 | ff@0.1.811-r1 | ff@0.1.811-r2 | ff@0.1.811-r3 | ff-ci@0.1.810-r1 | ff-ci@0.1.810-r2 | ff-ci@0.1.810-r3 | ff-ci@0.1.811-r1 | ff-ci@0.1.811-r2 | ff-ci@0.1.811-r3 | ff-rebase@0.1.810-r1 | ff-rebase@0.1.810-r2 | ff-rebase@0.1.810-r3 | ff-rebase@0.1.811-r1 | ff-rebase@0.1.811-r2 | ff-rebase@0.1.811-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 79 ms | 90 ms | 90 ms | 80 ms | 88 ms | 80 ms | 82 ms | 91 ms | 98 ms | 110 ms | 93 ms | 92 ms | 85 ms | 96 ms | 96 ms | 91 ms | 97 ms | 88 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 117 ms ⚠️ | 128 ms ⚠️ | 120 ms ⚠️ | 123 ms ⚠️ | 123 ms ⚠️ | 131 ms ⚠️ | 131 ms ⚠️ | 130 ms ⚠️ | 134 ms ⚠️ | 134 ms ⚠️ | 148 ms ⚠️ | 120 ms ⚠️ | 117 ms ⚠️ | 131 ms ⚠️ | 156 ms ⚠️ | 123 ms ⚠️ | 226 ms ❌ | 139 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 138 ms | 128 ms | 134 ms | 127 ms | 148 ms | 135 ms | 143 ms | 146 ms | 167 ms | 180 ms | 141 ms | 146 ms | 141 ms | 161 ms | 153 ms | 141 ms | 174 ms | 147 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 210 ms ❌ | 204 ms ❌ | 229 ms ❌ | 216 ms ❌ | 204 ms ❌ | 193 ms ⚠️ | 194 ms ⚠️ | 231 ms ❌ | 216 ms ❌ | 263 ms ❌ | 207 ms ❌ | 219 ms ❌ | 219 ms ❌ | 256 ms ❌ | 330 ms ❌ | 195 ms ⚠️ | 368 ms ❌ | 251 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 143 ms | 145 ms | 160 ms | 153 ms | 161 ms | 151 ms | 151 ms | 182 ms | 159 ms | 190 ms | 174 ms | 152 ms | 162 ms | 149 ms | 195 ms | 134 ms | 443 ms | 155 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 150 ms | 150 ms | 170 ms | 160 ms | 171 ms | 156 ms | 156 ms | 195 ms | 165 ms | 204 ms | 180 ms | 160 ms | 173 ms | 154 ms | 204 ms | 137 ms | 497 ms | 159 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 411 ms | 409 ms | 374 ms | 403 ms | 417 ms | 378 ms | 359 ms | 433 ms | 400 ms | 502 ms | 375 ms | 344 ms | 378 ms | 404 ms | 437 ms | 368 ms | 562 ms | 421 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 485 ms | 485 ms | 427 ms | 469 ms | 495 ms | 446 ms | 419 ms | 506 ms | 467 ms | 592 ms | 437 ms | 390 ms | 436 ms | 459 ms | 469 ms | 431 ms | 609 ms | 483 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 21 ms | 6 ms | 54 ms | 5 ms | 8 ms | 12 ms | 6 ms | 9 ms | 59 ms | 52 ms | 13 ms | 28 ms | 5 ms | 43 ms | 7 ms | 21 ms | 60 ms | 49 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 21 ms | 6 ms | 54 ms | 5 ms | 8 ms | 12 ms | 6 ms | 9 ms | 59 ms | 52 ms | 13 ms | 28 ms | 5 ms | 43 ms | 7 ms | 21 ms | 60 ms | 49 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 243 ms ✅ | 181 ms ✅ | 192 ms ✅ | 182 ms ✅ | 189 ms ✅ | 181 ms ✅ | 251 ms ✅ | 175 ms ✅ | 230 ms ✅ | 207 ms ✅ | 199 ms ✅ | 190 ms ✅ | 246 ms ✅ | 356 ms ✅ | 211 ms ✅ | 202 ms ✅ | 215 ms ✅ | 188 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 163 ms ✅ | 209 ms ✅ | 190 ms ✅ | 198 ms ✅ | 195 ms ✅ | 185 ms ✅ | 185 ms ✅ | 230 ms ✅ | 350 ms ✅ | 203 ms ✅ | 182 ms ✅ | 189 ms ✅ | 174 ms ✅ | 242 ms ✅ | 176 ms ✅ | 228 ms ✅ | 316 ms ✅ | 220 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 241 ms ✅ | 240 ms ✅ | 263 ms ✅ | 238 ms ✅ | 231 ms ✅ | 259 ms ✅ | 251 ms ✅ | 241 ms ✅ | 302 ms ⚠️ | 330 ms ⚠️ | 255 ms ✅ | 252 ms ✅ | 246 ms ✅ | 309 ms ⚠️ | 279 ms ✅ | 241 ms ✅ | 299 ms ✅ | 255 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 221 ms ✅ | 236 ms ✅ | 219 ms ✅ | 242 ms ✅ | 224 ms ✅ | 248 ms ✅ | 216 ms ✅ | 255 ms ✅ | 304 ms ⚠️ | 353 ms ⚠️ | 234 ms ✅ | 251 ms ✅ | 234 ms ✅ | 287 ms ✅ | 239 ms ✅ | 221 ms ✅ | 366 ms ⚠️ | 235 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 750 ms ✅ | 691 ms ✅ | 738 ms ✅ | 692 ms ✅ | 668 ms ✅ | 690 ms ✅ | 661 ms ✅ | 650 ms ✅ | 775 ms ✅ | 781 ms ✅ | 912 ms ✅ | 692 ms ✅ | 790 ms ✅ | 931 ms ✅ | 769 ms ✅ | 715 ms ✅ | 655 ms ✅ | 722 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.29 x ✅ | 1.34 x ⚠️ | 1.36 x ⚠️ | 1.35 x ⚠️ | 1.40 x ⚠️ | 1.33 x ⚠️ | 1.37 x ⚠️ | 1.35 x ⚠️ | 1.52 x ⚠️ | 1.42 x ⚠️ | 1.34 x ⚠️ | 1.37 x ⚠️ | 1.36 x ⚠️ | 1.37 x ⚠️ | 1.32 x ⚠️ | 1.36 x ⚠️ | 1.35 x ⚠️ | 1.35 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 63 s | 58 s | 59 s | 61 s | 60 s | 59 s | 59 s | 59 s | 65 s | 70 s | 63 s | 63 s | 67 s | 67 s | 64 s | 59 s | 60 s | 60 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1302 ms ✅ | 1284 ms ✅ | 1334 ms ✅ | 1269 ms ✅ | 1314 ms ✅ | 1272 ms ✅ | 1310 ms ✅ | 1337 ms ✅ | 1332 ms ✅ | 1435 ms ✅ | 1301 ms ✅ | 1304 ms ✅ | 1285 ms ✅ | 1330 ms ✅ | 1302 ms ✅ | 1311 ms ✅ | 1354 ms ✅ | 1353 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1700 ms ✅ | 1698 ms ✅ | 1688 ms ✅ | 1691 ms ✅ | 1676 ms ✅ | 1676 ms ✅ | 1710 ms ✅ | 1705 ms ✅ | 1756 ms ✅ | 1767 ms ✅ | 1694 ms ✅ | 1712 ms ✅ | 1712 ms ✅ | 1707 ms ✅ | 1696 ms ✅ | 1690 ms ✅ | 1741 ms ✅ | 1694 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 2294 ms ✅ | 2278 ms ✅ | 2265 ms ✅ | 2262 ms ✅ | 2309 ms ✅ | 2272 ms ✅ | 2241 ms ✅ | 2279 ms ✅ | 2377 ms ✅ | 2528 ms ✅ | 2309 ms ✅ | 2382 ms ✅ | 2300 ms ✅ | 2364 ms ✅ | 2385 ms ✅ | 2286 ms ✅ | 2369 ms ✅ | 2335 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 2 ❌ | 2 ❌ | 2 ❌ | 2 ❌ | 2 ❌ | 2 ❌ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 75 s ✅ | 71 s ✅ | 72 s ✅ | 72 s ✅ | 90 s ✅ | 74 s ✅ | 74 s ✅ | 80 s ✅ | 82 s ✅ | 79 s ✅ | 78 s ✅ | 74 s ✅ | 74 s ✅ | 81 s ✅ | 76 s ✅ | 74 s ✅ | 77 s ✅ | 81 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 | 350 |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.1 s | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 7 ❌ | 8 ❌ | 7 ❌ | 8 ❌ | 8 ❌ | 7 ❌ |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | 1718 ms ✅ | 1695 ms ✅ | 1691 ms ✅ | 1693 ms ✅ | 1678 ms ✅ | 1692 ms ✅ | 1717 ms ✅ | 1729 ms ✅ | 1793 ms ✅ | 1800 ms ✅ | 1689 ms ✅ | 1726 ms ✅ | 1735 ms ✅ | 1759 ms ✅ | 1744 ms ✅ | 1687 ms ✅ | 1734 ms ✅ | 1699 ms ✅ |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.7 % core ✅ | 0.7 % core ✅ | 0.6 % core ✅ | 0.8 % core ✅ | 0.8 % core ✅ | 0.7 % core ✅ | 275 % core ❌ | 270 % core ❌ | 308 % core ❌ | 326 % core ❌ | 297 % core ❌ | 292 % core ❌ | 1.2 % core ⚠️ | 0.5 % core ✅ | 0.7 % core ✅ | 0.7 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 304 MiB ⚠️ | 386 MiB ⚠️ | 329 MiB ⚠️ | 294 MiB ✅ | 307 MiB ⚠️ | 339 MiB ⚠️ | 322 MiB ⚠️ | 317 MiB ⚠️ | 309 MiB ⚠️ | 337 MiB ⚠️ | 336 MiB ⚠️ | 339 MiB ⚠️ | 324 MiB ⚠️ | 315 MiB ⚠️ | 298 MiB ✅ | 330 MiB ⚠️ | 347 MiB ⚠️ | 350 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 877 MiB ✅ | 940 MiB ✅ | 902 MiB ✅ | 882 MiB ✅ | 891 MiB ✅ | 901 MiB ✅ | 889 MiB ✅ | 886 MiB ✅ | 870 MiB ✅ | 913 MiB ✅ | 898 MiB ✅ | 892 MiB ✅ | 887 MiB ✅ | 876 MiB ✅ | 861 MiB ✅ | 892 MiB ✅ | 923 MiB ✅ | 943 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.1 s | 1.1 s | 1.1 s | 1.1 s | 1.2 s | 1.1 s | 1.1 s | 1.1 s | 1.3 s | 1.3 s | 1.1 s | 1.1 s | 1.1 s | 1.3 s | 1.1 s | 1.1 s | 1.3 s | 1.2 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.1 s | 1.1 s | 1.1 s | 1.1 s | 1.1 s | 1.1 s | 1.0 s | 1.1 s | 2.0 s | 1.2 s | 1.2 s | 1.1 s | 1.1 s | 1.3 s | 1.2 s | 1.1 s | 1.6 s | 1.1 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 141 MiB | 143 MiB | 146 MiB | 140 MiB | 140 MiB | 147 MiB | 141 MiB | 149 MiB | 139 MiB | 140 MiB | 139 MiB | 139 MiB | 134 MiB | 143 MiB | 140 MiB | 142 MiB | 142 MiB | 141 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 19 MiB | 18 MiB | 18 MiB | 19 MiB | 18 MiB | 20 MiB | 19 MiB | 18 MiB | 20 MiB | 20 MiB | 18 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8470 | 8512 | 8512 | 8526 | 8512 | 8505 | 8288 | 8274 | 8218 | 8043 | 8260 | 8267 | 8253 | 8225 | 8302 | 8288 | 8176 | 8309 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 4 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 1 ms | 0 ms | 0 ms | 4 ms | 0 ms | 1 ms | 1 ms | 1 ms | 1 ms | 0 ms | 1 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.9 s | 1.5 s | 1.5 s | 2.0 s | 1.6 s | 1.5 s | 1.5 s | 1.7 s | 2.1 s | 2.3 s | 1.6 s | 1.8 s | 2.0 s | 2.5 s | 1.8 s | 1.5 s | 2.3 s | 1.6 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.5 s | 0.5 s | 0.4 s | 0.5 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.6 s | 0.4 s | 0.4 s | 0.5 s | 0.5 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 126 MiB | 125 MiB | 129 MiB | 145 MiB | 127 MiB | 128 MiB | 136 MiB | 139 MiB | 126 MiB | 128 MiB | 127 MiB | 126 MiB | 125 MiB | 134 MiB | 125 MiB | 128 MiB | 133 MiB | 129 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 345 ms | 384 ms | 401 ms | 345 ms | 365 ms | 344 ms | 346 ms | 403 ms | 373 ms | 422 ms | 363 ms | 337 ms | 354 ms | 376 ms | 421 ms | 358 ms | 323 ms | 360 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.6 s | 0.7 s | 0.7 s | 0.6 s | 0.7 s | 0.7 s | 0.6 s | 0.8 s | 0.7 s | 0.8 s | 0.7 s | 0.6 s | 0.6 s | 0.7 s | 0.7 s | 0.6 s | 0.6 s | 0.7 s |
