# Squeal paired benchmark (squeal-pair/1)

ts-f5d84456cfeb vs rust-f5d84456cfeb · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1903/1919/1932. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@ts-f5d84456cfeb-r1 exit 1
- ref@ts-f5d84456cfeb-r1 outside healthy limits: hook.preToolUse.p95 115 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 137 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x)
- ref@rust-f5d84456cfeb-r1 outside healthy limits: hook.preToolUse.p95 136 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 316 ms (healthy ≤ 80 ms)
- ref@rust-f5d84456cfeb-r2 outside healthy limits: hook.preToolUse.p95 110 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 279 ms (healthy ≤ 80 ms)
- ref@ts-f5d84456cfeb-r2 outside healthy limits: hook.preToolUse.p95 90 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 134 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- ref@ts-f5d84456cfeb-r3 outside healthy limits: hook.preToolUse.p95 114 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 172 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.37 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- ref@rust-f5d84456cfeb-r3 outside healthy limits: hook.preToolUse.p95 129 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 369 ms (healthy ≤ 80 ms)
- size-l@rust-f5d84456cfeb-r1 outside healthy limits: hook.preToolUse.p95 369 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1390 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.39 x (healthy ≤ 1.30 x); session.verdict.p50 4002 ms (healthy ≤ 3000 ms); store.longWrites 1 (healthy ≤ 0)
- size-l@ts-f5d84456cfeb-r1 outside healthy limits: hook.postToolBatch.p95 187 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x); store.longWrites 17 (healthy ≤ 0)
- size-l@ts-f5d84456cfeb-r2 outside healthy limits: hook.postToolBatch.p95 180 ms (healthy ≤ 80 ms); res.treeRss.max 1238 MiB (healthy ≤ 1200 MiB); store.longWrites 15 (healthy ≤ 0)
- size-l@rust-f5d84456cfeb-r2 outside healthy limits: hook.preToolUse.p95 339 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1244 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x); session.verdict.p50 4181 ms (healthy ≤ 3000 ms)
- size-l@rust-f5d84456cfeb-r3 outside healthy limits: hook.preToolUse.p95 301 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1199 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.33 x (healthy ≤ 1.30 x); session.verdict.p50 3741 ms (healthy ≤ 3000 ms)
- size-l@ts-f5d84456cfeb-r3 outside healthy limits: hook.preToolUse.p95 91 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 239 ms (healthy ≤ 80 ms); res.treeRss.max 1225 MiB (healthy ≤ 1200 MiB); store.longWrites 16 (healthy ≤ 0)
- wt-3@ts-f5d84456cfeb-r1 outside healthy limits: hook.preToolUse.p95 93 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 122 ms (healthy ≤ 80 ms); store.longWrites 4 (healthy ≤ 0)
- wt-3@rust-f5d84456cfeb-r1 outside healthy limits: hook.preToolUse.p95 182 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 461 ms (healthy ≤ 80 ms)
- wt-3@rust-f5d84456cfeb-r2 outside healthy limits: hook.preToolUse.p95 153 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 511 ms (healthy ≤ 80 ms)
- wt-3@ts-f5d84456cfeb-r2 outside healthy limits: hook.preToolUse.p95 105 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 104 ms (healthy ≤ 80 ms); store.longWrites 4 (healthy ≤ 0)
- wt-3@ts-f5d84456cfeb-r3 outside healthy limits: hook.preToolUse.p95 101 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 108 ms (healthy ≤ 80 ms); store.longWrites 5 (healthy ≤ 0)
- wt-3@rust-f5d84456cfeb-r3 outside healthy limits: hook.preToolUse.p95 180 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 526 ms (healthy ≤ 80 ms)
- load-50@rust-f5d84456cfeb-r1 outside healthy limits: hook.preToolUse.p95 107 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 339 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x)
- load-50@ts-f5d84456cfeb-r1 outside healthy limits: hook.preToolUse.p95 97 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 177 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.55 x (healthy ≤ 1.30 x)
- load-50@ts-f5d84456cfeb-r2 outside healthy limits: hook.preToolUse.p95 91 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 172 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.57 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- load-50@rust-f5d84456cfeb-r2 outside healthy limits: hook.preToolUse.p95 102 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 337 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.33 x (healthy ≤ 1.30 x)
- load-50@rust-f5d84456cfeb-r3 outside healthy limits: hook.preToolUse.p95 106 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 356 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.37 x (healthy ≤ 1.30 x)
- load-50@ts-f5d84456cfeb-r3 outside healthy limits: hook.preToolUse.p95 106 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 193 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.46 x (healthy ≤ 1.30 x)
- stress@ts-f5d84456cfeb-r1: Error: lost daemon during idle
    at boundary (file:///home/user/bench/paired-sessions.mjs:173:58)
    at async sessions (file:///home/user/bench/paired-sessions.mjs:214:26)
    at async measure (file:///home/user/bench/paired-cell.mjs:130:17)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:198:5)
    at async file:///home/user/bench/run-cell.mjs:150:3; wrong or late broad 23; wt0: mismatched edit log; wrong or late broad 23; wt1: mismatched edit log; wrong or late broad 23; wt2: mismatched edit log; wrong or late broad 23; wt3: mismatched edit log; wrong or late broad 23; wt4: mismatched edit log; wrong or late broad 23; wt5: mismatched edit log; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@rust-f5d84456cfeb-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-f5d84456cfeb-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-f5d84456cfeb-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-f5d84456cfeb-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-f5d84456cfeb-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-f5d84456cfeb-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-f5d84456cfeb-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-f5d84456cfeb-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-f5d84456cfeb-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-f5d84456cfeb-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-f5d84456cfeb | rust-f5d84456cfeb | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 71 (63–79) | 98 (89–111) | +39% |
| ref | hook.preToolUse.p95 | 106 (90–115) | 125 (110–136) | +18% noise |
| ref | hook.preToolUse.p99 | 118 (102–130) | 128 (111–142) | +9% noise |
| ref | hook.preToolUse.max | 121 (105–134) | 129 (111–143) | +7% noise |
| ref | hook.postToolBatch.p50 | 90 (75–105) | 257 (227–289) | +186% |
| ref | hook.postToolBatch.p95 | 148 (134–172) | 321 (279–369) | +118% |
| ref | hook.postToolBatch.p99 | 155 (143–178) | 392 (354–412) | +153% |
| ref | hook.postToolBatch.max | 157 (146–180) | 416 (380–445) | +165% |
| ref | hook.sessionStart.max | 122 (118–129) | 158 (140–185) | +30% |
| ref | hook.stop.max | 135 (114–155) | 113 (95–127) | -16% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 230 (174–290) | 50 (45–52) | -78% |
| ref | cmd.statusJson.p95 | 216 (158–274) | 45 (43–48) | -79% |
| ref | cmd.start.main | 440 (399–513) | 106 (82–122) | -76% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.4 (1.3–1.4) | 1.3 | -6% |
| ref | cmd.runAll | 50 (49–52) | 47 (43–52) | -7% noise |
| ref | cold.analysisSettle ms | 562 (172–1332) | 1089 (1076–1097) | +94% noise |
| ref | session.pushFail.p50 | 1218 (1198–1249) | 1382 (1349–1418) | +13% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1573 (1535–1597) | 1575 (1447–1688) | +0% noise |
| ref | session.verdict.p95 | 4983 (4581–5769) | 3952 (3235–4614) | -21% noise |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 46 (45–49) | 44 (41–45) | -6% |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 440 (399–513) | 106 (82–123) | -76% |
| ref | cold.returned ms | 440 (399–513) | 106 (82–123) | -76% |
| ref | cold.publication ms | 3675 (2806–4811) | 2671 (2202–3605) | -27% noise |
| ref | cold.firstResult ms | 22376 (20642–24647) | 20329 (18855–23093) | -9% noise |
| ref | cold.settled ms | 50968 (49293–52524) | 47853 (44219–53576) | -6% noise |
| ref | cold.quiet ms | 52969 (51293–54527) | 49854 (46221–55577) | -6% noise |
| ref | peak.rss MiB | 974 (969–982) | 642 (621–657) | -34% |
| ref | peak.pss MiB | 635 (612–653) | 417 (398–429) | -34% |
| ref | peak.rssPerRoot MiB | 974 (969–982) | 642 (621–657) | -34% |
| ref | peak.pssPerRoot MiB | 635 (612–653) | 417 (398–429) | -34% |
| ref | idle.rss MiB | 579 (553–616) | 235 (223–241) | -59% |
| ref | idle.pss MiB | 436 (411–474) | 195 (183–202) | -55% |
| ref | idle.rssPerRoot MiB | 579 (553–616) | 235 (223–241) | -59% |
| ref | idle.pssPerRoot MiB | 436 (411–474) | 195 (183–202) | -55% |
| ref | foreground peak.rss MiB | 138 (134–143) | 28 | -80% |
| ref | foreground peak.pss MiB | 91 (87–96) | 20 (20–21) | -77% |
| ref | foreground peak.rssPerRoot MiB | 138 (134–143) | 28 | -80% |
| ref | foreground peak.pssPerRoot MiB | 91 (87–96) | 20 (20–21) | -77% |
| ref | Stop +0s.rss MiB | 650 (643–662) | 316 (285–333) | -51% |
| ref | Stop +0s.pss MiB | 506 (499–519) | 276 (246–294) | -45% |
| ref | Stop +0s.rssPerRoot MiB | 650 (643–662) | 316 (285–333) | -51% |
| ref | Stop +0s.pssPerRoot MiB | 506 (499–519) | 276 (246–294) | -45% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 506 (499–519) | 276 (246–294) | -45% |
| ref | Stop +0s.boundary RSS MiB | 650 (643–662) | 316 (285–333) | -51% |
| ref | Stop +0s.store bytes | 7169365 (7163904–7172096) | 7286784 (7278592–7294976) | +2% |
| ref | Stop +0s.store WAL bytes | 7135872 (4721552–8882752) | 2378645 (2224832–2533832) | -67% |
| ref | Stop +0s.code bytes | 6903125 (6893568–6914048) | 7391915 (7385088–7401472) | +7% |
| ref | Stop +0s.code WAL bytes | 13181285 (11210552–14181072) | 2433579 (2307232–2500872) | -82% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 9032 (8555–9979) | 7775 (6797–8303) | -14% |
| ref | session.pushRecovery.p50 ms | 1198 (1185–1219) | 1379 (1320–1433) | +15% |
| ref | clone.idle CPU % | 0.7 (0.7–0.8) | 0.7 (0.7–0.9) | +5% noise |
| ref | clone.session CPU s | 209 (200–225) | 198 (185–206) | -5% noise |
| ref | clone.session CPU s/root | 209 (200–225) | 198 (185–206) | -5% noise |
| ref | res.cpuPerEdit | 11 (11–12) | 10 (9.7–11) | -5% noise |
| ref | cmd.impact.s | 0.3 | 0.0 | -87% |
| ref | res.impact.rss | 142 (136–145) | unknown |  |
| ref | store.longWrites | 0.7 (0–1) | 0 | -100% noise |
| ref | store.longWrite.maxMs | 179 (0–269) | 0 | -100% noise |
| ref | score | 86 (83–93) | 93 | +8% noise |
| size-l | hook.preToolUse.p50 | 52 (50–55) | 296 (264–313) | +469% |
| size-l | hook.preToolUse.p95 | 79 (72–91) | 336 (301–369) | +325% |
| size-l | hook.preToolUse.p99 | 166 (157–183) | 348 (323–380) | +110% |
| size-l | hook.preToolUse.max | 188 (175–210) | 351 (328–382) | +87% |
| size-l | hook.postToolBatch.p50 | 84 (74–99) | 935 (864–981) | +1010% |
| size-l | hook.postToolBatch.p95 | 202 (180–239) | 1277 (1199–1390) | +532% |
| size-l | hook.postToolBatch.p99 | 214 (193–256) | 1368 (1323–1403) | +538% |
| size-l | hook.postToolBatch.max | 217 (195–257) | 1392 (1341–1430) | +542% |
| size-l | hook.sessionStart.max | 193 (166–210) | 547 (473–593) | +184% |
| size-l | hook.stop.max | 257 (195–303) | 459 (314–626) | +78% |
| size-l | hook.overTimeout | 0 | 0 |  |
| size-l | cmd.status.p95 | 198 (161–244) | 175 (157–185) | -12% noise |
| size-l | cmd.statusJson.p95 | 192 (158–240) | 169 (151–179) | -12% noise |
| size-l | cmd.start.main | 460 (391–504) | 148 (137–158) | -68% |
| size-l | cmd.start.others.max | unknown | unknown |  |
| size-l | cmd.runAll.overhead | 1.3 (1.2–1.3) | 1.4 (1.3–1.4) | +5% noise |
| size-l | cmd.runAll | 178 (170–183) | 187 (180–195) | +5% noise |
| size-l | cold.analysisSettle ms | 1347 (1303–1371) | 1272 (1244–1287) | -6% |
| size-l | session.pushFail.p50 | 1261 (1250–1268) | 2352 (2277–2429) | +87% |
| size-l | session.pushFail.missed | 0 | 0 |  |
| size-l | session.pushRecovery.missed | 0 | 0 |  |
| size-l | session.verdict.p50 | 1659 (1622–1708) | 3975 (3741–4181) | +140% |
| size-l | session.verdict.p95 | 4729 (4676–4807) | 6708 (6138–7067) | +42% |
| size-l | session.verdict.within60s | 100 | 100 | +0% noise |
| size-l | session.verdict.wrong | 0 | 0 |  |
| size-l | session.broad.verdict | 165 (158–175) | 172 (165–178) | +4% noise |
| size-l | notice.falseAlarm | 0 | 0 |  |
| size-l | notice.unnamed | 0 | 0 |  |
| size-l | notice.wrongTest | 0 | 0 |  |
| size-l | notice.wrongSession | 0 | 0 |  |
| size-l | cold.ready ms | 460 (391–504) | 148 (137–158) | -68% |
| size-l | cold.returned ms | 460 (391–504) | 148 (137–158) | -68% |
| size-l | cold.publication ms | 7615 (6632–8205) | 6541 (6009–7006) | -14% noise |
| size-l | cold.firstResult ms | 25130 (22914–26244) | 24460 (23252–26066) | -3% noise |
| size-l | cold.settled ms | 179636 (171899–184661) | 188119 (181636–196268) | +5% noise |
| size-l | cold.quiet ms | 181639 (173907–186661) | 190120 (183637–198268) | +5% noise |
| size-l | peak.rss MiB | 1214 (1180–1238) | 763 (757–770) | -37% |
| size-l | peak.pss MiB | 918 (871–947) | 536 (530–544) | -42% |
| size-l | peak.rssPerRoot MiB | 1214 (1180–1238) | 763 (757–770) | -37% |
| size-l | peak.pssPerRoot MiB | 918 (871–947) | 536 (530–544) | -42% |
| size-l | idle.rss MiB | 769 (718–823) | 375 (368–382) | -51% |
| size-l | idle.pss MiB | 626 (575–680) | 336 (328–343) | -46% |
| size-l | idle.rssPerRoot MiB | 769 (718–823) | 375 (368–382) | -51% |
| size-l | idle.pssPerRoot MiB | 626 (575–680) | 336 (328–343) | -46% |
| size-l | foreground peak.rss MiB | 229 (219–246) | 48 (47–49) | -79% |
| size-l | foreground peak.pss MiB | 181 (171–199) | 40 (39–41) | -78% |
| size-l | foreground peak.rssPerRoot MiB | 229 (219–246) | 48 (47–49) | -79% |
| size-l | foreground peak.pssPerRoot MiB | 181 (171–199) | 40 (39–41) | -78% |
| size-l | Stop +0s.rss MiB | 839 (824–868) | 457 (443–472) | -46% |
| size-l | Stop +0s.pss MiB | 695 (681–723) | 417 (403–432) | -40% |
| size-l | Stop +0s.rssPerRoot MiB | 839 (824–868) | 457 (443–472) | -46% |
| size-l | Stop +0s.pssPerRoot MiB | 695 (681–723) | 417 (403–432) | -40% |
| size-l | Stop +0s.observed children | 1 | 1 | +0% noise |
| size-l | Stop +0s.boundary PSS MiB | 697 (681–726) | 417 (403–432) | -40% |
| size-l | Stop +0s.boundary RSS MiB | 841 (824–871) | 457 (443–472) | -46% |
| size-l | Stop +0s.store bytes | 24809472 (24555520–25288704) | 25751552 (25743360–25759744) | +4% |
| size-l | Stop +0s.store WAL bytes | 7497059 (7321272–7584952) | 1792232 (16512–5318952) | -76% |
| size-l | Stop +0s.code bytes | 27260245 (27226112–27328512) | 28188672 (28172288–28200960) | +3% |
| size-l | Stop +0s.code WAL bytes | 38381952 (37265432–40544952) | 2005077 (0–6015232) | -95% |
| size-l | Stop +0s.lint bytes | unknown | 49152 |  |
| size-l | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-l | wait.p95 ms | 20683 (19959–21618) | 22463 (21198–23222) | +9% noise |
| size-l | session.pushRecovery.p50 ms | 1235 (1214–1269) | 2427 (2248–2631) | +96% |
| size-l | clone.idle CPU % | 0.7 (0.4–1.2) | 0.8 (0.7–0.9) | +20% noise |
| size-l | clone.session CPU s | 547 (524–578) | 618 (595–637) | +13% |
| size-l | clone.session CPU s/root | 547 (524–578) | 618 (595–637) | +13% |
| size-l | res.cpuPerEdit | 29 (28–30) | 33 (31–34) | +13% |
| size-l | cmd.impact.s | 0.7 (0.5–0.8) | 0.2 (0.1–0.2) | -76% |
| size-l | res.impact.rss | 217 (197–230) | 22 (17–25) | -90% |
| size-l | store.longWrites | 16 (15–17) | 0.3 (0–1) | -98% |
| size-l | store.longWrite.maxMs | 1250 (1101–1441) | 113 (0–340) | -91% |
| size-l | score | 68 (63–75) | 82 (76–86) | +20% |
| wt-3 | hook.preToolUse.p50 | 53 (51–57) | 99 (96–101) | +86% |
| wt-3 | hook.preToolUse.p95 | 100 (93–105) | 171 (153–182) | +72% |
| wt-3 | hook.preToolUse.p99 | 122 (107–145) | 246 (216–272) | +101% |
| wt-3 | hook.preToolUse.max | 141 (108–192) | 299 (259–375) | +112% |
| wt-3 | hook.postToolBatch.p50 | 68 (65–72) | 236 (233–238) | +249% |
| wt-3 | hook.postToolBatch.p95 | 111 (104–122) | 499 (461–526) | +348% |
| wt-3 | hook.postToolBatch.p99 | 128 (121–137) | 592 (542–628) | +361% |
| wt-3 | hook.postToolBatch.max | 136 (129–140) | 616 (558–650) | +352% |
| wt-3 | hook.sessionStart.max | 112 (102–122) | 168 (157–183) | +50% |
| wt-3 | hook.stop.max | 351 (112–481) | 167 (133–232) | -52% noise |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 150 (137–157) | 45 (42–49) | -70% |
| wt-3 | cmd.statusJson.p95 | 156 (138–180) | 45 (40–52) | -71% |
| wt-3 | cmd.start.main | 394 (372–422) | 83 (82–84) | -79% |
| wt-3 | cmd.start.others.max | 270 (217–301) | 63 (62–63) | -77% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 42 (39–44) | 40 (39–40) | -5% noise |
| wt-3 | cold.analysisSettle ms | 499 (123–1249) | 1070 (1065–1078) | +114% noise |
| wt-3 | session.pushFail.p50 | 1161 (1155–1165) | 1357 (1343–1366) | +17% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1482 (1473–1501) | 1101 (1072–1151) | -26% |
| wt-3 | session.verdict.p95 | 4529 (4496–4550) | 3734 (3708–3771) | -18% |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 121 (116–128) | 100 (98–103) | -17% |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 394 (372–422) | 83 (82–84) | -79% |
| wt-3 | cold.returned ms | 394 (372–422) | 83 (82–84) | -79% |
| wt-3 | cold.publication ms | 2469 (2203–2803) | 1872 (1612–2202) | -24% |
| wt-3 | cold.firstResult ms | 18228 (17228–19631) | 17066 (16700–17660) | -6% noise |
| wt-3 | cold.settled ms | 42678 (39842–45507) | 41011 (40374–41537) | -4% noise |
| wt-3 | cold.quiet ms | 44679 (41842–47507) | 43012 (42374–43537) | -4% noise |
| wt-3 | warm.ready ms | 270 (217–301) | 63 (62–63) | -77% |
| wt-3 | warm.returned ms | 270 (217–301) | 63 (62–63) | -77% |
| wt-3 | warm.publication ms | 1138 (1018–1223) | 2676 (2460–2959) | +135% |
| wt-3 | warm.firstResult ms | 1138 (1018–1223) | 2676 (2460–2959) | +135% |
| wt-3 | warm.settled ms | 2700 (2623–2742) | 3864 (3492–4567) | +43% |
| wt-3 | warm.quiet ms | 4938 (4840–5028) | 5909 (5532–6640) | +20% |
| wt-3 | peak.rss MiB | 1990 (1891–2133) | 1255 (1241–1274) | -37% |
| wt-3 | peak.pss MiB | 1332 (1271–1364) | 740 (732–747) | -44% |
| wt-3 | peak.rssPerRoot MiB | 663 (630–711) | 418 (414–425) | -37% |
| wt-3 | peak.pssPerRoot MiB | 444 (424–455) | 247 (244–249) | -44% |
| wt-3 | idle.rss MiB | 1532 (1502–1549) | 619 (612–623) | -60% |
| wt-3 | idle.pss MiB | 1168 (1138–1184) | 479 (472–483) | -59% |
| wt-3 | idle.rssPerRoot MiB | 511 (501–516) | 206 (204–208) | -60% |
| wt-3 | idle.pssPerRoot MiB | 389 (379–395) | 160 (157–161) | -59% |
| wt-3 | foreground peak.rss MiB | 410 (409–412) | 79 | -81% |
| wt-3 | foreground peak.pss MiB | 258 (256–259) | 44 (43–44) | -83% |
| wt-3 | foreground peak.rssPerRoot MiB | 410 (409–412) | 79 | -81% |
| wt-3 | foreground peak.pssPerRoot MiB | 258 (256–259) | 44 (43–44) | -83% |
| wt-3 | Stop +0s.rss MiB | 1565 (1543–1603) | 732 (702–762) | -53% |
| wt-3 | Stop +0s.pss MiB | 1186 (1165–1225) | 584 (554–614) | -51% |
| wt-3 | Stop +0s.rssPerRoot MiB | 522 (514–534) | 244 (234–254) | -53% |
| wt-3 | Stop +0s.pssPerRoot MiB | 395 (388–408) | 195 (185–205) | -51% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1186 (1165–1225) | 584 (554–614) | -51% |
| wt-3 | Stop +0s.boundary RSS MiB | 1565 (1543–1603) | 732 (702–762) | -53% |
| wt-3 | Stop +0s.store bytes | 16486400 (15966208–16752640) | 17158144 (17113088–17211392) | +4% |
| wt-3 | Stop +0s.store WAL bytes | 8859405 (8120552–9941592) | 2728845 (2673912–2772792) | -69% |
| wt-3 | Stop +0s.code bytes | 12637525 (12623872–12648448) | 13056683 (13053952–13062144) | +3% |
| wt-3 | Stop +0s.code WAL bytes | 27626005 (27274432–28069592) | 2653312 (2575032–2781032) | -90% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1257 (1246–1271) | 606 (598–619) | -52% |
| wt-3 | Stop +120s.pss MiB | 921 (905–938) | 474 (466–489) | -48% |
| wt-3 | Stop +120s.rssPerRoot MiB | 419 (415–424) | 202 (199–206) | -52% |
| wt-3 | Stop +120s.pssPerRoot MiB | 307 (302–313) | 158 (155–163) | -48% |
| wt-3 | Stop +120s.observed children | 3 | 3.3 (3–4) | +11% noise |
| wt-3 | Stop +120s.boundary PSS MiB | 500 (481–519) | 208 (203–216) | -59% |
| wt-3 | Stop +120s.boundary RSS MiB | 716 (697–735) | 252 (247–261) | -65% |
| wt-3 | Stop +120s.store bytes | 17147221 (17137664–17154048) | 17492651 (17465344–17522688) | +2% |
| wt-3 | Stop +120s.store WAL bytes | 97539 (24752–148352) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12637525 (12623872–12648448) | 13056683 (13053952–13062144) | +3% |
| wt-3 | Stop +120s.code WAL bytes | 27626005 (27274432–28069592) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 711 (692–731) | 77 (76–77) | -89% |
| wt-3 | Stop +420s.pss MiB | 495 (476–516) | 74 (74–75) | -85% |
| wt-3 | Stop +420s.rssPerRoot MiB | 237 (231–244) | 26 (25–26) | -89% |
| wt-3 | Stop +420s.pssPerRoot MiB | 165 (159–172) | 25 | -85% |
| wt-3 | Stop +420s.observed children | 0 | 2 (1–3) |  |
| wt-3 | Stop +420s.boundary PSS MiB | 496 (475–517) | 74 (74–75) | -85% |
| wt-3 | Stop +420s.boundary RSS MiB | 712 (691–733) | 76 (76–77) | -89% |
| wt-3 | Stop +420s.store bytes | 17147221 (17137664–17154048) | 17492651 (17465344–17522688) | +2% |
| wt-3 | Stop +420s.store WAL bytes | 97539 (24752–148352) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12637525 (12623872–12648448) | 13056683 (13053952–13062144) | +3% |
| wt-3 | Stop +420s.code WAL bytes | 27626005 (27274432–28069592) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 18185 (17560–18638) | 20898 (20699–21219) | +15% |
| wt-3 | session.pushRecovery.p50 ms | 1148 (1140–1161) | 1378 (1357–1392) | +20% |
| wt-3 | clone.idle CPU % | 1.4 (1.2–1.7) | 1.5 (1.3–1.7) | +9% noise |
| wt-3 | clone.session CPU s | 512 (498–533) | 512 (504–518) | -0% noise |
| wt-3 | clone.session CPU s/root | 171 (166–178) | 171 (168–173) | -0% noise |
| wt-3 | res.cpuPerEdit | 9.0 (8.7–9.4) | 9.0 (8.8–9.1) | -0% noise |
| wt-3 | cmd.impact.s | 0.2 | 0.0 (0.0–0.1) | -80% |
| wt-3 | res.impact.rss | 142 (139–144) | unknown |  |
| wt-3 | store.longWrites | 4.3 (4–5) | 0 | -100% |
| wt-3 | store.longWrite.maxMs | 322 (312–333) | 0 | -100% |
| wt-3 | score | 75 | 93 | +23% |
| load-50 | hook.preToolUse.p50 | 60 (55–66) | 88 (86–89) | +45% |
| load-50 | hook.preToolUse.p95 | 98 (91–106) | 105 (102–107) | +8% noise |
| load-50 | hook.preToolUse.p99 | 115 (99–140) | 108 (106–110) | -6% noise |
| load-50 | hook.preToolUse.max | 120 (101–150) | 109 (107–111) | -9% noise |
| load-50 | hook.postToolBatch.p50 | 77 (71–81) | 245 (226–258) | +220% |
| load-50 | hook.postToolBatch.p95 | 181 (172–193) | 344 (337–356) | +90% |
| load-50 | hook.postToolBatch.p99 | 193 (178–214) | 387 (381–393) | +100% |
| load-50 | hook.postToolBatch.max | 196 (179–217) | 400 (392–411) | +104% |
| load-50 | hook.sessionStart.max | 121 (108–142) | 143 (122–165) | +18% noise |
| load-50 | hook.stop.max | 118 (107–133) | 98 (84–105) | -17% |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 179 (165–206) | 42 (39–46) | -77% |
| load-50 | cmd.statusJson.p95 | 171 (147–211) | 40 (37–42) | -77% |
| load-50 | cmd.start.main | 452 (419–482) | 99 (87–114) | -78% |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.5 (1.5–1.6) | 1.3 (1.3–1.4) | -12% |
| load-50 | cmd.runAll | 62 (59–65) | 56 (55–59) | -9% noise |
| load-50 | cold.analysisSettle ms | 915 (141–1305) | 1095 (1079–1106) | +20% noise |
| load-50 | session.pushFail.p50 | 1212 (1193–1227) | 1346 (1327–1364) | +11% |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 1570 (1536–1596) | 1551 (1524–1575) | -1% noise |
| load-50 | session.verdict.p95 | 5119 (4567–5605) | 4163 (3513–4539) | -19% |
| load-50 | session.verdict.within60s | 100 | 100 | +0% noise |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 115 (111–118) | 50 (49–51) | -56% |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 452 (419–482) | 99 (87–114) | -78% |
| load-50 | cold.returned ms | 452 (419–482) | 99 (87–114) | -78% |
| load-50 | cold.publication ms | 2941 (2609–3407) | 2416 (2207–2637) | -18% noise |
| load-50 | cold.firstResult ms | 26796 (25265–28859) | 24094 (22715–26060) | -10% noise |
| load-50 | cold.settled ms | 63002 (60481–66092) | 57532 (55927–60147) | -9% |
| load-50 | cold.quiet ms | 65003 (62483–68092) | 59533 (57927–62148) | -8% |
| load-50 | peak.rss MiB | 974 (922–1026) | 639 (629–650) | -34% |
| load-50 | peak.pss MiB | 646 (620–667) | 412 (405–421) | -36% |
| load-50 | peak.rssPerRoot MiB | 974 (922–1026) | 639 (629–650) | -34% |
| load-50 | peak.pssPerRoot MiB | 646 (620–667) | 412 (405–421) | -36% |
| load-50 | idle.rss MiB | 607 (555–662) | 241 (240–241) | -60% |
| load-50 | idle.pss MiB | 463 (412–519) | 200 (200–201) | -57% |
| load-50 | idle.rssPerRoot MiB | 607 (555–662) | 241 (240–241) | -60% |
| load-50 | idle.pssPerRoot MiB | 463 (412–519) | 200 (200–201) | -57% |
| load-50 | foreground peak.rss MiB | 138 (136–139) | 29 (28–29) | -79% |
| load-50 | foreground peak.pss MiB | 91 (89–92) | 21 (21–22) | -77% |
| load-50 | foreground peak.rssPerRoot MiB | 138 (136–139) | 29 (28–29) | -79% |
| load-50 | foreground peak.pssPerRoot MiB | 91 (89–92) | 21 (21–22) | -77% |
| load-50 | Stop +0s.rss MiB | 630 (620–635) | 313 (294–325) | -50% |
| load-50 | Stop +0s.pss MiB | 485 (474–491) | 272 (254–284) | -44% |
| load-50 | Stop +0s.rssPerRoot MiB | 630 (620–635) | 313 (294–325) | -50% |
| load-50 | Stop +0s.pssPerRoot MiB | 485 (474–491) | 272 (254–284) | -44% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% noise |
| load-50 | Stop +0s.boundary PSS MiB | 485 (474–491) | 272 (254–284) | -44% |
| load-50 | Stop +0s.boundary RSS MiB | 630 (620–635) | 313 (294–325) | -50% |
| load-50 | Stop +0s.store bytes | 7177557 (7159808–7200768) | 7329109 (7307264–7344128) | +2% |
| load-50 | Stop +0s.store WAL bytes | 4937165 (4280712–5838072) | 2434952 (2422592–2443192) | -51% |
| load-50 | Stop +0s.code bytes | 6904491 (6901760–6909952) | 7387819 (7380992–7397376) | +7% |
| load-50 | Stop +0s.code WAL bytes | 14369219 (14152232–14477712) | 2502245 (2496752–2509112) | -83% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 16198 (15204–16743) | 8481 (7733–8857) | -48% |
| load-50 | session.pushRecovery.p50 ms | 1201 (1191–1211) | 1358 (1340–1381) | +13% |
| load-50 | clone.idle CPU % | 0.5 (0.4–0.7) | 0.5 (0.5–0.6) | +12% noise |
| load-50 | clone.session CPU s | 176 (170–180) | 158 (152–162) | -10% |
| load-50 | clone.session CPU s/root | 176 (170–180) | 158 (152–162) | -10% |
| load-50 | res.cpuPerEdit | 9.3 (8.9–9.5) | 8.3 (8.0–8.5) | -10% |
| load-50 | cmd.impact.s | 0.3 (0.2–0.3) | 0.0 (0.0–0.1) | -83% |
| load-50 | res.impact.rss | 148 (143–152) | unknown |  |
| load-50 | store.longWrites | 0.3 (0–1) | 0 | -100% noise |
| load-50 | store.longWrite.maxMs | 95 (0–285) | 0 | -100% noise |
| load-50 | score | 89 (83–93) | 90 | +1% noise |

## Diagnostics (not compared)

- ref@ts-f5d84456cfeb-r1: {"lockFailures":0,"storeExecutionMs":1240,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":1,"maxMs":1,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-f5d84456cfeb-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528507,"busyAttempts":0,"busyUs":0,"waitUs":23393,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36352,"busyAttempts":0,"busyUs":0,"waitUs":67205,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658411,"waitUs":131980,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":68392}
- ref@rust-f5d84456cfeb-r2: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528507,"busyAttempts":0,"busyUs":0,"waitUs":17312,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":44337,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658403,"waitUs":84173,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":61227}
- ref@ts-f5d84456cfeb-r2: {"lockFailures":0,"storeExecutionMs":1274,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":19,"maxMs":19,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-f5d84456cfeb-r3: {"lockFailures":0,"storeExecutionMs":1800,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-f5d84456cfeb-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528423,"busyAttempts":0,"busyUs":0,"waitUs":41013,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36352,"busyAttempts":0,"busyUs":0,"waitUs":75503,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658327,"waitUs":154889,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":72335}
- size-l@rust-f5d84456cfeb-r1: {"windows":{"stop+0":{"main":{"commits":245,"committedChanges":2091491,"busyAttempts":0,"busyUs":0,"waitUs":33569,"checkpointBusy":3,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":448,"committedChanges":130057,"busyAttempts":0,"busyUs":0,"waitUs":136036,"checkpointBusy":6,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":10,"committedChanges":2651603,"waitUs":322450,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"reconcile","root":"e468e7b314555e80","mode":"immediate","holdUs":340385,"changes":55869,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":340385}
- size-l@ts-f5d84456cfeb-r1: {"lockFailures":0,"storeExecutionMs":3623,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-f5d84456cfeb-r2: {"lockFailures":0,"storeExecutionMs":3290,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":7,"maxMs":7,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-f5d84456cfeb-r2: {"windows":{"stop+0":{"main":{"commits":248,"committedChanges":2099430,"busyAttempts":0,"busyUs":0,"waitUs":21074,"checkpointBusy":6,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":445,"committedChanges":130064,"busyAttempts":0,"busyUs":0,"waitUs":92612,"checkpointBusy":5,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":12,"committedChanges":2659549,"waitUs":235832,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":219227}
- size-l@rust-f5d84456cfeb-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":2091470,"busyAttempts":0,"busyUs":0,"waitUs":16929,"checkpointBusy":6,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":448,"committedChanges":130063,"busyAttempts":0,"busyUs":0,"waitUs":106221,"checkpointBusy":6,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":98,"busyAttempts":0,"busyUs":0,"waitUs":47,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":40,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":85,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":13,"committedChanges":2651688,"waitUs":255434,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":212728}
- size-l@ts-f5d84456cfeb-r3: {"lockFailures":0,"storeExecutionMs":3991,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":20,"maxMs":20,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-f5d84456cfeb-r1: {"lockFailures":0,"storeExecutionMs":2554,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":2,"maxMs":3,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-f5d84456cfeb-r1: {"windows":{"stop+0":{"main":{"commits":708,"committedChanges":1583590,"busyAttempts":0,"busyUs":0,"waitUs":147675,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1086,"committedChanges":107014,"busyAttempts":0,"busyUs":0,"waitUs":379594,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":542,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":769,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":1921230,"waitUs":862194,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":92007}
- wt-3@rust-f5d84456cfeb-r2: {"windows":{"stop+0":{"main":{"commits":705,"committedChanges":1583481,"busyAttempts":0,"busyUs":0,"waitUs":228021,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1072,"committedChanges":107006,"busyAttempts":0,"busyUs":0,"waitUs":400395,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":6475,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":738,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":1921113,"waitUs":964105,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":90219}
- wt-3@ts-f5d84456cfeb-r2: {"lockFailures":0,"storeExecutionMs":2529,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":12,"maxMs":12,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-f5d84456cfeb-r3: {"lockFailures":0,"storeExecutionMs":2306,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-f5d84456cfeb-r3: {"windows":{"stop+0":{"main":{"commits":708,"committedChanges":1584014,"busyAttempts":0,"busyUs":0,"waitUs":542861,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1082,"committedChanges":107006,"busyAttempts":0,"busyUs":0,"waitUs":503554,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":288,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":831,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":1921646,"waitUs":1356051,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":130635}
- load-50@rust-f5d84456cfeb-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528423,"busyAttempts":0,"busyUs":0,"waitUs":68322,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":99440,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658319,"waitUs":193072,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":45289}
- load-50@ts-f5d84456cfeb-r1: {"lockFailures":0,"storeExecutionMs":1329,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":7,"maxMs":7,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-f5d84456cfeb-r2: {"lockFailures":0,"storeExecutionMs":1325,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":4,"maxMs":4,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-f5d84456cfeb-r2: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528402,"busyAttempts":0,"busyUs":0,"waitUs":54461,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36340,"busyAttempts":0,"busyUs":0,"waitUs":120479,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658294,"waitUs":197607,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":58945}
- load-50@rust-f5d84456cfeb-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528339,"busyAttempts":0,"busyUs":0,"waitUs":74953,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36340,"busyAttempts":0,"busyUs":0,"waitUs":92693,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":658231,"waitUs":195155,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":56592}
- load-50@ts-f5d84456cfeb-r3: {"lockFailures":0,"storeExecutionMs":1099,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
