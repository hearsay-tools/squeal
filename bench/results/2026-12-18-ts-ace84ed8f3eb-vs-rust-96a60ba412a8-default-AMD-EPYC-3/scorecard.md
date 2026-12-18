# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-96a60ba412a8 · oxlint · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1362/1373/1377. Installed: {"p500-oxlint":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3","oxlint":"1.90.0"}}

**Correctness: PASS**

- wt-3@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 171 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 223 ms (healthy ≤ 80 ms); cmd.status.p95 308 ms (healthy ≤ 300 ms); cmd.statusJson.p95 317 ms (healthy ≤ 300 ms); store.longWrites 8 (healthy ≤ 0)
- wt-3@rust-96a60ba412a8-r1 outside healthy limits: hook.preToolUse.p95 378 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 894 ms (healthy ≤ 80 ms)
- wt-3@rust-96a60ba412a8-r2 outside healthy limits: hook.preToolUse.p95 437 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 803 ms (healthy ≤ 80 ms)
- wt-3@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 184 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 220 ms (healthy ≤ 80 ms); session.broad.verdict 188 s (healthy ≤ 180 s); store.longWrites 7 (healthy ≤ 0)
- wt-3@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 177 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 242 ms (healthy ≤ 80 ms); cmd.status.p95 313 ms (healthy ≤ 300 ms); store.longWrites 8 (healthy ≤ 0)
- wt-3@rust-96a60ba412a8-r3 outside healthy limits: hook.preToolUse.p95 502 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 850 ms (healthy ≤ 80 ms)

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-96a60ba412a8 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | hook.preToolUse.p50 | 105 (103–110) | 300 (297–306) | +185% |
| wt-3 | hook.preToolUse.p95 | 177 (171–184) | 439 (378–502) | +148% |
| wt-3 | hook.preToolUse.p99 | 226 (207–260) | 501 (409–586) | +122% |
| wt-3 | hook.preToolUse.max | 250 (209–327) | 524 (435–603) | +109% |
| wt-3 | hook.postToolBatch.p50 | 140 (135–148) | 541 (530–548) | +286% |
| wt-3 | hook.postToolBatch.p95 | 228 (220–242) | 849 (803–894) | +272% |
| wt-3 | hook.postToolBatch.p99 | 315 (257–405) | 999 (968–1043) | +217% |
| wt-3 | hook.postToolBatch.max | 336 (285–414) | 1190 (1129–1269) | +254% |
| wt-3 | hook.sessionStart.max | 250 (212–313) | 415 (397–434) | +66% |
| wt-3 | hook.stop.max | 274 (241–301) | 622 (602–660) | +127% |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 306 (296–313) | 228 (185–269) | -25% |
| wt-3 | cmd.statusJson.p95 | 301 (289–317) | 219 (194–249) | -27% |
| wt-3 | cmd.start.main | 688 (652–717) | 143 (86–172) | -79% |
| wt-3 | cmd.start.others.max | 474 (435–543) | 9.6 (9.1–10) | -98% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 64 (61–67) | 57 (55–58) | -11% |
| wt-3 | cold.analysisSettle ms | 2332 (1507–2780) | 3166 (2405–3574) | +36% noise |
| wt-3 | session.pushFail.p50 | 1335 (1294–1397) | 1872 (1858–1885) | +40% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1795 (1748–1822) | 1490 (1426–1550) | -17% |
| wt-3 | session.verdict.p95 | 6315 (5861–6771) | 5992 (5672–6260) | -5% noise |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 181 (174–188) | 154 (144–162) | -14% |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 688 (652–717) | 131 (79–158) | -81% |
| wt-3 | cold.returned ms | 688 (652–718) | 143 (86–173) | -79% |
| wt-3 | cold.publication ms | 6219 (5815–6434) | 4872 (4606–5005) | -22% |
| wt-3 | cold.firstResult ms | 27669 (27112–28443) | 25616 (24682–26302) | -7% |
| wt-3 | cold.settled ms | 66770 (64870–69548) | 59978 (59205–61417) | -10% |
| wt-3 | cold.quiet ms | 69438 (67895–71548) | 62649 (61322–63418) | -10% |
| wt-3 | warm.ready ms | 474 (435–543) | 9.6 (9.1–10) | -98% |
| wt-3 | warm.returned ms | 474 (435–543) | 9.6 (9.1–11) | -98% |
| wt-3 | warm.publication ms | 2536 (2136–2909) | 4449 (4094–4724) | +75% |
| wt-3 | warm.firstResult ms | 2536 (2136–2909) | 4449 (4094–4724) | +75% |
| wt-3 | warm.settled ms | 5200 (4451–5575) | 5989 (5213–7071) | +15% noise |
| wt-3 | warm.quiet ms | 8336 (6880–10119) | 10002 (9223–11088) | +20% noise |
| wt-3 | peak.rss MiB | 1926 (1893–1944) | 1366 (1278–1543) | -29% |
| wt-3 | peak.pss MiB | 1250 (1207–1299) | 755 (735–788) | -40% |
| wt-3 | peak.rssPerRoot MiB | 642 (631–648) | 455 (426–514) | -29% |
| wt-3 | peak.pssPerRoot MiB | 417 (402–433) | 252 (245–263) | -40% |
| wt-3 | idle.rss MiB | 1395 (1322–1461) | 593 (591–595) | -57% |
| wt-3 | idle.pss MiB | 1031 (958–1096) | 453 (451–455) | -56% |
| wt-3 | idle.rssPerRoot MiB | 465 (441–487) | 198 (197–198) | -57% |
| wt-3 | idle.pssPerRoot MiB | 344 (319–365) | 151 (150–152) | -56% |
| wt-3 | foreground peak.rss MiB | 423 (415–428) | 45 (40–51) | -89% |
| wt-3 | foreground peak.pss MiB | 271 (262–276) | 25 (22–29) | -91% |
| wt-3 | foreground peak.rssPerRoot MiB | 423 (415–428) | 45 (40–51) | -89% |
| wt-3 | foreground peak.pssPerRoot MiB | 271 (262–276) | 25 (22–29) | -91% |
| wt-3 | Stop +0s.rss MiB | 1452 (1426–1475) | 736 (697–775) | -49% |
| wt-3 | Stop +0s.pss MiB | 1073 (1048–1096) | 589 (549–627) | -45% |
| wt-3 | Stop +0s.rssPerRoot MiB | 484 (475–492) | 245 (232–258) | -49% |
| wt-3 | Stop +0s.pssPerRoot MiB | 358 (349–365) | 196 (183–209) | -45% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1073 (1048–1095) | 589 (549–627) | -45% |
| wt-3 | Stop +0s.boundary RSS MiB | 1452 (1426–1473) | 736 (697–775) | -49% |
| wt-3 | Stop +0s.store bytes | 16733525 (16715776–16752640) | 17099435 (17072128–17125376) | +2% |
| wt-3 | Stop +0s.store WAL bytes | 4507312 (3032352–5459032) | 2638205 (2558552–2748072) | -41% |
| wt-3 | Stop +0s.code bytes | 12663467 (12615680–12718080) | 13025280 (13021184–13029376) | +3% |
| wt-3 | Stop +0s.code WAL bytes | 15272872 (13802032–17324632) | 2579152 (2570912–2587392) | -83% |
| wt-3 | Stop +0s.lint bytes | 77824 (4096–225280) | 436907 (434176–438272) | +461% |
| wt-3 | Stop +0s.lint WAL bytes | 2647819 (1656272–3143592) | 0 | -100% |
| wt-3 | Stop +120s.rss MiB | 1183 (1107–1223) | 607 (597–613) | -49% |
| wt-3 | Stop +120s.pss MiB | 846 (790–876) | 471 (463–476) | -44% |
| wt-3 | Stop +120s.rssPerRoot MiB | 394 (369–408) | 202 (199–204) | -49% |
| wt-3 | Stop +120s.pssPerRoot MiB | 282 (263–292) | 157 (154–159) | -44% |
| wt-3 | Stop +120s.observed children | 3.3 (3–4) | 3.7 (3–5) | +10% noise |
| wt-3 | Stop +120s.boundary PSS MiB | 482 (477–484) | 173 (75–223) | -64% |
| wt-3 | Stop +120s.boundary RSS MiB | 698 (693–700) | 203 (78–267) | -71% |
| wt-3 | Stop +120s.store bytes | 17113088 (17096704–17137664) | 17442133 (17399808–17469440) | +2% |
| wt-3 | Stop +120s.store WAL bytes | 232125 (140112–412032) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12682581 (12615680–12718080) | 13025280 (13021184–13029376) | +3% |
| wt-3 | Stop +120s.code WAL bytes | 15272872 (13802032–17324632) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | 77824 (4096–225280) | 436907 (434176–438272) | +461% |
| wt-3 | Stop +120s.lint WAL bytes | 2647819 (1656272–3143592) | 0 | -100% |
| wt-3 | Stop +420s.rss MiB | 701 (696–704) | 75 (75–76) | -89% |
| wt-3 | Stop +420s.pss MiB | 484 (479–488) | 73 | -85% |
| wt-3 | Stop +420s.rssPerRoot MiB | 234 (232–235) | 25 | -89% |
| wt-3 | Stop +420s.pssPerRoot MiB | 161 (160–163) | 24 | -85% |
| wt-3 | Stop +420s.observed children | 0.3 (0–1) | 2 (1–3) | +500% noise |
| wt-3 | Stop +420s.boundary PSS MiB | 485 (478–491) | 73 | -85% |
| wt-3 | Stop +420s.boundary RSS MiB | 701 (694–707) | 75 | -89% |
| wt-3 | Stop +420s.store bytes | 17113088 (17096704–17137664) | 17442133 (17399808–17469440) | +2% |
| wt-3 | Stop +420s.store WAL bytes | 232125 (140112–412032) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12682581 (12615680–12718080) | 13025280 (13021184–13029376) | +3% |
| wt-3 | Stop +420s.code WAL bytes | 15272872 (13802032–17324632) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | 77824 (4096–225280) | 436907 (434176–438272) | +461% |
| wt-3 | Stop +420s.lint WAL bytes | 2647819 (1656272–3143592) | 0 | -100% |
| wt-3 | wait.p95 ms | 34576 (32936–37227) | 32456 (31444–34203) | -6% noise |
| wt-3 | session.pushRecovery.p50 ms | 1305 (1289–1330) | 1954 (1887–2065) | +50% |
| wt-3 | clone.idle CPU % | 2.4 (2.1–2.8) | 2.6 (2.4–2.8) | +10% noise |
| wt-3 | clone.session CPU s | 736 (720–753) | 783 (777–792) | +6% |
| wt-3 | clone.session CPU s/root | 245 (240–251) | 261 (259–264) | +6% |
| wt-3 | res.cpuPerEdit | 13 | 14 | +6% |
| wt-3 | cmd.impact.s | 0.5 | 0.1 | -78% |
| wt-3 | res.impact.rss | 134 (127–146) | unknown |  |
| wt-3 | store.longWrites | 7.7 (7–8) | 0 | -100% |
| wt-3 | store.longWrite.maxMs | 588 (533–660) | 0 | -100% |
| wt-3 | score | 69 (68–71) | 90 | +30% |

## Diagnostics (not compared)

- wt-3@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":5901,"hookWriteWait":{"seen":true,"taken":150,"p95MaxMs":48,"maxMs":48,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-96a60ba412a8-r1: {"windows":{"stop+0":{"main":{"commits":686,"committedChanges":1611459,"busyAttempts":0,"busyUs":0,"waitUs":833684,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1053,"committedChanges":106992,"busyAttempts":0,"busyUs":0,"waitUs":559304,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":231,"committedChanges":348,"busyAttempts":0,"busyUs":0,"waitUs":75325,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":827,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1932,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":292,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":227,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":213,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":4,"committedChanges":2002512,"waitUs":2332124,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":155221}
- wt-3@rust-96a60ba412a8-r2: {"windows":{"stop+0":{"main":{"commits":678,"committedChanges":1604659,"busyAttempts":0,"busyUs":0,"waitUs":696245,"checkpointBusy":4,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1060,"committedChanges":106998,"busyAttempts":0,"busyUs":0,"waitUs":560642,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":231,"committedChanges":348,"busyAttempts":0,"busyUs":0,"waitUs":46320,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1621,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1793,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":148,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":140,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":276,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":6,"committedChanges":1995717,"waitUs":1927258,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":169818}
- wt-3@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":4738,"hookWriteWait":{"seen":true,"taken":151,"p95MaxMs":28,"maxMs":28,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":4834,"hookWriteWait":{"seen":true,"taken":156,"p95MaxMs":65,"maxMs":65,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-96a60ba412a8-r3: {"windows":{"stop+0":{"main":{"commits":678,"committedChanges":1606912,"busyAttempts":0,"busyUs":0,"waitUs":616375,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1057,"committedChanges":106990,"busyAttempts":0,"busyUs":0,"waitUs":635687,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":231,"committedChanges":348,"busyAttempts":0,"busyUs":0,"waitUs":51470,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":635,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1926,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":215,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":177,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":192,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":6,"committedChanges":1997962,"waitUs":1980489,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":169504}
