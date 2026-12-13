# Squeal performance scorecard

Squeal 0.1.810 vs 0.1.811 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.7 GiB · SHA-256 1371 MiB/s · 2026-12-13T13:02:36.427Z

**Correctness: FAILED** in store-7g@0.1.811-r1 (hook.overTimeout 1)

**Overall score: 79 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 63 | 83 | 99 | 74 | 76 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| store-1.7g@0.1.810-r1 | 500 | 1 | 0% | 70 | ✅ | 90 | 75 | 100 | 100 | 100 | 75 |
| store-1.7g@0.1.810-r2 | 500 | 1 | 0% | 70 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| store-1.7g@0.1.810-r3 | 500 | 1 | 0% | 70 | ✅ | 88 | 75 | 88 | 100 | 100 | 75 |
| store-1.7g@0.1.811-r1 | 500 | 1 | 0% | 70 | ✅ | 85 | 63 | 88 | 100 | 100 | 75 |
| store-1.7g@0.1.811-r2 | 500 | 1 | 0% | 70 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| store-1.7g@0.1.811-r3 | 500 | 1 | 0% | 70 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| store-7g@0.1.810-r1 | 500 | 1 | 0% | 326 | ✅ | 73 | 63 | 63 | 100 | 67 | 75 |
| store-7g@0.1.810-r2 | 500 | 1 | 0% | 326 | ✅ | 83 | 63 | 75 | 100 | 100 | 75 |
| store-7g@0.1.810-r3 | 500 | 1 | 0% | 326 | ✅ | 81 | 75 | 88 | 100 | 67 | 75 |
| store-7g@0.1.811-r1 | 500 | 1 | 0% | 326 | ❌ | 74 | 50 | 63 | 100 | 83 | 75 |
| store-7g@0.1.811-r2 | 500 | 1 | 0% | 326 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| store-7g@0.1.811-r3 | 500 | 1 | 0% | 326 | ✅ | 77 | 63 | 75 | 90 | 83 | 75 |
| churn@0.1.810-r1 | 500 | 1 | 0% | 326 churn | ✅ | 66 | 38 | 88 | 90 | 50 | 67 |
| churn@0.1.810-r2 | 500 | 1 | 0% | 326 churn | ✅ | 74 | 50 | 88 | 100 | 50 | 83 |
| churn@0.1.810-r3 | 500 | 1 | 0% | 326 churn | ✅ | 77 | 63 | 88 | 100 | 50 | 83 |
| churn@0.1.811-r1 | 500 | 1 | 0% | 326 churn | ✅ | 73 | 63 | 88 | 100 | 50 | 67 |
| churn@0.1.811-r2 | 500 | 1 | 0% | 326 churn | ✅ | 72 | 63 | 63 | 100 | 50 | 83 |
| churn@0.1.811-r3 | 500 | 1 | 0% | 326 churn | ✅ | 74 | 50 | 88 | 100 | 50 | 83 |

## 0.1.810 compared with 0.1.811 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| store-1.7g | 0.1.810 | 3 | ✅ | 87 (84–90) |  |  |  |  |  |  |
| store-1.7g | 0.1.811 | 3 | ✅ | 84 (84–85) | -3 noise | -4 | -4 | +0 | -6 | +0 |
| store-7g | 0.1.810 | 3 | ✅ | 79 (73–83) |  |  |  |  |  |  |
| store-7g | 0.1.811 | 3 | ❌ | 78 (74–82) | -1 noise | -8 | +0 | -3 | +6 | +0 |
| churn | 0.1.810 | 3 | ✅ | 72 (66–77) |  |  |  |  |  |  |
| churn | 0.1.811 | 3 | ✅ | 73 (72–74) | +1 noise | +8 | -8 | +3 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.810 | 0.1.811 | Δ% |
|---|---|---:|---:|---:|
| store-1.7g | Hook before each tool call (median) | 104 ms (102–107) | 106 ms (105–109) | +2% noise |
| store-1.7g | Hook before each tool call (slowest 5%) | 179 ms (161–199) | 151 ms (134–170) | -16% noise |
| store-1.7g | Hook after each batch of tool calls (median) | 133 ms (127–144) | 128 ms (127–129) | -4% noise |
| store-1.7g | Hook after each batch of tool calls (slowest 5%) | 185 ms (176–190) | 191 ms (177–205) | +3% noise |
| store-1.7g | Hook before each tool call (slowest 1%) | 207 ms (163–257) | 169 ms (165–172) | -18% noise |
| store-1.7g | Hook after each batch of tool calls (slowest 1%) | 200 ms (183–218) | 239 ms (215–280) | +20% noise |
| store-1.7g | Hook write wait for the daemon main thread (longest) | 15 ms (5–30) | 46 ms (8–109) | +209% noise |
| store-1.7g | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| store-1.7g | Hook at session start (slowest) | 200 ms (183–227) | 210 ms (197–227) | +5% noise |
| store-1.7g | `squeal status` (slowest 5%) | 248 ms (235–258) | 252 ms (246–258) | +2% noise |
| store-1.7g | Edit that breaks a test until the agent is told (median) | 1281 ms (1272–1291) | 1286 ms (1273–1300) | +0% noise |
| store-1.7g | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| store-1.7g | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.2–0.7) | 0.6 % core (0.2–0.8) | +36% noise |
| store-1.7g | CPU per edit: daemons with their test runs, plus the store process | 1.6 s | 1.7 s (1.6–1.7) | +4% |
| store-1.7g | Daemon memory, peak | 295 MiB (286–304) | 323 MiB (290–379) | +10% noise |
| store-1.7g | Daemon with its test runs, memory per worktree, peak | 896 MiB (883–918) | 913 MiB (889–933) | +2% noise |
| store-1.7g | Store process memory, peak | 139 MiB (139–140) | 142 MiB (137–146) | +2% noise |
| store-1.7g | Store writes that held the lock over 250 ms | 2 | 2 | +0% noise |
| store-1.7g | Longest logged lock hold (only holds over 250 ms are logged) | 545 ms (537–556) | 579 ms (542–651) | +6% noise |
| store-1.7g | Logged lock holds, total | 1.1 s | 1.1 s (1.1–1.3) | +6% noise |
| store-1.7g | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.4–0.5) | 0.5 s (0.4–0.6) | +11% noise |
| store-1.7g | `squeal impact` memory, peak | 143 MiB (129–160) | 142 MiB (130–149) | -1% noise |
| store-7g | Hook before each tool call (median) | 105 ms (104–106) | 106 ms (102–111) | +1% noise |
| store-7g | Hook before each tool call (slowest 5%) | 169 ms (156–184) | 303 ms (152–603) | +79% noise |
| store-7g | Hook after each batch of tool calls (median) | 133 ms (126–143) | 134 ms (131–137) | +0% noise |
| store-7g | Hook after each batch of tool calls (slowest 5%) | 206 ms (169–227) | 222 ms (206–249) | +8% noise |
| store-7g | Hook before each tool call (slowest 1%) | 177 ms (157–194) | 1316 ms (163–3617) | +642% noise |
| store-7g | Hook after each batch of tool calls (slowest 1%) | 266 ms (177–359) | 278 ms (227–347) | +4% noise |
| store-7g | Hook write wait for the daemon main thread (longest) | 29 ms (17–47) | 107 ms (44–223) | +266% noise |
| store-7g | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| store-7g | Hook at session start (slowest) | 263 ms (206–347) | 225 ms (188–247) | -15% noise |
| store-7g | `squeal status` (slowest 5%) | 319 ms (249–383) | 338 ms (240–415) | +6% noise |
| store-7g | Edit that breaks a test until the agent is told (median) | 1296 ms (1275–1311) | 1315 ms (1258–1370) | +1% noise |
| store-7g | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| store-7g | CPU with no edits: the busiest daemon, plus the store process | 1.6 % core (0.3–2.3) | 0.3 % core (0.2–0.3) | -82% noise |
| store-7g | CPU per edit: daemons with their test runs, plus the store process | 1.8 s (1.7–1.8) | 1.8 s | +2% noise |
| store-7g | Daemon memory, peak | 344 MiB (295–390) | 337 MiB (323–352) | -2% noise |
| store-7g | Daemon with its test runs, memory per worktree, peak | 918 MiB (896–930) | 918 MiB (905–932) | +0% noise |
| store-7g | Store process memory, peak | 144 MiB (139–149) | 137 MiB (134–142) | -4% noise |
| store-7g | Store writes that held the lock over 250 ms | 2 | 2.7 (2–3) | +33% noise |
| store-7g | Longest logged lock hold (only holds over 250 ms are logged) | 881 ms (844–930) | 1199 ms (774–1978) | +36% noise |
| store-7g | Logged lock holds, total | 1.6 s | 2.2 s (1.5–3.0) | +34% noise |
| store-7g | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s | 0.5 s (0.4–0.5) | +13% |
| store-7g | `squeal impact` memory, peak | 134 MiB (126–147) | 140 MiB (129–150) | +4% noise |
| churn | Hook before each tool call (median) | 109 ms (105–118) | 108 ms (101–114) | -1% noise |
| churn | Hook before each tool call (slowest 5%) | 296 ms (240–370) | 267 ms (178–344) | -10% noise |
| churn | Hook after each batch of tool calls (median) | 143 ms (125–165) | 140 ms (135–147) | -2% noise |
| churn | Hook after each batch of tool calls (slowest 5%) | 241 ms (186–275) | 224 ms (190–264) | -7% noise |
| churn | Hook before each tool call (slowest 1%) | 512 ms (334–805) | 481 ms (195–820) | -6% noise |
| churn | Hook after each batch of tool calls (slowest 1%) | 296 ms (198–355) | 440 ms (258–649) | +49% noise |
| churn | Hook write wait for the daemon main thread (longest) | 311 ms (42–796) | 458 ms (122–665) | +47% noise |
| churn | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 1 (0–2) | +200% noise |
| churn | Hook at session start (slowest) | 470 ms (215–970) | 302 ms (211–430) | -36% noise |
| churn | `squeal status` (slowest 5%) | 264 ms (254–282) | 299 ms (248–359) | +13% noise |
| churn | Edit that breaks a test until the agent is told (median) | 1485 ms (1281–1892) | 1488 ms (1275–1858) | +0% noise |
| churn | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| churn | CPU with no edits: the busiest daemon, plus the store process | 21 % core (19–23) | 22 % core (20–24) | +4% noise |
| churn | CPU per edit: daemons with their test runs, plus the store process | 2.8 s (2.6–3.2) | 2.7 s (2.5–2.8) | -5% noise |
| churn | Daemon memory, peak | 423 MiB (374–490) | 407 MiB (375–444) | -4% noise |
| churn | Daemon with its test runs, memory per worktree, peak | 954 MiB (934–993) | 971 MiB (928–1056) | +2% noise |
| churn | Store process memory, peak | 140 MiB (136–142) | 140 MiB (135–145) | +0% noise |
| churn | Store writes that held the lock over 250 ms | 3 (2–4) | 2.7 (2–4) | -11% noise |
| churn | Longest logged lock hold (only holds over 250 ms are logged) | 679 ms (550–865) | 730 ms (586–854) | +8% noise |
| churn | Logged lock holds, total | 1.5 s (1.4–1.7) | 1.5 s (1.3–1.9) | -2% noise |
| churn | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.4–0.5) | 0.6 s (0.5–0.7) | +28% noise |
| churn | `squeal impact` memory, peak | 135 MiB (126–150) | 170 MiB (132–245) | +26% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: store-1.7g@0.1.810-r1 177 ms ⚠️, store-1.7g@0.1.810-r2 199 ms ⚠️, store-1.7g@0.1.810-r3 161 ms ⚠️, store-1.7g@0.1.811-r1 149 ms ⚠️, store-1.7g@0.1.811-r2 170 ms ⚠️, store-1.7g@0.1.811-r3 134 ms ⚠️, store-7g@0.1.810-r1 156 ms ⚠️, store-7g@0.1.810-r2 184 ms ⚠️, store-7g@0.1.810-r3 168 ms ⚠️, store-7g@0.1.811-r1 603 ms ❌, store-7g@0.1.811-r2 154 ms ⚠️, store-7g@0.1.811-r3 152 ms ⚠️, churn@0.1.810-r1 280 ms ❌, churn@0.1.810-r2 370 ms ❌, churn@0.1.810-r3 240 ms ❌, churn@0.1.811-r1 344 ms ❌, churn@0.1.811-r2 178 ms ⚠️, churn@0.1.811-r3 279 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: store-1.7g@0.1.810-r1 176 ms ⚠️, store-1.7g@0.1.810-r2 190 ms ⚠️, store-1.7g@0.1.810-r3 190 ms ⚠️, store-1.7g@0.1.811-r1 205 ms ❌, store-1.7g@0.1.811-r2 177 ms ⚠️, store-1.7g@0.1.811-r3 191 ms ⚠️, store-7g@0.1.810-r1 227 ms ❌, store-7g@0.1.810-r2 222 ms ❌, store-7g@0.1.810-r3 169 ms ⚠️, store-7g@0.1.811-r1 206 ms ❌, store-7g@0.1.811-r2 211 ms ❌, store-7g@0.1.811-r3 249 ms ❌, churn@0.1.810-r1 263 ms ❌, churn@0.1.810-r2 275 ms ❌, churn@0.1.810-r3 186 ms ⚠️, churn@0.1.811-r1 190 ms ⚠️, churn@0.1.811-r2 264 ms ❌, churn@0.1.811-r3 218 ms ❌
- **Hooks · Hook at session start (slowest)** (healthy ≤ 750 ms): 1 of 18 cells: churn@0.1.810-r1 970 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 5 of 18 cells: store-7g@0.1.810-r1 383 ms ⚠️, store-7g@0.1.810-r2 324 ms ⚠️, store-7g@0.1.811-r1 357 ms ⚠️, store-7g@0.1.811-r3 415 ms ⚠️, churn@0.1.811-r2 359 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 3 of 18 cells: store-7g@0.1.810-r1 480 ms ⚠️, store-7g@0.1.811-r1 470 ms ⚠️, churn@0.1.811-r2 315 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 17 of 18 cells: store-1.7g@0.1.810-r2 1.37 x ⚠️, store-1.7g@0.1.810-r3 1.47 x ⚠️, store-1.7g@0.1.811-r1 1.36 x ⚠️, store-1.7g@0.1.811-r2 1.35 x ⚠️, store-1.7g@0.1.811-r3 1.37 x ⚠️, store-7g@0.1.810-r1 1.35 x ⚠️, store-7g@0.1.810-r2 1.40 x ⚠️, store-7g@0.1.810-r3 1.39 x ⚠️, store-7g@0.1.811-r1 1.38 x ⚠️, store-7g@0.1.811-r2 1.33 x ⚠️, store-7g@0.1.811-r3 1.30 x ⚠️, churn@0.1.810-r1 1.51 x ⚠️, churn@0.1.810-r2 1.33 x ⚠️, churn@0.1.810-r3 1.34 x ⚠️, churn@0.1.811-r1 1.32 x ⚠️, churn@0.1.811-r2 1.32 x ⚠️, churn@0.1.811-r3 1.39 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 1 of 18 cells: churn@0.1.810-r1 3372 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 1 of 18 cells: store-7g@0.1.811-r3 12274 ms ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 8 of 18 cells: store-7g@0.1.810-r1 2.2 % core ⚠️, store-7g@0.1.810-r3 2.3 % core ⚠️, churn@0.1.810-r1 21 % core ❌, churn@0.1.810-r2 23 % core ❌, churn@0.1.810-r3 19 % core ❌, churn@0.1.811-r1 20 % core ❌, churn@0.1.811-r2 24 % core ❌, churn@0.1.811-r3 21 % core ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 14 of 18 cells: store-1.7g@0.1.810-r2 304 MiB ⚠️, store-1.7g@0.1.811-r2 379 MiB ⚠️, store-1.7g@0.1.811-r3 301 MiB ⚠️, store-7g@0.1.810-r1 348 MiB ⚠️, store-7g@0.1.810-r3 390 MiB ⚠️, store-7g@0.1.811-r1 323 MiB ⚠️, store-7g@0.1.811-r2 337 MiB ⚠️, store-7g@0.1.811-r3 352 MiB ⚠️, churn@0.1.810-r1 406 MiB ⚠️, churn@0.1.810-r2 490 MiB ⚠️, churn@0.1.810-r3 374 MiB ⚠️, churn@0.1.811-r1 444 MiB ⚠️, churn@0.1.811-r2 402 MiB ⚠️, churn@0.1.811-r3 375 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 18 of 18 cells: store-1.7g@0.1.810-r1 2 ⚠️, store-1.7g@0.1.810-r2 2 ⚠️, store-1.7g@0.1.810-r3 2 ⚠️, store-1.7g@0.1.811-r1 2 ⚠️, store-1.7g@0.1.811-r2 2 ⚠️, store-1.7g@0.1.811-r3 2 ⚠️, store-7g@0.1.810-r1 2 ⚠️, store-7g@0.1.810-r2 2 ⚠️, store-7g@0.1.810-r3 2 ⚠️, store-7g@0.1.811-r1 2 ⚠️, store-7g@0.1.811-r2 3 ⚠️, store-7g@0.1.811-r3 3 ⚠️, churn@0.1.810-r1 4 ❌, churn@0.1.810-r2 2 ⚠️, churn@0.1.810-r3 3 ⚠️, churn@0.1.811-r1 4 ❌, churn@0.1.811-r2 2 ⚠️, churn@0.1.811-r3 2 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- store-1.7g@0.1.810-r1: SHA-256 1341→1364 MiB/s, steal 0.0%
- store-1.7g@0.1.810-r2: SHA-256 1373→1362 MiB/s, steal 0.0%
- store-1.7g@0.1.810-r3: SHA-256 1374→1331 MiB/s, steal 0.1%
- store-1.7g@0.1.811-r1: SHA-256 1371→1375 MiB/s, steal 0.0%
- store-1.7g@0.1.811-r2: SHA-256 1367→1356 MiB/s, steal 0.0%
- store-1.7g@0.1.811-r3: SHA-256 1361→1345 MiB/s, steal 0.0%
- store-7g@0.1.810-r1: SHA-256 1358→1363 MiB/s, steal 0.1%
- store-7g@0.1.810-r2: SHA-256 1361→1362 MiB/s, steal 0.0%
- store-7g@0.1.810-r3: SHA-256 1360→1370 MiB/s, steal 0.0%
- store-7g@0.1.811-r1: SHA-256 1342→1345 MiB/s, steal 0.4%
- store-7g@0.1.811-r2: SHA-256 1362→1360 MiB/s, steal 0.0%
- store-7g@0.1.811-r3: SHA-256 1357→1339 MiB/s, steal 0.1%
- churn@0.1.810-r1: SHA-256 1367→1274 MiB/s, steal 0.1%
- churn@0.1.810-r2: SHA-256 1372→1326 MiB/s, steal 0.0%
- churn@0.1.810-r3: SHA-256 1370→1358 MiB/s, steal 0.0%
- churn@0.1.811-r1: SHA-256 1340→1339 MiB/s, steal 0.1%
- churn@0.1.811-r2: SHA-256 1359→1370 MiB/s, steal 0.1%
- churn@0.1.811-r3: SHA-256 1322→1325 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | store-1.7g@0.1.810-r1 | store-1.7g@0.1.810-r2 | store-1.7g@0.1.810-r3 | store-1.7g@0.1.811-r1 | store-1.7g@0.1.811-r2 | store-1.7g@0.1.811-r3 | store-7g@0.1.810-r1 | store-7g@0.1.810-r2 | store-7g@0.1.810-r3 | store-7g@0.1.811-r1 | store-7g@0.1.811-r2 | store-7g@0.1.811-r3 | churn@0.1.810-r1 | churn@0.1.810-r2 | churn@0.1.810-r3 | churn@0.1.811-r1 | churn@0.1.811-r2 | churn@0.1.811-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 103 ms | 107 ms | 102 ms | 105 ms | 109 ms | 106 ms | 104 ms | 106 ms | 105 ms | 105 ms | 111 ms | 102 ms | 118 ms | 105 ms | 105 ms | 114 ms | 101 ms | 110 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 177 ms ⚠️ | 199 ms ⚠️ | 161 ms ⚠️ | 149 ms ⚠️ | 170 ms ⚠️ | 134 ms ⚠️ | 156 ms ⚠️ | 184 ms ⚠️ | 168 ms ⚠️ | 603 ms ❌ | 154 ms ⚠️ | 152 ms ⚠️ | 280 ms ❌ | 370 ms ❌ | 240 ms ❌ | 344 ms ❌ | 178 ms ⚠️ | 279 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 129 ms | 144 ms | 127 ms | 127 ms | 127 ms | 129 ms | 143 ms | 131 ms | 126 ms | 137 ms | 133 ms | 131 ms | 165 ms | 138 ms | 125 ms | 139 ms | 135 ms | 147 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 176 ms ⚠️ | 190 ms ⚠️ | 190 ms ⚠️ | 205 ms ❌ | 177 ms ⚠️ | 191 ms ⚠️ | 227 ms ❌ | 222 ms ❌ | 169 ms ⚠️ | 206 ms ❌ | 211 ms ❌ | 249 ms ❌ | 263 ms ❌ | 275 ms ❌ | 186 ms ⚠️ | 190 ms ⚠️ | 264 ms ❌ | 218 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 200 ms | 257 ms | 163 ms | 165 ms | 170 ms | 172 ms | 157 ms | 194 ms | 181 ms | 3617 ms | 163 ms | 166 ms | 334 ms | 397 ms | 805 ms | 820 ms | 195 ms | 429 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 206 ms | 271 ms | 164 ms | 168 ms | 170 ms | 182 ms | 158 ms | 196 ms | 184 ms | 4371 ms | 165 ms | 170 ms | 348 ms | 404 ms | 946 ms | 939 ms | 199 ms | 466 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 183 ms | 218 ms | 200 ms | 215 ms | 280 ms | 224 ms | 262 ms | 359 ms | 177 ms | 347 ms | 227 ms | 260 ms | 355 ms | 334 ms | 198 ms | 414 ms | 649 ms | 258 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 185 ms | 225 ms | 202 ms | 217 ms | 316 ms | 234 ms | 270 ms | 403 ms | 180 ms | 396 ms | 231 ms | 264 ms | 390 ms | 353 ms | 200 ms | 496 ms | 777 ms | 269 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 30 ms | 10 ms | 5 ms | 22 ms | 109 ms | 8 ms | 24 ms | 17 ms | 47 ms | 223 ms | 55 ms | 44 ms | 96 ms | 42 ms | 796 ms | 665 ms | 586 ms | 122 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 30 ms | 10 ms | 5 ms | 22 ms | 109 ms | 8 ms | 24 ms | 17 ms | 47 ms | 223 ms | 55 ms | 44 ms | 96 ms | 42 ms | 796 ms | 665 ms | 586 ms | 122 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 2 | 1 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 227 ms ✅ | 183 ms ✅ | 189 ms ✅ | 207 ms ✅ | 197 ms ✅ | 227 ms ✅ | 347 ms ✅ | 206 ms ✅ | 237 ms ✅ | 240 ms ✅ | 188 ms ✅ | 247 ms ✅ | 970 ms ⚠️ | 226 ms ✅ | 215 ms ✅ | 430 ms ✅ | 211 ms ✅ | 266 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 178 ms ✅ | 176 ms ✅ | 161 ms ✅ | 178 ms ✅ | 216 ms ✅ | 223 ms ✅ | 286 ms ✅ | 156 ms ✅ | 237 ms ✅ | 193 ms ✅ | 197 ms ✅ | 251 ms ✅ | 287 ms ✅ | 240 ms ✅ | 177 ms ✅ | 204 ms ✅ | 185 ms ✅ | 217 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 251 ms ✅ | 258 ms ✅ | 235 ms ✅ | 253 ms ✅ | 258 ms ✅ | 246 ms ✅ | 383 ms ⚠️ | 324 ms ⚠️ | 249 ms ✅ | 357 ms ⚠️ | 240 ms ✅ | 415 ms ⚠️ | 282 ms ✅ | 254 ms ✅ | 257 ms ✅ | 289 ms ✅ | 359 ms ⚠️ | 248 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 230 ms ✅ | 224 ms ✅ | 236 ms ✅ | 223 ms ✅ | 209 ms ✅ | 221 ms ✅ | 480 ms ⚠️ | 246 ms ✅ | 271 ms ✅ | 470 ms ⚠️ | 220 ms ✅ | 248 ms ✅ | 270 ms ✅ | 235 ms ✅ | 226 ms ✅ | 258 ms ✅ | 315 ms ⚠️ | 219 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 558 ms ✅ | 470 ms ✅ | 494 ms ✅ | 488 ms ✅ | 494 ms ✅ | 530 ms ✅ | 525 ms ✅ | 525 ms ✅ | 538 ms ✅ | 558 ms ✅ | 538 ms ✅ | 888 ms ✅ | 471 ms ✅ | 507 ms ✅ | 432 ms ✅ | 544 ms ✅ | 611 ms ✅ | 547 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.29 x ✅ | 1.37 x ⚠️ | 1.47 x ⚠️ | 1.36 x ⚠️ | 1.35 x ⚠️ | 1.37 x ⚠️ | 1.35 x ⚠️ | 1.40 x ⚠️ | 1.39 x ⚠️ | 1.38 x ⚠️ | 1.33 x ⚠️ | 1.30 x ⚠️ | 1.51 x ⚠️ | 1.33 x ⚠️ | 1.34 x ⚠️ | 1.32 x ⚠️ | 1.32 x ⚠️ | 1.39 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 62 s | 59 s | 64 s | 63 s | 58 s | 58 s | 58 s | 64 s | 59 s | 74 s | 61 s | 63 s | 65 s | 62 s | 57 s | 64 s | 57 s | 59 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1291 ms ✅ | 1272 ms ✅ | 1282 ms ✅ | 1300 ms ✅ | 1273 ms ✅ | 1284 ms ✅ | 1302 ms ✅ | 1311 ms ✅ | 1275 ms ✅ | 1258 ms ✅ | 1317 ms ✅ | 1370 ms ✅ | 1892 ms ✅ | 1281 ms ✅ | 1284 ms ✅ | 1275 ms ✅ | 1331 ms ✅ | 1858 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1728 ms ✅ | 1683 ms ✅ | 1727 ms ✅ | 1748 ms ✅ | 1678 ms ✅ | 1663 ms ✅ | 1697 ms ✅ | 1705 ms ✅ | 1724 ms ✅ | 1796 ms ✅ | 1727 ms ✅ | 1799 ms ✅ | 3372 ms ⚠️ | 1708 ms ✅ | 2206 ms ✅ | 1775 ms ✅ | 2073 ms ✅ | 1996 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 5694 ms ✅ | 5728 ms ✅ | 5744 ms ✅ | 5799 ms ✅ | 5251 ms ✅ | 5269 ms ✅ | 7005 ms ✅ | 7930 ms ✅ | 5710 ms ✅ | 6359 ms ✅ | 6355 ms ✅ | 12274 ms ⚠️ | 6384 ms ✅ | 6873 ms ✅ | 5296 ms ✅ | 9034 ms ✅ | 5788 ms ✅ | 6336 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ❌ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 60 s ✅ | 57 s ✅ | 58 s ✅ | 56 s ✅ | 58 s ✅ | 68 s ✅ | 85 s ✅ | 62 s ✅ | 79 s ✅ | 61 s ✅ | 87 s ✅ | 65 s ✅ | 76 s ✅ | 119 s ✅ | 57 s ✅ | 66 s ✅ | 86 s ✅ | 106 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.8 % core ✅ | 0.8 % core ✅ | 2.2 % core ⚠️ | 0.3 % core ✅ | 2.3 % core ⚠️ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 21 % core ❌ | 23 % core ❌ | 19 % core ❌ | 20 % core ❌ | 24 % core ❌ | 21 % core ❌ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 295 MiB ✅ | 304 MiB ⚠️ | 286 MiB ✅ | 290 MiB ✅ | 379 MiB ⚠️ | 301 MiB ⚠️ | 348 MiB ⚠️ | 295 MiB ✅ | 390 MiB ⚠️ | 323 MiB ⚠️ | 337 MiB ⚠️ | 352 MiB ⚠️ | 406 MiB ⚠️ | 490 MiB ⚠️ | 374 MiB ⚠️ | 444 MiB ⚠️ | 402 MiB ⚠️ | 375 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 887 MiB ✅ | 918 MiB ✅ | 883 MiB ✅ | 889 MiB ✅ | 933 MiB ✅ | 916 MiB ✅ | 927 MiB ✅ | 896 MiB ✅ | 930 MiB ✅ | 919 MiB ✅ | 905 MiB ✅ | 932 MiB ✅ | 934 MiB ✅ | 993 MiB ✅ | 935 MiB ✅ | 1056 MiB ✅ | 930 MiB ✅ | 928 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.6 s | 1.6 s | 1.6 s | 1.6 s | 1.6 s | 1.7 s | 1.8 s | 1.7 s | 1.7 s | 1.8 s | 1.8 s | 1.8 s | 3.2 s | 2.7 s | 2.6 s | 2.8 s | 2.8 s | 2.5 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.3 s | 1.3 s | 1.3 s | 1.3 s | 1.3 s | 1.6 s | 1.5 s | 1.6 s | 1.4 s | 1.9 s | 1.4 s | 2.0 s | 2.4 s | 1.6 s | 1.4 s | 1.4 s | 1.5 s | 1.4 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 139 MiB | 139 MiB | 140 MiB | 144 MiB | 146 MiB | 137 MiB | 143 MiB | 139 MiB | 149 MiB | 135 MiB | 134 MiB | 142 MiB | 142 MiB | 136 MiB | 142 MiB | 135 MiB | 145 MiB | 140 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 3 ⚠️ | 3 ⚠️ | 4 ❌ | 2 ⚠️ | 3 ⚠️ | 4 ❌ | 2 ⚠️ | 2 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 510 MiB | 510 MiB | 504 MiB | 504 MiB | 504 MiB | 504 MiB | 2252 MiB | 2252 MiB | 2252 MiB | 2253 MiB | 2253 MiB | 2252 MiB | 2077 MiB | 2076 MiB | 2071 MiB | 2081 MiB | 2074 MiB | 2082 MiB |
| Result rows in the store (`store.results`) | report |  | 253190 | 253190 | 253190 | 253190 | 253190 | 253190 | 1149022 | 1149190 | 1148574 | 1149190 | 1149190 | 1149190 | 1004430 | 1003737 | 1002946 | 1006782 | 1002190 | 1006810 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 1.6 min ✅ | 1.4 min ✅ | 1.4 min ✅ | 1.5 min ✅ | 1.3 min ✅ | 1.4 min ✅ |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 30 s | 20 s | 20 s | 25 s | 15 s | 20 s |
| Module lists the aged store held (`store.lists.aged`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Module lists left at the cell's end (`store.lists.left`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 12 s | 11 s | 11 s | 12 s | 14 s | 11 s |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 1 ms | 1 ms | 0 ms | 0 ms | 1 ms | 0 ms | 1 ms | 3 ms | 13 ms | 0 ms | 2 ms | 0 ms | 2 ms | 1 ms | 1 ms | 0 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.0 s | 2 s | 2.3 s | 2.0 s | 2.0 s | 1.9 s | 3.3 s | 3.2 s | 2.6 s | 2.7 s | 2.9 s | 5.1 s | 4.0 s | 5.5 s | 2.1 s | 3.4 s | 4.1 s | 3.2 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 4 | 3 | 2 | 3 | 2 | 5 | 3 | 5 | 3 | 6 | 3 | 5 | 2 | 2 | 5 | 35 | 2 | 3 |
| Store process: times it stopped (`store.process.stops`) | report |  | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.5 s | 0.4 s | 0.5 s | 0.4 s | 0.5 s | 0.6 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.5 s | 0.5 s | 0.5 s | 0.4 s | 0.4 s | 0.7 s | 0.5 s | 0.5 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 129 MiB | 142 MiB | 160 MiB | 130 MiB | 146 MiB | 149 MiB | 147 MiB | 130 MiB | 126 MiB | 150 MiB | 129 MiB | 142 MiB | 130 MiB | 126 MiB | 150 MiB | 245 MiB | 132 MiB | 133 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 542 ms | 537 ms | 556 ms | 542 ms | 544 ms | 651 ms | 844 ms | 930 ms | 868 ms | 844 ms | 1978 ms | 774 ms | 623 ms | 865 ms | 550 ms | 586 ms | 854 ms | 751 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 1.1 s | 1.1 s | 1.1 s | 1.1 s | 1.1 s | 1.3 s | 1.6 s | 1.6 s | 1.6 s | 1.5 s | 3.0 s | 1.9 s | 1.7 s | 1.5 s | 1.4 s | 1.9 s | 1.4 s | 1.3 s |
