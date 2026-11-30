# Squeal performance scorecard

Squeal 0.1.677 vs 0.1.678 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2608 MiB/s · 2026-11-30T14:31:18.955Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 87 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 84 | 95 | 94 | 79 | 86 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.677-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.677-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 100 | 88 | 100 | 83 | 100 |
| ref@0.1.677-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.678-r1 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.678-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.678-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| size-l@0.1.677-r1 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.677-r2 | 2000 | 1 | 0% | 0 | ✅ | 86 | 88 | 100 | 100 | 67 | 75 |
| size-l@0.1.677-r3 | 2000 | 1 | 0% | 0 | ✅ | 78 | 88 | 100 | 100 | 50 | 50 |
| size-l@0.1.678-r1 | 2000 | 1 | 0% | 0 | ✅ | 86 | 88 | 100 | 100 | 67 | 75 |
| size-l@0.1.678-r2 | 2000 | 1 | 0% | 0 | ✅ | 86 | 88 | 100 | 100 | 67 | 75 |
| size-l@0.1.678-r3 | 2000 | 1 | 0% | 0 | ✅ | 83 | 88 | 100 | 100 | 50 | 75 |
| wt-3@0.1.677-r1 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.677-r2 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.677-r3 | 500 | 3 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| wt-3@0.1.678-r1 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.678-r2 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.678-r3 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| load-50@0.1.677-r1 | 500 | 1 | 50% | 0 | ✅ | 94 | 100 | 88 | 100 | 83 | 100 |
| load-50@0.1.677-r2 | 500 | 1 | 50% | 0 | ✅ | 94 | 100 | 88 | 100 | 83 | 100 |
| load-50@0.1.677-r3 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.678-r1 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.678-r2 | 500 | 1 | 50% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| load-50@0.1.678-r3 | 500 | 1 | 50% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| stress@0.1.677-r1 | 500 | 6 | 100% | 0 | ✅ | 81 | 75 | 100 | 70 | 83 | 75 |
| stress@0.1.677-r2 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.677-r3 | 500 | 6 | 100% | 0 | ✅ | 64 | 50 | 75 | 60 | 83 | 50 |
| stress@0.1.678-r1 | 500 | 6 | 100% | 0 | ✅ | 81 | 75 | 100 | 70 | 83 | 75 |
| stress@0.1.678-r2 | 500 | 6 | 100% | 0 | ✅ | 76 | 63 | 88 | 70 | 83 | 75 |
| stress@0.1.678-r3 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |

## 0.1.677 compared with 0.1.678 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.677 | 3 | ✅ | 94 (94–94) |  |  |  |  |  |  |
| ref | 0.1.678 | 3 | ✅ | 95 (94–97) | +1 noise | +0 | +4 | +0 | +0 | +0 |
| size-l | 0.1.677 | 3 | ✅ | 81 (78–86) |  |  |  |  |  |  |
| size-l | 0.1.678 | 3 | ✅ | 85 (83–86) | +3 noise | +0 | +0 | +0 | +0 | +17 |
| wt-3 | 0.1.677 | 3 | ✅ | 95 (94–97) |  |  |  |  |  |  |
| wt-3 | 0.1.678 | 3 | ✅ | 93 (92–94) | -2 noise | -8 | +0 | +0 | +0 | +0 |
| load-50 | 0.1.677 | 3 | ✅ | 93 (92–94) |  |  |  |  |  |  |
| load-50 | 0.1.678 | 3 | ✅ | 93 (92–94) | -1 noise | -8 | +4 | +0 | +0 | +0 |
| stress | 0.1.677 | 3 | ✅ | 70 (64–81) |  |  |  |  |  |  |
| stress | 0.1.678 | 3 | ✅ | 74 (66–81) | +4 noise | +4 | +4 | +3 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.677 | 0.1.678 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 38 ms (36–40) | 38 ms (34–43) | +1% noise |
| ref | Hook before each tool call (slowest 5%) | 59 ms (56–62) | 61 ms (57–66) | +4% noise |
| ref | Hook after each batch of tool calls (median) | 48 ms (42–56) | 47 ms (42–53) | -1% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 78 ms (73–81) | 78 ms (73–81) | -0% noise |
| ref | Hook before each tool call (slowest 1%) | 64 ms (57–68) | 63 ms (57–69) | -2% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 84 ms (76–88) | 89 ms (81–100) | +7% noise |
| ref | Hook write wait for the daemon main thread (longest) | 4 ms (3–5) | 2.7 ms (1–4) | -33% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 83 ms (75–97) | 74 ms (68–85) | -10% noise |
| ref | `squeal status` (slowest 5%) | 102 ms (89–115) | 103 ms (90–113) | +1% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1120 ms (1114–1132) | 1119 ms (1111–1128) | -0% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.3) | 0.2 % core (0.1–0.3) | -19% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.7 s (0.7–0.8) | 0.7 s (0.7–0.8) | -2% noise |
| ref | Daemon memory, peak | 401 MiB (383–421) | 408 MiB (406–410) | +2% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1082 MiB (1059–1114) | 1080 MiB (1076–1086) | -0% noise |
| ref | Store process memory, peak | 149 MiB (147–150) | 151 MiB (150–152) | +1% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -2% noise |
| ref | `squeal impact` memory, peak | 110 MiB (99–121) | 109 MiB (99–116) | -1% noise |
| size-l | Hook before each tool call (median) | 41 ms (39–43) | 36 ms (35–37) | -13% |
| size-l | Hook before each tool call (slowest 5%) | 63 ms (62–65) | 51 ms (41–62) | -19% |
| size-l | Hook after each batch of tool calls (median) | 67 ms (60–74) | 56 ms (54–57) | -17% |
| size-l | Hook after each batch of tool calls (slowest 5%) | 159 ms (143–187) | 126 ms (118–135) | -21% |
| size-l | Hook before each tool call (slowest 1%) | 112 ms (103–120) | 86 ms (41–113) | -23% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 174 ms (153–202) | 150 ms (145–157) | -14% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 24 ms (9–53) | 29 ms (4–50) | +18% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 156 ms (139–170) | 160 ms (131–191) | +3% noise |
| size-l | `squeal status` (slowest 5%) | 151 ms (136–159) | 128 ms (113–143) | -15% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1211 ms (1194–1242) | 1184 ms (1170–1199) | -2% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.4 % core (0.3–0.5) | +24% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 1.8 s (1.8–1.9) | 1.7 s (1.6–1.8) | -7% noise |
| size-l | Daemon memory, peak | 604 MiB (580–641) | 575 MiB (543–607) | -5% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1482 MiB (1442–1537) | 1423 MiB (1396–1475) | -4% noise |
| size-l | Store process memory, peak | 257 MiB (240–271) | 254 MiB (250–261) | -1% noise |
| size-l | Store writes that held the lock over 250 ms | 3.7 (1–6) | 1.3 (1–2) | -64% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1359 ms (1331–1393) | 1297 ms (1233–1354) | -5% noise |
| size-l | Logged lock holds, total | 2.1 s (1.4–2.6) | 1.4 s (1.2–1.6) | -32% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.4–0.5) | 0.5 s | +7% noise |
| size-l | `squeal impact` memory, peak | 217 MiB (201–235) | 237 MiB (233–245) | +9% noise |
| wt-3 | Hook before each tool call (median) | 39 ms (38–40) | 41 ms (35–47) | +7% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 69 ms (64–78) | 74 ms (61–87) | +7% noise |
| wt-3 | Hook after each batch of tool calls (median) | 53 ms (53–54) | 59 ms (52–64) | +11% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 89 ms (79–101) | 93 ms (84–102) | +5% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 94 ms (82–110) | 90 ms (79–99) | -5% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 110 ms (90–148) | 121 ms (96–137) | +10% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 20 ms (7–38) | 9.3 ms (3–18) | -53% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 80 ms (72–90) | 73 ms (71–78) | -8% noise |
| wt-3 | `squeal status` (slowest 5%) | 118 ms (110–126) | 130 ms (114–138) | +10% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1119 ms (1115–1124) | 1128 ms (1111–1140) | +1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.3 % core (0.2–0.3) | -19% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.5) | 0.2 s | -30% noise |
| wt-3 | Daemon memory, peak | 410 MiB (394–440) | 428 MiB (416–434) | +4% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 729 MiB (708–751) | 736 MiB (724–756) | +1% noise |
| wt-3 | Store process memory, peak | 206 MiB (195–215) | 211 MiB (204–215) | +2% noise |
| wt-3 | Store writes that held the lock over 250 ms | 0 | 0 |  |
| wt-3 | Logged lock holds, total | 0 s | 0 s |  |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -16% |
| wt-3 | `squeal impact` memory, peak | 114 MiB (94–142) | 117 MiB (112–122) | +3% noise |
| load-50 | Hook before each tool call (median) | 37 ms (36–39) | 37 ms (37–39) | +0% noise |
| load-50 | Hook before each tool call (slowest 5%) | 61 ms (59–62) | 69 ms (64–72) | +13% |
| load-50 | Hook after each batch of tool calls (median) | 53 ms (49–60) | 52 ms (48–55) | -1% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 77 ms (70–82) | 90 ms (82–98) | +17% |
| load-50 | Hook before each tool call (slowest 1%) | 68 ms (61–77) | 75 ms (65–83) | +11% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 83 ms (79–90) | 106 ms (87–122) | +28% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 1 ms | 2 ms | +100% |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 79 ms (75–82) | 79 ms (70–88) | +0% noise |
| load-50 | `squeal status` (slowest 5%) | 105 ms (96–120) | 103 ms (96–108) | -2% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1124 ms (1118–1131) | 1124 ms (1118–1127) | -0% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.1–0.2) | 0.3 % core (0.1–0.4) | +53% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 0.7 s (0.6–0.8) | 0.7 s (0.7–0.8) | +7% noise |
| load-50 | Daemon memory, peak | 409 MiB (400–415) | 442 MiB (397–466) | +8% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1068 MiB (1042–1101) | 1094 MiB (1070–1117) | +2% noise |
| load-50 | Store process memory, peak | 158 MiB (152–165) | 155 MiB (145–167) | -2% noise |
| load-50 | Store writes that held the lock over 250 ms | 0 | 0 |  |
| load-50 | Logged lock holds, total | 0 s | 0 s |  |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | +2% noise |
| load-50 | `squeal impact` memory, peak | 119 MiB (113–126) | 122 MiB (114–127) | +3% noise |
| stress | Hook before each tool call (median) | 113 ms (78–132) | 92 ms (78–109) | -19% noise |
| stress | Hook before each tool call (slowest 5%) | 197 ms (131–241) | 166 ms (137–208) | -16% noise |
| stress | Hook after each batch of tool calls (median) | 145 ms (101–168) | 122 ms (98–151) | -16% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 263 ms (172–315) | 217 ms (170–267) | -17% noise |
| stress | Hook before each tool call (slowest 1%) | 264 ms (183–324) | 181 ms (160–217) | -32% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 346 ms (210–435) | 274 ms (229–331) | -21% noise |
| stress | Hook write wait for the daemon main thread (longest) | 141 ms (12–359) | 54 ms (14–78) | -62% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 0.7 (0–2) | 0 | -100% noise |
| stress | Hook at session start (slowest) | 178 ms (165–190) | 224 ms (162–319) | +26% noise |
| stress | `squeal status` (slowest 5%) | 353 ms (223–438) | 310 ms (242–355) | -12% noise |
| stress | Edit that breaks a test until the agent is told (median) | 2925 ms (2331–3687) | 2410 ms (2310–2559) | -18% noise |
| stress | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.3) | 0.3 % core (0.3–0.4) | +25% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.4–1.4) | 1.1 s (0.8–1.4) | +27% noise |
| stress | Daemon memory, peak | 343 MiB (340–347) | 346 MiB (331–362) | +1% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 713 MiB (678–753) | 706 MiB (673–755) | -1% noise |
| stress | Store process memory, peak | 234 MiB (212–265) | 214 MiB (209–220) | -9% noise |
| stress | Store writes that held the lock over 250 ms | 5 (3–6) | 2.7 (2–4) | -47% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 360 ms (308–443) | 680 ms (264–1511) | +89% noise |
| stress | Logged lock holds, total | 1.6 s (0.9–2.2) | 1.2 s (0.5–2.4) | -30% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.5) | 0.3 s (0.3–0.4) | -18% noise |
| stress | `squeal impact` memory, peak | 127 MiB (117–132) | 125 MiB (119–136) | -1% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 7 of 30 cells: wt-3@0.1.678-r2 87 ms ⚠️, stress@0.1.677-r1 131 ms ⚠️, stress@0.1.677-r2 241 ms ❌, stress@0.1.677-r3 220 ms ❌, stress@0.1.678-r1 137 ms ⚠️, stress@0.1.678-r2 152 ms ⚠️, stress@0.1.678-r3 208 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 25 of 30 cells: ref@0.1.677-r1 80 ms ⚠️, ref@0.1.677-r3 81 ms ⚠️, ref@0.1.678-r2 80 ms ⚠️, ref@0.1.678-r3 81 ms ⚠️, size-l@0.1.677-r1 147 ms ⚠️, size-l@0.1.677-r2 187 ms ⚠️, size-l@0.1.677-r3 143 ms ⚠️, size-l@0.1.678-r1 135 ms ⚠️, size-l@0.1.678-r2 126 ms ⚠️, size-l@0.1.678-r3 118 ms ⚠️, wt-3@0.1.677-r1 87 ms ⚠️, wt-3@0.1.677-r2 101 ms ⚠️, wt-3@0.1.678-r1 84 ms ⚠️, wt-3@0.1.678-r2 102 ms ⚠️, wt-3@0.1.678-r3 93 ms ⚠️, load-50@0.1.677-r3 82 ms ⚠️, load-50@0.1.678-r1 91 ms ⚠️, load-50@0.1.678-r2 98 ms ⚠️, load-50@0.1.678-r3 82 ms ⚠️, stress@0.1.677-r1 172 ms ⚠️, stress@0.1.677-r2 315 ms ❌, stress@0.1.677-r3 300 ms ❌, stress@0.1.678-r1 170 ms ⚠️, stress@0.1.678-r2 214 ms ❌, stress@0.1.678-r3 267 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 4 of 30 cells: stress@0.1.677-r2 398 ms ⚠️, stress@0.1.677-r3 438 ms ⚠️, stress@0.1.678-r2 334 ms ⚠️, stress@0.1.678-r3 355 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 3 of 30 cells: stress@0.1.677-r2 453 ms ⚠️, stress@0.1.677-r3 400 ms ⚠️, stress@0.1.678-r3 342 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 6 of 30 cells: ref@0.1.677-r2 1.34 x ⚠️, load-50@0.1.677-r1 1.43 x ⚠️, load-50@0.1.677-r2 1.33 x ⚠️, load-50@0.1.677-r3 1.30 x ⚠️, load-50@0.1.678-r1 1.33 x ⚠️, load-50@0.1.678-r2 1.41 x ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 1 of 30 cells: stress@0.1.677-r3 3687 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 6 of 30 cells: stress@0.1.677-r1 11723 ms ⚠️, stress@0.1.677-r2 24331 ms ⚠️, stress@0.1.677-r3 25473 ms ⚠️, stress@0.1.678-r1 12679 ms ⚠️, stress@0.1.678-r2 17049 ms ⚠️, stress@0.1.678-r3 20291 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 30 cells: stress@0.1.677-r1 late ❌, stress@0.1.677-r2 late ❌, stress@0.1.677-r3 late ❌, stress@0.1.678-r1 late ❌, stress@0.1.678-r2 late ❌, stress@0.1.678-r3 late ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 30 of 30 cells: ref@0.1.677-r1 398 MiB ⚠️, ref@0.1.677-r2 421 MiB ⚠️, ref@0.1.677-r3 383 MiB ⚠️, ref@0.1.678-r1 410 MiB ⚠️, ref@0.1.678-r2 406 MiB ⚠️, ref@0.1.678-r3 407 MiB ⚠️, size-l@0.1.677-r1 590 MiB ⚠️, size-l@0.1.677-r2 580 MiB ⚠️, size-l@0.1.677-r3 641 MiB ❌, size-l@0.1.678-r1 575 MiB ⚠️, size-l@0.1.678-r2 543 MiB ⚠️, size-l@0.1.678-r3 607 MiB ❌, wt-3@0.1.677-r1 397 MiB ⚠️, wt-3@0.1.677-r2 394 MiB ⚠️, wt-3@0.1.677-r3 440 MiB ⚠️, wt-3@0.1.678-r1 434 MiB ⚠️, wt-3@0.1.678-r2 416 MiB ⚠️, wt-3@0.1.678-r3 434 MiB ⚠️, load-50@0.1.677-r1 415 MiB ⚠️, load-50@0.1.677-r2 414 MiB ⚠️, load-50@0.1.677-r3 400 MiB ⚠️, load-50@0.1.678-r1 463 MiB ⚠️, load-50@0.1.678-r2 466 MiB ⚠️, load-50@0.1.678-r3 397 MiB ⚠️, stress@0.1.677-r1 340 MiB ⚠️, stress@0.1.677-r2 342 MiB ⚠️, stress@0.1.677-r3 347 MiB ⚠️, stress@0.1.678-r1 346 MiB ⚠️, stress@0.1.678-r2 362 MiB ⚠️, stress@0.1.678-r3 331 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 30 cells: size-l@0.1.677-r1 1465 MiB ⚠️, size-l@0.1.677-r2 1442 MiB ⚠️, size-l@0.1.677-r3 1537 MiB ⚠️, size-l@0.1.678-r1 1397 MiB ⚠️, size-l@0.1.678-r2 1475 MiB ⚠️, size-l@0.1.678-r3 1396 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 12 of 30 cells: size-l@0.1.677-r1 4 ❌, size-l@0.1.677-r2 1 ⚠️, size-l@0.1.677-r3 6 ❌, size-l@0.1.678-r1 1 ⚠️, size-l@0.1.678-r2 2 ⚠️, size-l@0.1.678-r3 1 ⚠️, stress@0.1.677-r1 3 ⚠️, stress@0.1.677-r2 6 ❌, stress@0.1.677-r3 6 ❌, stress@0.1.678-r1 2 ⚠️, stress@0.1.678-r2 2 ⚠️, stress@0.1.678-r3 4 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.677-r1: SHA-256 2592→2531 MiB/s, steal 0.0%
- ref@0.1.677-r2: SHA-256 2526→2515 MiB/s, steal 0.0%
- ref@0.1.677-r3: SHA-256 2523→2543 MiB/s, steal 0.0%
- ref@0.1.678-r1: SHA-256 2511→2600 MiB/s, steal 0.0%
- ref@0.1.678-r2: SHA-256 2611→2520 MiB/s, steal 0.0%
- ref@0.1.678-r3: SHA-256 2546→2525 MiB/s, steal 0.0%
- size-l@0.1.677-r1: SHA-256 2536→2512 MiB/s, steal 0.0%
- size-l@0.1.677-r2: SHA-256 2511→2479 MiB/s, steal 0.1%
- size-l@0.1.677-r3: SHA-256 2527→2569 MiB/s, steal 0.0%
- size-l@0.1.678-r1: SHA-256 2510→2532 MiB/s, steal 0.0%
- size-l@0.1.678-r2: SHA-256 2483→2452 MiB/s, steal 0.1%
- size-l@0.1.678-r3: SHA-256 2461→2537 MiB/s, steal 0.1%
- wt-3@0.1.677-r1: SHA-256 2561→2511 MiB/s, steal 0.0%
- wt-3@0.1.677-r2: SHA-256 2558→2558 MiB/s, steal 0.1%
- wt-3@0.1.677-r3: SHA-256 2535→2503 MiB/s, steal 0.0%
- wt-3@0.1.678-r1: SHA-256 2518→2578 MiB/s, steal 0.0%
- wt-3@0.1.678-r2: SHA-256 2575→2555 MiB/s, steal 0.1%
- wt-3@0.1.678-r3: SHA-256 2539→2622 MiB/s, steal 0.0%
- load-50@0.1.677-r1: SHA-256 2462→2619 MiB/s, steal 0.0%
- load-50@0.1.677-r2: SHA-256 2634→2584 MiB/s, steal 0.0%
- load-50@0.1.677-r3: SHA-256 2624→2622 MiB/s, steal 0.0%
- load-50@0.1.678-r1: SHA-256 2620→2454 MiB/s, steal 0.0%
- load-50@0.1.678-r2: SHA-256 2596→2587 MiB/s, steal 0.0%
- load-50@0.1.678-r3: SHA-256 2604→2624 MiB/s, steal 0.0%
- stress@0.1.677-r1: SHA-256 2629→2612 MiB/s, steal 0.0%
- stress@0.1.677-r2: SHA-256 2542→2504 MiB/s, steal 0.0%
- stress@0.1.677-r3: SHA-256 2527→2511 MiB/s, steal 0.0%
- stress@0.1.678-r1: SHA-256 2613→2566 MiB/s, steal 0.0%
- stress@0.1.678-r2: SHA-256 2574→2527 MiB/s, steal 0.0%
- stress@0.1.678-r3: SHA-256 2515→2627 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.677-r1 | ref@0.1.677-r2 | ref@0.1.677-r3 | ref@0.1.678-r1 | ref@0.1.678-r2 | ref@0.1.678-r3 | size-l@0.1.677-r1 | size-l@0.1.677-r2 | size-l@0.1.677-r3 | size-l@0.1.678-r1 | size-l@0.1.678-r2 | size-l@0.1.678-r3 | wt-3@0.1.677-r1 | wt-3@0.1.677-r2 | wt-3@0.1.677-r3 | wt-3@0.1.678-r1 | wt-3@0.1.678-r2 | wt-3@0.1.678-r3 | load-50@0.1.677-r1 | load-50@0.1.677-r2 | load-50@0.1.677-r3 | load-50@0.1.678-r1 | load-50@0.1.678-r2 | load-50@0.1.678-r3 | stress@0.1.677-r1 | stress@0.1.677-r2 | stress@0.1.677-r3 | stress@0.1.678-r1 | stress@0.1.678-r2 | stress@0.1.678-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 36 ms | 36 ms | 40 ms | 34 ms | 37 ms | 43 ms | 43 ms | 41 ms | 39 ms | 36 ms | 37 ms | 35 ms | 38 ms | 40 ms | 38 ms | 35 ms | 47 ms | 41 ms | 36 ms | 36 ms | 39 ms | 37 ms | 37 ms | 39 ms | 78 ms | 132 ms | 130 ms | 78 ms | 88 ms | 109 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 56 ms ✅ | 60 ms ✅ | 62 ms ✅ | 57 ms ✅ | 61 ms ✅ | 66 ms ✅ | 63 ms ✅ | 65 ms ✅ | 62 ms ✅ | 62 ms ✅ | 52 ms ✅ | 41 ms ✅ | 65 ms ✅ | 78 ms ✅ | 64 ms ✅ | 61 ms ✅ | 87 ms ⚠️ | 75 ms ✅ | 59 ms ✅ | 62 ms ✅ | 62 ms ✅ | 70 ms ✅ | 64 ms ✅ | 72 ms ✅ | 131 ms ⚠️ | 241 ms ❌ | 220 ms ❌ | 137 ms ⚠️ | 152 ms ⚠️ | 208 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 42 ms | 45 ms | 56 ms | 42 ms | 46 ms | 53 ms | 69 ms | 74 ms | 60 ms | 57 ms | 57 ms | 54 ms | 53 ms | 54 ms | 53 ms | 52 ms | 64 ms | 61 ms | 49 ms | 50 ms | 60 ms | 55 ms | 48 ms | 54 ms | 101 ms | 167 ms | 168 ms | 98 ms | 117 ms | 151 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 80 ms ⚠️ | 73 ms ✅ | 81 ms ⚠️ | 73 ms ✅ | 80 ms ⚠️ | 81 ms ⚠️ | 147 ms ⚠️ | 187 ms ⚠️ | 143 ms ⚠️ | 135 ms ⚠️ | 126 ms ⚠️ | 118 ms ⚠️ | 87 ms ⚠️ | 101 ms ⚠️ | 79 ms ✅ | 84 ms ⚠️ | 102 ms ⚠️ | 93 ms ⚠️ | 79 ms ✅ | 70 ms ✅ | 82 ms ⚠️ | 91 ms ⚠️ | 98 ms ⚠️ | 82 ms ⚠️ | 172 ms ⚠️ | 315 ms ❌ | 300 ms ❌ | 170 ms ⚠️ | 214 ms ❌ | 267 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 57 ms | 67 ms | 68 ms | 57 ms | 62 ms | 69 ms | 103 ms | 120 ms | 112 ms | 113 ms | 105 ms | 41 ms | 82 ms | 110 ms | 91 ms | 79 ms | 99 ms | 91 ms | 61 ms | 66 ms | 77 ms | 83 ms | 65 ms | 78 ms | 183 ms | 285 ms | 324 ms | 160 ms | 166 ms | 217 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 57 ms | 69 ms | 69 ms | 57 ms | 62 ms | 70 ms | 113 ms | 134 ms | 124 ms | 125 ms | 119 ms | 41 ms | 85 ms | 127 ms | 101 ms | 91 ms | 103 ms | 91 ms | 62 ms | 67 ms | 81 ms | 86 ms | 65 ms | 80 ms | 196 ms | 299 ms | 337 ms | 166 ms | 211 ms | 234 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 87 ms | 76 ms | 88 ms | 81 ms | 87 ms | 100 ms | 166 ms | 202 ms | 153 ms | 146 ms | 157 ms | 145 ms | 92 ms | 148 ms | 90 ms | 96 ms | 130 ms | 137 ms | 80 ms | 79 ms | 90 ms | 110 ms | 122 ms | 87 ms | 210 ms | 435 ms | 391 ms | 229 ms | 262 ms | 331 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 88 ms | 76 ms | 90 ms | 82 ms | 87 ms | 107 ms | 173 ms | 203 ms | 155 ms | 150 ms | 168 ms | 154 ms | 104 ms | 151 ms | 91 ms | 101 ms | 150 ms | 170 ms | 80 ms | 81 ms | 92 ms | 115 ms | 129 ms | 88 ms | 246 ms | 548 ms | 542 ms | 310 ms | 286 ms | 377 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 5 ms | 3 ms | 4 ms | 3 ms | 1 ms | 4 ms | 53 ms | 9 ms | 11 ms | 32 ms | 50 ms | 4 ms | 38 ms | 2 ms | 7 ms | 7 ms | 18 ms | 3 ms | 1 ms | 1 ms | 1 ms | 2 ms | 2 ms | 2 ms | 12 ms | 359 ms | 53 ms | 69 ms | 14 ms | 78 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 5 ms | 3 ms | 4 ms | 3 ms | 1 ms | 4 ms | 53 ms | 9 ms | 11 ms | 32 ms | 50 ms | 4 ms | 38 ms | 15 ms | 7 ms | 7 ms | 18 ms | 3 ms | 1 ms | 1 ms | 1 ms | 2 ms | 2 ms | 2 ms | 12 ms | 359 ms | 53 ms | 69 ms | 14 ms | 78 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 75 ms ✅ | 97 ms ✅ | 76 ms ✅ | 71 ms ✅ | 68 ms ✅ | 85 ms ✅ | 139 ms ✅ | 170 ms ✅ | 159 ms ✅ | 191 ms ✅ | 157 ms ✅ | 131 ms ✅ | 72 ms ✅ | 90 ms ✅ | 77 ms ✅ | 71 ms ✅ | 78 ms ✅ | 71 ms ✅ | 82 ms ✅ | 75 ms ✅ | 80 ms ✅ | 80 ms ✅ | 88 ms ✅ | 70 ms ✅ | 179 ms ✅ | 165 ms ✅ | 190 ms ✅ | 162 ms ✅ | 190 ms ✅ | 319 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 80 ms ✅ | 91 ms ✅ | 70 ms ✅ | 70 ms ✅ | 85 ms ✅ | 82 ms ✅ | 231 ms ✅ | 200 ms ✅ | 141 ms ✅ | 215 ms ✅ | 241 ms ✅ | 189 ms ✅ | 134 ms ✅ | 118 ms ✅ | 99 ms ✅ | 114 ms ✅ | 96 ms ✅ | 76 ms ✅ | 81 ms ✅ | 94 ms ✅ | 76 ms ✅ | 77 ms ✅ | 82 ms ✅ | 75 ms ✅ | 156 ms ✅ | 247 ms ✅ | 229 ms ✅ | 155 ms ✅ | 219 ms ✅ | 141 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 89 ms ✅ | 115 ms ✅ | 102 ms ✅ | 90 ms ✅ | 105 ms ✅ | 113 ms ✅ | 159 ms ✅ | 157 ms ✅ | 136 ms ✅ | 143 ms ✅ | 127 ms ✅ | 113 ms ✅ | 110 ms ✅ | 126 ms ✅ | 117 ms ✅ | 114 ms ✅ | 137 ms ✅ | 138 ms ✅ | 96 ms ✅ | 100 ms ✅ | 120 ms ✅ | 106 ms ✅ | 96 ms ✅ | 108 ms ✅ | 223 ms ✅ | 398 ms ⚠️ | 438 ms ⚠️ | 242 ms ✅ | 334 ms ⚠️ | 355 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 90 ms ✅ | 106 ms ✅ | 100 ms ✅ | 82 ms ✅ | 96 ms ✅ | 110 ms ✅ | 146 ms ✅ | 144 ms ✅ | 134 ms ✅ | 136 ms ✅ | 118 ms ✅ | 117 ms ✅ | 112 ms ✅ | 131 ms ✅ | 117 ms ✅ | 117 ms ✅ | 139 ms ✅ | 137 ms ✅ | 95 ms ✅ | 99 ms ✅ | 137 ms ✅ | 97 ms ✅ | 97 ms ✅ | 114 ms ✅ | 245 ms ✅ | 453 ms ⚠️ | 400 ms ⚠️ | 274 ms ✅ | 296 ms ✅ | 342 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 279 ms ✅ | 334 ms ✅ | 275 ms ✅ | 296 ms ✅ | 283 ms ✅ | 286 ms ✅ | 291 ms ✅ | 305 ms ✅ | 278 ms ✅ | 274 ms ✅ | 299 ms ✅ | 284 ms ✅ | 267 ms ✅ | 278 ms ✅ | 275 ms ✅ | 293 ms ✅ | 272 ms ✅ | 291 ms ✅ | 314 ms ✅ | 298 ms ✅ | 284 ms ✅ | 295 ms ✅ | 296 ms ✅ | 290 ms ✅ | 470 ms ✅ | 740 ms ✅ | 640 ms ✅ | 471 ms ✅ | 583 ms ✅ | 810 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 188 ms ✅ | 260 ms ✅ | 195 ms ✅ | 202 ms ✅ | 195 ms ✅ | 191 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 583 ms ✅ | 631 ms ✅ | 691 ms ✅ | 478 ms ✅ | 473 ms ✅ | 765 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.28 x ✅ | 1.34 x ⚠️ | 1.23 x ✅ | 1.25 x ✅ | 1.23 x ✅ | 1.20 x ✅ | 1.16 x ✅ | 1.21 x ✅ | 1.20 x ✅ | 1.20 x ✅ | 1.24 x ✅ | 1.27 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1.43 x ⚠️ | 1.33 x ⚠️ | 1.30 x ⚠️ | 1.33 x ⚠️ | 1.41 x ⚠️ | 1.29 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 35 s | 38 s | 35 s | 36 s | 34 s | 34 s | 137 s | 144 s | 139 s | 137 s | 146 s | 147 s | 34 s | 37 s | 35 s | 39 s | 35 s | 34 s | 53 s | 44 s | 43 s | 45 s | 48 s | 43 s | 135 s | 251 s | 241 s | 175 s | 169 s | 248 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1114 ms ✅ | 1115 ms ✅ | 1132 ms ✅ | 1111 ms ✅ | 1118 ms ✅ | 1128 ms ✅ | 1194 ms ✅ | 1242 ms ✅ | 1197 ms ✅ | 1199 ms ✅ | 1184 ms ✅ | 1170 ms ✅ | 1115 ms ✅ | 1124 ms ✅ | 1118 ms ✅ | 1111 ms ✅ | 1140 ms ✅ | 1131 ms ✅ | 1123 ms ✅ | 1118 ms ✅ | 1131 ms ✅ | 1127 ms ✅ | 1118 ms ✅ | 1127 ms ✅ | 2331 ms ✅ | 2756 ms ✅ | 3687 ms ⚠️ | 2310 ms ✅ | 2360 ms ✅ | 2559 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 912 ms ✅ | 1444 ms ✅ | 1437 ms ✅ | 1401 ms ✅ | 926 ms ✅ | 1434 ms ✅ | 1560 ms ✅ | 1579 ms ✅ | 1540 ms ✅ | 1554 ms ✅ | 1520 ms ✅ | 1506 ms ✅ | 942 ms ✅ | 1417 ms ✅ | 1416 ms ✅ | 1396 ms ✅ | 1447 ms ✅ | 1427 ms ✅ | 1464 ms ✅ | 1444 ms ✅ | 1495 ms ✅ | 1466 ms ✅ | 1447 ms ✅ | 1471 ms ✅ | 1664 ms ✅ | 2935 ms ✅ | 2891 ms ✅ | 1657 ms ✅ | 1752 ms ✅ | 2739 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3415 ms ✅ | 3452 ms ✅ | 3469 ms ✅ | 3426 ms ✅ | 3429 ms ✅ | 3457 ms ✅ | 3582 ms ✅ | 4122 ms ✅ | 3522 ms ✅ | 3517 ms ✅ | 3499 ms ✅ | 3499 ms ✅ | 3448 ms ✅ | 3471 ms ✅ | 3447 ms ✅ | 3437 ms ✅ | 3495 ms ✅ | 3471 ms ✅ | 3445 ms ✅ | 3462 ms ✅ | 4054 ms ✅ | 4068 ms ✅ | 3473 ms ✅ | 3511 ms ✅ | 11723 ms ⚠️ | 24331 ms ⚠️ | 25473 ms ⚠️ | 12679 ms ⚠️ | 17049 ms ⚠️ | 20291 ms ⚠️ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 33 s ✅ | 33 s ✅ | 33 s ✅ | 32 s ✅ | 33 s ✅ | 37 s ✅ | 137 s ✅ | 141 s ✅ | 137 s ✅ | 134 s ✅ | 149 s ✅ | 134 s ✅ | 90 s ✅ | 105 s ✅ | 101 s ✅ | 94 s ✅ | 100 s ✅ | 95 s ✅ | 53 s ✅ | 47 s ✅ | 47 s ✅ | 51 s ✅ | 46 s ✅ | 58 s ✅ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 398 MiB ⚠️ | 421 MiB ⚠️ | 383 MiB ⚠️ | 410 MiB ⚠️ | 406 MiB ⚠️ | 407 MiB ⚠️ | 590 MiB ⚠️ | 580 MiB ⚠️ | 641 MiB ❌ | 575 MiB ⚠️ | 543 MiB ⚠️ | 607 MiB ❌ | 397 MiB ⚠️ | 394 MiB ⚠️ | 440 MiB ⚠️ | 434 MiB ⚠️ | 416 MiB ⚠️ | 434 MiB ⚠️ | 415 MiB ⚠️ | 414 MiB ⚠️ | 400 MiB ⚠️ | 463 MiB ⚠️ | 466 MiB ⚠️ | 397 MiB ⚠️ | 340 MiB ⚠️ | 342 MiB ⚠️ | 347 MiB ⚠️ | 346 MiB ⚠️ | 362 MiB ⚠️ | 331 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1073 MiB ✅ | 1114 MiB ✅ | 1059 MiB ✅ | 1076 MiB ✅ | 1077 MiB ✅ | 1086 MiB ✅ | 1465 MiB ⚠️ | 1442 MiB ⚠️ | 1537 MiB ⚠️ | 1397 MiB ⚠️ | 1475 MiB ⚠️ | 1396 MiB ⚠️ | 728 MiB ✅ | 751 MiB ✅ | 708 MiB ✅ | 724 MiB ✅ | 756 MiB ✅ | 728 MiB ✅ | 1062 MiB ✅ | 1042 MiB ✅ | 1101 MiB ✅ | 1117 MiB ✅ | 1070 MiB ✅ | 1094 MiB ✅ | 678 MiB ✅ | 753 MiB ✅ | 708 MiB ✅ | 673 MiB ✅ | 690 MiB ✅ | 755 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 0.7 s | 0.8 s | 0.7 s | 0.7 s | 0.8 s | 1.8 s | 1.9 s | 1.8 s | 1.7 s | 1.8 s | 1.6 s | 0.2 s | 0.5 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.6 s | 0.7 s | 0.8 s | 0.8 s | 0.7 s | 0.8 s | 0.4 s | 1.4 s | 0.7 s | 1.4 s | 0.8 s | 1.1 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.5 s | 0.5 s | 0.6 s | 0.5 s | 0.5 s | 0.6 s | 1.8 s | 2.0 s | 1.8 s | 1.8 s | 2.0 s | 1.7 s | 1.4 s | 1.6 s | 1.5 s | 1.3 s | 1.8 s | 1.5 s | 0.5 s | 0.5 s | 0.7 s | 0.7 s | 0.5 s | 0.6 s | 1.9 s | 3.4 s | 3.8 s | 1.8 s | 2.2 s | 2.8 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 147 MiB | 149 MiB | 150 MiB | 150 MiB | 152 MiB | 150 MiB | 262 MiB | 240 MiB | 271 MiB | 261 MiB | 251 MiB | 250 MiB | 208 MiB | 215 MiB | 195 MiB | 204 MiB | 215 MiB | 213 MiB | 152 MiB | 158 MiB | 165 MiB | 152 MiB | 145 MiB | 167 MiB | 225 MiB | 212 MiB | 265 MiB | 209 MiB | 212 MiB | 220 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 4 ❌ | 1 ⚠️ | 6 ❌ | 1 ⚠️ | 2 ⚠️ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 3 ⚠️ | 6 ❌ | 6 ❌ | 2 ⚠️ | 2 ⚠️ | 4 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 18 MiB | 19 MiB | 18 MiB | 19 MiB | 19 MiB | 62 MiB | 62 MiB | 62 MiB | 61 MiB | 56 MiB | 62 MiB | 38 MiB | 37 MiB | 39 MiB | 37 MiB | 39 MiB | 37 MiB | 18 MiB | 17 MiB | 19 MiB | 19 MiB | 19 MiB | 21 MiB | 52 MiB | 46 MiB | 45 MiB | 49 MiB | 49 MiB | 46 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 11480 | 10017 | 10507 | 11095 | 10332 | 11389 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 1 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms | 0 ms | 22 ms | 32 ms | 37 ms | 32 ms | 29 ms | 30 ms | 2 ms | 0 ms | 0 ms | 2 ms | 2 ms | 1 ms | 64 ms | 66 ms | 97 ms | 59 ms | 86 ms | 136 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.0 s | 1.1 s | 1.1 s | 0.9 s | 1.0 s | 1.2 s | 3.7 s | 4.1 s | 3.6 s | 3.7 s | 4.0 s | 3.6 s | 2.7 s | 3.0 s | 2.6 s | 2.4 s | 2.9 s | 2.7 s | 1.3 s | 1.3 s | 1.4 s | 1.4 s | 1.4 s | 1.4 s | 6.4 s | 10 s | 10 s | 6.6 s | 7.2 s | 8.8 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.5 s | 0.4 s | 0.5 s | 0.5 s | 0.5 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.5 s | 0.5 s | 0.3 s | 0.4 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 99 MiB | 110 MiB | 121 MiB | 116 MiB | 99 MiB | 111 MiB | 201 MiB | 215 MiB | 235 MiB | 233 MiB | 233 MiB | 245 MiB | 142 MiB | 106 MiB | 94 MiB | 117 MiB | 112 MiB | 122 MiB | 113 MiB | 126 MiB | 117 MiB | 114 MiB | 127 MiB | 127 MiB | 117 MiB | 132 MiB | 131 MiB | 119 MiB | 136 MiB | 120 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 1393 ms | 1354 ms | 1331 ms | 1233 ms | 1354 ms | 1305 ms | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 308 ms | 443 ms | 328 ms | 264 ms | 266 ms | 1511 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 2.2 s | 1.4 s | 2.6 s | 1.2 s | 1.6 s | 1.3 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0.9 s | 2.2 s | 1.8 s | 0.5 s | 0.5 s | 2.4 s |
