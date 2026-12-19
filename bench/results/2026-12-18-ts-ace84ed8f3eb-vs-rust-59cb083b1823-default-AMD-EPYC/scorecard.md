# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-59cb083b1823 · oxlint · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1716/1759/1819. Installed: {"p500-oxlint":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3","oxlint":"1.90.0"}}

**Correctness: PASS**

- ref@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 116 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 131 ms (healthy ≤ 80 ms); store.longWrites 1 (healthy ≤ 0)
- ref@rust-59cb083b1823-r1 outside healthy limits: hook.preToolUse.p95 123 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 436 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.38 x (healthy ≤ 1.30 x)
- ref@rust-59cb083b1823-r2 outside healthy limits: hook.preToolUse.p95 161 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 512 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.41 x (healthy ≤ 1.30 x)
- ref@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 146 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 254 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.41 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 130 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 189 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.47 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@rust-59cb083b1823-r3 outside healthy limits: hook.preToolUse.p95 121 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 371 ms (healthy ≤ 80 ms)

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-59cb083b1823 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 78 (64–88) | 107 (102–114) | +37% |
| ref | hook.preToolUse.p95 | 131 (116–146) | 135 (121–161) | +3% noise |
| ref | hook.preToolUse.p99 | 145 (126–170) | 140 (122–163) | -3% noise |
| ref | hook.preToolUse.max | 149 (128–176) | 141 (122–163) | -5% noise |
| ref | hook.postToolBatch.p50 | 104 (82–125) | 326 (314–337) | +214% |
| ref | hook.postToolBatch.p95 | 191 (131–254) | 440 (371–512) | +130% |
| ref | hook.postToolBatch.p99 | 222 (135–332) | 498 (388–587) | +125% |
| ref | hook.postToolBatch.max | 229 (137–350) | 514 (393–603) | +125% |
| ref | hook.sessionStart.max | 146 (133–154) | 170 (163–182) | +17% |
| ref | hook.stop.max | 148 (140–160) | 145 (125–168) | -2% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 227 (185–262) | 90 (76–107) | -61% |
| ref | cmd.statusJson.p95 | 209 (170–230) | 83 (69–95) | -60% |
| ref | cmd.start.main | 519 (469–567) | 44 (42–49) | -91% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.4 (1.3–1.5) | 1.3 (1.2–1.4) | -4% noise |
| ref | cmd.runAll | 56 (48–61) | 53 (49–62) | -5% noise |
| ref | cold.analysisSettle ms | 3035 (2515–4018) | 2582 (2210–3282) | -15% noise |
| ref | session.pushFail.p50 | 1240 (1195–1275) | 1444 (1414–1479) | +16% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1741 (1574–1973) | 932 (884–994) | -46% |
| ref | session.verdict.p95 | 5187 (4592–5670) | 3418 (3201–3740) | -34% |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 57 (49–67) | 49 (44–54) | -14% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 519 (469–568) | 40 (36–46) | -92% |
| ref | cold.returned ms | 519 (469–568) | 45 (42–49) | -91% |
| ref | cold.publication ms | 3879 (2803–4606) | 2939 (2003–4009) | -24% noise |
| ref | cold.firstResult ms | 24608 (20839–27044) | 22954 (20268–26313) | -7% noise |
| ref | cold.settled ms | 59507 (50800–63865) | 56041 (51601–64001) | -6% noise |
| ref | cold.quiet ms | 62178 (52801–67858) | 58044 (53603–66007) | -7% noise |
| ref | peak.rss MiB | 971 (953–981) | 798 (792–808) | -18% |
| ref | peak.pss MiB | 652 (634–666) | 455 (448–466) | -30% |
| ref | peak.rssPerRoot MiB | 971 (953–981) | 798 (792–808) | -18% |
| ref | peak.pssPerRoot MiB | 652 (634–666) | 455 (448–466) | -30% |
| ref | idle.rss MiB | 584 (518–682) | 243 (238–250) | -58% |
| ref | idle.pss MiB | 441 (376–540) | 203 (199–210) | -54% |
| ref | idle.rssPerRoot MiB | 584 (518–682) | 243 (238–250) | -58% |
| ref | idle.pssPerRoot MiB | 441 (376–540) | 203 (199–210) | -54% |
| ref | foreground peak.rss MiB | 137 (133–142) | 22 | -84% |
| ref | foreground peak.pss MiB | 90 (86–95) | 16 (15–16) | -83% |
| ref | foreground peak.rssPerRoot MiB | 137 (133–142) | 22 | -84% |
| ref | foreground peak.pssPerRoot MiB | 90 (86–95) | 16 (15–16) | -83% |
| ref | Stop +0s.rss MiB | 638 (623–655) | 302 (290–323) | -53% |
| ref | Stop +0s.pss MiB | 495 (480–513) | 263 (251–283) | -47% |
| ref | Stop +0s.rssPerRoot MiB | 638 (623–655) | 302 (290–323) | -53% |
| ref | Stop +0s.pssPerRoot MiB | 495 (480–513) | 263 (251–283) | -47% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 495 (480–513) | 263 (251–283) | -47% |
| ref | Stop +0s.boundary RSS MiB | 638 (623–655) | 302 (290–323) | -53% |
| ref | Stop +0s.store bytes | 6668288 (6402048–7168000) | 7275861 (7266304–7290880) | +9% |
| ref | Stop +0s.store WAL bytes | 8576499 (8446032–8689112) | 2194619 (2072392–2340192) | -74% |
| ref | Stop +0s.code bytes | 6899029 (6893568–6905856) | 7391915 (7385088–7405568) | +7% |
| ref | Stop +0s.code WAL bytes | 12382005 (9377152–14477712) | 1841672 (889952–2393752) | -85% |
| ref | Stop +0s.lint bytes | 77824 (4096–225280) | 237568 | +205% |
| ref | Stop +0s.lint WAL bytes | 1759272 (1553272–1862272) | 0 | -100% |
| ref | wait.p95 ms | 10421 (8955–11680) | 7767 (7053–8168) | -25% |
| ref | session.pushRecovery.p50 ms | 1232 (1189–1262) | 1433 (1402–1453) | +16% |
| ref | clone.idle CPU % | 0.7 (0.6–0.9) | 0.8 (0.7–0.9) | +7% noise |
| ref | clone.session CPU s | 237 (212–254) | 229 (210–239) | -3% noise |
| ref | clone.session CPU s/root | 237 (212–254) | 229 (210–239) | -3% noise |
| ref | res.cpuPerEdit | 12 (11–13) | 12 (11–13) | -3% noise |
| ref | cmd.impact.s | 0.3 (0.3–0.4) | 0.1 (0.0–0.1) | -86% |
| ref | res.impact.rss | 125 (124–128) | unknown |  |
| ref | store.longWrites | 1.7 (1–2) | 0 | -100% |
| ref | store.longWrite.maxMs | 328 (299–357) | 0 | -100% |
| ref | score | 83 (80–85) | 91 (90–93) | +10% |

## Diagnostics (not compared)

- ref@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":1132,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":7,"maxMs":7,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-59cb083b1823-r1: {"windows":{"stop+0":{"main":{"commits":166,"committedChanges":501835,"busyAttempts":0,"busyUs":0,"waitUs":13071,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":284,"committedChanges":36351,"busyAttempts":0,"busyUs":0,"waitUs":101259,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":17725,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":70,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":38,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":54,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":660471,"waitUs":179469,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":103183}
- ref@rust-59cb083b1823-r2: {"windows":{"stop+0":{"main":{"commits":166,"committedChanges":501835,"busyAttempts":0,"busyUs":0,"waitUs":19734,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":277,"committedChanges":34376,"busyAttempts":0,"busyUs":0,"waitUs":85644,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":8500,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":46,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":4,"committedChanges":1966,"busyAttempts":0,"busyUs":0,"waitUs":107,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":50,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":660468,"waitUs":184671,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":103220}
- ref@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":1811,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":9,"maxMs":9,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":1682,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":8,"maxMs":8,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-59cb083b1823-r3: {"windows":{"stop+0":{"main":{"commits":166,"committedChanges":501835,"busyAttempts":0,"busyUs":0,"waitUs":14480,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":268,"committedChanges":30464,"busyAttempts":0,"busyUs":0,"waitUs":80702,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":11013,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":23,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":13,"committedChanges":5888,"busyAttempts":0,"busyUs":0,"waitUs":120,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":19,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":660472,"waitUs":152903,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":58440}
