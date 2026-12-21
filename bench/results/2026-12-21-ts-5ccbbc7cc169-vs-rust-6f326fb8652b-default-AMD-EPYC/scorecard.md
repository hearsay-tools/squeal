# Squeal paired benchmark (squeal-pair/1)

ts-5ccbbc7cc169 vs rust-6f326fb8652b · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1721/1696/1710. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@ts-5ccbbc7cc169-r1 exit 1
- ref@ts-5ccbbc7cc169-r1 outside healthy limits: hook.preToolUse.p95 198 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 245 ms (healthy ≤ 80 ms); cmd.status.p95 321 ms (healthy ≤ 300 ms); cmd.statusJson.p95 309 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x); store.longWrites 3 (healthy ≤ 0)
- ref@rust-6f326fb8652b-r1 outside healthy limits: hook.preToolUse.p95 147 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 417 ms (healthy ≤ 80 ms)
- ref@rust-6f326fb8652b-r2 outside healthy limits: hook.preToolUse.p95 162 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 430 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x)
- ref@ts-5ccbbc7cc169-r2 outside healthy limits: hook.preToolUse.p95 106 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 155 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.45 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@ts-5ccbbc7cc169-r3 outside healthy limits: hook.preToolUse.p95 122 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 175 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x); store.longWrites 3 (healthy ≤ 0)
- ref@rust-6f326fb8652b-r3 outside healthy limits: hook.preToolUse.p95 154 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 500 ms (healthy ≤ 80 ms)
- wt-3@rust-6f326fb8652b-r1 outside healthy limits: hook.preToolUse.p95 338 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 755 ms (healthy ≤ 80 ms); store.longWrites 1 (healthy ≤ 0)
- wt-3@ts-5ccbbc7cc169-r1 outside healthy limits: hook.preToolUse.p95 170 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 239 ms (healthy ≤ 80 ms); cmd.status.p95 310 ms (healthy ≤ 300 ms); cmd.statusJson.p95 322 ms (healthy ≤ 300 ms); session.broad.verdict 194 s (healthy ≤ 180 s); store.longWrites 10 (healthy ≤ 0)
- wt-3@ts-5ccbbc7cc169-r2 outside healthy limits: hook.preToolUse.p95 219 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 245 ms (healthy ≤ 80 ms); cmd.status.p95 397 ms (healthy ≤ 300 ms); cmd.statusJson.p95 320 ms (healthy ≤ 300 ms); session.broad.verdict 188 s (healthy ≤ 180 s); store.longWrites 9 (healthy ≤ 0)
- wt-3@rust-6f326fb8652b-r2 outside healthy limits: hook.preToolUse.p95 365 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1042 ms (healthy ≤ 80 ms); session.broad.verdict 185 s (healthy ≤ 180 s)
- wt-3@rust-6f326fb8652b-r3 outside healthy limits: hook.preToolUse.p95 536 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1362 ms (healthy ≤ 80 ms); session.broad.verdict 184 s (healthy ≤ 180 s)
- wt-3@ts-5ccbbc7cc169-r3 outside healthy limits: hook.preToolUse.p95 246 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 343 ms (healthy ≤ 80 ms); cmd.status.p95 428 ms (healthy ≤ 300 ms); cmd.statusJson.p95 470 ms (healthy ≤ 300 ms); session.broad.verdict 199 s (healthy ≤ 180 s); store.longWrites 10 (healthy ≤ 0)
- stress@ts-5ccbbc7cc169-r1: Error: lost daemon during idle
    at boundary (file:///home/user/bench/paired-sessions.mjs:173:58)
    at async sessions (file:///home/user/bench/paired-sessions.mjs:214:26)
    at async measure (file:///home/user/bench/paired-cell.mjs:130:17)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:198:5)
    at async file:///home/user/bench/run-cell.mjs:150:3; wrong or late broad 23; wt0: mismatched edit log; wrong or late break 8; wrong or late broad 23; wt1: mismatched edit log; wrong or late broad 23; wt2: mismatched edit log; wrong or late broad 23; wt3: mismatched edit log; wrong or late break 3; wrong or late broad 23; wt4: mismatched edit log; wrong or late broad 23; wt5: mismatched edit log; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@rust-6f326fb8652b-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-6f326fb8652b-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-6f326fb8652b-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-6f326fb8652b-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-6f326fb8652b-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-6f326fb8652b-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-5ccbbc7cc169 | rust-6f326fb8652b | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 90 (73–107) | 134 (128–138) | +48% |
| ref | hook.preToolUse.p95 | 142 (106–198) | 154 (147–162) | +8% noise |
| ref | hook.preToolUse.p99 | 170 (109–250) | 160 (157–163) | -6% noise |
| ref | hook.preToolUse.max | 177 (109–262) | 162 (158–164) | -9% noise |
| ref | hook.postToolBatch.p50 | 131 (97–165) | 331 (304–353) | +153% |
| ref | hook.postToolBatch.p95 | 191 (155–245) | 449 (417–500) | +134% |
| ref | hook.postToolBatch.p99 | 208 (169–257) | 465 (434–525) | +124% |
| ref | hook.postToolBatch.max | 213 (174–261) | 468 (437–529) | +120% |
| ref | hook.sessionStart.max | 171 (167–177) | 210 (202–223) | +23% |
| ref | hook.stop.max | 225 (166–305) | 155 (133–178) | -31% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 259 (210–321) | 73 (65–82) | -72% |
| ref | cmd.statusJson.p95 | 248 (204–309) | 63 (60–67) | -75% |
| ref | cmd.start.main | 654 (572–722) | 152 (121–196) | -77% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.4 (1.4–1.5) | 1.3 (1.2–1.4) | -7% |
| ref | cmd.runAll | 58 (53–62) | 59 (57–61) | +0% noise |
| ref | cold.analysisSettle ms | 615 (163–1510) | 1118 (1109–1132) | +82% noise |
| ref | session.pushFail.p50 | 1274 (1235–1349) | 1502 (1486–1514) | +18% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1942 (1620–2529) | 1422 (1376–1462) | -27% |
| ref | session.verdict.p95 | 5611 (4657–6384) | 4462 (4300–4576) | -20% |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 59 (52–63) | 56 (55–56) | -5% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 654 (572–723) | 152 (121–196) | -77% |
| ref | cold.returned ms | 654 (572–723) | 152 (121–196) | -77% |
| ref | cold.publication ms | 5491 (3803–7454) | 4759 (3618–5849) | -13% noise |
| ref | cold.firstResult ms | 26885 (23249–30747) | 26155 (24172–28623) | -3% noise |
| ref | cold.settled ms | 59647 (53510–63099) | 59826 (58183–62568) | +0% noise |
| ref | cold.quiet ms | 61647 (55510–65099) | 61829 (60186–64568) | +0% noise |
| ref | peak.rss MiB | 954 (943–971) | 635 (620–647) | -33% |
| ref | peak.pss MiB | 644 (618–680) | 411 (397–423) | -36% |
| ref | peak.rssPerRoot MiB | 954 (943–971) | 635 (620–647) | -33% |
| ref | peak.pssPerRoot MiB | 644 (618–680) | 411 (397–423) | -36% |
| ref | idle.rss MiB | 585 (574–605) | 224 (212–243) | -62% |
| ref | idle.pss MiB | 442 (431–463) | 185 (172–203) | -58% |
| ref | idle.rssPerRoot MiB | 585 (574–605) | 224 (212–243) | -62% |
| ref | idle.pssPerRoot MiB | 442 (431–463) | 185 (172–203) | -58% |
| ref | foreground peak.rss MiB | 136 (131–140) | 28 | -79% |
| ref | foreground peak.pss MiB | 89 (84–93) | 21 | -77% |
| ref | foreground peak.rssPerRoot MiB | 136 (131–140) | 28 | -79% |
| ref | foreground peak.pssPerRoot MiB | 89 (84–93) | 21 | -77% |
| ref | Stop +0s.rss MiB | 613 (607–617) | 302 (285–319) | -51% |
| ref | Stop +0s.pss MiB | 470 (465–474) | 262 (246–280) | -44% |
| ref | Stop +0s.rssPerRoot MiB | 613 (607–617) | 302 (285–319) | -51% |
| ref | Stop +0s.pssPerRoot MiB | 470 (465–474) | 262 (246–280) | -44% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 470 (465–473) | 262 (246–280) | -44% |
| ref | Stop +0s.boundary RSS MiB | 612 (607–615) | 302 (285–319) | -51% |
| ref | Stop +0s.store bytes | 7024640 (6402048–7520256) | 7301803 (7274496–7331840) | +4% noise |
| ref | Stop +0s.store WAL bytes | 7023259 (5710352–8936312) | 2837339 (2327832–3122992) | -60% |
| ref | Stop +0s.code bytes | 6909952 (6901760–6914048) | 7386453 (7376896–7393280) | +7% |
| ref | Stop +0s.code WAL bytes | 9837219 (7354232–13867952) | 1556051 (902312–2381392) | -84% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 10924 (9322–12327) | 9239 (9083–9440) | -15% noise |
| ref | session.pushRecovery.p50 ms | 1285 (1214–1376) | 1488 (1472–1509) | +16% |
| ref | clone.idle CPU % | 0.5 (0.5–0.6) | 0.9 (0.9–1.1) | +74% |
| ref | clone.session CPU s | 257 (231–281) | 244 (242–248) | -5% noise |
| ref | clone.session CPU s/root | 257 (231–281) | 244 (242–248) | -5% noise |
| ref | res.cpuPerEdit | 14 (12–15) | 13 | -5% noise |
| ref | cmd.impact.s | 0.5 (0.4–0.7) | 0.1 | -87% |
| ref | res.impact.rss | 134 (124–143) | unknown |  |
| ref | store.longWrites | 2.7 (2–3) | 0 | -100% |
| ref | store.longWrite.maxMs | 450 (427–463) | 0 | -100% |
| ref | score | 80 (75–83) | 92 (90–93) | +15% |
| wt-3 | hook.preToolUse.p50 | 108 (87–137) | 199 (149–244) | +85% |
| wt-3 | hook.preToolUse.p95 | 212 (170–246) | 413 (338–536) | +95% |
| wt-3 | hook.preToolUse.p99 | 234 (187–263) | 614 (508–681) | +162% |
| wt-3 | hook.preToolUse.max | 240 (189–272) | 670 (533–819) | +179% |
| wt-3 | hook.postToolBatch.p50 | 157 (132–194) | 450 (340–548) | +186% |
| wt-3 | hook.postToolBatch.p95 | 275 (239–343) | 1053 (755–1362) | +282% |
| wt-3 | hook.postToolBatch.p99 | 333 (255–440) | 1343 (944–1613) | +303% |
| wt-3 | hook.postToolBatch.max | 356 (289–449) | 1478 (1178–1657) | +315% |
| wt-3 | hook.sessionStart.max | 227 (181–274) | 346 (270–411) | +53% noise |
| wt-3 | hook.stop.max | 288 (222–336) | 454 (400–518) | +58% |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 378 (310–428) | 117 (76–145) | -69% |
| wt-3 | cmd.statusJson.p95 | 370 (320–470) | 93 (68–111) | -75% |
| wt-3 | cmd.start.main | 712 (583–819) | 176 (121–237) | -75% |
| wt-3 | cmd.start.others.max | 446 (430–473) | 142 (132–159) | -68% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 69 (56–78) | 66 (55–80) | -4% noise |
| wt-3 | cold.analysisSettle ms | 1058 (163–1529) | 1168 (1122–1217) | +10% noise |
| wt-3 | session.pushFail.p50 | 1751 (1297–2554) | 1751 (1495–1979) | -0% noise |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1787 (1671–1949) | 1715 (1368–2231) | -4% noise |
| wt-3 | session.verdict.p95 | 7396 (6357–8935) | 5849 (4235–7445) | -21% noise |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 194 (188–199) | 182 (176–185) | -6% |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 712 (583–819) | 176 (121–237) | -75% |
| wt-3 | cold.returned ms | 712 (583–819) | 176 (121–237) | -75% |
| wt-3 | cold.publication ms | 6885 (4408–9023) | 5347 (3406–7827) | -22% noise |
| wt-3 | cold.firstResult ms | 32976 (25052–36989) | 29611 (23656–36651) | -10% noise |
| wt-3 | cold.settled ms | 70714 (57144–80739) | 67285 (56565–81236) | -5% noise |
| wt-3 | cold.quiet ms | 72718 (59145–82740) | 69956 (58566–85247) | -4% noise |
| wt-3 | warm.ready ms | 446 (430–473) | 142 (132–159) | -68% |
| wt-3 | warm.returned ms | 446 (430–473) | 142 (132–159) | -68% |
| wt-3 | warm.publication ms | 2242 (2041–2432) | 6969 (3756–10672) | +211% |
| wt-3 | warm.firstResult ms | 2242 (2041–2432) | 6969 (3756–10672) | +211% |
| wt-3 | warm.settled ms | 4657 (4343–5074) | 8480 (4760–12543) | +82% noise |
| wt-3 | warm.quiet ms | 9081 (8782–9504) | 12630 (6879–20746) | +39% noise |
| wt-3 | peak.rss MiB | 1937 (1897–2011) | 1257 (1229–1297) | -35% |
| wt-3 | peak.pss MiB | 1219 (1207–1238) | 731 (715–757) | -40% |
| wt-3 | peak.rssPerRoot MiB | 646 (632–670) | 419 (410–432) | -35% |
| wt-3 | peak.pssPerRoot MiB | 406 (402–413) | 244 (238–252) | -40% |
| wt-3 | idle.rss MiB | 1410 (1371–1463) | 600 (586–622) | -57% |
| wt-3 | idle.pss MiB | 1045 (1007–1098) | 460 (445–482) | -56% |
| wt-3 | idle.rssPerRoot MiB | 470 (457–488) | 200 (195–207) | -57% |
| wt-3 | idle.pssPerRoot MiB | 348 (336–366) | 153 (148–161) | -56% |
| wt-3 | foreground peak.rss MiB | 423 (421–426) | 82 (81–82) | -81% |
| wt-3 | foreground peak.pss MiB | 270 (268–273) | 48 (47–48) | -82% |
| wt-3 | foreground peak.rssPerRoot MiB | 423 (421–426) | 82 (81–82) | -81% |
| wt-3 | foreground peak.pssPerRoot MiB | 270 (268–273) | 48 (47–48) | -82% |
| wt-3 | Stop +0s.rss MiB | 1460 (1436–1508) | 695 (669–717) | -52% |
| wt-3 | Stop +0s.pss MiB | 1080 (1056–1127) | 547 (521–569) | -49% |
| wt-3 | Stop +0s.rssPerRoot MiB | 487 (479–503) | 232 (223–239) | -52% |
| wt-3 | Stop +0s.pssPerRoot MiB | 360 (352–376) | 182 (174–190) | -49% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1080 (1056–1128) | 547 (521–569) | -49% |
| wt-3 | Stop +0s.boundary RSS MiB | 1460 (1436–1508) | 695 (669–717) | -52% |
| wt-3 | Stop +0s.store bytes | 16706219 (16683008–16719872) | 17141760 (17092608–17166336) | +3% |
| wt-3 | Stop +0s.store WAL bytes | 9120339 (7893952–9900392) | 2649192 (2521472–2719232) | -71% |
| wt-3 | Stop +0s.code bytes | 12599296 (12595200–12603392) | 13082624 (13012992–13127680) | +4% |
| wt-3 | Stop +0s.code WAL bytes | 18969885 (14440632–25012552) | 2614859 (2533832–2682152) | -86% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1210 (1205–1216) | 524 (473–613) | -57% |
| wt-3 | Stop +120s.pss MiB | 869 (866–875) | 412 (373–479) | -53% |
| wt-3 | Stop +120s.rssPerRoot MiB | 403 (402–405) | 175 (158–204) | -57% |
| wt-3 | Stop +120s.pssPerRoot MiB | 290 (289–292) | 137 (124–160) | -53% |
| wt-3 | Stop +120s.observed children | 4 (3–5) | 4.7 (4–6) | +17% noise |
| wt-3 | Stop +120s.boundary PSS MiB | 512 (495–536) | 218 (215–220) | -57% |
| wt-3 | Stop +120s.boundary RSS MiB | 728 (711–752) | 262 (259–264) | -64% |
| wt-3 | Stop +120s.store bytes | 17070763 (17051648–17100800) | 17491285 (17473536–17518592) | +2% |
| wt-3 | Stop +120s.store WAL bytes | 193672 (168952–222512) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12617045 (12595200–12656640) | 13085355 (13021184–13127680) | +4% |
| wt-3 | Stop +120s.code WAL bytes | 18969885 (14440632–25012552) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 730 (712–754) | 77 (75–77) | -90% |
| wt-3 | Stop +420s.pss MiB | 514 (496–538) | 74 (73–75) | -86% |
| wt-3 | Stop +420s.rssPerRoot MiB | 243 (237–251) | 26 (25–26) | -90% |
| wt-3 | Stop +420s.pssPerRoot MiB | 171 (165–179) | 25 (24–25) | -86% |
| wt-3 | Stop +420s.observed children | 0.7 (0–1) | 3.7 (1–7) | +450% noise |
| wt-3 | Stop +420s.boundary PSS MiB | 512 (494–536) | 74 (73–75) | -86% |
| wt-3 | Stop +420s.boundary RSS MiB | 728 (711–753) | 76 (75–77) | -90% |
| wt-3 | Stop +420s.store bytes | 17070763 (17051648–17100800) | 17491285 (17473536–17518592) | +2% |
| wt-3 | Stop +420s.store WAL bytes | 193672 (168952–222512) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12617045 (12595200–12656640) | 13085355 (13021184–13127680) | +4% |
| wt-3 | Stop +420s.code WAL bytes | 18969885 (14440632–25012552) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 38072 (35959–40440) | 30537 (28485–31640) | -20% |
| wt-3 | session.pushRecovery.p50 ms | 1326 (1269–1423) | 2014 (1617–2656) | +52% |
| wt-3 | clone.idle CPU % | 2.4 (1.8–2.9) | 2.9 (2.2–4.1) | +22% noise |
| wt-3 | clone.session CPU s | 788 (751–837) | 742 (656–805) | -6% noise |
| wt-3 | clone.session CPU s/root | 263 (250–279) | 247 (219–268) | -6% noise |
| wt-3 | res.cpuPerEdit | 14 (13–15) | 13 (12–14) | -6% noise |
| wt-3 | cmd.impact.s | 0.6 (0.5–0.7) | 0.1 | -86% |
| wt-3 | res.impact.rss | 139 (128–144) | unknown |  |
| wt-3 | store.longWrites | 9.7 (9–10) | 0.3 (0–1) | -97% |
| wt-3 | store.longWrite.maxMs | 580 (560–615) | 88 (0–264) | -85% |
| wt-3 | score | 64 (63–66) | 85 (80–88) | +34% |

## Diagnostics (not compared)

- ref@ts-5ccbbc7cc169-r1: {"lockFailures":0,"storeExecutionMs":2613,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":19,"maxMs":19,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-6f326fb8652b-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528507,"busyAttempts":0,"busyUs":0,"waitUs":42054,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":272,"committedChanges":30233,"busyAttempts":0,"busyUs":0,"waitUs":60989,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":182,"busyAttempts":0,"busyUs":0,"waitUs":207,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":14,"committedChanges":6121,"busyAttempts":0,"busyUs":0,"waitUs":2031,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":144,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":3,"committedChanges":658594,"waitUs":128314,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":109847}
- ref@rust-6f326fb8652b-r2: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528507,"busyAttempts":0,"busyUs":0,"waitUs":32255,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":276,"committedChanges":31730,"busyAttempts":0,"busyUs":0,"waitUs":91229,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":182,"busyAttempts":0,"busyUs":0,"waitUs":87,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":8,"committedChanges":4620,"busyAttempts":0,"busyUs":0,"waitUs":248,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":128,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":658590,"waitUs":175769,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":109987}
- ref@ts-5ccbbc7cc169-r2: {"lockFailures":0,"storeExecutionMs":1801,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":24,"maxMs":24,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-5ccbbc7cc169-r3: {"lockFailures":0,"storeExecutionMs":2181,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":25,"maxMs":25,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-6f326fb8652b-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528423,"busyAttempts":0,"busyUs":0,"waitUs":47766,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":280,"committedChanges":32114,"busyAttempts":0,"busyUs":0,"waitUs":74511,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":5,"committedChanges":4234,"busyAttempts":0,"busyUs":0,"waitUs":125,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":3,"committedChanges":658322,"waitUs":172451,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":156215}
- wt-3@rust-6f326fb8652b-r1: {"windows":{"stop+0":{"main":{"commits":718,"committedChanges":1587576,"busyAttempts":0,"busyUs":0,"waitUs":558748,"checkpointBusy":10,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":1077,"committedChanges":106984,"busyAttempts":0,"busyUs":0,"waitUs":459816,"checkpointBusy":7,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":661,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1644,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":17,"committedChanges":1925183,"waitUs":1405579,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"reconcile","root":"15b6c2f4246f9347","mode":"immediate","holdUs":263834,"changes":13502,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":263834}
- wt-3@ts-5ccbbc7cc169-r1: {"lockFailures":0,"storeExecutionMs":6589,"hookWriteWait":{"seen":true,"taken":151,"p95MaxMs":30,"maxMs":30,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-5ccbbc7cc169-r2: {"lockFailures":0,"storeExecutionMs":7862,"hookWriteWait":{"seen":true,"taken":156,"p95MaxMs":37,"maxMs":37,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-6f326fb8652b-r2: {"windows":{"stop+0":{"main":{"commits":743,"committedChanges":1599997,"busyAttempts":0,"busyUs":0,"waitUs":1220654,"checkpointBusy":7,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1065,"committedChanges":106991,"busyAttempts":0,"busyUs":0,"waitUs":712361,"checkpointBusy":7,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1199,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":2652,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":14,"committedChanges":1937611,"waitUs":2728653,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":197890}
- wt-3@rust-6f326fb8652b-r3: {"windows":{"stop+0":{"main":{"commits":759,"committedChanges":1610961,"busyAttempts":0,"busyUs":0,"waitUs":2051706,"checkpointBusy":11,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1058,"committedChanges":107006,"busyAttempts":0,"busyUs":0,"waitUs":872562,"checkpointBusy":9,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":760,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":4057,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":20,"committedChanges":1948590,"waitUs":4059610,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":245907}
- wt-3@ts-5ccbbc7cc169-r3: {"lockFailures":0,"storeExecutionMs":9806,"hookWriteWait":{"seen":true,"taken":157,"p95MaxMs":33,"maxMs":33,"longWaitsMs":[]},"sqliteBusyUs":null}
