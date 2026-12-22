# Squeal paired benchmark (squeal-pair/1)

ts-14073f2a7746 vs rust-14073f2a7746 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1852/1847/1838. Installed: {"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS**

- size-l@ts-14073f2a7746-r1 outside healthy limits: hook.preToolUse.p95 80 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 206 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.47 x (healthy ≤ 1.30 x); store.longWrites 17 (healthy ≤ 0)
- size-l@rust-14073f2a7746-r1 outside healthy limits: hook.preToolUse.p95 356 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1322 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x); session.verdict.p50 4131 ms (healthy ≤ 3000 ms); session.broad.verdict 182 s (healthy ≤ 180 s)
- size-l@rust-14073f2a7746-r2 outside healthy limits: hook.preToolUse.p95 288 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 981 ms (healthy ≤ 80 ms); session.verdict.p50 3528 ms (healthy ≤ 3000 ms); session.broad.verdict 196 s (healthy ≤ 180 s)
- size-l@ts-14073f2a7746-r2 outside healthy limits: hook.preToolUse.p95 106 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 290 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.44 x (healthy ≤ 1.30 x); session.broad.verdict 189 s (healthy ≤ 180 s); store.longWrites 17 (healthy ≤ 0)
- size-l@ts-14073f2a7746-r3 outside healthy limits: hook.preToolUse.p95 108 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 256 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x); session.broad.verdict 183 s (healthy ≤ 180 s); res.treeRss.max 1252 MiB (healthy ≤ 1200 MiB); store.longWrites 15 (healthy ≤ 0)
- size-l@rust-14073f2a7746-r3 outside healthy limits: hook.preToolUse.p95 262 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 959 ms (healthy ≤ 80 ms); session.verdict.p50 3376 ms (healthy ≤ 3000 ms)
- wt-3@rust-14073f2a7746-r1 outside healthy limits: hook.preToolUse.p95 213 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 525 ms (healthy ≤ 80 ms)
- wt-3@ts-14073f2a7746-r1 outside healthy limits: hook.preToolUse.p95 98 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 148 ms (healthy ≤ 80 ms); store.longWrites 5 (healthy ≤ 0)
- wt-3@ts-14073f2a7746-r2 outside healthy limits: hook.preToolUse.p95 113 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 176 ms (healthy ≤ 80 ms); store.longWrites 6 (healthy ≤ 0)
- wt-3@rust-14073f2a7746-r2 outside healthy limits: hook.preToolUse.p95 286 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 621 ms (healthy ≤ 80 ms)
- wt-3@rust-14073f2a7746-r3 outside healthy limits: hook.preToolUse.p95 193 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 539 ms (healthy ≤ 80 ms); store.longWrites 1 (healthy ≤ 0)
- wt-3@ts-14073f2a7746-r3 outside healthy limits: hook.preToolUse.p95 100 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 125 ms (healthy ≤ 80 ms); store.longWrites 6 (healthy ≤ 0)
- load-50@ts-14073f2a7746-r1 outside healthy limits: hook.preToolUse.p95 99 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 186 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.51 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- load-50@rust-14073f2a7746-r1 outside healthy limits: hook.preToolUse.p95 135 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 468 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x)
- load-50@rust-14073f2a7746-r2 outside healthy limits: hook.preToolUse.p95 125 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 502 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.47 x (healthy ≤ 1.30 x)
- load-50@ts-14073f2a7746-r2 outside healthy limits: hook.preToolUse.p95 114 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 159 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.45 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- load-50@ts-14073f2a7746-r3 outside healthy limits: hook.preToolUse.p95 107 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 203 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.51 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- load-50@rust-14073f2a7746-r3 outside healthy limits: hook.preToolUse.p95 123 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 468 ms (healthy ≤ 80 ms)

## Matched repetitions

| Cell | Metric | ts-14073f2a7746 | rust-14073f2a7746 | Δ% |
|---|---|---:|---:|---:|
| size-l | hook.preToolUse.p50 | 64 (57–70) | 263 (233–301) | +314% |
| size-l | hook.preToolUse.p95 | 98 (80–108) | 302 (262–356) | +209% |
| size-l | hook.preToolUse.p99 | 200 (149–233) | 308 (268–360) | +54% |
| size-l | hook.preToolUse.max | 225 (167–264) | 309 (270–361) | +37% |
| size-l | hook.postToolBatch.p50 | 99 (83–113) | 789 (728–889) | +700% |
| size-l | hook.postToolBatch.p95 | 251 (206–290) | 1088 (959–1322) | +334% |
| size-l | hook.postToolBatch.p99 | 270 (227–312) | 1242 (1078–1506) | +361% |
| size-l | hook.postToolBatch.max | 276 (235–319) | 1286 (1117–1543) | +366% |
| size-l | hook.sessionStart.max | 246 (228–272) | 425 (366–504) | +73% |
| size-l | hook.stop.max | 297 (246–392) | 453 (331–520) | +52% noise |
| size-l | hook.overTimeout | 0 | 0 |  |
| size-l | cmd.status.p95 | 228 (206–241) | 144 (125–181) | -37% |
| size-l | cmd.statusJson.p95 | 234 (193–265) | 144 (124–178) | -38% |
| size-l | cmd.start.main | 547 (473–612) | 109 (82–134) | -80% |
| size-l | cmd.start.others.max | unknown | unknown |  |
| size-l | cmd.runAll.overhead | 1.4 (1.3–1.5) | 1.2 (1.2–1.4) | -11% noise |
| size-l | cmd.runAll | 212 (186–230) | 181 (166–200) | -15% noise |
| size-l | cold.analysisSettle ms | 2323 (1367–4093) | 1247 (1212–1312) | -46% |
| size-l | session.pushFail.p50 | 1330 (1267–1389) | 2168 (2066–2292) | +63% |
| size-l | session.pushFail.missed | 0 | 0 |  |
| size-l | session.pushRecovery.missed | 0 | 0 |  |
| size-l | session.verdict.p50 | 2285 (2245–2321) | 3678 (3376–4131) | +61% |
| size-l | session.verdict.p95 | 5143 (4665–5932) | 5974 (5620–6482) | +16% noise |
| size-l | session.verdict.within60s | 100 | 100 | +0% noise |
| size-l | session.verdict.wrong | 0 | 0 |  |
| size-l | session.broad.verdict | 179 (167–189) | 178 (154–196) | -1% noise |
| size-l | notice.falseAlarm | 0 | 0 |  |
| size-l | notice.unnamed | 0 | 0 |  |
| size-l | notice.wrongTest | 0 | 0 |  |
| size-l | notice.wrongSession | 0 | 0 |  |
| size-l | cold.ready ms | 547 (473–612) | 109 (82–134) | -80% |
| size-l | cold.returned ms | 547 (473–612) | 109 (82–134) | -80% |
| size-l | cold.publication ms | 10487 (8410–13016) | 5741 (5004–6408) | -45% |
| size-l | cold.firstResult ms | 31018 (26648–34256) | 23059 (20453–25274) | -26% |
| size-l | cold.settled ms | 214562 (187870–232119) | 182322 (167603–201262) | -15% noise |
| size-l | cold.quiet ms | 216567 (189870–234120) | 184323 (169606–203262) | -15% noise |
| size-l | peak.rss MiB | 1200 (1152–1252) | 772 (768–778) | -36% |
| size-l | peak.pss MiB | 911 (863–963) | 544 (541–550) | -40% |
| size-l | peak.rssPerRoot MiB | 1200 (1152–1252) | 772 (768–778) | -36% |
| size-l | peak.pssPerRoot MiB | 911 (863–963) | 544 (541–550) | -40% |
| size-l | idle.rss MiB | 752 (733–767) | 371 (369–375) | -51% |
| size-l | idle.pss MiB | 610 (590–624) | 332 (330–336) | -46% |
| size-l | idle.rssPerRoot MiB | 752 (733–767) | 371 (369–375) | -51% |
| size-l | idle.pssPerRoot MiB | 610 (590–624) | 332 (330–336) | -46% |
| size-l | foreground peak.rss MiB | 236 (219–248) | 48 (46–49) | -80% |
| size-l | foreground peak.pss MiB | 188 (171–200) | 41 (40–42) | -78% |
| size-l | foreground peak.rssPerRoot MiB | 236 (219–248) | 48 (46–49) | -80% |
| size-l | foreground peak.pssPerRoot MiB | 188 (171–200) | 41 (40–42) | -78% |
| size-l | Stop +0s.rss MiB | 841 (820–861) | 449 (438–454) | -47% |
| size-l | Stop +0s.pss MiB | 696 (675–716) | 409 (399–415) | -41% |
| size-l | Stop +0s.rssPerRoot MiB | 841 (820–861) | 449 (438–454) | -47% |
| size-l | Stop +0s.pssPerRoot MiB | 696 (675–716) | 409 (399–415) | -41% |
| size-l | Stop +0s.observed children | 1 | 1 | +0% noise |
| size-l | Stop +0s.boundary PSS MiB | 696 (675–716) | 409 (399–415) | -41% |
| size-l | Stop +0s.boundary RSS MiB | 841 (820–861) | 448 (438–454) | -47% |
| size-l | Stop +0s.store bytes | 24808107 (24526848–25276416) | 25763840 (25751552–25780224) | +4% |
| size-l | Stop +0s.store WAL bytes | 7576712 (7461352–7654992) | 3701165 (16512–5640312) | -51% |
| size-l | Stop +0s.code bytes | 27253419 (27226112–27299840) | 28205056 (28188672–28221440) | +3% |
| size-l | Stop +0s.code WAL bytes | 33472285 (29144912–41418392) | 4074701 (0–6130592) | -88% |
| size-l | Stop +0s.lint bytes | unknown | 49152 |  |
| size-l | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-l | wait.p95 ms | 22449 (20793–24018) | 22249 (19808–23830) | -1% noise |
| size-l | session.pushRecovery.p50 ms | 1308 (1239–1362) | 2137 (2028–2295) | +63% |
| size-l | clone.idle CPU % | 0.8 (0.6–1.0) | 0.8 (0.5–1.3) | +1% noise |
| size-l | clone.session CPU s | 597 (554–628) | 618 (541–665) | +3% noise |
| size-l | clone.session CPU s/root | 597 (554–628) | 618 (541–665) | +3% noise |
| size-l | res.cpuPerEdit | 31 (29–33) | 33 (28–35) | +3% noise |
| size-l | cmd.impact.s | 0.8 (0.7–0.9) | 0.2 (0.1–0.2) | -79% |
| size-l | res.impact.rss | 225 (221–233) | 21 (19–23) | -91% |
| size-l | store.longWrites | 16 (15–17) | 0 | -100% |
| size-l | store.longWrite.maxMs | 1199 (1179–1227) | 0 | -100% |
| size-l | score | 65 (58–70) | 86 (84–88) | +31% |
| wt-3 | hook.preToolUse.p50 | 63 (57–73) | 113 (99–126) | +81% |
| wt-3 | hook.preToolUse.p95 | 104 (98–113) | 231 (193–286) | +123% |
| wt-3 | hook.preToolUse.p99 | 136 (123–160) | 278 (237–352) | +104% |
| wt-3 | hook.preToolUse.max | 153 (137–182) | 296 (244–377) | +94% |
| wt-3 | hook.postToolBatch.p50 | 84 (73–101) | 271 (251–312) | +223% |
| wt-3 | hook.postToolBatch.p95 | 150 (125–176) | 561 (525–621) | +275% |
| wt-3 | hook.postToolBatch.p99 | 175 (128–221) | 713 (613–780) | +308% |
| wt-3 | hook.postToolBatch.max | 200 (128–292) | 768 (622–901) | +284% |
| wt-3 | hook.sessionStart.max | 141 (112–159) | 172 (149–187) | +22% noise |
| wt-3 | hook.stop.max | 134 (125–150) | 222 (182–260) | +67% |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 194 (169–225) | 57 (47–70) | -71% |
| wt-3 | cmd.statusJson.p95 | 184 (164–217) | 53 (50–56) | -71% |
| wt-3 | cmd.start.main | 440 (380–512) | 122 (83–186) | -72% |
| wt-3 | cmd.start.others.max | 310 (290–322) | 63 (59–65) | -80% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 45 (40–50) | 42 (41–43) | -7% noise |
| wt-3 | cold.analysisSettle ms | 915 (114–1337) | 1074 (1062–1084) | +17% noise |
| wt-3 | session.pushFail.p50 | 1206 (1168–1249) | 1406 (1363–1456) | +17% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1542 (1505–1613) | 1264 (1154–1400) | -18% |
| wt-3 | session.verdict.p95 | 5118 (4554–6236) | 3760 (3238–4650) | -27% noise |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 135 (133–139) | 119 (107–131) | -12% |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 440 (380–513) | 122 (83–186) | -72% |
| wt-3 | cold.returned ms | 440 (380–513) | 122 (83–186) | -72% |
| wt-3 | cold.publication ms | 2670 (2404–3004) | 2072 (1805–2405) | -22% noise |
| wt-3 | cold.firstResult ms | 19367 (17622–21246) | 17979 (17644–18446) | -7% noise |
| wt-3 | cold.settled ms | 46559 (40733–51695) | 43017 (41655–43740) | -8% noise |
| wt-3 | cold.quiet ms | 48566 (42734–53705) | 45017 (43656–45740) | -7% noise |
| wt-3 | warm.ready ms | 310 (290–322) | 63 (59–65) | -80% |
| wt-3 | warm.returned ms | 310 (290–322) | 63 (59–65) | -80% |
| wt-3 | warm.publication ms | 1318 (1112–1521) | 2623 (2263–3177) | +99% |
| wt-3 | warm.firstResult ms | 1318 (1112–1521) | 2623 (2263–3177) | +99% |
| wt-3 | warm.settled ms | 3039 (2707–3223) | 3836 (3456–4595) | +26% |
| wt-3 | warm.quiet ms | 5832 (4921–7347) | 5900 (5518–6660) | +1% noise |
| wt-3 | peak.rss MiB | 1904 (1890–1917) | 1293 (1245–1357) | -32% |
| wt-3 | peak.pss MiB | 1305 (1280–1342) | 751 (727–778) | -42% |
| wt-3 | peak.rssPerRoot MiB | 635 (630–639) | 431 (415–452) | -32% |
| wt-3 | peak.pssPerRoot MiB | 435 (427–447) | 250 (242–259) | -42% |
| wt-3 | idle.rss MiB | 1479 (1429–1517) | 620 (610–626) | -58% |
| wt-3 | idle.pss MiB | 1114 (1064–1153) | 480 (470–486) | -57% |
| wt-3 | idle.rssPerRoot MiB | 493 (476–506) | 207 (203–209) | -58% |
| wt-3 | idle.pssPerRoot MiB | 371 (355–384) | 160 (157–162) | -57% |
| wt-3 | foreground peak.rss MiB | 417 (413–425) | 76 (75–77) | -82% |
| wt-3 | foreground peak.pss MiB | 264 (260–272) | 43 (42–43) | -84% |
| wt-3 | foreground peak.rssPerRoot MiB | 417 (413–425) | 76 (75–77) | -82% |
| wt-3 | foreground peak.pssPerRoot MiB | 264 (260–272) | 43 (42–43) | -84% |
| wt-3 | Stop +0s.rss MiB | 1578 (1495–1660) | 721 (677–769) | -54% |
| wt-3 | Stop +0s.pss MiB | 1200 (1117–1282) | 574 (529–621) | -52% |
| wt-3 | Stop +0s.rssPerRoot MiB | 526 (498–553) | 240 (226–256) | -54% |
| wt-3 | Stop +0s.pssPerRoot MiB | 400 (372–427) | 191 (176–207) | -52% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1200 (1117–1282) | 574 (529–621) | -52% |
| wt-3 | Stop +0s.boundary RSS MiB | 1578 (1495–1660) | 721 (677–769) | -54% |
| wt-3 | Stop +0s.store bytes | 16827733 (16318464–17088512) | 17369771 (17121280–17502208) | +3% |
| wt-3 | Stop +0s.store WAL bytes | 7845885 (5945192–9933352) | 1851285 (32992–2772792) | -76% |
| wt-3 | Stop +0s.code bytes | 12621141 (12595200–12644352) | 13048491 (12996608–13094912) | +3% |
| wt-3 | Stop +0s.code WAL bytes | 28285205 (26343312–30623992) | 2653312 (2570912–2715112) | -91% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1306 (1242–1348) | 616 (588–655) | -53% |
| wt-3 | Stop +120s.pss MiB | 954 (899–984) | 484 (458–518) | -49% |
| wt-3 | Stop +120s.rssPerRoot MiB | 435 (414–449) | 205 (196–218) | -53% |
| wt-3 | Stop +120s.pssPerRoot MiB | 318 (300–328) | 161 (153–173) | -49% |
| wt-3 | Stop +120s.observed children | 3.3 (3–4) | 3.3 (3–4) | +0% noise |
| wt-3 | Stop +120s.boundary PSS MiB | 489 (480–494) | 222 (212–240) | -55% |
| wt-3 | Stop +120s.boundary RSS MiB | 705 (696–710) | 266 (256–285) | -62% |
| wt-3 | Stop +120s.store bytes | 17072128 (17051648–17088512) | 17480363 (17453056–17502208) | +2% |
| wt-3 | Stop +120s.store WAL bytes | 226632 (103032–288432) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12621141 (12595200–12644352) | 13051221 (13004800–13094912) | +3% |
| wt-3 | Stop +120s.code WAL bytes | 28285205 (26343312–30623992) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 690 (682–697) | 76 (75–77) | -89% |
| wt-3 | Stop +420s.pss MiB | 474 (466–481) | 74 (73–75) | -84% |
| wt-3 | Stop +420s.rssPerRoot MiB | 230 (227–232) | 25 (25–26) | -89% |
| wt-3 | Stop +420s.pssPerRoot MiB | 158 (155–160) | 25 (24–25) | -84% |
| wt-3 | Stop +420s.observed children | 0.3 (0–1) | 0.3 (0–1) | +0% noise |
| wt-3 | Stop +420s.boundary PSS MiB | 474 (465–482) | 74 (73–75) | -84% |
| wt-3 | Stop +420s.boundary RSS MiB | 690 (681–697) | 76 (75–77) | -89% |
| wt-3 | Stop +420s.store bytes | 17072128 (17051648–17088512) | 17480363 (17453056–17502208) | +2% |
| wt-3 | Stop +420s.store WAL bytes | 226632 (103032–288432) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12621141 (12595200–12644352) | 13051221 (13004800–13094912) | +3% |
| wt-3 | Stop +420s.code WAL bytes | 28285205 (26343312–30623992) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 26190 (19423–34444) | 24176 (22171–26090) | -8% noise |
| wt-3 | session.pushRecovery.p50 ms | 1185 (1166–1219) | 1424 (1378–1489) | +20% |
| wt-3 | clone.idle CPU % | 1.8 (1.5–2.1) | 1.6 (1.3–2.0) | -11% noise |
| wt-3 | clone.session CPU s | 569 (541–619) | 572 (534–598) | +0% noise |
| wt-3 | clone.session CPU s/root | 190 (180–206) | 191 (178–199) | +0% noise |
| wt-3 | res.cpuPerEdit | 10.0 (9.5–11) | 10 (9.4–10) | +0% noise |
| wt-3 | cmd.impact.s | 0.3 (0.2–0.3) | 0.0 (0.0–0.1) | -82% |
| wt-3 | res.impact.rss | 126 (121–135) | unknown |  |
| wt-3 | store.longWrites | 5.7 (5–6) | 0.3 (0–1) | -94% |
| wt-3 | store.longWrite.maxMs | 383 (372–396) | 121 (0–362) | -68% |
| wt-3 | score | 75 | 88 (83–90) | +17% |
| load-50 | hook.preToolUse.p50 | 70 (62–79) | 111 (107–115) | +57% |
| load-50 | hook.preToolUse.p95 | 107 (99–114) | 128 (123–135) | +20% |
| load-50 | hook.preToolUse.p99 | 127 (118–135) | 133 (127–144) | +4% noise |
| load-50 | hook.preToolUse.max | 132 (122–142) | 134 (127–146) | +1% noise |
| load-50 | hook.postToolBatch.p50 | 91 (83–108) | 315 (306–331) | +245% |
| load-50 | hook.postToolBatch.p95 | 182 (159–203) | 480 (468–502) | +163% |
| load-50 | hook.postToolBatch.p99 | 210 (187–227) | 525 (495–543) | +150% |
| load-50 | hook.postToolBatch.max | 218 (196–234) | 538 (501–561) | +146% |
| load-50 | hook.sessionStart.max | 153 (138–166) | 190 (181–197) | +24% |
| load-50 | hook.stop.max | 187 (178–199) | 131 (124–139) | -30% |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 202 | 56 (49–66) | -72% |
| load-50 | cmd.statusJson.p95 | 196 (190–200) | 56 (54–57) | -71% |
| load-50 | cmd.start.main | 562 (473–623) | 104 (85–140) | -82% |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.5 | 1.4 (1.3–1.5) | -9% noise |
| load-50 | cmd.runAll | 69 (66–71) | 66 (58–72) | -4% noise |
| load-50 | cold.analysisSettle ms | 168 (159–180) | 1120 (1099–1160) | +567% |
| load-50 | session.pushFail.p50 | 1253 (1221–1282) | 1508 (1493–1528) | +20% |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 1810 (1611–2182) | 1895 (1730–2203) | +5% noise |
| load-50 | session.verdict.p95 | 6014 (5587–6732) | 5708 (5667–5782) | -5% noise |
| load-50 | session.verdict.within60s | 100 | 100 | +0% noise |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 120 (109–139) | 66 (64–67) | -46% |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 562 (473–623) | 104 (85–140) | -82% |
| load-50 | cold.returned ms | 562 (473–623) | 104 (85–140) | -81% |
| load-50 | cold.publication ms | 3673 (3006–4204) | 3275 (2206–4009) | -11% noise |
| load-50 | cold.firstResult ms | 30406 (28685–32073) | 28171 (23731–31009) | -7% noise |
| load-50 | cold.settled ms | 69782 (66696–72140) | 67644 (59074–73307) | -3% noise |
| load-50 | cold.quiet ms | 71782 (68697–74142) | 69645 (61075–75308) | -3% noise |
| load-50 | peak.rss MiB | 946 (915–980) | 629 (611–640) | -34% |
| load-50 | peak.pss MiB | 647 (613–677) | 404 (388–413) | -38% |
| load-50 | peak.rssPerRoot MiB | 946 (915–980) | 629 (611–640) | -34% |
| load-50 | peak.pssPerRoot MiB | 647 (613–677) | 404 (388–413) | -38% |
| load-50 | idle.rss MiB | 597 (541–675) | 241 (239–242) | -60% |
| load-50 | idle.pss MiB | 454 (397–532) | 200 (198–202) | -56% |
| load-50 | idle.rssPerRoot MiB | 597 (541–675) | 241 (239–242) | -60% |
| load-50 | idle.pssPerRoot MiB | 454 (397–532) | 200 (198–202) | -56% |
| load-50 | foreground peak.rss MiB | 139 (138–141) | 27 | -80% |
| load-50 | foreground peak.pss MiB | 92 (91–94) | 20 | -78% |
| load-50 | foreground peak.rssPerRoot MiB | 139 (138–141) | 27 | -80% |
| load-50 | foreground peak.pssPerRoot MiB | 92 (91–94) | 20 | -78% |
| load-50 | Stop +0s.rss MiB | 575 (556–604) | 304 (294–319) | -47% |
| load-50 | Stop +0s.pss MiB | 430 (413–460) | 264 (254–279) | -39% |
| load-50 | Stop +0s.rssPerRoot MiB | 575 (556–604) | 304 (294–319) | -47% |
| load-50 | Stop +0s.pssPerRoot MiB | 430 (413–460) | 264 (254–279) | -39% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% noise |
| load-50 | Stop +0s.boundary PSS MiB | 431 (413–460) | 264 (254–279) | -39% |
| load-50 | Stop +0s.boundary RSS MiB | 575 (556–604) | 304 (294–319) | -47% |
| load-50 | Stop +0s.store bytes | 7184384 (7180288–7188480) | 7307264 (7299072–7319552) | +2% |
| load-50 | Stop +0s.store WAL bytes | 5811979 (4445512–6534352) | 2342939 (2237192–2434952) | -60% |
| load-50 | Stop +0s.code bytes | 6900395 (6893568–6909952) | 7391915 (7372800–7417856) | +7% |
| load-50 | Stop +0s.code WAL bytes | 12839325 (9785032–14477712) | 2441819 (2381392–2472032) | -81% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 17349 (15915–18878) | 11369 (11270–11484) | -34% |
| load-50 | session.pushRecovery.p50 ms | 1219 (1189–1250) | 1504 (1446–1570) | +23% |
| load-50 | clone.idle CPU % | 0.5 | 0.8 | +59% |
| load-50 | clone.session CPU s | 205 (199–214) | 202 (199–204) | -1% noise |
| load-50 | clone.session CPU s/root | 205 (199–214) | 202 (199–204) | -1% noise |
| load-50 | res.cpuPerEdit | 11 (10–11) | 11 (10–11) | -1% noise |
| load-50 | cmd.impact.s | 0.4 (0.3–0.4) | 0.1 | -82% |
| load-50 | res.impact.rss | 128 (122–131) | unknown |  |
| load-50 | store.longWrites | 1.7 (1–2) | 0 | -100% |
| load-50 | store.longWrite.maxMs | 316 (300–340) | 0 | -100% |
| load-50 | score | 82 (80–83) | 91 (90–93) | +11% |

## Diagnostics (not compared)

- size-l@ts-14073f2a7746-r1: {"lockFailures":0,"storeExecutionMs":4289,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":11,"maxMs":11,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-14073f2a7746-r1: {"windows":{"stop+0":{"main":{"commits":242,"committedChanges":2083445,"busyAttempts":0,"busyUs":0,"waitUs":24513,"checkpointBusy":5,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":449,"committedChanges":130062,"busyAttempts":0,"busyUs":0,"waitUs":118675,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":9,"committedChanges":2643563,"waitUs":317771,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":209787}
- size-l@rust-14073f2a7746-r2: {"windows":{"stop+0":{"main":{"commits":245,"committedChanges":2091363,"busyAttempts":0,"busyUs":0,"waitUs":19688,"checkpointBusy":8,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":446,"committedChanges":130056,"busyAttempts":0,"busyUs":0,"waitUs":117120,"checkpointBusy":4,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":13,"committedChanges":2651475,"waitUs":245214,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":203738}
- size-l@ts-14073f2a7746-r2: {"lockFailures":0,"storeExecutionMs":5056,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":52,"maxMs":52,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-14073f2a7746-r3: {"lockFailures":0,"storeExecutionMs":4235,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":21,"maxMs":21,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-14073f2a7746-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":2091552,"busyAttempts":0,"busyUs":0,"waitUs":18096,"checkpointBusy":6,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":448,"committedChanges":130059,"busyAttempts":0,"busyUs":0,"waitUs":109544,"checkpointBusy":5,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":98,"busyAttempts":0,"busyUs":0,"waitUs":39,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":20,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":43,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":12,"committedChanges":2651767,"waitUs":226905,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":147455}
- wt-3@rust-14073f2a7746-r1: {"windows":{"stop+0":{"main":{"commits":709,"committedChanges":1583684,"busyAttempts":0,"busyUs":0,"waitUs":346213,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1089,"committedChanges":107014,"busyAttempts":0,"busyUs":0,"waitUs":454678,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":664,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1572,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":3,"committedChanges":1921327,"waitUs":1009327,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":123729}
- wt-3@ts-14073f2a7746-r1: {"lockFailures":0,"storeExecutionMs":2966,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":43,"maxMs":43,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-14073f2a7746-r2: {"lockFailures":0,"storeExecutionMs":3578,"hookWriteWait":{"seen":true,"taken":154,"p95MaxMs":22,"maxMs":22,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-14073f2a7746-r2: {"windows":{"stop+0":{"main":{"commits":711,"committedChanges":1586172,"busyAttempts":0,"busyUs":0,"waitUs":286526,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1078,"committedChanges":107009,"busyAttempts":0,"busyUs":0,"waitUs":434336,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":408,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":951,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":6,"committedChanges":1923810,"waitUs":1060952,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":168006}
- wt-3@rust-14073f2a7746-r3: {"windows":{"stop+0":{"main":{"commits":709,"committedChanges":1584023,"busyAttempts":0,"busyUs":0,"waitUs":349057,"checkpointBusy":7,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":1075,"committedChanges":106978,"busyAttempts":0,"busyUs":0,"waitUs":469312,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":271,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":892,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":9,"committedChanges":1921630,"waitUs":1025137,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"reconcile","root":"28f44b029243bad4","mode":"immediate","holdUs":361985,"changes":13983,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":361985}
- wt-3@ts-14073f2a7746-r3: {"lockFailures":0,"storeExecutionMs":2738,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":28,"maxMs":28,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-14073f2a7746-r1: {"lockFailures":0,"storeExecutionMs":1499,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":12,"maxMs":12,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-14073f2a7746-r1: {"windows":{"stop+0":{"main":{"commits":255,"committedChanges":532614,"busyAttempts":0,"busyUs":0,"waitUs":73332,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":282,"committedChanges":36347,"busyAttempts":0,"busyUs":0,"waitUs":119417,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":182,"busyAttempts":0,"busyUs":0,"waitUs":84,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":2328,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":65,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":662698,"waitUs":292239,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":88007}
- load-50@rust-14073f2a7746-r2: {"windows":{"stop+0":{"main":{"commits":248,"committedChanges":528442,"busyAttempts":0,"busyUs":0,"waitUs":56990,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":142676,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658343,"waitUs":273191,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":82384}
- load-50@ts-14073f2a7746-r2: {"lockFailures":0,"storeExecutionMs":1451,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":3,"maxMs":3,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-14073f2a7746-r3: {"lockFailures":0,"storeExecutionMs":1906,"hookWriteWait":{"seen":true,"taken":51,"p95MaxMs":50,"maxMs":50,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-14073f2a7746-r3: {"windows":{"stop+0":{"main":{"commits":248,"committedChanges":528316,"busyAttempts":0,"busyUs":0,"waitUs":62690,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":121023,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":658217,"waitUs":224307,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":89367}
