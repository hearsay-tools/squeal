# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-934b8358993f · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1297/1321/1354. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS**

- ref@ts-ace84ed8f3eb outside healthy limits: hook.preToolUse.p95 149 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 221 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.33 x (healthy ≤ 1.30 x); session.verdict.p50 5733 ms (healthy ≤ 3000 ms); store.longWrites 4 (healthy ≤ 0)
- ref@rust-934b8358993f outside healthy limits: hook.postToolBatch.p95 100 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.30 x (healthy ≤ 1.30 x); session.verdict.p50 4011 ms (healthy ≤ 3000 ms)

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-934b8358993f | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 97 | 22 | -77% |
| ref | hook.preToolUse.p95 | 149 | 76 | -49% |
| ref | hook.preToolUse.p99 | 176 | 110 | -38% |
| ref | hook.preToolUse.max | 183 | 119 | -35% |
| ref | hook.postToolBatch.p50 | 126 | 29 | -77% |
| ref | hook.postToolBatch.p95 | 221 | 100 | -55% |
| ref | hook.postToolBatch.p99 | 222 | 120 | -46% |
| ref | hook.postToolBatch.max | 222 | 125 | -44% |
| ref | hook.sessionStart.max | 194 | 208 | +7% |
| ref | hook.stop.max | 223 | 157 | -30% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 235 | 38 | -84% |
| ref | cmd.statusJson.p95 | 290 | 36 | -88% |
| ref | cmd.start.main | 690 | 174 | -75% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.3 | 1.3 | -2% |
| ref | cmd.runAll | 65 | 59 | -10% |
| ref | cold.analysisSettle ms | 1426 | 1098 | -23% |
| ref | session.pushFail.p50 | 1303 | 1136 | -13% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 5733 | 4011 | -30% |
| ref | session.verdict.p95 | 5799 | 4321 | -25% |
| ref | session.verdict.within60s | 100 | 100 | +0% |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 63 | 56 | -11% |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 691 | 174 | -75% |
| ref | cold.returned ms | 691 | 174 | -75% |
| ref | cold.publication ms | 6004 | 2226 | -63% |
| ref | cold.firstResult ms | 31056 | 23516 | -24% |
| ref | cold.settled ms | 67139 | 60024 | -11% |
| ref | cold.quiet ms | 69143 | 64041 | -7% |
| ref | peak.rss MiB | 918 | 820 | -11% |
| ref | peak.pss MiB | 624 | 473 | -24% |
| ref | peak.rssPerRoot MiB | 918 | 820 | -11% |
| ref | peak.pssPerRoot MiB | 624 | 473 | -24% |
| ref | idle.rss MiB | 607 | 257 | -58% |
| ref | idle.pss MiB | 464 | 218 | -53% |
| ref | idle.rssPerRoot MiB | 607 | 257 | -58% |
| ref | idle.pssPerRoot MiB | 464 | 218 | -53% |
| ref | foreground peak.rss MiB | 139 | 23 | -84% |
| ref | foreground peak.pss MiB | 93 | 15 | -84% |
| ref | foreground peak.rssPerRoot MiB | 139 | 23 | -84% |
| ref | foreground peak.pssPerRoot MiB | 93 | 15 | -84% |
| ref | Stop +0s.rss MiB | 608 | 312 | -49% |
| ref | Stop +0s.pss MiB | 466 | 273 | -41% |
| ref | Stop +0s.rssPerRoot MiB | 608 | 312 | -49% |
| ref | Stop +0s.pssPerRoot MiB | 466 | 273 | -41% |
| ref | Stop +0s.observed children | 1 | 1 | +0% |
| ref | Stop +0s.boundary PSS MiB | 466 | 273 | -41% |
| ref | Stop +0s.boundary RSS MiB | 608 | 312 | -49% |
| ref | Stop +0s.store bytes | 5971968 | 7065600 | +18% |
| ref | Stop +0s.store WAL bytes | 5899872 | 2142432 | -64% |
| ref | Stop +0s.code bytes | 6868992 | 7364608 | +7% |
| ref | Stop +0s.code WAL bytes | 8899232 | 2426712 | -73% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 36966 | 32613 | -12% |
| ref | session.pushRecovery.p50 ms | 1289 | 1098 | -15% |
| ref | clone.idle CPU % | 0.5 | 0.7 | +55% |
| ref | clone.session CPU s | 245 | 234 | -5% |
| ref | clone.session CPU s/root | 245 | 234 | -5% |
| ref | res.cpuPerEdit | 24 | 23 | -5% |
| ref | cmd.impact.s | 0.6 | 0.1 | -87% |
| ref | res.impact.rss | 141 | unknown |  |
| ref | store.longWrites | 4 | 0 | -100% |
| ref | store.longWrite.maxMs | 488 | 0 | -100% |
| ref | score | 68 | 93 | +37% |

## Diagnostics (not compared)

- ref@ts-ace84ed8f3eb: {"lockFailures":0,"storeExecutionMs":1590,"hookWriteWait":{"seen":true,"taken":28,"p95MaxMs":11,"maxMs":11,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-934b8358993f: {"windows":{"stop+0":{"main":{"commits":144,"committedChanges":78837,"busyAttempts":0,"busyUs":0,"waitUs":19940,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":211,"committedChanges":33570,"busyAttempts":0,"busyUs":0,"waitUs":20296,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":201469,"waitUs":73885,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":116969}
