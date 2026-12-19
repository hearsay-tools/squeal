# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-59cb083b1823 · oxlint · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1696/1699/1693. Installed: {"p500-oxlint":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3","oxlint":"1.90.0"}}

**Correctness: PASS**

- wt-3@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 176 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 281 ms (healthy ≤ 80 ms); cmd.status.p95 323 ms (healthy ≤ 300 ms); cmd.statusJson.p95 325 ms (healthy ≤ 300 ms); session.broad.verdict 189 s (healthy ≤ 180 s); store.longWrites 9 (healthy ≤ 0)
- wt-3@rust-59cb083b1823-r1 outside healthy limits: hook.preToolUse.p95 568 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1105 ms (healthy ≤ 80 ms); store.longWrites 2 (healthy ≤ 0)
- wt-3@rust-59cb083b1823-r2 outside healthy limits: hook.preToolUse.p95 521 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1107 ms (healthy ≤ 80 ms); store.longWrites 2 (healthy ≤ 0)
- wt-3@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 152 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 260 ms (healthy ≤ 80 ms); cmd.status.p95 319 ms (healthy ≤ 300 ms); store.longWrites 7 (healthy ≤ 0)
- wt-3@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 170 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 217 ms (healthy ≤ 80 ms); cmd.status.p95 314 ms (healthy ≤ 300 ms); session.broad.verdict 187 s (healthy ≤ 180 s); store.longWrites 8 (healthy ≤ 0)
- wt-3@rust-59cb083b1823-r3 outside healthy limits: hook.preToolUse.p95 474 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1107 ms (healthy ≤ 80 ms); store.longWrites 1 (healthy ≤ 0)

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-59cb083b1823 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | hook.preToolUse.p50 | 93 (90–97) | 195 (186–203) | +108% |
| wt-3 | hook.preToolUse.p95 | 166 (152–176) | 521 (474–568) | +214% |
| wt-3 | hook.preToolUse.p99 | 210 (177–235) | 664 (629–722) | +217% |
| wt-3 | hook.preToolUse.max | 214 (178–237) | 765 (695–819) | +257% |
| wt-3 | hook.postToolBatch.p50 | 134 (124–143) | 515 (501–535) | +285% |
| wt-3 | hook.postToolBatch.p95 | 253 (217–281) | 1106 (1105–1107) | +338% |
| wt-3 | hook.postToolBatch.p99 | 310 (244–351) | 1313 (1212–1391) | +324% |
| wt-3 | hook.postToolBatch.max | 386 (274–478) | 1405 (1293–1486) | +264% |
| wt-3 | hook.sessionStart.max | 174 (154–187) | 314 (274–392) | +80% |
| wt-3 | hook.stop.max | 430 (226–777) | 424 (382–448) | -1% noise |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 318 (314–323) | 267 (246–279) | -16% |
| wt-3 | cmd.statusJson.p95 | 296 (278–325) | 245 (210–270) | -17% |
| wt-3 | cmd.start.main | 719 (701–741) | 177 (117–219) | -75% |
| wt-3 | cmd.start.others.max | 435 (418–457) | 11 (5.3–20) | -97% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 59 (59–60) | 60 (59–62) | +2% noise |
| wt-3 | cold.analysisSettle ms | 2648 (1412–3895) | 3073 (2323–4560) | +16% noise |
| wt-3 | session.pushFail.p50 | 1330 (1287–1391) | 1737 (1699–1787) | +31% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1738 (1725–1746) | 1158 (1099–1197) | -33% |
| wt-3 | session.verdict.p95 | 6654 (6317–6842) | 5308 (4836–5723) | -20% |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 183 (173–189) | 163 (152–173) | -11% noise |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 719 (701–741) | 166 (98–213) | -77% |
| wt-3 | cold.returned ms | 719 (701–741) | 177 (117–219) | -75% |
| wt-3 | cold.publication ms | 5288 (4811–5846) | 5548 (5009–6224) | +5% noise |
| wt-3 | cold.firstResult ms | 26828 (25434–28159) | 27381 (26500–28346) | +2% noise |
| wt-3 | cold.settled ms | 62612 (61999–63617) | 63473 (61359–64559) | +1% noise |
| wt-3 | cold.quiet ms | 64617 (64011–65618) | 65477 (63359–66562) | +1% noise |
| wt-3 | warm.ready ms | 435 (418–457) | 11 (5.3–20) | -97% |
| wt-3 | warm.returned ms | 435 (418–457) | 11 (5.3–20) | -97% |
| wt-3 | warm.publication ms | 2173 (1971–2493) | 5280 (4638–5649) | +143% |
| wt-3 | warm.firstResult ms | 2173 (1971–2493) | 5280 (4638–5649) | +143% |
| wt-3 | warm.settled ms | 4203 (3636–4510) | 7427 (6644–7898) | +77% |
| wt-3 | warm.quiet ms | 7825 (6930–8891) | 11448 (10672–11909) | +46% |
| wt-3 | peak.rss MiB | 1896 (1868–1917) | 1430 (1394–1451) | -25% |
| wt-3 | peak.pss MiB | 1264 (1234–1314) | 809 (791–844) | -36% |
| wt-3 | peak.rssPerRoot MiB | 632 (623–639) | 477 (465–484) | -25% |
| wt-3 | peak.pssPerRoot MiB | 421 (411–438) | 270 (264–281) | -36% |
| wt-3 | idle.rss MiB | 1408 (1365–1439) | 596 (595–598) | -58% |
| wt-3 | idle.pss MiB | 1044 (1000–1075) | 456 (455–458) | -56% |
| wt-3 | idle.rssPerRoot MiB | 469 (455–480) | 199 (198–199) | -58% |
| wt-3 | idle.pssPerRoot MiB | 348 (333–358) | 152 (152–153) | -56% |
| wt-3 | foreground peak.rss MiB | 422 (417–426) | 41 (39–43) | -90% |
| wt-3 | foreground peak.pss MiB | 269 (265–273) | 21 (19–21) | -92% |
| wt-3 | foreground peak.rssPerRoot MiB | 422 (417–426) | 41 (39–43) | -90% |
| wt-3 | foreground peak.pssPerRoot MiB | 269 (265–273) | 21 (19–21) | -92% |
| wt-3 | Stop +0s.rss MiB | 1454 (1418–1502) | 685 (679–695) | -53% |
| wt-3 | Stop +0s.pss MiB | 1074 (1038–1121) | 537 (532–547) | -50% |
| wt-3 | Stop +0s.rssPerRoot MiB | 485 (473–501) | 228 (226–232) | -53% |
| wt-3 | Stop +0s.pssPerRoot MiB | 358 (346–374) | 179 (177–182) | -50% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1074 (1038–1121) | 537 (531–547) | -50% |
| wt-3 | Stop +0s.boundary RSS MiB | 1454 (1418–1502) | 685 (679–695) | -53% |
| wt-3 | Stop +0s.store bytes | 16861867 (16756736–17068032) | 17073493 (17055744–17096704) | +1% noise |
| wt-3 | Stop +0s.store WAL bytes | 5810605 (3094152–7972232) | 2425339 (2311352–2583272) | -58% |
| wt-3 | Stop +0s.code bytes | 12584277 (12570624–12603392) | 13010261 (12976128–13053952) | +3% |
| wt-3 | Stop +0s.code WAL bytes | 15217939 (14720792–15746672) | 2108099 (1042392–2706872) | -86% |
| wt-3 | Stop +0s.lint bytes | 77824 (4096–225280) | 430080 | +453% |
| wt-3 | Stop +0s.lint WAL bytes | 2639579 (1648032–3135352) | 5504 (0–16512) | -100% |
| wt-3 | Stop +120s.rss MiB | 1161 (1081–1228) | 581 (545–605) | -50% |
| wt-3 | Stop +120s.pss MiB | 828 (767–884) | 450 (422–472) | -46% |
| wt-3 | Stop +120s.rssPerRoot MiB | 387 (360–409) | 194 (182–202) | -50% |
| wt-3 | Stop +120s.pssPerRoot MiB | 276 (256–295) | 150 (141–157) | -46% |
| wt-3 | Stop +120s.observed children | 3.3 (3–4) | 3.7 (3–4) | +10% noise |
| wt-3 | Stop +120s.boundary PSS MiB | 497 (465–535) | 213 (211–216) | -57% |
| wt-3 | Stop +120s.boundary RSS MiB | 714 (681–751) | 257 (255–260) | -64% |
| wt-3 | Stop +120s.store bytes | 17091243 (17068032–17117184) | 17414827 (17399808–17424384) | +2% |
| wt-3 | Stop +120s.store WAL bytes | 248605 (98912–457352) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12604757 (12570624–12640256) | 13010261 (12976128–13053952) | +3% |
| wt-3 | Stop +120s.code WAL bytes | 15217939 (14720792–15746672) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | 77824 (4096–225280) | 430080 | +453% |
| wt-3 | Stop +120s.lint WAL bytes | 2639579 (1648032–3135352) | 5504 (0–16512) | -100% |
| wt-3 | Stop +420s.rss MiB | 715 (682–752) | 80 (79–81) | -89% |
| wt-3 | Stop +420s.pss MiB | 499 (466–536) | 78 (77–78) | -84% |
| wt-3 | Stop +420s.rssPerRoot MiB | 238 (227–251) | 27 (26–27) | -89% |
| wt-3 | Stop +420s.pssPerRoot MiB | 166 (155–179) | 26 | -84% |
| wt-3 | Stop +420s.observed children | 1 (0–3) | 3 (2–4) | +200% noise |
| wt-3 | Stop +420s.boundary PSS MiB | 498 (464–534) | 78 (77–78) | -84% |
| wt-3 | Stop +420s.boundary RSS MiB | 714 (680–750) | 80 (79–81) | -89% |
| wt-3 | Stop +420s.store bytes | 17091243 (17068032–17117184) | 17414827 (17399808–17424384) | +2% |
| wt-3 | Stop +420s.store WAL bytes | 248605 (98912–457352) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12604757 (12570624–12640256) | 13010261 (12976128–13053952) | +3% |
| wt-3 | Stop +420s.code WAL bytes | 15217939 (14720792–15746672) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | 77824 (4096–225280) | 430080 | +453% |
| wt-3 | Stop +420s.lint WAL bytes | 2639579 (1648032–3135352) | 5504 (0–16512) | -100% |
| wt-3 | wait.p95 ms | 34902 (32920–38268) | 28609 (26863–29778) | -18% |
| wt-3 | session.pushRecovery.p50 ms | 1313 (1273–1360) | 1900 (1869–1957) | +45% |
| wt-3 | clone.idle CPU % | 2.1 (1.9–2.4) | 2.4 (2.3–2.6) | +15% noise |
| wt-3 | clone.session CPU s | 733 (709–764) | 779 (757–793) | +6% noise |
| wt-3 | clone.session CPU s/root | 244 (236–255) | 260 (252–264) | +6% noise |
| wt-3 | res.cpuPerEdit | 13 (12–13) | 14 (13–14) | +6% noise |
| wt-3 | cmd.impact.s | 0.5 | 0.1 | -84% |
| wt-3 | res.impact.rss | 132 (126–144) | unknown |  |
| wt-3 | store.longWrites | 8 (7–9) | 1.7 (1–2) | -79% |
| wt-3 | store.longWrite.maxMs | 524 (498–538) | 263 (260–269) | -50% |
| wt-3 | score | 68 (66–70) | 80 | +18% |

## Diagnostics (not compared)

- wt-3@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":6180,"hookWriteWait":{"seen":true,"taken":157,"p95MaxMs":23,"maxMs":23,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-59cb083b1823-r1: {"windows":{"stop+0":{"main":{"commits":488,"committedChanges":1504884,"busyAttempts":0,"busyUs":0,"waitUs":504620,"checkpointBusy":1,"holdsOver250ms":2,"writeHoldsOver250ms":2},"code":{"commits":1067,"committedChanges":106987,"busyAttempts":0,"busyUs":0,"waitUs":720496,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":231,"committedChanges":348,"busyAttempts":0,"busyUs":0,"waitUs":86417,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":807,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1912,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":962,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":318,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":202,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":3,"committedChanges":1873481,"waitUs":2173613,"holdsOver250ms":2,"recentHolds":{"main":[{"kind":"edit","root":"59d978c3822a5f33","mode":"immediate","holdUs":261144,"changes":1,"rollback":false},{"kind":"reconcile","root":"59d978c3822a5f33","mode":"immediate","holdUs":258225,"changes":14168,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":261144}
- wt-3@rust-59cb083b1823-r2: {"windows":{"stop+0":{"main":{"commits":488,"committedChanges":1504508,"busyAttempts":0,"busyUs":0,"waitUs":196011,"checkpointBusy":2,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":1061,"committedChanges":106992,"busyAttempts":0,"busyUs":0,"waitUs":856382,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":231,"committedChanges":348,"busyAttempts":0,"busyUs":0,"waitUs":70277,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":998,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":2447,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":549,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":514,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":2575,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":4,"committedChanges":1873110,"waitUs":3641299,"holdsOver250ms":2,"recentHolds":{"main":[{"kind":"edit","root":"59d978c3822a5f33","mode":"immediate","holdUs":269100,"changes":1,"rollback":false}],"code":[{"kind":"reconcile","root":"cf513b6dfab66cc3","mode":"immediate","holdUs":261638,"changes":10004,"rollback":false}],"lint":[]},"maxHoldUs":269100}
- wt-3@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":6008,"hookWriteWait":{"seen":true,"taken":152,"p95MaxMs":296,"maxMs":296,"longWaitsMs":[296]},"sqliteBusyUs":null}
- wt-3@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":5618,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":48,"maxMs":48,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-59cb083b1823-r3: {"windows":{"stop+0":{"main":{"commits":486,"committedChanges":1504647,"busyAttempts":0,"busyUs":0,"waitUs":521124,"checkpointBusy":0,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":1056,"committedChanges":101293,"busyAttempts":0,"busyUs":0,"waitUs":721376,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":231,"committedChanges":348,"busyAttempts":0,"busyUs":0,"waitUs":193873,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":715,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":13,"committedChanges":5706,"busyAttempts":0,"busyUs":0,"waitUs":527,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":4548,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":202,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":231,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1089,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":1873255,"waitUs":2153941,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"edit","root":"59d978c3822a5f33","mode":"immediate","holdUs":259741,"changes":1,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":259741}
