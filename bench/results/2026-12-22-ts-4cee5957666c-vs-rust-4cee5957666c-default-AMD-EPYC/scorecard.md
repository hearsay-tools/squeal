# Squeal paired benchmark (squeal-pair/1)

ts-4cee5957666c vs rust-4cee5957666c · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1860/1837/1862. Installed: {"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS**

- size-l@ts-4cee5957666c-r1 outside healthy limits: hook.preToolUse.p95 88 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 238 ms (healthy ≤ 80 ms); res.treeRss.max 1205 MiB (healthy ≤ 1200 MiB); store.longWrites 15 (healthy ≤ 0)
- size-l@rust-4cee5957666c-r1 outside healthy limits: hook.preToolUse.p95 330 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1017 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x); session.verdict.p50 3718 ms (healthy ≤ 3000 ms)
- size-l@rust-4cee5957666c-r2 outside healthy limits: hook.preToolUse.p95 360 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1364 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x); session.verdict.p50 3912 ms (healthy ≤ 3000 ms); session.broad.verdict 197 s (healthy ≤ 180 s)
- size-l@ts-4cee5957666c-r2 outside healthy limits: hook.preToolUse.p95 170 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 381 ms (healthy ≤ 80 ms); cmd.status.p95 357 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x); session.broad.verdict 227 s (healthy ≤ 180 s); res.treeRss.max 1278 MiB (healthy ≤ 1200 MiB); store.longWrites 16 (healthy ≤ 0)
- size-l@ts-4cee5957666c-r3 outside healthy limits: hook.preToolUse.p95 115 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 304 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.39 x (healthy ≤ 1.30 x); session.broad.verdict 185 s (healthy ≤ 180 s); res.treeRss.max 1237 MiB (healthy ≤ 1200 MiB); store.longWrites 16 (healthy ≤ 0)
- size-l@rust-4cee5957666c-r3 outside healthy limits: hook.preToolUse.p95 344 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1351 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.45 x (healthy ≤ 1.30 x); session.verdict.p50 4144 ms (healthy ≤ 3000 ms); session.broad.verdict 195 s (healthy ≤ 180 s)
- wt-3@rust-4cee5957666c-r1 outside healthy limits: hook.preToolUse.p95 293 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 662 ms (healthy ≤ 80 ms)
- wt-3@ts-4cee5957666c-r1 outside healthy limits: hook.preToolUse.p95 91 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 117 ms (healthy ≤ 80 ms); store.longWrites 5 (healthy ≤ 0)
- wt-3@ts-4cee5957666c-r2 outside healthy limits: hook.preToolUse.p95 113 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 146 ms (healthy ≤ 80 ms); store.longWrites 6 (healthy ≤ 0)
- wt-3@rust-4cee5957666c-r2 outside healthy limits: hook.preToolUse.p95 276 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 474 ms (healthy ≤ 80 ms)
- wt-3@rust-4cee5957666c-r3 outside healthy limits: hook.preToolUse.p95 169 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 537 ms (healthy ≤ 80 ms)
- wt-3@ts-4cee5957666c-r3 outside healthy limits: hook.preToolUse.p95 112 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 138 ms (healthy ≤ 80 ms); store.longWrites 6 (healthy ≤ 0)
- load-50@ts-4cee5957666c-r1 outside healthy limits: hook.preToolUse.p95 91 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 127 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.47 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- load-50@rust-4cee5957666c-r1 outside healthy limits: hook.preToolUse.p95 119 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 329 ms (healthy ≤ 80 ms)
- load-50@rust-4cee5957666c-r2 outside healthy limits: hook.preToolUse.p95 128 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 455 ms (healthy ≤ 80 ms)
- load-50@ts-4cee5957666c-r2 outside healthy limits: hook.preToolUse.p95 105 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 130 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.52 x (healthy ≤ 1.30 x)
- load-50@ts-4cee5957666c-r3 outside healthy limits: hook.preToolUse.p95 126 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 156 ms (healthy ≤ 80 ms); store.longWrites 1 (healthy ≤ 0)
- load-50@rust-4cee5957666c-r3 outside healthy limits: hook.preToolUse.p95 113 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 335 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x)

## Matched repetitions

| Cell | Metric | ts-4cee5957666c | rust-4cee5957666c | Δ% |
|---|---|---:|---:|---:|
| size-l | hook.preToolUse.p50 | 69 (58–82) | 291 (257–311) | +320% |
| size-l | hook.preToolUse.p95 | 124 (88–170) | 345 (330–360) | +177% |
| size-l | hook.preToolUse.p99 | 204 (174–227) | 365 (357–378) | +79% |
| size-l | hook.preToolUse.max | 224 (195–241) | 370 (363–383) | +65% |
| size-l | hook.postToolBatch.p50 | 124 (91–171) | 856 (779–910) | +592% |
| size-l | hook.postToolBatch.p95 | 308 (238–381) | 1244 (1017–1364) | +304% |
| size-l | hook.postToolBatch.p99 | 384 (255–586) | 1475 (1140–1712) | +284% |
| size-l | hook.postToolBatch.max | 406 (258–650) | 1546 (1183–1817) | +281% |
| size-l | hook.sessionStart.max | 243 (188–277) | 515 (463–595) | +112% |
| size-l | hook.stop.max | 274 (225–306) | 647 (471–767) | +137% |
| size-l | hook.overTimeout | 0 | 0 |  |
| size-l | cmd.status.p95 | 280 (216–357) | 167 (159–180) | -40% |
| size-l | cmd.statusJson.p95 | 237 (183–284) | 173 (152–192) | -27% noise |
| size-l | cmd.start.main | 545 (488–632) | 172 (134–244) | -68% |
| size-l | cmd.start.others.max | unknown | unknown |  |
| size-l | cmd.runAll.overhead | 1.3 (1.2–1.4) | 1.4 (1.4–1.5) | +5% noise |
| size-l | cmd.runAll | 198 (183–214) | 197 (182–205) | -0% noise |
| size-l | cold.analysisSettle ms | 1816 (1355–2734) | 1309 (1236–1351) | -28% |
| size-l | session.pushFail.p50 | 1372 (1303–1481) | 2316 (2255–2384) | +69% |
| size-l | session.pushFail.missed | 0 | 0 |  |
| size-l | session.pushRecovery.missed | 0 | 0 |  |
| size-l | session.verdict.p50 | 2177 (1757–2415) | 3924 (3718–4144) | +80% |
| size-l | session.verdict.p95 | 5307 (4719–5802) | 6211 (5815–6746) | +17% |
| size-l | session.verdict.within60s | 100 | 100 | +0% noise |
| size-l | session.verdict.wrong | 0 | 0 |  |
| size-l | session.broad.verdict | 195 (172–227) | 189 (177–197) | -3% noise |
| size-l | notice.falseAlarm | 0 | 0 |  |
| size-l | notice.unnamed | 0 | 0 |  |
| size-l | notice.wrongTest | 0 | 0 |  |
| size-l | notice.wrongSession | 0 | 0 |  |
| size-l | cold.ready ms | 545 (488–632) | 172 (134–245) | -68% |
| size-l | cold.returned ms | 545 (488–632) | 172 (134–245) | -68% |
| size-l | cold.publication ms | 10683 (8614–14425) | 9290 (6608–13030) | -13% noise |
| size-l | cold.firstResult ms | 30593 (27853–35680) | 28529 (25264–33155) | -7% noise |
| size-l | cold.settled ms | 200149 (184574–216104) | 198419 (183326–206370) | -1% noise |
| size-l | cold.quiet ms | 202155 (186575–218120) | 200420 (185326–208369) | -1% noise |
| size-l | peak.rss MiB | 1240 (1205–1278) | 767 (755–783) | -38% |
| size-l | peak.pss MiB | 949 (907–989) | 539 (527–556) | -43% |
| size-l | peak.rssPerRoot MiB | 1240 (1205–1278) | 767 (755–783) | -38% |
| size-l | peak.pssPerRoot MiB | 949 (907–989) | 539 (527–556) | -43% |
| size-l | idle.rss MiB | 763 (705–863) | 376 (370–381) | -51% |
| size-l | idle.pss MiB | 621 (562–720) | 336 (331–341) | -46% |
| size-l | idle.rssPerRoot MiB | 763 (705–863) | 376 (370–381) | -51% |
| size-l | idle.pssPerRoot MiB | 621 (562–720) | 336 (331–341) | -46% |
| size-l | foreground peak.rss MiB | 239 (230–255) | 47 (47–48) | -80% |
| size-l | foreground peak.pss MiB | 191 (183–208) | 40 (40–41) | -79% |
| size-l | foreground peak.rssPerRoot MiB | 239 (230–255) | 47 (47–48) | -80% |
| size-l | foreground peak.pssPerRoot MiB | 191 (183–208) | 40 (40–41) | -79% |
| size-l | Stop +0s.rss MiB | 830 (809–845) | 446 (438–450) | -46% |
| size-l | Stop +0s.pss MiB | 686 (664–702) | 406 (399–411) | -41% |
| size-l | Stop +0s.rssPerRoot MiB | 830 (809–845) | 446 (438–450) | -46% |
| size-l | Stop +0s.pssPerRoot MiB | 686 (664–702) | 406 (399–411) | -41% |
| size-l | Stop +0s.observed children | 1 | 1 | +0% noise |
| size-l | Stop +0s.boundary PSS MiB | 686 (664–702) | 406 (399–411) | -41% |
| size-l | Stop +0s.boundary RSS MiB | 830 (809–845) | 446 (438–450) | -46% |
| size-l | Stop +0s.store bytes | 24573269 (24563712–24584192) | 25757013 (25718784–25800704) | +5% |
| size-l | Stop +0s.store WAL bytes | 8605339 (7646752–10460712) | 24752 (16512–41232) | -100% |
| size-l | Stop +0s.code bytes | 27265707 (27222016–27353088) | 28194133 (28192768–28196864) | +3% |
| size-l | Stop +0s.code WAL bytes | 35404565 (29589872–42501952) | 0 | -100% |
| size-l | Stop +0s.lint bytes | unknown | 49152 |  |
| size-l | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-l | wait.p95 ms | 24281 (21362–27849) | 23639 (22074–24757) | -3% noise |
| size-l | session.pushRecovery.p50 ms | 1323 (1280–1383) | 2253 (2074–2457) | +70% |
| size-l | clone.idle CPU % | 0.9 (0.8–1.0) | 0.9 (0.6–1.3) | +6% noise |
| size-l | clone.session CPU s | 638 (572–727) | 661 (616–687) | +4% noise |
| size-l | clone.session CPU s/root | 638 (572–727) | 661 (616–687) | +4% noise |
| size-l | res.cpuPerEdit | 34 (30–38) | 35 (32–36) | +4% noise |
| size-l | cmd.impact.s | 0.7 (0.6–0.8) | 0.2 | -76% |
| size-l | res.impact.rss | 224 (220–232) | 19 (17–21) | -91% |
| size-l | store.longWrites | 16 (15–16) | 0 | -100% |
| size-l | store.longWrite.maxMs | 1425 (1222–1811) | 0 | -100% |
| size-l | score | 59 (56–63) | 84 (84–86) | +43% |
| wt-3 | hook.preToolUse.p50 | 61 (57–66) | 113 (99–136) | +86% |
| wt-3 | hook.preToolUse.p95 | 105 (91–113) | 246 (169–293) | +134% |
| wt-3 | hook.preToolUse.p99 | 139 (119–168) | 321 (272–346) | +131% |
| wt-3 | hook.preToolUse.max | 149 (129–176) | 337 (294–366) | +127% |
| wt-3 | hook.postToolBatch.p50 | 80 (73–89) | 277 (243–324) | +246% |
| wt-3 | hook.postToolBatch.p95 | 133 (117–146) | 558 (474–662) | +319% |
| wt-3 | hook.postToolBatch.p99 | 156 (135–179) | 715 (626–814) | +358% |
| wt-3 | hook.postToolBatch.max | 174 (156–204) | 771 (665–831) | +344% |
| wt-3 | hook.sessionStart.max | 126 (118–134) | 272 (183–349) | +115% |
| wt-3 | hook.stop.max | 151 (125–165) | 196 (156–274) | +30% noise |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 186 (174–206) | 72 (51–110) | -61% |
| wt-3 | cmd.statusJson.p95 | 188 (174–209) | 62 (48–74) | -67% |
| wt-3 | cmd.start.main | 477 (410–558) | 101 (85–125) | -79% |
| wt-3 | cmd.start.others.max | 339 (217–471) | 84 (67–113) | -75% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 48 (43–54) | 45 (43–48) | -6% noise |
| wt-3 | cold.analysisSettle ms | 520 (141–1273) | 1084 (1070–1096) | +108% noise |
| wt-3 | session.pushFail.p50 | 1187 (1167–1206) | 1429 (1358–1504) | +20% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1524 (1508–1550) | 1294 (1065–1678) | -15% noise |
| wt-3 | session.verdict.p95 | 4882 (4523–5574) | 4498 (3793–5771) | -8% noise |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 134 (130–136) | 107 (99–118) | -20% |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 477 (410–558) | 101 (85–125) | -79% |
| wt-3 | cold.returned ms | 477 (410–558) | 101 (85–125) | -79% |
| wt-3 | cold.publication ms | 3204 (2802–4006) | 2282 (1802–3008) | -29% noise |
| wt-3 | cold.firstResult ms | 21036 (18638–23438) | 18684 (17438–20465) | -11% noise |
| wt-3 | cold.settled ms | 49138 (44481–54504) | 46301 (44505–49577) | -6% noise |
| wt-3 | cold.quiet ms | 51808 (46481–56512) | 48302 (46505–51578) | -7% noise |
| wt-3 | warm.ready ms | 340 (217–471) | 84 (67–113) | -75% |
| wt-3 | warm.returned ms | 340 (217–471) | 84 (67–113) | -75% |
| wt-3 | warm.publication ms | 1373 (1014–1583) | 3028 (2658–3541) | +120% |
| wt-3 | warm.firstResult ms | 1373 (1014–1583) | 3028 (2658–3541) | +120% |
| wt-3 | warm.settled ms | 3076 (2629–3348) | 3950 (3554–4637) | +28% |
| wt-3 | warm.quiet ms | 7172 (4834–9251) | 6681 (5723–7612) | -7% noise |
| wt-3 | peak.rss MiB | 1994 (1981–2009) | 1256 (1254–1260) | -37% |
| wt-3 | peak.pss MiB | 1273 (1259–1281) | 730 (722–735) | -43% |
| wt-3 | peak.rssPerRoot MiB | 665 (660–670) | 419 (418–420) | -37% |
| wt-3 | peak.pssPerRoot MiB | 424 (420–427) | 243 (241–245) | -43% |
| wt-3 | idle.rss MiB | 1469 (1417–1568) | 620 (617–623) | -58% |
| wt-3 | idle.pss MiB | 1105 (1053–1203) | 480 (477–483) | -57% |
| wt-3 | idle.rssPerRoot MiB | 490 (472–523) | 207 (206–208) | -58% |
| wt-3 | idle.pssPerRoot MiB | 368 (351–401) | 160 (159–161) | -57% |
| wt-3 | foreground peak.rss MiB | 409 (401–418) | 78 (77–78) | -81% |
| wt-3 | foreground peak.pss MiB | 256 (249–265) | 43 (43–44) | -83% |
| wt-3 | foreground peak.rssPerRoot MiB | 409 (401–418) | 78 (77–78) | -81% |
| wt-3 | foreground peak.pssPerRoot MiB | 256 (249–265) | 43 (43–44) | -83% |
| wt-3 | Stop +0s.rss MiB | 1441 (1419–1463) | 715 (696–729) | -50% |
| wt-3 | Stop +0s.pss MiB | 1062 (1041–1085) | 567 (549–581) | -47% |
| wt-3 | Stop +0s.rssPerRoot MiB | 480 (473–488) | 238 (232–243) | -50% |
| wt-3 | Stop +0s.pssPerRoot MiB | 354 (347–362) | 189 (183–194) | -47% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1062 (1041–1085) | 567 (549–581) | -47% |
| wt-3 | Stop +0s.boundary RSS MiB | 1441 (1419–1463) | 715 (696–729) | -50% |
| wt-3 | Stop +0s.store bytes | 16460459 (15937536–16728064) | 17117184 (17076224–17166336) | +4% |
| wt-3 | Stop +0s.store WAL bytes | 6052312 (5084112–7931032) | 2727472 (2624472–2789272) | -55% |
| wt-3 | Stop +0s.code bytes | 12600661 (12587008–12619776) | 13170005 (13033472–13410304) | +5% |
| wt-3 | Stop +0s.code WAL bytes | 25850285 (24406912–27608152) | 2738459 (2678032–2776912) | -89% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1201 (1171–1221) | 584 (572–596) | -51% |
| wt-3 | Stop +120s.pss MiB | 872 (844–889) | 454 (444–466) | -48% |
| wt-3 | Stop +120s.rssPerRoot MiB | 400 (390–407) | 195 (191–199) | -51% |
| wt-3 | Stop +120s.pssPerRoot MiB | 291 (281–296) | 151 (148–155) | -48% |
| wt-3 | Stop +120s.observed children | 3 | 3.3 (3–4) | +11% noise |
| wt-3 | Stop +120s.boundary PSS MiB | 503 (478–526) | 210 (209–213) | -58% |
| wt-3 | Stop +120s.boundary RSS MiB | 719 (694–742) | 255 (254–257) | -65% |
| wt-3 | Stop +120s.store bytes | 17100800 (17084416–17125376) | 17457152 (17403904–17489920) | +2% |
| wt-3 | Stop +120s.store WAL bytes | 87925 (74192–94792) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12600661 (12587008–12619776) | 13170005 (13033472–13410304) | +5% |
| wt-3 | Stop +120s.code WAL bytes | 25850285 (24406912–27608152) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 714 (690–739) | 76 (76–77) | -89% |
| wt-3 | Stop +420s.pss MiB | 498 (474–522) | 74 (74–75) | -85% |
| wt-3 | Stop +420s.rssPerRoot MiB | 238 (230–246) | 25 (25–26) | -89% |
| wt-3 | Stop +420s.pssPerRoot MiB | 166 (158–174) | 25 | -85% |
| wt-3 | Stop +420s.observed children | 0 | 2.7 (2–3) |  |
| wt-3 | Stop +420s.boundary PSS MiB | 499 (472–526) | 74 (73–75) | -85% |
| wt-3 | Stop +420s.boundary RSS MiB | 715 (689–742) | 76 (75–77) | -89% |
| wt-3 | Stop +420s.store bytes | 17100800 (17084416–17125376) | 17457152 (17403904–17489920) | +2% |
| wt-3 | Stop +420s.store WAL bytes | 87925 (74192–94792) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12600661 (12587008–12619776) | 13170005 (13033472–13410304) | +5% |
| wt-3 | Stop +420s.code WAL bytes | 25850285 (24406912–27608152) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 20428 (19602–21066) | 22239 (20372–24864) | +9% noise |
| wt-3 | session.pushRecovery.p50 ms | 1180 (1156–1196) | 1453 (1390–1579) | +23% |
| wt-3 | clone.idle CPU % | 1.5 (1.4–1.6) | 2.0 (1.8–2.2) | +38% |
| wt-3 | clone.session CPU s | 560 (547–579) | 555 (523–610) | -1% noise |
| wt-3 | clone.session CPU s/root | 187 (182–193) | 185 (174–203) | -1% noise |
| wt-3 | res.cpuPerEdit | 9.8 (9.6–10) | 9.7 (9.2–11) | -1% noise |
| wt-3 | cmd.impact.s | 0.3 | 0.1 (0.0–0.1) | -80% |
| wt-3 | res.impact.rss | 126 (123–129) | unknown |  |
| wt-3 | store.longWrites | 5.7 (5–6) | 0 | -100% |
| wt-3 | store.longWrite.maxMs | 345 (323–383) | 0 | -100% |
| wt-3 | score | 75 | 91 (90–93) | +21% |
| load-50 | hook.preToolUse.p50 | 57 (56–59) | 97 (89–109) | +70% |
| load-50 | hook.preToolUse.p95 | 107 (91–126) | 120 (113–128) | +12% noise |
| load-50 | hook.preToolUse.p99 | 119 (102–145) | 125 (120–133) | +5% noise |
| load-50 | hook.preToolUse.max | 122 (104–149) | 126 (121–135) | +3% noise |
| load-50 | hook.postToolBatch.p50 | 75 (67–87) | 271 (260–289) | +261% |
| load-50 | hook.postToolBatch.p95 | 138 (127–156) | 373 (329–455) | +171% |
| load-50 | hook.postToolBatch.p99 | 152 (134–181) | 414 (377–478) | +172% |
| load-50 | hook.postToolBatch.max | 158 (136–190) | 428 (392–484) | +171% |
| load-50 | hook.sessionStart.max | 122 (119–125) | 173 (162–182) | +43% |
| load-50 | hook.stop.max | 128 (101–168) | 106 (94–123) | -17% noise |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 181 (160–196) | 45 (42–47) | -75% |
| load-50 | cmd.statusJson.p95 | 167 (158–184) | 48 (42–51) | -71% |
| load-50 | cmd.start.main | 459 (413–531) | 96 (82–120) | -79% |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.4 (1.3–1.5) | 1.3 (1.2–1.3) | -10% noise |
| load-50 | cmd.runAll | 61 (59–63) | 55 (53–57) | -10% |
| load-50 | cold.analysisSettle ms | 921 (173–1301) | 1088 (1083–1091) | +18% noise |
| load-50 | session.pushFail.p50 | 1194 (1192–1198) | 1450 (1403–1487) | +21% |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 1737 (1558–2079) | 1642 (1595–1726) | -5% noise |
| load-50 | session.verdict.p95 | 4593 (4573–4623) | 4489 (4448–4558) | -2% |
| load-50 | session.verdict.within60s | 100 | 100 | +0% noise |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 102 (93–117) | 56 (52–57) | -46% |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 459 (413–532) | 96 (83–120) | -79% |
| load-50 | cold.returned ms | 459 (413–532) | 96 (83–120) | -79% |
| load-50 | cold.publication ms | 3074 (2806–3611) | 2352 (2205–2428) | -23% |
| load-50 | cold.firstResult ms | 26386 (25241–28072) | 23519 (22698–24427) | -11% |
| load-50 | cold.settled ms | 62146 (60498–63420) | 56121 (54272–58603) | -10% |
| load-50 | cold.quiet ms | 64147 (62498–65421) | 58122 (56273–60604) | -9% |
| load-50 | peak.rss MiB | 969 (955–977) | 630 (618–638) | -35% |
| load-50 | peak.pss MiB | 650 (599–678) | 408 (398–414) | -37% |
| load-50 | peak.rssPerRoot MiB | 969 (955–977) | 630 (618–638) | -35% |
| load-50 | peak.pssPerRoot MiB | 650 (599–678) | 408 (398–414) | -37% |
| load-50 | idle.rss MiB | 615 (535–683) | 242 (241–244) | -61% |
| load-50 | idle.pss MiB | 471 (392–540) | 202 (201–204) | -57% |
| load-50 | idle.rssPerRoot MiB | 615 (535–683) | 242 (241–244) | -61% |
| load-50 | idle.pssPerRoot MiB | 471 (392–540) | 202 (201–204) | -57% |
| load-50 | foreground peak.rss MiB | 142 (140–143) | 28 (27–28) | -81% |
| load-50 | foreground peak.pss MiB | 95 (93–96) | 20 (20–21) | -78% |
| load-50 | foreground peak.rssPerRoot MiB | 142 (140–143) | 28 (27–28) | -81% |
| load-50 | foreground peak.pssPerRoot MiB | 95 (93–96) | 20 (20–21) | -78% |
| load-50 | Stop +0s.rss MiB | 650 (635–658) | 306 (296–321) | -53% |
| load-50 | Stop +0s.pss MiB | 506 (491–515) | 265 (255–281) | -48% |
| load-50 | Stop +0s.rssPerRoot MiB | 650 (635–658) | 306 (296–321) | -53% |
| load-50 | Stop +0s.pssPerRoot MiB | 506 (491–515) | 265 (255–281) | -48% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% noise |
| load-50 | Stop +0s.boundary PSS MiB | 506 (491–515) | 265 (255–281) | -48% |
| load-50 | Stop +0s.boundary RSS MiB | 650 (635–658) | 306 (296–321) | -53% |
| load-50 | Stop +0s.store bytes | 7195307 (7188480–7200768) | 7312725 (7307264–7319552) | +2% |
| load-50 | Stop +0s.store WAL bytes | 4900085 (4573232–5459032) | 2481645 (2377272–2558552) | -49% |
| load-50 | Stop +0s.code bytes | 6904491 (6901760–6909952) | 7383723 (7380992–7385088) | +7% |
| load-50 | Stop +0s.code WAL bytes | 14452992 (14329392–14551872) | 2504992 (2476152–2537952) | -83% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 14296 (13375–15798) | 9332 (8927–9609) | -35% |
| load-50 | session.pushRecovery.p50 ms | 1184 (1157–1222) | 1379 (1358–1409) | +17% |
| load-50 | clone.idle CPU % | 0.5 (0.4–0.6) | 0.5 (0.3–0.7) | +2% noise |
| load-50 | clone.session CPU s | 174 (169–178) | 172 (165–178) | -1% noise |
| load-50 | clone.session CPU s/root | 174 (169–178) | 172 (165–178) | -1% noise |
| load-50 | res.cpuPerEdit | 9.1 (8.9–9.4) | 9.1 (8.7–9.4) | -1% noise |
| load-50 | cmd.impact.s | 0.3 (0.2–0.3) | 0.0 (0.0–0.1) | -83% |
| load-50 | res.impact.rss | 137 (123–146) | unknown |  |
| load-50 | store.longWrites | 0.7 (0–1) | 0 | -100% noise |
| load-50 | store.longWrite.maxMs | 184 (0–289) | 0 | -100% noise |
| load-50 | score | 87 (83–93) | 92 (90–93) | +6% noise |

## Diagnostics (not compared)

- size-l@ts-4cee5957666c-r1: {"lockFailures":0,"storeExecutionMs":3712,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":30,"maxMs":30,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-4cee5957666c-r1: {"windows":{"stop+0":{"main":{"commits":250,"committedChanges":2099491,"busyAttempts":0,"busyUs":0,"waitUs":16955,"checkpointBusy":8,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":449,"committedChanges":130058,"busyAttempts":0,"busyUs":0,"waitUs":78890,"checkpointBusy":4,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":13,"committedChanges":2659605,"waitUs":278710,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":187688}
- size-l@rust-4cee5957666c-r2: {"windows":{"stop+0":{"main":{"commits":253,"committedChanges":2107451,"busyAttempts":0,"busyUs":0,"waitUs":55907,"checkpointBusy":6,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":445,"committedChanges":130060,"busyAttempts":0,"busyUs":0,"waitUs":121081,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":10,"committedChanges":2667567,"waitUs":427037,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":248178}
- size-l@ts-4cee5957666c-r2: {"lockFailures":0,"storeExecutionMs":5409,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":26,"maxMs":26,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-4cee5957666c-r3: {"lockFailures":0,"storeExecutionMs":4743,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":57,"maxMs":57,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-4cee5957666c-r3: {"windows":{"stop+0":{"main":{"commits":248,"committedChanges":2099365,"busyAttempts":0,"busyUs":0,"waitUs":22489,"checkpointBusy":6,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":445,"committedChanges":130059,"busyAttempts":0,"busyUs":0,"waitUs":112427,"checkpointBusy":7,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":13,"committedChanges":2659480,"waitUs":326066,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":215265}
- wt-3@rust-4cee5957666c-r1: {"windows":{"stop+0":{"main":{"commits":711,"committedChanges":1585444,"busyAttempts":0,"busyUs":0,"waitUs":470425,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1079,"committedChanges":106993,"busyAttempts":0,"busyUs":0,"waitUs":478621,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":503,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1229,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":3,"committedChanges":1923066,"waitUs":1714690,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":119500}
- wt-3@ts-4cee5957666c-r1: {"lockFailures":0,"storeExecutionMs":2739,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":4,"maxMs":4,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-4cee5957666c-r2: {"lockFailures":0,"storeExecutionMs":3501,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":11,"maxMs":11,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-4cee5957666c-r2: {"windows":{"stop+0":{"main":{"commits":707,"committedChanges":1584092,"busyAttempts":0,"busyUs":0,"waitUs":383666,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1087,"committedChanges":107002,"busyAttempts":0,"busyUs":0,"waitUs":380118,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":347,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":765,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":3,"committedChanges":1921723,"waitUs":1188659,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":124549}
- wt-3@rust-4cee5957666c-r3: {"windows":{"stop+0":{"main":{"commits":709,"committedChanges":1583560,"busyAttempts":0,"busyUs":0,"waitUs":310357,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1075,"committedChanges":106990,"busyAttempts":0,"busyUs":0,"waitUs":359807,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":416,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":821,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":1921179,"waitUs":927390,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":164709}
- wt-3@ts-4cee5957666c-r3: {"lockFailures":0,"storeExecutionMs":3035,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":24,"maxMs":24,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-4cee5957666c-r1: {"lockFailures":0,"storeExecutionMs":1186,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":10,"maxMs":10,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-4cee5957666c-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528421,"busyAttempts":0,"busyUs":0,"waitUs":71938,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":134219,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":658318,"waitUs":280137,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":79567}
- load-50@rust-4cee5957666c-r2: {"windows":{"stop+0":{"main":{"commits":250,"committedChanges":530444,"busyAttempts":0,"busyUs":0,"waitUs":55700,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":282,"committedChanges":36347,"busyAttempts":0,"busyUs":0,"waitUs":157467,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":660344,"waitUs":288500,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":58561}
- load-50@ts-4cee5957666c-r2: {"lockFailures":0,"storeExecutionMs":1159,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":6,"maxMs":6,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-4cee5957666c-r3: {"lockFailures":0,"storeExecutionMs":1252,"hookWriteWait":{"seen":true,"taken":51,"p95MaxMs":5,"maxMs":5,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-4cee5957666c-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528421,"busyAttempts":0,"busyUs":0,"waitUs":55228,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":125047,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658318,"waitUs":219172,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":77449}
