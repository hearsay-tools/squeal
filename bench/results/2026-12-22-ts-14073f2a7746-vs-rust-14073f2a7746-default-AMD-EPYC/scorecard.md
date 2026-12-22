# Squeal paired benchmark (squeal-pair/1)

ts-14073f2a7746 vs rust-14073f2a7746 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1929/1958/1987. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-14073f2a7746-r1 exit 1
- ref@ts-14073f2a7746-r1 outside healthy limits: hook.preToolUse.p95 105 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 111 ms (healthy ≤ 80 ms)
- ref@rust-14073f2a7746-r1 outside healthy limits: hook.preToolUse.p95 97 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 290 ms (healthy ≤ 80 ms)
- ref@rust-14073f2a7746-r2 outside healthy limits: hook.preToolUse.p95 97 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 263 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x)
- ref@ts-14073f2a7746-r2 outside healthy limits: hook.preToolUse.p95 86 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 128 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.37 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- ref@ts-14073f2a7746-r3 outside healthy limits: hook.preToolUse.p95 80 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 99 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.32 x (healthy ≤ 1.30 x)
- ref@rust-14073f2a7746-r3 outside healthy limits: hook.preToolUse.p95 95 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 263 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.30 x (healthy ≤ 1.30 x)
- stress@rust-14073f2a7746-r1: wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-14073f2a7746-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-14073f2a7746-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-14073f2a7746-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-14073f2a7746-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-14073f2a7746-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-14073f2a7746-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-14073f2a7746-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-14073f2a7746-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-14073f2a7746-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-14073f2a7746-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-14073f2a7746 | rust-14073f2a7746 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 57 (52–61) | 84 (83–84) | +46% |
| ref | hook.preToolUse.p95 | 90 (80–105) | 97 (95–97) | +7% noise |
| ref | hook.preToolUse.p99 | 98 (89–114) | 99 (97–100) | +1% noise |
| ref | hook.preToolUse.max | 100 (91–116) | 99 (98–100) | -1% noise |
| ref | hook.postToolBatch.p50 | 73 (66–81) | 217 (207–227) | +195% |
| ref | hook.postToolBatch.p95 | 113 (99–128) | 272 (263–290) | +142% |
| ref | hook.postToolBatch.p99 | 116 (101–130) | 296 (288–301) | +155% |
| ref | hook.postToolBatch.max | 117 (102–130) | 303 (296–311) | +159% |
| ref | hook.sessionStart.max | 118 (92–140) | 125 (119–134) | +6% noise |
| ref | hook.stop.max | 122 (90–154) | 88 (83–92) | -28% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 155 (137–164) | 43 (39–48) | -72% |
| ref | cmd.statusJson.p95 | 150 (135–160) | 35 (34–36) | -77% |
| ref | cmd.start.main | 397 (387–413) | 107 (81–157) | -73% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.3 (1.3–1.4) | 1.3 | -2% noise |
| ref | cmd.runAll | 44 (43–45) | 42 (41–43) | -6% |
| ref | cold.analysisSettle ms | 520 (123–1299) | 1071 (1065–1076) | +106% noise |
| ref | session.pushFail.p50 | 1164 (1157–1168) | 1308 (1302–1317) | +12% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1502 (1493–1512) | 1418 (1378–1447) | -6% |
| ref | session.verdict.p95 | 4221 (3515–4583) | 3245 (3216–3298) | -23% |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 42 (41–43) | 40 (39–41) | -5% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 397 (387–413) | 107 (82–157) | -73% |
| ref | cold.returned ms | 397 (387–413) | 107 (82–157) | -73% |
| ref | cold.publication ms | 2542 (2401–2822) | 2004 (2001–2005) | -21% |
| ref | cold.firstResult ms | 19451 (18224–20295) | 18053 (17447–18659) | -7% noise |
| ref | cold.settled ms | 45370 (45093–45791) | 43174 (41946–43802) | -5% |
| ref | cold.quiet ms | 47371 (47094–47793) | 45174 (43946–45803) | -5% |
| ref | peak.rss MiB | 960 (951–969) | 640 (633–647) | -33% |
| ref | peak.pss MiB | 661 (658–663) | 415 (410–423) | -37% |
| ref | peak.rssPerRoot MiB | 960 (951–969) | 640 (633–647) | -33% |
| ref | peak.pssPerRoot MiB | 661 (658–663) | 415 (410–423) | -37% |
| ref | idle.rss MiB | 652 (637–669) | 237 (234–242) | -64% |
| ref | idle.pss MiB | 510 (495–526) | 198 (195–202) | -61% |
| ref | idle.rssPerRoot MiB | 652 (637–669) | 237 (234–242) | -64% |
| ref | idle.pssPerRoot MiB | 510 (495–526) | 198 (195–202) | -61% |
| ref | foreground peak.rss MiB | 134 (131–135) | 27 | -80% |
| ref | foreground peak.pss MiB | 87 (85–88) | 20 | -77% |
| ref | foreground peak.rssPerRoot MiB | 134 (131–135) | 27 | -80% |
| ref | foreground peak.pssPerRoot MiB | 87 (85–88) | 20 | -77% |
| ref | Stop +0s.rss MiB | 632 (625–642) | 319 (317–320) | -50% |
| ref | Stop +0s.pss MiB | 489 (482–499) | 279 (277–280) | -43% |
| ref | Stop +0s.rssPerRoot MiB | 632 (625–642) | 319 (317–320) | -50% |
| ref | Stop +0s.pssPerRoot MiB | 489 (482–499) | 279 (277–280) | -43% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 489 (482–499) | 279 (277–280) | -43% |
| ref | Stop +0s.boundary RSS MiB | 632 (625–642) | 319 (317–320) | -50% |
| ref | Stop +0s.store bytes | 6665557 (6406144–7172096) | 7311360 (7278592–7335936) | +10% |
| ref | Stop +0s.store WAL bytes | 6081152 (6052312–6130592) | 2349805 (2290752–2406112) | -61% |
| ref | Stop +0s.code bytes | 6888107 (6877184–6893568) | 7386453 (7385088–7389184) | +7% |
| ref | Stop +0s.code WAL bytes | 14230512 (14181072–14329392) | 2776912 (2426712–3464952) | -80% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 7913 (7190–8333) | 6719 (6572–6913) | -15% |
| ref | session.pushRecovery.p50 ms | 1158 (1145–1166) | 1307 (1294–1316) | +13% |
| ref | clone.idle CPU % | 0.5 (0.4–0.6) | 0.5 (0.5–0.6) | +0% noise |
| ref | clone.session CPU s | 187 (181–192) | 179 (175–183) | -5% noise |
| ref | clone.session CPU s/root | 187 (181–192) | 179 (175–183) | -5% noise |
| ref | res.cpuPerEdit | 9.8 (9.5–10) | 9.4 (9.2–9.6) | -5% noise |
| ref | cmd.impact.s | 0.2 (0.2–0.3) | 0.0 | -84% |
| ref | res.impact.rss | 134 (129–143) | unknown |  |
| ref | store.longWrites | 0.3 (0–1) | 0 | -100% noise |
| ref | store.longWrite.maxMs | 92 (0–275) | 0 | -100% noise |
| ref | score | 90 (83–95) | 91 (90–93) | +1% noise |

## Diagnostics (not compared)

- ref@ts-14073f2a7746-r1: {"lockFailures":0,"storeExecutionMs":1248,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":1,"maxMs":1,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-14073f2a7746-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":11268,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":37009,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658427,"waitUs":56217,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":55433}
- ref@rust-14073f2a7746-r2: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":15254,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":280,"committedChanges":32133,"busyAttempts":0,"busyUs":0,"waitUs":53195,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":5,"committedChanges":4219,"busyAttempts":0,"busyUs":0,"waitUs":467,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":658431,"waitUs":77212,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":57156}
- ref@ts-14073f2a7746-r2: {"lockFailures":0,"storeExecutionMs":1126,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":4,"maxMs":4,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-14073f2a7746-r3: {"lockFailures":0,"storeExecutionMs":900,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":25,"maxMs":25,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-14073f2a7746-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":17906,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":52260,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658427,"waitUs":92913,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":69252}
