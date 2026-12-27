# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-3b58e6028086 · default · Node v26.13.0 · AMD EPYC 9355P 32-Core Processor
Calibration SHA-256 (MiB/s): 1787/1801/1786. Installed: {"p100":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS**

- size-s@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 88 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 98 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.55 x (healthy ≤ 1.30 x)
- size-s@rust-3b58e6028086-r1 outside healthy limits: cmd.runAll.overhead 1.40 x (healthy ≤ 1.30 x)
- size-s@rust-3b58e6028086-r2 outside healthy limits: cmd.runAll.overhead 1.33 x (healthy ≤ 1.30 x)
- size-s@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 91 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 107 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.46 x (healthy ≤ 1.30 x)
- size-s@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 92 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 110 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.50 x (healthy ≤ 1.30 x)
- load-50@rust-3b58e6028086-r1 outside healthy limits: hook.preToolUse.p95 88 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 114 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.44 x (healthy ≤ 1.30 x)
- load-50@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 141 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 186 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.49 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- load-50@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 113 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 201 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.61 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- load-50@rust-3b58e6028086-r2 outside healthy limits: hook.preToolUse.p95 105 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 118 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- load-50@rust-3b58e6028086-r3 outside healthy limits: hook.postToolBatch.p95 100 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.50 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- load-50@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 111 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 183 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.50 x (healthy ≤ 1.30 x)

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-3b58e6028086 | Δ% |
|---|---|---:|---:|---:|
| size-s | hook.preToolUse.p50 | 64 (62–67) | 14 (11–16) | -78% |
| size-s | hook.preToolUse.p95 | 90 (88–92) | 31 (14–53) | -66% |
| size-s | hook.preToolUse.p99 | 100 (90–115) | 44 (16–91) | -56% noise |
| size-s | hook.preToolUse.max | 102 (91–121) | 47 (17–100) | -54% noise |
| size-s | hook.postToolBatch.p50 | 76 (71–80) | 21 (13–26) | -73% |
| size-s | hook.postToolBatch.p95 | 105 (98–110) | 58 (50–62) | -45% |
| size-s | hook.postToolBatch.p99 | 115 (100–126) | 84 (72–107) | -27% noise |
| size-s | hook.postToolBatch.max | 118 (100–131) | 92 (75–126) | -22% noise |
| size-s | hook.sessionStart.max | 113 (98–129) | 75 (61–91) | -34% |
| size-s | hook.stop.max | 131 (103–159) | 83 (58–103) | -36% |
| size-s | hook.overTimeout | 0 | 0 |  |
| size-s | cmd.status.p95 | 161 (154–170) | 24 (18–32) | -85% |
| size-s | cmd.statusJson.p95 | 166 (132–212) | 25 (18–31) | -85% |
| size-s | cmd.start.main | 505 (460–565) | 108 (85–125) | -79% |
| size-s | cmd.start.others.max | unknown | unknown |  |
| size-s | cmd.runAll.overhead | 1.5 (1.5–1.6) | 1.3 (1.3–1.4) | -12% |
| size-s | cmd.runAll | 12 (11–12) | 11 (11–12) | -4% noise |
| size-s | cold.analysisSettle ms | 543 (140–1308) | 1046 (1043–1052) | +93% noise |
| size-s | session.pushFail.p50 | 1164 (1156–1171) | 1069 (1058–1078) | -8% |
| size-s | session.pushFail.missed | 0 | 0 |  |
| size-s | session.pushRecovery.missed | 0 | 0 |  |
| size-s | session.verdict.p50 | 1179 (521–1513) | 550 (505–583) | -53% noise |
| size-s | session.verdict.p95 | 2629 (2073–3117) | 1543 (1291–1802) | -41% |
| size-s | session.verdict.within60s | 100 | 100 | +0% noise |
| size-s | session.verdict.wrong | 0 | 0 |  |
| size-s | session.broad.verdict | 11 (9.6–13) | 9.9 (8.6–11) | -7% noise |
| size-s | notice.falseAlarm | 0 | 0 |  |
| size-s | notice.unnamed | 0 | 0 |  |
| size-s | notice.wrongTest | 0 | 0 |  |
| size-s | notice.wrongSession | 0 | 0 |  |
| size-s | cold.ready ms | 505 (461–565) | 109 (85–125) | -79% |
| size-s | cold.returned ms | 505 (461–565) | 109 (85–125) | -79% |
| size-s | cold.publication ms | 1747 (1618–1816) | 1405 (1003–1809) | -20% noise |
| size-s | cold.firstResult ms | 11784 (11055–12427) | 11289 (10422–11822) | -4% noise |
| size-s | cold.settled ms | 12875 (12014–13438) | 12454 (11673–13031) | -3% noise |
| size-s | cold.quiet ms | 14876 (14015–15439) | 14455 (13673–15033) | -3% noise |
| size-s | peak.rss MiB | 812 (809–813) | 749 (745–755) | -8% |
| size-s | peak.pss MiB | 452 (449–455) | 402 (398–407) | -11% |
| size-s | peak.rssPerRoot MiB | 812 (809–813) | 749 (745–755) | -8% |
| size-s | peak.pssPerRoot MiB | 452 (449–455) | 402 (398–407) | -11% |
| size-s | idle.rss MiB | 459 (452–466) | 207 (204–210) | -55% |
| size-s | idle.pss MiB | 316 (309–323) | 167 (164–170) | -47% |
| size-s | idle.rssPerRoot MiB | 459 (452–466) | 207 (204–210) | -55% |
| size-s | idle.pssPerRoot MiB | 316 (309–323) | 167 (164–170) | -47% |
| size-s | foreground peak.rss MiB | 94 (92–97) | 19 | -79% |
| size-s | foreground peak.pss MiB | 58 (57–59) | 12 | -79% |
| size-s | foreground peak.rssPerRoot MiB | 94 (92–97) | 19 | -79% |
| size-s | foreground peak.pssPerRoot MiB | 58 (57–59) | 12 | -79% |
| size-s | Stop +0s.rss MiB | 460 (458–462) | 281 (232–309) | -39% |
| size-s | Stop +0s.pss MiB | 316 (315–317) | 215 (192–228) | -32% |
| size-s | Stop +0s.rssPerRoot MiB | 460 (458–462) | 281 (232–309) | -39% |
| size-s | Stop +0s.pssPerRoot MiB | 316 (315–317) | 215 (192–228) | -32% |
| size-s | Stop +0s.observed children | 1 | 1.7 (1–2) | +67% noise |
| size-s | Stop +0s.boundary PSS MiB | 316 (315–317) | 215 (192–228) | -32% |
| size-s | Stop +0s.boundary RSS MiB | 460 (458–462) | 281 (232–309) | -39% |
| size-s | Stop +0s.store bytes | 1394005 (1384448–1404928) | 1475925 (1470464–1486848) | +6% |
| size-s | Stop +0s.store WAL bytes | 4854765 (4375472–5236552) | 933899 (931152–935272) | -81% |
| size-s | Stop +0s.code bytes | 1433600 (1429504–1437696) | 1594709 (1593344–1597440) | +11% |
| size-s | Stop +0s.code WAL bytes | 4279339 (4223032–4358992) | 112645 (45352–247232) | -97% |
| size-s | Stop +0s.lint bytes | unknown | 49152 |  |
| size-s | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-s | wait.p95 ms | 3870 (3439–4113) | 2859 (2427–3298) | -26% |
| size-s | session.pushRecovery.p50 ms | 1148 (1144–1154) | 1069 (1055–1077) | -7% |
| size-s | clone.idle CPU % | 0.7 (0.6–0.8) | 0.8 (0.7–0.8) | +16% noise |
| size-s | clone.session CPU s | 51 (49–56) | 51 (44–55) | -2% noise |
| size-s | clone.session CPU s/root | 51 (49–56) | 51 (44–55) | -2% noise |
| size-s | res.cpuPerEdit | 2.7 (2.6–3.0) | 2.7 (2.3–2.9) | -2% noise |
| size-s | cmd.impact.s | 0.2 | 0.0 | -90% |
| size-s | res.impact.rss | 86 (81–94) | unknown |  |
| size-s | store.longWrites | 0 | 0 |  |
| size-s | store.longWrite.maxMs | 0 | 0 |  |
| size-s | score | 93 | 98 (98–100) | +6% |
| load-50 | hook.preToolUse.p50 | 70 (59–86) | 14 (12–15) | -80% |
| load-50 | hook.preToolUse.p95 | 122 (111–141) | 89 (75–105) | -27% |
| load-50 | hook.preToolUse.p99 | 140 (112–180) | 103 (90–127) | -27% noise |
| load-50 | hook.preToolUse.max | 145 (112–190) | 106 (91–132) | -27% noise |
| load-50 | hook.postToolBatch.p50 | 97 (73–125) | 21 (17–23) | -79% |
| load-50 | hook.postToolBatch.p95 | 190 (183–201) | 111 (100–118) | -42% |
| load-50 | hook.postToolBatch.p99 | 215 (206–231) | 120 (114–126) | -44% |
| load-50 | hook.postToolBatch.max | 221 (212–239) | 122 (117–128) | -45% |
| load-50 | hook.sessionStart.max | 183 (120–227) | 235 (184–327) | +28% noise |
| load-50 | hook.stop.max | 198 (101–280) | 143 (120–182) | -28% noise |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 209 (169–259) | 61 (51–72) | -71% |
| load-50 | cmd.statusJson.p95 | 202 (159–246) | 55 (44–66) | -73% |
| load-50 | cmd.start.main | 587 (490–734) | 379 (91–913) | -35% noise |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.5 (1.5–1.6) | 1.4 (1.3–1.5) | -7% noise |
| load-50 | cmd.runAll | 72 (66–77) | 68 (68–69) | -5% noise |
| load-50 | cold.analysisSettle ms | 983 (163–1432) | 759 (55–1125) | -23% noise |
| load-50 | session.pushFail.p50 | 1254 (1226–1269) | 1117 (1101–1139) | -11% |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 1941 (1569–2165) | 1196 (1044–1328) | -38% |
| load-50 | session.verdict.p95 | 6036 (5147–6760) | 5647 (5103–6087) | -6% noise |
| load-50 | session.verdict.within60s | 100 | 100 | +0% noise |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 120 (91–135) | 101 (93–107) | -16% noise |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 587 (490–734) | 379 (91–913) | -35% noise |
| load-50 | cold.returned ms | 587 (490–734) | 379 (91–913) | -35% noise |
| load-50 | cold.publication ms | 3672 (3204–4006) | 2742 (2604–2821) | -25% |
| load-50 | cold.firstResult ms | 32100 (28903–35492) | 29019 (28463–29946) | -10% noise |
| load-50 | cold.settled ms | 73524 (67937–77852) | 69294 (68714–69611) | -6% noise |
| load-50 | cold.quiet ms | 75524 (69937–79852) | 71295 (70715–71611) | -6% noise |
| load-50 | peak.rss MiB | 947 (927–958) | 799 (794–804) | -16% |
| load-50 | peak.pss MiB | 599 (592–609) | 451 (446–456) | -25% |
| load-50 | peak.rssPerRoot MiB | 947 (927–958) | 799 (794–804) | -16% |
| load-50 | peak.pssPerRoot MiB | 599 (592–609) | 451 (446–456) | -25% |
| load-50 | idle.rss MiB | 554 (550–557) | 239 (232–246) | -57% |
| load-50 | idle.pss MiB | 410 (406–414) | 198 (192–205) | -52% |
| load-50 | idle.rssPerRoot MiB | 554 (550–557) | 239 (232–246) | -57% |
| load-50 | idle.pssPerRoot MiB | 410 (406–414) | 198 (192–205) | -52% |
| load-50 | foreground peak.rss MiB | 141 (140–141) | 28 (27–28) | -80% |
| load-50 | foreground peak.pss MiB | 93 (93–94) | 21 (20–21) | -78% |
| load-50 | foreground peak.rssPerRoot MiB | 141 (140–141) | 28 (27–28) | -80% |
| load-50 | foreground peak.pssPerRoot MiB | 93 (93–94) | 21 (20–21) | -78% |
| load-50 | Stop +0s.rss MiB | 618 (609–633) | 300 (293–309) | -51% |
| load-50 | Stop +0s.pss MiB | 473 (465–487) | 260 (253–269) | -45% |
| load-50 | Stop +0s.rssPerRoot MiB | 618 (609–633) | 300 (293–309) | -51% |
| load-50 | Stop +0s.pssPerRoot MiB | 473 (465–487) | 260 (253–269) | -45% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% noise |
| load-50 | Stop +0s.boundary PSS MiB | 473 (465–487) | 260 (253–269) | -45% |
| load-50 | Stop +0s.boundary RSS MiB | 618 (609–633) | 300 (293–309) | -51% |
| load-50 | Stop +0s.store bytes | 7166635 (7151616–7188480) | 7473835 (7442432–7495680) | +4% |
| load-50 | Stop +0s.store WAL bytes | 4732539 (4420792–4956392) | 2316845 (2224832–2381392) | -51% |
| load-50 | Stop +0s.code bytes | 6897664 (6893568–6905856) | 7385088 (7380992–7389184) | +7% |
| load-50 | Stop +0s.code WAL bytes | 10381059 (7692072–14551872) | 2377272 (2311352–2426712) | -77% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 17650 (14085–19471) | 15456 (14253–16105) | -12% noise |
| load-50 | session.pushRecovery.p50 ms | 1235 (1193–1265) | 1109 (1096–1122) | -10% |
| load-50 | clone.idle CPU % | 0.5 (0.4–0.7) | 0.5 (0.4–0.5) | -8% noise |
| load-50 | clone.session CPU s | 197 (171–213) | 191 (175–201) | -3% noise |
| load-50 | clone.session CPU s/root | 197 (171–213) | 191 (175–201) | -3% noise |
| load-50 | res.cpuPerEdit | 10 (9.0–11) | 10 (9.2–11) | -3% noise |
| load-50 | cmd.impact.s | 0.3 (0.3–0.4) | 0.1 | -82% |
| load-50 | res.impact.rss | 133 (125–146) | unknown |  |
| load-50 | store.longWrites | 1.3 (0–2) | 0.7 (0–1) | -50% noise |
| load-50 | store.longWrite.maxMs | 201 (0–312) | 271 (0–562) | +35% noise |
| load-50 | score | 85 (80–93) | 87 (83–93) | +2% noise |

## Diagnostics (not compared)

- size-s@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":795,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":1,"maxMs":1,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-s@rust-3b58e6028086-r1: {"windows":{"stop+0":{"main":{"commits":166,"committedChanges":20059,"busyAttempts":0,"busyUs":0,"waitUs":29054,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":139,"committedChanges":1649,"busyAttempts":0,"busyUs":0,"waitUs":18531,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":44,"busyAttempts":0,"busyUs":0,"waitUs":168,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":14,"committedChanges":5869,"busyAttempts":0,"busyUs":0,"waitUs":6218,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":115,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":45484,"waitUs":62611,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":59814}
- size-s@rust-3b58e6028086-r2: {"windows":{"stop+0":{"main":{"commits":166,"committedChanges":20059,"busyAttempts":0,"busyUs":0,"waitUs":19849,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":139,"committedChanges":1648,"busyAttempts":0,"busyUs":0,"waitUs":13117,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":44,"busyAttempts":0,"busyUs":0,"waitUs":100,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":14,"committedChanges":5874,"busyAttempts":0,"busyUs":0,"waitUs":841,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":78,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":45488,"waitUs":43656,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":95252}
- size-s@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":451,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":6,"maxMs":6,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-s@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":364,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":1,"maxMs":1,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-s@rust-3b58e6028086-r3: {"windows":{"stop+0":{"main":{"commits":166,"committedChanges":20059,"busyAttempts":0,"busyUs":0,"waitUs":6606,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":140,"committedChanges":2318,"busyAttempts":0,"busyUs":0,"waitUs":5396,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":44,"busyAttempts":0,"busyUs":0,"waitUs":49,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":13,"committedChanges":5200,"busyAttempts":0,"busyUs":0,"waitUs":311,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":105,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":45484,"waitUs":19208,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":117698}
- load-50@rust-3b58e6028086-r1: {"windows":{"stop+0":{"main":{"commits":239,"committedChanges":96721,"busyAttempts":0,"busyUs":0,"waitUs":66958,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":296,"committedChanges":35178,"busyAttempts":0,"busyUs":0,"waitUs":75627,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":220960,"waitUs":179546,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":140132}
- load-50@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":3161,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":55,"maxMs":55,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":2543,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":3,"maxMs":3,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-3b58e6028086-r2: {"windows":{"stop+0":{"main":{"commits":239,"committedChanges":96721,"busyAttempts":0,"busyUs":0,"waitUs":73398,"checkpointBusy":0,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":299,"committedChanges":35187,"busyAttempts":0,"busyUs":0,"waitUs":76185,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":220969,"waitUs":172904,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"results","root":"1d44ca0ebdc9bc66","mode":"immediate","holdUs":250599,"changes":155,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":250599}
- load-50@rust-3b58e6028086-r3: {"windows":{"stop+0":{"main":{"commits":239,"committedChanges":96721,"busyAttempts":0,"busyUs":0,"waitUs":56119,"checkpointBusy":0,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":292,"committedChanges":33210,"busyAttempts":0,"busyUs":0,"waitUs":441010,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":4,"committedChanges":1968,"busyAttempts":0,"busyUs":0,"waitUs":33,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":220960,"waitUs":555229,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"results","root":"1d44ca0ebdc9bc66","mode":"immediate","holdUs":561779,"changes":129,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":561779}
- load-50@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":1663,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":42,"maxMs":42,"longWaitsMs":[]},"sqliteBusyUs":null}
