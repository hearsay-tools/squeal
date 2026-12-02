# Squeal performance scorecard

Squeal 0.1.735 vs 0.1.736 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2427 MiB/s · 2026-12-02T07:37:23.004Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 88 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 77 | 95 | 98 | 83 | 88 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.735-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.735-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.735-r3 | 500 | 1 | 0% | 0 | ✅ | 82 | 75 | 88 | 90 | 83 | 75 |
| ref@0.1.736-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.736-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.736-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| wt-3@0.1.735-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.735-r2 | 500 | 3 | 0% | 0 | ✅ | 89 | 88 | 100 | 100 | 83 | 75 |
| wt-3@0.1.735-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.736-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.736-r2 | 500 | 3 | 0% | 0 | ✅ | 90 | 75 | 100 | 90 | 83 | 100 |
| wt-3@0.1.736-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |

## 0.1.735 compared with 0.1.736 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.735 | 3 | ✅ | 87 (82–89) |  |  |  |  |  |  |
| ref | 0.1.736 | 3 | ✅ | 91 (89–92) | +4 noise | +4 | +4 | +3 | +0 | +8 |
| wt-3 | 0.1.735 | 3 | ✅ | 88 (87–89) |  |  |  |  |  |  |
| wt-3 | 0.1.736 | 3 | ✅ | 88 (87–90) | +0 noise | -4 | +0 | -3 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.735 | 0.1.736 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 49 ms (45–54) | 39 ms (37–42) | -20% |
| ref | Hook before each tool call (slowest 5%) | 92 ms (77–115) | 103 ms (77–118) | +11% noise |
| ref | Hook after each batch of tool calls (median) | 63 ms (58–70) | 51 ms (50–53) | -19% |
| ref | Hook after each batch of tool calls (slowest 5%) | 212 ms (104–428) | 181 ms (78–382) | -15% noise |
| ref | Hook before each tool call (slowest 1%) | 130 ms (102–177) | 148 ms (124–189) | +14% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 671 ms (507–818) | 230 ms (89–502) | -66% |
| ref | Hook write wait for the daemon main thread (longest) | 736 ms (553–1023) | 194 ms (63–445) | -74% |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 1.3 (1–2) | 0.7 (0–2) | -50% noise |
| ref | Hook at session start (slowest) | 170 ms (120–235) | 182 ms (142–228) | +7% noise |
| ref | `squeal status` (slowest 5%) | 135 ms (129–145) | 109 ms (106–114) | -19% |
| ref | Edit that breaks a test until the agent is told (median) | 1232 ms (1150–1383) | 1196 ms (1128–1331) | -3% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.1 % core (0.1–0.2) | 0.2 % core (0.1–0.2) | +22% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (0.9–1.0) | 0.8 s (0.7–0.9) | -17% |
| ref | Daemon memory, peak | 398 MiB (385–419) | 371 MiB (335–396) | -7% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1036 MiB (1030–1041) | 1020 MiB (1013–1025) | -2% |
| ref | Store process memory, peak | 152 MiB (144–159) | 151 MiB (146–155) | -0% noise |
| ref | Store writes that held the lock over 250 ms | 0.7 (0–2) | 0 | -100% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 412 ms | n/a |  |
| ref | Logged lock holds, total | 0.2 s (0–0.7) | 0 s | -100% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -1% noise |
| ref | `squeal impact` memory, peak | 97 MiB (94–104) | 114 MiB (97–145) | +18% noise |
| wt-3 | Hook before each tool call (median) | 43 ms (40–50) | 48 ms (41–57) | +11% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 95 ms (76–109) | 101 ms (84–110) | +6% noise |
| wt-3 | Hook after each batch of tool calls (median) | 62 ms (57–69) | 66 ms (60–74) | +7% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 144 ms (131–155) | 146 ms (136–163) | +1% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 121 ms (85–153) | 122 ms (96–150) | +0% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 517 ms (247–720) | 429 ms (173–794) | -17% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 539 ms (125–816) | 647 ms (98–1126) | +20% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 1.7 (0–3) | 1.3 (0–3) | -20% noise |
| wt-3 | Hook at session start (slowest) | 193 ms (125–301) | 192 ms (129–284) | -1% noise |
| wt-3 | `squeal status` (slowest 5%) | 141 ms (128–150) | 170 ms (156–194) | +21% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1180 ms (1158–1198) | 1163 ms (1152–1181) | -1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.3 % core | +0% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.4) | 1.5 s (0.4–3.3) | +449% |
| wt-3 | Daemon memory, peak | 392 MiB (364–413) | 385 MiB (367–395) | -2% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 691 MiB (674–706) | 706 MiB (666–755) | +2% noise |
| wt-3 | Store process memory, peak | 206 MiB (204–209) | 204 MiB (199–206) | -1% noise |
| wt-3 | Store writes that held the lock over 250 ms | 2 (1–3) | 1.7 (0–3) | -17% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 306 ms (290–327) | 285 ms (273–296) | -7% noise |
| wt-3 | Logged lock holds, total | 0.6 s (0.3–0.9) | 0.4 s (0–0.8) | -23% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -4% noise |
| wt-3 | `squeal impact` memory, peak | 118 MiB (107–136) | 106 MiB (97–116) | -10% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 9 of 12 cells: ref@0.1.735-r2 86 ms ⚠️, ref@0.1.735-r3 115 ms ⚠️, ref@0.1.736-r1 118 ms ⚠️, ref@0.1.736-r3 113 ms ⚠️, wt-3@0.1.735-r1 101 ms ⚠️, wt-3@0.1.735-r3 109 ms ⚠️, wt-3@0.1.736-r1 84 ms ⚠️, wt-3@0.1.736-r2 109 ms ⚠️, wt-3@0.1.736-r3 110 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 11 of 12 cells: ref@0.1.735-r1 428 ms ❌, ref@0.1.735-r2 105 ms ⚠️, ref@0.1.735-r3 104 ms ⚠️, ref@0.1.736-r1 83 ms ⚠️, ref@0.1.736-r2 382 ms ❌, wt-3@0.1.735-r1 146 ms ⚠️, wt-3@0.1.735-r2 131 ms ⚠️, wt-3@0.1.735-r3 155 ms ⚠️, wt-3@0.1.736-r1 136 ms ⚠️, wt-3@0.1.736-r2 163 ms ⚠️, wt-3@0.1.736-r3 137 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 5 of 12 cells: ref@0.1.735-r1 1.58 x ⚠️, ref@0.1.735-r2 1.33 x ⚠️, ref@0.1.735-r3 1.37 x ⚠️, ref@0.1.736-r2 1.42 x ⚠️, ref@0.1.736-r3 1.37 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 2 of 12 cells: ref@0.1.735-r3 11154 ms ⚠️, wt-3@0.1.736-r2 10635 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 12 cells: ref@0.1.735-r1 391 MiB ⚠️, ref@0.1.735-r2 419 MiB ⚠️, ref@0.1.735-r3 385 MiB ⚠️, ref@0.1.736-r1 383 MiB ⚠️, ref@0.1.736-r2 396 MiB ⚠️, ref@0.1.736-r3 335 MiB ⚠️, wt-3@0.1.735-r1 399 MiB ⚠️, wt-3@0.1.735-r2 413 MiB ⚠️, wt-3@0.1.735-r3 364 MiB ⚠️, wt-3@0.1.736-r1 392 MiB ⚠️, wt-3@0.1.736-r2 367 MiB ⚠️, wt-3@0.1.736-r3 395 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 6 of 12 cells: ref@0.1.735-r3 2 ⚠️, wt-3@0.1.735-r1 1 ⚠️, wt-3@0.1.735-r2 2 ⚠️, wt-3@0.1.735-r3 3 ⚠️, wt-3@0.1.736-r1 2 ⚠️, wt-3@0.1.736-r3 3 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.735-r1: SHA-256 2404→2457 MiB/s, steal 0.1%
- ref@0.1.735-r2: SHA-256 2495→2331 MiB/s, steal 0.0%
- ref@0.1.735-r3: SHA-256 2352→2361 MiB/s, steal 0.2%
- ref@0.1.736-r1: SHA-256 2376→2509 MiB/s, steal 0.2%
- ref@0.1.736-r2: SHA-256 2517→2489 MiB/s, steal 0.0%
- ref@0.1.736-r3: SHA-256 2315→2454 MiB/s, steal 0.0%
- wt-3@0.1.735-r1: SHA-256 2550→2505 MiB/s, steal 0.0%
- wt-3@0.1.735-r2: SHA-256 2483→2575 MiB/s, steal 0.0%
- wt-3@0.1.735-r3: SHA-256 2499→2379 MiB/s, steal 0.0%
- wt-3@0.1.736-r1: SHA-256 2490→2496 MiB/s, steal 0.0%
- wt-3@0.1.736-r2: SHA-256 2515→2557 MiB/s, steal 0.0%
- wt-3@0.1.736-r3: SHA-256 2568→2504 MiB/s, steal 0.2%

## Every metric

| Metric | Healthy | Warn | ref@0.1.735-r1 | ref@0.1.735-r2 | ref@0.1.735-r3 | ref@0.1.736-r1 | ref@0.1.736-r2 | ref@0.1.736-r3 | wt-3@0.1.735-r1 | wt-3@0.1.735-r2 | wt-3@0.1.735-r3 | wt-3@0.1.736-r1 | wt-3@0.1.736-r2 | wt-3@0.1.736-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 49 ms | 45 ms | 54 ms | 39 ms | 37 ms | 42 ms | 50 ms | 40 ms | 40 ms | 46 ms | 41 ms | 57 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 77 ms ✅ | 86 ms ⚠️ | 115 ms ⚠️ | 118 ms ⚠️ | 77 ms ✅ | 113 ms ⚠️ | 101 ms ⚠️ | 76 ms ✅ | 109 ms ⚠️ | 84 ms ⚠️ | 109 ms ⚠️ | 110 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 62 ms | 58 ms | 70 ms | 51 ms | 50 ms | 53 ms | 69 ms | 60 ms | 57 ms | 64 ms | 60 ms | 74 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 428 ms ❌ | 105 ms ⚠️ | 104 ms ⚠️ | 83 ms ⚠️ | 382 ms ❌ | 78 ms ✅ | 146 ms ⚠️ | 131 ms ⚠️ | 155 ms ⚠️ | 136 ms ⚠️ | 163 ms ⚠️ | 137 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 102 ms | 112 ms | 177 ms | 189 ms | 124 ms | 131 ms | 127 ms | 85 ms | 153 ms | 96 ms | 150 ms | 120 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 108 ms | 119 ms | 192 ms | 206 ms | 136 ms | 136 ms | 134 ms | 89 ms | 175 ms | 106 ms | 197 ms | 127 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 687 ms | 507 ms | 818 ms | 99 ms | 502 ms | 89 ms | 247 ms | 585 ms | 720 ms | 173 ms | 794 ms | 320 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 729 ms | 647 ms | 1068 ms | 104 ms | 514 ms | 93 ms | 280 ms | 908 ms | 762 ms | 223 ms | 1055 ms | 808 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 633 ms | 553 ms | 1023 ms | 63 ms | 445 ms | 74 ms | 125 ms | 816 ms | 676 ms | 98 ms | 1126 ms | 717 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 633 ms | 553 ms | 1023 ms | 63 ms | 445 ms | 74 ms | 125 ms | 816 ms | 676 ms | 98 ms | 1126 ms | 717 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 2 | 1 | 1 | 0 | 2 | 0 | 0 | 2 | 3 | 0 | 3 | 1 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 120 ms ✅ | 155 ms ✅ | 235 ms ✅ | 142 ms ✅ | 228 ms ✅ | 177 ms ✅ | 153 ms ✅ | 301 ms ✅ | 125 ms ✅ | 129 ms ✅ | 284 ms ✅ | 161 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 98 ms ✅ | 78 ms ✅ | 88 ms ✅ | 84 ms ✅ | 88 ms ✅ | 204 ms ✅ | 119 ms ✅ | 130 ms ✅ | 149 ms ✅ | 117 ms ✅ | 116 ms ✅ | 153 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 145 ms ✅ | 131 ms ✅ | 129 ms ✅ | 108 ms ✅ | 106 ms ✅ | 114 ms ✅ | 144 ms ✅ | 150 ms ✅ | 128 ms ✅ | 156 ms ✅ | 160 ms ✅ | 194 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 149 ms ✅ | 141 ms ✅ | 138 ms ✅ | 102 ms ✅ | 107 ms ✅ | 107 ms ✅ | 136 ms ✅ | 137 ms ✅ | 109 ms ✅ | 144 ms ✅ | 138 ms ✅ | 183 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 1002 ms ✅ | 1178 ms ✅ | 1033 ms ✅ | 791 ms ✅ | 1361 ms ✅ | 857 ms ✅ | 966 ms ✅ | 633 ms ✅ | 564 ms ✅ | 639 ms ✅ | 1539 ms ✅ | 743 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 256 ms ✅ | 213 ms ✅ | 199 ms ✅ | 287 ms ✅ | 199 ms ✅ | 285 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.58 x ⚠️ | 1.33 x ⚠️ | 1.37 x ⚠️ | 1.20 x ✅ | 1.42 x ⚠️ | 1.37 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 47 s | 42 s | 43 s | 42 s | 43 s | 44 s | 42 s | 39 s | 39 s | 43 s | 41 s | 43 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1383 ms ✅ | 1164 ms ✅ | 1150 ms ✅ | 1129 ms ✅ | 1331 ms ✅ | 1128 ms ✅ | 1198 ms ✅ | 1158 ms ✅ | 1184 ms ✅ | 1158 ms ✅ | 1152 ms ✅ | 1181 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1965 ms ✅ | 1463 ms ✅ | 2982 ms ✅ | 954 ms ✅ | 1429 ms ✅ | 1455 ms ✅ | 1446 ms ✅ | 1448 ms ✅ | 966 ms ✅ | 1461 ms ✅ | 1469 ms ✅ | 1024 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 6524 ms ✅ | 7537 ms ✅ | 11154 ms ⚠️ | 6454 ms ✅ | 7093 ms ✅ | 7024 ms ✅ | 7089 ms ✅ | 7509 ms ✅ | 6463 ms ✅ | 7502 ms ✅ | 10635 ms ⚠️ | 8617 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 40 s ✅ | 40 s ✅ | 40 s ✅ | 41 s ✅ | 35 s ✅ | 40 s ✅ | 122 s ✅ | 118 s ✅ | 118 s ✅ | 107 s ✅ | 102 s ✅ | 117 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.1 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 391 MiB ⚠️ | 419 MiB ⚠️ | 385 MiB ⚠️ | 383 MiB ⚠️ | 396 MiB ⚠️ | 335 MiB ⚠️ | 399 MiB ⚠️ | 413 MiB ⚠️ | 364 MiB ⚠️ | 392 MiB ⚠️ | 367 MiB ⚠️ | 395 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1030 MiB ✅ | 1037 MiB ✅ | 1041 MiB ✅ | 1021 MiB ✅ | 1025 MiB ✅ | 1013 MiB ✅ | 706 MiB ✅ | 692 MiB ✅ | 674 MiB ✅ | 666 MiB ✅ | 697 MiB ✅ | 755 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 0.9 s | 1.0 s | 0.8 s | 0.7 s | 0.9 s | 0.4 s | 0.2 s | 0.2 s | 0.9 s | 3.3 s | 0.4 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.8 s | 0.9 s | 1 s | 0.8 s | 0.7 s | 0.8 s | 2.1 s | 1.8 s | 1.8 s | 2.0 s | 1.8 s | 2.3 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 144 MiB | 159 MiB | 152 MiB | 155 MiB | 154 MiB | 146 MiB | 204 MiB | 205 MiB | 209 MiB | 205 MiB | 206 MiB | 199 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 2 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ⚠️ | 2 ⚠️ | 3 ⚠️ | 2 ⚠️ | 0 ✅ | 3 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 19 MiB | 18 MiB | 19 MiB | 18 MiB | 20 MiB | 40 MiB | 36 MiB | 39 MiB | 40 MiB | 48 MiB | 42 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 147 ms | 171 ms | 169 ms | 174 ms | 198 ms | 222 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 11 s | 14 s | 20 s | 10 s | 9.7 s | 11 s | 25 s | 28 s | 21 s | 22 s | 39 s | 36 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 94 MiB | 94 MiB | 104 MiB | 97 MiB | 145 MiB | 100 MiB | 107 MiB | 111 MiB | 136 MiB | 106 MiB | 116 MiB | 97 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | 412 ms | n/a | n/a | n/a | 290 ms | 301 ms | 327 ms | 296 ms | n/a | 273 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0.7 s | 0 s | 0 s | 0 s | 0.3 s | 0.6 s | 0.9 s | 0.5 s | 0 s | 0.8 s |
