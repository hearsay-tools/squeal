# Squeal paired benchmark (squeal-pair/1)

ts-5ccbbc7cc169 vs rust-ac1358675531 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2093/2214/2071. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed wt-3@rust-ac1358675531-r2 exit 1
- ref@ts-5ccbbc7cc169-r1 outside healthy limits: hook.preToolUse.p95 215 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 268 ms (healthy ≤ 80 ms); cmd.status.p95 320 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x); store.longWrites 3 (healthy ≤ 0)
- ref@rust-ac1358675531-r1 outside healthy limits: hook.preToolUse.p95 327 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 667 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.76 x (healthy ≤ 1.30 x); session.verdict.p95 10078 ms (healthy ≤ 10000 ms)
- ref@rust-ac1358675531-r2 outside healthy limits: hook.preToolUse.p95 259 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 690 ms (healthy ≤ 80 ms)
- ref@ts-5ccbbc7cc169-r2 outside healthy limits: hook.preToolUse.p95 99 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 162 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.61 x (healthy ≤ 1.30 x)
- ref@ts-5ccbbc7cc169-r3 outside healthy limits: hook.preToolUse.p95 125 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 176 ms (healthy ≤ 80 ms); store.longWrites 2 (healthy ≤ 0)
- ref@rust-ac1358675531-r3 outside healthy limits: hook.preToolUse.p95 187 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 483 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.49 x (healthy ≤ 1.30 x)
- wt-3@rust-ac1358675531-r1 outside healthy limits: hook.preToolUse.p95 553 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1203 ms (healthy ≤ 80 ms); session.broad.verdict 181 s (healthy ≤ 180 s); store.longWrites 1 (healthy ≤ 0)
- wt-3@ts-5ccbbc7cc169-r1 outside healthy limits: hook.preToolUse.p95 186 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 308 ms (healthy ≤ 80 ms); cmd.status.p95 410 ms (healthy ≤ 300 ms); cmd.statusJson.p95 380 ms (healthy ≤ 300 ms); session.broad.verdict 224 s (healthy ≤ 180 s); store.longWrites 8 (healthy ≤ 0)
- wt-3@ts-5ccbbc7cc169-r2: missing leg or unmatched clone, keys, work or edits
- wt-3@rust-ac1358675531-r2: wt0: hook failure, omission or timeout; hook failure, omission or timeout; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-ac1358675531-r3: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-ac1358675531-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-5ccbbc7cc169-r3: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-5ccbbc7cc169-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-ac1358675531-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-ac1358675531-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-ac1358675531-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-ac1358675531-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-ac1358675531-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-ac1358675531-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-5ccbbc7cc169 | rust-ac1358675531 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 90 (65–123) | 177 (135–224) | +98% |
| ref | hook.preToolUse.p95 | 146 (99–215) | 258 (187–327) | +76% noise |
| ref | hook.preToolUse.p99 | 173 (121–251) | 270 (195–346) | +56% noise |
| ref | hook.preToolUse.max | 180 (126–260) | 274 (197–351) | +52% noise |
| ref | hook.postToolBatch.p50 | 118 (88–155) | 343 (234–523) | +190% |
| ref | hook.postToolBatch.p95 | 202 (162–268) | 613 (483–690) | +204% |
| ref | hook.postToolBatch.p99 | 228 (189–298) | 674 (511–785) | +195% |
| ref | hook.postToolBatch.max | 235 (198–306) | 692 (516–826) | +194% |
| ref | hook.sessionStart.max | 176 (95–337) | 252 (172–366) | +43% noise |
| ref | hook.stop.max | 203 (126–277) | 214 (133–316) | +5% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 245 (207–320) | 98 (65–120) | -60% |
| ref | cmd.statusJson.p95 | 228 (199–277) | 90 (81–107) | -60% |
| ref | cmd.start.main | 593 (410–720) | 253 (119–328) | -57% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.3 (1.0–1.6) | 1.5 (1.2–1.8) | +12% noise |
| ref | cmd.runAll | 64 (43–78) | 84 (67–99) | +30% noise |
| ref | cold.analysisSettle ms | 1017 (119–1476) | 1153 (1080–1217) | +13% noise |
| ref | session.pushFail.p50 | 1266 (1208–1358) | 1797 (1441–2062) | +42% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1878 (1594–2429) | 2526 (2281–2742) | +35% noise |
| ref | session.verdict.p95 | 5937 (4628–7909) | 7353 (4978–10078) | +24% noise |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 61 (47–68) | 79 (64–109) | +31% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 593 (410–720) | 254 (119–329) | -57% |
| ref | cold.returned ms | 593 (410–720) | 254 (119–329) | -57% |
| ref | cold.publication ms | 6578 (3021–9901) | 8531 (5244–11098) | +30% noise |
| ref | cold.firstResult ms | 30254 (19516–39922) | 40300 (34603–49342) | +33% noise |
| ref | cold.settled ms | 65899 (43417–80171) | 85282 (68520–100052) | +29% noise |
| ref | cold.quiet ms | 69234 (47417–84174) | 87284 (70520–102054) | +26% noise |
| ref | peak.rss MiB | 958 (935–971) | 612 (608–616) | -36% |
| ref | peak.pss MiB | 627 (573–670) | 384 (380–388) | -39% |
| ref | peak.rssPerRoot MiB | 958 (935–971) | 612 (608–616) | -36% |
| ref | peak.pssPerRoot MiB | 627 (573–670) | 384 (380–388) | -39% |
| ref | idle.rss MiB | 566 (516–653) | 240 (213–254) | -58% |
| ref | idle.pss MiB | 423 (373–510) | 201 (173–215) | -53% |
| ref | idle.rssPerRoot MiB | 566 (516–653) | 240 (213–254) | -58% |
| ref | idle.pssPerRoot MiB | 423 (373–510) | 201 (173–215) | -53% |
| ref | foreground peak.rss MiB | 135 (133–139) | 27 (26–27) | -80% |
| ref | foreground peak.pss MiB | 88 (86–92) | 20 | -78% |
| ref | foreground peak.rssPerRoot MiB | 135 (133–139) | 27 (26–27) | -80% |
| ref | foreground peak.pssPerRoot MiB | 88 (86–92) | 20 | -78% |
| ref | Stop +0s.rss MiB | 626 (615–639) | 288 (285–291) | -54% |
| ref | Stop +0s.pss MiB | 483 (472–496) | 249 (246–252) | -48% |
| ref | Stop +0s.rssPerRoot MiB | 626 (615–639) | 288 (285–291) | -54% |
| ref | Stop +0s.pssPerRoot MiB | 483 (472–496) | 249 (246–252) | -48% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 483 (472–496) | 249 (246–252) | -48% |
| ref | Stop +0s.boundary RSS MiB | 626 (615–639) | 288 (285–291) | -54% |
| ref | Stop +0s.store bytes | 7304533 (7168000–7540736) | 7322283 (7315456–7331840) | +0% noise |
| ref | Stop +0s.store WAL bytes | 6088019 (6015232–6208872) | 2219339 (2142432–2348432) | -64% |
| ref | Stop +0s.code bytes | 6907221 (6905856–6909952) | 7389184 (7385088–7393280) | +7% |
| ref | Stop +0s.code WAL bytes | 11224285 (7984592–14477712) | 2337445 (2290752–2377272) | -79% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 11446 (8783–13720) | 14516 (11177–19928) | +27% noise |
| ref | session.pushRecovery.p50 ms | 1250 (1199–1327) | 1625 (1409–1887) | +30% |
| ref | clone.idle CPU % | 0.8 (0.4–1.5) | 1.8 (1.1–2.2) | +125% noise |
| ref | clone.session CPU s | 266 (209–308) | 343 (276–463) | +29% noise |
| ref | clone.session CPU s/root | 266 (209–308) | 343 (276–463) | +29% noise |
| ref | res.cpuPerEdit | 14 (11–16) | 18 (15–24) | +29% noise |
| ref | cmd.impact.s | 0.6 (0.5–0.6) | 0.1 | -87% |
| ref | res.impact.rss | 138 (130–143) | unknown |  |
| ref | store.longWrites | 1.7 (0–3) | 0 | -100% noise |
| ref | store.longWrite.maxMs | 215 (0–343) | 0 | -100% noise |
| ref | score | 84 (75–93) | 89 (86–90) | +5% noise |

## Diagnostics (not compared)

- ref@ts-5ccbbc7cc169-r1: {"lockFailures":0,"storeExecutionMs":3310,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":46,"maxMs":46,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-ac1358675531-r1: {"windows":{"stop+0":{"main":{"commits":281,"committedChanges":544775,"busyAttempts":0,"busyUs":0,"waitUs":240138,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":282,"committedChanges":34936,"busyAttempts":0,"busyUs":0,"waitUs":133702,"checkpointBusy":4,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":3,"committedChanges":1408,"busyAttempts":0,"busyUs":0,"waitUs":4784,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":7,"committedChanges":674670,"waitUs":474768,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":111516}
- ref@rust-ac1358675531-r2: {"windows":{"stop+0":{"main":{"commits":251,"committedChanges":530362,"busyAttempts":0,"busyUs":0,"waitUs":91931,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":284,"committedChanges":36347,"busyAttempts":0,"busyUs":0,"waitUs":82917,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":660260,"waitUs":242398,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":96441}
- ref@ts-5ccbbc7cc169-r2: {"lockFailures":0,"storeExecutionMs":1951,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":8,"maxMs":8,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-5ccbbc7cc169-r3: {"lockFailures":0,"storeExecutionMs":1715,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":5,"maxMs":5,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-ac1358675531-r3: {"windows":{"stop+0":{"main":{"commits":248,"committedChanges":528507,"busyAttempts":0,"busyUs":0,"waitUs":34388,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":63038,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":658402,"waitUs":134685,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":83244}
- wt-3@rust-ac1358675531-r1: {"windows":{"stop+0":{"main":{"commits":751,"committedChanges":1604442,"busyAttempts":0,"busyUs":0,"waitUs":758239,"checkpointBusy":4,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":1078,"committedChanges":107003,"busyAttempts":0,"busyUs":0,"waitUs":839518,"checkpointBusy":8,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":900,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1690,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":12,"committedChanges":1942068,"waitUs":2364568,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"reconcile","root":"22eae63bd6e0f3e8","mode":"immediate","holdUs":285198,"changes":13527,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":285198}
- wt-3@ts-5ccbbc7cc169-r1: {"lockFailures":0,"storeExecutionMs":6029,"hookWriteWait":{"seen":true,"taken":156,"p95MaxMs":238,"maxMs":238,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-5ccbbc7cc169-r2: {"lockFailures":0,"storeExecutionMs":8916,"hookWriteWait":{"seen":true,"taken":163,"p95MaxMs":30,"maxMs":30,"longWaitsMs":[]},"sqliteBusyUs":null}
