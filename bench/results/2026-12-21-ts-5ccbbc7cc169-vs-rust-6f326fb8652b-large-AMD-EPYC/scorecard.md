# Squeal paired benchmark (squeal-pair/1)

ts-5ccbbc7cc169 vs rust-6f326fb8652b · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1373/1357/1372. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-6f326fb8652b exit 1
- ref@ts-5ccbbc7cc169 outside healthy limits: hook.preToolUse.p95 155 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 184 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.58 x (healthy ≤ 1.30 x); res.treeRss.max 1270 MiB (healthy ≤ 1200 MiB); store.longWrites 2 (healthy ≤ 0)
- ref@rust-6f326fb8652b outside healthy limits: hook.preToolUse.p95 193 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 501 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.55 x (healthy ≤ 1.30 x)
- stress@rust-6f326fb8652b: wt1: hook failure, omission or timeout; wt1: missing recovery delivery 9; wt1: missed fix 9; wt2: hook failure, omission or timeout; wt2: wrong or late broad 23; wt4: hook failure, omission or timeout; wt4: missing recovery delivery 4; wt4: missed fix 4; wt5: no SessionStart binding; wt5: hook failure, omission or timeout; hook failure, omission or timeout; missing recovery delivery 9; missed fix 9; hook failure, omission or timeout; wrong or late broad 23; hook failure, omission or timeout; missing recovery delivery 4; missed fix 4; no SessionStart binding; hook failure, omission or timeout; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-5ccbbc7cc169 | rust-6f326fb8652b | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 107 | 171 | +59% |
| ref | hook.preToolUse.p95 | 155 | 193 | +24% |
| ref | hook.preToolUse.p99 | 166 | 196 | +18% |
| ref | hook.preToolUse.max | 169 | 197 | +17% |
| ref | hook.postToolBatch.p50 | 130 | 421 | +223% |
| ref | hook.postToolBatch.p95 | 184 | 501 | +173% |
| ref | hook.postToolBatch.p99 | 192 | 512 | +167% |
| ref | hook.postToolBatch.max | 194 | 514 | +165% |
| ref | hook.sessionStart.max | 206 | 272 | +32% |
| ref | hook.stop.max | 184 | 208 | +13% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 225 | 70 | -69% |
| ref | cmd.statusJson.p95 | 208 | 63 | -70% |
| ref | cmd.start.main | 677 | 194 | -71% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.6 | 1.5 | -2% |
| ref | cmd.runAll | 30 | 29 | -3% |
| ref | cold.analysisSettle ms | 1426 | 1150 | -19% |
| ref | session.pushFail.p50 | 1297 | 1612 | +24% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1650 | 1539 | -7% |
| ref | session.verdict.p95 | 2738 | 2817 | +3% |
| ref | session.verdict.within60s | 100 | 100 | +0% |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 28 | 26 | -9% |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 678 | 195 | -71% |
| ref | cold.returned ms | 678 | 195 | -71% |
| ref | cold.publication ms | 5834 | 5007 | -14% |
| ref | cold.firstResult ms | 15889 | 14442 | -9% |
| ref | cold.settled ms | 31681 | 30082 | -5% |
| ref | cold.quiet ms | 33681 | 32083 | -5% |
| ref | peak.rss MiB | 1270 | 964 | -24% |
| ref | peak.pss MiB | 786 | 546 | -31% |
| ref | peak.rssPerRoot MiB | 1270 | 964 | -24% |
| ref | peak.pssPerRoot MiB | 786 | 546 | -31% |
| ref | idle.rss MiB | 584 | 226 | -61% |
| ref | idle.pss MiB | 441 | 187 | -58% |
| ref | idle.rssPerRoot MiB | 584 | 226 | -61% |
| ref | idle.pssPerRoot MiB | 441 | 187 | -58% |
| ref | foreground peak.rss MiB | 132 | 27 | -79% |
| ref | foreground peak.pss MiB | 85 | 21 | -76% |
| ref | foreground peak.rssPerRoot MiB | 132 | 27 | -79% |
| ref | foreground peak.pssPerRoot MiB | 85 | 21 | -76% |
| ref | Stop +0s.rss MiB | 627 | 299 | -52% |
| ref | Stop +0s.pss MiB | 482 | 260 | -46% |
| ref | Stop +0s.rssPerRoot MiB | 627 | 299 | -52% |
| ref | Stop +0s.pssPerRoot MiB | 482 | 260 | -46% |
| ref | Stop +0s.observed children | 1 | 1 | +0% |
| ref | Stop +0s.boundary PSS MiB | 482 | 260 | -46% |
| ref | Stop +0s.boundary RSS MiB | 627 | 300 | -52% |
| ref | Stop +0s.store bytes | 6381568 | 7311360 | +15% |
| ref | Stop +0s.store WAL bytes | 5768032 | 2401992 | -58% |
| ref | Stop +0s.code bytes | 6909952 | 7385088 | +7% |
| ref | Stop +0s.code WAL bytes | 7527272 | 3419632 | -55% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 5146 | 4688 | -9% |
| ref | session.pushRecovery.p50 ms | 1277 | 1647 | +29% |
| ref | clone.idle CPU % | 1.5 | 1.4 | -9% |
| ref | clone.session CPU s | 243 | 249 | +2% |
| ref | clone.session CPU s/root | 243 | 249 | +2% |
| ref | res.cpuPerEdit | 13 | 13 | +2% |
| ref | cmd.impact.s | 0.5 | 0.1 | -86% |
| ref | res.impact.rss | 127 | unknown |  |
| ref | store.longWrites | 2 | 0 | -100% |
| ref | store.longWrite.maxMs | 389 | 0 | -100% |
| ref | score | 73 | 90 | +24% |

## Diagnostics (not compared)

- ref@ts-5ccbbc7cc169: {"lockFailures":0,"storeExecutionMs":1492,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":7,"maxMs":7,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-6f326fb8652b: {"windows":{"stop+0":{"main":{"commits":210,"committedChanges":528484,"busyAttempts":0,"busyUs":0,"waitUs":14267,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":243,"committedChanges":38856,"busyAttempts":0,"busyUs":0,"waitUs":37386,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":660891,"waitUs":101132,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":125562}
