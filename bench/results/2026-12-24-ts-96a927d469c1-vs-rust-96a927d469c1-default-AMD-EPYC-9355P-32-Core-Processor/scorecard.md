# Squeal paired benchmark (squeal-pair/1)

ts-96a927d469c1 vs rust-96a927d469c1 · default · Node v26.13.0 · AMD EPYC 9355P 32-Core Processor
Calibration SHA-256 (MiB/s): 1746/1764/1780. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-96a927d469c1-r1 exit 1
- load-50@ts-96a927d469c1-r1 outside healthy limits: hook.preToolUse.p95 177 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 256 ms (healthy ≤ 80 ms); cmd.status.p95 331 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.67 x (healthy ≤ 1.30 x); store.longWrites 3 (healthy ≤ 0)
- load-50@rust-96a927d469c1-r1 outside healthy limits: hook.preToolUse.p95 165 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 499 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.37 x (healthy ≤ 1.30 x)
- load-50@rust-96a927d469c1-r2 outside healthy limits: hook.preToolUse.p95 164 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 481 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.32 x (healthy ≤ 1.30 x)
- load-50@ts-96a927d469c1-r2 outside healthy limits: hook.preToolUse.p95 140 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 217 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.49 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- load-50@ts-96a927d469c1-r3 outside healthy limits: hook.preToolUse.p95 196 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 265 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.95 x (healthy ≤ 1.30 x); session.broad.verdict 187 s (healthy ≤ 180 s); store.longWrites 4 (healthy ≤ 0)
- load-50@rust-96a927d469c1-r3 outside healthy limits: hook.preToolUse.p95 170 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 385 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.46 x (healthy ≤ 1.30 x)
- stress@rust-96a927d469c1-r1: wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; stale or missing result cb3a8e52fbe744a4/m0 revision 19; Error: stale or missing result cb3a8e52fbe744a4/m0 revision 19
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
- stress@ts-96a927d469c1-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-96a927d469c1-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-96a927d469c1-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-96a927d469c1-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-96a927d469c1-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-96a927d469c1-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-96a927d469c1-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-96a927d469c1-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-96a927d469c1-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-96a927d469c1-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-96a927d469c1 | rust-96a927d469c1 | Δ% |
|---|---|---:|---:|---:|
| load-50 | hook.preToolUse.p50 | 98 (84–115) | 121 (106–138) | +23% noise |
| load-50 | hook.preToolUse.p95 | 171 (140–196) | 166 (164–170) | -2% noise |
| load-50 | hook.preToolUse.p99 | 211 (168–259) | 182 (174–188) | -14% noise |
| load-50 | hook.preToolUse.max | 221 (175–279) | 185 (176–193) | -16% noise |
| load-50 | hook.postToolBatch.p50 | 152 (145–159) | 314 (295–329) | +107% |
| load-50 | hook.postToolBatch.p95 | 246 (217–265) | 455 (385–499) | +85% |
| load-50 | hook.postToolBatch.p99 | 276 (233–300) | 513 (404–589) | +86% |
| load-50 | hook.postToolBatch.max | 286 (237–313) | 530 (410–610) | +85% |
| load-50 | hook.sessionStart.max | 178 (150–227) | 229 (188–258) | +29% noise |
| load-50 | hook.stop.max | 258 (234–278) | 163 (142–182) | -37% |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 292 (245–331) | 92 (56–148) | -69% |
| load-50 | cmd.statusJson.p95 | 292 (285–299) | 113 (52–206) | -61% |
| load-50 | cmd.start.main | 655 (522–762) | 159 (145–166) | -76% |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.7 (1.5–1.9) | 1.4 (1.3–1.5) | -19% |
| load-50 | cmd.runAll | 91 (77–102) | 73 (69–75) | -21% |
| load-50 | cold.analysisSettle ms | 1534 (1493–1578) | 1140 (1133–1153) | -26% |
| load-50 | session.pushFail.p50 | 1522 (1291–1876) | 1494 (1451–1517) | -2% noise |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 2347 (2250–2433) | 1891 (1578–2300) | -19% noise |
| load-50 | session.verdict.p95 | 7365 (7265–7458) | 6124 (5730–6746) | -17% |
| load-50 | session.verdict.within60s | 100 | 100 | +0% noise |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 172 (155–187) | 122 (117–129) | -29% |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 655 (522–763) | 160 (146–167) | -76% |
| load-50 | cold.returned ms | 655 (522–763) | 160 (146–167) | -76% |
| load-50 | cold.publication ms | 5487 (4210–6218) | 4363 (3805–5075) | -20% noise |
| load-50 | cold.firstResult ms | 40419 (34462–44806) | 31249 (30172–32984) | -23% |
| load-50 | cold.settled ms | 93575 (79488–104549) | 73943 (70288–76803) | -21% |
| load-50 | cold.quiet ms | 96244 (81491–106551) | 75944 (72289–78804) | -21% |
| load-50 | peak.rss MiB | 943 (923–970) | 619 (595–642) | -34% |
| load-50 | peak.pss MiB | 590 (568–608) | 397 (375–417) | -33% |
| load-50 | peak.rssPerRoot MiB | 943 (923–970) | 619 (595–642) | -34% |
| load-50 | peak.pssPerRoot MiB | 590 (568–608) | 397 (375–417) | -33% |
| load-50 | idle.rss MiB | 575 (550–594) | 242 (241–243) | -58% |
| load-50 | idle.pss MiB | 431 (406–450) | 202 (201–203) | -53% |
| load-50 | idle.rssPerRoot MiB | 575 (550–594) | 242 (241–243) | -58% |
| load-50 | idle.pssPerRoot MiB | 431 (406–450) | 202 (201–203) | -53% |
| load-50 | foreground peak.rss MiB | 140 (139–142) | 27 | -81% |
| load-50 | foreground peak.pss MiB | 93 (92–94) | 20 | -79% |
| load-50 | foreground peak.rssPerRoot MiB | 140 (139–142) | 27 | -81% |
| load-50 | foreground peak.pssPerRoot MiB | 93 (92–94) | 20 | -79% |
| load-50 | Stop +0s.rss MiB | 573 (560–596) | 271 (265–274) | -53% |
| load-50 | Stop +0s.pss MiB | 429 (415–451) | 230 (225–234) | -46% |
| load-50 | Stop +0s.rssPerRoot MiB | 573 (560–596) | 271 (265–274) | -53% |
| load-50 | Stop +0s.pssPerRoot MiB | 429 (415–451) | 230 (225–234) | -46% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% noise |
| load-50 | Stop +0s.boundary PSS MiB | 428 (414–452) | 230 (225–234) | -46% |
| load-50 | Stop +0s.boundary RSS MiB | 572 (558–596) | 271 (265–274) | -53% |
| load-50 | Stop +0s.store bytes | 7251285 (7094272–7536640) | 7428779 (7417856–7434240) | +2% noise |
| load-50 | Stop +0s.store WAL bytes | 4945405 (4239512–6180032) | 2389632 (2294872–2463792) | -52% |
| load-50 | Stop +0s.code bytes | 6922240 (6905856–6950912) | 7394645 (7380992–7409664) | +7% |
| load-50 | Stop +0s.code WAL bytes | 12344925 (10028112–14551872) | 2488512 (2459672–2529712) | -80% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 24375 (22457–26522) | 17437 (16576–18951) | -28% |
| load-50 | session.pushRecovery.p50 ms | 1342 (1330–1349) | 1502 (1478–1518) | +12% |
| load-50 | clone.idle CPU % | 0.6 (0.4–0.7) | 1.0 (0.9–1.1) | +79% |
| load-50 | clone.session CPU s | 260 (245–277) | 229 (221–245) | -12% |
| load-50 | clone.session CPU s/root | 260 (245–277) | 229 (221–245) | -12% |
| load-50 | res.cpuPerEdit | 14 (13–15) | 12 (12–13) | -12% |
| load-50 | cmd.impact.s | 0.6 (0.5–0.8) | 0.1 | -88% |
| load-50 | res.impact.rss | 135 (120–144) | unknown |  |
| load-50 | store.longWrites | 3 (2–4) | 0 | -100% |
| load-50 | store.longWrite.maxMs | 476 (376–662) | 0 | -100% |
| load-50 | score | 75 (68–80) | 90 | +20% |

## Diagnostics (not compared)

- load-50@ts-96a927d469c1-r1: {"lockFailures":0,"storeExecutionMs":2974,"hookWriteWait":{"seen":true,"taken":52,"p95MaxMs":90,"maxMs":90,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-96a927d469c1-r1: {"windows":{"stop+0":{"main":{"commits":255,"committedChanges":449834,"busyAttempts":0,"busyUs":0,"waitUs":75668,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":34976,"busyAttempts":0,"busyUs":0,"waitUs":127927,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":573863,"waitUs":254977,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":104120}
- load-50@rust-96a927d469c1-r2: {"windows":{"stop+0":{"main":{"commits":260,"committedChanges":448821,"busyAttempts":0,"busyUs":0,"waitUs":71362,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":34972,"busyAttempts":0,"busyUs":0,"waitUs":106680,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":182,"busyAttempts":0,"busyUs":0,"waitUs":56,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":426,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":746,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":573030,"waitUs":278444,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":135363}
- load-50@ts-96a927d469c1-r2: {"lockFailures":0,"storeExecutionMs":3103,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":24,"maxMs":24,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-96a927d469c1-r3: {"lockFailures":0,"storeExecutionMs":4685,"hookWriteWait":{"seen":true,"taken":53,"p95MaxMs":11,"maxMs":11,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-96a927d469c1-r3: {"windows":{"stop+0":{"main":{"commits":255,"committedChanges":471273,"busyAttempts":0,"busyUs":0,"waitUs":68387,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":34968,"busyAttempts":0,"busyUs":0,"waitUs":143872,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":595294,"waitUs":253108,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":165463}
