# Squeal paired benchmark (squeal-pair/1)

ts-529546820ab9 vs rust-529546820ab9 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2254/2273/2294. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed wt-3@rust-529546820ab9-r1 exit 1
- ref@ts-529546820ab9-r1 outside healthy limits: hook.postToolBatch.p95 115 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x)
- ref@rust-529546820ab9-r1 outside healthy limits: hook.postToolBatch.p95 217 ms (healthy ≤ 80 ms)
- ref@rust-529546820ab9-r2 outside healthy limits: hook.preToolUse.p95 148 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 401 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.40 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- ref@ts-529546820ab9-r2 outside healthy limits: hook.preToolUse.p95 222 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 298 ms (healthy ≤ 80 ms); cmd.status.p95 433 ms (healthy ≤ 300 ms); cmd.statusJson.p95 436 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.60 x (healthy ≤ 1.30 x); store.longWrites 3 (healthy ≤ 0)
- ref@ts-529546820ab9-r3 outside healthy limits: hook.preToolUse.p95 81 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 103 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x)
- ref@rust-529546820ab9-r3 outside healthy limits: hook.postToolBatch.p95 217 ms (healthy ≤ 80 ms)
- size-l@rust-529546820ab9-r1 outside healthy limits: hook.preToolUse.p95 195 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 711 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x); session.verdict.p50 3212 ms (healthy ≤ 3000 ms)
- size-l@ts-529546820ab9-r1 outside healthy limits: hook.postToolBatch.p95 161 ms (healthy ≤ 80 ms); res.treeRss.max 1202 MiB (healthy ≤ 1200 MiB); store.longWrites 11 (healthy ≤ 0)
- size-l@ts-529546820ab9-r2 outside healthy limits: hook.postToolBatch.p95 185 ms (healthy ≤ 80 ms); res.treeRss.max 1238 MiB (healthy ≤ 1200 MiB); store.longWrites 13 (healthy ≤ 0)
- size-l@rust-529546820ab9-r2 outside healthy limits: hook.preToolUse.p95 233 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 904 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.33 x (healthy ≤ 1.30 x); session.verdict.p50 3272 ms (healthy ≤ 3000 ms); store.longWrites 3 (healthy ≤ 0)
- size-l@rust-529546820ab9-r3 outside healthy limits: hook.preToolUse.p95 198 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 756 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.33 x (healthy ≤ 1.30 x); session.verdict.p50 3175 ms (healthy ≤ 3000 ms)
- size-l@ts-529546820ab9-r3 outside healthy limits: hook.postToolBatch.p95 172 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.42 x (healthy ≤ 1.30 x); session.broad.verdict 207 s (healthy ≤ 180 s); res.treeRss.max 1215 MiB (healthy ≤ 1200 MiB); store.longWrites 13 (healthy ≤ 0)
- wt-3@ts-529546820ab9-r1: missing leg or unmatched clone, keys, work or edits
- wt-3@rust-529546820ab9-r1: Error: stop failure
    at close (file:///home/user/bench/paired-cell.mjs:39:54)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5)
    at async measure (file:///home/user/bench/paired-cell.mjs:159:7)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:198:5)
    at async file:///home/user/bench/run-cell.mjs:150:3; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-529546820ab9-r2: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-529546820ab9-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-529546820ab9-r2: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-529546820ab9-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-529546820ab9-r3: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-529546820ab9-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-529546820ab9-r3: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-529546820ab9-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@rust-529546820ab9-r1: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@rust-529546820ab9-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@ts-529546820ab9-r1: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@ts-529546820ab9-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@ts-529546820ab9-r2: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@ts-529546820ab9-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@rust-529546820ab9-r2: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@rust-529546820ab9-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@rust-529546820ab9-r3: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@rust-529546820ab9-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@ts-529546820ab9-r3: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@ts-529546820ab9-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-529546820ab9-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-529546820ab9-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-529546820ab9-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-529546820ab9-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-529546820ab9-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-529546820ab9-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-529546820ab9-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-529546820ab9-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-529546820ab9-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-529546820ab9-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-529546820ab9-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-529546820ab9-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-529546820ab9 | rust-529546820ab9 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 73 (45–119) | 70 (57–88) | -5% noise |
| ref | hook.preToolUse.p95 | 127 (78–222) | 94 (60–148) | -26% noise |
| ref | hook.preToolUse.p99 | 172 (89–330) | 103 (60–174) | -40% noise |
| ref | hook.preToolUse.max | 184 (91–357) | 105 (61–180) | -43% noise |
| ref | hook.postToolBatch.p50 | 99 (60–168) | 183 (158–220) | +85% noise |
| ref | hook.postToolBatch.p95 | 172 (103–298) | 278 (217–401) | +62% noise |
| ref | hook.postToolBatch.p99 | 200 (112–371) | 321 (254–435) | +61% noise |
| ref | hook.postToolBatch.max | 210 (114–399) | 332 (260–441) | +58% noise |
| ref | hook.sessionStart.max | 146 (108–221) | 106 (94–123) | -27% noise |
| ref | hook.stop.max | 105 (84–123) | 160 (63–227) | +53% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 238 (132–433) | 31 (23–39) | -87% |
| ref | cmd.statusJson.p95 | 236 (133–436) | 31 (23–40) | -87% |
| ref | cmd.start.main | 617 (381–991) | 83 (82–83) | -87% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.4 (1.3–1.6) | 1.3 (1.2–1.4) | -11% noise |
| ref | cmd.runAll | 64 (40–107) | 40 (35–47) | -38% noise |
| ref | cold.analysisSettle ms | 1205 (104–3368) | 1066 (1054–1085) | -12% noise |
| ref | session.pushFail.p50 | 1255 (1147–1461) | 1270 (1225–1322) | +1% noise |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1595 (1450–1838) | 1568 (1193–2238) | -2% noise |
| ref | session.verdict.p95 | 5918 (4074–9123) | 2982 (2866–3147) | -50% |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 44 (36–60) | 50 (33–77) | +14% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 617 (381–991) | 83 (82–83) | -87% |
| ref | cold.returned ms | 617 (381–991) | 83 (82–83) | -87% |
| ref | cold.publication ms | 6703 (2803–13681) | 1673 (1405–2002) | -75% |
| ref | cold.firstResult ms | 30176 (18864–52212) | 16668 (15051–18444) | -45% |
| ref | cold.settled ms | 66068 (40974–110911) | 41221 (36567–47905) | -38% noise |
| ref | cold.quiet ms | 68736 (42974–112915) | 43221 (38567–49905) | -37% noise |
| ref | peak.rss MiB | 951 (941–970) | 621 (595–641) | -35% |
| ref | peak.pss MiB | 632 (606–676) | 398 (374–416) | -37% |
| ref | peak.rssPerRoot MiB | 951 (941–970) | 621 (595–641) | -35% |
| ref | peak.pssPerRoot MiB | 632 (606–676) | 398 (374–416) | -37% |
| ref | idle.rss MiB | 591 (496–644) | 218 (209–222) | -63% |
| ref | idle.pss MiB | 449 (353–501) | 178 (170–183) | -60% |
| ref | idle.rssPerRoot MiB | 591 (496–644) | 218 (209–222) | -63% |
| ref | idle.pssPerRoot MiB | 449 (353–501) | 178 (170–183) | -60% |
| ref | foreground peak.rss MiB | 135 (131–138) | 27 (27–28) | -80% |
| ref | foreground peak.pss MiB | 88 (84–91) | 20 (20–21) | -77% |
| ref | foreground peak.rssPerRoot MiB | 135 (131–138) | 27 (27–28) | -80% |
| ref | foreground peak.pssPerRoot MiB | 88 (84–91) | 20 (20–21) | -77% |
| ref | Stop +0s.rss MiB | 619 (572–645) | 295 (281–316) | -52% |
| ref | Stop +0s.pss MiB | 475 (429–502) | 256 (242–276) | -46% |
| ref | Stop +0s.rssPerRoot MiB | 619 (572–645) | 295 (281–316) | -52% |
| ref | Stop +0s.pssPerRoot MiB | 475 (429–502) | 256 (242–276) | -46% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 475 (429–502) | 256 (242–276) | -46% |
| ref | Stop +0s.boundary RSS MiB | 619 (572–645) | 295 (281–316) | -52% |
| ref | Stop +0s.store bytes | 6668288 (6402048–7172096) | 7413760 (7290880–7655424) | +11% |
| ref | Stop +0s.store WAL bytes | 6321485 (5405472–7378952) | 2303112 (2187752–2406112) | -64% |
| ref | Stop +0s.code bytes | 6893568 (6885376–6897664) | 7386453 (7380992–7393280) | +7% |
| ref | Stop +0s.code WAL bytes | 13977819 (13274672–14477712) | 2447312 (2393752–2488512) | -82% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 10014 (7582–14763) | 7511 (5690–10290) | -25% noise |
| ref | session.pushRecovery.p50 ms | 1413 (1124–1960) | 1261 (1222–1328) | -11% noise |
| ref | clone.idle CPU % | 0.6 (0.4–0.8) | 0.6 (0.4–0.9) | +7% noise |
| ref | clone.session CPU s | 212 (163–301) | 201 (142–293) | -5% noise |
| ref | clone.session CPU s/root | 212 (163–301) | 201 (142–293) | -5% noise |
| ref | res.cpuPerEdit | 11 (8.6–16) | 11 (7.5–15) | -5% noise |
| ref | cmd.impact.s | 0.3 (0.2–0.3) | 0.1 (0.0–0.3) | -56% noise |
| ref | res.impact.rss | 116 (96–135) | unknown |  |
| ref | store.longWrites | 1 (0–3) | 0.3 (0–1) | -67% noise |
| ref | store.longWrite.maxMs | 138 (0–414) | 91 (0–272) | -34% noise |
| ref | score | 87 (73–95) | 90 (80–95) | +4% noise |
| size-l | hook.preToolUse.p50 | 43 (40–46) | 185 (176–195) | +330% |
| size-l | hook.preToolUse.p95 | 73 (72–75) | 209 (195–233) | +186% |
| size-l | hook.preToolUse.p99 | 149 (126–187) | 227 (199–283) | +53% |
| size-l | hook.preToolUse.max | 168 (139–216) | 232 (199–296) | +38% noise |
| size-l | hook.postToolBatch.p50 | 67 (61–71) | 567 (537–607) | +752% |
| size-l | hook.postToolBatch.p95 | 173 (161–185) | 791 (711–904) | +358% |
| size-l | hook.postToolBatch.p99 | 190 (175–210) | 972 (890–1082) | +412% |
| size-l | hook.postToolBatch.max | 195 (178–219) | 1032 (950–1194) | +430% |
| size-l | hook.sessionStart.max | 166 (156–181) | 318 (310–325) | +92% |
| size-l | hook.stop.max | 242 (181–279) | 317 (238–458) | +31% noise |
| size-l | hook.overTimeout | 0 | 0 |  |
| size-l | cmd.status.p95 | 164 (129–196) | 97 (90–110) | -41% |
| size-l | cmd.statusJson.p95 | 159 (129–180) | 92 (88–95) | -42% |
| size-l | cmd.start.main | 347 (311–376) | 99 (81–134) | -72% |
| size-l | cmd.start.others.max | unknown | unknown |  |
| size-l | cmd.runAll.overhead | 1.3 (1.2–1.4) | 1.3 | +1% noise |
| size-l | cmd.runAll | 152 (142–171) | 158 (151–164) | +4% noise |
| size-l | cold.analysisSettle ms | 922 (115–1358) | 1193 (1188–1202) | +29% noise |
| size-l | session.pushFail.p50 | 1226 (1198–1246) | 1874 (1743–1951) | +53% |
| size-l | session.pushFail.missed | 0 | 0 |  |
| size-l | session.pushRecovery.missed | 0 | 0 |  |
| size-l | session.verdict.p50 | 1601 (1580–1625) | 3220 (3175–3272) | +101% |
| size-l | session.verdict.p95 | 3956 (3557–4687) | 5217 (5138–5336) | +32% |
| size-l | session.verdict.within60s | 100 | 100 | +0% noise |
| size-l | session.verdict.wrong | 0 | 0 |  |
| size-l | session.broad.verdict | 173 (146–207) | 139 (135–141) | -20% |
| size-l | notice.falseAlarm | 0 | 0 |  |
| size-l | notice.unnamed | 0 | 0 |  |
| size-l | notice.wrongTest | 0 | 0 |  |
| size-l | notice.wrongSession | 0 | 0 |  |
| size-l | cold.ready ms | 347 (312–376) | 99 (81–134) | -72% |
| size-l | cold.returned ms | 347 (312–376) | 99 (81–134) | -72% |
| size-l | cold.publication ms | 5740 (5002–7014) | 4939 (4205–6208) | -14% noise |
| size-l | cold.firstResult ms | 20833 (18628–24243) | 19724 (18658–21662) | -5% noise |
| size-l | cold.settled ms | 153153 (142102–172315) | 159105 (152332–165739) | +4% noise |
| size-l | cold.quiet ms | 155155 (144107–174316) | 161106 (154332–167740) | +4% noise |
| size-l | peak.rss MiB | 1218 (1202–1238) | 767 (764–772) | -37% |
| size-l | peak.pss MiB | 928 (911–947) | 539 (536–543) | -42% |
| size-l | peak.rssPerRoot MiB | 1218 (1202–1238) | 767 (764–772) | -37% |
| size-l | peak.pssPerRoot MiB | 928 (911–947) | 539 (536–543) | -42% |
| size-l | idle.rss MiB | 775 (704–862) | 368 (365–372) | -52% |
| size-l | idle.pss MiB | 632 (561–719) | 329 (326–332) | -48% |
| size-l | idle.rssPerRoot MiB | 775 (704–862) | 368 (365–372) | -52% |
| size-l | idle.pssPerRoot MiB | 632 (561–719) | 329 (326–332) | -48% |
| size-l | foreground peak.rss MiB | 235 (220–249) | 47 (46–47) | -80% |
| size-l | foreground peak.pss MiB | 187 (172–201) | 40 (39–40) | -79% |
| size-l | foreground peak.rssPerRoot MiB | 235 (220–249) | 47 (46–47) | -80% |
| size-l | foreground peak.pssPerRoot MiB | 187 (172–201) | 40 (39–40) | -79% |
| size-l | Stop +0s.rss MiB | 848 (823–884) | 449 (442–461) | -47% |
| size-l | Stop +0s.pss MiB | 703 (678–739) | 410 (402–421) | -42% |
| size-l | Stop +0s.rssPerRoot MiB | 848 (823–884) | 449 (442–461) | -47% |
| size-l | Stop +0s.pssPerRoot MiB | 703 (678–739) | 410 (402–421) | -42% |
| size-l | Stop +0s.observed children | 1 | 1 | +0% noise |
| size-l | Stop +0s.boundary PSS MiB | 703 (678–739) | 410 (402–421) | -42% |
| size-l | Stop +0s.boundary RSS MiB | 848 (823–884) | 449 (442–461) | -47% |
| size-l | Stop +0s.store bytes | 24571904 (24530944–24592384) | 25759744 (25731072–25784320) | +5% |
| size-l | Stop +0s.store WAL bytes | 9745205 (7564352–14065712) | 3779445 (16512–6151192) | -61% |
| size-l | Stop +0s.code bytes | 27235669 (27230208–27242496) | 28187307 (28164096–28200960) | +3% |
| size-l | Stop +0s.code WAL bytes | 31810552 (28749392–34995312) | 4010155 (0–6229472) | -87% |
| size-l | Stop +0s.lint bytes | unknown | 49152 |  |
| size-l | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-l | wait.p95 ms | 20786 (17708–23871) | 17945 (17590–18168) | -14% noise |
| size-l | session.pushRecovery.p50 ms | 1211 (1191–1237) | 1849 (1802–1893) | +53% |
| size-l | clone.idle CPU % | 0.5 (0.3–0.8) | 0.5 (0.5–0.6) | +7% noise |
| size-l | clone.session CPU s | 562 (479–658) | 480 (464–490) | -15% noise |
| size-l | clone.session CPU s/root | 562 (479–658) | 480 (464–490) | -15% noise |
| size-l | res.cpuPerEdit | 30 (25–35) | 25 (24–26) | -15% noise |
| size-l | cmd.impact.s | 0.6 (0.5–0.8) | 0.1 | -82% |
| size-l | res.impact.rss | 219 (202–232) | unknown |  |
| size-l | store.longWrites | 12 (11–13) | 1 (0–3) | -92% |
| size-l | store.longWrite.maxMs | 979 (897–1085) | 225 (0–674) | -77% |
| size-l | score | 66 (63–68) | 84 (76–88) | +27% |

## Diagnostics (not compared)

- ref@ts-529546820ab9-r1: {"lockFailures":0,"storeExecutionMs":989,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":9,"maxMs":9,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-529546820ab9-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":11436,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36340,"busyAttempts":0,"busyUs":0,"waitUs":37402,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":658419,"waitUs":61272,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":45114}
- ref@rust-529546820ab9-r2: {"windows":{"stop+0":{"main":{"commits":248,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":23395,"checkpointBusy":2,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":285,"committedChanges":36352,"busyAttempts":0,"busyUs":0,"waitUs":91024,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":658431,"waitUs":142228,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"results","root":"6d94d6fec848b26d","mode":"immediate","holdUs":272290,"changes":6401,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":272290}
- ref@ts-529546820ab9-r2: {"lockFailures":0,"storeExecutionMs":5670,"hookWriteWait":{"seen":true,"taken":53,"p95MaxMs":211,"maxMs":211,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-529546820ab9-r3: {"lockFailures":0,"storeExecutionMs":1035,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":1,"maxMs":1,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-529546820ab9-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528442,"busyAttempts":0,"busyUs":0,"waitUs":18438,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36340,"busyAttempts":0,"busyUs":0,"waitUs":39639,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658335,"waitUs":92987,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":43376}
- size-l@rust-529546820ab9-r1: {"windows":{"stop+0":{"main":{"commits":249,"committedChanges":2099491,"busyAttempts":0,"busyUs":0,"waitUs":18475,"checkpointBusy":7,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":447,"committedChanges":130054,"busyAttempts":0,"busyUs":0,"waitUs":87276,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":10,"committedChanges":2659601,"waitUs":217009,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":116329}
- size-l@ts-529546820ab9-r1: {"lockFailures":0,"storeExecutionMs":2566,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-529546820ab9-r2: {"lockFailures":0,"storeExecutionMs":3313,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":39,"maxMs":39,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-529546820ab9-r2: {"windows":{"stop+0":{"main":{"commits":250,"committedChanges":2099512,"busyAttempts":0,"busyUs":0,"waitUs":23001,"checkpointBusy":8,"holdsOver250ms":2,"writeHoldsOver250ms":2},"code":{"commits":449,"committedChanges":130063,"busyAttempts":0,"busyUs":0,"waitUs":564044,"checkpointBusy":6,"holdsOver250ms":1,"writeHoldsOver250ms":1},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":16,"committedChanges":2659631,"waitUs":682878,"holdsOver250ms":3,"recentHolds":{"main":[{"kind":"reconcile","root":"6d94d6fec848b26d","mode":"immediate","holdUs":307853,"changes":55946,"rollback":false},{"kind":"reconcile","root":"6d94d6fec848b26d","mode":"immediate","holdUs":301683,"changes":55984,"rollback":false}],"code":[{"kind":"reconcile","root":"6d94d6fec848b26d","mode":"immediate","holdUs":674186,"changes":96,"rollback":false}],"lint":[]},"maxHoldUs":674186}
- size-l@rust-529546820ab9-r3: {"windows":{"stop+0":{"main":{"commits":246,"committedChanges":2091489,"busyAttempts":0,"busyUs":0,"waitUs":9379,"checkpointBusy":5,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":448,"committedChanges":130059,"busyAttempts":0,"busyUs":0,"waitUs":91603,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":9,"committedChanges":2651604,"waitUs":194016,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":120973}
- size-l@ts-529546820ab9-r3: {"lockFailures":0,"storeExecutionMs":6346,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":7,"maxMs":7,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-529546820ab9-r1: {"lockFailures":0,"storeExecutionMs":14200,"hookWriteWait":{"seen":true,"taken":151,"p95MaxMs":1180,"maxMs":1180,"longWaitsMs":[1180]},"sqliteBusyUs":null}
