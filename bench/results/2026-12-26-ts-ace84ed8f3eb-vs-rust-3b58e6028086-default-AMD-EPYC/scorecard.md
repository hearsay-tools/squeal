# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-3b58e6028086 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2108/2128/2144. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
Ended early on purpose: no more boat.dev time
- ref@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 135 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 203 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x)
- ref@rust-3b58e6028086-r1 outside healthy limits: hook.postToolBatch.p95 103 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.44 x (healthy ≤ 1.30 x)
- ref@rust-3b58e6028086-r2 outside healthy limits: hook.postToolBatch.p95 98 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x)
- ref@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 100 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 141 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- ref@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 132 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 203 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.38 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@rust-3b58e6028086-r3 outside healthy limits: hook.preToolUse.p95 86 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 107 ms (healthy ≤ 80 ms)
- size-l@rust-3b58e6028086-r1 outside healthy limits: hook.postToolBatch.p95 190 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.74 x (healthy ≤ 1.30 x); session.broad.verdict 202 s (healthy ≤ 180 s)
- size-l@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 110 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 287 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.49 x (healthy ≤ 1.30 x); session.broad.verdict 195 s (healthy ≤ 180 s); store.longWrites 16 (healthy ≤ 0)
- size-l@ts-ace84ed8f3eb-r2: ENOENT: no such file or directory, open 'bench/results/2026-12-26-ts-ace84ed8f3eb-vs-rust-3b58e6028086-default-AMD-EPYC/cells/size-l@ts-ace84ed8f3eb-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@rust-3b58e6028086-r2: ENOENT: no such file or directory, open 'bench/results/2026-12-26-ts-ace84ed8f3eb-vs-rust-3b58e6028086-default-AMD-EPYC/cells/size-l@rust-3b58e6028086-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@rust-3b58e6028086-r3: ENOENT: no such file or directory, open 'bench/results/2026-12-26-ts-ace84ed8f3eb-vs-rust-3b58e6028086-default-AMD-EPYC/cells/size-l@rust-3b58e6028086-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@ts-ace84ed8f3eb-r3: ENOENT: no such file or directory, open 'bench/results/2026-12-26-ts-ace84ed8f3eb-vs-rust-3b58e6028086-default-AMD-EPYC/cells/size-l@ts-ace84ed8f3eb-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-3b58e6028086 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 78 (68–96) | 14 (14–15) | -82% |
| ref | hook.preToolUse.p95 | 122 (100–135) | 76 (67–86) | -38% |
| ref | hook.preToolUse.p99 | 135 (113–158) | 89 (87–90) | -34% |
| ref | hook.preToolUse.max | 138 (116–164) | 92 (90–93) | -33% |
| ref | hook.postToolBatch.p50 | 100 (86–122) | 20 (19–21) | -80% |
| ref | hook.postToolBatch.p95 | 183 (141–203) | 103 (98–107) | -44% |
| ref | hook.postToolBatch.p99 | 205 (160–237) | 110 (107–111) | -47% |
| ref | hook.postToolBatch.max | 212 (166–247) | 110 (108–112) | -48% |
| ref | hook.sessionStart.max | 143 (130–150) | 200 (151–272) | +40% |
| ref | hook.stop.max | 200 (137–255) | 158 (136–194) | -21% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 218 (168–290) | 63 (54–72) | -71% |
| ref | cmd.statusJson.p95 | 212 (167–283) | 62 (53–70) | -71% |
| ref | cmd.start.main | 474 (412–512) | 136 (80–238) | -71% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.3 (1.3–1.4) | 1.3 (1.2–1.4) | +0% noise |
| ref | cmd.runAll | 49 (47–51) | 53 (45–58) | +8% noise |
| ref | cold.analysisSettle ms | 534 (140–1300) | 793 (57–1182) | +48% noise |
| ref | session.pushFail.p50 | 1241 (1206–1296) | 1099 (1089–1117) | -11% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1622 (1574–1657) | 996 (938–1110) | -39% |
| ref | session.verdict.p95 | 5766 (4641–6793) | 3684 (3359–3980) | -36% |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 56 (47–69) | 53 (46–66) | -5% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 474 (412–512) | 137 (80–238) | -71% |
| ref | cold.returned ms | 474 (412–512) | 137 (80–238) | -71% |
| ref | cold.publication ms | 3547 (3206–4009) | 3478 (2008–5424) | -2% noise |
| ref | cold.firstResult ms | 22602 (21645–24440) | 22917 (18846–26270) | +1% noise |
| ref | cold.settled ms | 50104 (49048–51626) | 54057 (45165–58982) | +8% noise |
| ref | cold.quiet ms | 52105 (51048–53627) | 56725 (47165–62985) | +9% noise |
| ref | peak.rss MiB | 962 (940–976) | 800 (787–820) | -17% |
| ref | peak.pss MiB | 650 (632–662) | 453 (442–472) | -30% |
| ref | peak.rssPerRoot MiB | 962 (940–976) | 800 (787–820) | -17% |
| ref | peak.pssPerRoot MiB | 650 (632–662) | 453 (442–472) | -30% |
| ref | idle.rss MiB | 628 (576–673) | 237 (231–246) | -62% |
| ref | idle.pss MiB | 486 (434–530) | 197 (191–206) | -59% |
| ref | idle.rssPerRoot MiB | 628 (576–673) | 237 (231–246) | -62% |
| ref | idle.pssPerRoot MiB | 486 (434–530) | 197 (191–206) | -59% |
| ref | foreground peak.rss MiB | 135 (129–140) | 29 | -79% |
| ref | foreground peak.pss MiB | 88 (82–92) | 21 | -76% |
| ref | foreground peak.rssPerRoot MiB | 135 (129–140) | 29 | -79% |
| ref | foreground peak.pssPerRoot MiB | 88 (82–92) | 21 | -76% |
| ref | Stop +0s.rss MiB | 619 (610–635) | 297 (291–302) | -52% |
| ref | Stop +0s.pss MiB | 476 (465–493) | 258 (252–262) | -46% |
| ref | Stop +0s.rssPerRoot MiB | 619 (610–635) | 297 (291–302) | -52% |
| ref | Stop +0s.pssPerRoot MiB | 476 (465–493) | 258 (252–262) | -46% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 476 (465–493) | 258 (252–262) | -46% |
| ref | Stop +0s.boundary RSS MiB | 619 (610–635) | 297 (291–302) | -52% |
| ref | Stop +0s.store bytes | 7421952 (7180288–7561216) | 7484757 (7475200–7491584) | +1% noise |
| ref | Stop +0s.store WAL bytes | 5434312 (4408432–6105872) | 2282512 (2216592–2323712) | -58% |
| ref | Stop +0s.code bytes | 6903125 (6893568–6909952) | 7380992 (7376896–7389184) | +7% |
| ref | Stop +0s.code WAL bytes | 12474019 (9059912–14181072) | 1498339 (918792–2356672) | -88% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 10987 (9317–12912) | 8772 (7849–10470) | -20% noise |
| ref | session.pushRecovery.p50 ms | 1233 (1195–1288) | 1086 (1078–1095) | -12% |
| ref | clone.idle CPU % | 0.7 (0.6–0.7) | 0.8 (0.7–0.9) | +19% noise |
| ref | clone.session CPU s | 248 (224–293) | 238 (216–280) | -4% noise |
| ref | clone.session CPU s/root | 248 (224–293) | 238 (216–280) | -4% noise |
| ref | res.cpuPerEdit | 13 (12–15) | 13 (11–15) | -4% noise |
| ref | cmd.impact.s | 0.4 (0.4–0.5) | 0.1 (0.0–0.1) | -87% |
| ref | res.impact.rss | 136 (130–142) | unknown |  |
| ref | store.longWrites | 1 (0–2) | 0 | -100% noise |
| ref | store.longWrite.maxMs | 236 (0–439) | 0 | -100% noise |
| ref | score | 84 (80–90) | 95 | +13% |

## Diagnostics (not compared)

- ref@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":1866,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":4,"maxMs":4,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-3b58e6028086-r1: {"windows":{"stop+0":{"main":{"commits":237,"committedChanges":96721,"busyAttempts":0,"busyUs":0,"waitUs":19789,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":284,"committedChanges":29601,"busyAttempts":0,"busyUs":0,"waitUs":29525,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":12,"committedChanges":5572,"busyAttempts":0,"busyUs":0,"waitUs":444,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":220955,"waitUs":91686,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":74544}
- ref@rust-3b58e6028086-r2: {"windows":{"stop+0":{"main":{"commits":237,"committedChanges":96721,"busyAttempts":0,"busyUs":0,"waitUs":29638,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":298,"committedChanges":35182,"busyAttempts":0,"busyUs":0,"waitUs":43576,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":220964,"waitUs":88970,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":53682}
- ref@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":1424,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":12,"maxMs":12,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":2529,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":37,"maxMs":37,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-3b58e6028086-r3: {"windows":{"stop+0":{"main":{"commits":238,"committedChanges":96721,"busyAttempts":0,"busyUs":0,"waitUs":27502,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":284,"committedChanges":29245,"busyAttempts":0,"busyUs":0,"waitUs":38403,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":13,"committedChanges":5924,"busyAttempts":0,"busyUs":0,"waitUs":427,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":220951,"waitUs":118816,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":74719}
- size-l@rust-3b58e6028086-r1: {"windows":{"stop+0":{"main":{"commits":270,"committedChanges":344442,"busyAttempts":0,"busyUs":0,"waitUs":94566,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":451,"committedChanges":125841,"busyAttempts":0,"busyUs":0,"waitUs":85579,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":826333,"waitUs":306577,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":235371}
- size-l@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":6156,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":48,"maxMs":48,"longWaitsMs":[]},"sqliteBusyUs":null}
