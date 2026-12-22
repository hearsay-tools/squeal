# Squeal paired benchmark (squeal-pair/1)

ts-a9ea7ce8727c vs rust-a9ea7ce8727c · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2358/2379/2412. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-a9ea7ce8727c-r1 exit 1
- ref@ts-a9ea7ce8727c-r1 outside healthy limits: hook.preToolUse.p95 90 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 122 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x)
- ref@rust-a9ea7ce8727c-r1 outside healthy limits: hook.preToolUse.p95 219 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 271 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.40 x (healthy ≤ 1.30 x)
- ref@rust-a9ea7ce8727c-r2 outside healthy limits: hook.preToolUse.p95 159 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 300 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x)
- ref@ts-a9ea7ce8727c-r2 outside healthy limits: hook.preToolUse.p95 112 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 178 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x)
- ref@ts-a9ea7ce8727c-r3 outside healthy limits: hook.preToolUse.p95 194 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 335 ms (healthy ≤ 80 ms); cmd.status.p95 345 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x)
- ref@rust-a9ea7ce8727c-r3 outside healthy limits: hook.preToolUse.p95 94 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 242 ms (healthy ≤ 80 ms)
- stress@rust-a9ea7ce8727c-r1: wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; stale or missing result 532ee6bb920d68ac/m0 revision 19; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-a9ea7ce8727c-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-a9ea7ce8727c-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-a9ea7ce8727c-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-a9ea7ce8727c-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-a9ea7ce8727c-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-a9ea7ce8727c-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-a9ea7ce8727c-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-a9ea7ce8727c-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-a9ea7ce8727c-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-a9ea7ce8727c-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-a9ea7ce8727c | rust-a9ea7ce8727c | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 76 (54–107) | 80 (76–87) | +5% noise |
| ref | hook.preToolUse.p95 | 132 (90–194) | 157 (94–219) | +19% noise |
| ref | hook.preToolUse.p99 | 151 (101–195) | 189 (105–231) | +25% noise |
| ref | hook.preToolUse.max | 156 (104–195) | 196 (108–249) | +26% noise |
| ref | hook.postToolBatch.p50 | 98 (73–141) | 206 (204–209) | +111% |
| ref | hook.postToolBatch.p95 | 212 (122–335) | 271 (242–300) | +28% noise |
| ref | hook.postToolBatch.p99 | 251 (161–373) | 296 (273–329) | +18% noise |
| ref | hook.postToolBatch.max | 262 (174–381) | 303 (282–338) | +15% noise |
| ref | hook.sessionStart.max | 221 (159–319) | 144 (128–157) | -35% |
| ref | hook.stop.max | 178 (107–271) | 85 (76–92) | -52% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 263 (162–345) | 37 (35–40) | -86% |
| ref | cmd.statusJson.p95 | 235 (157–275) | 34 (30–38) | -85% |
| ref | cmd.start.main | 718 (383–1371) | 138 (92–228) | -81% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.3 (1.3–1.4) | 1.3 (1.1–1.4) | -5% noise |
| ref | cmd.runAll | 46 (43–53) | 46 (44–49) | -1% noise |
| ref | cold.analysisSettle ms | 879 (128–1284) | 1081 (1074–1088) | +23% noise |
| ref | session.pushFail.p50 | 1281 (1178–1485) | 1290 (1273–1303) | +1% noise |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1723 (1551–1993) | 1413 (1369–1497) | -18% |
| ref | session.verdict.p95 | 5966 (4542–8692) | 3434 (3208–3701) | -42% |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 48 (44–52) | 39 (38–41) | -19% |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 718 (383–1371) | 138 (92–228) | -81% |
| ref | cold.returned ms | 719 (383–1371) | 138 (93–228) | -81% |
| ref | cold.publication ms | 3351 (2602–4849) | 2343 (1803–2820) | -30% noise |
| ref | cold.firstResult ms | 21784 (18429–26890) | 19213 (18068–20116) | -12% noise |
| ref | cold.settled ms | 48069 (43148–55795) | 47146 (45678–49910) | -2% noise |
| ref | cold.quiet ms | 50071 (45148–57801) | 49150 (47678–51916) | -2% noise |
| ref | peak.rss MiB | 953 (929–985) | 632 (624–638) | -34% |
| ref | peak.pss MiB | 634 (605–650) | 407 (399–412) | -36% |
| ref | peak.rssPerRoot MiB | 953 (929–985) | 632 (624–638) | -34% |
| ref | peak.pssPerRoot MiB | 634 (605–650) | 407 (399–412) | -36% |
| ref | idle.rss MiB | 597 (562–638) | 241 (239–242) | -60% |
| ref | idle.pss MiB | 455 (420–496) | 201 (200–202) | -56% |
| ref | idle.rssPerRoot MiB | 597 (562–638) | 241 (239–242) | -60% |
| ref | idle.pssPerRoot MiB | 455 (420–496) | 201 (200–202) | -56% |
| ref | foreground peak.rss MiB | 133 (130–134) | 27 | -80% |
| ref | foreground peak.pss MiB | 86 (83–87) | 20 | -77% |
| ref | foreground peak.rssPerRoot MiB | 133 (130–134) | 27 | -80% |
| ref | foreground peak.pssPerRoot MiB | 86 (83–87) | 20 | -77% |
| ref | Stop +0s.rss MiB | 637 (613–658) | 314 (298–325) | -51% |
| ref | Stop +0s.pss MiB | 494 (468–515) | 275 (259–285) | -44% |
| ref | Stop +0s.rssPerRoot MiB | 637 (613–658) | 314 (298–325) | -51% |
| ref | Stop +0s.pssPerRoot MiB | 494 (468–515) | 275 (259–285) | -44% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 494 (468–515) | 275 (259–285) | -44% |
| ref | Stop +0s.boundary RSS MiB | 637 (613–658) | 314 (298–325) | -51% |
| ref | Stop +0s.store bytes | 6892203 (6381568–7155712) | 7308629 (7303168–7315456) | +6% |
| ref | Stop +0s.store WAL bytes | 6326979 (4223032–8787992) | 2246805 (2043552–2439072) | -64% |
| ref | Stop +0s.code bytes | 6905856 (6901760–6909952) | 7391915 (7385088–7401472) | +7% |
| ref | Stop +0s.code WAL bytes | 12008459 (7366592–14477712) | 1908965 (873472–2459672) | -84% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 10573 (8509–13261) | 6951 (6464–7404) | -34% |
| ref | session.pushRecovery.p50 ms | 1259 (1149–1454) | 1289 (1274–1300) | +2% noise |
| ref | clone.idle CPU % | 0.7 (0.5–0.7) | 0.8 (0.7–0.9) | +22% noise |
| ref | clone.session CPU s | 228 (193–268) | 176 (170–184) | -23% |
| ref | clone.session CPU s/root | 228 (193–268) | 176 (170–184) | -23% |
| ref | res.cpuPerEdit | 12 (10–14) | 9.3 (9.0–9.7) | -23% |
| ref | cmd.impact.s | 0.3 (0.2–0.3) | 0.0 (0.0–0.1) | -84% |
| ref | res.impact.rss | 128 (123–133) | unknown |  |
| ref | store.longWrites | 0 | 0 |  |
| ref | store.longWrite.maxMs | 0 | 0 |  |
| ref | score | 91 (88–93) | 90 (88–93) | -1% noise |

## Diagnostics (not compared)

- ref@ts-a9ea7ce8727c-r1: {"lockFailures":0,"storeExecutionMs":1335,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":7,"maxMs":7,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-a9ea7ce8727c-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":17498,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":272,"committedChanges":30345,"busyAttempts":0,"busyUs":0,"waitUs":59935,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":13,"committedChanges":6007,"busyAttempts":0,"busyUs":0,"waitUs":139,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658431,"waitUs":97306,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":189727}
- ref@rust-a9ea7ce8727c-r2: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528442,"busyAttempts":0,"busyUs":0,"waitUs":22088,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":43072,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":658343,"waitUs":85460,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":170462}
- ref@ts-a9ea7ce8727c-r2: {"lockFailures":0,"storeExecutionMs":2113,"hookWriteWait":{"seen":true,"taken":51,"p95MaxMs":31,"maxMs":31,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-a9ea7ce8727c-r3: {"lockFailures":0,"storeExecutionMs":4020,"hookWriteWait":{"seen":true,"taken":52,"p95MaxMs":37,"maxMs":37,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-a9ea7ce8727c-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":15364,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":45593,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658423,"waitUs":76067,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":49142}
