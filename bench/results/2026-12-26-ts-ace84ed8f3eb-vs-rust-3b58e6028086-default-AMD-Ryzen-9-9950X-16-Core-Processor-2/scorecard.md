# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-3b58e6028086 · default · Node v26.13.0 · AMD Ryzen 9 9950X 16-Core Processor
Calibration SHA-256 (MiB/s): 2283/2240/2312. Installed: {"p100":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-3b58e6028086 exit 1
- size-s@ts-ace84ed8f3eb outside healthy limits: hook.preToolUse.p95 107 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 180 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.48 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- size-s@rust-3b58e6028086 outside healthy limits: store.longWrites 1 (healthy ≤ 0)
- stress@rust-3b58e6028086: wt0: missing recovery delivery 9; wt0: missed fix 9; wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; stale or missing result edc76cee8cc30449/m0 revision 19; Error: stale or missing result edc76cee8cc30449/m0 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:93:16)
    at measure (file:///home/user/bench/paired-cell.mjs:173:9)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5); missing recovery delivery 9; missed fix 9; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-ace84ed8f3eb: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-ace84ed8f3eb/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-3b58e6028086 | Δ% |
|---|---|---:|---:|---:|
| size-s | hook.preToolUse.p50 | 70 | 12 | -83% |
| size-s | hook.preToolUse.p95 | 107 | 22 | -80% |
| size-s | hook.preToolUse.p99 | 129 | 28 | -78% |
| size-s | hook.preToolUse.max | 134 | 29 | -78% |
| size-s | hook.postToolBatch.p50 | 82 | 14 | -82% |
| size-s | hook.postToolBatch.p95 | 180 | 60 | -67% |
| size-s | hook.postToolBatch.p99 | 257 | 110 | -57% |
| size-s | hook.postToolBatch.max | 283 | 124 | -56% |
| size-s | hook.sessionStart.max | 82 | 75 | -9% |
| size-s | hook.stop.max | 134 | 115 | -15% |
| size-s | hook.overTimeout | 0 | 0 |  |
| size-s | cmd.status.p95 | 251 | 34 | -86% |
| size-s | cmd.statusJson.p95 | 215 | 17 | -92% |
| size-s | cmd.start.main | 620 | 150 | -76% |
| size-s | cmd.start.others.max | unknown | unknown |  |
| size-s | cmd.runAll.overhead | 1.5 | 1.2 | -21% |
| size-s | cmd.runAll | 15 | 11 | -25% |
| size-s | cold.analysisSettle ms | 186 | 1045 | +461% |
| size-s | session.pushFail.p50 | 1166 | 1053 | -10% |
| size-s | session.pushFail.missed | 0 | 0 |  |
| size-s | session.pushRecovery.missed | 0 | 0 |  |
| size-s | session.verdict.p50 | 1528 | 507 | -67% |
| size-s | session.verdict.p95 | 2154 | 1543 | -28% |
| size-s | session.verdict.within60s | 100 | 100 | +0% |
| size-s | session.verdict.wrong | 0 | 0 |  |
| size-s | session.broad.verdict | 15 | 12 | -18% |
| size-s | notice.falseAlarm | 0 | 0 |  |
| size-s | notice.unnamed | 0 | 0 |  |
| size-s | notice.wrongTest | 0 | 0 |  |
| size-s | notice.wrongSession | 0 | 0 |  |
| size-s | cold.ready ms | 621 | 150 | -76% |
| size-s | cold.returned ms | 621 | 150 | -76% |
| size-s | cold.publication ms | 2202 | 1201 | -45% |
| size-s | cold.firstResult ms | 14700 | 11422 | -22% |
| size-s | cold.settled ms | 15842 | 12434 | -22% |
| size-s | cold.quiet ms | 17849 | 14434 | -19% |
| size-s | peak.rss MiB | 827 | 735 | -11% |
| size-s | peak.pss MiB | 469 | 391 | -17% |
| size-s | peak.rssPerRoot MiB | 827 | 735 | -11% |
| size-s | peak.pssPerRoot MiB | 469 | 391 | -17% |
| size-s | idle.rss MiB | 451 | 201 | -55% |
| size-s | idle.pss MiB | 308 | 161 | -48% |
| size-s | idle.rssPerRoot MiB | 451 | 201 | -55% |
| size-s | idle.pssPerRoot MiB | 308 | 161 | -48% |
| size-s | foreground peak.rss MiB | 97 | 19 | -80% |
| size-s | foreground peak.pss MiB | 57 | 12 | -79% |
| size-s | foreground peak.rssPerRoot MiB | 97 | 19 | -80% |
| size-s | foreground peak.pssPerRoot MiB | 57 | 12 | -79% |
| size-s | Stop +0s.rss MiB | 468 | 308 | -34% |
| size-s | Stop +0s.pss MiB | 322 | 227 | -29% |
| size-s | Stop +0s.rssPerRoot MiB | 468 | 308 | -34% |
| size-s | Stop +0s.pssPerRoot MiB | 322 | 227 | -29% |
| size-s | Stop +0s.observed children | 1 | 2 | +100% |
| size-s | Stop +0s.boundary PSS MiB | 322 | 227 | -29% |
| size-s | Stop +0s.boundary RSS MiB | 468 | 308 | -34% |
| size-s | Stop +0s.store bytes | 1781760 | 1470464 | -17% |
| size-s | Stop +0s.store WAL bytes | 4461992 | 947632 | -79% |
| size-s | Stop +0s.code bytes | 1429504 | 1597440 | +12% |
| size-s | Stop +0s.code WAL bytes | 4268352 | 45352 | -99% |
| size-s | Stop +0s.lint bytes | unknown | 49152 |  |
| size-s | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-s | wait.p95 ms | 3653 | 3135 | -14% |
| size-s | session.pushRecovery.p50 ms | 1190 | 1050 | -12% |
| size-s | clone.idle CPU % | 0.5 | 1.0 | +103% |
| size-s | clone.session CPU s | 63 | 58 | -7% |
| size-s | clone.session CPU s/root | 63 | 58 | -7% |
| size-s | res.cpuPerEdit | 3.3 | 3.1 | -7% |
| size-s | cmd.impact.s | 0.4 | 0.0 | -93% |
| size-s | res.impact.rss | 95 | unknown |  |
| size-s | store.longWrites | 2 | 1 | -50% |
| size-s | store.longWrite.maxMs | 554 | 307 | -45% |
| size-s | score | 83 | 90 | +9% |

## Diagnostics (not compared)

- size-s@ts-ace84ed8f3eb: {"lockFailures":0,"storeExecutionMs":2656,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":98,"maxMs":98,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-s@rust-3b58e6028086: {"windows":{"stop+0":{"main":{"commits":166,"committedChanges":20059,"busyAttempts":0,"busyUs":0,"waitUs":9952,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":139,"committedChanges":1646,"busyAttempts":0,"busyUs":0,"waitUs":14460,"checkpointBusy":0,"holdsOver250ms":1,"writeHoldsOver250ms":1},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":13,"committedChanges":5878,"busyAttempts":0,"busyUs":0,"waitUs":449,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":45446,"waitUs":29476,"holdsOver250ms":1,"recentHolds":{"main":[],"code":[{"kind":"reconcile","root":"edc76cee8cc30449","mode":"immediate","holdUs":306627,"changes":1,"rollback":false}],"lint":[]},"maxHoldUs":306627}
