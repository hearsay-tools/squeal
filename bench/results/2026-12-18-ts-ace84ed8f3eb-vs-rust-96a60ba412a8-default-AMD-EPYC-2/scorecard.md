# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-96a60ba412a8 · oxlint · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2255/2351/2314. Installed: {"p500-oxlint":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3","oxlint":"1.90.0"}}

**Correctness: PASS**

- ref@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 179 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 294 ms (healthy ≤ 80 ms); cmd.status.p95 414 ms (healthy ≤ 300 ms); cmd.statusJson.p95 312 ms (healthy ≤ 300 ms)
- ref@rust-96a60ba412a8-r1 outside healthy limits: hook.preToolUse.p95 344 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 836 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.52 x (healthy ≤ 1.30 x)
- ref@rust-96a60ba412a8-r2 outside healthy limits: hook.preToolUse.p95 339 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 661 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.38 x (healthy ≤ 1.30 x)
- ref@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 101 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 133 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.91 x (healthy ≤ 1.30 x)
- ref@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 99 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 193 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x)
- ref@rust-96a60ba412a8-r3 outside healthy limits: hook.preToolUse.p95 446 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 599 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.37 x (healthy ≤ 1.30 x)

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-96a60ba412a8 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 78 (58–119) | 232 (217–244) | +196% |
| ref | hook.preToolUse.p95 | 127 (99–179) | 376 (339–446) | +197% |
| ref | hook.preToolUse.p99 | 143 (101–195) | 402 (348–501) | +181% |
| ref | hook.preToolUse.max | 147 (101–199) | 409 (348–515) | +177% |
| ref | hook.postToolBatch.p50 | 110 (80–169) | 396 (339–432) | +260% |
| ref | hook.postToolBatch.p95 | 207 (133–294) | 699 (599–836) | +238% |
| ref | hook.postToolBatch.p99 | 227 (142–314) | 794 (653–915) | +249% |
| ref | hook.postToolBatch.max | 234 (143–321) | 823 (659–943) | +252% |
| ref | hook.sessionStart.max | 195 (122–276) | 265 (152–377) | +36% noise |
| ref | hook.stop.max | 119 (99–151) | 273 (241–297) | +129% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 264 (165–414) | 126 (98–144) | -52% |
| ref | cmd.statusJson.p95 | 221 (168–312) | 136 (118–163) | -39% |
| ref | cmd.start.main | 653 (420–858) | 52 (34–72) | -92% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.5 (1.3–1.9) | 1.4 (1.4–1.5) | -6% noise |
| ref | cmd.runAll | 67 (48–97) | 54 (41–62) | -19% noise |
| ref | cold.analysisSettle ms | 2136 (225–3659) | 3057 (2233–3588) | +43% noise |
| ref | session.pushFail.p50 | 1247 (1169–1389) | 1864 (1730–2048) | +49% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1854 (1586–2306) | 1778 (1484–2064) | -4% noise |
| ref | session.verdict.p95 | 5843 (5171–7071) | 6343 (5316–7931) | +9% noise |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 44 (37–49) | 60 (48–67) | +35% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 654 (421–859) | 49 (32–68) | -93% |
| ref | cold.returned ms | 654 (421–859) | 53 (35–72) | -92% |
| ref | cold.publication ms | 5691 (3205–9846) | 2411 (1420–3007) | -58% |
| ref | cold.firstResult ms | 32787 (20633–53825) | 22266 (16282–25604) | -32% noise |
| ref | cold.settled ms | 69331 (52316–98540) | 57064 (43074–65439) | -18% noise |
| ref | cold.quiet ms | 71331 (54316–100540) | 60402 (47076–67448) | -15% noise |
| ref | peak.rss MiB | 960 (958–962) | 663 (651–680) | -31% |
| ref | peak.pss MiB | 636 (599–669) | 411 (402–421) | -35% |
| ref | peak.rssPerRoot MiB | 960 (958–962) | 663 (651–680) | -31% |
| ref | peak.pssPerRoot MiB | 636 (599–669) | 411 (402–421) | -35% |
| ref | idle.rss MiB | 570 (516–648) | 243 (237–252) | -57% |
| ref | idle.pss MiB | 427 (373–505) | 203 (198–213) | -52% |
| ref | idle.rssPerRoot MiB | 570 (516–648) | 243 (237–252) | -57% |
| ref | idle.pssPerRoot MiB | 427 (373–505) | 203 (198–213) | -52% |
| ref | foreground peak.rss MiB | 138 (135–142) | 22 (22–23) | -84% |
| ref | foreground peak.pss MiB | 91 (88–95) | 16 | -82% |
| ref | foreground peak.rssPerRoot MiB | 138 (135–142) | 22 (22–23) | -84% |
| ref | foreground peak.pssPerRoot MiB | 91 (88–95) | 16 | -82% |
| ref | Stop +0s.rss MiB | 641 (627–658) | 319 (315–322) | -50% |
| ref | Stop +0s.pss MiB | 498 (485–516) | 279 (276–282) | -44% |
| ref | Stop +0s.rssPerRoot MiB | 641 (627–658) | 319 (315–322) | -50% |
| ref | Stop +0s.pssPerRoot MiB | 498 (485–516) | 279 (276–282) | -44% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 498 (485–516) | 280 (276–282) | -44% |
| ref | Stop +0s.boundary RSS MiB | 641 (627–658) | 319 (315–322) | -50% |
| ref | Stop +0s.store bytes | 6680576 (6426624–7180288) | 7259477 (7249920–7266304) | +9% |
| ref | Stop +0s.store WAL bytes | 7027379 (5854552–8384232) | 2167152 (2109472–2270152) | -69% |
| ref | Stop +0s.code bytes | 6901760 (6893568–6909952) | 7401472 (7397376–7405568) | +7% |
| ref | Stop +0s.code WAL bytes | 12208965 (9846832–14329392) | 2340192 (2307232–2364912) | -81% |
| ref | Stop +0s.lint bytes | 225280 | 237568 | +5% |
| ref | Stop +0s.lint WAL bytes | 1534045 (1495592–1553272) | 0 | -100% |
| ref | wait.p95 ms | 9842 (8702–11110) | 11240 (10947–11453) | +14% noise |
| ref | session.pushRecovery.p50 ms | 1233 (1147–1352) | 1797 (1464–2144) | +46% |
| ref | clone.idle CPU % | 0.8 (0.7–0.9) | 1.1 (0.5–1.5) | +46% noise |
| ref | clone.session CPU s | 215 (186–249) | 298 (284–317) | +38% |
| ref | clone.session CPU s/root | 215 (186–249) | 298 (284–317) | +38% |
| ref | res.cpuPerEdit | 11 (9.8–13) | 16 (15–17) | +38% |
| ref | cmd.impact.s | 0.3 (0.2–0.3) | 0.1 (0.1–0.2) | -59% |
| ref | res.impact.rss | 126 (103–140) | unknown |  |
| ref | store.longWrites | 0 | 0 |  |
| ref | store.longWrite.maxMs | 0 | 0 |  |
| ref | score | 91 (88–93) | 88 | -4% noise |

## Diagnostics (not compared)

- ref@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":2649,"hookWriteWait":{"seen":true,"taken":51,"p95MaxMs":25,"maxMs":25,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-96a60ba412a8-r1: {"windows":{"stop+0":{"main":{"commits":225,"committedChanges":533846,"busyAttempts":0,"busyUs":0,"waitUs":64906,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":284,"committedChanges":36351,"busyAttempts":0,"busyUs":0,"waitUs":206761,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":33419,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":1,"committedChanges":182,"busyAttempts":0,"busyUs":0,"waitUs":120,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":78,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":101,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":715129,"waitUs":394860,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":80751}
- ref@rust-96a60ba412a8-r2: {"windows":{"stop+0":{"main":{"commits":230,"committedChanges":535848,"busyAttempts":0,"busyUs":0,"waitUs":83643,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":282,"committedChanges":36353,"busyAttempts":0,"busyUs":0,"waitUs":128725,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":44132,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":62,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":54,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":45,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":716945,"waitUs":318995,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":91225}
- ref@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":1993,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":32,"maxMs":32,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":1456,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":20,"maxMs":20,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-96a60ba412a8-r3: {"windows":{"stop+0":{"main":{"commits":230,"committedChanges":535848,"busyAttempts":0,"busyUs":0,"waitUs":291939,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":284,"committedChanges":36351,"busyAttempts":0,"busyUs":0,"waitUs":166838,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":25983,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":864,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":99,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":548,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":716933,"waitUs":512818,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":174774}
