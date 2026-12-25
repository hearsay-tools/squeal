# Squeal paired benchmark (squeal-pair/1)

ts-19528162af80 vs rust-19528162af80 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2236/2277/2308. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

Added by hand: the three load-50 pairs are complete. The Rust leg of `stress` failed: the edit that reaches every test had no verdict after 300 s. Stable does not finish it in 300 s either (directory with suffix `-4`). See [INCOMPLETE.md](INCOMPLETE.md).
failed stress@rust-19528162af80-r1 exit 1
- load-50@ts-19528162af80-r1 outside healthy limits: hook.preToolUse.p95 163 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 242 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.46 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- load-50@rust-19528162af80-r1 outside healthy limits: hook.preToolUse.p95 124 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 202 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.51 x (healthy ≤ 1.30 x)
- load-50@rust-19528162af80-r2 outside healthy limits: hook.preToolUse.p95 148 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 208 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.57 x (healthy ≤ 1.30 x)
- load-50@ts-19528162af80-r2 outside healthy limits: hook.preToolUse.p95 121 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 268 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.68 x (healthy ≤ 1.30 x)
- load-50@ts-19528162af80-r3 outside healthy limits: hook.preToolUse.p95 252 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 309 ms (healthy ≤ 80 ms); cmd.status.p95 400 ms (healthy ≤ 300 ms); cmd.statusJson.p95 320 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.75 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- load-50@rust-19528162af80-r3 outside healthy limits: hook.preToolUse.p95 215 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 210 ms (healthy ≤ 80 ms); cmd.runAll.overhead 2.20 x (healthy ≤ 1.30 x); session.verdict.p95 10548 ms (healthy ≤ 10000 ms)
- stress@rust-19528162af80-r1: wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; stale or missing result f15b58ee4c524c4b/m0 revision 19; Error: stale or missing result f15b58ee4c524c4b/m0 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:93:16)
    at measure (file:///home/user/bench/paired-cell.mjs:173:9)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5); wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-19528162af80-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-19528162af80-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-19528162af80-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-19528162af80-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-19528162af80-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-19528162af80-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-19528162af80-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-19528162af80-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-19528162af80-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-19528162af80-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-19528162af80 | rust-19528162af80 | Δ% |
|---|---|---:|---:|---:|
| load-50 | hook.preToolUse.p50 | 104 (80–145) | 107 (101–113) | +3% noise |
| load-50 | hook.preToolUse.p95 | 178 (121–252) | 162 (124–215) | -9% noise |
| load-50 | hook.preToolUse.p99 | 214 (148–293) | 171 (125–238) | -20% noise |
| load-50 | hook.preToolUse.max | 222 (155–303) | 174 (126–244) | -22% noise |
| load-50 | hook.postToolBatch.p50 | 142 (103–195) | 35 (28–41) | -76% |
| load-50 | hook.postToolBatch.p95 | 273 (242–309) | 207 (202–210) | -24% |
| load-50 | hook.postToolBatch.p99 | 296 (253–336) | 278 (263–290) | -6% noise |
| load-50 | hook.postToolBatch.max | 301 (254–343) | 294 (263–317) | -2% noise |
| load-50 | hook.sessionStart.max | 169 (152–188) | 209 (181–256) | +24% noise |
| load-50 | hook.stop.max | 150 (127–172) | 145 (122–161) | -4% noise |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 311 (254–400) | 61 (58–64) | -80% |
| load-50 | cmd.statusJson.p95 | 267 (212–320) | 61 (61–62) | -77% |
| load-50 | cmd.start.main | 684 (645–755) | 124 (120–129) | -82% |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.6 (1.5–1.8) | 1.8 (1.5–2.2) | +8% noise |
| load-50 | cmd.runAll | 86 (82–89) | 88 (68–117) | +3% noise |
| load-50 | cold.analysisSettle ms | 997 (207–1432) | 1140 (1083–1226) | +14% noise |
| load-50 | session.pushFail.p50 | 1744 (1312–2576) | 1829 (1625–2167) | +5% noise |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 2139 (1732–2417) | 2005 (1940–2098) | -6% noise |
| load-50 | session.verdict.p95 | 8520 (6862–9652) | 8223 (6721–10548) | -3% noise |
| load-50 | session.verdict.within60s | 100 | 100 | +0% noise |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 137 (101–171) | 147 (122–160) | +7% noise |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 684 (646–755) | 124 (120–129) | -82% |
| load-50 | cold.returned ms | 684 (646–756) | 124 (120–129) | -82% |
| load-50 | cold.publication ms | 6690 (4812–9847) | 4141 (3005–6013) | -38% noise |
| load-50 | cold.firstResult ms | 41409 (36101–46774) | 36856 (28267–47210) | -11% noise |
| load-50 | cold.settled ms | 87808 (83980–89809) | 89617 (69592–118251) | +2% noise |
| load-50 | cold.quiet ms | 89810 (85981–91810) | 91618 (71594–120253) | +2% noise |
| load-50 | peak.rss MiB | 955 (942–964) | 778 (770–783) | -19% |
| load-50 | peak.pss MiB | 597 (581–607) | 432 (427–436) | -28% |
| load-50 | peak.rssPerRoot MiB | 955 (942–964) | 778 (770–783) | -19% |
| load-50 | peak.pssPerRoot MiB | 597 (581–607) | 432 (427–436) | -28% |
| load-50 | idle.rss MiB | 568 (559–580) | 250 (243–255) | -56% |
| load-50 | idle.pss MiB | 424 (415–437) | 210 (203–215) | -50% |
| load-50 | idle.rssPerRoot MiB | 568 (559–580) | 250 (243–255) | -56% |
| load-50 | idle.pssPerRoot MiB | 424 (415–437) | 210 (203–215) | -50% |
| load-50 | foreground peak.rss MiB | 141 (140–142) | 28 | -80% |
| load-50 | foreground peak.pss MiB | 94 (93–95) | 21 (20–21) | -78% |
| load-50 | foreground peak.rssPerRoot MiB | 141 (140–142) | 28 | -80% |
| load-50 | foreground peak.pssPerRoot MiB | 94 (93–95) | 21 (20–21) | -78% |
| load-50 | Stop +0s.rss MiB | 612 (589–632) | 264 (259–266) | -57% |
| load-50 | Stop +0s.pss MiB | 468 (445–487) | 224 (219–226) | -52% |
| load-50 | Stop +0s.rssPerRoot MiB | 612 (589–632) | 264 (259–266) | -57% |
| load-50 | Stop +0s.pssPerRoot MiB | 468 (445–487) | 224 (219–226) | -52% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% noise |
| load-50 | Stop +0s.boundary PSS MiB | 468 (445–487) | 224 (219–226) | -52% |
| load-50 | Stop +0s.boundary RSS MiB | 612 (589–632) | 264 (259–266) | -57% |
| load-50 | Stop +0s.store bytes | 7150251 (7131136–7159808) | 7588523 (7368704–7770112) | +6% |
| load-50 | Stop +0s.store WAL bytes | 5195352 (4280712–5908112) | 1256632 (28872–2410232) | -76% |
| load-50 | Stop +0s.code bytes | 6903125 (6897664–6909952) | 7350955 (7307264–7397376) | +6% |
| load-50 | Stop +0s.code WAL bytes | 13049445 (10040472–14555992) | 1365115 (0–2640952) | -90% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 21319 (16055–26009) | 22340 (18856–26017) | +5% noise |
| load-50 | session.pushRecovery.p50 ms | 1520 (1262–2002) | 1325 (1147–1667) | -13% noise |
| load-50 | clone.idle CPU % | 0.8 (0.7–0.9) | 0.6 (0.5–0.7) | -29% |
| load-50 | clone.session CPU s | 238 (202–283) | 244 (231–260) | +3% noise |
| load-50 | clone.session CPU s/root | 238 (202–283) | 244 (231–260) | +3% noise |
| load-50 | res.cpuPerEdit | 13 (11–15) | 13 (12–14) | +3% noise |
| load-50 | cmd.impact.s | 0.3 (0.3–0.4) | 0.1 | -81% |
| load-50 | res.impact.rss | 130 (129–131) | unknown |  |
| load-50 | store.longWrites | 0.7 (0–1) | 0 | -100% noise |
| load-50 | store.longWrite.maxMs | 217 (0–367) | 0 | -100% noise |
| load-50 | score | 81 (73–90) | 88 (83–90) | +8% noise |

## Diagnostics (not compared)

- load-50@ts-19528162af80-r1: {"lockFailures":0,"storeExecutionMs":2531,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":7,"maxMs":7,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-19528162af80-r1: {"windows":{"stop+0":{"main":{"commits":229,"committedChanges":139851,"busyAttempts":0,"busyUs":0,"waitUs":62257,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":284,"committedChanges":34971,"busyAttempts":0,"busyUs":0,"waitUs":64675,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":263875,"waitUs":144310,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":84176}
- load-50@rust-19528162af80-r2: {"windows":{"stop+0":{"main":{"commits":229,"committedChanges":139852,"busyAttempts":0,"busyUs":0,"waitUs":58925,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":34975,"busyAttempts":0,"busyUs":0,"waitUs":72694,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":263880,"waitUs":154508,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":70501}
- load-50@ts-19528162af80-r2: {"lockFailures":0,"storeExecutionMs":1953,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":6,"maxMs":6,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-19528162af80-r3: {"lockFailures":0,"storeExecutionMs":3547,"hookWriteWait":{"seen":true,"taken":55,"p95MaxMs":26,"maxMs":26,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-19528162af80-r3: {"windows":{"stop+0":{"main":{"commits":234,"committedChanges":139855,"busyAttempts":0,"busyUs":0,"waitUs":57283,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":289,"committedChanges":34965,"busyAttempts":0,"busyUs":0,"waitUs":77349,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":263873,"waitUs":208835,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":160758}
