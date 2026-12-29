# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-934b8358993f · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1814/1788/1797. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

- ref@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 161 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 189 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@rust-934b8358993f-r1 outside healthy limits: hook.preToolUse.p95 103 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.38 x (healthy ≤ 1.30 x)
- ref@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 110 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 135 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.42 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- ref@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 87 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 132 ms (healthy ≤ 80 ms); store.longWrites 2 (healthy ≤ 0)
- ref@rust-934b8358993f-r3 outside healthy limits: cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x)
- size-l@ts-ace84ed8f3eb-r1: wt0: crap 2000 expected 2001, uncovered 2000 expected 2001; Error: wt0: crap 2000 expected 2001, uncovered 2000 expected 2001
    at file:///home/user/bench/paired-start.mjs:99:30
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:102:16)
    at measure (file:///home/user/bench/paired-cell.mjs:196:9)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- size-l@rust-934b8358993f-r1: missing leg or unmatched clone, keys, work or edits
- size-l@rust-934b8358993f-r2 outside healthy limits: hook.postToolBatch.p95 92 ms (healthy ≤ 80 ms); session.broad.verdict 200 s (healthy ≤ 180 s)
- size-l@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 104 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 297 ms (healthy ≤ 80 ms); session.broad.verdict 223 s (healthy ≤ 180 s); res.treeRss.max 1227 MiB (healthy ≤ 1200 MiB); store.longWrites 16 (healthy ≤ 0)
- size-l@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 134 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 343 ms (healthy ≤ 80 ms); cmd.status.p95 348 ms (healthy ≤ 300 ms); cmd.statusJson.p95 315 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.46 x (healthy ≤ 1.30 x); session.broad.verdict 226 s (healthy ≤ 180 s); store.longWrites 19 (healthy ≤ 0)
- size-l@rust-934b8358993f-r3 outside healthy limits: hook.postToolBatch.p95 153 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.39 x (healthy ≤ 1.30 x); session.broad.verdict 250 s (healthy ≤ 180 s); store.longWrites 1 (healthy ≤ 0)

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-934b8358993f | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 74 (65–90) | 16 (14–20) | -78% |
| ref | hook.preToolUse.p95 | 119 (87–161) | 82 (71–103) | -31% noise |
| ref | hook.preToolUse.p99 | 133 (94–188) | 96 (80–116) | -28% noise |
| ref | hook.preToolUse.max | 136 (96–195) | 99 (83–119) | -27% noise |
| ref | hook.postToolBatch.p50 | 98 (88–116) | 21 (18–26) | -78% |
| ref | hook.postToolBatch.p95 | 152 (132–189) | 61 (52–78) | -60% |
| ref | hook.postToolBatch.p99 | 172 (149–206) | 66 (55–82) | -62% |
| ref | hook.postToolBatch.max | 177 (152–211) | 67 (56–83) | -62% |
| ref | hook.sessionStart.max | 163 (150–175) | 160 (147–178) | -2% noise |
| ref | hook.stop.max | 127 (102–148) | 112 (96–124) | -12% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 223 (187–285) | 38 (30–52) | -83% |
| ref | cmd.statusJson.p95 | 189 (160–224) | 32 (28–39) | -83% |
| ref | cmd.start.main | 529 (456–667) | 184 (162–222) | -65% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.4 (1.3–1.4) | 1.3 (1.2–1.4) | -3% noise |
| ref | cmd.runAll | 50 (47–54) | 57 (52–62) | +12% noise |
| ref | cold.analysisSettle ms | 551 (135–1355) | 730 (37–1081) | +32% noise |
| ref | session.pushFail.p50 | 1225 (1188–1277) | 1068 (1054–1080) | -13% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1617 (1567–1667) | 921 (864–1027) | -43% |
| ref | session.verdict.p95 | 4981 (4519–5792) | 3606 (3397–3917) | -28% |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 49 (47–51) | 47 (45–49) | -5% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 530 (456–668) | 184 (162–223) | -65% |
| ref | cold.returned ms | 530 (456–668) | 184 (162–223) | -65% |
| ref | cold.publication ms | 3949 (3034–5609) | 2476 (1802–3018) | -37% |
| ref | cold.firstResult ms | 23335 (21036–27266) | 24938 (21046–28467) | +7% noise |
| ref | cold.settled ms | 51564 (47689–56457) | 57481 (51818–63461) | +11% noise |
| ref | cold.quiet ms | 53565 (49689–58458) | 60149 (55820–65462) | +12% noise |
| ref | peak.rss MiB | 952 (939–970) | 828 (828–829) | -13% |
| ref | peak.pss MiB | 644 (622–673) | 480 (480–481) | -25% |
| ref | peak.rssPerRoot MiB | 952 (939–970) | 828 (828–829) | -13% |
| ref | peak.pssPerRoot MiB | 644 (622–673) | 480 (480–481) | -25% |
| ref | idle.rss MiB | 636 (591–690) | 256 (252–260) | -60% |
| ref | idle.pss MiB | 494 (448–548) | 216 (213–220) | -56% |
| ref | idle.rssPerRoot MiB | 636 (591–690) | 256 (252–260) | -60% |
| ref | idle.pssPerRoot MiB | 494 (448–548) | 216 (213–220) | -56% |
| ref | foreground peak.rss MiB | 137 (135–138) | 23 | -83% |
| ref | foreground peak.pss MiB | 90 (88–91) | 15 | -83% |
| ref | foreground peak.rssPerRoot MiB | 137 (135–138) | 23 | -83% |
| ref | foreground peak.pssPerRoot MiB | 90 (88–91) | 15 | -83% |
| ref | Stop +0s.rss MiB | 637 (628–655) | 309 (304–314) | -52% |
| ref | Stop +0s.pss MiB | 494 (484–512) | 269 (264–274) | -45% |
| ref | Stop +0s.rssPerRoot MiB | 637 (628–655) | 309 (304–314) | -52% |
| ref | Stop +0s.pssPerRoot MiB | 494 (484–512) | 269 (264–274) | -45% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 494 (484–512) | 269 (264–274) | -45% |
| ref | Stop +0s.boundary RSS MiB | 637 (628–655) | 309 (304–314) | -52% |
| ref | Stop +0s.store bytes | 6915413 (6393856–7188480) | 7506603 (7483392–7548928) | +9% |
| ref | Stop +0s.store WAL bytes | 6631859 (4960512–8808592) | 2231699 (1998232–2426712) | -66% |
| ref | Stop +0s.code bytes | 6900395 (6897664–6905856) | 7386453 (7380992–7389184) | +7% |
| ref | Stop +0s.code WAL bytes | 13679805 (12454792–14403552) | 2418472 (2327832–2529712) | -82% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 9297 (8716–10204) | 7935 (7643–8393) | -15% |
| ref | session.pushRecovery.p50 ms | 1219 (1182–1290) | 1066 (1062–1073) | -13% |
| ref | clone.idle CPU % | 0.7 (0.5–0.9) | 0.7 (0.7–0.8) | +7% noise |
| ref | clone.session CPU s | 220 (204–238) | 219 (210–231) | -0% noise |
| ref | clone.session CPU s/root | 220 (204–238) | 219 (210–231) | -0% noise |
| ref | res.cpuPerEdit | 12 (11–13) | 12 (11–12) | -0% noise |
| ref | cmd.impact.s | 0.4 (0.3–0.4) | 0.1 (0.0–0.1) | -86% |
| ref | res.impact.rss | 137 (130–141) | unknown |  |
| ref | store.longWrites | 1.7 (1–2) | 0 | -100% |
| ref | store.longWrite.maxMs | 293 (273–326) | 0 | -100% |
| ref | score | 83 (83–85) | 98 (95–100) | +17% |

## Diagnostics (not compared)

- ref@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":2652,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":39,"maxMs":39,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-934b8358993f-r1: {"windows":{"stop+0":{"main":{"commits":239,"committedChanges":96726,"busyAttempts":0,"busyUs":0,"waitUs":34041,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":308,"committedChanges":35183,"busyAttempts":0,"busyUs":0,"waitUs":41744,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":220971,"waitUs":132791,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":87313}
- ref@rust-934b8358993f-r2: {"windows":{"stop+0":{"main":{"commits":239,"committedChanges":96726,"busyAttempts":0,"busyUs":0,"waitUs":17650,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":306,"committedChanges":35176,"busyAttempts":0,"busyUs":0,"waitUs":38079,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":220964,"waitUs":95688,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":96613}
- ref@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":1376,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":18,"maxMs":18,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":1400,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":27,"maxMs":27,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-934b8358993f-r3: {"windows":{"stop+0":{"main":{"commits":239,"committedChanges":96726,"busyAttempts":0,"busyUs":0,"waitUs":20521,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":308,"committedChanges":35184,"busyAttempts":0,"busyUs":0,"waitUs":33050,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":220972,"waitUs":85082,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":93719}
- size-l@rust-934b8358993f-r1: {"windows":{"stop+0":{"main":{"commits":271,"committedChanges":344446,"busyAttempts":0,"busyUs":0,"waitUs":70671,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":459,"committedChanges":125836,"busyAttempts":0,"busyUs":0,"waitUs":302816,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":98,"busyAttempts":0,"busyUs":0,"waitUs":56,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":27,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":51,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":826433,"waitUs":500773,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":196515}
- size-l@rust-934b8358993f-r2: {"windows":{"stop+0":{"main":{"commits":271,"committedChanges":344446,"busyAttempts":0,"busyUs":0,"waitUs":36060,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":449,"committedChanges":117419,"busyAttempts":0,"busyUs":0,"waitUs":58384,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":10,"committedChanges":8422,"busyAttempts":0,"busyUs":0,"waitUs":215,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":826338,"waitUs":261386,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":206453}
- size-l@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":5310,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":28,"maxMs":28,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":6739,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":18,"maxMs":18,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-934b8358993f-r3: {"windows":{"stop+0":{"main":{"commits":279,"committedChanges":344551,"busyAttempts":0,"busyUs":0,"waitUs":86574,"checkpointBusy":0,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":463,"committedChanges":125841,"busyAttempts":0,"busyUs":0,"waitUs":138739,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":3942,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":826443,"waitUs":441523,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"edit","root":"b7b08ab91d8e27b3","mode":"immediate","holdUs":257834,"changes":16,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":257834}
