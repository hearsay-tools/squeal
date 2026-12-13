# Squeal performance scorecard

Squeal 0.1.810 vs 0.1.811 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2399 MiB/s · 2026-12-13T13:02:33.822Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 82 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 75 | 78 | 75 | 88 | 96 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| load-50@0.1.810-r1 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.810-r2 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.810-r3 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.811-r1 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.811-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.811-r3 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-100@0.1.810-r1 | 500 | 1 | 100% | 0 | ✅ | 72 | 75 | 50 | 50 | 83 | 100 |
| load-100@0.1.810-r2 | 500 | 1 | 100% | 0 | ✅ | 70 | 50 | 50 | 50 | 100 | 100 |
| load-100@0.1.810-r3 | 500 | 1 | 100% | 0 | ✅ | 77 | 75 | 75 | 50 | 83 | 100 |
| load-100@0.1.811-r1 | 500 | 1 | 100% | 0 | ✅ | 73 | 63 | 50 | 50 | 100 | 100 |
| load-100@0.1.811-r2 | 500 | 1 | 100% | 0 | ✅ | 77 | 75 | 75 | 50 | 83 | 100 |
| load-100@0.1.811-r3 | 500 | 1 | 100% | 0 | ✅ | 70 | 50 | 50 | 50 | 100 | 100 |
| ff-load50@0.1.810-r1 | 500 | 1 | 50% | 0 | ✅ | 87 | 88 | 88 | 75 | 83 | 100 |
| ff-load50@0.1.810-r2 | 500 | 1 | 50% | 0 | ✅ | 74 | 63 | 75 | 75 | 83 | 75 |
| ff-load50@0.1.810-r3 | 500 | 1 | 50% | 0 | ✅ | 93 | 88 | 100 | 75 | 100 | 100 |
| ff-load50@0.1.811-r1 | 500 | 1 | 50% | 0 | ✅ | 87 | 88 | 88 | 75 | 83 | 100 |
| ff-load50@0.1.811-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 88 | 100 | 75 | 83 | 100 |
| ff-load50@0.1.811-r3 | 500 | 1 | 50% | 0 | ✅ | 90 | 88 | 88 | 75 | 100 | 100 |

## 0.1.810 compared with 0.1.811 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| load-50 | 0.1.810 | 3 | ✅ | 88 (84–92) |  |  |  |  |  |  |
| load-50 | 0.1.811 | 3 | ✅ | 88 (82–92) | -1 noise | -4 | +0 | +0 | +0 | +0 |
| load-100 | 0.1.810 | 3 | ✅ | 73 (70–77) |  |  |  |  |  |  |
| load-100 | 0.1.811 | 3 | ✅ | 73 (70–77) | +0 noise | -4 | +0 | +0 | +6 | +0 |
| ff-load50 | 0.1.810 | 3 | ✅ | 84 (74–93) |  |  |  |  |  |  |
| ff-load50 | 0.1.811 | 3 | ✅ | 89 (87–90) | +4 noise | +8 | +4 | +0 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.810 | 0.1.811 | Δ% |
|---|---|---:|---:|---:|
| load-50 | Hook before each tool call (median) | 55 ms (50–62) | 64 ms (44–80) | +17% noise |
| load-50 | Hook before each tool call (slowest 5%) | 88 ms (77–99) | 100 ms (69–117) | +13% noise |
| load-50 | Hook after each batch of tool calls (median) | 75 ms (67–87) | 82 ms (56–98) | +9% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 145 ms (113–165) | 162 ms (88–211) | +12% noise |
| load-50 | Hook before each tool call (slowest 1%) | 99 ms (79–126) | 114 ms (79–142) | +15% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 158 ms (129–180) | 175 ms (104–225) | +11% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 13 ms (6–18) | 6.3 ms (3–12) | -53% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 114 ms (89–138) | 130 ms (99–170) | +14% noise |
| load-50 | `squeal status` (slowest 5%) | 171 ms (145–188) | 197 ms (134–257) | +15% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1200 ms (1170–1245) | 1211 ms (1149–1256) | +1% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core | 0.4 % core (0.1–0.7) | +44% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.8–1.1) | 1.0 s (0.7–1.3) | +8% noise |
| load-50 | Daemon memory, peak | 344 MiB (341–348) | 346 MiB (323–365) | +0% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1013 MiB (961–1089) | 1011 MiB (986–1045) | -0% noise |
| load-50 | Store process memory, peak | 143 MiB (141–146) | 142 MiB (138–147) | -1% noise |
| load-50 | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0.3 (0–1) | +0% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 299 ms | 253 ms | -15% |
| load-50 | Logged lock holds, total | 0.1 s (0–0.3) | 0.1 s (0–0.3) | -15% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.3 s (0.2–0.4) | +13% noise |
| load-50 | `squeal impact` memory, peak | 109 MiB (88–149) | 126 MiB (106–142) | +16% noise |
| load-100 | Hook before each tool call (median) | 103 ms (88–126) | 100 ms (85–114) | -3% noise |
| load-100 | Hook before each tool call (slowest 5%) | 173 ms (155–205) | 174 ms (155–210) | +1% noise |
| load-100 | Hook after each batch of tool calls (median) | 128 ms (111–150) | 122 ms (104–134) | -5% noise |
| load-100 | Hook after each batch of tool calls (slowest 5%) | 203 ms (177–240) | 206 ms (166–227) | +2% noise |
| load-100 | Hook before each tool call (slowest 1%) | 225 ms (165–336) | 178 ms (158–212) | -21% noise |
| load-100 | Hook after each batch of tool calls (slowest 1%) | 239 ms (191–293) | 235 ms (204–252) | -2% noise |
| load-100 | Hook write wait for the daemon main thread (longest) | 18 ms (7–24) | 19 ms (7–35) | +2% noise |
| load-100 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-100 | Hook at session start (slowest) | 256 ms (227–302) | 227 ms (191–251) | -11% noise |
| load-100 | `squeal status` (slowest 5%) | 308 ms (245–357) | 291 ms (218–347) | -6% noise |
| load-100 | Edit that breaks a test until the agent is told (median) | 4500 ms (4021–5413) | 4097 ms (4018–4204) | -9% noise |
| load-100 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-100 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.4) | 0.2 % core (0.2–0.3) | -14% noise |
| load-100 | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.6–0.9) | 0.7 s (0.6–0.8) | -4% noise |
| load-100 | Daemon memory, peak | 300 MiB (283–312) | 292 MiB (274–311) | -3% noise |
| load-100 | Daemon with its test runs, memory per worktree, peak | 967 MiB (956–987) | 959 MiB (938–977) | -1% noise |
| load-100 | Store process memory, peak | 140 MiB (137–145) | 139 MiB (133–142) | -1% noise |
| load-100 | Store writes that held the lock over 250 ms | 0 | 0 |  |
| load-100 | Logged lock holds, total | 0 s | 0 s |  |
| load-100 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.6 s (0.5–0.7) | 0.4 s (0.4–0.5) | -26% |
| load-100 | `squeal impact` memory, peak | 135 MiB (132–139) | 143 MiB (139–145) | +6% |
| ff-load50 | Hook before each tool call (median) | 58 ms (44–74) | 53 ms (50–56) | -7% noise |
| ff-load50 | Hook before each tool call (slowest 5%) | 86 ms (67–125) | 75 ms (71–78) | -13% noise |
| ff-load50 | Hook after each batch of tool calls (median) | 100 ms (77–145) | 84 ms (75–95) | -16% noise |
| ff-load50 | Hook after each batch of tool calls (slowest 5%) | 191 ms (142–274) | 175 ms (155–197) | -9% noise |
| ff-load50 | Hook before each tool call (slowest 1%) | 98 ms (78–135) | 95 ms (82–107) | -3% noise |
| ff-load50 | Hook after each batch of tool calls (slowest 1%) | 232 ms (198–296) | 281 ms (248–332) | +21% noise |
| ff-load50 | Hook write wait for the daemon main thread (longest) | 7 ms (5–10) | 5.3 ms (2–7) | -24% noise |
| ff-load50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff-load50 | Hook at session start (slowest) | 109 ms (92–133) | 125 ms (86–167) | +15% noise |
| ff-load50 | `squeal status` (slowest 5%) | 205 ms (149–308) | 193 ms (178–217) | -6% noise |
| ff-load50 | Fast-forward: test files queued 3 s after it | 350 | 350 | +0% noise |
| ff-load50 | Fast-forward: hook outputs after it that report its files as not run yet | 7.7 (7–8) | 8 | +4% noise |
| ff-load50 | Fast-forward: the agent's own edits after it until their verdict (median) | 1601 ms (1530–1729) | 1556 ms (1542–1583) | -3% noise |
| ff-load50 | Edit that breaks a test until the agent is told (median) | 1619 ms (1165–2507) | 1195 ms (1152–1219) | -26% noise |
| ff-load50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff-load50 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.5) | 0.3 % core (0.2–0.4) | -23% noise |
| ff-load50 | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.6–1.1) | 0.6 s (0.5–0.7) | -18% noise |
| ff-load50 | Daemon memory, peak | 322 MiB (280–378) | 334 MiB (295–376) | +4% noise |
| ff-load50 | Daemon with its test runs, memory per worktree, peak | 938 MiB (869–1038) | 982 MiB (973–999) | +5% noise |
| ff-load50 | Store process memory, peak | 153 MiB (139–160) | 146 MiB (145–148) | -4% noise |
| ff-load50 | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0 | -100% noise |
| ff-load50 | Longest logged lock hold (only holds over 250 ms are logged) | 257 ms | n/a |  |
| ff-load50 | Logged lock holds, total | 0.1 s (0–0.3) | 0 s | -100% noise |
| ff-load50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.2–0.7) | 0.3 s (0.2–0.5) | -38% noise |
| ff-load50 | `squeal impact` memory, peak | 135 MiB (128–140) | 117 MiB (97–138) | -13% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 11 of 18 cells: load-50@0.1.810-r1 90 ms ⚠️, load-50@0.1.810-r2 99 ms ⚠️, load-50@0.1.811-r1 117 ms ⚠️, load-50@0.1.811-r2 114 ms ⚠️, load-100@0.1.810-r1 155 ms ⚠️, load-100@0.1.810-r2 205 ms ❌, load-100@0.1.810-r3 157 ms ⚠️, load-100@0.1.811-r1 155 ms ⚠️, load-100@0.1.811-r2 157 ms ⚠️, load-100@0.1.811-r3 210 ms ❌, ff-load50@0.1.810-r2 125 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: load-50@0.1.810-r1 113 ms ⚠️, load-50@0.1.810-r2 165 ms ⚠️, load-50@0.1.810-r3 156 ms ⚠️, load-50@0.1.811-r1 211 ms ❌, load-50@0.1.811-r2 188 ms ⚠️, load-50@0.1.811-r3 88 ms ⚠️, load-100@0.1.810-r1 193 ms ⚠️, load-100@0.1.810-r2 240 ms ❌, load-100@0.1.810-r3 177 ms ⚠️, load-100@0.1.811-r1 226 ms ❌, load-100@0.1.811-r2 166 ms ⚠️, load-100@0.1.811-r3 227 ms ❌, ff-load50@0.1.810-r1 157 ms ⚠️, ff-load50@0.1.810-r2 274 ms ❌, ff-load50@0.1.810-r3 142 ms ⚠️, ff-load50@0.1.811-r1 155 ms ⚠️, ff-load50@0.1.811-r2 197 ms ⚠️, ff-load50@0.1.811-r3 172 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 5 of 18 cells: load-100@0.1.810-r1 323 ms ⚠️, load-100@0.1.810-r2 357 ms ⚠️, load-100@0.1.811-r1 308 ms ⚠️, load-100@0.1.811-r3 347 ms ⚠️, ff-load50@0.1.810-r2 308 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 4 of 18 cells: load-100@0.1.810-r1 312 ms ⚠️, load-100@0.1.810-r2 339 ms ⚠️, load-100@0.1.811-r1 309 ms ⚠️, load-100@0.1.811-r3 304 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 16 of 18 cells: load-50@0.1.810-r1 1.32 x ⚠️, load-50@0.1.810-r2 1.49 x ⚠️, load-50@0.1.810-r3 1.45 x ⚠️, load-50@0.1.811-r1 1.45 x ⚠️, load-50@0.1.811-r2 1.86 x ⚠️, load-50@0.1.811-r3 1.38 x ⚠️, load-100@0.1.810-r1 6.05 x ❌, load-100@0.1.810-r2 6.80 x ❌, load-100@0.1.810-r3 5.23 x ❌, load-100@0.1.811-r1 6.20 x ❌, load-100@0.1.811-r2 5.09 x ❌, load-100@0.1.811-r3 7.46 x ❌, ff-load50@0.1.810-r1 1.35 x ⚠️, ff-load50@0.1.810-r2 1.62 x ⚠️, ff-load50@0.1.811-r1 1.39 x ⚠️, ff-load50@0.1.811-r3 1.59 x ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 6 of 18 cells: load-100@0.1.810-r1 4065 ms ⚠️, load-100@0.1.810-r2 5413 ms ⚠️, load-100@0.1.810-r3 4021 ms ⚠️, load-100@0.1.811-r1 4204 ms ⚠️, load-100@0.1.811-r2 4018 ms ⚠️, load-100@0.1.811-r3 4069 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 6 of 18 cells: load-100@0.1.810-r1 4179 ms ⚠️, load-100@0.1.810-r2 5509 ms ⚠️, load-100@0.1.810-r3 3669 ms ⚠️, load-100@0.1.811-r1 4718 ms ⚠️, load-100@0.1.811-r2 3717 ms ⚠️, load-100@0.1.811-r3 5340 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 6 of 18 cells: load-100@0.1.810-r1 25465 ms ⚠️, load-100@0.1.810-r2 27820 ms ⚠️, load-100@0.1.810-r3 20349 ms ⚠️, load-100@0.1.811-r1 25988 ms ⚠️, load-100@0.1.811-r2 18840 ms ⚠️, load-100@0.1.811-r3 23583 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 18 cells: load-100@0.1.810-r1 late ❌, load-100@0.1.810-r2 late ❌, load-100@0.1.810-r3 late ❌, load-100@0.1.811-r1 late ❌, load-100@0.1.811-r2 late ❌, load-100@0.1.811-r3 late ❌
- **Verdicts · Fast-forward: until no test file waits (polled before each later step)** (healthy ≤ 120 s): 6 of 18 cells: ff-load50@0.1.810-r1 late ❌, ff-load50@0.1.810-r2 late ❌, ff-load50@0.1.810-r3 late ❌, ff-load50@0.1.811-r1 late ❌, ff-load50@0.1.811-r2 late ❌, ff-load50@0.1.811-r3 late ❌
- **Verdicts · Fast-forward: hook outputs after it that report its files as not run yet** (healthy ≤ 0): 6 of 18 cells: ff-load50@0.1.810-r1 8 ❌, ff-load50@0.1.810-r2 7 ❌, ff-load50@0.1.810-r3 8 ❌, ff-load50@0.1.811-r1 8 ❌, ff-load50@0.1.811-r2 8 ❌, ff-load50@0.1.811-r3 8 ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 13 of 18 cells: load-50@0.1.810-r1 348 MiB ⚠️, load-50@0.1.810-r2 341 MiB ⚠️, load-50@0.1.810-r3 344 MiB ⚠️, load-50@0.1.811-r1 348 MiB ⚠️, load-50@0.1.811-r2 365 MiB ⚠️, load-50@0.1.811-r3 323 MiB ⚠️, load-100@0.1.810-r1 306 MiB ⚠️, load-100@0.1.810-r3 312 MiB ⚠️, load-100@0.1.811-r2 311 MiB ⚠️, ff-load50@0.1.810-r1 310 MiB ⚠️, ff-load50@0.1.810-r2 378 MiB ⚠️, ff-load50@0.1.811-r1 376 MiB ⚠️, ff-load50@0.1.811-r2 331 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 3 of 18 cells: load-50@0.1.810-r2 1 ⚠️, load-50@0.1.811-r1 1 ⚠️, ff-load50@0.1.810-r2 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- load-50@0.1.810-r1: SHA-256 2378→2433 MiB/s, steal 0.0%
- load-50@0.1.810-r2: SHA-256 2308→2262 MiB/s, steal 0.6%
- load-50@0.1.810-r3: SHA-256 2271→2419 MiB/s, steal 0.2%
- load-50@0.1.811-r1: SHA-256 2465→2047 MiB/s, steal 0.5%
- load-50@0.1.811-r2: SHA-256 2071→2314 MiB/s, steal 1.2%
- load-50@0.1.811-r3: SHA-256 2426→2439 MiB/s, steal 0.0%
- load-100@0.1.810-r1: SHA-256 2336→2242 MiB/s, steal 0.0%
- load-100@0.1.810-r2: SHA-256 2267→2392 MiB/s, steal 0.1%
- load-100@0.1.810-r3: SHA-256 2395→2318 MiB/s, steal 0.0%
- load-100@0.1.811-r1: SHA-256 2402→2324 MiB/s, steal 0.1%
- load-100@0.1.811-r2: SHA-256 2391→2461 MiB/s, steal 0.0%
- load-100@0.1.811-r3: SHA-256 2398→2352 MiB/s, steal 0.1%
- ff-load50@0.1.810-r1: SHA-256 2353→2345 MiB/s, steal 0.1%
- ff-load50@0.1.810-r2: SHA-256 2380→2172 MiB/s, steal 3.4%
- ff-load50@0.1.810-r3: SHA-256 2194→2243 MiB/s, steal 1.8%
- ff-load50@0.1.811-r1: SHA-256 2325→2244 MiB/s, steal 1.0%
- ff-load50@0.1.811-r2: SHA-256 2257→2373 MiB/s, steal 1.3%
- ff-load50@0.1.811-r3: SHA-256 2297→2406 MiB/s, steal 0.9%

## Every metric

| Metric | Healthy | Warn | load-50@0.1.810-r1 | load-50@0.1.810-r2 | load-50@0.1.810-r3 | load-50@0.1.811-r1 | load-50@0.1.811-r2 | load-50@0.1.811-r3 | load-100@0.1.810-r1 | load-100@0.1.810-r2 | load-100@0.1.810-r3 | load-100@0.1.811-r1 | load-100@0.1.811-r2 | load-100@0.1.811-r3 | ff-load50@0.1.810-r1 | ff-load50@0.1.810-r2 | ff-load50@0.1.810-r3 | ff-load50@0.1.811-r1 | ff-load50@0.1.811-r2 | ff-load50@0.1.811-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 50 ms | 62 ms | 52 ms | 68 ms | 80 ms | 44 ms | 95 ms | 126 ms | 88 ms | 102 ms | 85 ms | 114 ms | 54 ms | 74 ms | 44 ms | 55 ms | 56 ms | 50 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 90 ms ⚠️ | 99 ms ⚠️ | 77 ms ✅ | 117 ms ⚠️ | 114 ms ⚠️ | 69 ms ✅ | 155 ms ⚠️ | 205 ms ❌ | 157 ms ⚠️ | 155 ms ⚠️ | 157 ms ⚠️ | 210 ms ❌ | 68 ms ✅ | 125 ms ⚠️ | 67 ms ✅ | 77 ms ✅ | 71 ms ✅ | 78 ms ✅ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 67 ms | 87 ms | 70 ms | 91 ms | 98 ms | 56 ms | 124 ms | 150 ms | 111 ms | 134 ms | 104 ms | 128 ms | 78 ms | 145 ms | 77 ms | 83 ms | 95 ms | 75 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 113 ms ⚠️ | 165 ms ⚠️ | 156 ms ⚠️ | 211 ms ❌ | 188 ms ⚠️ | 88 ms ⚠️ | 193 ms ⚠️ | 240 ms ❌ | 177 ms ⚠️ | 226 ms ❌ | 166 ms ⚠️ | 227 ms ❌ | 157 ms ⚠️ | 274 ms ❌ | 142 ms ⚠️ | 155 ms ⚠️ | 197 ms ⚠️ | 172 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 92 ms | 126 ms | 79 ms | 142 ms | 121 ms | 79 ms | 165 ms | 336 ms | 173 ms | 163 ms | 158 ms | 212 ms | 80 ms | 135 ms | 78 ms | 95 ms | 107 ms | 82 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 92 ms | 133 ms | 79 ms | 148 ms | 123 ms | 81 ms | 167 ms | 369 ms | 177 ms | 165 ms | 158 ms | 213 ms | 84 ms | 138 ms | 81 ms | 100 ms | 116 ms | 83 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 129 ms | 180 ms | 164 ms | 225 ms | 196 ms | 104 ms | 233 ms | 293 ms | 191 ms | 252 ms | 204 ms | 250 ms | 202 ms | 296 ms | 198 ms | 332 ms | 248 ms | 264 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 134 ms | 186 ms | 165 ms | 229 ms | 197 ms | 109 ms | 237 ms | 324 ms | 191 ms | 255 ms | 217 ms | 253 ms | 216 ms | 302 ms | 218 ms | 396 ms | 261 ms | 288 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 18 ms | 6 ms | 16 ms | 4 ms | 12 ms | 3 ms | 7 ms | 24 ms | 24 ms | 35 ms | 14 ms | 7 ms | 6 ms | 10 ms | 5 ms | 7 ms | 7 ms | 2 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 18 ms | 6 ms | 16 ms | 4 ms | 12 ms | 3 ms | 7 ms | 24 ms | 24 ms | 35 ms | 14 ms | 7 ms | 6 ms | 10 ms | 5 ms | 7 ms | 7 ms | 2 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 89 ms ✅ | 138 ms ✅ | 115 ms ✅ | 122 ms ✅ | 170 ms ✅ | 99 ms ✅ | 240 ms ✅ | 302 ms ✅ | 227 ms ✅ | 239 ms ✅ | 191 ms ✅ | 251 ms ✅ | 101 ms ✅ | 133 ms ✅ | 92 ms ✅ | 167 ms ✅ | 86 ms ✅ | 121 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 102 ms ✅ | 157 ms ✅ | 92 ms ✅ | 180 ms ✅ | 192 ms ✅ | 90 ms ✅ | 226 ms ✅ | 252 ms ✅ | 263 ms ✅ | 228 ms ✅ | 166 ms ✅ | 252 ms ✅ | 115 ms ✅ | 310 ms ✅ | 209 ms ✅ | 280 ms ✅ | 90 ms ✅ | 94 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 145 ms ✅ | 180 ms ✅ | 188 ms ✅ | 200 ms ✅ | 257 ms ✅ | 134 ms ✅ | 323 ms ⚠️ | 357 ms ⚠️ | 245 ms ✅ | 308 ms ⚠️ | 218 ms ✅ | 347 ms ⚠️ | 156 ms ✅ | 308 ms ⚠️ | 149 ms ✅ | 178 ms ✅ | 217 ms ✅ | 183 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 135 ms ✅ | 154 ms ✅ | 192 ms ✅ | 212 ms ✅ | 236 ms ✅ | 126 ms ✅ | 312 ms ⚠️ | 339 ms ⚠️ | 232 ms ✅ | 309 ms ⚠️ | 211 ms ✅ | 304 ms ⚠️ | 155 ms ✅ | 296 ms ✅ | 153 ms ✅ | 166 ms ✅ | 222 ms ✅ | 153 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 388 ms ✅ | 605 ms ✅ | 443 ms ✅ | 310 ms ✅ | 498 ms ✅ | 415 ms ✅ | 597 ms ✅ | 689 ms ✅ | 765 ms ✅ | 506 ms ✅ | 676 ms ✅ | 656 ms ✅ | 337 ms ✅ | 749 ms ✅ | 577 ms ✅ | 447 ms ✅ | 520 ms ✅ | 963 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.32 x ⚠️ | 1.49 x ⚠️ | 1.45 x ⚠️ | 1.45 x ⚠️ | 1.86 x ⚠️ | 1.38 x ⚠️ | 6.05 x ❌ | 6.80 x ❌ | 5.23 x ❌ | 6.20 x ❌ | 5.09 x ❌ | 7.46 x ❌ | 1.35 x ⚠️ | 1.62 x ⚠️ | 0.97 x ✅ | 1.39 x ⚠️ | 1.07 x ✅ | 1.59 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 54 s | 67 s | 68 s | 54 s | 75 s | 51 s | 290 s | 365 s | 233 s | 287 s | 230 s | 353 s | 51 s | 67 s | 58 s | 55 s | 58 s | 86 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1170 ms ✅ | 1245 ms ✅ | 1185 ms ✅ | 1229 ms ✅ | 1256 ms ✅ | 1149 ms ✅ | 4065 ms ⚠️ | 5413 ms ⚠️ | 4021 ms ⚠️ | 4204 ms ⚠️ | 4018 ms ⚠️ | 4069 ms ⚠️ | 1186 ms ✅ | 2507 ms ✅ | 1165 ms ✅ | 1212 ms ✅ | 1219 ms ✅ | 1152 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1504 ms ✅ | 1687 ms ✅ | 1537 ms ✅ | 2275 ms ✅ | 2162 ms ✅ | 1478 ms ✅ | 4179 ms ⚠️ | 5509 ms ⚠️ | 3669 ms ⚠️ | 4718 ms ⚠️ | 3717 ms ⚠️ | 5340 ms ⚠️ | 1518 ms ✅ | 1715 ms ✅ | 1516 ms ✅ | 1541 ms ✅ | 1570 ms ✅ | 1494 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4529 ms ✅ | 5651 ms ✅ | 5659 ms ✅ | 5701 ms ✅ | 6218 ms ✅ | 4490 ms ✅ | 25465 ms ⚠️ | 27820 ms ⚠️ | 20349 ms ⚠️ | 25988 ms ⚠️ | 18840 ms ⚠️ | 23583 ms ⚠️ | 2161 ms ✅ | 2846 ms ✅ | 2091 ms ✅ | 2163 ms ✅ | 2175 ms ✅ | 2134 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 107 s ✅ | 110 s ✅ | 81 s ✅ | 90 s ✅ | 118 s ✅ | 76 s ✅ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | 133 s ✅ | 179 s ✅ | 135 s ✅ | 145 s ✅ | 120 s ✅ | 115 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 350 | 350 | 350 | 350 | 350 | 350 |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 8 ❌ | 7 ❌ | 8 ❌ | 8 ❌ | 8 ❌ | 8 ❌ |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 1530 ms ✅ | 1729 ms ✅ | 1545 ms ✅ | 1542 ms ✅ | 1583 ms ✅ | 1542 ms ✅ |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.7 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 348 MiB ⚠️ | 341 MiB ⚠️ | 344 MiB ⚠️ | 348 MiB ⚠️ | 365 MiB ⚠️ | 323 MiB ⚠️ | 306 MiB ⚠️ | 283 MiB ✅ | 312 MiB ⚠️ | 292 MiB ✅ | 311 MiB ⚠️ | 274 MiB ✅ | 310 MiB ⚠️ | 378 MiB ⚠️ | 280 MiB ✅ | 376 MiB ⚠️ | 331 MiB ⚠️ | 295 MiB ✅ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 961 MiB ✅ | 989 MiB ✅ | 1089 MiB ✅ | 1001 MiB ✅ | 986 MiB ✅ | 1045 MiB ✅ | 956 MiB ✅ | 957 MiB ✅ | 987 MiB ✅ | 963 MiB ✅ | 977 MiB ✅ | 938 MiB ✅ | 907 MiB ✅ | 1038 MiB ✅ | 869 MiB ✅ | 975 MiB ✅ | 999 MiB ✅ | 973 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.8 s | 1.1 s | 0.9 s | 1.1 s | 1.3 s | 0.7 s | 0.7 s | 0.9 s | 0.6 s | 0.8 s | 0.6 s | 0.8 s | 0.6 s | 1.1 s | 0.6 s | 0.7 s | 0.7 s | 0.5 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.7 s | 1.1 s | 0.8 s | 1.0 s | 1.1 s | 0.6 s | 0.6 s | 0.8 s | 0.5 s | 0.7 s | 0.6 s | 0.7 s | 0.7 s | 1.3 s | 0.6 s | 0.7 s | 0.7 s | 0.6 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 146 MiB | 142 MiB | 141 MiB | 147 MiB | 138 MiB | 141 MiB | 137 MiB | 139 MiB | 145 MiB | 142 MiB | 141 MiB | 133 MiB | 160 MiB | 158 MiB | 139 MiB | 148 MiB | 145 MiB | 145 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 1 ⚠️ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 22 MiB | 18 MiB | 21 MiB | 18 MiB | 19 MiB | 22 MiB | 18 MiB | 16 MiB | 17 MiB | 17 MiB | 18 MiB | 17 MiB | 21 MiB | 17 MiB | 17 MiB | 17 MiB | 17 MiB | 17 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 5992 | 5943 | 5488 | 5985 | 6223 | 5915 | 7987 | 7959 | 8029 | 7952 | 8015 | 8008 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 3 ms | 2 ms | 0 ms | 1 ms | 3 ms | 1 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 2 ms | 1 ms | 1 ms | 0 ms | 0 ms | 4 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.0 s | 2.7 s | 1.5 s | 1.7 s | 2.2 s | 0.9 s | 1.8 s | 2.1 s | 1.5 s | 1.6 s | 1.3 s | 3.1 s | 1.0 s | 2.8 s | 2.2 s | 1.3 s | 1.2 s | 1.4 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.4 s | 0.2 s | 0.7 s | 0.5 s | 0.5 s | 0.5 s | 0.4 s | 0.5 s | 0.2 s | 0.7 s | 0.4 s | 0.5 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 88 MiB | 149 MiB | 90 MiB | 128 MiB | 142 MiB | 106 MiB | 133 MiB | 139 MiB | 132 MiB | 139 MiB | 145 MiB | 145 MiB | 140 MiB | 138 MiB | 128 MiB | 138 MiB | 97 MiB | 117 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | 299 ms | n/a | 253 ms | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 257 ms | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0.3 s | 0 s | 0.3 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0.3 s | 0 s | 0 s | 0 s | 0 s |
