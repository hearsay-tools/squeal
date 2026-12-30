# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-0426d0fc4fa2 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1846/1857/1823. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

- ref@ts-ace84ed8f3eb outside healthy limits: hook.preToolUse.p95 108 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 150 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.44 x (healthy ≤ 1.30 x); session.verdict.p50 4517 ms (healthy ≤ 3000 ms); store.longWrites 2 (healthy ≤ 0)
- ref@rust-0426d0fc4fa2 outside healthy limits: hook.preToolUse.p95 89 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 167 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x); session.verdict.p50 5070 ms (healthy ≤ 3000 ms)
- wt-3@ts-ace84ed8f3eb outside healthy limits: hook.preToolUse.p95 225 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 290 ms (healthy ≤ 80 ms); cmd.status.p95 435 ms (healthy ≤ 300 ms); cmd.statusJson.p95 356 ms (healthy ≤ 300 ms); session.broad.verdict 181 s (healthy ≤ 180 s); store.longWrites 7 (healthy ≤ 0)
- wt-3@rust-0426d0fc4fa2 outside healthy limits: hook.preToolUse.p95 144 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 493 ms (healthy ≤ 80 ms); session.broad.verdict 209 s (healthy ≤ 180 s)
- stress@ts-ace84ed8f3eb: Error: lost daemon during idle
    at boundary (file:///home/user/bench/paired-sessions.mjs:182:58)
    at async sessions (file:///home/user/bench/paired-sessions.mjs:223:26)
    at async measure (file:///home/user/bench/paired-cell.mjs:161:17)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; wrong or late broad 11; wt0: mismatched edit log; wrong or late break 8; wrong or late broad 11; wt1: mismatched edit log; wrong or late broad 11; wt2: mismatched edit log; wrong or late broad 11; wt3: mismatched edit log; wrong or late break 3; wrong or late broad 11; wt4: mismatched edit log; wrong or late broad 11; wt5: mismatched edit log; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@rust-0426d0fc4fa2: Error: missing or invalid clone Stats during settlement
    at settleStats (file:///home/user/bench/settle-stats.mjs:23:9)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5)
    at async stats (file:///home/user/bench/bridge.mjs:74:20)
    at async Object.status (file:///home/user/bench/bridge.mjs:134:17)
    at async settle (file:///home/user/bench/paired-start.mjs:71:30)
    at async Promise.all (index 1)
    at async settlePeers (file:///home/user/bench/paired-start.mjs:136:12)
    at async startup (file:///home/user/bench/paired-start.mjs:156:23)
    at async measure (file:///home/user/bench/paired-cell.mjs:154:5)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5); ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-0426d0fc4fa2/session-wt0.jsonl'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-0426d0fc4fa2 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 73 | 27 | -63% |
| ref | hook.preToolUse.p95 | 108 | 89 | -18% |
| ref | hook.preToolUse.p99 | 123 | 120 | -2% |
| ref | hook.preToolUse.max | 127 | 128 | +1% |
| ref | hook.postToolBatch.p50 | 88 | 40 | -54% |
| ref | hook.postToolBatch.p95 | 150 | 167 | +11% |
| ref | hook.postToolBatch.p99 | 161 | 280 | +74% |
| ref | hook.postToolBatch.max | 164 | 309 | +89% |
| ref | hook.sessionStart.max | 134 | 186 | +39% |
| ref | hook.stop.max | 144 | 188 | +30% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 171 | 59 | -65% |
| ref | cmd.statusJson.p95 | 179 | 70 | -61% |
| ref | cmd.start.main | 641 | 141 | -78% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.4 | 1.4 | -6% |
| ref | cmd.runAll | 62 | 53 | -15% |
| ref | cold.analysisSettle ms | 1453 | 1081 | -26% |
| ref | session.pushFail.p50 | 1207 | 1113 | -8% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 4517 | 5070 | +12% |
| ref | session.verdict.p95 | 4567 | 5394 | +18% |
| ref | session.verdict.within60s | 100 | 100 | +0% |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 50 | 62 | +23% |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 641 | 142 | -78% |
| ref | cold.returned ms | 641 | 142 | -78% |
| ref | cold.publication ms | 6270 | 3828 | -39% |
| ref | cold.firstResult ms | 28411 | 22715 | -20% |
| ref | cold.settled ms | 64393 | 53936 | -16% |
| ref | cold.quiet ms | 66394 | 55937 | -16% |
| ref | peak.rss MiB | 926 | 796 | -14% |
| ref | peak.pss MiB | 622 | 451 | -28% |
| ref | peak.rssPerRoot MiB | 926 | 796 | -14% |
| ref | peak.pssPerRoot MiB | 622 | 451 | -28% |
| ref | idle.rss MiB | 584 | 252 | -57% |
| ref | idle.pss MiB | 441 | 212 | -52% |
| ref | idle.rssPerRoot MiB | 584 | 252 | -57% |
| ref | idle.pssPerRoot MiB | 441 | 212 | -52% |
| ref | foreground peak.rss MiB | 133 | 22 | -83% |
| ref | foreground peak.pss MiB | 86 | 15 | -83% |
| ref | foreground peak.rssPerRoot MiB | 133 | 22 | -83% |
| ref | foreground peak.pssPerRoot MiB | 86 | 15 | -83% |
| ref | Stop +0s.rss MiB | 628 | 306 | -51% |
| ref | Stop +0s.pss MiB | 486 | 267 | -45% |
| ref | Stop +0s.rssPerRoot MiB | 628 | 306 | -51% |
| ref | Stop +0s.pssPerRoot MiB | 486 | 267 | -45% |
| ref | Stop +0s.observed children | 1 | 1 | +0% |
| ref | Stop +0s.boundary PSS MiB | 486 | 267 | -45% |
| ref | Stop +0s.boundary RSS MiB | 628 | 306 | -51% |
| ref | Stop +0s.store bytes | 6782976 | 7094272 | +5% |
| ref | Stop +0s.store WAL bytes | 8705592 | 2134192 | -75% |
| ref | Stop +0s.code bytes | 6877184 | 7364608 | +7% |
| ref | Stop +0s.code WAL bytes | 8899232 | 2327832 | -74% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 29606 | 36256 | +22% |
| ref | session.pushRecovery.p50 ms | 1199 | 1118 | -7% |
| ref | clone.idle CPU % | 0.5 | 0.9 | +84% |
| ref | clone.session CPU s | 193 | 247 | +28% |
| ref | clone.session CPU s/root | 193 | 247 | +28% |
| ref | res.cpuPerEdit | 19 | 25 | +28% |
| ref | cmd.impact.s | 0.3 | 0.1 | -76% |
| ref | res.impact.rss | 119 | unknown |  |
| ref | store.longWrites | 2 | 0 | -100% |
| ref | store.longWrite.maxMs | 307 | 0 | -100% |
| ref | score | 81 | 91 | +12% |
| wt-3 | hook.preToolUse.p50 | 112 | 37 | -67% |
| wt-3 | hook.preToolUse.p95 | 225 | 144 | -36% |
| wt-3 | hook.preToolUse.p99 | 254 | 159 | -37% |
| wt-3 | hook.preToolUse.max | 265 | 161 | -39% |
| wt-3 | hook.postToolBatch.p50 | 169 | 49 | -71% |
| wt-3 | hook.postToolBatch.p95 | 290 | 493 | +70% |
| wt-3 | hook.postToolBatch.p99 | 333 | 552 | +66% |
| wt-3 | hook.postToolBatch.max | 364 | 577 | +59% |
| wt-3 | hook.sessionStart.max | 177 | 249 | +40% |
| wt-3 | hook.stop.max | 207 | 220 | +6% |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 435 | 83 | -81% |
| wt-3 | cmd.statusJson.p95 | 356 | 68 | -81% |
| wt-3 | cmd.start.main | 859 | 156 | -82% |
| wt-3 | cmd.start.others.max | 418 | 224 | -46% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 70 | 69 | -1% |
| wt-3 | cold.analysisSettle ms | 1468 | 1112 | -24% |
| wt-3 | session.pushFail.p50 | 1382 | 1900 | +37% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1844 | 1142 | -38% |
| wt-3 | session.verdict.p95 | 7314 | 6047 | -17% |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 181 | 209 | +16% |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 859 | 156 | -82% |
| wt-3 | cold.returned ms | 859 | 156 | -82% |
| wt-3 | cold.publication ms | 8267 | 6225 | -25% |
| wt-3 | cold.firstResult ms | 33669 | 31010 | -8% |
| wt-3 | cold.settled ms | 71833 | 69931 | -3% |
| wt-3 | cold.quiet ms | 73833 | 71935 | -3% |
| wt-3 | warm.ready ms | 418 | 224 | -46% |
| wt-3 | warm.returned ms | 418 | 224 | -46% |
| wt-3 | warm.publication ms | 1775 | 7673 | +332% |
| wt-3 | warm.firstResult ms | 1775 | 7673 | +332% |
| wt-3 | warm.settled ms | 3582 | 9190 | +157% |
| wt-3 | warm.quiet ms | 9624 | 13415 | +39% |
| wt-3 | peak.rss MiB | 2060 | 1430 | -31% |
| wt-3 | peak.pss MiB | 1298 | 794 | -39% |
| wt-3 | peak.rssPerRoot MiB | 687 | 477 | -31% |
| wt-3 | peak.pssPerRoot MiB | 433 | 265 | -39% |
| wt-3 | idle.rss MiB | 1401 | 599 | -57% |
| wt-3 | idle.pss MiB | 1037 | 459 | -56% |
| wt-3 | idle.rssPerRoot MiB | 467 | 200 | -57% |
| wt-3 | idle.pssPerRoot MiB | 346 | 153 | -56% |
| wt-3 | foreground peak.rss MiB | 423 | 63 | -85% |
| wt-3 | foreground peak.pss MiB | 271 | 26 | -90% |
| wt-3 | foreground peak.rssPerRoot MiB | 423 | 63 | -85% |
| wt-3 | foreground peak.pssPerRoot MiB | 271 | 26 | -90% |
| wt-3 | Stop +0s.rss MiB | 1521 | 680 | -55% |
| wt-3 | Stop +0s.pss MiB | 1142 | 533 | -53% |
| wt-3 | Stop +0s.rssPerRoot MiB | 507 | 227 | -55% |
| wt-3 | Stop +0s.pssPerRoot MiB | 381 | 178 | -53% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% |
| wt-3 | Stop +0s.boundary PSS MiB | 1142 | 533 | -53% |
| wt-3 | Stop +0s.boundary RSS MiB | 1521 | 680 | -55% |
| wt-3 | Stop +0s.store bytes | 14917632 | 15712256 | +5% |
| wt-3 | Stop +0s.store WAL bytes | 4927552 | 2546192 | -48% |
| wt-3 | Stop +0s.code bytes | 12464128 | 12935168 | +4% |
| wt-3 | Stop +0s.code WAL bytes | 29734072 | 2323712 | -92% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1247 | 549 | -56% |
| wt-3 | Stop +120s.pss MiB | 904 | 429 | -52% |
| wt-3 | Stop +120s.rssPerRoot MiB | 416 | 183 | -56% |
| wt-3 | Stop +120s.pssPerRoot MiB | 301 | 143 | -52% |
| wt-3 | Stop +120s.observed children | 4 | 4 | +0% |
| wt-3 | Stop +120s.boundary PSS MiB | 502 | 234 | -53% |
| wt-3 | Stop +120s.boundary RSS MiB | 717 | 278 | -61% |
| wt-3 | Stop +120s.store bytes | 15282176 | 15998976 | +5% |
| wt-3 | Stop +120s.store WAL bytes | 65952 | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12464128 | 12935168 | +4% |
| wt-3 | Stop +120s.code WAL bytes | 29734072 | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 713 | 102 | -86% |
| wt-3 | Stop +420s.pss MiB | 498 | 99 | -80% |
| wt-3 | Stop +420s.rssPerRoot MiB | 238 | 34 | -86% |
| wt-3 | Stop +420s.pssPerRoot MiB | 166 | 33 | -80% |
| wt-3 | Stop +420s.observed children | 0 | 4 |  |
| wt-3 | Stop +420s.boundary PSS MiB | 497 | 99 | -80% |
| wt-3 | Stop +420s.boundary RSS MiB | 712 | 102 | -86% |
| wt-3 | Stop +420s.store bytes | 15282176 | 15998976 | +5% |
| wt-3 | Stop +420s.store WAL bytes | 57712 | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12464128 | 12935168 | +4% |
| wt-3 | Stop +420s.code WAL bytes | 29734072 | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 145838 | 168445 | +16% |
| wt-3 | session.pushRecovery.p50 ms | 1417 | 1158 | -18% |
| wt-3 | clone.idle CPU % | 2.4 | 2.6 | +8% |
| wt-3 | clone.session CPU s | 643 | 717 | +12% |
| wt-3 | clone.session CPU s/root | 214 | 239 | +12% |
| wt-3 | res.cpuPerEdit | 21 | 24 | +12% |
| wt-3 | cmd.impact.s | 0.4 | 0.1 | -83% |
| wt-3 | res.impact.rss | 147 | unknown |  |
| wt-3 | store.longWrites | 7 | 0 | -100% |
| wt-3 | store.longWrite.maxMs | 443 | 0 | -100% |
| wt-3 | score | 63 | 91 | +44% |

## Diagnostics (not compared)

- ref@ts-ace84ed8f3eb: {"lockFailures":0,"storeExecutionMs":1520,"hookWriteWait":{"seen":true,"taken":28,"p95MaxMs":9,"maxMs":9,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-0426d0fc4fa2: {"windows":{"stop+0":{"main":{"commits":159,"committedChanges":78853,"busyAttempts":0,"busyUs":0,"waitUs":50547,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":214,"committedChanges":33438,"busyAttempts":0,"busyUs":0,"waitUs":58274,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":201359,"waitUs":141784,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":95882}
- wt-3@ts-ace84ed8f3eb: {"lockFailures":0,"storeExecutionMs":5445,"hookWriteWait":{"seen":true,"taken":88,"p95MaxMs":80,"maxMs":80,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-0426d0fc4fa2: {"windows":{"stop+0":{"main":{"commits":442,"committedChanges":285784,"busyAttempts":0,"busyUs":0,"waitUs":202008,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":735,"committedChanges":93688,"busyAttempts":0,"busyUs":0,"waitUs":293775,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":4969,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":5,"committedChanges":3686,"busyAttempts":0,"busyUs":0,"waitUs":164,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":2307,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":605306,"waitUs":909180,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":163278}
