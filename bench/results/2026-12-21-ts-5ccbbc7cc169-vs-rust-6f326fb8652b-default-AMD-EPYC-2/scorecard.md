# Squeal paired benchmark (squeal-pair/1)

ts-5ccbbc7cc169 vs rust-6f326fb8652b · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2584/2617/2622. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-6f326fb8652b exit 1
- ref@ts-5ccbbc7cc169 outside healthy limits: hook.postToolBatch.p95 83 ms (healthy ≤ 80 ms)
- ref@rust-6f326fb8652b outside healthy limits: hook.preToolUse.p95 125 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 290 ms (healthy ≤ 80 ms)
- stress@rust-6f326fb8652b: wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt4: missing recovery delivery 19; wt4: missed fix 19; wt5: wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; missing recovery delivery 19; missed fix 19; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-5ccbbc7cc169 | rust-6f326fb8652b | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 41 | 72 | +77% |
| ref | hook.preToolUse.p95 | 64 | 125 | +95% |
| ref | hook.preToolUse.p99 | 67 | 126 | +87% |
| ref | hook.preToolUse.max | 68 | 126 | +85% |
| ref | hook.postToolBatch.p50 | 50 | 186 | +272% |
| ref | hook.postToolBatch.p95 | 83 | 290 | +249% |
| ref | hook.postToolBatch.p99 | 89 | 348 | +293% |
| ref | hook.postToolBatch.max | 90 | 365 | +306% |
| ref | hook.sessionStart.max | 80 | 103 | +29% |
| ref | hook.stop.max | 82 | 83 | +1% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 110 | 39 | -64% |
| ref | cmd.statusJson.p95 | 108 | 50 | -54% |
| ref | cmd.start.main | 290 | 80 | -73% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.3 | 1.3 | -1% |
| ref | cmd.runAll | 36 | 36 | +1% |
| ref | cold.analysisSettle ms | 86 | 1071 | +1146% |
| ref | session.pushFail.p50 | 1127 | 1264 | +12% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 936 | 1178 | +26% |
| ref | session.verdict.p95 | 3453 | 2664 | -23% |
| ref | session.verdict.within60s | 100 | 100 | +0% |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 36 | 41 | +15% |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 291 | 80 | -73% |
| ref | cold.returned ms | 291 | 80 | -73% |
| ref | cold.publication ms | 2002 | 1617 | -19% |
| ref | cold.firstResult ms | 15622 | 14685 | -6% |
| ref | cold.settled ms | 36265 | 37244 | +3% |
| ref | cold.quiet ms | 38265 | 39244 | +3% |
| ref | peak.rss MiB | 933 | 643 | -31% |
| ref | peak.pss MiB | 617 | 415 | -33% |
| ref | peak.rssPerRoot MiB | 933 | 643 | -31% |
| ref | peak.pssPerRoot MiB | 617 | 415 | -33% |
| ref | idle.rss MiB | 567 | 217 | -62% |
| ref | idle.pss MiB | 424 | 178 | -58% |
| ref | idle.rssPerRoot MiB | 567 | 217 | -62% |
| ref | idle.pssPerRoot MiB | 424 | 178 | -58% |
| ref | foreground peak.rss MiB | 136 | 28 | -79% |
| ref | foreground peak.pss MiB | 89 | 21 | -77% |
| ref | foreground peak.rssPerRoot MiB | 136 | 28 | -79% |
| ref | foreground peak.pssPerRoot MiB | 89 | 21 | -77% |
| ref | Stop +0s.rss MiB | 614 | 324 | -47% |
| ref | Stop +0s.pss MiB | 471 | 284 | -40% |
| ref | Stop +0s.rssPerRoot MiB | 614 | 324 | -47% |
| ref | Stop +0s.pssPerRoot MiB | 471 | 284 | -40% |
| ref | Stop +0s.observed children | 1 | 1 | +0% |
| ref | Stop +0s.boundary PSS MiB | 471 | 284 | -40% |
| ref | Stop +0s.boundary RSS MiB | 614 | 324 | -47% |
| ref | Stop +0s.store bytes | 7159808 | 7327744 | +2% |
| ref | Stop +0s.store WAL bytes | 8849792 | 3019992 | -66% |
| ref | Stop +0s.code bytes | 6893568 | 7393280 | +7% |
| ref | Stop +0s.code WAL bytes | 14477712 | 2336072 | -84% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 6637 | 6316 | -5% |
| ref | session.pushRecovery.p50 ms | 1107 | 1269 | +15% |
| ref | clone.idle CPU % | 0.3 | 0.6 | +118% |
| ref | clone.session CPU s | 155 | 176 | +14% |
| ref | clone.session CPU s/root | 155 | 176 | +14% |
| ref | res.cpuPerEdit | 8.1 | 9.3 | +14% |
| ref | cmd.impact.s | 0.2 | 0.0 | -81% |
| ref | res.impact.rss | 104 | unknown |  |
| ref | store.longWrites | 0 | 0 |  |
| ref | store.longWrite.maxMs | 0 | 0 |  |
| ref | score | 98 | 93 | -5% |

## Diagnostics (not compared)

- ref@ts-5ccbbc7cc169: {"lockFailures":0,"storeExecutionMs":766,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":1,"maxMs":1,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-6f326fb8652b: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528507,"busyAttempts":0,"busyUs":0,"waitUs":18490,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36356,"busyAttempts":0,"busyUs":0,"waitUs":29357,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":658414,"waitUs":71470,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":49489}
