# Squeal performance scorecard

Squeal 0.1.701 vs 0.1.702 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1986 MiB/s · 2026-12-01T01:54:57.227Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 80 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 68 | 91 | 92 | 77 | 72 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.701-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.701-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.701-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.702-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.702-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.702-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| size-l@0.1.701-r1 | 2000 | 1 | 0% | 0 | ✅ | 67 | 63 | 88 | 100 | 33 | 50 |
| size-l@0.1.701-r2 | 2000 | 1 | 0% | 0 | ✅ | 73 | 63 | 100 | 100 | 50 | 50 |
| size-l@0.1.701-r3 | 2000 | 1 | 0% | 0 | ✅ | 68 | 63 | 88 | 90 | 50 | 50 |
| size-l@0.1.702-r1 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 100 | 90 | 50 | 50 |
| size-l@0.1.702-r2 | 2000 | 1 | 0% | 0 | ✅ | 76 | 63 | 100 | 100 | 67 | 50 |
| size-l@0.1.702-r3 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 100 | 90 | 50 | 50 |
| wt-3@0.1.701-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.701-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.701-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.702-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.702-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.702-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| load-50@0.1.701-r1 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.701-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.701-r3 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.702-r1 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.702-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.702-r3 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| stress@0.1.701-r1 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.701-r2 | 500 | 6 | 100% | 0 | ✅ | 66 | 63 | 75 | 60 | 83 | 50 |
| stress@0.1.701-r3 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.702-r1 | 500 | 6 | 100% | 0 | ✅ | 62 | 50 | 75 | 50 | 83 | 50 |
| stress@0.1.702-r2 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.702-r3 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |

## 0.1.701 compared with 0.1.702 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.701 | 3 | ✅ | 91 (89–92) |  |  |  |  |  |  |
| ref | 0.1.702 | 3 | ✅ | 89 (87–92) | -2 noise | +0 | +0 | +0 | +0 | -8 |
| size-l | 0.1.701 | 3 | ✅ | 69 (67–73) |  |  |  |  |  |  |
| size-l | 0.1.702 | 3 | ✅ | 72 (71–76) | +3 noise | +0 | +8 | -3 | +11 | +0 |
| wt-3 | 0.1.701 | 3 | ✅ | 87 (87–87) |  |  |  |  |  |  |
| wt-3 | 0.1.702 | 3 | ✅ | 83 (82–87) | -3 noise | +0 | +0 | +0 | +0 | -17 |
| load-50 | 0.1.701 | 3 | ✅ | 88 (84–89) |  |  |  |  |  |  |
| load-50 | 0.1.702 | 3 | ✅ | 89 (89–89) | +2 noise | +0 | +0 | +0 | +0 | +8 |
| stress | 0.1.701 | 3 | ✅ | 66 (66–66) |  |  |  |  |  |  |
| stress | 0.1.702 | 3 | ✅ | 64 (62–66) | -2 noise | -4 | +0 | -3 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.701 | 0.1.702 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 58 ms (55–63) | 59 ms (57–63) | +2% noise |
| ref | Hook before each tool call (slowest 5%) | 89 ms (84–98) | 96 ms (87–102) | +9% noise |
| ref | Hook after each batch of tool calls (median) | 75 ms (69–79) | 79 ms (76–81) | +5% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 115 ms (108–121) | 113 ms (105–119) | -1% noise |
| ref | Hook before each tool call (slowest 1%) | 98 ms (85–106) | 102 ms (91–115) | +4% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 123 ms (121–126) | 120 ms (105–129) | -2% noise |
| ref | Hook write wait for the daemon main thread (longest) | 15 ms (5–35) | 15 ms (2–34) | -2% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 112 ms (102–130) | 119 ms (116–122) | +7% noise |
| ref | `squeal status` (slowest 5%) | 155 ms (138–173) | 164 ms (163–166) | +6% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1164 ms (1139–1177) | 1170 ms (1157–1187) | +1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.5) | 0.3 % core (0.2–0.6) | +18% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.1 s (1.1–1.2) | 1.2 s (1.1–1.2) | +8% noise |
| ref | Daemon memory, peak | 396 MiB (363–430) | 388 MiB (363–402) | -2% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1069 MiB (1034–1101) | 1057 MiB (1050–1062) | -1% noise |
| ref | Store process memory, peak | 154 MiB (148–165) | 159 MiB (149–168) | +3% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0.3 (0–1) |  |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | n/a | 258 ms |  |
| ref | Logged lock holds, total | 0 s | 0.1 s (0–0.3) |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.3 s | +15% noise |
| ref | `squeal impact` memory, peak | 139 MiB (126–146) | 126 MiB (121–130) | -9% noise |
| size-l | Hook before each tool call (median) | 61 ms (59–63) | 59 ms (57–62) | -3% noise |
| size-l | Hook before each tool call (slowest 5%) | 92 ms (87–98) | 86 ms (83–89) | -6% noise |
| size-l | Hook after each batch of tool calls (median) | 98 ms (92–109) | 97 ms (95–101) | -1% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 264 ms (254–272) | 256 ms (201–293) | -3% noise |
| size-l | Hook before each tool call (slowest 1%) | 171 ms (160–182) | 188 ms (168–204) | +10% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 275 ms (269–281) | 273 ms (215–309) | -1% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 36 ms (20–50) | 22 ms (10–33) | -39% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 272 ms (219–368) | 211 ms (198–231) | -22% noise |
| size-l | `squeal status` (slowest 5%) | 231 ms (206–258) | 226 ms (217–230) | -2% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1309 ms (1274–1364) | 1300 ms (1283–1326) | -1% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.9 % core (0.6–1.1) | 0.7 % core (0.6–0.9) | -14% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 2.7 s (2.5–2.8) | 2.7 s (2.4–2.8) | -1% noise |
| size-l | Daemon memory, peak | 656 MiB (635–674) | 590 MiB (551–611) | -10% |
| size-l | Daemon with its test runs, memory per worktree, peak | 1463 MiB (1409–1550) | 1393 MiB (1375–1405) | -5% |
| size-l | Store process memory, peak | 255 MiB (239–266) | 250 MiB (218–284) | -2% noise |
| size-l | Store writes that held the lock over 250 ms | 13 (11–15) | 12 (11–14) | -3% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1863 ms (1731–1957) | 1849 ms (1781–1889) | -1% noise |
| size-l | Logged lock holds, total | 5.6 s (5.0–6.1) | 5.4 s (4.9–6.2) | -3% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.6 s (0.6–0.7) | 0.6 s (0.6–0.7) | +1% noise |
| size-l | `squeal impact` memory, peak | 235 MiB (230–240) | 232 MiB (220–246) | -1% noise |
| wt-3 | Hook before each tool call (median) | 53 ms (50–55) | 62 ms (55–73) | +16% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 92 ms (81–98) | 108 ms (98–116) | +17% |
| wt-3 | Hook after each batch of tool calls (median) | 74 ms (69–77) | 86 ms (77–101) | +16% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 123 ms (115–128) | 153 ms (139–173) | +24% |
| wt-3 | Hook before each tool call (slowest 1%) | 112 ms (96–123) | 138 ms (118–174) | +23% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 149 ms (124–162) | 179 ms (166–198) | +21% |
| wt-3 | Hook write wait for the daemon main thread (longest) | 13 ms (5–19) | 13 ms (9–21) | +0% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 101 ms (95–112) | 117 ms (97–131) | +16% noise |
| wt-3 | `squeal status` (slowest 5%) | 173 ms (161–194) | 215 ms (189–231) | +24% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1173 ms (1167–1186) | 1218 ms (1204–1246) | +4% |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.4–0.5) | 0.4 % core (0.4–0.5) | +11% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.3–0.4) | 0.4 s (0.3–0.4) | +8% noise |
| wt-3 | Daemon memory, peak | 457 MiB (425–481) | 436 MiB (417–459) | -5% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 725 MiB (720–733) | 725 MiB (703–749) | -0% noise |
| wt-3 | Store process memory, peak | 207 MiB (198–214) | 199 MiB (189–206) | -4% noise |
| wt-3 | Store writes that held the lock over 250 ms | 2.3 (2–3) | 4.3 (3–6) | +86% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 314 ms (257–356) | 344 ms (330–352) | +10% noise |
| wt-3 | Logged lock holds, total | 0.7 s (0.5–0.9) | 1.3 s (0.9–1.8) | +99% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s (0.2–0.3) | -1% noise |
| wt-3 | `squeal impact` memory, peak | 136 MiB (133–138) | 128 MiB (120–136) | -6% noise |
| load-50 | Hook before each tool call (median) | 62 ms (53–72) | 60 ms (57–64) | -5% noise |
| load-50 | Hook before each tool call (slowest 5%) | 104 ms (87–132) | 99 ms (96–101) | -5% noise |
| load-50 | Hook after each batch of tool calls (median) | 84 ms (72–95) | 87 ms (82–91) | +3% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 142 ms (121–177) | 175 ms (167–184) | +23% noise |
| load-50 | Hook before each tool call (slowest 1%) | 114 ms (89–135) | 115 ms (110–119) | +1% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 159 ms (128–214) | 206 ms (206–207) | +30% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 2.7 ms (1–5) | 6.3 ms (2–12) | +138% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 132 ms (113–160) | 155 ms (143–175) | +18% noise |
| load-50 | `squeal status` (slowest 5%) | 185 ms (152–205) | 186 ms (167–202) | +1% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1200 ms (1174–1242) | 1227 ms (1200–1249) | +2% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.2–0.5) | 0.4 % core (0.3–0.6) | -9% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 1.2 s (1.0–1.4) | 1.2 s (1.1–1.2) | -3% noise |
| load-50 | Daemon memory, peak | 406 MiB (392–419) | 414 MiB (402–425) | +2% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1056 MiB (1038–1079) | 1052 MiB (1048–1054) | -0% noise |
| load-50 | Store process memory, peak | 145 MiB (143–148) | 150 MiB (148–153) | +3% noise |
| load-50 | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0 | -100% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 285 ms | n/a |  |
| load-50 | Logged lock holds, total | 0.1 s (0–0.3) | 0 s | -100% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.3–0.4) | 0.3 s (0.2–0.4) | -11% noise |
| load-50 | `squeal impact` memory, peak | 134 MiB (131–138) | 141 MiB (136–147) | +5% noise |
| stress | Hook before each tool call (median) | 118 ms (116–121) | 128 ms (111–152) | +9% noise |
| stress | Hook before each tool call (slowest 5%) | 218 ms (198–252) | 234 ms (202–277) | +7% noise |
| stress | Hook after each batch of tool calls (median) | 157 ms (154–158) | 167 ms (148–194) | +7% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 285 ms (262–299) | 324 ms (285–398) | +14% noise |
| stress | Hook before each tool call (slowest 1%) | 265 ms (236–299) | 346 ms (279–433) | +31% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 368 ms (336–420) | 448 ms (361–567) | +22% noise |
| stress | Hook write wait for the daemon main thread (longest) | 286 ms (81–403) | 195 ms (22–500) | -32% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 1 (0–2) | 1.3 (0–4) | +33% noise |
| stress | Hook at session start (slowest) | 267 ms (230–315) | 285 ms (209–326) | +6% noise |
| stress | `squeal status` (slowest 5%) | 388 ms (371–417) | 415 ms (360–507) | +7% noise |
| stress | Edit that breaks a test until the agent is told (median) | 2754 ms (2554–3151) | 3037 ms (2520–3910) | +10% noise |
| stress | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.4–0.5) | 0.5 % core (0.4–0.5) | +9% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.7–1.1) | 1.0 s (0.8–1.1) | +4% noise |
| stress | Daemon memory, peak | 335 MiB (331–338) | 345 MiB (333–355) | +3% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 739 MiB (728–747) | 725 MiB (707–760) | -2% noise |
| stress | Store process memory, peak | 230 MiB (213–244) | 226 MiB (216–244) | -2% noise |
| stress | Store writes that held the lock over 250 ms | 6 | 6 | +0% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 412 ms (386–449) | 571 ms (511–621) | +39% |
| stress | Logged lock holds, total | 2.2 s (2.1–2.3) | 2.5 s (2.3–2.6) | +12% |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.4–0.5) | 0.4 s (0.3–0.5) | -0% noise |
| stress | `squeal impact` memory, peak | 133 MiB (131–136) | 130 MiB (128–131) | -2% |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 30 of 30 cells: ref@0.1.701-r1 98 ms ⚠️, ref@0.1.701-r2 84 ms ⚠️, ref@0.1.701-r3 84 ms ⚠️, ref@0.1.702-r1 100 ms ⚠️, ref@0.1.702-r2 102 ms ⚠️, ref@0.1.702-r3 87 ms ⚠️, size-l@0.1.701-r1 98 ms ⚠️, size-l@0.1.701-r2 87 ms ⚠️, size-l@0.1.701-r3 89 ms ⚠️, size-l@0.1.702-r1 89 ms ⚠️, size-l@0.1.702-r2 83 ms ⚠️, size-l@0.1.702-r3 85 ms ⚠️, wt-3@0.1.701-r1 98 ms ⚠️, wt-3@0.1.701-r2 81 ms ⚠️, wt-3@0.1.701-r3 98 ms ⚠️, wt-3@0.1.702-r1 111 ms ⚠️, wt-3@0.1.702-r2 98 ms ⚠️, wt-3@0.1.702-r3 116 ms ⚠️, load-50@0.1.701-r1 94 ms ⚠️, load-50@0.1.701-r2 132 ms ⚠️, load-50@0.1.701-r3 87 ms ⚠️, load-50@0.1.702-r1 101 ms ⚠️, load-50@0.1.702-r2 96 ms ⚠️, load-50@0.1.702-r3 101 ms ⚠️, stress@0.1.701-r1 252 ms ❌, stress@0.1.701-r2 198 ms ⚠️, stress@0.1.701-r3 205 ms ❌, stress@0.1.702-r1 277 ms ❌, stress@0.1.702-r2 222 ms ❌, stress@0.1.702-r3 202 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 30 of 30 cells: ref@0.1.701-r1 121 ms ⚠️, ref@0.1.701-r2 114 ms ⚠️, ref@0.1.701-r3 108 ms ⚠️, ref@0.1.702-r1 105 ms ⚠️, ref@0.1.702-r2 119 ms ⚠️, ref@0.1.702-r3 116 ms ⚠️, size-l@0.1.701-r1 254 ms ❌, size-l@0.1.701-r2 272 ms ❌, size-l@0.1.701-r3 267 ms ❌, size-l@0.1.702-r1 293 ms ❌, size-l@0.1.702-r2 201 ms ❌, size-l@0.1.702-r3 274 ms ❌, wt-3@0.1.701-r1 128 ms ⚠️, wt-3@0.1.701-r2 115 ms ⚠️, wt-3@0.1.701-r3 127 ms ⚠️, wt-3@0.1.702-r1 147 ms ⚠️, wt-3@0.1.702-r2 139 ms ⚠️, wt-3@0.1.702-r3 173 ms ⚠️, load-50@0.1.701-r1 128 ms ⚠️, load-50@0.1.701-r2 177 ms ⚠️, load-50@0.1.701-r3 121 ms ⚠️, load-50@0.1.702-r1 184 ms ⚠️, load-50@0.1.702-r2 167 ms ⚠️, load-50@0.1.702-r3 176 ms ⚠️, stress@0.1.701-r1 294 ms ❌, stress@0.1.701-r2 299 ms ❌, stress@0.1.701-r3 262 ms ❌, stress@0.1.702-r1 398 ms ❌, stress@0.1.702-r2 285 ms ❌, stress@0.1.702-r3 289 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 6 of 30 cells: stress@0.1.701-r1 371 ms ⚠️, stress@0.1.701-r2 417 ms ⚠️, stress@0.1.701-r3 375 ms ⚠️, stress@0.1.702-r1 507 ms ⚠️, stress@0.1.702-r2 378 ms ⚠️, stress@0.1.702-r3 360 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 6 of 30 cells: stress@0.1.701-r1 355 ms ⚠️, stress@0.1.701-r2 400 ms ⚠️, stress@0.1.701-r3 378 ms ⚠️, stress@0.1.702-r1 483 ms ⚠️, stress@0.1.702-r2 354 ms ⚠️, stress@0.1.702-r3 327 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 10 of 30 cells: ref@0.1.701-r1 1.35 x ⚠️, ref@0.1.702-r2 1.32 x ⚠️, size-l@0.1.701-r1 1.48 x ⚠️, size-l@0.1.701-r3 1.30 x ⚠️, load-50@0.1.701-r1 1.54 x ⚠️, load-50@0.1.701-r2 1.42 x ⚠️, load-50@0.1.701-r3 1.46 x ⚠️, load-50@0.1.702-r1 1.31 x ⚠️, load-50@0.1.702-r2 1.41 x ⚠️, load-50@0.1.702-r3 1.39 x ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 2 of 30 cells: stress@0.1.701-r2 3151 ms ⚠️, stress@0.1.702-r1 3910 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 1 of 30 cells: stress@0.1.702-r1 3205 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 6 of 30 cells: stress@0.1.701-r1 20245 ms ⚠️, stress@0.1.701-r2 21475 ms ⚠️, stress@0.1.701-r3 17982 ms ⚠️, stress@0.1.702-r1 27624 ms ⚠️, stress@0.1.702-r2 22216 ms ⚠️, stress@0.1.702-r3 18026 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 9 of 30 cells: size-l@0.1.701-r3 181 s ⚠️, size-l@0.1.702-r1 187 s ⚠️, size-l@0.1.702-r3 180 s ⚠️, stress@0.1.701-r1 late ❌, stress@0.1.701-r2 late ❌, stress@0.1.701-r3 late ❌, stress@0.1.702-r1 late ❌, stress@0.1.702-r2 late ❌, stress@0.1.702-r3 late ❌
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 30 cells: size-l@0.1.701-r1 1.1 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 30 of 30 cells: ref@0.1.701-r1 363 MiB ⚠️, ref@0.1.701-r2 395 MiB ⚠️, ref@0.1.701-r3 430 MiB ⚠️, ref@0.1.702-r1 363 MiB ⚠️, ref@0.1.702-r2 402 MiB ⚠️, ref@0.1.702-r3 398 MiB ⚠️, size-l@0.1.701-r1 635 MiB ❌, size-l@0.1.701-r2 660 MiB ❌, size-l@0.1.701-r3 674 MiB ❌, size-l@0.1.702-r1 609 MiB ❌, size-l@0.1.702-r2 551 MiB ⚠️, size-l@0.1.702-r3 611 MiB ❌, wt-3@0.1.701-r1 466 MiB ⚠️, wt-3@0.1.701-r2 481 MiB ⚠️, wt-3@0.1.701-r3 425 MiB ⚠️, wt-3@0.1.702-r1 417 MiB ⚠️, wt-3@0.1.702-r2 430 MiB ⚠️, wt-3@0.1.702-r3 459 MiB ⚠️, load-50@0.1.701-r1 392 MiB ⚠️, load-50@0.1.701-r2 407 MiB ⚠️, load-50@0.1.701-r3 419 MiB ⚠️, load-50@0.1.702-r1 414 MiB ⚠️, load-50@0.1.702-r2 402 MiB ⚠️, load-50@0.1.702-r3 425 MiB ⚠️, stress@0.1.701-r1 338 MiB ⚠️, stress@0.1.701-r2 331 MiB ⚠️, stress@0.1.701-r3 334 MiB ⚠️, stress@0.1.702-r1 347 MiB ⚠️, stress@0.1.702-r2 333 MiB ⚠️, stress@0.1.702-r3 355 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 30 cells: size-l@0.1.701-r1 1409 MiB ⚠️, size-l@0.1.701-r2 1430 MiB ⚠️, size-l@0.1.701-r3 1550 MiB ⚠️, size-l@0.1.702-r1 1375 MiB ⚠️, size-l@0.1.702-r2 1399 MiB ⚠️, size-l@0.1.702-r3 1405 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 20 of 30 cells: ref@0.1.702-r1 1 ⚠️, size-l@0.1.701-r1 15 ❌, size-l@0.1.701-r2 11 ❌, size-l@0.1.701-r3 12 ❌, size-l@0.1.702-r1 14 ❌, size-l@0.1.702-r2 12 ❌, size-l@0.1.702-r3 11 ❌, wt-3@0.1.701-r1 2 ⚠️, wt-3@0.1.701-r2 2 ⚠️, wt-3@0.1.701-r3 3 ⚠️, wt-3@0.1.702-r1 3 ⚠️, wt-3@0.1.702-r2 4 ❌, wt-3@0.1.702-r3 6 ❌, load-50@0.1.701-r1 1 ⚠️, stress@0.1.701-r1 6 ❌, stress@0.1.701-r2 6 ❌, stress@0.1.701-r3 6 ❌, stress@0.1.702-r1 6 ❌, stress@0.1.702-r2 6 ❌, stress@0.1.702-r3 6 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.701-r1: SHA-256 2042→1869 MiB/s, steal 0.3%
- ref@0.1.701-r2: SHA-256 1992→1964 MiB/s, steal 0.1%
- ref@0.1.701-r3: SHA-256 2021→2003 MiB/s, steal 0.1%
- ref@0.1.702-r1: SHA-256 1860→2013 MiB/s, steal 0.3%
- ref@0.1.702-r2: SHA-256 2043→2018 MiB/s, steal 0.2%
- ref@0.1.702-r3: SHA-256 1984→1903 MiB/s, steal 0.2%
- size-l@0.1.701-r1: SHA-256 1932→1959 MiB/s, steal 1.2%
- size-l@0.1.701-r2: SHA-256 1925→1925 MiB/s, steal 0.3%
- size-l@0.1.701-r3: SHA-256 2006→1952 MiB/s, steal 0.3%
- size-l@0.1.702-r1: SHA-256 1847→1935 MiB/s, steal 0.4%
- size-l@0.1.702-r2: SHA-256 1904→1972 MiB/s, steal 0.1%
- size-l@0.1.702-r3: SHA-256 1922→1988 MiB/s, steal 0.3%
- wt-3@0.1.701-r1: SHA-256 1940→1937 MiB/s, steal 0.1%
- wt-3@0.1.701-r2: SHA-256 1949→2061 MiB/s, steal 0.0%
- wt-3@0.1.701-r3: SHA-256 2058→2026 MiB/s, steal 0.1%
- wt-3@0.1.702-r1: SHA-256 1918→2007 MiB/s, steal 0.1%
- wt-3@0.1.702-r2: SHA-256 2009→1947 MiB/s, steal 0.2%
- wt-3@0.1.702-r3: SHA-256 2035→2020 MiB/s, steal 2.0%
- load-50@0.1.701-r1: SHA-256 2012→1902 MiB/s, steal 0.2%
- load-50@0.1.701-r2: SHA-256 1909→1905 MiB/s, steal 0.3%
- load-50@0.1.701-r3: SHA-256 1996→2018 MiB/s, steal 0.1%
- load-50@0.1.702-r1: SHA-256 2008→1987 MiB/s, steal 0.1%
- load-50@0.1.702-r2: SHA-256 1891→1935 MiB/s, steal 0.1%
- load-50@0.1.702-r3: SHA-256 1987→1987 MiB/s, steal 0.3%
- stress@0.1.701-r1: SHA-256 2020→2028 MiB/s, steal 0.1%
- stress@0.1.701-r2: SHA-256 1981→1978 MiB/s, steal 0.1%
- stress@0.1.701-r3: SHA-256 2009→1995 MiB/s, steal 0.0%
- stress@0.1.702-r1: SHA-256 2029→1814 MiB/s, steal 0.4%
- stress@0.1.702-r2: SHA-256 1893→1947 MiB/s, steal 0.0%
- stress@0.1.702-r3: SHA-256 2022→2035 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.701-r1 | ref@0.1.701-r2 | ref@0.1.701-r3 | ref@0.1.702-r1 | ref@0.1.702-r2 | ref@0.1.702-r3 | size-l@0.1.701-r1 | size-l@0.1.701-r2 | size-l@0.1.701-r3 | size-l@0.1.702-r1 | size-l@0.1.702-r2 | size-l@0.1.702-r3 | wt-3@0.1.701-r1 | wt-3@0.1.701-r2 | wt-3@0.1.701-r3 | wt-3@0.1.702-r1 | wt-3@0.1.702-r2 | wt-3@0.1.702-r3 | load-50@0.1.701-r1 | load-50@0.1.701-r2 | load-50@0.1.701-r3 | load-50@0.1.702-r1 | load-50@0.1.702-r2 | load-50@0.1.702-r3 | stress@0.1.701-r1 | stress@0.1.701-r2 | stress@0.1.701-r3 | stress@0.1.702-r1 | stress@0.1.702-r2 | stress@0.1.702-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 63 ms | 56 ms | 55 ms | 57 ms | 58 ms | 63 ms | 63 ms | 59 ms | 61 ms | 60 ms | 57 ms | 62 ms | 54 ms | 50 ms | 55 ms | 57 ms | 55 ms | 73 ms | 62 ms | 72 ms | 53 ms | 57 ms | 64 ms | 58 ms | 121 ms | 118 ms | 116 ms | 152 ms | 122 ms | 111 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 98 ms ⚠️ | 84 ms ⚠️ | 84 ms ⚠️ | 100 ms ⚠️ | 102 ms ⚠️ | 87 ms ⚠️ | 98 ms ⚠️ | 87 ms ⚠️ | 89 ms ⚠️ | 89 ms ⚠️ | 83 ms ⚠️ | 85 ms ⚠️ | 98 ms ⚠️ | 81 ms ⚠️ | 98 ms ⚠️ | 111 ms ⚠️ | 98 ms ⚠️ | 116 ms ⚠️ | 94 ms ⚠️ | 132 ms ⚠️ | 87 ms ⚠️ | 101 ms ⚠️ | 96 ms ⚠️ | 101 ms ⚠️ | 252 ms ❌ | 198 ms ⚠️ | 205 ms ❌ | 277 ms ❌ | 222 ms ❌ | 202 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 79 ms | 76 ms | 69 ms | 76 ms | 79 ms | 81 ms | 93 ms | 92 ms | 109 ms | 101 ms | 96 ms | 95 ms | 77 ms | 69 ms | 77 ms | 77 ms | 79 ms | 101 ms | 86 ms | 95 ms | 72 ms | 88 ms | 91 ms | 82 ms | 157 ms | 158 ms | 154 ms | 194 ms | 160 ms | 148 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 121 ms ⚠️ | 114 ms ⚠️ | 108 ms ⚠️ | 105 ms ⚠️ | 119 ms ⚠️ | 116 ms ⚠️ | 254 ms ❌ | 272 ms ❌ | 267 ms ❌ | 293 ms ❌ | 201 ms ❌ | 274 ms ❌ | 128 ms ⚠️ | 115 ms ⚠️ | 127 ms ⚠️ | 147 ms ⚠️ | 139 ms ⚠️ | 173 ms ⚠️ | 128 ms ⚠️ | 177 ms ⚠️ | 121 ms ⚠️ | 184 ms ⚠️ | 167 ms ⚠️ | 176 ms ⚠️ | 294 ms ❌ | 299 ms ❌ | 262 ms ❌ | 398 ms ❌ | 285 ms ❌ | 289 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 104 ms | 106 ms | 85 ms | 101 ms | 115 ms | 91 ms | 172 ms | 182 ms | 160 ms | 192 ms | 168 ms | 204 ms | 118 ms | 96 ms | 123 ms | 123 ms | 118 ms | 174 ms | 119 ms | 135 ms | 89 ms | 117 ms | 110 ms | 119 ms | 299 ms | 236 ms | 259 ms | 325 ms | 279 ms | 433 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 106 ms | 111 ms | 85 ms | 101 ms | 118 ms | 91 ms | 191 ms | 206 ms | 178 ms | 217 ms | 189 ms | 234 ms | 126 ms | 102 ms | 142 ms | 124 ms | 122 ms | 175 ms | 125 ms | 136 ms | 89 ms | 121 ms | 113 ms | 123 ms | 338 ms | 490 ms | 267 ms | 347 ms | 298 ms | 853 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 126 ms | 122 ms | 121 ms | 105 ms | 125 ms | 129 ms | 269 ms | 281 ms | 275 ms | 309 ms | 215 ms | 295 ms | 160 ms | 124 ms | 162 ms | 166 ms | 174 ms | 198 ms | 134 ms | 214 ms | 128 ms | 206 ms | 206 ms | 207 ms | 336 ms | 420 ms | 347 ms | 567 ms | 415 ms | 361 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 127 ms | 125 ms | 125 ms | 105 ms | 126 ms | 133 ms | 274 ms | 283 ms | 276 ms | 309 ms | 219 ms | 295 ms | 163 ms | 139 ms | 168 ms | 183 ms | 187 ms | 204 ms | 135 ms | 227 ms | 129 ms | 213 ms | 218 ms | 218 ms | 352 ms | 616 ms | 616 ms | 738 ms | 508 ms | 456 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 35 ms | 5 ms | 6 ms | 9 ms | 2 ms | 34 ms | 20 ms | 50 ms | 37 ms | 22 ms | 10 ms | 33 ms | 16 ms | 19 ms | 5 ms | 21 ms | 9 ms | 10 ms | 2 ms | 5 ms | 1 ms | 2 ms | 12 ms | 5 ms | 81 ms | 403 ms | 373 ms | 500 ms | 22 ms | 63 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 35 ms | 5 ms | 6 ms | 9 ms | 2 ms | 34 ms | 20 ms | 50 ms | 37 ms | 22 ms | 10 ms | 33 ms | 16 ms | 19 ms | 5 ms | 21 ms | 9 ms | 10 ms | 2 ms | 5 ms | 1 ms | 2 ms | 12 ms | 5 ms | 81 ms | 403 ms | 373 ms | 500 ms | 22 ms | 63 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 1 | 4 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 130 ms ✅ | 102 ms ✅ | 102 ms ✅ | 122 ms ✅ | 116 ms ✅ | 120 ms ✅ | 368 ms ✅ | 219 ms ✅ | 230 ms ✅ | 206 ms ✅ | 231 ms ✅ | 198 ms ✅ | 112 ms ✅ | 95 ms ✅ | 96 ms ✅ | 123 ms ✅ | 97 ms ✅ | 131 ms ✅ | 122 ms ✅ | 160 ms ✅ | 113 ms ✅ | 147 ms ✅ | 143 ms ✅ | 175 ms ✅ | 257 ms ✅ | 315 ms ✅ | 230 ms ✅ | 326 ms ✅ | 319 ms ✅ | 209 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 160 ms ✅ | 92 ms ✅ | 94 ms ✅ | 117 ms ✅ | 97 ms ✅ | 165 ms ✅ | 211 ms ✅ | 333 ms ✅ | 215 ms ✅ | 220 ms ✅ | 282 ms ✅ | 221 ms ✅ | 170 ms ✅ | 144 ms ✅ | 189 ms ✅ | 139 ms ✅ | 128 ms ✅ | 189 ms ✅ | 188 ms ✅ | 139 ms ✅ | 109 ms ✅ | 124 ms ✅ | 172 ms ✅ | 103 ms ✅ | 299 ms ✅ | 297 ms ✅ | 245 ms ✅ | 283 ms ✅ | 271 ms ✅ | 251 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 173 ms ✅ | 154 ms ✅ | 138 ms ✅ | 164 ms ✅ | 163 ms ✅ | 166 ms ✅ | 206 ms ✅ | 228 ms ✅ | 258 ms ✅ | 230 ms ✅ | 230 ms ✅ | 217 ms ✅ | 161 ms ✅ | 164 ms ✅ | 194 ms ✅ | 226 ms ✅ | 189 ms ✅ | 231 ms ✅ | 198 ms ✅ | 205 ms ✅ | 152 ms ✅ | 167 ms ✅ | 189 ms ✅ | 202 ms ✅ | 371 ms ⚠️ | 417 ms ⚠️ | 375 ms ⚠️ | 507 ms ⚠️ | 378 ms ⚠️ | 360 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 185 ms ✅ | 174 ms ✅ | 138 ms ✅ | 175 ms ✅ | 142 ms ✅ | 172 ms ✅ | 175 ms ✅ | 207 ms ✅ | 268 ms ✅ | 225 ms ✅ | 219 ms ✅ | 237 ms ✅ | 183 ms ✅ | 155 ms ✅ | 177 ms ✅ | 198 ms ✅ | 180 ms ✅ | 197 ms ✅ | 199 ms ✅ | 184 ms ✅ | 148 ms ✅ | 159 ms ✅ | 189 ms ✅ | 185 ms ✅ | 355 ms ⚠️ | 400 ms ⚠️ | 378 ms ⚠️ | 483 ms ⚠️ | 354 ms ⚠️ | 327 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 405 ms ✅ | 378 ms ✅ | 390 ms ✅ | 475 ms ✅ | 379 ms ✅ | 400 ms ✅ | 414 ms ✅ | 438 ms ✅ | 372 ms ✅ | 439 ms ✅ | 495 ms ✅ | 369 ms ✅ | 425 ms ✅ | 453 ms ✅ | 359 ms ✅ | 415 ms ✅ | 442 ms ✅ | 409 ms ✅ | 376 ms ✅ | 410 ms ✅ | 413 ms ✅ | 444 ms ✅ | 534 ms ✅ | 442 ms ✅ | 547 ms ✅ | 829 ms ✅ | 666 ms ✅ | 565 ms ✅ | 532 ms ✅ | 702 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 305 ms ✅ | 276 ms ✅ | 274 ms ✅ | 288 ms ✅ | 308 ms ✅ | 309 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 795 ms ✅ | 646 ms ✅ | 673 ms ✅ | 748 ms ✅ | 647 ms ✅ | 756 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.35 x ⚠️ | 1.25 x ✅ | 1.24 x ✅ | 1.30 x ✅ | 1.32 x ⚠️ | 1.28 x ✅ | 1.48 x ⚠️ | 1.27 x ✅ | 1.30 x ⚠️ | 1.28 x ✅ | 1.20 x ✅ | 1.28 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | 1.54 x ⚠️ | 1.42 x ⚠️ | 1.46 x ⚠️ | 1.31 x ⚠️ | 1.41 x ⚠️ | 1.39 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 43 s | 41 s | 40 s | 47 s | 41 s | 43 s | 207 s | 178 s | 173 s | 183 s | 165 s | 175 s | 48 s | 42 s | 39 s | 43 s | 46 s | 42 s | 62 s | 69 s | 60 s | 58 s | 69 s | 64 s | 235 s | 248 s | 250 s | 281 s | 231 s | 218 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1177 ms ✅ | 1176 ms ✅ | 1139 ms ✅ | 1157 ms ✅ | 1187 ms ✅ | 1166 ms ✅ | 1274 ms ✅ | 1288 ms ✅ | 1364 ms ✅ | 1326 ms ✅ | 1283 ms ✅ | 1292 ms ✅ | 1186 ms ✅ | 1167 ms ✅ | 1168 ms ✅ | 1205 ms ✅ | 1204 ms ✅ | 1246 ms ✅ | 1184 ms ✅ | 1242 ms ✅ | 1174 ms ✅ | 1232 ms ✅ | 1249 ms ✅ | 1200 ms ✅ | 2554 ms ✅ | 3151 ms ⚠️ | 2558 ms ✅ | 3910 ms ⚠️ | 2682 ms ✅ | 2520 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1515 ms ✅ | 1523 ms ✅ | 1486 ms ✅ | 1528 ms ✅ | 1472 ms ✅ | 1553 ms ✅ | 1803 ms ✅ | 2259 ms ✅ | 1780 ms ✅ | 2298 ms ✅ | 1746 ms ✅ | 1760 ms ✅ | 1482 ms ✅ | 1487 ms ✅ | 1502 ms ✅ | 1491 ms ✅ | 1481 ms ✅ | 1590 ms ✅ | 1564 ms ✅ | 1633 ms ✅ | 1585 ms ✅ | 1602 ms ✅ | 1621 ms ✅ | 1633 ms ✅ | 2879 ms ✅ | 2872 ms ✅ | 2825 ms ✅ | 3205 ms ⚠️ | 2889 ms ✅ | 2841 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4555 ms ✅ | 4071 ms ✅ | 3532 ms ✅ | 4081 ms ✅ | 4583 ms ✅ | 4590 ms ✅ | 4791 ms ✅ | 4782 ms ✅ | 4813 ms ✅ | 4711 ms ✅ | 4636 ms ✅ | 4784 ms ✅ | 4504 ms ✅ | 4490 ms ✅ | 4525 ms ✅ | 4585 ms ✅ | 4584 ms ✅ | 5646 ms ✅ | 4640 ms ✅ | 5729 ms ✅ | 4598 ms ✅ | 5202 ms ✅ | 4690 ms ✅ | 4713 ms ✅ | 20245 ms ⚠️ | 21475 ms ⚠️ | 17982 ms ⚠️ | 27624 ms ⚠️ | 22216 ms ⚠️ | 18026 ms ⚠️ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 46 s ✅ | 41 s ✅ | 43 s ✅ | 45 s ✅ | 44 s ✅ | 45 s ✅ | 170 s ✅ | 177 s ✅ | 181 s ⚠️ | 187 s ⚠️ | 171 s ✅ | 180 s ⚠️ | 129 s ✅ | 115 s ✅ | 125 s ✅ | 123 s ✅ | 127 s ✅ | 146 s ✅ | 71 s ✅ | 126 s ✅ | 59 s ✅ | 66 s ✅ | 64 s ✅ | 60 s ✅ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.5 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.6 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 1.1 % core ⚠️ | 0.6 % core ✅ | 0.8 % core ✅ | 0.9 % core ✅ | 0.7 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 363 MiB ⚠️ | 395 MiB ⚠️ | 430 MiB ⚠️ | 363 MiB ⚠️ | 402 MiB ⚠️ | 398 MiB ⚠️ | 635 MiB ❌ | 660 MiB ❌ | 674 MiB ❌ | 609 MiB ❌ | 551 MiB ⚠️ | 611 MiB ❌ | 466 MiB ⚠️ | 481 MiB ⚠️ | 425 MiB ⚠️ | 417 MiB ⚠️ | 430 MiB ⚠️ | 459 MiB ⚠️ | 392 MiB ⚠️ | 407 MiB ⚠️ | 419 MiB ⚠️ | 414 MiB ⚠️ | 402 MiB ⚠️ | 425 MiB ⚠️ | 338 MiB ⚠️ | 331 MiB ⚠️ | 334 MiB ⚠️ | 347 MiB ⚠️ | 333 MiB ⚠️ | 355 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1034 MiB ✅ | 1072 MiB ✅ | 1101 MiB ✅ | 1050 MiB ✅ | 1062 MiB ✅ | 1059 MiB ✅ | 1409 MiB ⚠️ | 1430 MiB ⚠️ | 1550 MiB ⚠️ | 1375 MiB ⚠️ | 1399 MiB ⚠️ | 1405 MiB ⚠️ | 720 MiB ✅ | 733 MiB ✅ | 722 MiB ✅ | 703 MiB ✅ | 749 MiB ✅ | 722 MiB ✅ | 1038 MiB ✅ | 1051 MiB ✅ | 1079 MiB ✅ | 1048 MiB ✅ | 1054 MiB ✅ | 1054 MiB ✅ | 747 MiB ✅ | 741 MiB ✅ | 728 MiB ✅ | 707 MiB ✅ | 760 MiB ✅ | 708 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.2 s | 1.1 s | 1.1 s | 1.1 s | 1.2 s | 1.2 s | 2.5 s | 2.8 s | 2.8 s | 2.8 s | 2.4 s | 2.8 s | 0.4 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.4 s | 1.2 s | 1.4 s | 1.0 s | 1.2 s | 1.2 s | 1.1 s | 1.1 s | 1.1 s | 0.7 s | 0.8 s | 1.1 s | 1.0 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.9 s | 0.8 s | 0.8 s | 0.8 s | 0.9 s | 0.9 s | 2.9 s | 3.0 s | 3.3 s | 3.4 s | 2.8 s | 3.0 s | 2.1 s | 1.9 s | 2.0 s | 2.1 s | 2.1 s | 2.8 s | 0.9 s | 1.0 s | 0.7 s | 1.0 s | 0.9 s | 0.9 s | 2.9 s | 2.9 s | 2.8 s | 3.7 s | 3.0 s | 2.8 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 165 MiB | 150 MiB | 148 MiB | 161 MiB | 149 MiB | 168 MiB | 266 MiB | 239 MiB | 260 MiB | 248 MiB | 218 MiB | 284 MiB | 214 MiB | 198 MiB | 209 MiB | 206 MiB | 189 MiB | 203 MiB | 146 MiB | 143 MiB | 148 MiB | 148 MiB | 149 MiB | 153 MiB | 234 MiB | 244 MiB | 213 MiB | 216 MiB | 219 MiB | 244 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 15 ❌ | 11 ❌ | 12 ❌ | 14 ❌ | 12 ❌ | 11 ❌ | 2 ⚠️ | 2 ⚠️ | 3 ⚠️ | 3 ⚠️ | 4 ❌ | 6 ❌ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 6 ❌ | 6 ❌ | 6 ❌ | 6 ❌ | 6 ❌ | 6 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 22 MiB | 21 MiB | 19 MiB | 22 MiB | 19 MiB | 56 MiB | 56 MiB | 56 MiB | 56 MiB | 63 MiB | 56 MiB | 36 MiB | 38 MiB | 36 MiB | 39 MiB | 39 MiB | 37 MiB | 19 MiB | 18 MiB | 20 MiB | 20 MiB | 18 MiB | 18 MiB | 45 MiB | 45 MiB | 44 MiB | 44 MiB | 46 MiB | 44 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 10024 | 10066 | 10640 | 10003 | 9982 | 10164 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 1 ms | 3 ms | 2 ms | 0 ms | 0 ms | 83 ms | 50 ms | 37 ms | 62 ms | 58 ms | 30 ms | 1 ms | 0 ms | 0 ms | 0 ms | 1 ms | 3 ms | 89 ms | 148 ms | 99 ms | 111 ms | 90 ms | 155 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.4 s | 1.3 s | 1.3 s | 1.4 s | 1.4 s | 1.5 s | 6.2 s | 5.5 s | 5.8 s | 6.1 s | 5.2 s | 6.2 s | 4.1 s | 3.3 s | 4.4 s | 4.0 s | 4.1 s | 4.6 s | 2.3 s | 2.4 s | 1.7 s | 2.4 s | 2.1 s | 1.9 s | 10 s | 11 s | 9.4 s | 12 s | 11 s | 10 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 0 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.3 s | 0.6 s | 0.7 s | 0.6 s | 0.6 s | 0.7 s | 0.6 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.4 s | 0.3 s | 0.3 s | 0.2 s | 0.4 s | 0.3 s | 0.4 s | 0.5 s | 0.4 s | 0.5 s | 0.5 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 126 MiB | 145 MiB | 146 MiB | 128 MiB | 130 MiB | 121 MiB | 236 MiB | 230 MiB | 240 MiB | 231 MiB | 220 MiB | 246 MiB | 133 MiB | 138 MiB | 135 MiB | 120 MiB | 128 MiB | 136 MiB | 138 MiB | 131 MiB | 134 MiB | 147 MiB | 136 MiB | 140 MiB | 136 MiB | 132 MiB | 131 MiB | 131 MiB | 131 MiB | 128 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | 258 ms | n/a | n/a | 1902 ms | 1731 ms | 1957 ms | 1889 ms | 1876 ms | 1781 ms | 328 ms | 257 ms | 356 ms | 330 ms | 351 ms | 352 ms | 285 ms | n/a | n/a | n/a | n/a | n/a | 449 ms | 400 ms | 386 ms | 511 ms | 581 ms | 621 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0.3 s | 0 s | 0 s | 6.1 s | 5.0 s | 5.6 s | 6.2 s | 5.2 s | 4.9 s | 0.6 s | 0.5 s | 0.9 s | 0.9 s | 1.2 s | 1.8 s | 0.3 s | 0 s | 0 s | 0 s | 0 s | 0 s | 2.3 s | 2.1 s | 2.2 s | 2.6 s | 2.4 s | 2.3 s |
