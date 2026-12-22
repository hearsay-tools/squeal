# Squeal paired benchmark (squeal-pair/1)

ts-590d00a501af vs rust-1efeab216047 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2331/2334/2336. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-1efeab216047 exit 1
- load-50@ts-590d00a501af outside healthy limits: hook.preToolUse.p95 194 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 330 ms (healthy ≤ 80 ms); cmd.status.p95 310 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.80 x (healthy ≤ 1.30 x); session.broad.verdict 213 s (healthy ≤ 180 s); store.longWrites 5 (healthy ≤ 0)
- load-50@rust-1efeab216047 outside healthy limits: hook.preToolUse.p95 291 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1291 ms (healthy ≤ 80 ms); hook.sessionStart.max 762 ms (healthy ≤ 750 ms); cmd.runAll.overhead 1.50 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- stress@rust-1efeab216047: wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: missing failure delivery 3; wt3: missing recovery delivery 4; wt3: missing failure delivery 8; wt3: missing recovery delivery 9; wt3: missing failure delivery 13; wt3: missing recovery delivery 14; wt3: missing failure delivery 18; wt3: missing recovery delivery 19; wt3: missed break 3; wt3: missed fix 4; wt3: missed break 8; wt3: missed fix 9; wt3: missed break 13; wt3: missed fix 14; wt3: missed break 18; wt3: missed fix 19; wt4: wrong or late broad 23; wt5: no SessionStart binding; wt5: wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; missing failure delivery 3; missing recovery delivery 4; missing failure delivery 8; missing recovery delivery 9; missing failure delivery 13; missing recovery delivery 14; missing failure delivery 18; missing recovery delivery 19; missed break 3; missed fix 4; missed break 8; missed fix 9; missed break 13; missed fix 14; missed break 18; missed fix 19; wrong or late broad 23; no SessionStart binding; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-590d00a501af: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-590d00a501af/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-590d00a501af | rust-1efeab216047 | Δ% |
|---|---|---:|---:|---:|
| load-50 | hook.preToolUse.p50 | 105 | 190 | +82% |
| load-50 | hook.preToolUse.p95 | 194 | 291 | +50% |
| load-50 | hook.preToolUse.p99 | 195 | 315 | +62% |
| load-50 | hook.preToolUse.max | 195 | 322 | +65% |
| load-50 | hook.postToolBatch.p50 | 154 | 433 | +180% |
| load-50 | hook.postToolBatch.p95 | 330 | 1291 | +291% |
| load-50 | hook.postToolBatch.p99 | 449 | 1458 | +225% |
| load-50 | hook.postToolBatch.max | 480 | 1498 | +212% |
| load-50 | hook.sessionStart.max | 156 | 762 | +388% |
| load-50 | hook.stop.max | 418 | 161 | -62% |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 310 | 103 | -67% |
| load-50 | cmd.statusJson.p95 | 248 | 70 | -72% |
| load-50 | cmd.start.main | 1112 | 136 | -88% |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.8 | 1.5 | -16% |
| load-50 | cmd.runAll | 93 | 85 | -9% |
| load-50 | cold.analysisSettle ms | 225 | 1193 | +430% |
| load-50 | session.pushFail.p50 | 1353 | 2146 | +59% |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 2337 | 2573 | +10% |
| load-50 | session.verdict.p95 | 8546 | 8232 | -4% |
| load-50 | session.verdict.within60s | 100 | 100 | +0% |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 213 | 87 | -59% |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 1112 | 136 | -88% |
| load-50 | cold.returned ms | 1112 | 136 | -88% |
| load-50 | cold.publication ms | 6837 | 4652 | -32% |
| load-50 | cold.firstResult ms | 35347 | 32752 | -7% |
| load-50 | cold.settled ms | 93968 | 86075 | -8% |
| load-50 | cold.quiet ms | 95968 | 88081 | -8% |
| load-50 | peak.rss MiB | 959 | 615 | -36% |
| load-50 | peak.pss MiB | 597 | 386 | -35% |
| load-50 | peak.rssPerRoot MiB | 959 | 615 | -36% |
| load-50 | peak.pssPerRoot MiB | 597 | 386 | -35% |
| load-50 | idle.rss MiB | 509 | 249 | -51% |
| load-50 | idle.pss MiB | 366 | 209 | -43% |
| load-50 | idle.rssPerRoot MiB | 509 | 249 | -51% |
| load-50 | idle.pssPerRoot MiB | 366 | 209 | -43% |
| load-50 | foreground peak.rss MiB | 137 | 27 | -80% |
| load-50 | foreground peak.pss MiB | 90 | 20 | -78% |
| load-50 | foreground peak.rssPerRoot MiB | 137 | 27 | -80% |
| load-50 | foreground peak.pssPerRoot MiB | 90 | 20 | -78% |
| load-50 | Stop +0s.rss MiB | 575 | 291 | -49% |
| load-50 | Stop +0s.pss MiB | 430 | 251 | -42% |
| load-50 | Stop +0s.rssPerRoot MiB | 575 | 291 | -49% |
| load-50 | Stop +0s.pssPerRoot MiB | 430 | 251 | -42% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% |
| load-50 | Stop +0s.boundary PSS MiB | 430 | 251 | -42% |
| load-50 | Stop +0s.boundary RSS MiB | 575 | 291 | -49% |
| load-50 | Stop +0s.store bytes | 7512064 | 7675904 | +2% |
| load-50 | Stop +0s.store WAL bytes | 4321912 | 70072 | -98% |
| load-50 | Stop +0s.code bytes | 6889472 | 7393280 | +7% |
| load-50 | Stop +0s.code WAL bytes | 13666072 | 2410232 | -82% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 30240 | 15961 | -47% |
| load-50 | session.pushRecovery.p50 ms | 1306 | 1753 | +34% |
| load-50 | clone.idle CPU % | 0.8 | 1.2 | +54% |
| load-50 | clone.session CPU s | 303 | 271 | -11% |
| load-50 | clone.session CPU s/root | 303 | 271 | -11% |
| load-50 | res.cpuPerEdit | 16 | 14 | -11% |
| load-50 | cmd.impact.s | 0.5 | 0.1 | -81% |
| load-50 | res.impact.rss | 133 | unknown |  |
| load-50 | store.longWrites | 5 | 1 | -80% |
| load-50 | store.longWrite.maxMs | 544 | 312 | -43% |
| load-50 | score | 66 | 75 | +15% |

## Diagnostics (not compared)

- load-50@ts-590d00a501af: {"lockFailures":0,"storeExecutionMs":8849,"hookWriteWait":{"seen":true,"taken":52,"p95MaxMs":41,"maxMs":41,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-1efeab216047: {"windows":{"stop+0":{"main":{"commits":265,"committedChanges":536429,"busyAttempts":0,"busyUs":0,"waitUs":153568,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":284,"committedChanges":36343,"busyAttempts":0,"busyUs":0,"waitUs":731130,"checkpointBusy":3,"holdsOver250ms":1,"writeHoldsOver250ms":1},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":182,"busyAttempts":0,"busyUs":0,"waitUs":88,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":129,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1828,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":6,"committedChanges":666509,"waitUs":978750,"holdsOver250ms":1,"recentHolds":{"main":[],"code":[{"kind":"reconcile","root":"c5d5ca074aefe25a","mode":"immediate","holdUs":311727,"changes":1,"rollback":false}],"lint":[]},"maxHoldUs":311727}
