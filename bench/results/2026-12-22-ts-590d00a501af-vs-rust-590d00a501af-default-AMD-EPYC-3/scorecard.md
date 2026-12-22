# Squeal paired benchmark (squeal-pair/1)

ts-590d00a501af vs rust-590d00a501af · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1712/1762/1681. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS**

- ref@ts-590d00a501af-r1 outside healthy limits: hook.preToolUse.p95 141 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 173 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.46 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@rust-590d00a501af-r1 outside healthy limits: hook.preToolUse.p95 131 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 360 ms (healthy ≤ 80 ms)
- ref@rust-590d00a501af-r2 outside healthy limits: hook.preToolUse.p95 131 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 383 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.33 x (healthy ≤ 1.30 x)
- ref@ts-590d00a501af-r2 outside healthy limits: hook.preToolUse.p95 123 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 157 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.43 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- ref@ts-590d00a501af-r3 outside healthy limits: hook.preToolUse.p95 108 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 116 ms (healthy ≤ 80 ms); store.longWrites 1 (healthy ≤ 0)
- ref@rust-590d00a501af-r3 outside healthy limits: hook.preToolUse.p95 123 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 318 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x)
- size-l@rust-590d00a501af-r1 outside healthy limits: hook.preToolUse.p95 382 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1497 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.50 x (healthy ≤ 1.30 x); session.verdict.p50 3950 ms (healthy ≤ 3000 ms); session.broad.verdict 189 s (healthy ≤ 180 s); store.longWrites 1 (healthy ≤ 0)
- size-l@ts-590d00a501af-r1 outside healthy limits: hook.preToolUse.p95 120 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 314 ms (healthy ≤ 80 ms); cmd.status.p95 302 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.42 x (healthy ≤ 1.30 x); session.broad.verdict 210 s (healthy ≤ 180 s); res.treeRss.max 1204 MiB (healthy ≤ 1200 MiB); store.longWrites 17 (healthy ≤ 0)
- size-l@ts-590d00a501af-r2 outside healthy limits: hook.preToolUse.p95 115 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 336 ms (healthy ≤ 80 ms); session.broad.verdict 182 s (healthy ≤ 180 s); store.longWrites 14 (healthy ≤ 0)
- size-l@rust-590d00a501af-r2 outside healthy limits: hook.preToolUse.p95 324 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1199 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.41 x (healthy ≤ 1.30 x); session.verdict.p50 4082 ms (healthy ≤ 3000 ms)
- size-l@rust-590d00a501af-r3 outside healthy limits: hook.preToolUse.p95 340 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1390 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.40 x (healthy ≤ 1.30 x); session.verdict.p50 4092 ms (healthy ≤ 3000 ms); session.broad.verdict 204 s (healthy ≤ 180 s); store.longWrites 2 (healthy ≤ 0)
- size-l@ts-590d00a501af-r3 outside healthy limits: hook.preToolUse.p95 90 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 253 ms (healthy ≤ 80 ms); session.broad.verdict 204 s (healthy ≤ 180 s); store.longWrites 17 (healthy ≤ 0)

## Matched repetitions

| Cell | Metric | ts-590d00a501af | rust-590d00a501af | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 73 (67–85) | 111 (98–119) | +52% |
| ref | hook.preToolUse.p95 | 124 (108–141) | 128 (123–131) | +3% noise |
| ref | hook.preToolUse.p99 | 144 (138–154) | 134 (126–144) | -7% noise |
| ref | hook.preToolUse.max | 149 (144–157) | 136 (126–148) | -9% noise |
| ref | hook.postToolBatch.p50 | 96 (89–109) | 297 (269–315) | +207% |
| ref | hook.postToolBatch.p95 | 148 (116–173) | 353 (318–383) | +138% |
| ref | hook.postToolBatch.p99 | 163 (139–186) | 399 (359–427) | +145% |
| ref | hook.postToolBatch.max | 168 (147–191) | 415 (372–443) | +147% |
| ref | hook.sessionStart.max | 137 (123–160) | 177 (169–190) | +29% |
| ref | hook.stop.max | 152 (141–164) | 147 (116–187) | -3% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 219 (184–283) | 57 (52–66) | -74% |
| ref | cmd.statusJson.p95 | 207 (175–260) | 53 (49–60) | -74% |
| ref | cmd.start.main | 492 (475–519) | 148 (97–226) | -70% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.4 (1.2–1.5) | 1.3 | -4% noise |
| ref | cmd.runAll | 53 (46–59) | 57 (52–60) | +8% noise |
| ref | cold.analysisSettle ms | 622 (152–1521) | 1116 (1106–1124) | +79% noise |
| ref | session.pushFail.p50 | 1217 (1177–1261) | 1444 (1411–1461) | +19% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1629 (1548–1753) | 1631 (1572–1675) | +0% noise |
| ref | session.verdict.p95 | 4977 (4569–5741) | 4474 (3998–4731) | -10% noise |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 50 (47–52) | 50 (45–55) | +1% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 493 (475–519) | 149 (98–226) | -70% |
| ref | cold.returned ms | 493 (475–519) | 149 (98–226) | -70% |
| ref | cold.publication ms | 3344 (2823–4205) | 5556 (4407–7244) | +66% |
| ref | cold.firstResult ms | 23266 (20301–25661) | 27198 (24477–29802) | +17% noise |
| ref | cold.settled ms | 54070 (46332–60988) | 58668 (53601–61587) | +9% noise |
| ref | cold.quiet ms | 56075 (48332–62989) | 60669 (55602–63588) | +8% noise |
| ref | peak.rss MiB | 945 (928–963) | 644 (641–647) | -32% |
| ref | peak.pss MiB | 637 (615–661) | 417 (416–419) | -35% |
| ref | peak.rssPerRoot MiB | 945 (928–963) | 644 (641–647) | -32% |
| ref | peak.pssPerRoot MiB | 637 (615–661) | 417 (416–419) | -35% |
| ref | idle.rss MiB | 577 (568–594) | 231 (219–240) | -60% |
| ref | idle.pss MiB | 435 (426–452) | 192 (179–200) | -56% |
| ref | idle.rssPerRoot MiB | 577 (568–594) | 231 (219–240) | -60% |
| ref | idle.pssPerRoot MiB | 435 (426–452) | 192 (179–200) | -56% |
| ref | foreground peak.rss MiB | 135 (133–138) | 27 | -80% |
| ref | foreground peak.pss MiB | 88 (87–91) | 20 | -77% |
| ref | foreground peak.rssPerRoot MiB | 135 (133–138) | 27 | -80% |
| ref | foreground peak.pssPerRoot MiB | 88 (87–91) | 20 | -77% |
| ref | Stop +0s.rss MiB | 613 (588–635) | 324 (320–328) | -47% |
| ref | Stop +0s.pss MiB | 469 (443–493) | 285 (280–288) | -39% |
| ref | Stop +0s.rssPerRoot MiB | 613 (588–635) | 324 (320–328) | -47% |
| ref | Stop +0s.pssPerRoot MiB | 469 (443–493) | 285 (280–288) | -39% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 469 (443–493) | 285 (280–288) | -39% |
| ref | Stop +0s.boundary RSS MiB | 613 (588–635) | 324 (320–328) | -47% |
| ref | Stop +0s.store bytes | 7312725 (7180288–7553024) | 7308629 (7282688–7348224) | -0% noise |
| ref | Stop +0s.store WAL bytes | 5905365 (4569112–7053472) | 2178139 (2105352–2294872) | -63% |
| ref | Stop +0s.code bytes | 6901760 | 7393280 (7385088–7401472) | +7% |
| ref | Stop +0s.code WAL bytes | 12707485 (9686152–14255232) | 2362165 (2331952–2385512) | -81% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 9373 (8763–10292) | 8843 (8037–9441) | -6% noise |
| ref | session.pushRecovery.p50 ms | 1207 (1188–1237) | 1428 (1388–1460) | +18% |
| ref | clone.idle CPU % | 0.5 (0.2–0.6) | 0.8 (0.7–0.9) | +69% |
| ref | clone.session CPU s | 224 (213–240) | 227 (208–244) | +1% noise |
| ref | clone.session CPU s/root | 224 (213–240) | 227 (208–244) | +1% noise |
| ref | res.cpuPerEdit | 12 (11–13) | 12 (11–13) | +1% noise |
| ref | cmd.impact.s | 0.3 | 0.1 | -81% |
| ref | res.impact.rss | 146 (141–151) | unknown |  |
| ref | store.longWrites | 1.3 (1–2) | 0 | -100% |
| ref | store.longWrite.maxMs | 303 (298–308) | 0 | -100% |
| ref | score | 83 (83–85) | 91 (90–93) | +9% |
| size-l | hook.preToolUse.p50 | 71 (65–78) | 309 (287–337) | +336% |
| size-l | hook.preToolUse.p95 | 108 (90–120) | 349 (324–382) | +222% |
| size-l | hook.preToolUse.p99 | 224 (177–256) | 377 (347–410) | +68% |
| size-l | hook.preToolUse.max | 253 (198–291) | 384 (349–417) | +52% |
| size-l | hook.postToolBatch.p50 | 104 (87–114) | 942 (774–1041) | +805% |
| size-l | hook.postToolBatch.p95 | 301 (253–336) | 1362 (1199–1497) | +353% |
| size-l | hook.postToolBatch.p99 | 335 (266–380) | 1497 (1371–1705) | +347% |
| size-l | hook.postToolBatch.max | 344 (267–402) | 1538 (1413–1776) | +347% |
| size-l | hook.sessionStart.max | 266 (223–294) | 593 (521–656) | +123% |
| size-l | hook.stop.max | 286 (196–345) | 418 (342–482) | +46% noise |
| size-l | hook.overTimeout | 0 | 0 |  |
| size-l | cmd.status.p95 | 266 (207–302) | 167 (162–170) | -37% |
| size-l | cmd.statusJson.p95 | 246 (205–269) | 175 (170–180) | -29% |
| size-l | cmd.start.main | 527 (474–592) | 156 (143–174) | -70% |
| size-l | cmd.start.others.max | unknown | unknown |  |
| size-l | cmd.runAll.overhead | 1.3 (1.3–1.4) | 1.4 (1.4–1.5) | +10% noise |
| size-l | cmd.runAll | 202 (195–213) | 212 (187–238) | +5% noise |
| size-l | cold.analysisSettle ms | 2259 (1504–2644) | 1286 (1240–1320) | -43% |
| size-l | session.pushFail.p50 | 1370 (1307–1428) | 2359 (2201–2501) | +72% |
| size-l | session.pushFail.missed | 0 | 0 |  |
| size-l | session.pushRecovery.missed | 0 | 0 |  |
| size-l | session.verdict.p50 | 2317 (2231–2386) | 4041 (3950–4092) | +74% |
| size-l | session.verdict.p95 | 5590 (4865–5962) | 6971 (5932–8363) | +25% noise |
| size-l | session.verdict.within60s | 100 | 100 | +0% noise |
| size-l | session.verdict.wrong | 0 | 0 |  |
| size-l | session.broad.verdict | 199 (182–210) | 190 (177–204) | -5% noise |
| size-l | notice.falseAlarm | 0 | 0 |  |
| size-l | notice.unnamed | 0 | 0 |  |
| size-l | notice.wrongTest | 0 | 0 |  |
| size-l | notice.wrongSession | 0 | 0 |  |
| size-l | cold.ready ms | 527 (474–593) | 156 (143–175) | -70% |
| size-l | cold.returned ms | 527 (474–593) | 156 (143–175) | -70% |
| size-l | cold.publication ms | 9408 (8409–11009) | 9349 (6815–12422) | -1% noise |
| size-l | cold.firstResult ms | 30372 (29439–32044) | 29345 (24668–33895) | -3% noise |
| size-l | cold.settled ms | 204562 (198303–214864) | 213357 (188669–239821) | +4% noise |
| size-l | cold.quiet ms | 206562 (200303–216865) | 215358 (190670–241821) | +4% noise |
| size-l | peak.rss MiB | 1186 (1175–1204) | 771 (769–773) | -35% |
| size-l | peak.pss MiB | 894 (882–915) | 544 (540–548) | -39% |
| size-l | peak.rssPerRoot MiB | 1186 (1175–1204) | 771 (769–773) | -35% |
| size-l | peak.pssPerRoot MiB | 894 (882–915) | 544 (540–548) | -39% |
| size-l | idle.rss MiB | 788 (736–848) | 385 (379–395) | -51% |
| size-l | idle.pss MiB | 645 (593–705) | 346 (340–355) | -46% |
| size-l | idle.rssPerRoot MiB | 788 (736–848) | 385 (379–395) | -51% |
| size-l | idle.pssPerRoot MiB | 645 (593–705) | 346 (340–355) | -46% |
| size-l | foreground peak.rss MiB | 240 (229–259) | 48 (47–51) | -80% |
| size-l | foreground peak.pss MiB | 193 (182–212) | 41 (40–44) | -79% |
| size-l | foreground peak.rssPerRoot MiB | 240 (229–259) | 48 (47–51) | -80% |
| size-l | foreground peak.pssPerRoot MiB | 193 (182–212) | 41 (40–44) | -79% |
| size-l | Stop +0s.rss MiB | 861 (832–882) | 466 (447–477) | -46% |
| size-l | Stop +0s.pss MiB | 717 (687–736) | 426 (408–438) | -41% |
| size-l | Stop +0s.rssPerRoot MiB | 861 (832–882) | 466 (447–477) | -46% |
| size-l | Stop +0s.pssPerRoot MiB | 717 (687–736) | 426 (408–438) | -41% |
| size-l | Stop +0s.observed children | 1 | 1 | +0% noise |
| size-l | Stop +0s.boundary PSS MiB | 717 (687–737) | 426 (408–438) | -41% |
| size-l | Stop +0s.boundary RSS MiB | 861 (832–882) | 466 (447–477) | -46% |
| size-l | Stop +0s.store bytes | 24823125 (24489984–25329664) | 25754283 (25735168–25776128) | +4% |
| size-l | Stop +0s.store WAL bytes | 7626152 (7440752–7860992) | 3727259 (16512–5673272) | -51% |
| size-l | Stop +0s.code bytes | 27254784 (27213824–27295744) | 28210517 (28200960–28217344) | +4% |
| size-l | Stop +0s.code WAL bytes | 30850592 (26631712–38390192) | 4065088 (0–6155312) | -87% |
| size-l | Stop +0s.lint bytes | unknown | 49152 |  |
| size-l | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-l | wait.p95 ms | 24747 (23413–26170) | 24059 (22166–25087) | -3% noise |
| size-l | session.pushRecovery.p50 ms | 1332 (1254–1415) | 2518 (2330–2661) | +89% |
| size-l | clone.idle CPU % | 0.9 (0.7–1.0) | 0.9 (0.8–1.0) | +3% noise |
| size-l | clone.session CPU s | 659 (621–689) | 670 (622–710) | +2% noise |
| size-l | clone.session CPU s/root | 659 (621–689) | 670 (622–710) | +2% noise |
| size-l | res.cpuPerEdit | 35 (33–36) | 35 (33–37) | +2% noise |
| size-l | cmd.impact.s | 0.8 (0.7–1.0) | 0.2 (0.1–0.2) | -81% |
| size-l | res.impact.rss | 219 (206–230) | 22 (19–25) | -90% |
| size-l | store.longWrites | 16 (14–17) | 1 (0–2) | -94% |
| size-l | store.longWrite.maxMs | 1352 (1217–1511) | 174 (0–265) | -87% |
| size-l | score | 66 (56–71) | 78 (74–86) | +18% |

## Diagnostics (not compared)

- ref@ts-590d00a501af-r1: {"lockFailures":0,"storeExecutionMs":1750,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":11,"maxMs":11,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-590d00a501af-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":35402,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36352,"busyAttempts":0,"busyUs":0,"waitUs":51243,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658431,"waitUs":158451,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":85689}
- ref@rust-590d00a501af-r2: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":37668,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":62339,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658427,"waitUs":128284,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":75796}
- ref@ts-590d00a501af-r2: {"lockFailures":0,"storeExecutionMs":1341,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":9,"maxMs":9,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-590d00a501af-r3: {"lockFailures":0,"storeExecutionMs":1147,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":1,"maxMs":1,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-590d00a501af-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":23551,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36356,"busyAttempts":0,"busyUs":0,"waitUs":61078,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":658435,"waitUs":104943,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":62333}
- size-l@rust-590d00a501af-r1: {"windows":{"stop+0":{"main":{"commits":244,"committedChanges":2091279,"busyAttempts":0,"busyUs":0,"waitUs":82246,"checkpointBusy":7,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":444,"committedChanges":130055,"busyAttempts":0,"busyUs":0,"waitUs":112003,"checkpointBusy":5,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":13,"committedChanges":2651390,"waitUs":370990,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"results","root":"6135305bbe36cea3","mode":"immediate","holdUs":265264,"changes":6273,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":265264}
- size-l@ts-590d00a501af-r1: {"lockFailures":0,"storeExecutionMs":5610,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":52,"maxMs":52,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-590d00a501af-r2: {"lockFailures":0,"storeExecutionMs":4475,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":48,"maxMs":48,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-590d00a501af-r2: {"windows":{"stop+0":{"main":{"commits":248,"committedChanges":2091573,"busyAttempts":0,"busyUs":0,"waitUs":13619,"checkpointBusy":4,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":449,"committedChanges":130060,"busyAttempts":0,"busyUs":0,"waitUs":86537,"checkpointBusy":5,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":9,"committedChanges":2651689,"waitUs":268370,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":231971}
- size-l@rust-590d00a501af-r3: {"windows":{"stop+0":{"main":{"commits":245,"committedChanges":2091300,"busyAttempts":0,"busyUs":0,"waitUs":27906,"checkpointBusy":3,"holdsOver250ms":2,"writeHoldsOver250ms":2},"code":{"commits":447,"committedChanges":130064,"busyAttempts":0,"busyUs":0,"waitUs":117641,"checkpointBusy":6,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":10,"committedChanges":2651420,"waitUs":292201,"holdsOver250ms":2,"recentHolds":{"main":[{"kind":"reconcile","root":"6135305bbe36cea3","mode":"immediate","holdUs":252690,"changes":55832,"rollback":false},{"kind":"results","root":"6135305bbe36cea3","mode":"immediate","holdUs":255794,"changes":6401,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":255794}
- size-l@ts-590d00a501af-r3: {"lockFailures":0,"storeExecutionMs":5325,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":22,"maxMs":22,"longWaitsMs":[]},"sqliteBusyUs":null}
