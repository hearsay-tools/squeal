# Squeal paired benchmark (squeal-pair/1)

ts-5ccbbc7cc169 vs rust-ac1358675531 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2093/2214/2071. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS**

- ref@ts-5ccbbc7cc169-r1 outside healthy limits: hook.preToolUse.p95 215 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 268 ms (healthy ≤ 80 ms); cmd.status.p95 320 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x); store.longWrites 3 (healthy ≤ 0)
- ref@rust-ac1358675531-r1 outside healthy limits: hook.preToolUse.p95 327 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 667 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.76 x (healthy ≤ 1.30 x); session.verdict.p95 10078 ms (healthy ≤ 10000 ms)

## Matched repetitions

| Cell | Metric | ts-5ccbbc7cc169 | rust-ac1358675531 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 123 | 224 | +82% |
| ref | hook.preToolUse.p95 | 215 | 327 | +52% |
| ref | hook.preToolUse.p99 | 251 | 346 | +38% |
| ref | hook.preToolUse.max | 260 | 351 | +35% |
| ref | hook.postToolBatch.p50 | 155 | 523 | +238% |
| ref | hook.postToolBatch.p95 | 268 | 667 | +149% |
| ref | hook.postToolBatch.p99 | 298 | 785 | +164% |
| ref | hook.postToolBatch.max | 306 | 826 | +170% |
| ref | hook.sessionStart.max | 337 | 172 | -49% |
| ref | hook.stop.max | 277 | 316 | +14% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 320 | 108 | -66% |
| ref | cmd.statusJson.p95 | 277 | 107 | -61% |
| ref | cmd.start.main | 649 | 313 | -52% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.3 | 1.8 | +34% |
| ref | cmd.runAll | 78 | 99 | +26% |
| ref | cold.analysisSettle ms | 1455 | 1161 | -20% |
| ref | session.pushFail.p50 | 1358 | 1889 | +39% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 2429 | 2742 | +13% |
| ref | session.verdict.p95 | 7909 | 10078 | +27% |
| ref | session.verdict.within60s | 100 | 100 | +0% |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 67 | 109 | +63% |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 649 | 314 | -52% |
| ref | cold.returned ms | 649 | 314 | -52% |
| ref | cold.publication ms | 9901 | 11098 | +12% |
| ref | cold.firstResult ms | 39922 | 49342 | +24% |
| ref | cold.settled ms | 80171 | 100052 | +25% |
| ref | cold.quiet ms | 84174 | 102054 | +21% |
| ref | peak.rss MiB | 935 | 608 | -35% |
| ref | peak.pss MiB | 573 | 380 | -34% |
| ref | peak.rssPerRoot MiB | 935 | 608 | -35% |
| ref | peak.pssPerRoot MiB | 573 | 380 | -34% |
| ref | idle.rss MiB | 516 | 213 | -59% |
| ref | idle.pss MiB | 373 | 173 | -54% |
| ref | idle.rssPerRoot MiB | 516 | 213 | -59% |
| ref | idle.pssPerRoot MiB | 373 | 173 | -54% |
| ref | foreground peak.rss MiB | 139 | 27 | -81% |
| ref | foreground peak.pss MiB | 92 | 20 | -78% |
| ref | foreground peak.rssPerRoot MiB | 139 | 27 | -81% |
| ref | foreground peak.pssPerRoot MiB | 92 | 20 | -78% |
| ref | Stop +0s.rss MiB | 615 | 285 | -54% |
| ref | Stop +0s.pss MiB | 472 | 246 | -48% |
| ref | Stop +0s.rssPerRoot MiB | 615 | 285 | -54% |
| ref | Stop +0s.pssPerRoot MiB | 472 | 246 | -48% |
| ref | Stop +0s.observed children | 1 | 1 | +0% |
| ref | Stop +0s.boundary PSS MiB | 472 | 246 | -48% |
| ref | Stop +0s.boundary RSS MiB | 615 | 285 | -54% |
| ref | Stop +0s.store bytes | 7204864 | 7331840 | +2% |
| ref | Stop +0s.store WAL bytes | 6208872 | 2348432 | -62% |
| ref | Stop +0s.code bytes | 6905856 | 7393280 | +7% |
| ref | Stop +0s.code WAL bytes | 7984592 | 2290752 | -71% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 13720 | 19928 | +45% |
| ref | session.pushRecovery.p50 ms | 1327 | 1887 | +42% |
| ref | clone.idle CPU % | 1.5 | 2.2 | +54% |
| ref | clone.session CPU s | 308 | 463 | +50% |
| ref | clone.session CPU s/root | 308 | 463 | +50% |
| ref | res.cpuPerEdit | 16 | 24 | +50% |
| ref | cmd.impact.s | 0.5 | 0.1 | -82% |
| ref | res.impact.rss | 130 | unknown |  |
| ref | store.longWrites | 3 | 0 | -100% |
| ref | store.longWrite.maxMs | 343 | 0 | -100% |
| ref | score | 75 | 86 | +14% |

## Diagnostics (not compared)

- ref@ts-5ccbbc7cc169-r1: {"lockFailures":0,"storeExecutionMs":3310,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":46,"maxMs":46,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-ac1358675531-r1: {"windows":{"stop+0":{"main":{"commits":281,"committedChanges":544775,"busyAttempts":0,"busyUs":0,"waitUs":240138,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":282,"committedChanges":34936,"busyAttempts":0,"busyUs":0,"waitUs":133702,"checkpointBusy":4,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":3,"committedChanges":1408,"busyAttempts":0,"busyUs":0,"waitUs":4784,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":7,"committedChanges":674670,"waitUs":474768,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":111516}
