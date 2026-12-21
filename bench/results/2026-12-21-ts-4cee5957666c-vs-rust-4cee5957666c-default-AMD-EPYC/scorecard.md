# Squeal paired benchmark (squeal-pair/1)

ts-4cee5957666c vs rust-4cee5957666c · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1781/1735/1786. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-4cee5957666c-r1 exit 1
- ref@ts-4cee5957666c-r1 outside healthy limits: hook.preToolUse.p95 108 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 163 ms (healthy ≤ 80 ms); store.longWrites 2 (healthy ≤ 0)
- ref@rust-4cee5957666c-r1 outside healthy limits: hook.preToolUse.p95 104 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 285 ms (healthy ≤ 80 ms)
- ref@rust-4cee5957666c-r2 outside healthy limits: hook.preToolUse.p95 127 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 332 ms (healthy ≤ 80 ms)
- ref@ts-4cee5957666c-r2 outside healthy limits: hook.preToolUse.p95 150 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 210 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.52 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@ts-4cee5957666c-r3 outside healthy limits: hook.preToolUse.p95 123 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 165 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.67 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@rust-4cee5957666c-r3 outside healthy limits: hook.preToolUse.p95 114 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 330 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.37 x (healthy ≤ 1.30 x)
- stress@rust-4cee5957666c-r1: Error: missing or invalid clone Stats
    at Module.stats (file:///home/user/bench/clone-socket.mjs:116:11)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5)
    at async stats (file:///home/user/bench/bridge.mjs:46:20)
    at async Object.status (file:///home/user/bench/bridge.mjs:78:17)
    at async settle (file:///home/user/bench/paired-start.mjs:65:30)
    at async Promise.all (index 4)
    at async startup (file:///home/user/bench/paired-start.mjs:133:23)
    at async measure (file:///home/user/bench/paired-cell.mjs:123:5)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:198:5)
    at async file:///home/user/bench/run-cell.mjs:150:3; ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-4cee5957666c-r1/session-wt0.jsonl'; missing leg or unmatched clone, keys, work or edits
- stress@ts-4cee5957666c-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-4cee5957666c-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-4cee5957666c-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-4cee5957666c-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-4cee5957666c-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-4cee5957666c-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-4cee5957666c-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-4cee5957666c-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-4cee5957666c-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-4cee5957666c-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-4cee5957666c | rust-4cee5957666c | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 82 (75–89) | 98 (93–101) | +20% |
| ref | hook.preToolUse.p95 | 127 (108–150) | 115 (104–127) | -10% noise |
| ref | hook.preToolUse.p99 | 141 (127–167) | 119 (104–137) | -16% noise |
| ref | hook.preToolUse.max | 145 (132–171) | 120 (104–140) | -18% noise |
| ref | hook.postToolBatch.p50 | 110 (99–129) | 258 (243–270) | +135% |
| ref | hook.postToolBatch.p95 | 180 (163–210) | 315 (285–332) | +76% |
| ref | hook.postToolBatch.p99 | 195 (169–245) | 356 (335–392) | +83% |
| ref | hook.postToolBatch.max | 198 (169–255) | 370 (335–412) | +86% |
| ref | hook.sessionStart.max | 170 (149–205) | 164 (150–189) | -4% noise |
| ref | hook.stop.max | 183 (151–231) | 108 (95–118) | -41% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 226 (184–262) | 50 (42–54) | -78% |
| ref | cmd.statusJson.p95 | 219 (192–248) | 46 (39–51) | -79% |
| ref | cmd.start.main | 511 (414–577) | 96 (85–119) | -81% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.5 (1.2–1.7) | 1.3 (1.2–1.4) | -13% noise |
| ref | cmd.runAll | 57 (49–66) | 49 (46–54) | -14% noise |
| ref | cold.analysisSettle ms | 1373 (1284–1462) | 1104 (1095–1111) | -20% |
| ref | session.pushFail.p50 | 1250 (1233–1280) | 1370 (1340–1387) | +10% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1610 (1559–1648) | 1566 (1496–1602) | -3% noise |
| ref | session.verdict.p95 | 5600 (4632–7506) | 3461 (3338–3542) | -38% |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 53 (52–53) | 46 (42–48) | -12% |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 511 (414–577) | 96 (85–119) | -81% |
| ref | cold.returned ms | 511 (414–577) | 96 (85–119) | -81% |
| ref | cold.publication ms | 4489 (2804–5835) | 2408 (2215–2604) | -46% |
| ref | cold.firstResult ms | 25789 (20838–30009) | 21422 (19924–23280) | -17% noise |
| ref | cold.settled ms | 59355 (50410–67914) | 50560 (47453–54875) | -15% noise |
| ref | cold.quiet ms | 61362 (52411–69916) | 52561 (49453–56875) | -14% noise |
| ref | peak.rss MiB | 941 (926–949) | 630 (624–632) | -33% |
| ref | peak.pss MiB | 616 (613–621) | 405 (402–408) | -34% |
| ref | peak.rssPerRoot MiB | 941 (926–949) | 630 (624–632) | -33% |
| ref | peak.pssPerRoot MiB | 616 (613–621) | 405 (402–408) | -34% |
| ref | idle.rss MiB | 568 (525–608) | 239 (236–244) | -58% |
| ref | idle.pss MiB | 426 (382–465) | 200 (196–205) | -53% |
| ref | idle.rssPerRoot MiB | 568 (525–608) | 239 (236–244) | -58% |
| ref | idle.pssPerRoot MiB | 426 (382–465) | 200 (196–205) | -53% |
| ref | foreground peak.rss MiB | 139 (137–142) | 27 (26–28) | -81% |
| ref | foreground peak.pss MiB | 92 (90–95) | 20 (19–21) | -78% |
| ref | foreground peak.rssPerRoot MiB | 139 (137–142) | 27 (26–28) | -81% |
| ref | foreground peak.pssPerRoot MiB | 92 (90–95) | 20 (19–21) | -78% |
| ref | Stop +0s.rss MiB | 608 (588–632) | 316 (298–326) | -48% |
| ref | Stop +0s.pss MiB | 463 (445–487) | 277 (258–287) | -40% |
| ref | Stop +0s.rssPerRoot MiB | 608 (588–632) | 316 (298–326) | -48% |
| ref | Stop +0s.pssPerRoot MiB | 463 (445–487) | 277 (258–287) | -40% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 463 (445–487) | 277 (258–287) | -40% |
| ref | Stop +0s.boundary RSS MiB | 608 (588–632) | 316 (298–326) | -48% |
| ref | Stop +0s.store bytes | 7170731 (7163904–7176192) | 7297707 (7286784–7311360) | +2% |
| ref | Stop +0s.store WAL bytes | 7238872 (5327192–8862152) | 2342939 (2266032–2401992) | -68% |
| ref | Stop +0s.code bytes | 6897664 (6889472–6905856) | 7389184 (7385088–7393280) | +7% |
| ref | Stop +0s.code WAL bytes | 12542685 (9315352–14551872) | 2417099 (2410232–2430832) | -81% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 10313 (9339–12186) | 7484 (7003–7758) | -27% |
| ref | session.pushRecovery.p50 ms | 1227 (1222–1231) | 1391 (1355–1418) | +13% |
| ref | clone.idle CPU % | 0.7 (0.6–0.8) | 0.8 (0.7–0.8) | +15% noise |
| ref | clone.session CPU s | 240 (231–251) | 209 (192–217) | -13% |
| ref | clone.session CPU s/root | 240 (231–251) | 209 (192–217) | -13% |
| ref | res.cpuPerEdit | 13 (12–13) | 11 (10–11) | -13% |
| ref | cmd.impact.s | 0.3 | 0.1 (0.0–0.1) | -83% |
| ref | res.impact.rss | 128 (118–139) | unknown |  |
| ref | store.longWrites | 2 | 0 | -100% |
| ref | store.longWrite.maxMs | 312 (288–336) | 0 | -100% |
| ref | score | 83 (80–85) | 92 (90–93) | +11% |

## Diagnostics (not compared)

- ref@ts-4cee5957666c-r1: {"lockFailures":0,"storeExecutionMs":1610,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":3,"maxMs":3,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-4cee5957666c-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":15895,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":50955,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":3,"committedChanges":658427,"waitUs":85053,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":83954}
- ref@rust-4cee5957666c-r2: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":17936,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36352,"busyAttempts":0,"busyUs":0,"waitUs":52705,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658431,"waitUs":98723,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":68793}
- ref@ts-4cee5957666c-r2: {"lockFailures":0,"storeExecutionMs":2039,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":36,"maxMs":36,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-4cee5957666c-r3: {"lockFailures":0,"storeExecutionMs":1765,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":56,"maxMs":56,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-4cee5957666c-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":21914,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":60437,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":658427,"waitUs":106633,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":76805}
