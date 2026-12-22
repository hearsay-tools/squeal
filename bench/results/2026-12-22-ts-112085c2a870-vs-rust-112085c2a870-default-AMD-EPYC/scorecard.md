# Squeal paired benchmark (squeal-pair/1)

ts-112085c2a870 vs rust-112085c2a870 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2327/2332/2346. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@ts-112085c2a870-r1 exit 1
- ref@ts-112085c2a870-r1 outside healthy limits: hook.preToolUse.p95 90 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 119 ms (healthy ≤ 80 ms); store.longWrites 1 (healthy ≤ 0)
- ref@rust-112085c2a870-r1 outside healthy limits: hook.preToolUse.p95 116 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 304 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.41 x (healthy ≤ 1.30 x)
- ref@rust-112085c2a870-r2 outside healthy limits: hook.preToolUse.p95 119 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 325 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.39 x (healthy ≤ 1.30 x)
- ref@ts-112085c2a870-r2 outside healthy limits: hook.postToolBatch.p95 96 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.40 x (healthy ≤ 1.30 x)
- ref@ts-112085c2a870-r3 outside healthy limits: hook.postToolBatch.p95 86 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x)
- ref@rust-112085c2a870-r3 outside healthy limits: hook.preToolUse.p95 94 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 254 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.30 x (healthy ≤ 1.30 x)
- size-l@rust-112085c2a870-r1 outside healthy limits: hook.preToolUse.p95 230 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 819 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x); session.verdict.p50 3284 ms (healthy ≤ 3000 ms)
- size-l@ts-112085c2a870-r1 outside healthy limits: hook.postToolBatch.p95 280 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.30 x (healthy ≤ 1.30 x); res.treeRss.max 1206 MiB (healthy ≤ 1200 MiB); store.longWrites 11 (healthy ≤ 0)
- size-l@ts-112085c2a870-r2 outside healthy limits: hook.postToolBatch.p95 179 ms (healthy ≤ 80 ms); res.treeRss.max 1207 MiB (healthy ≤ 1200 MiB); store.longWrites 14 (healthy ≤ 0)
- size-l@rust-112085c2a870-r2 outside healthy limits: hook.preToolUse.p95 246 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 889 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x); session.verdict.p50 3475 ms (healthy ≤ 3000 ms)
- size-l@rust-112085c2a870-r3 outside healthy limits: hook.preToolUse.p95 229 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 907 ms (healthy ≤ 80 ms); session.verdict.p50 3286 ms (healthy ≤ 3000 ms)
- size-l@ts-112085c2a870-r3 outside healthy limits: hook.preToolUse.p95 90 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 260 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.41 x (healthy ≤ 1.30 x); res.treeRss.max 1238 MiB (healthy ≤ 1200 MiB); store.longWrites 15 (healthy ≤ 0)
- wt-3@ts-112085c2a870-r1 outside healthy limits: hook.postToolBatch.p95 113 ms (healthy ≤ 80 ms); store.longWrites 3 (healthy ≤ 0)
- wt-3@rust-112085c2a870-r1 outside healthy limits: hook.preToolUse.p95 194 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 430 ms (healthy ≤ 80 ms)
- wt-3@rust-112085c2a870-r2 outside healthy limits: hook.preToolUse.p95 298 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 658 ms (healthy ≤ 80 ms)
- wt-3@ts-112085c2a870-r2 outside healthy limits: hook.preToolUse.p95 126 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 176 ms (healthy ≤ 80 ms); store.longWrites 3 (healthy ≤ 0)
- wt-3@ts-112085c2a870-r3 outside healthy limits: hook.preToolUse.p95 81 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 110 ms (healthy ≤ 80 ms); store.longWrites 3 (healthy ≤ 0)
- wt-3@rust-112085c2a870-r3 outside healthy limits: hook.preToolUse.p95 132 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 389 ms (healthy ≤ 80 ms)
- load-50@rust-112085c2a870-r1 outside healthy limits: hook.postToolBatch.p95 288 ms (healthy ≤ 80 ms)
- load-50@ts-112085c2a870-r1 outside healthy limits: hook.postToolBatch.p95 161 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.66 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- load-50@ts-112085c2a870-r2 outside healthy limits: hook.preToolUse.p95 112 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 160 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.77 x (healthy ≤ 1.30 x); store.longWrites 3 (healthy ≤ 0)
- load-50@rust-112085c2a870-r2 outside healthy limits: hook.preToolUse.p95 255 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 659 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.50 x (healthy ≤ 1.30 x)
- load-50@rust-112085c2a870-r3 outside healthy limits: hook.preToolUse.p95 272 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 802 ms (healthy ≤ 80 ms); session.verdict.p50 3610 ms (healthy ≤ 3000 ms); session.verdict.p95 12457 ms (healthy ≤ 10000 ms)
- load-50@ts-112085c2a870-r3 outside healthy limits: hook.preToolUse.p95 245 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 328 ms (healthy ≤ 80 ms); cmd.status.p95 400 ms (healthy ≤ 300 ms); cmd.statusJson.p95 325 ms (healthy ≤ 300 ms); cmd.runAll.overhead 2.17 x (healthy ≤ 1.30 x); session.verdict.p95 11353 ms (healthy ≤ 10000 ms); session.broad.verdict 180 s (healthy ≤ 180 s); store.longWrites 3 (healthy ≤ 0)
- stress@ts-112085c2a870-r1: Error: {"ms":600521.533729,"code":3,"killed":false,"stdout":"Checkpoint 0ebe2cd3-f7e1-471b-8403-d065019c4cba has no verdict: the deadline passed with 300 test files pending at revision 0; the checkpoint goes on in the daemon\nCheckpoint 0ebe2cd3-f7e1-471b-8403-d065019c4cba started at revision 0: 500 test files to run, 0 already current\n\nRevision: 0\nKnown failures: 0; not current: 300 of 500 test files (200 running, 100 queued)\nAffected checks: 1400 passed (1200 tests, 200 test files loaded), 0 running, 0 queued; 300 test files without checks yet: 200 running, 100 queued\nFull-suite checkpoint: none completed at any revision (the counts are for revision 0; `squeal run --all` requests one)\nRunning: 200 test files: test/m279.test.ts, test/m28.test.ts, test/m280.test.ts, test/m281.test.ts, test/m282.test.ts, test/m283.test.ts, test/m284.test.ts, test/m285.test.ts, test/m286.test.ts, test/m287.test.ts and 190 more\nQueued: 100 test files: test/m459.test.ts, test/m46.test.ts, test/m460.test.ts, test/m461.test.ts, test/m462.test.ts and 95 more\nOutstanding:\n  a checkpoint in progress: `run --all` requested at revision 0, started 7 min 48 s ago: 200 of 500 test files done; `squeal run --all --wait` waits for it\n  200 test files in the vitest tier of 200 test files running since 00:31:13, 160 of them ended: test/m279.test.ts, test/m28.test.ts, test/m280.test.ts and 197 more; no command runs them sooner (a running tier is not interrupted)\n  100 test files queued behind the vitest tier of 200 test files running since 00:31:13: test/m459.test.ts, test/m46.test.ts, test/m460.test.ts and 97 more; `squeal status --wait 60000 <test file>` moves a named one ahead when that tier ends\nComplexity: 0 functions over 20; squeal code lists them.\nCoverage: 0 functions over CRAP 30, 0 untested; 611 files wait for test runs, which squeal run --all makes; 1 file unknown (1 because no test Squeal runs loads them); squeal code lists them.\nMore: `squeal status --full` adds the worktree and daemon and 1 note\n","stderr":""}
    at checkpoint (file:///home/user/bench/paired-start.mjs:116:39)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5)
    at async startup (file:///home/user/bench/paired-start.mjs:129:5)
    at async measure (file:///home/user/bench/paired-cell.mjs:123:5)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:198:5)
    at async file:///home/user/bench/run-cell.mjs:150:3; ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-112085c2a870-r1/session-wt0.jsonl'; missing leg or unmatched clone, keys, work or edits
- stress@rust-112085c2a870-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-112085c2a870-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-112085c2a870-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-112085c2a870-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-112085c2a870-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-112085c2a870-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-112085c2a870-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-112085c2a870-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-112085c2a870-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-112085c2a870-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-112085c2a870 | rust-112085c2a870 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 53 (48–58) | 90 (78–97) | +71% |
| ref | hook.preToolUse.p95 | 79 (73–90) | 109 (94–119) | +38% |
| ref | hook.preToolUse.p99 | 88 (76–96) | 118 (101–130) | +35% |
| ref | hook.preToolUse.max | 90 (76–97) | 121 (103–133) | +34% |
| ref | hook.postToolBatch.p50 | 66 (56–72) | 229 (212–238) | +247% |
| ref | hook.postToolBatch.p95 | 101 (86–119) | 294 (254–325) | +193% |
| ref | hook.postToolBatch.p99 | 121 (98–164) | 324 (297–360) | +168% |
| ref | hook.postToolBatch.max | 128 (101–180) | 332 (312–370) | +160% |
| ref | hook.sessionStart.max | 92 (81–108) | 173 (135–218) | +89% |
| ref | hook.stop.max | 129 (90–195) | 86 (76–96) | -33% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 141 (113–161) | 44 (43–45) | -69% |
| ref | cmd.statusJson.p95 | 136 (112–150) | 46 (44–47) | -66% |
| ref | cmd.start.main | 374 (364–379) | 119 (94–138) | -68% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.3 (1.3–1.4) | 1.4 (1.3–1.4) | +2% noise |
| ref | cmd.runAll | 44 (41–50) | 50 (40–58) | +15% noise |
| ref | cold.analysisSettle ms | 498 (113–1225) | 1081 (1059–1100) | +117% noise |
| ref | session.pushFail.p50 | 1153 (1130–1174) | 1328 (1288–1374) | +15% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1469 (1427–1518) | 1512 (1416–1604) | +3% noise |
| ref | session.verdict.p95 | 3852 (3479–4558) | 4076 (3165–4532) | +6% noise |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 43 (37–51) | 44 (41–48) | +3% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 374 (364–379) | 119 (94–138) | -68% |
| ref | cold.returned ms | 374 (364–379) | 119 (94–138) | -68% |
| ref | cold.publication ms | 2540 (2403–2615) | 3673 (2003–5210) | +45% noise |
| ref | cold.firstResult ms | 18845 (17826–20837) | 22866 (17233–28108) | +21% noise |
| ref | cold.settled ms | 44711 (41831–50176) | 51557 (41245–59093) | +15% noise |
| ref | cold.quiet ms | 46712 (43831–52177) | 53558 (43247–61094) | +15% noise |
| ref | peak.rss MiB | 963 (956–973) | 648 (637–655) | -33% |
| ref | peak.pss MiB | 653 (648–657) | 419 (409–426) | -36% |
| ref | peak.rssPerRoot MiB | 963 (956–973) | 648 (637–655) | -33% |
| ref | peak.pssPerRoot MiB | 653 (648–657) | 419 (409–426) | -36% |
| ref | idle.rss MiB | 659 (656–664) | 233 (217–241) | -65% |
| ref | idle.pss MiB | 516 (514–521) | 193 (178–201) | -63% |
| ref | idle.rssPerRoot MiB | 659 (656–664) | 233 (217–241) | -65% |
| ref | idle.pssPerRoot MiB | 516 (514–521) | 193 (178–201) | -63% |
| ref | foreground peak.rss MiB | 137 (134–141) | 28 (27–28) | -80% |
| ref | foreground peak.pss MiB | 90 (87–94) | 20 (20–21) | -77% |
| ref | foreground peak.rssPerRoot MiB | 137 (134–141) | 28 (27–28) | -80% |
| ref | foreground peak.pssPerRoot MiB | 90 (87–94) | 20 (20–21) | -77% |
| ref | Stop +0s.rss MiB | 622 (601–647) | 323 (320–324) | -48% |
| ref | Stop +0s.pss MiB | 479 (458–504) | 283 (280–285) | -41% |
| ref | Stop +0s.rssPerRoot MiB | 622 (601–647) | 323 (320–324) | -48% |
| ref | Stop +0s.pssPerRoot MiB | 479 (458–504) | 283 (280–285) | -41% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 479 (458–504) | 283 (280–285) | -41% |
| ref | Stop +0s.boundary RSS MiB | 622 (601–647) | 323 (320–324) | -48% |
| ref | Stop +0s.store bytes | 7144789 (6385664–7536640) | 7305899 (7282688–7323648) | +2% noise |
| ref | Stop +0s.store WAL bytes | 7675592 (6579672–8886872) | 2244059 (2142432–2344312) | -71% |
| ref | Stop +0s.code bytes | 6893568 (6889472–6897664) | 7398741 (7393280–7405568) | +7% |
| ref | Stop +0s.code WAL bytes | 14378832 (14329392–14477712) | 2338819 (2315472–2373152) | -84% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 7673 (7083–8233) | 7815 (6720–8596) | +2% noise |
| ref | session.pushRecovery.p50 ms | 1148 (1134–1159) | 1347 (1298–1389) | +17% |
| ref | clone.idle CPU % | 0.6 (0.5–0.7) | 1.0 (0.8–1.2) | +76% |
| ref | clone.session CPU s | 187 (172–216) | 201 (184–214) | +8% noise |
| ref | clone.session CPU s/root | 187 (172–216) | 201 (184–214) | +8% noise |
| ref | res.cpuPerEdit | 9.9 (9.1–11) | 11 (9.7–11) | +8% noise |
| ref | cmd.impact.s | 0.2 (0.2–0.3) | 0.0 | -83% |
| ref | res.impact.rss | 134 (127–147) | unknown |  |
| ref | store.longWrites | 0.3 (0–1) | 0 | -100% noise |
| ref | store.longWrite.maxMs | 94 (0–281) | 0 | -100% noise |
| ref | score | 92 (85–95) | 90 | -2% noise |
| size-l | hook.preToolUse.p50 | 51 (45–55) | 208 (194–228) | +308% |
| size-l | hook.preToolUse.p95 | 79 (67–90) | 235 (229–246) | +199% |
| size-l | hook.preToolUse.p99 | 151 (139–166) | 237 (231–247) | +57% |
| size-l | hook.preToolUse.max | 169 (154–185) | 237 (231–247) | +40% |
| size-l | hook.postToolBatch.p50 | 79 (71–88) | 629 (604–649) | +697% |
| size-l | hook.postToolBatch.p95 | 240 (179–280) | 872 (819–907) | +264% |
| size-l | hook.postToolBatch.p99 | 254 (182–315) | 1135 (1025–1191) | +346% |
| size-l | hook.postToolBatch.max | 256 (182–318) | 1221 (1069–1316) | +377% |
| size-l | hook.sessionStart.max | 178 (153–227) | 416 (322–568) | +133% |
| size-l | hook.stop.max | 243 (192–275) | 302 (285–312) | +24% |
| size-l | hook.overTimeout | 0 | 0 |  |
| size-l | cmd.status.p95 | 175 (162–188) | 109 (102–118) | -38% |
| size-l | cmd.statusJson.p95 | 164 (152–177) | 107 (99–117) | -35% |
| size-l | cmd.start.main | 393 (377–416) | 82 (81–84) | -79% |
| size-l | cmd.start.others.max | unknown | unknown |  |
| size-l | cmd.runAll.overhead | 1.3 (1.3–1.4) | 1.3 (1.2–1.4) | -3% noise |
| size-l | cmd.runAll | 167 (153–176) | 166 (163–169) | -1% noise |
| size-l | cold.analysisSettle ms | 1706 (1275–2517) | 1209 (1185–1230) | -29% |
| size-l | session.pushFail.p50 | 1286 (1227–1341) | 1940 (1893–1995) | +51% |
| size-l | session.pushFail.missed | 0 | 0 |  |
| size-l | session.pushRecovery.missed | 0 | 0 |  |
| size-l | session.verdict.p50 | 1839 (1614–2264) | 3348 (3284–3475) | +82% |
| size-l | session.verdict.p95 | 4341 (3609–4785) | 5437 (5096–5674) | +25% |
| size-l | session.verdict.within60s | 100 | 100 | +0% noise |
| size-l | session.verdict.wrong | 0 | 0 |  |
| size-l | session.broad.verdict | 158 (158–159) | 160 (153–170) | +1% noise |
| size-l | notice.falseAlarm | 0 | 0 |  |
| size-l | notice.unnamed | 0 | 0 |  |
| size-l | notice.wrongTest | 0 | 0 |  |
| size-l | notice.wrongSession | 0 | 0 |  |
| size-l | cold.ready ms | 394 (378–416) | 83 (81–84) | -79% |
| size-l | cold.returned ms | 394 (378–416) | 83 (81–84) | -79% |
| size-l | cold.publication ms | 8142 (7605–9212) | 5817 (5207–6808) | -29% |
| size-l | cold.firstResult ms | 25242 (23438–26646) | 21947 (21061–22856) | -13% |
| size-l | cold.settled ms | 169466 (154767–177492) | 167721 (164682–170658) | -1% noise |
| size-l | cold.quiet ms | 171471 (156783–179493) | 169721 (166682–172658) | -1% noise |
| size-l | peak.rss MiB | 1217 (1206–1238) | 770 (769–771) | -37% |
| size-l | peak.pss MiB | 916 (891–949) | 542 (542–543) | -41% |
| size-l | peak.rssPerRoot MiB | 1217 (1206–1238) | 770 (769–771) | -37% |
| size-l | peak.pssPerRoot MiB | 916 (891–949) | 542 (542–543) | -41% |
| size-l | idle.rss MiB | 823 (763–886) | 367 (361–374) | -55% |
| size-l | idle.pss MiB | 680 (620–743) | 327 (321–334) | -52% |
| size-l | idle.rssPerRoot MiB | 823 (763–886) | 367 (361–374) | -55% |
| size-l | idle.pssPerRoot MiB | 680 (620–743) | 327 (321–334) | -52% |
| size-l | foreground peak.rss MiB | 231 (221–248) | 48 (48–49) | -79% |
| size-l | foreground peak.pss MiB | 183 (173–201) | 41 (40–42) | -78% |
| size-l | foreground peak.rssPerRoot MiB | 231 (221–248) | 48 (48–49) | -79% |
| size-l | foreground peak.pssPerRoot MiB | 183 (173–201) | 41 (40–42) | -78% |
| size-l | Stop +0s.rss MiB | 870 (861–880) | 459 (446–471) | -47% |
| size-l | Stop +0s.pss MiB | 726 (716–737) | 419 (406–432) | -42% |
| size-l | Stop +0s.rssPerRoot MiB | 870 (861–880) | 459 (446–471) | -47% |
| size-l | Stop +0s.pssPerRoot MiB | 726 (716–737) | 419 (406–432) | -42% |
| size-l | Stop +0s.observed children | 1 | 1 | +0% noise |
| size-l | Stop +0s.boundary PSS MiB | 726 (716–737) | 419 (406–432) | -42% |
| size-l | Stop +0s.boundary RSS MiB | 870 (861–880) | 459 (446–471) | -47% |
| size-l | Stop +0s.store bytes | 24567808 (24559616–24576000) | 25780224 (25755648–25792512) | +5% |
| size-l | Stop +0s.store WAL bytes | 7530019 (7494312–7556112) | 5365645 (4993472–5809232) | -29% |
| size-l | Stop +0s.code bytes | 27252053 (27242496–27258880) | 28188672 (28168192–28205056) | +3% |
| size-l | Stop +0s.code WAL bytes | 35713565 (31287312–43157032) | 5968539 (5871032–6118232) | -83% |
| size-l | Stop +0s.lint bytes | unknown | 49152 |  |
| size-l | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-l | wait.p95 ms | 19668 (18997–20025) | 20153 (19507–20841) | +2% noise |
| size-l | session.pushRecovery.p50 ms | 1225 (1211–1240) | 1957 (1905–2006) | +60% |
| size-l | clone.idle CPU % | 0.6 (0.4–0.8) | 0.7 (0.5–0.9) | +8% noise |
| size-l | clone.session CPU s | 527 (518–532) | 556 (535–578) | +6% |
| size-l | clone.session CPU s/root | 527 (518–532) | 556 (535–578) | +6% |
| size-l | res.cpuPerEdit | 28 (27–28) | 29 (28–30) | +6% |
| size-l | cmd.impact.s | 0.6 (0.5–0.8) | 0.1 | -80% |
| size-l | res.impact.rss | 216 (200–226) | 30 (27–32) | -86% |
| size-l | store.longWrites | 13 (11–15) | 0 | -100% |
| size-l | store.longWrite.maxMs | 1006 (880–1081) | 0 | -100% |
| size-l | score | 63 (60–68) | 86 (86–88) | +36% |
| wt-3 | hook.preToolUse.p50 | 52 (45–61) | 98 (75–127) | +91% |
| wt-3 | hook.preToolUse.p95 | 95 (78–126) | 208 (132–298) | +119% |
| wt-3 | hook.preToolUse.p99 | 123 (96–152) | 228 (155–316) | +86% |
| wt-3 | hook.preToolUse.max | 141 (114–160) | 239 (170–320) | +70% |
| wt-3 | hook.postToolBatch.p50 | 68 (61–81) | 221 (191–251) | +222% |
| wt-3 | hook.postToolBatch.p95 | 133 (110–176) | 493 (389–658) | +271% |
| wt-3 | hook.postToolBatch.p99 | 193 (119–295) | 659 (437–814) | +242% |
| wt-3 | hook.postToolBatch.max | 230 (122–309) | 684 (442–857) | +198% |
| wt-3 | hook.sessionStart.max | 135 (90–212) | 141 (121–161) | +4% noise |
| wt-3 | hook.stop.max | 119 (102–144) | 201 (135–287) | +69% noise |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 185 (170–198) | 66 (59–69) | -65% |
| wt-3 | cmd.statusJson.p95 | 164 (147–187) | 49 (39–57) | -70% |
| wt-3 | cmd.start.main | 385 (375–395) | 110 (81–127) | -71% |
| wt-3 | cmd.start.others.max | 261 (230–316) | 61 (59–62) | -77% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 42 (40–45) | 45 (36–52) | +5% noise |
| wt-3 | cold.analysisSettle ms | 528 (113–1337) | 1062 (1055–1066) | +101% noise |
| wt-3 | session.pushFail.p50 | 1173 (1144–1218) | 1328 (1276–1379) | +13% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1479 (1455–1501) | 1085 (902–1244) | -27% |
| wt-3 | session.verdict.p95 | 4400 (4063–4608) | 3668 (3011–4814) | -17% noise |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 116 (109–119) | 113 (86–132) | -2% noise |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 386 (376–395) | 110 (81–127) | -71% |
| wt-3 | cold.returned ms | 386 (376–395) | 110 (81–127) | -71% |
| wt-3 | cold.publication ms | 2537 (2402–2606) | 2939 (1603–4008) | +16% noise |
| wt-3 | cold.firstResult ms | 18099 (17629–18428) | 20592 (15236–24072) | +14% noise |
| wt-3 | cold.settled ms | 43360 (40838–46324) | 45856 (36905–52832) | +6% noise |
| wt-3 | cold.quiet ms | 45361 (42839–48325) | 49190 (42906–54832) | +8% noise |
| wt-3 | warm.ready ms | 261 (231–316) | 61 (59–62) | -77% |
| wt-3 | warm.returned ms | 261 (231–316) | 61 (59–62) | -77% |
| wt-3 | warm.publication ms | 1129 (952–1401) | 2434 (1953–2781) | +116% |
| wt-3 | warm.firstResult ms | 1129 (952–1401) | 2434 (1953–2781) | +116% |
| wt-3 | warm.settled ms | 2839 (2633–3235) | 3121 (2379–3524) | +10% noise |
| wt-3 | warm.quiet ms | 4983 (4851–5237) | 5157 (4438–5524) | +3% noise |
| wt-3 | peak.rss MiB | 1927 (1902–1955) | 1306 (1278–1347) | -32% |
| wt-3 | peak.pss MiB | 1311 (1287–1339) | 745 (739–755) | -43% |
| wt-3 | peak.rssPerRoot MiB | 642 (634–652) | 435 (426–449) | -32% |
| wt-3 | peak.pssPerRoot MiB | 437 (429–446) | 248 (246–252) | -43% |
| wt-3 | idle.rss MiB | 1533 (1475–1565) | 616 (600–629) | -60% |
| wt-3 | idle.pss MiB | 1168 (1110–1200) | 476 (460–489) | -59% |
| wt-3 | idle.rssPerRoot MiB | 511 (492–522) | 205 (200–210) | -60% |
| wt-3 | idle.pssPerRoot MiB | 389 (370–400) | 159 (153–163) | -59% |
| wt-3 | foreground peak.rss MiB | 409 (407–411) | 78 (77–78) | -81% |
| wt-3 | foreground peak.pss MiB | 256 (255–259) | 43 (42–43) | -83% |
| wt-3 | foreground peak.rssPerRoot MiB | 409 (407–411) | 78 (77–78) | -81% |
| wt-3 | foreground peak.pssPerRoot MiB | 256 (255–259) | 43 (42–43) | -83% |
| wt-3 | Stop +0s.rss MiB | 1545 (1522–1564) | 739 (718–752) | -52% |
| wt-3 | Stop +0s.pss MiB | 1166 (1144–1186) | 591 (571–605) | -49% |
| wt-3 | Stop +0s.rssPerRoot MiB | 515 (507–521) | 246 (239–251) | -52% |
| wt-3 | Stop +0s.pssPerRoot MiB | 389 (381–395) | 197 (190–202) | -49% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1166 (1144–1186) | 591 (571–605) | -49% |
| wt-3 | Stop +0s.boundary RSS MiB | 1545 (1522–1564) | 739 (718–752) | -52% |
| wt-3 | Stop +0s.store bytes | 16612011 (16371712–16732160) | 17126741 (17072128–17166336) | +3% |
| wt-3 | Stop +0s.store WAL bytes | 7628899 (4733912–9504872) | 2624472 (2521472–2739832) | -66% |
| wt-3 | Stop +0s.code bytes | 12618411 (12562432–12652544) | 13041664 (13004800–13070336) | +3% |
| wt-3 | Stop +0s.code WAL bytes | 27211259 (23677672–29330312) | 2603872 (2496752–2669792) | -90% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1278 (1249–1297) | 609 (595–636) | -52% |
| wt-3 | Stop +120s.pss MiB | 935 (914–950) | 479 (466–503) | -49% |
| wt-3 | Stop +120s.rssPerRoot MiB | 426 (416–432) | 203 (198–212) | -52% |
| wt-3 | Stop +120s.pssPerRoot MiB | 312 (305–317) | 160 (155–168) | -49% |
| wt-3 | Stop +120s.observed children | 3 | 3.3 (3–4) | +11% noise |
| wt-3 | Stop +120s.boundary PSS MiB | 492 (472–519) | 212 (208–216) | -57% |
| wt-3 | Stop +120s.boundary RSS MiB | 708 (688–735) | 257 (252–260) | -64% |
| wt-3 | Stop +120s.store bytes | 17093973 (17059840–17133568) | 17478997 (17412096–17530880) | +2% |
| wt-3 | Stop +120s.store WAL bytes | 155219 (94792–243112) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12618411 (12562432–12652544) | 13041664 (13004800–13070336) | +3% |
| wt-3 | Stop +120s.code WAL bytes | 27211259 (23677672–29330312) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 699 (676–724) | 77 (76–77) | -89% |
| wt-3 | Stop +420s.pss MiB | 483 (460–508) | 75 (74–75) | -85% |
| wt-3 | Stop +420s.rssPerRoot MiB | 233 (225–241) | 26 (25–26) | -89% |
| wt-3 | Stop +420s.pssPerRoot MiB | 161 (153–169) | 25 | -85% |
| wt-3 | Stop +420s.observed children | 0.3 (0–1) | 1 (0–2) | +200% noise |
| wt-3 | Stop +420s.boundary PSS MiB | 482 (457–506) | 74 (74–75) | -85% |
| wt-3 | Stop +420s.boundary RSS MiB | 698 (673–723) | 77 (76–77) | -89% |
| wt-3 | Stop +420s.store bytes | 17093973 (17059840–17133568) | 17478997 (17412096–17530880) | +2% |
| wt-3 | Stop +420s.store WAL bytes | 155219 (94792–243112) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12618411 (12562432–12652544) | 13041664 (13004800–13070336) | +3% |
| wt-3 | Stop +420s.code WAL bytes | 27211259 (23677672–29330312) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 17959 (16923–19221) | 23494 (17720–27081) | +31% noise |
| wt-3 | session.pushRecovery.p50 ms | 1153 (1141–1169) | 1362 (1279–1463) | +18% |
| wt-3 | clone.idle CPU % | 1.5 (1.3–1.9) | 1.6 (1.0–2.1) | +4% noise |
| wt-3 | clone.session CPU s | 499 (476–520) | 551 (441–613) | +11% noise |
| wt-3 | clone.session CPU s/root | 166 (159–173) | 184 (147–204) | +11% noise |
| wt-3 | res.cpuPerEdit | 8.8 (8.4–9.1) | 9.7 (7.7–11) | +11% noise |
| wt-3 | cmd.impact.s | 0.2 (0.2–0.3) | 0.0 (0.0–0.1) | -81% |
| wt-3 | res.impact.rss | 124 (100–146) | unknown |  |
| wt-3 | store.longWrites | 3 | 0 | -100% |
| wt-3 | store.longWrite.maxMs | 296 (282–312) | 0 | -100% |
| wt-3 | score | 86 (85–88) | 92 (90–93) | +7% |
| load-50 | hook.preToolUse.p50 | 80 (52–134) | 140 (64–228) | +75% noise |
| load-50 | hook.preToolUse.p95 | 145 (79–245) | 202 (78–272) | +39% noise |
| load-50 | hook.preToolUse.p99 | 163 (88–270) | 220 (82–298) | +35% noise |
| load-50 | hook.preToolUse.max | 168 (91–277) | 225 (84–309) | +34% noise |
| load-50 | hook.postToolBatch.p50 | 115 (64–200) | 374 (202–561) | +226% |
| load-50 | hook.postToolBatch.p95 | 216 (160–328) | 583 (288–802) | +170% noise |
| load-50 | hook.postToolBatch.p99 | 258 (167–409) | 657 (321–879) | +155% noise |
| load-50 | hook.postToolBatch.max | 272 (168–439) | 679 (331–907) | +150% noise |
| load-50 | hook.sessionStart.max | 210 (114–277) | 254 (111–326) | +21% noise |
| load-50 | hook.stop.max | 268 (123–456) | 177 (89–237) | -34% noise |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 277 (166–400) | 88 (28–181) | -68% noise |
| load-50 | cmd.statusJson.p95 | 244 (153–325) | 85 (30–169) | -65% noise |
| load-50 | cmd.start.main | 983 (482–1539) | 107 (82–123) | -89% |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.9 (1.7–2.2) | 1.4 (1.3–1.5) | -27% |
| load-50 | cmd.runAll | 130 (67–180) | 61 (49–76) | -53% noise |
| load-50 | cold.analysisSettle ms | 2281 (151–3454) | 1083 (1068–1109) | -53% noise |
| load-50 | session.pushFail.p50 | 1485 (1186–2064) | 1709 (1317–2016) | +15% noise |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 1935 (1586–2441) | 2534 (1359–3610) | +31% noise |
| load-50 | session.verdict.p95 | 7005 (4531–11353) | 7620 (3099–12457) | +9% noise |
| load-50 | session.verdict.within60s | 100 | 100 | +0% noise |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 144 (115–180) | 79 (47–119) | -45% noise |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 984 (483–1539) | 107 (82–124) | -89% |
| load-50 | cold.returned ms | 984 (483–1539) | 107 (82–124) | -89% |
| load-50 | cold.publication ms | 10378 (3404–15790) | 2476 (1804–3208) | -76% |
| load-50 | cold.firstResult ms | 59751 (30280–77877) | 25285 (20507–29805) | -58% |
| load-50 | cold.settled ms | 133349 (67202–183722) | 62179 (50455–77252) | -53% noise |
| load-50 | cold.quiet ms | 135355 (69203–185723) | 64179 (52455–79252) | -53% noise |
| load-50 | peak.rss MiB | 956 (942–963) | 638 (624–652) | -33% |
| load-50 | peak.pss MiB | 618 (580–673) | 412 (401–423) | -33% |
| load-50 | peak.rssPerRoot MiB | 956 (942–963) | 638 (624–652) | -33% |
| load-50 | peak.pssPerRoot MiB | 618 (580–673) | 412 (401–423) | -33% |
| load-50 | idle.rss MiB | 597 (551–650) | 241 (238–245) | -60% |
| load-50 | idle.pss MiB | 453 (407–506) | 201 (198–204) | -56% |
| load-50 | idle.rssPerRoot MiB | 597 (551–650) | 241 (238–245) | -60% |
| load-50 | idle.pssPerRoot MiB | 453 (407–506) | 201 (198–204) | -56% |
| load-50 | foreground peak.rss MiB | 140 (137–143) | 28 (27–29) | -80% |
| load-50 | foreground peak.pss MiB | 93 (90–96) | 21 (20–21) | -78% |
| load-50 | foreground peak.rssPerRoot MiB | 140 (137–143) | 28 (27–29) | -80% |
| load-50 | foreground peak.pssPerRoot MiB | 93 (90–96) | 21 (20–21) | -78% |
| load-50 | Stop +0s.rss MiB | 608 (590–627) | 309 (294–330) | -49% |
| load-50 | Stop +0s.pss MiB | 463 (447–483) | 268 (253–290) | -42% |
| load-50 | Stop +0s.rssPerRoot MiB | 608 (590–627) | 309 (294–330) | -49% |
| load-50 | Stop +0s.pssPerRoot MiB | 463 (447–483) | 268 (253–290) | -42% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% noise |
| load-50 | Stop +0s.boundary PSS MiB | 463 (447–483) | 268 (253–290) | -42% |
| load-50 | Stop +0s.boundary RSS MiB | 608 (590–627) | 309 (294–330) | -49% |
| load-50 | Stop +0s.store bytes | 7331840 (7159808–7417856) | 7314091 (7311360–7315456) | -0% noise |
| load-50 | Stop +0s.store WAL bytes | 6733485 (5805112–8536672) | 2171272 (1845792–2356672) | -68% |
| load-50 | Stop +0s.code bytes | 6937259 (6926336–6950912) | 7391915 (7380992–7405568) | +7% |
| load-50 | Stop +0s.code WAL bytes | 9688899 (8623192–11210552) | 1826565 (931152–2447312) | -81% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 21003 (15579–28855) | 14573 (7294–22317) | -31% noise |
| load-50 | session.pushRecovery.p50 ms | 1629 (1163–2559) | 1615 (1280–2040) | -1% noise |
| load-50 | clone.idle CPU % | 1.0 (0.5–1.3) | 1.0 (0.3–1.7) | -1% noise |
| load-50 | clone.session CPU s | 241 (192–304) | 254 (143–383) | +6% noise |
| load-50 | clone.session CPU s/root | 241 (192–304) | 254 (143–383) | +6% noise |
| load-50 | res.cpuPerEdit | 13 (10–16) | 13 (7.5–20) | +6% noise |
| load-50 | cmd.impact.s | 0.3 (0.3–0.4) | 0.1 (0.0–0.1) | -80% |
| load-50 | res.impact.rss | 145 (141–154) | unknown |  |
| load-50 | store.longWrites | 2.3 (1–3) | 0 | -100% |
| load-50 | store.longWrite.maxMs | 359 (300–472) | 0 | -100% |
| load-50 | score | 78 (66–85) | 90 (86–95) | +15% |

## Diagnostics (not compared)

- ref@ts-112085c2a870-r1: {"lockFailures":0,"storeExecutionMs":1243,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":22,"maxMs":22,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-112085c2a870-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":18511,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36352,"busyAttempts":0,"busyUs":0,"waitUs":59466,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658431,"waitUs":115209,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":58681}
- ref@rust-112085c2a870-r2: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":25224,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":61561,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658423,"waitUs":117649,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":61231}
- ref@ts-112085c2a870-r2: {"lockFailures":0,"storeExecutionMs":1110,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":3,"maxMs":3,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-112085c2a870-r3: {"lockFailures":0,"storeExecutionMs":950,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":5,"maxMs":5,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-112085c2a870-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":19236,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36352,"busyAttempts":0,"busyUs":0,"waitUs":40754,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658431,"waitUs":76144,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":50643}
- size-l@rust-112085c2a870-r1: {"windows":{"stop+0":{"main":{"commits":250,"committedChanges":2099554,"busyAttempts":0,"busyUs":0,"waitUs":12826,"checkpointBusy":10,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":446,"committedChanges":130054,"busyAttempts":0,"busyUs":0,"waitUs":84357,"checkpointBusy":5,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":16,"committedChanges":2659664,"waitUs":215975,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":145140}
- size-l@ts-112085c2a870-r1: {"lockFailures":0,"storeExecutionMs":3546,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":56,"maxMs":56,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-112085c2a870-r2: {"lockFailures":0,"storeExecutionMs":3697,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-112085c2a870-r2: {"windows":{"stop+0":{"main":{"commits":252,"committedChanges":2099596,"busyAttempts":0,"busyUs":0,"waitUs":14473,"checkpointBusy":7,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":450,"committedChanges":130064,"busyAttempts":0,"busyUs":0,"waitUs":110878,"checkpointBusy":4,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":13,"committedChanges":2659716,"waitUs":211136,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":186404}
- size-l@rust-112085c2a870-r3: {"windows":{"stop+0":{"main":{"commits":251,"committedChanges":2099554,"busyAttempts":0,"busyUs":0,"waitUs":16380,"checkpointBusy":5,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":448,"committedChanges":130063,"busyAttempts":0,"busyUs":0,"waitUs":76366,"checkpointBusy":9,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":15,"committedChanges":2659673,"waitUs":223691,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":132015}
- size-l@ts-112085c2a870-r3: {"lockFailures":0,"storeExecutionMs":4325,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":55,"maxMs":55,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-112085c2a870-r1: {"lockFailures":0,"storeExecutionMs":2629,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":36,"maxMs":36,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-112085c2a870-r1: {"windows":{"stop+0":{"main":{"commits":711,"committedChanges":1583763,"busyAttempts":0,"busyUs":0,"waitUs":183197,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1085,"committedChanges":107002,"busyAttempts":0,"busyUs":0,"waitUs":383712,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":510,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1696,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":4,"committedChanges":1921394,"waitUs":884368,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":97959}
- wt-3@rust-112085c2a870-r2: {"windows":{"stop+0":{"main":{"commits":714,"committedChanges":1586118,"busyAttempts":0,"busyUs":0,"waitUs":399953,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1076,"committedChanges":106982,"busyAttempts":0,"busyUs":0,"waitUs":486465,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":410,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":895,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":4,"committedChanges":1923729,"waitUs":1289040,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":189259}
- wt-3@ts-112085c2a870-r2: {"lockFailures":0,"storeExecutionMs":3320,"hookWriteWait":{"seen":true,"taken":151,"p95MaxMs":4,"maxMs":4,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-112085c2a870-r3: {"lockFailures":0,"storeExecutionMs":2199,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":7,"maxMs":7,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-112085c2a870-r3: {"windows":{"stop+0":{"main":{"commits":705,"committedChanges":1583560,"busyAttempts":0,"busyUs":0,"waitUs":256259,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1092,"committedChanges":107002,"busyAttempts":0,"busyUs":0,"waitUs":313411,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":240,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":652,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":1921191,"waitUs":780614,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":60288}
- load-50@rust-112085c2a870-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528358,"busyAttempts":0,"busyUs":0,"waitUs":56026,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":96382,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658255,"waitUs":207648,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":46504}
- load-50@ts-112085c2a870-r1: {"lockFailures":0,"storeExecutionMs":1684,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-112085c2a870-r2: {"lockFailures":0,"storeExecutionMs":2283,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":3,"maxMs":3,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-112085c2a870-r2: {"windows":{"stop+0":{"main":{"commits":263,"committedChanges":536618,"busyAttempts":0,"busyUs":0,"waitUs":114703,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":269,"committedChanges":30187,"busyAttempts":0,"busyUs":0,"waitUs":132036,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":13,"committedChanges":6168,"busyAttempts":0,"busyUs":0,"waitUs":140,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":4,"committedChanges":666526,"waitUs":295867,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":120652}
- load-50@rust-112085c2a870-r3: {"windows":{"stop+0":{"main":{"commits":280,"committedChanges":544731,"busyAttempts":0,"busyUs":0,"waitUs":154059,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36351,"busyAttempts":0,"busyUs":0,"waitUs":162985,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":674635,"waitUs":355003,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":92877}
- load-50@ts-112085c2a870-r3: {"lockFailures":0,"storeExecutionMs":4263,"hookWriteWait":{"seen":true,"taken":55,"p95MaxMs":17,"maxMs":17,"longWaitsMs":[]},"sqliteBusyUs":null}
