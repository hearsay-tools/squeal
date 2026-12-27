# Squeal paired benchmark (squeal-pair/1)

ts-19528162af80 vs rust-19528162af80 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2161/2228/2280. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS**

- wt-3@ts-19528162af80-r1 outside healthy limits: hook.preToolUse.p95 202 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 275 ms (healthy ≤ 80 ms); cmd.status.p95 320 ms (healthy ≤ 300 ms); cmd.statusJson.p95 328 ms (healthy ≤ 300 ms); store.longWrites 6 (healthy ≤ 0)
- wt-3@rust-19528162af80-r1 outside healthy limits: hook.preToolUse.p95 147 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 196 ms (healthy ≤ 80 ms)
- wt-3@rust-19528162af80-r2 outside healthy limits: hook.preToolUse.p95 125 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 146 ms (healthy ≤ 80 ms)
- wt-3@ts-19528162af80-r2 outside healthy limits: hook.preToolUse.p95 204 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 326 ms (healthy ≤ 80 ms); cmd.status.p95 351 ms (healthy ≤ 300 ms); cmd.statusJson.p95 323 ms (healthy ≤ 300 ms); session.broad.verdict 214 s (healthy ≤ 180 s); store.longWrites 9 (healthy ≤ 0)

## Matched repetitions

| Cell | Metric | ts-19528162af80 | rust-19528162af80 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | hook.preToolUse.p50 | 102 (89–115) | 93 (84–102) | -9% noise |
| wt-3 | hook.preToolUse.p95 | 203 (202–204) | 136 (125–147) | -33% |
| wt-3 | hook.preToolUse.p99 | 235 (213–257) | 153 (132–174) | -35% |
| wt-3 | hook.preToolUse.max | 258 (218–299) | 157 (133–182) | -39% |
| wt-3 | hook.postToolBatch.p50 | 155 (138–171) | 22 (21–24) | -86% |
| wt-3 | hook.postToolBatch.p95 | 301 (275–326) | 171 (146–196) | -43% |
| wt-3 | hook.postToolBatch.p99 | 460 (322–598) | 275 (231–320) | -40% |
| wt-3 | hook.postToolBatch.max | 503 (392–613) | 317 (306–328) | -37% |
| wt-3 | hook.sessionStart.max | 277 (171–383) | 207 (199–215) | -25% noise |
| wt-3 | hook.stop.max | 203 (169–237) | 210 (193–228) | +4% noise |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 335 (320–351) | 64 (55–73) | -81% |
| wt-3 | cmd.statusJson.p95 | 325 (323–328) | 65 | -80% |
| wt-3 | cmd.start.main | 543 (529–558) | 116 (115–118) | -79% |
| wt-3 | cmd.start.others.max | 365 (319–412) | 137 (136–138) | -63% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 57 (54–60) | 57 (54–61) | +1% noise |
| wt-3 | cold.analysisSettle ms | 184 (176–192) | 1101 (1098–1103) | +498% |
| wt-3 | session.pushFail.p50 | 1659 (1379–1940) | 1113 (1102–1125) | -33% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1842 (1748–1937) | 1351 (1306–1396) | -27% |
| wt-3 | session.verdict.p95 | 8676 (8364–8989) | 4224 (3672–4777) | -51% |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 182 (151–214) | 148 (143–153) | -19% noise |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 544 (529–558) | 117 (116–118) | -79% |
| wt-3 | cold.returned ms | 544 (529–558) | 117 (116–118) | -79% |
| wt-3 | cold.publication ms | 4305 (3606–5003) | 4106 (2802–5410) | -5% noise |
| wt-3 | cold.firstResult ms | 25355 (22640–28070) | 25065 (22251–27878) | -1% noise |
| wt-3 | cold.settled ms | 57595 (54359–60830) | 58537 (55194–61881) | +2% noise |
| wt-3 | cold.quiet ms | 59597 (56361–62832) | 60539 (57196–63883) | +2% noise |
| wt-3 | warm.ready ms | 366 (319–412) | 137 (136–138) | -63% |
| wt-3 | warm.returned ms | 366 (319–412) | 137 (136–138) | -63% |
| wt-3 | warm.publication ms | 1520 (1484–1556) | 4041 (4017–4064) | +166% |
| wt-3 | warm.firstResult ms | 1520 (1484–1556) | 4041 (4017–4064) | +166% |
| wt-3 | warm.settled ms | 3450 (3308–3592) | 5309 (4836–5782) | +54% |
| wt-3 | warm.quiet ms | 9493 (9311–9674) | 7356 (6859–7853) | -23% |
| wt-3 | peak.rss MiB | 1965 (1932–1998) | 1341 (1292–1390) | -32% |
| wt-3 | peak.pss MiB | 1279 (1245–1313) | 751 (721–780) | -41% |
| wt-3 | peak.rssPerRoot MiB | 655 (644–666) | 447 (431–463) | -32% |
| wt-3 | peak.pssPerRoot MiB | 426 (415–438) | 250 (240–260) | -41% |
| wt-3 | idle.rss MiB | 1404 (1394–1414) | 620 (614–627) | -56% |
| wt-3 | idle.pss MiB | 1040 (1030–1050) | 480 (474–487) | -54% |
| wt-3 | idle.rssPerRoot MiB | 468 (465–471) | 207 (205–209) | -56% |
| wt-3 | idle.pssPerRoot MiB | 347 (343–350) | 160 (158–162) | -54% |
| wt-3 | foreground peak.rss MiB | 413 (407–418) | 79 (78–79) | -81% |
| wt-3 | foreground peak.pss MiB | 260 (255–266) | 44 (44–45) | -83% |
| wt-3 | foreground peak.rssPerRoot MiB | 413 (407–418) | 79 (78–79) | -81% |
| wt-3 | foreground peak.pssPerRoot MiB | 260 (255–266) | 44 (44–45) | -83% |
| wt-3 | Stop +0s.rss MiB | 1460 (1385–1536) | 685 (674–695) | -53% |
| wt-3 | Stop +0s.pss MiB | 1082 (1005–1158) | 537 (527–548) | -50% |
| wt-3 | Stop +0s.rssPerRoot MiB | 487 (462–512) | 228 (225–232) | -53% |
| wt-3 | Stop +0s.pssPerRoot MiB | 361 (335–386) | 179 (176–183) | -50% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1082 (1005–1158) | 537 (527–548) | -50% |
| wt-3 | Stop +0s.boundary RSS MiB | 1460 (1385–1536) | 685 (674–695) | -53% |
| wt-3 | Stop +0s.store bytes | 16533504 (16359424–16707584) | 17215488 (17199104–17231872) | +4% |
| wt-3 | Stop +0s.store WAL bytes | 7947512 (5986392–9908632) | 2558552 (2492632–2624472) | -68% |
| wt-3 | Stop +0s.code bytes | 12587008 (12582912–12591104) | 13041664 (13029376–13053952) | +4% |
| wt-3 | Stop +0s.code WAL bytes | 25517252 (21028512–30005992) | 2638892 (2612112–2665672) | -90% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1238 (1205–1270) | 542 (522–561) | -56% |
| wt-3 | Stop +120s.pss MiB | 896 (867–924) | 425 (408–442) | -53% |
| wt-3 | Stop +120s.rssPerRoot MiB | 413 (402–423) | 181 (174–187) | -56% |
| wt-3 | Stop +120s.pssPerRoot MiB | 299 (289–308) | 142 (136–147) | -53% |
| wt-3 | Stop +120s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +120s.boundary PSS MiB | 518 (505–531) | 216 (216–217) | -58% |
| wt-3 | Stop +120s.boundary RSS MiB | 734 (721–747) | 261 | -64% |
| wt-3 | Stop +120s.store bytes | 17078272 (17068032–17088512) | 17567744 (17551360–17584128) | +3% |
| wt-3 | Stop +120s.store WAL bytes | 346112 (333752–358472) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12587008 (12582912–12591104) | 13041664 (13029376–13053952) | +4% |
| wt-3 | Stop +120s.code WAL bytes | 25517252 (21028512–30005992) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 734 (720–749) | 82 (81–84) | -89% |
| wt-3 | Stop +420s.pss MiB | 519 (505–533) | 80 (79–81) | -85% |
| wt-3 | Stop +420s.rssPerRoot MiB | 245 (240–250) | 27 (27–28) | -89% |
| wt-3 | Stop +420s.pssPerRoot MiB | 173 (168–178) | 27 (26–27) | -85% |
| wt-3 | Stop +420s.observed children | 2 (1–3) | 4 (2–6) | +100% noise |
| wt-3 | Stop +420s.boundary PSS MiB | 519 (508–531) | 80 (79–81) | -85% |
| wt-3 | Stop +420s.boundary RSS MiB | 735 (723–747) | 82 (81–83) | -89% |
| wt-3 | Stop +420s.store bytes | 17078272 (17068032–17088512) | 17567744 (17551360–17584128) | +3% |
| wt-3 | Stop +420s.store WAL bytes | 346112 (333752–358472) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12587008 (12582912–12591104) | 13041664 (13029376–13053952) | +4% |
| wt-3 | Stop +420s.code WAL bytes | 25517252 (21028512–30005992) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 36650 (32254–41046) | 27358 (26823–27893) | -25% |
| wt-3 | session.pushRecovery.p50 ms | 1384 (1347–1422) | 1133 (1105–1161) | -18% |
| wt-3 | clone.idle CPU % | 2.4 (1.8–3.1) | 2.1 (2.0–2.2) | -13% noise |
| wt-3 | clone.session CPU s | 762 (689–835) | 641 (610–672) | -16% |
| wt-3 | clone.session CPU s/root | 254 (230–278) | 214 (203–224) | -16% |
| wt-3 | res.cpuPerEdit | 13 (12–15) | 11 (11–12) | -16% |
| wt-3 | cmd.impact.s | 0.5 (0.4–0.5) | 0.1 | -86% |
| wt-3 | res.impact.rss | 128 (127–129) | unknown |  |
| wt-3 | store.longWrites | 7.5 (6–9) | 0 | -100% |
| wt-3 | store.longWrite.maxMs | 436 (433–438) | 0 | -100% |
| wt-3 | score | 64 (63–65) | 95 | +48% |

## Diagnostics (not compared)

- wt-3@ts-19528162af80-r1: {"lockFailures":0,"storeExecutionMs":5804,"hookWriteWait":{"seen":true,"taken":157,"p95MaxMs":43,"maxMs":43,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-19528162af80-r1: {"windows":{"stop+0":{"main":{"commits":649,"committedChanges":696544,"busyAttempts":0,"busyUs":0,"waitUs":136337,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1085,"committedChanges":102999,"busyAttempts":0,"busyUs":0,"waitUs":261586,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":966,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1795,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":64,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":5,"committedChanges":1025672,"waitUs":742979,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":91785}
- wt-3@rust-19528162af80-r2: {"windows":{"stop+0":{"main":{"commits":649,"committedChanges":692585,"busyAttempts":0,"busyUs":0,"waitUs":356939,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1088,"committedChanges":103007,"busyAttempts":0,"busyUs":0,"waitUs":217366,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":836,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":3818,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":1021721,"waitUs":992648,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":125690}
- wt-3@ts-19528162af80-r2: {"lockFailures":0,"storeExecutionMs":6264,"hookWriteWait":{"seen":true,"taken":159,"p95MaxMs":328,"maxMs":328,"longWaitsMs":[328,269]},"sqliteBusyUs":null}
