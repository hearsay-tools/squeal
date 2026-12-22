# Squeal paired benchmark (squeal-pair/1)

ts-af03e530a813 vs rust-af03e530a813 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1836/1914/2006. Installed: {"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS**

- size-l@ts-af03e530a813-r1 outside healthy limits: hook.preToolUse.p95 86 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 240 ms (healthy ≤ 80 ms); res.treeRss.max 1245 MiB (healthy ≤ 1200 MiB); store.longWrites 14 (healthy ≤ 0)
- size-l@rust-af03e530a813-r1 outside healthy limits: hook.preToolUse.p95 290 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1025 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.32 x (healthy ≤ 1.30 x); session.verdict.p50 3622 ms (healthy ≤ 3000 ms)
- size-l@rust-af03e530a813-r2 outside healthy limits: hook.preToolUse.p95 287 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1075 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.32 x (healthy ≤ 1.30 x); session.verdict.p50 3832 ms (healthy ≤ 3000 ms); session.broad.verdict 184 s (healthy ≤ 180 s)
- size-l@ts-af03e530a813-r2 outside healthy limits: hook.preToolUse.p95 84 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 255 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.38 x (healthy ≤ 1.30 x); store.longWrites 16 (healthy ≤ 0)
- size-l@ts-af03e530a813-r3 outside healthy limits: hook.postToolBatch.p95 215 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.32 x (healthy ≤ 1.30 x); res.treeRss.max 1239 MiB (healthy ≤ 1200 MiB); store.longWrites 15 (healthy ≤ 0)
- size-l@rust-af03e530a813-r3 outside healthy limits: hook.preToolUse.p95 294 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1119 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x); session.verdict.p50 3582 ms (healthy ≤ 3000 ms)
- wt-3@rust-af03e530a813-r1 outside healthy limits: hook.preToolUse.p95 195 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 489 ms (healthy ≤ 80 ms)
- wt-3@ts-af03e530a813-r1 outside healthy limits: hook.preToolUse.p95 135 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 179 ms (healthy ≤ 80 ms); store.longWrites 5 (healthy ≤ 0)
- wt-3@ts-af03e530a813-r2 outside healthy limits: hook.preToolUse.p95 105 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 142 ms (healthy ≤ 80 ms); store.longWrites 6 (healthy ≤ 0)
- wt-3@rust-af03e530a813-r2 outside healthy limits: hook.preToolUse.p95 304 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 535 ms (healthy ≤ 80 ms)
- wt-3@rust-af03e530a813-r3 outside healthy limits: hook.preToolUse.p95 225 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 660 ms (healthy ≤ 80 ms)
- wt-3@ts-af03e530a813-r3 outside healthy limits: hook.preToolUse.p95 115 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 177 ms (healthy ≤ 80 ms); store.longWrites 6 (healthy ≤ 0)
- load-50@ts-af03e530a813-r1 outside healthy limits: hook.preToolUse.p95 117 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 224 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.57 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- load-50@rust-af03e530a813-r1 outside healthy limits: hook.preToolUse.p95 134 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 424 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.41 x (healthy ≤ 1.30 x)
- load-50@rust-af03e530a813-r2 outside healthy limits: hook.preToolUse.p95 132 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 480 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.40 x (healthy ≤ 1.30 x)
- load-50@ts-af03e530a813-r2 outside healthy limits: hook.preToolUse.p95 129 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 219 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.58 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- load-50@ts-af03e530a813-r3 outside healthy limits: hook.preToolUse.p95 116 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 230 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.47 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- load-50@rust-af03e530a813-r3 outside healthy limits: hook.preToolUse.p95 139 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 471 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.40 x (healthy ≤ 1.30 x)

## Matched repetitions

| Cell | Metric | ts-af03e530a813 | rust-af03e530a813 | Δ% |
|---|---|---:|---:|---:|
| size-l | hook.preToolUse.p50 | 57 (54–59) | 256 (243–262) | +349% |
| size-l | hook.preToolUse.p95 | 83 (77–86) | 290 (287–294) | +252% |
| size-l | hook.preToolUse.p99 | 174 (164–187) | 300 (298–303) | +73% |
| size-l | hook.preToolUse.max | 196 (183–213) | 302 (299–306) | +54% |
| size-l | hook.postToolBatch.p50 | 84 (80–89) | 756 (724–776) | +798% |
| size-l | hook.postToolBatch.p95 | 237 (215–255) | 1073 (1025–1119) | +353% |
| size-l | hook.postToolBatch.p99 | 260 (243–274) | 1272 (1265–1283) | +390% |
| size-l | hook.postToolBatch.max | 265 (251–279) | 1335 (1327–1346) | +403% |
| size-l | hook.sessionStart.max | 230 (202–266) | 459 (401–538) | +100% |
| size-l | hook.stop.max | 244 (231–260) | 464 (352–617) | +90% |
| size-l | hook.overTimeout | 0 | 0 |  |
| size-l | cmd.status.p95 | 194 (178–221) | 154 (144–164) | -21% |
| size-l | cmd.statusJson.p95 | 194 (171–220) | 153 (145–162) | -21% |
| size-l | cmd.start.main | 430 (395–496) | 126 (82–150) | -71% |
| size-l | cmd.start.others.max | unknown | unknown |  |
| size-l | cmd.runAll.overhead | 1.3 (1.3–1.4) | 1.3 | -0% noise |
| size-l | cmd.runAll | 180 (173–190) | 183 (177–188) | +2% noise |
| size-l | cold.analysisSettle ms | 1333 (1311–1370) | 1246 (1216–1269) | -7% |
| size-l | session.pushFail.p50 | 1289 (1278–1295) | 2169 (2118–2269) | +68% |
| size-l | session.pushFail.missed | 0 | 0 |  |
| size-l | session.pushRecovery.missed | 0 | 0 |  |
| size-l | session.verdict.p50 | 2054 (1688–2253) | 3679 (3582–3832) | +79% |
| size-l | session.verdict.p95 | 4747 (4694–4781) | 6041 (5866–6309) | +27% |
| size-l | session.verdict.within60s | 100 | 100 | +0% noise |
| size-l | session.verdict.wrong | 0 | 0 |  |
| size-l | session.broad.verdict | 170 (168–174) | 175 (170–184) | +3% noise |
| size-l | notice.falseAlarm | 0 | 0 |  |
| size-l | notice.unnamed | 0 | 0 |  |
| size-l | notice.wrongTest | 0 | 0 |  |
| size-l | notice.wrongSession | 0 | 0 |  |
| size-l | cold.ready ms | 430 (395–496) | 127 (82–150) | -71% |
| size-l | cold.returned ms | 430 (395–496) | 127 (82–150) | -71% |
| size-l | cold.publication ms | 7740 (6604–8809) | 6481 (5823–6811) | -16% noise |
| size-l | cold.firstResult ms | 26107 (25027–27643) | 24761 (22740–25870) | -5% noise |
| size-l | cold.settled ms | 181805 (174949–192305) | 184426 (178547–188946) | +1% noise |
| size-l | cold.quiet ms | 183806 (176950–194306) | 186426 (180548–190946) | +1% noise |
| size-l | peak.rss MiB | 1227 (1197–1245) | 782 (773–791) | -36% |
| size-l | peak.pss MiB | 938 (908–956) | 554 (545–563) | -41% |
| size-l | peak.rssPerRoot MiB | 1227 (1197–1245) | 782 (773–791) | -36% |
| size-l | peak.pssPerRoot MiB | 938 (908–956) | 554 (545–563) | -41% |
| size-l | idle.rss MiB | 727 (689–759) | 377 (373–379) | -48% |
| size-l | idle.pss MiB | 585 (546–617) | 337 (333–340) | -42% |
| size-l | idle.rssPerRoot MiB | 727 (689–759) | 377 (373–379) | -48% |
| size-l | idle.pssPerRoot MiB | 585 (546–617) | 337 (333–340) | -42% |
| size-l | foreground peak.rss MiB | 228 (223–237) | 48 (47–48) | -79% |
| size-l | foreground peak.pss MiB | 182 (176–190) | 41 (40–42) | -77% |
| size-l | foreground peak.rssPerRoot MiB | 228 (223–237) | 48 (47–48) | -79% |
| size-l | foreground peak.pssPerRoot MiB | 182 (176–190) | 41 (40–42) | -77% |
| size-l | Stop +0s.rss MiB | 842 (833–847) | 452 (445–456) | -46% |
| size-l | Stop +0s.pss MiB | 697 (688–702) | 413 (405–417) | -41% |
| size-l | Stop +0s.rssPerRoot MiB | 842 (833–847) | 452 (445–456) | -46% |
| size-l | Stop +0s.pssPerRoot MiB | 697 (688–702) | 413 (405–417) | -41% |
| size-l | Stop +0s.observed children | 1 | 1 | +0% noise |
| size-l | Stop +0s.boundary PSS MiB | 697 (688–702) | 413 (405–417) | -41% |
| size-l | Stop +0s.boundary RSS MiB | 842 (833–847) | 452 (445–456) | -46% |
| size-l | Stop +0s.store bytes | 24576000 (24535040–24604672) | 25752917 (25739264–25763840) | +5% |
| size-l | Stop +0s.store WAL bytes | 7634392 (7609672–7650872) | 3839872 (28872–5772152) | -50% |
| size-l | Stop +0s.code bytes | 27235669 (27226112–27242496) | 28211883 (28196864–28237824) | +4% |
| size-l | Stop +0s.code WAL bytes | 41768592 (40186512–44269432) | 4099421 (0–6270672) | -90% |
| size-l | Stop +0s.lint bytes | unknown | 49152 |  |
| size-l | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-l | wait.p95 ms | 21185 (20921–21570) | 22258 (21528–22841) | +5% noise |
| size-l | session.pushRecovery.p50 ms | 1264 (1247–1283) | 2169 (2117–2210) | +72% |
| size-l | clone.idle CPU % | 0.7 (0.6–0.8) | 0.7 (0.6–0.7) | -8% noise |
| size-l | clone.session CPU s | 565 (560–573) | 612 (597–636) | +8% |
| size-l | clone.session CPU s/root | 565 (560–573) | 612 (597–636) | +8% |
| size-l | res.cpuPerEdit | 30 (29–30) | 32 (31–33) | +8% |
| size-l | cmd.impact.s | 0.7 (0.6–0.7) | 0.1 (0.1–0.2) | -79% |
| size-l | res.impact.rss | 216 (200–228) | 24 (21–27) | -89% |
| size-l | store.longWrites | 15 (14–16) | 0 | -100% |
| size-l | store.longWrite.maxMs | 1214 (1119–1307) | 0 | -100% |
| size-l | score | 65 (63–70) | 85 (84–86) | +31% |
| wt-3 | hook.preToolUse.p50 | 68 (58–72) | 117 (105–126) | +73% |
| wt-3 | hook.preToolUse.p95 | 118 (105–135) | 241 (195–304) | +104% |
| wt-3 | hook.preToolUse.p99 | 148 (115–175) | 339 (310–381) | +130% |
| wt-3 | hook.preToolUse.max | 156 (125–180) | 383 (321–439) | +145% |
| wt-3 | hook.postToolBatch.p50 | 90 (80–98) | 273 (256–287) | +204% |
| wt-3 | hook.postToolBatch.p95 | 166 (142–179) | 561 (489–660) | +238% |
| wt-3 | hook.postToolBatch.p99 | 193 (180–206) | 634 (592–683) | +228% |
| wt-3 | hook.postToolBatch.max | 210 (197–227) | 661 (625–687) | +214% |
| wt-3 | hook.sessionStart.max | 138 (122–152) | 182 (168–192) | +32% |
| wt-3 | hook.stop.max | 179 (156–195) | 267 (242–315) | +49% |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 216 (196–236) | 60 (54–66) | -72% |
| wt-3 | cmd.statusJson.p95 | 201 (172–219) | 56 (48–64) | -72% |
| wt-3 | cmd.start.main | 499 (409–566) | 95 (84–117) | -81% |
| wt-3 | cmd.start.others.max | 278 (236–307) | 64 (62–65) | -77% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 47 (46–47) | 48 (43–51) | +2% noise |
| wt-3 | cold.analysisSettle ms | 918 (152–1309) | 1096 (1080–1108) | +19% noise |
| wt-3 | session.pushFail.p50 | 1237 (1198–1262) | 1400 (1361–1428) | +13% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1578 (1520–1634) | 1263 (1116–1401) | -20% |
| wt-3 | session.verdict.p95 | 5169 (4590–5696) | 3979 (3291–4343) | -23% |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 134 (132–139) | 114 (103–123) | -15% |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 499 (409–566) | 96 (84–117) | -81% |
| wt-3 | cold.returned ms | 499 (409–566) | 96 (84–117) | -81% |
| wt-3 | cold.publication ms | 3144 (2807–3605) | 2604 (2003–3005) | -17% noise |
| wt-3 | cold.firstResult ms | 20654 (19833–21441) | 20592 (18461–21856) | -0% noise |
| wt-3 | cold.settled ms | 48343 (47155–49242) | 48862 (44521–51780) | +1% noise |
| wt-3 | cold.quiet ms | 50344 (49155–51242) | 50863 (46521–53780) | +1% noise |
| wt-3 | warm.ready ms | 279 (236–307) | 64 (62–65) | -77% |
| wt-3 | warm.returned ms | 279 (236–307) | 64 (62–65) | -77% |
| wt-3 | warm.publication ms | 1235 (1159–1274) | 3245 (2606–3679) | +163% |
| wt-3 | warm.firstResult ms | 1235 (1159–1274) | 3245 (2606–3679) | +163% |
| wt-3 | warm.settled ms | 3059 (2972–3177) | 4265 (3560–4675) | +39% |
| wt-3 | warm.quiet ms | 5080 (4979–5177) | 6331 (5625–6746) | +25% |
| wt-3 | peak.rss MiB | 1981 (1876–2133) | 1248 (1234–1271) | -37% |
| wt-3 | peak.pss MiB | 1306 (1275–1346) | 740 (738–743) | -43% |
| wt-3 | peak.rssPerRoot MiB | 660 (625–711) | 416 (411–424) | -37% |
| wt-3 | peak.pssPerRoot MiB | 435 (425–449) | 247 (246–248) | -43% |
| wt-3 | idle.rss MiB | 1446 (1411–1466) | 622 (621–624) | -57% |
| wt-3 | idle.pss MiB | 1081 (1047–1101) | 482 (481–484) | -55% |
| wt-3 | idle.rssPerRoot MiB | 482 (470–489) | 207 (207–208) | -57% |
| wt-3 | idle.pssPerRoot MiB | 360 (349–367) | 161 (160–161) | -55% |
| wt-3 | foreground peak.rss MiB | 427 (419–438) | 76 (75–78) | -82% |
| wt-3 | foreground peak.pss MiB | 274 (266–285) | 42 (41–44) | -85% |
| wt-3 | foreground peak.rssPerRoot MiB | 427 (419–438) | 76 (75–78) | -82% |
| wt-3 | foreground peak.pssPerRoot MiB | 274 (266–285) | 42 (41–44) | -85% |
| wt-3 | Stop +0s.rss MiB | 1582 (1546–1601) | 757 (747–771) | -52% |
| wt-3 | Stop +0s.pss MiB | 1204 (1169–1224) | 610 (600–624) | -49% |
| wt-3 | Stop +0s.rssPerRoot MiB | 527 (515–534) | 252 (249–257) | -52% |
| wt-3 | Stop +0s.pssPerRoot MiB | 401 (390–408) | 203 (200–208) | -49% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1204 (1169–1224) | 610 (600–624) | -49% |
| wt-3 | Stop +0s.boundary RSS MiB | 1582 (1546–1601) | 757 (747–771) | -52% |
| wt-3 | Stop +0s.store bytes | 16723968 (16695296–16744448) | 17268736 (17121280–17522688) | +3% |
| wt-3 | Stop +0s.store WAL bytes | 4814939 (2851072–8581992) | 2759059 (2690392–2822232) | -43% |
| wt-3 | Stop +0s.code bytes | 12634795 (12627968–12640256) | 13055317 (13049856–13066240) | +3% |
| wt-3 | Stop +0s.code WAL bytes | 25159499 (23459312–26833592) | 2811245 (2723352–2933472) | -89% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1326 (1289–1366) | 601 (587–623) | -55% |
| wt-3 | Stop +120s.pss MiB | 971 (939–1008) | 471 (459–492) | -51% |
| wt-3 | Stop +120s.rssPerRoot MiB | 442 (430–455) | 200 (196–208) | -55% |
| wt-3 | Stop +120s.pssPerRoot MiB | 324 (313–336) | 157 (153–164) | -51% |
| wt-3 | Stop +120s.observed children | 3 | 3.7 (3–4) | +22% noise |
| wt-3 | Stop +120s.boundary PSS MiB | 490 (476–506) | 214 (211–219) | -56% |
| wt-3 | Stop +120s.boundary RSS MiB | 706 (692–722) | 258 (255–263) | -63% |
| wt-3 | Stop +120s.store bytes | 17106261 (17096704–17121280) | 17489920 (17465344–17522688) | +2% |
| wt-3 | Stop +120s.store WAL bytes | 192299 (94792–358472) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12634795 (12627968–12640256) | 13055317 (13049856–13066240) | +3% |
| wt-3 | Stop +120s.code WAL bytes | 25159499 (23459312–26833592) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 691 (682–703) | 77 (76–78) | -89% |
| wt-3 | Stop +420s.pss MiB | 475 (466–487) | 74 (74–75) | -84% |
| wt-3 | Stop +420s.rssPerRoot MiB | 230 (227–234) | 26 (25–26) | -89% |
| wt-3 | Stop +420s.pssPerRoot MiB | 158 (155–162) | 25 | -84% |
| wt-3 | Stop +420s.observed children | 0 | 1.7 (1–2) |  |
| wt-3 | Stop +420s.boundary PSS MiB | 474 (467–485) | 74 (73–75) | -84% |
| wt-3 | Stop +420s.boundary RSS MiB | 690 (682–701) | 76 (75–77) | -89% |
| wt-3 | Stop +420s.store bytes | 17106261 (17096704–17121280) | 17489920 (17465344–17522688) | +2% |
| wt-3 | Stop +420s.store WAL bytes | 192299 (94792–358472) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12634795 (12627968–12640256) | 13055317 (13049856–13066240) | +3% |
| wt-3 | Stop +420s.code WAL bytes | 25159499 (23459312–26833592) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 30169 (28152–33976) | 23137 (21398–24552) | -23% |
| wt-3 | session.pushRecovery.p50 ms | 1207 (1168–1248) | 1445 (1398–1474) | +20% |
| wt-3 | clone.idle CPU % | 1.6 (1.3–1.8) | 1.8 (1.5–2.1) | +13% noise |
| wt-3 | clone.session CPU s | 594 (580–613) | 574 (528–608) | -3% noise |
| wt-3 | clone.session CPU s/root | 198 (193–204) | 191 (176–203) | -3% noise |
| wt-3 | res.cpuPerEdit | 10 (10–11) | 10 (9.3–11) | -3% noise |
| wt-3 | cmd.impact.s | 0.3 | 0.1 (0.0–0.1) | -82% |
| wt-3 | res.impact.rss | 122 (118–129) | unknown |  |
| wt-3 | store.longWrites | 5.7 (5–6) | 0 | -100% |
| wt-3 | store.longWrite.maxMs | 370 (350–394) | 0 | -100% |
| wt-3 | score | 75 | 91 (90–93) | +21% |
| load-50 | hook.preToolUse.p50 | 71 (68–74) | 114 (112–115) | +61% |
| load-50 | hook.preToolUse.p95 | 120 (116–129) | 135 (132–139) | +12% |
| load-50 | hook.preToolUse.p99 | 133 (122–142) | 138 (135–142) | +4% noise |
| load-50 | hook.preToolUse.max | 137 (123–148) | 139 (135–143) | +2% noise |
| load-50 | hook.postToolBatch.p50 | 91 (87–98) | 331 (322–336) | +262% |
| load-50 | hook.postToolBatch.p95 | 224 (219–230) | 458 (424–480) | +104% |
| load-50 | hook.postToolBatch.p99 | 250 (237–264) | 501 (433–540) | +100% |
| load-50 | hook.postToolBatch.max | 255 (239–272) | 510 (435–559) | +100% |
| load-50 | hook.sessionStart.max | 157 (141–170) | 197 (194–200) | +25% |
| load-50 | hook.stop.max | 188 (166–211) | 113 (98–126) | -40% |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 209 (194–226) | 59 (50–64) | -72% |
| load-50 | cmd.statusJson.p95 | 194 (187–200) | 57 (53–63) | -70% |
| load-50 | cmd.start.main | 512 (490–532) | 178 (116–292) | -65% |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.5 (1.5–1.6) | 1.4 | -9% |
| load-50 | cmd.runAll | 74 (72–76) | 69 (69–71) | -6% |
| load-50 | cold.analysisSettle ms | 561 (150–1336) | 1110 (1102–1120) | +98% noise |
| load-50 | session.pushFail.p50 | 1272 (1248–1307) | 1520 (1492–1560) | +19% |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 1632 (1614–1663) | 1867 (1639–2243) | +14% noise |
| load-50 | session.verdict.p95 | 5680 (5668–5693) | 5781 (5759–5817) | +2% |
| load-50 | session.verdict.within60s | 100 | 100 | +0% noise |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 129 (111–143) | 63 (59–65) | -51% |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 513 (490–532) | 178 (116–292) | -65% |
| load-50 | cold.returned ms | 513 (490–532) | 178 (116–292) | -65% |
| load-50 | cold.publication ms | 3816 (3405–4033) | 3577 (2834–4457) | -6% noise |
| load-50 | cold.firstResult ms | 32160 (30644–33681) | 29813 (28680–30494) | -7% |
| load-50 | cold.settled ms | 74633 (73200–76692) | 70674 (70024–71931) | -5% |
| load-50 | cold.quiet ms | 76633 (75200–78693) | 72675 (72025–73933) | -5% |
| load-50 | peak.rss MiB | 967 (961–971) | 638 (629–643) | -34% |
| load-50 | peak.pss MiB | 672 (667–679) | 413 (406–417) | -39% |
| load-50 | peak.rssPerRoot MiB | 967 (961–971) | 638 (629–643) | -34% |
| load-50 | peak.pssPerRoot MiB | 672 (667–679) | 413 (406–417) | -39% |
| load-50 | idle.rss MiB | 623 (558–698) | 235 (224–244) | -62% |
| load-50 | idle.pss MiB | 479 (414–555) | 195 (184–203) | -59% |
| load-50 | idle.rssPerRoot MiB | 623 (558–698) | 235 (224–244) | -62% |
| load-50 | idle.pssPerRoot MiB | 479 (414–555) | 195 (184–203) | -59% |
| load-50 | foreground peak.rss MiB | 141 (141–142) | 27 | -81% |
| load-50 | foreground peak.pss MiB | 94 (94–95) | 20 | -79% |
| load-50 | foreground peak.rssPerRoot MiB | 141 (141–142) | 27 | -81% |
| load-50 | foreground peak.pssPerRoot MiB | 94 (94–95) | 20 | -79% |
| load-50 | Stop +0s.rss MiB | 597 (562–637) | 302 (291–323) | -49% |
| load-50 | Stop +0s.pss MiB | 453 (418–491) | 262 (251–283) | -42% |
| load-50 | Stop +0s.rssPerRoot MiB | 597 (562–637) | 302 (291–323) | -49% |
| load-50 | Stop +0s.pssPerRoot MiB | 453 (418–491) | 262 (251–283) | -42% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% noise |
| load-50 | Stop +0s.boundary PSS MiB | 453 (418–491) | 262 (251–283) | -42% |
| load-50 | Stop +0s.boundary RSS MiB | 597 (562–637) | 302 (291–323) | -49% |
| load-50 | Stop +0s.store bytes | 7309995 (7184384–7544832) | 7319552 (7311360–7327744) | +0% noise |
| load-50 | Stop +0s.store WAL bytes | 5573019 (4663872–6200632) | 2439072 (2369032–2480272) | -56% |
| load-50 | Stop +0s.code bytes | 6897664 (6889472–6901760) | 7385088 (7372800–7401472) | +7% |
| load-50 | Stop +0s.code WAL bytes | 12252912 (8470752–14329392) | 2503619 (2472032–2537952) | -80% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 17943 (16086–19324) | 11120 (10717–11413) | -38% |
| load-50 | session.pushRecovery.p50 ms | 1231 (1222–1241) | 1511 (1484–1538) | +23% |
| load-50 | clone.idle CPU % | 0.5 (0.5–0.6) | 0.8 (0.8–0.9) | +59% |
| load-50 | clone.session CPU s | 208 (201–217) | 199 (191–205) | -4% noise |
| load-50 | clone.session CPU s/root | 208 (201–217) | 199 (191–205) | -4% noise |
| load-50 | res.cpuPerEdit | 11 | 10 (10–11) | -4% noise |
| load-50 | cmd.impact.s | 0.4 (0.4–0.5) | 0.1 | -86% |
| load-50 | res.impact.rss | 134 (125–141) | unknown |  |
| load-50 | store.longWrites | 1.7 (1–2) | 0 | -100% |
| load-50 | store.longWrite.maxMs | 288 (276–296) | 0 | -100% |
| load-50 | score | 80 | 90 | +13% |

## Diagnostics (not compared)

- size-l@ts-af03e530a813-r1: {"lockFailures":0,"storeExecutionMs":3546,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":36,"maxMs":36,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-af03e530a813-r1: {"windows":{"stop+0":{"main":{"commits":249,"committedChanges":2099323,"busyAttempts":0,"busyUs":0,"waitUs":17726,"checkpointBusy":7,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":448,"committedChanges":130061,"busyAttempts":0,"busyUs":0,"waitUs":84077,"checkpointBusy":5,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":14,"committedChanges":2659440,"waitUs":246920,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":165106}
- size-l@rust-af03e530a813-r2: {"windows":{"stop+0":{"main":{"commits":249,"committedChanges":2099512,"busyAttempts":0,"busyUs":0,"waitUs":19859,"checkpointBusy":6,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":447,"committedChanges":130056,"busyAttempts":0,"busyUs":0,"waitUs":87860,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":10,"committedChanges":2659624,"waitUs":255607,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":224069}
- size-l@ts-af03e530a813-r2: {"lockFailures":0,"storeExecutionMs":4062,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":37,"maxMs":37,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-af03e530a813-r3: {"lockFailures":0,"storeExecutionMs":3493,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":30,"maxMs":30,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-af03e530a813-r3: {"windows":{"stop+0":{"main":{"commits":250,"committedChanges":2099554,"busyAttempts":0,"busyUs":0,"waitUs":20332,"checkpointBusy":9,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":448,"committedChanges":130062,"busyAttempts":0,"busyUs":0,"waitUs":85140,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":12,"committedChanges":2659672,"waitUs":208879,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":203968}
- wt-3@rust-af03e530a813-r1: {"windows":{"stop+0":{"main":{"commits":709,"committedChanges":1583664,"busyAttempts":0,"busyUs":0,"waitUs":159270,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1083,"committedChanges":107002,"busyAttempts":0,"busyUs":0,"waitUs":402229,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":361,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1883,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":3,"committedChanges":1921295,"waitUs":855625,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":121865}
- wt-3@ts-af03e530a813-r1: {"lockFailures":0,"storeExecutionMs":3330,"hookWriteWait":{"seen":true,"taken":153,"p95MaxMs":17,"maxMs":17,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-af03e530a813-r2: {"lockFailures":0,"storeExecutionMs":3122,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":33,"maxMs":33,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-af03e530a813-r2: {"windows":{"stop+0":{"main":{"commits":706,"committedChanges":1583974,"busyAttempts":0,"busyUs":0,"waitUs":246786,"checkpointBusy":5,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1081,"committedChanges":106998,"busyAttempts":0,"busyUs":0,"waitUs":415945,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":410,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1188,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":6,"committedChanges":1921601,"waitUs":1024706,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":133245}
- wt-3@rust-af03e530a813-r3: {"windows":{"stop+0":{"main":{"commits":709,"committedChanges":1583895,"busyAttempts":0,"busyUs":0,"waitUs":407118,"checkpointBusy":4,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1082,"committedChanges":106998,"busyAttempts":0,"busyUs":0,"waitUs":406467,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":369,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":965,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":7,"committedChanges":1921522,"waitUs":1156275,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":143844}
- wt-3@ts-af03e530a813-r3: {"lockFailures":0,"storeExecutionMs":3246,"hookWriteWait":{"seen":true,"taken":151,"p95MaxMs":28,"maxMs":28,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-af03e530a813-r1: {"lockFailures":0,"storeExecutionMs":1592,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":6,"maxMs":6,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-af03e530a813-r1: {"windows":{"stop+0":{"main":{"commits":248,"committedChanges":528463,"busyAttempts":0,"busyUs":0,"waitUs":65357,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":125754,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":658364,"waitUs":271686,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":96699}
- load-50@rust-af03e530a813-r2: {"windows":{"stop+0":{"main":{"commits":251,"committedChanges":530444,"busyAttempts":0,"busyUs":0,"waitUs":72199,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":282,"committedChanges":36347,"busyAttempts":0,"busyUs":0,"waitUs":139163,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":660344,"waitUs":325496,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":87844}
- load-50@ts-af03e530a813-r2: {"lockFailures":0,"storeExecutionMs":1798,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":4,"maxMs":4,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-af03e530a813-r3: {"lockFailures":0,"storeExecutionMs":2100,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-af03e530a813-r3: {"windows":{"stop+0":{"main":{"commits":255,"committedChanges":532614,"busyAttempts":0,"busyUs":0,"waitUs":61724,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":164965,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":662515,"waitUs":264520,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":72003}
