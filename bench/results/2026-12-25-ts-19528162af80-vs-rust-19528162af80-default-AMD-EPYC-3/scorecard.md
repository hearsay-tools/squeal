# Squeal paired benchmark (squeal-pair/1)

ts-19528162af80 vs rust-19528162af80 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2393/2403/2390. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

Added by hand: the three ref pairs and two size-l pairs are complete. The third Rust leg of `size-l` failed: one harmless edit had no verdict after 60 s, because a one-time request to run its files sooner was refused by the busy daemon (row 032-635). See [INCOMPLETE.md](INCOMPLETE.md).
failed size-l@rust-19528162af80-r3 exit 1
- ref@ts-19528162af80-r1 outside healthy limits: hook.preToolUse.p95 93 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 101 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.41 x (healthy ≤ 1.30 x)
- ref@rust-19528162af80-r1 outside healthy limits: hook.preToolUse.p95 89 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 164 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x)
- ref@rust-19528162af80-r2 outside healthy limits: hook.preToolUse.p95 106 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 185 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.38 x (healthy ≤ 1.30 x)
- ref@ts-19528162af80-r2 outside healthy limits: hook.preToolUse.p95 85 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 136 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.38 x (healthy ≤ 1.30 x)
- ref@ts-19528162af80-r3 outside healthy limits: hook.postToolBatch.p95 87 ms (healthy ≤ 80 ms)
- ref@rust-19528162af80-r3 outside healthy limits: hook.preToolUse.p95 88 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 164 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x)
- size-l@rust-19528162af80-r1 outside healthy limits: hook.preToolUse.p95 287 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 186 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.41 x (healthy ≤ 1.30 x); session.broad.verdict 184 s (healthy ≤ 180 s)
- size-l@ts-19528162af80-r1 outside healthy limits: hook.preToolUse.p95 88 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 336 ms (healthy ≤ 80 ms); cmd.status.p95 335 ms (healthy ≤ 300 ms); cmd.statusJson.p95 345 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.41 x (healthy ≤ 1.30 x); session.broad.verdict 192 s (healthy ≤ 180 s); res.treeRss.max 1220 MiB (healthy ≤ 1200 MiB); store.longWrites 15 (healthy ≤ 0)
- size-l@ts-19528162af80-r2 outside healthy limits: hook.preToolUse.p95 90 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 296 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.45 x (healthy ≤ 1.30 x); session.broad.verdict 224 s (healthy ≤ 180 s); res.treeRss.max 1235 MiB (healthy ≤ 1200 MiB); store.longWrites 17 (healthy ≤ 0)
- size-l@rust-19528162af80-r2 outside healthy limits: hook.preToolUse.p95 244 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 134 ms (healthy ≤ 80 ms)
- size-l@rust-19528162af80-r3: wt0: wrong or late benign 10; wrong or late benign 10; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- size-l@ts-19528162af80-r3: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@ts-19528162af80-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-19528162af80 | rust-19528162af80 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 53 (48–58) | 71 (64–75) | +35% |
| ref | hook.preToolUse.p95 | 84 (73–93) | 95 (88–106) | +13% noise |
| ref | hook.preToolUse.p99 | 90 (74–103) | 113 (94–125) | +26% noise |
| ref | hook.preToolUse.max | 92 (74–108) | 118 (96–135) | +28% noise |
| ref | hook.postToolBatch.p50 | 67 (64–68) | 14 (12–16) | -79% |
| ref | hook.postToolBatch.p95 | 108 (87–136) | 171 (164–185) | +58% |
| ref | hook.postToolBatch.p99 | 117 (87–159) | 213 (205–228) | +82% |
| ref | hook.postToolBatch.max | 120 (87–166) | 217 (207–232) | +80% |
| ref | hook.sessionStart.max | 102 (86–125) | 179 (125–254) | +75% |
| ref | hook.stop.max | 124 (93–153) | 101 (94–107) | -18% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 147 (123–159) | 42 (38–49) | -72% |
| ref | cmd.statusJson.p95 | 131 (118–146) | 42 (37–45) | -68% |
| ref | cmd.start.main | 478 (386–527) | 121 (92–146) | -75% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.4 (1.3–1.4) | 1.3 (1.3–1.4) | -1% noise |
| ref | cmd.runAll | 46 (45–47) | 47 (43–52) | +2% noise |
| ref | cold.analysisSettle ms | 516 (106–1331) | 1074 (1067–1077) | +108% noise |
| ref | session.pushFail.p50 | 1145 (1139–1151) | 1071 (1065–1076) | -6% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1503 (1457–1550) | 1324 (1315–1334) | -12% |
| ref | session.verdict.p95 | 4047 (3501–4529) | 3527 (3390–3634) | -13% noise |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 41 (39–43) | 42 (38–45) | +1% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 478 (386–527) | 121 (92–147) | -75% |
| ref | cold.returned ms | 478 (386–527) | 121 (92–147) | -75% |
| ref | cold.publication ms | 3210 (2622–4006) | 2476 (2002–3224) | -23% noise |
| ref | cold.firstResult ms | 20050 (19091–21235) | 20526 (18226–24117) | +2% noise |
| ref | cold.settled ms | 47142 (45530–48336) | 48377 (44319–52994) | +3% noise |
| ref | cold.quiet ms | 49143 (47530–50337) | 50378 (46320–54994) | +3% noise |
| ref | peak.rss MiB | 958 (947–975) | 799 (795–802) | -17% |
| ref | peak.pss MiB | 658 (652–663) | 452 (448–456) | -31% |
| ref | peak.rssPerRoot MiB | 958 (947–975) | 799 (795–802) | -17% |
| ref | peak.pssPerRoot MiB | 658 (652–663) | 452 (448–456) | -31% |
| ref | idle.rss MiB | 629 (597–650) | 241 (237–245) | -62% |
| ref | idle.pss MiB | 487 (454–507) | 201 (198–206) | -59% |
| ref | idle.rssPerRoot MiB | 629 (597–650) | 241 (237–245) | -62% |
| ref | idle.pssPerRoot MiB | 487 (454–507) | 201 (198–206) | -59% |
| ref | foreground peak.rss MiB | 136 (134–139) | 27 | -80% |
| ref | foreground peak.pss MiB | 89 (88–92) | 20 | -78% |
| ref | foreground peak.rssPerRoot MiB | 136 (134–139) | 27 | -80% |
| ref | foreground peak.pssPerRoot MiB | 89 (88–92) | 20 | -78% |
| ref | Stop +0s.rss MiB | 601 (591–613) | 293 (290–296) | -51% |
| ref | Stop +0s.pss MiB | 458 (448–470) | 254 (250–256) | -45% |
| ref | Stop +0s.rssPerRoot MiB | 601 (591–613) | 293 (290–296) | -51% |
| ref | Stop +0s.pssPerRoot MiB | 458 (448–470) | 254 (250–256) | -45% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 458 (448–470) | 254 (250–256) | -45% |
| ref | Stop +0s.boundary RSS MiB | 601 (591–613) | 293 (290–296) | -51% |
| ref | Stop +0s.store bytes | 6653269 (6385664–7151616) | 7427413 (7421952–7438336) | +12% |
| ref | Stop +0s.store WAL bytes | 6991672 (5912232–8903352) | 2256419 (2216592–2303112) | -68% |
| ref | Stop +0s.code bytes | 6894933 (6889472–6901760) | 7391915 (7385088–7401472) | +7% |
| ref | Stop +0s.code WAL bytes | 14181072 | 1876005 (922912–2364912) | -87% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 7845 (7383–8257) | 7295 (6778–7661) | -7% noise |
| ref | session.pushRecovery.p50 ms | 1145 (1137–1160) | 1073 (1061–1086) | -6% |
| ref | clone.idle CPU % | 0.5 (0.3–0.6) | 0.4 (0.4–0.6) | -6% noise |
| ref | clone.session CPU s | 184 (179–189) | 182 (166–191) | -1% noise |
| ref | clone.session CPU s/root | 184 (179–189) | 182 (166–191) | -1% noise |
| ref | res.cpuPerEdit | 9.7 (9.4–10.0) | 9.6 (8.7–10) | -1% noise |
| ref | cmd.impact.s | 0.3 (0.2–0.3) | 0.0 | -85% |
| ref | res.impact.rss | 133 (127–143) | unknown |  |
| ref | store.longWrites | 0 | 0 |  |
| ref | store.longWrite.maxMs | 0 | 0 |  |
| ref | score | 94 (93–98) | 93 | -2% noise |

## Diagnostics (not compared)

- ref@ts-19528162af80-r1: {"lockFailures":0,"storeExecutionMs":1043,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":6,"maxMs":6,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-19528162af80-r1: {"windows":{"stop+0":{"main":{"commits":223,"committedChanges":470554,"busyAttempts":0,"busyUs":0,"waitUs":13779,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":34976,"busyAttempts":0,"busyUs":0,"waitUs":28295,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":594583,"waitUs":59913,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":42537}
- ref@rust-19528162af80-r2: {"windows":{"stop+0":{"main":{"commits":223,"committedChanges":470554,"busyAttempts":0,"busyUs":0,"waitUs":14287,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":279,"committedChanges":34964,"busyAttempts":0,"busyUs":0,"waitUs":31207,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":594571,"waitUs":90345,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":71575}
- ref@ts-19528162af80-r2: {"lockFailures":0,"storeExecutionMs":1446,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-19528162af80-r3: {"lockFailures":0,"storeExecutionMs":1223,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":1,"maxMs":1,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-19528162af80-r3: {"windows":{"stop+0":{"main":{"commits":223,"committedChanges":470554,"busyAttempts":0,"busyUs":0,"waitUs":13011,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":269,"committedChanges":29103,"busyAttempts":0,"busyUs":0,"waitUs":20576,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":13,"committedChanges":5864,"busyAttempts":0,"busyUs":0,"waitUs":212,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":594574,"waitUs":60342,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":86931}
- size-l@rust-19528162af80-r1: {"windows":{"stop+0":{"main":{"commits":257,"committedChanges":1867553,"busyAttempts":0,"busyUs":0,"waitUs":50878,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":444,"committedChanges":125732,"busyAttempts":0,"busyUs":0,"waitUs":66663,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":98,"busyAttempts":0,"busyUs":0,"waitUs":42,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":62,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":87,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":4,"committedChanges":2349441,"waitUs":252770,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":143794}
- size-l@ts-19528162af80-r1: {"lockFailures":0,"storeExecutionMs":5956,"hookWriteWait":{"seen":true,"taken":51,"p95MaxMs":23,"maxMs":23,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-19528162af80-r2: {"lockFailures":0,"storeExecutionMs":5781,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":30,"maxMs":30,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-19528162af80-r2: {"windows":{"stop+0":{"main":{"commits":227,"committedChanges":1867552,"busyAttempts":0,"busyUs":0,"waitUs":17291,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":447,"committedChanges":125733,"busyAttempts":0,"busyUs":0,"waitUs":66918,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":4,"committedChanges":2349341,"waitUs":181834,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":121174}
