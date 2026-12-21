# Squeal paired benchmark (squeal-pair/1)

ts-5ccbbc7cc169 vs rust-ac1358675531 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2019/2021/2016. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-ac1358675531 exit 1
- ref@ts-5ccbbc7cc169 outside healthy limits: hook.preToolUse.p95 93 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 112 ms (healthy ≤ 80 ms); store.longWrites 1 (healthy ≤ 0)
- ref@rust-ac1358675531 outside healthy limits: hook.preToolUse.p95 105 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 327 ms (healthy ≤ 80 ms)
- stress@rust-ac1358675531: wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-5ccbbc7cc169 | rust-ac1358675531 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 55 | 92 | +67% |
| ref | hook.preToolUse.p95 | 93 | 105 | +14% |
| ref | hook.preToolUse.p99 | 109 | 115 | +5% |
| ref | hook.preToolUse.max | 113 | 117 | +3% |
| ref | hook.postToolBatch.p50 | 80 | 248 | +209% |
| ref | hook.postToolBatch.p95 | 112 | 327 | +192% |
| ref | hook.postToolBatch.p99 | 132 | 386 | +193% |
| ref | hook.postToolBatch.max | 139 | 405 | +192% |
| ref | hook.sessionStart.max | 104 | 140 | +35% |
| ref | hook.stop.max | 135 | 80 | -41% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 169 | 48 | -72% |
| ref | cmd.statusJson.p95 | 166 | 48 | -71% |
| ref | cmd.start.main | 379 | 86 | -77% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.3 | 1.2 | -5% |
| ref | cmd.runAll | 43 | 45 | +6% |
| ref | cold.analysisSettle ms | 1245 | 1090 | -12% |
| ref | session.pushFail.p50 | 1173 | 1376 | +17% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1506 | 1924 | +28% |
| ref | session.verdict.p95 | 4125 | 4145 | +0% |
| ref | session.verdict.within60s | 100 | 100 | +0% |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 46 | 38 | -16% |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 379 | 86 | -77% |
| ref | cold.returned ms | 379 | 86 | -77% |
| ref | cold.publication ms | 2604 | 2213 | -15% |
| ref | cold.firstResult ms | 19230 | 19935 | +4% |
| ref | cold.settled ms | 44177 | 46154 | +4% |
| ref | cold.quiet ms | 46177 | 48159 | +4% |
| ref | peak.rss MiB | 952 | 608 | -36% |
| ref | peak.pss MiB | 626 | 383 | -39% |
| ref | peak.rssPerRoot MiB | 952 | 608 | -36% |
| ref | peak.pssPerRoot MiB | 626 | 383 | -39% |
| ref | idle.rss MiB | 513 | 239 | -53% |
| ref | idle.pss MiB | 371 | 199 | -46% |
| ref | idle.rssPerRoot MiB | 513 | 239 | -53% |
| ref | idle.pssPerRoot MiB | 371 | 199 | -46% |
| ref | foreground peak.rss MiB | 132 | 27 | -80% |
| ref | foreground peak.pss MiB | 85 | 19 | -77% |
| ref | foreground peak.rssPerRoot MiB | 132 | 27 | -80% |
| ref | foreground peak.pssPerRoot MiB | 85 | 19 | -77% |
| ref | Stop +0s.rss MiB | 602 | 289 | -52% |
| ref | Stop +0s.pss MiB | 460 | 250 | -46% |
| ref | Stop +0s.rssPerRoot MiB | 602 | 289 | -52% |
| ref | Stop +0s.pssPerRoot MiB | 460 | 250 | -46% |
| ref | Stop +0s.observed children | 1 | 1 | +0% |
| ref | Stop +0s.boundary PSS MiB | 460 | 250 | -46% |
| ref | Stop +0s.boundary RSS MiB | 602 | 289 | -52% |
| ref | Stop +0s.store bytes | 6406144 | 7639040 | +19% |
| ref | Stop +0s.store WAL bytes | 6085272 | 2290752 | -62% |
| ref | Stop +0s.code bytes | 6893568 | 7380992 | +7% |
| ref | Stop +0s.code WAL bytes | 14181072 | 2459672 | -83% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 8611 | 7320 | -15% |
| ref | session.pushRecovery.p50 ms | 1171 | 1372 | +17% |
| ref | clone.idle CPU % | 0.5 | 0.7 | +47% |
| ref | clone.session CPU s | 200 | 176 | -12% |
| ref | clone.session CPU s/root | 200 | 176 | -12% |
| ref | res.cpuPerEdit | 11 | 9.3 | -12% |
| ref | cmd.impact.s | 0.3 | 0.0 | -90% |
| ref | res.impact.rss | 146 | unknown |  |
| ref | store.longWrites | 1 | 0 | -100% |
| ref | store.longWrite.maxMs | 316 | 0 | -100% |
| ref | score | 85 | 93 | +9% |

## Diagnostics (not compared)

- ref@ts-5ccbbc7cc169: {"lockFailures":0,"storeExecutionMs":1151,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":10,"maxMs":10,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-ac1358675531: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528507,"busyAttempts":0,"busyUs":0,"waitUs":22271,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":42266,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":658402,"waitUs":93372,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":52005}
