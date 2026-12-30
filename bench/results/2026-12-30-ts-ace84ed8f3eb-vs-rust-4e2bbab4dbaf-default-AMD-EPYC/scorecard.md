# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-4e2bbab4dbaf · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1750/1787/1794. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

- ref@ts-ace84ed8f3eb outside healthy limits: hook.preToolUse.p95 172 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 260 ms (healthy ≤ 80 ms); cmd.status.p95 354 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.58 x (healthy ≤ 1.30 x); session.verdict.p50 6763 ms (healthy ≤ 3000 ms); store.longWrites 2 (healthy ≤ 0)
- ref@rust-4e2bbab4dbaf outside healthy limits: hook.preToolUse.p95 121 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 160 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x); session.verdict.p50 4824 ms (healthy ≤ 3000 ms)
- wt-3@ts-ace84ed8f3eb outside healthy limits: hook.preToolUse.p95 188 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 287 ms (healthy ≤ 80 ms); cmd.status.p95 350 ms (healthy ≤ 300 ms); cmd.statusJson.p95 354 ms (healthy ≤ 300 ms); session.broad.verdict 230 s (healthy ≤ 180 s); store.longWrites 10 (healthy ≤ 0)
- wt-3@rust-4e2bbab4dbaf outside healthy limits: hook.preToolUse.p95 191 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 406 ms (healthy ≤ 80 ms); session.broad.verdict 250 s (healthy ≤ 180 s); store.longWrites 1 (healthy ≤ 0)
- stress@ts-ace84ed8f3eb: Error: {"ms":600612.987403,"code":3,"killed":false,"stdout":"Checkpoint 668478ab-71cf-4df0-bdac-9b2775242187 has no verdict: the deadline passed with 100 test files pending at revision 0; the checkpoint goes on in the daemon\nCheckpoint 668478ab-71cf-4df0-bdac-9b2775242187 started at revision 0: 500 test files to run, 0 already current\n\nRevision: 0\nKnown failures: 0; not current: 100 of 500 test files (100 running)\nAffected checks: 2800 passed (2400 tests, 400 test files loaded), 0 running, 0 queued; 100 test files without checks yet: 100 running, 0 queued\nFull-suite checkpoint: none completed at any revision (the counts are for revision 0; `squeal run --all` requests one)\nRunning: 100 test files: test/m459.test.ts, test/m46.test.ts, test/m460.test.ts, test/m461.test.ts, test/m462.test.ts, test/m463.test.ts, test/m464.test.ts, test/m465.test.ts, test/m466.test.ts, test/m467.test.ts and 90 more\nOutstanding:\n  a checkpoint in progress: `run --all` requested at revision 0, started 9 min ago: 400 of 500 test files done; `squeal run --all --wait` waits for it\n  100 test files in the vitest tier of 100 test files running since 06:49:19, 96 of them ended: test/m459.test.ts, test/m46.test.ts, test/m460.test.ts and 97 more; no command runs them sooner (a running tier is not interrupted)\nComplexity: 0 functions over 20; squeal code lists them.\nCoverage: 0 functions over CRAP 30, 0 untested; 222 files wait for test runs, which squeal run --all makes; 1 file unknown (1 because no test Squeal runs loads them); squeal code lists them.\nMore: `squeal status --full` adds the worktree and daemon and 1 note\n","stderr":""}
    at checkpoint (file:///home/user/bench/paired-start.mjs:125:39)
    at async startup (file:///home/user/bench/paired-start.mjs:152:5)
    at async measure (file:///home/user/bench/paired-cell.mjs:154:5)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-ace84ed8f3eb/session-wt0.jsonl'; missing leg or unmatched clone, keys, work or edits
- stress@rust-4e2bbab4dbaf: Error: {"ms":600010.982092,"code":3,"killed":false,"stdout":"Checkpoint 9b676c15-5efc-4281-8186-b55f124eb2e4 has no verdict: the deadline passed before every test file had a result at its present inputs; the checkpoint goes on in the daemon\nCheckpoint 9b676c15-5efc-4281-8186-b55f124eb2e4 started at revision 0: 500 test files to run, 0 already current\n","stderr":""}
    at checkpoint (file:///home/user/bench/paired-start.mjs:125:39)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5)
    at async startup (file:///home/user/bench/paired-start.mjs:152:5)
    at async measure (file:///home/user/bench/paired-cell.mjs:154:5)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-4e2bbab4dbaf/session-wt0.jsonl'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-4e2bbab4dbaf | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 113 | 30 | -73% |
| ref | hook.preToolUse.p95 | 172 | 121 | -30% |
| ref | hook.preToolUse.p99 | 198 | 173 | -13% |
| ref | hook.preToolUse.max | 205 | 186 | -9% |
| ref | hook.postToolBatch.p50 | 174 | 52 | -70% |
| ref | hook.postToolBatch.p95 | 260 | 160 | -38% |
| ref | hook.postToolBatch.p99 | 263 | 296 | +13% |
| ref | hook.postToolBatch.max | 264 | 330 | +25% |
| ref | hook.sessionStart.max | 334 | 279 | -17% |
| ref | hook.stop.max | 292 | 209 | -28% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 354 | 57 | -84% |
| ref | cmd.statusJson.p95 | 288 | 71 | -76% |
| ref | cmd.start.main | 767 | 242 | -68% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.6 | 1.3 | -15% |
| ref | cmd.runAll | 74 | 76 | +2% |
| ref | cold.analysisSettle ms | 2799 | 1121 | -60% |
| ref | session.pushFail.p50 | 1400 | 1114 | -20% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 6763 | 4824 | -29% |
| ref | session.verdict.p95 | 7030 | 6109 | -13% |
| ref | session.verdict.within60s | 100 | 100 | +0% |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 77 | 65 | -15% |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 768 | 242 | -68% |
| ref | cold.returned ms | 768 | 242 | -68% |
| ref | cold.publication ms | 8473 | 7471 | -12% |
| ref | cold.firstResult ms | 35745 | 36684 | +3% |
| ref | cold.settled ms | 77992 | 76927 | -1% |
| ref | cold.quiet ms | 79994 | 78928 | -1% |
| ref | peak.rss MiB | 954 | 810 | -15% |
| ref | peak.pss MiB | 593 | 464 | -22% |
| ref | peak.rssPerRoot MiB | 954 | 810 | -15% |
| ref | peak.pssPerRoot MiB | 593 | 464 | -22% |
| ref | idle.rss MiB | 545 | 255 | -53% |
| ref | idle.pss MiB | 402 | 215 | -46% |
| ref | idle.rssPerRoot MiB | 545 | 255 | -53% |
| ref | idle.pssPerRoot MiB | 402 | 215 | -46% |
| ref | foreground peak.rss MiB | 142 | 23 | -84% |
| ref | foreground peak.pss MiB | 95 | 15 | -84% |
| ref | foreground peak.rssPerRoot MiB | 142 | 23 | -84% |
| ref | foreground peak.pssPerRoot MiB | 95 | 15 | -84% |
| ref | Stop +0s.rss MiB | 621 | 411 | -34% |
| ref | Stop +0s.pss MiB | 476 | 331 | -31% |
| ref | Stop +0s.rssPerRoot MiB | 621 | 411 | -34% |
| ref | Stop +0s.pssPerRoot MiB | 476 | 331 | -31% |
| ref | Stop +0s.observed children | 1 | 2 | +100% |
| ref | Stop +0s.boundary PSS MiB | 476 | 331 | -31% |
| ref | Stop +0s.boundary RSS MiB | 621 | 411 | -34% |
| ref | Stop +0s.store bytes | 6770688 | 7090176 | +5% |
| ref | Stop +0s.store WAL bytes | 4515552 | 2167152 | -52% |
| ref | Stop +0s.code bytes | 6889472 | 7360512 | +7% |
| ref | Stop +0s.code WAL bytes | 8231792 | 181312 | -98% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 45453 | 38728 | -15% |
| ref | session.pushRecovery.p50 ms | 1343 | 1646 | +23% |
| ref | clone.idle CPU % | 1.3 | 0.9 | -30% |
| ref | clone.session CPU s | 268 | 269 | +0% |
| ref | clone.session CPU s/root | 268 | 269 | +0% |
| ref | res.cpuPerEdit | 27 | 27 | +0% |
| ref | cmd.impact.s | 0.5 | 0.1 | -87% |
| ref | res.impact.rss | 146 | unknown |  |
| ref | store.longWrites | 2 | 0 | -100% |
| ref | store.longWrite.maxMs | 353 | 0 | -100% |
| ref | score | 76 | 91 | +20% |
| wt-3 | hook.preToolUse.p50 | 122 | 33 | -73% |
| wt-3 | hook.preToolUse.p95 | 188 | 191 | +1% |
| wt-3 | hook.preToolUse.p99 | 240 | 244 | +2% |
| wt-3 | hook.preToolUse.max | 258 | 254 | -2% |
| wt-3 | hook.postToolBatch.p50 | 189 | 55 | -71% |
| wt-3 | hook.postToolBatch.p95 | 287 | 406 | +41% |
| wt-3 | hook.postToolBatch.p99 | 381 | 466 | +22% |
| wt-3 | hook.postToolBatch.max | 404 | 494 | +22% |
| wt-3 | hook.sessionStart.max | 268 | 260 | -3% |
| wt-3 | hook.stop.max | 273 | 220 | -20% |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 350 | 70 | -80% |
| wt-3 | cmd.statusJson.p95 | 354 | 81 | -77% |
| wt-3 | cmd.start.main | 619 | 282 | -54% |
| wt-3 | cmd.start.others.max | 409 | 189 | -54% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 66 | 82 | +24% |
| wt-3 | cold.analysisSettle ms | 1516 | 1194 | -21% |
| wt-3 | session.pushFail.p50 | 1410 | 1364 | -3% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1944 | 1162 | -40% |
| wt-3 | session.verdict.p95 | 7836 | 7001 | -11% |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 230 | 250 | +9% |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 619 | 283 | -54% |
| wt-3 | cold.returned ms | 619 | 283 | -54% |
| wt-3 | cold.publication ms | 7224 | 7681 | +6% |
| wt-3 | cold.firstResult ms | 30917 | 38574 | +25% |
| wt-3 | cold.settled ms | 68504 | 83731 | +22% |
| wt-3 | cold.quiet ms | 70505 | 85731 | +22% |
| wt-3 | warm.ready ms | 410 | 189 | -54% |
| wt-3 | warm.returned ms | 410 | 189 | -54% |
| wt-3 | warm.publication ms | 2097 | 10889 | +419% |
| wt-3 | warm.firstResult ms | 2097 | 10889 | +419% |
| wt-3 | warm.settled ms | 4384 | 12727 | +190% |
| wt-3 | warm.quiet ms | 6801 | 16903 | +149% |
| wt-3 | peak.rss MiB | 1856 | 1464 | -21% |
| wt-3 | peak.pss MiB | 1212 | 820 | -32% |
| wt-3 | peak.rssPerRoot MiB | 619 | 488 | -21% |
| wt-3 | peak.pssPerRoot MiB | 404 | 273 | -32% |
| wt-3 | idle.rss MiB | 1474 | 616 | -58% |
| wt-3 | idle.pss MiB | 1109 | 476 | -57% |
| wt-3 | idle.rssPerRoot MiB | 491 | 205 | -58% |
| wt-3 | idle.pssPerRoot MiB | 370 | 159 | -57% |
| wt-3 | foreground peak.rss MiB | 430 | 67 | -84% |
| wt-3 | foreground peak.pss MiB | 277 | 28 | -90% |
| wt-3 | foreground peak.rssPerRoot MiB | 430 | 67 | -84% |
| wt-3 | foreground peak.pssPerRoot MiB | 277 | 28 | -90% |
| wt-3 | Stop +0s.rss MiB | 1447 | 695 | -52% |
| wt-3 | Stop +0s.pss MiB | 1067 | 547 | -49% |
| wt-3 | Stop +0s.rssPerRoot MiB | 482 | 232 | -52% |
| wt-3 | Stop +0s.pssPerRoot MiB | 356 | 182 | -49% |
| wt-3 | Stop +0s.observed children | 3 | 3 | +0% |
| wt-3 | Stop +0s.boundary PSS MiB | 1067 | 547 | -49% |
| wt-3 | Stop +0s.boundary RSS MiB | 1447 | 695 | -52% |
| wt-3 | Stop +0s.store bytes | 15011840 | 15769600 | +5% |
| wt-3 | Stop +0s.store WAL bytes | 2826352 | 2665672 | -6% |
| wt-3 | Stop +0s.code bytes | 12496896 | 12894208 | +3% |
| wt-3 | Stop +0s.code WAL bytes | 14576592 | 2451432 | -83% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1225 | 626 | -49% |
| wt-3 | Stop +120s.pss MiB | 887 | 486 | -45% |
| wt-3 | Stop +120s.rssPerRoot MiB | 408 | 209 | -49% |
| wt-3 | Stop +120s.pssPerRoot MiB | 296 | 162 | -45% |
| wt-3 | Stop +120s.observed children | 3 | 3 | +0% |
| wt-3 | Stop +120s.boundary PSS MiB | 509 | 231 | -55% |
| wt-3 | Stop +120s.boundary RSS MiB | 724 | 275 | -62% |
| wt-3 | Stop +120s.store bytes | 15351808 | 16138240 | +5% |
| wt-3 | Stop +120s.store WAL bytes | 12392 | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12558336 | 12894208 | +3% |
| wt-3 | Stop +120s.code WAL bytes | 14576592 | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 726 | 99 | -86% |
| wt-3 | Stop +420s.pss MiB | 510 | 96 | -81% |
| wt-3 | Stop +420s.rssPerRoot MiB | 242 | 33 | -86% |
| wt-3 | Stop +420s.pssPerRoot MiB | 170 | 32 | -81% |
| wt-3 | Stop +420s.observed children | 1 | 12 | +1100% |
| wt-3 | Stop +420s.boundary PSS MiB | 510 | 96 | -81% |
| wt-3 | Stop +420s.boundary RSS MiB | 725 | 99 | -86% |
| wt-3 | Stop +420s.store bytes | 15351808 | 16138240 | +5% |
| wt-3 | Stop +420s.store WAL bytes | 12392 | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12558336 | 12894208 | +3% |
| wt-3 | Stop +420s.code WAL bytes | 14576592 | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 191169 | 230001 | +20% |
| wt-3 | session.pushRecovery.p50 ms | 1345 | 1187 | -12% |
| wt-3 | clone.idle CPU % | 3.1 | 3.2 | +2% |
| wt-3 | clone.session CPU s | 755 | 854 | +13% |
| wt-3 | clone.session CPU s/root | 252 | 285 | +13% |
| wt-3 | res.cpuPerEdit | 25 | 28 | +13% |
| wt-3 | cmd.impact.s | 0.6 | 0.1 | -88% |
| wt-3 | res.impact.rss | 131 | unknown |  |
| wt-3 | store.longWrites | 10 | 1 | -90% |
| wt-3 | store.longWrite.maxMs | 584 | 264 | -55% |
| wt-3 | score | 66 | 81 | +23% |

## Diagnostics (not compared)

- ref@ts-ace84ed8f3eb: {"lockFailures":0,"storeExecutionMs":3179,"hookWriteWait":{"seen":true,"taken":28,"p95MaxMs":19,"maxMs":19,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-4e2bbab4dbaf: {"windows":{"stop+0":{"main":{"commits":160,"committedChanges":78861,"busyAttempts":0,"busyUs":0,"waitUs":59889,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":198,"committedChanges":27085,"busyAttempts":0,"busyUs":0,"waitUs":80564,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":14,"committedChanges":6345,"busyAttempts":0,"busyUs":0,"waitUs":4196,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":201359,"waitUs":244234,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":133903}
- wt-3@ts-ace84ed8f3eb: {"lockFailures":0,"storeExecutionMs":6221,"hookWriteWait":{"seen":true,"taken":87,"p95MaxMs":45,"maxMs":45,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@rust-4e2bbab4dbaf: {"windows":{"stop+0":{"main":{"commits":438,"committedChanges":285992,"busyAttempts":0,"busyUs":0,"waitUs":233265,"checkpointBusy":0,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":729,"committedChanges":93569,"busyAttempts":0,"busyUs":0,"waitUs":372991,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":667,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":5,"committedChanges":3790,"busyAttempts":0,"busyUs":0,"waitUs":312,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":7094,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":3,"committedChanges":370,"busyAttempts":0,"busyUs":0,"waitUs":907,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":2,"committedChanges":4,"busyAttempts":0,"busyUs":0,"waitUs":1486,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":2,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":520,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":605873,"waitUs":1600654,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"results","root":"7d684f9e41e59599","mode":"immediate","holdUs":263538,"changes":6401,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":263538}
