# Squeal paired benchmark (squeal-pair/1)

ts-b20115f15dd4 vs rust-b20115f15dd4 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1847/1837/1851. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-b20115f15dd4-r1 exit 1
- ref@ts-b20115f15dd4-r1 outside healthy limits: hook.preToolUse.p95 96 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 146 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.33 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- ref@rust-b20115f15dd4-r1 outside healthy limits: hook.preToolUse.p95 126 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 370 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.40 x (healthy ≤ 1.30 x)
- ref@rust-b20115f15dd4-r2 outside healthy limits: hook.preToolUse.p95 138 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 369 ms (healthy ≤ 80 ms)
- ref@ts-b20115f15dd4-r2 outside healthy limits: hook.postToolBatch.p95 107 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.37 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- ref@ts-b20115f15dd4-r3 outside healthy limits: hook.preToolUse.p95 91 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 121 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.39 x (healthy ≤ 1.30 x)
- ref@rust-b20115f15dd4-r3 outside healthy limits: hook.preToolUse.p95 120 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 288 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x)
- stress@rust-b20115f15dd4-r1: wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; stale or missing result 60c94b4479ddf6b0/m17 revision 19; Error: stale or missing result 60c94b4479ddf6b0/m17 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:155:13)
    at file:///home/user/bench/evidence.mjs:96:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:96:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:90:16)
    at measure (file:///home/user/bench/paired-cell.mjs:164:9)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5); wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-b20115f15dd4-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-b20115f15dd4-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-b20115f15dd4-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-b20115f15dd4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-b20115f15dd4-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-b20115f15dd4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-b20115f15dd4-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-b20115f15dd4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-b20115f15dd4-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-b20115f15dd4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-b20115f15dd4 | rust-b20115f15dd4 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 63 (52–69) | 104 (88–112) | +66% |
| ref | hook.preToolUse.p95 | 89 (79–96) | 128 (120–138) | +45% |
| ref | hook.preToolUse.p99 | 92 (79–99) | 134 (121–149) | +45% |
| ref | hook.preToolUse.max | 93 (79–101) | 135 (122–151) | +45% |
| ref | hook.postToolBatch.p50 | 84 (71–95) | 269 (228–298) | +222% |
| ref | hook.postToolBatch.p95 | 125 (107–146) | 342 (288–370) | +174% |
| ref | hook.postToolBatch.p99 | 132 (120–153) | 375 (309–440) | +183% |
| ref | hook.postToolBatch.max | 135 (124–155) | 384 (313–461) | +185% |
| ref | hook.sessionStart.max | 133 (112–155) | 191 (176–215) | +44% |
| ref | hook.stop.max | 104 (90–125) | 138 (96–161) | +32% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 175 (148–190) | 52 (49–55) | -70% |
| ref | cmd.statusJson.p95 | 173 (138–192) | 51 (47–54) | -71% |
| ref | cmd.start.main | 447 (407–511) | 98 (84–115) | -78% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.4 (1.3–1.4) | 1.3 (1.2–1.4) | -4% noise |
| ref | cmd.runAll | 49 (44–53) | 49 (42–54) | -0% noise |
| ref | cold.analysisSettle ms | 532 (138–1265) | 1093 (1066–1115) | +105% noise |
| ref | session.pushFail.p50 | 1183 (1154–1218) | 1392 (1318–1431) | +18% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1581 (1504–1638) | 1609 (1446–1719) | +2% noise |
| ref | session.verdict.p95 | 4460 (4108–4643) | 4153 (3340–4679) | -7% noise |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 44 (41–48) | 49 (41–56) | +10% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 447 (407–511) | 98 (85–115) | -78% |
| ref | cold.returned ms | 447 (407–511) | 98 (85–115) | -78% |
| ref | cold.publication ms | 3070 (2203–4205) | 2485 (2203–2848) | -19% noise |
| ref | cold.firstResult ms | 21770 (18033–25446) | 21160 (18059–22745) | -3% noise |
| ref | cold.settled ms | 50320 (44726–54856) | 50430 (43374–54959) | +0% noise |
| ref | cold.quiet ms | 52322 (46726–56856) | 52432 (45375–56961) | +0% noise |
| ref | peak.rss MiB | 945 (935–958) | 635 (616–653) | -33% |
| ref | peak.pss MiB | 645 (630–670) | 412 (397–425) | -36% |
| ref | peak.rssPerRoot MiB | 945 (935–958) | 635 (616–653) | -33% |
| ref | peak.pssPerRoot MiB | 645 (630–670) | 412 (397–425) | -36% |
| ref | idle.rss MiB | 585 (548–660) | 224 (214–239) | -62% |
| ref | idle.pss MiB | 443 (405–518) | 184 (174–200) | -58% |
| ref | idle.rssPerRoot MiB | 585 (548–660) | 224 (214–239) | -62% |
| ref | idle.pssPerRoot MiB | 443 (405–518) | 184 (174–200) | -58% |
| ref | foreground peak.rss MiB | 138 (135–141) | 27 | -81% |
| ref | foreground peak.pss MiB | 91 (87–94) | 20 | -78% |
| ref | foreground peak.rssPerRoot MiB | 138 (135–141) | 27 | -81% |
| ref | foreground peak.pssPerRoot MiB | 91 (87–94) | 20 | -78% |
| ref | Stop +0s.rss MiB | 618 (613–623) | 302 (290–327) | -51% |
| ref | Stop +0s.pss MiB | 475 (471–480) | 263 (250–288) | -45% |
| ref | Stop +0s.rssPerRoot MiB | 618 (613–623) | 302 (290–327) | -51% |
| ref | Stop +0s.pssPerRoot MiB | 475 (471–480) | 263 (250–288) | -45% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 475 (471–480) | 263 (250–288) | -45% |
| ref | Stop +0s.boundary RSS MiB | 618 (613–623) | 302 (290–327) | -51% |
| ref | Stop +0s.store bytes | 6656000 (6389760–7188480) | 7312725 (7303168–7319552) | +10% |
| ref | Stop +0s.store WAL bytes | 6832365 (5891632–8586112) | 2588765 (2298992–3110632) | -62% |
| ref | Stop +0s.code bytes | 6908587 (6901760–6918144) | 7393280 (7376896–7405568) | +7% |
| ref | Stop +0s.code WAL bytes | 14139872 (13760832–14477712) | 2092992 (1388472–2492632) | -85% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 8500 (8181–8892) | 8346 (6851–9253) | -2% noise |
| ref | session.pushRecovery.p50 ms | 1166 (1154–1172) | 1385 (1337–1413) | +19% |
| ref | clone.idle CPU % | 0.4 (0.3–0.4) | 0.8 (0.5–0.9) | +96% |
| ref | clone.session CPU s | 198 (190–214) | 216 (183–238) | +9% noise |
| ref | clone.session CPU s/root | 198 (190–214) | 216 (183–238) | +9% noise |
| ref | res.cpuPerEdit | 10 (10.0–11) | 11 (9.7–13) | +9% noise |
| ref | cmd.impact.s | 0.3 | 0.1 (0.0–0.1) | -81% |
| ref | res.impact.rss | 129 (116–142) | unknown |  |
| ref | store.longWrites | 0.7 (0–1) | 0 | -100% noise |
| ref | store.longWrite.maxMs | 179 (0–279) | 0 | -100% noise |
| ref | score | 87 (83–93) | 91 (90–93) | +5% noise |

## Diagnostics (not compared)

- ref@ts-b20115f15dd4-r1: {"lockFailures":0,"storeExecutionMs":1302,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":15,"maxMs":15,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-b20115f15dd4-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":31680,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":67030,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":658427,"waitUs":123757,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":91902}
- ref@rust-b20115f15dd4-r2: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":28209,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":280,"committedChanges":32127,"busyAttempts":0,"busyUs":0,"waitUs":67140,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":5,"committedChanges":4229,"busyAttempts":0,"busyUs":0,"waitUs":792,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658435,"waitUs":115184,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":73064}
- ref@ts-b20115f15dd4-r2: {"lockFailures":0,"storeExecutionMs":1210,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":7,"maxMs":7,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-b20115f15dd4-r3: {"lockFailures":0,"storeExecutionMs":1120,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-b20115f15dd4-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":25984,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":63591,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658423,"waitUs":109717,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":63030}
