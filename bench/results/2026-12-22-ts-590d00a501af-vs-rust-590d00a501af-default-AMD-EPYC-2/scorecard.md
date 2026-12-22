# Squeal paired benchmark (squeal-pair/1)

ts-590d00a501af vs rust-590d00a501af · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1743/1722/1763. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS**

- wt-3@ts-590d00a501af-r1 outside healthy limits: hook.preToolUse.p95 147 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 228 ms (healthy ≤ 80 ms); cmd.statusJson.p95 359 ms (healthy ≤ 300 ms); store.longWrites 6 (healthy ≤ 0)
- wt-3@rust-590d00a501af-r1 outside healthy limits: hook.preToolUse.p95 297 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 783 ms (healthy ≤ 80 ms)
- wt-3@rust-590d00a501af-r2 outside healthy limits: hook.preToolUse.p95 417 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 645 ms (healthy ≤ 80 ms)
- wt-3@ts-590d00a501af-r2 outside healthy limits: hook.preToolUse.p95 177 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 294 ms (healthy ≤ 80 ms); cmd.status.p95 326 ms (healthy ≤ 300 ms); cmd.statusJson.p95 300 ms (healthy ≤ 300 ms); store.longWrites 8 (healthy ≤ 0)
- wt-3@ts-590d00a501af-r3 outside healthy limits: hook.preToolUse.p95 116 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 148 ms (healthy ≤ 80 ms); store.longWrites 5 (healthy ≤ 0)
- wt-3@rust-590d00a501af-r3 outside healthy limits: hook.preToolUse.p95 170 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 453 ms (healthy ≤ 80 ms)

## Matched repetitions

| Cell | Metric | ts-590d00a501af | rust-590d00a501af | Δ% |
|---|---|---:|---:|---:|
| wt-3 | hook.preToolUse.p50 | 82 (64–98) | 130 (98–148) | +58% |
| wt-3 | hook.preToolUse.p95 | 147 (116–177) | 295 (170–417) | +101% noise |
| wt-3 | hook.preToolUse.p99 | 188 (126–276) | 405 (283–575) | +116% |
| wt-3 | hook.preToolUse.max | 197 (134–290) | 454 (305–692) | +130% |
| wt-3 | hook.postToolBatch.p50 | 118 (82–144) | 312 (236–350) | +164% |
| wt-3 | hook.postToolBatch.p95 | 224 (148–294) | 627 (453–783) | +180% |
| wt-3 | hook.postToolBatch.p99 | 270 (188–354) | 790 (669–875) | +193% |
| wt-3 | hook.postToolBatch.max | 302 (213–379) | 906 (762–1027) | +201% |
| wt-3 | hook.sessionStart.max | 159 (140–172) | 186 (162–199) | +17% noise |
| wt-3 | hook.stop.max | 198 (138–272) | 190 (128–232) | -4% noise |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 260 (185–326) | 81 (44–109) | -69% |
| wt-3 | cmd.statusJson.p95 | 284 (192–359) | 79 (49–111) | -72% |
| wt-3 | cmd.start.main | 567 (408–744) | 92 (81–99) | -84% |
| wt-3 | cmd.start.others.max | 338 (331–350) | 103 (63–124) | -70% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 56 (43–67) | 50 (41–58) | -9% noise |
| wt-3 | cold.analysisSettle ms | 547 (114–1372) | 1095 (1064–1115) | +100% noise |
| wt-3 | session.pushFail.p50 | 1341 (1205–1501) | 1476 (1358–1538) | +10% noise |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1638 (1542–1755) | 1354 (999–1690) | -17% noise |
| wt-3 | session.verdict.p95 | 6273 (4626–7483) | 4917 (3160–5878) | -22% noise |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 154 (124–176) | 125 (98–139) | -19% noise |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 568 (408–745) | 93 (81–99) | -84% |
| wt-3 | cold.returned ms | 568 (408–745) | 93 (81–99) | -84% |
| wt-3 | cold.publication ms | 4353 (2605–5410) | 2336 (1603–2803) | -46% noise |
| wt-3 | cold.firstResult ms | 25519 (18429–32094) | 21133 (17449–23275) | -17% noise |
| wt-3 | cold.settled ms | 56820 (43089–69196) | 51626 (42254–58804) | -9% noise |
| wt-3 | cold.quiet ms | 58822 (45090–71201) | 53627 (44255–60805) | -9% noise |
| wt-3 | warm.ready ms | 338 (331–350) | 103 (63–124) | -70% |
| wt-3 | warm.returned ms | 338 (331–350) | 103 (63–124) | -70% |
| wt-3 | warm.publication ms | 1550 (1323–1827) | 3939 (2450–4716) | +154% |
| wt-3 | warm.firstResult ms | 1550 (1323–1827) | 3939 (2450–4716) | +154% |
| wt-3 | warm.settled ms | 3260 (3149–3346) | 5049 (3498–5863) | +55% |
| wt-3 | warm.quiet ms | 6609 (5149–9378) | 7802 (5558–9995) | +18% noise |
| wt-3 | peak.rss MiB | 1963 (1896–2057) | 1279 (1268–1295) | -35% |
| wt-3 | peak.pss MiB | 1300 (1262–1340) | 742 (729–757) | -43% |
| wt-3 | peak.rssPerRoot MiB | 654 (632–686) | 426 (423–432) | -35% |
| wt-3 | peak.pssPerRoot MiB | 433 (421–447) | 247 (243–252) | -43% |
| wt-3 | idle.rss MiB | 1468 (1380–1550) | 613 (606–620) | -58% |
| wt-3 | idle.pss MiB | 1104 (1015–1186) | 473 (467–481) | -57% |
| wt-3 | idle.rssPerRoot MiB | 489 (460–517) | 204 (202–207) | -58% |
| wt-3 | idle.pssPerRoot MiB | 368 (338–395) | 158 (156–160) | -57% |
| wt-3 | foreground peak.rss MiB | 420 (417–425) | 75 (74–75) | -82% |
| wt-3 | foreground peak.pss MiB | 267 (264–272) | 41 (41–42) | -84% |
| wt-3 | foreground peak.rssPerRoot MiB | 420 (417–425) | 75 (74–75) | -82% |
| wt-3 | foreground peak.pssPerRoot MiB | 267 (264–272) | 41 (41–42) | -84% |
| wt-3 | Stop +0s.rss MiB | 1463 (1388–1503) | 717 (691–751) | -51% |
| wt-3 | Stop +0s.pss MiB | 1085 (1010–1126) | 569 (544–604) | -47% |
| wt-3 | Stop +0s.rssPerRoot MiB | 488 (463–501) | 239 (230–250) | -51% |
| wt-3 | Stop +0s.pssPerRoot MiB | 362 (337–375) | 190 (181–201) | -47% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1085 (1010–1126) | 569 (544–604) | -47% |
| wt-3 | Stop +0s.boundary RSS MiB | 1463 (1388–1503) | 717 (691–751) | -51% |
| wt-3 | Stop +0s.store bytes | 16438613 (15929344–17068032) | 17128107 (17096704–17149952) | +4% |
| wt-3 | Stop +0s.store WAL bytes | 6178659 (4618552–7795072) | 2628592 (2496752–2743952) | -57% |
| wt-3 | Stop +0s.code bytes | 12589739 (12582912–12599296) | 13062144 (13058048–13066240) | +4% |
| wt-3 | Stop +0s.code WAL bytes | 20304765 (16933232–26722352) | 2588765 (2521472–2649192) | -87% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1234 (1185–1266) | 581 (574–591) | -53% |
| wt-3 | Stop +120s.pss MiB | 894 (846–932) | 454 (450–459) | -49% |
| wt-3 | Stop +120s.rssPerRoot MiB | 411 (395–422) | 194 (191–197) | -53% |
| wt-3 | Stop +120s.pssPerRoot MiB | 298 (282–311) | 151 (150–153) | -49% |
| wt-3 | Stop +120s.observed children | 4 (3–5) | 3 | -25% noise |
| wt-3 | Stop +120s.boundary PSS MiB | 502 (484–535) | 212 (209–215) | -58% |
| wt-3 | Stop +120s.boundary RSS MiB | 718 (700–751) | 256 (253–260) | -64% |
| wt-3 | Stop +120s.store bytes | 17058475 (17035264–17072128) | 17470805 (17424384–17514496) | +2% |
| wt-3 | Stop +120s.store WAL bytes | 230752 (94792–412032) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12589739 (12582912–12599296) | 13062144 (13058048–13066240) | +4% |
| wt-3 | Stop +120s.code WAL bytes | 20304765 (16933232–26722352) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 714 (701–735) | 77 | -89% |
| wt-3 | Stop +420s.pss MiB | 498 (485–519) | 75 | -85% |
| wt-3 | Stop +420s.rssPerRoot MiB | 238 (234–245) | 26 | -89% |
| wt-3 | Stop +420s.pssPerRoot MiB | 166 (162–173) | 25 | -85% |
| wt-3 | Stop +420s.observed children | 0.3 (0–1) | 0.7 (0–1) | +100% noise |
| wt-3 | Stop +420s.boundary PSS MiB | 497 (486–518) | 75 (74–75) | -85% |
| wt-3 | Stop +420s.boundary RSS MiB | 713 (702–734) | 77 (76–77) | -89% |
| wt-3 | Stop +420s.store bytes | 17058475 (17035264–17072128) | 17470805 (17424384–17514496) | +2% |
| wt-3 | Stop +420s.store WAL bytes | 230752 (94792–412032) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12589739 (12582912–12599296) | 13062144 (13058048–13066240) | +4% |
| wt-3 | Stop +420s.code WAL bytes | 20304765 (16933232–26722352) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 29322 (20296–36704) | 25850 (20809–29277) | -12% noise |
| wt-3 | session.pushRecovery.p50 ms | 1266 (1190–1339) | 1493 (1354–1585) | +18% |
| wt-3 | clone.idle CPU % | 1.6 (1.2–1.9) | 2.0 (1.3–2.5) | +23% noise |
| wt-3 | clone.session CPU s | 655 (551–738) | 627 (508–692) | -4% noise |
| wt-3 | clone.session CPU s/root | 218 (184–246) | 209 (169–231) | -4% noise |
| wt-3 | res.cpuPerEdit | 11 (9.7–13) | 11 (8.9–12) | -4% noise |
| wt-3 | cmd.impact.s | 0.3 (0.2–0.5) | 0.1 (0.0–0.1) | -80% |
| wt-3 | res.impact.rss | 137 (129–144) | unknown |  |
| wt-3 | store.longWrites | 6.3 (5–8) | 0 | -100% |
| wt-3 | store.longWrite.maxMs | 443 (331–514) | 0 | -100% |
| wt-3 | score | 71 (68–75) | 91 (90–93) | +28% |

## Diagnostics (not compared)

- wt-3@ts-590d00a501af-r1: {"lockFailures":0,"storeExecutionMs":3929,"hookWriteWait":{"seen":true,"taken":153,"p95MaxMs":12,"maxMs":12,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-590d00a501af-r1: {"windows":{"stop+0":{"main":{"commits":717,"committedChanges":1587863,"busyAttempts":0,"busyUs":0,"waitUs":658620,"checkpointBusy":4,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1081,"committedChanges":107013,"busyAttempts":0,"busyUs":0,"waitUs":540415,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":468,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1289,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":6,"committedChanges":1925505,"waitUs":1600868,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":135952}
- wt-3@rust-590d00a501af-r2: {"windows":{"stop+0":{"main":{"commits":714,"committedChanges":1586288,"busyAttempts":0,"busyUs":0,"waitUs":714791,"checkpointBusy":8,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1073,"committedChanges":107009,"busyAttempts":0,"busyUs":0,"waitUs":505734,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1664,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1732,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":10,"committedChanges":1923926,"waitUs":1551087,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":205223}
- wt-3@ts-590d00a501af-r2: {"lockFailures":0,"storeExecutionMs":5546,"hookWriteWait":{"seen":true,"taken":157,"p95MaxMs":30,"maxMs":30,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-590d00a501af-r3: {"lockFailures":0,"storeExecutionMs":2632,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":9,"maxMs":9,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-590d00a501af-r3: {"windows":{"stop+0":{"main":{"commits":706,"committedChanges":1583643,"busyAttempts":0,"busyUs":0,"waitUs":307417,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1082,"committedChanges":106990,"busyAttempts":0,"busyUs":0,"waitUs":417849,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":309,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":979,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":1921262,"waitUs":971039,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":121585}
