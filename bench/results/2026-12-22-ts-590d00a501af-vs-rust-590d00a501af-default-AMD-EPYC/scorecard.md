# Squeal paired benchmark (squeal-pair/1)

ts-590d00a501af vs rust-590d00a501af · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2058/2075/2082. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-590d00a501af-r1 exit 1
- load-50@ts-590d00a501af-r1 outside healthy limits: hook.preToolUse.p95 163 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 256 ms (healthy ≤ 80 ms); cmd.status.p95 346 ms (healthy ≤ 300 ms); cmd.statusJson.p95 307 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.46 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- load-50@rust-590d00a501af-r1 outside healthy limits: hook.preToolUse.p95 205 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 615 ms (healthy ≤ 80 ms)
- load-50@rust-590d00a501af-r2 outside healthy limits: hook.preToolUse.p95 159 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 580 ms (healthy ≤ 80 ms)
- load-50@ts-590d00a501af-r2 outside healthy limits: hook.preToolUse.p95 185 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 270 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.33 x (healthy ≤ 1.30 x); store.longWrites 1 (healthy ≤ 0)
- load-50@ts-590d00a501af-r3 outside healthy limits: hook.preToolUse.p95 183 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 248 ms (healthy ≤ 80 ms); cmd.status.p95 319 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.78 x (healthy ≤ 1.30 x); session.broad.verdict 271 s (healthy ≤ 180 s); store.longWrites 4 (healthy ≤ 0)
- load-50@rust-590d00a501af-r3 outside healthy limits: hook.preToolUse.p95 292 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 777 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.66 x (healthy ≤ 1.30 x)
- stress@rust-590d00a501af-r1: wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: no SessionStart binding; wt5: missing recovery delivery 4; wt5: missing failure delivery 8; wt5: missing recovery delivery 9; wt5: missing failure delivery 13; wt5: missing recovery delivery 14; wt5: missing failure delivery 18; wt5: missing recovery delivery 19; wt5: missed fix 4; wt5: missed break 8; wt5: missed fix 9; wt5: missed break 13; wt5: missed fix 14; wt5: missed break 18; wt5: missed fix 19; wt5: wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; no SessionStart binding; missing recovery delivery 4; missing failure delivery 8; missing recovery delivery 9; missing failure delivery 13; missing recovery delivery 14; missing failure delivery 18; missing recovery delivery 19; missed fix 4; missed break 8; missed fix 9; missed break 13; missed fix 14; missed break 18; missed fix 19; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-590d00a501af-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-590d00a501af-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-590d00a501af-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-590d00a501af-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-590d00a501af-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-590d00a501af-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-590d00a501af-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-590d00a501af-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-590d00a501af-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-590d00a501af-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-590d00a501af | rust-590d00a501af | Δ% |
|---|---|---:|---:|---:|
| load-50 | hook.preToolUse.p50 | 100 (79–117) | 159 (119–225) | +59% |
| load-50 | hook.preToolUse.p95 | 177 (163–185) | 219 (159–292) | +23% noise |
| load-50 | hook.preToolUse.p99 | 225 (187–301) | 239 (178–293) | +6% noise |
| load-50 | hook.preToolUse.max | 238 (189–331) | 244 (183–293) | +3% noise |
| load-50 | hook.postToolBatch.p50 | 147 (122–163) | 415 (360–504) | +183% |
| load-50 | hook.postToolBatch.p95 | 258 (248–270) | 657 (580–777) | +155% |
| load-50 | hook.postToolBatch.p99 | 332 (278–425) | 694 (622–827) | +109% |
| load-50 | hook.postToolBatch.max | 359 (280–493) | 701 (623–843) | +95% |
| load-50 | hook.sessionStart.max | 205 (149–286) | 234 (155–299) | +14% noise |
| load-50 | hook.stop.max | 381 (232–495) | 181 (156–217) | -53% |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 287 (196–346) | 73 (57–92) | -75% |
| load-50 | cmd.statusJson.p95 | 272 (222–307) | 70 (56–84) | -74% |
| load-50 | cmd.start.main | 842 (518–1165) | 230 (124–379) | -73% |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.5 (1.3–1.8) | 1.3 (1.2–1.7) | -12% noise |
| load-50 | cmd.runAll | 105 (70–135) | 99 (84–114) | -6% noise |
| load-50 | cold.analysisSettle ms | 1561 (1309–1833) | 1184 (1162–1213) | -24% |
| load-50 | session.pushFail.p50 | 1944 (1886–1997) | 1686 (1544–1912) | -13% noise |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 2118 (1684–2342) | 2542 (2448–2646) | +20% |
| load-50 | session.verdict.p95 | 7647 (6268–8537) | 7689 (5988–9842) | +1% noise |
| load-50 | session.verdict.within60s | 100 | 100 | +0% noise |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 202 (166–271) | 84 (81–88) | -59% |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 842 (518–1166) | 230 (124–379) | -73% |
| load-50 | cold.returned ms | 842 (518–1166) | 230 (124–379) | -73% |
| load-50 | cold.publication ms | 8142 (3827–12294) | 5846 (3609–8115) | -28% noise |
| load-50 | cold.firstResult ms | 48531 (30581–67730) | 42957 (33006–48756) | -11% noise |
| load-50 | cold.settled ms | 107494 (71786–137531) | 100027 (85467–115005) | -7% noise |
| load-50 | cold.quiet ms | 109495 (73788–139532) | 102031 (87468–117017) | -7% noise |
| load-50 | peak.rss MiB | 952 (930–980) | 613 (607–624) | -36% |
| load-50 | peak.pss MiB | 614 (586–666) | 385 (379–396) | -37% |
| load-50 | peak.rssPerRoot MiB | 952 (930–980) | 613 (607–624) | -36% |
| load-50 | peak.pssPerRoot MiB | 614 (586–666) | 385 (379–396) | -37% |
| load-50 | idle.rss MiB | 608 (545–688) | 244 (222–255) | -60% |
| load-50 | idle.pss MiB | 464 (402–545) | 204 (182–215) | -56% |
| load-50 | idle.rssPerRoot MiB | 608 (545–688) | 244 (222–255) | -60% |
| load-50 | idle.pssPerRoot MiB | 464 (402–545) | 204 (182–215) | -56% |
| load-50 | foreground peak.rss MiB | 137 (134–140) | 27 (27–28) | -80% |
| load-50 | foreground peak.pss MiB | 90 (87–92) | 20 (20–21) | -77% |
| load-50 | foreground peak.rssPerRoot MiB | 137 (134–140) | 27 (27–28) | -80% |
| load-50 | foreground peak.pssPerRoot MiB | 90 (87–92) | 20 (20–21) | -77% |
| load-50 | Stop +0s.rss MiB | 605 (588–631) | 294 (291–295) | -51% |
| load-50 | Stop +0s.pss MiB | 462 (445–488) | 253 (251–255) | -45% |
| load-50 | Stop +0s.rssPerRoot MiB | 605 (588–631) | 294 (291–295) | -51% |
| load-50 | Stop +0s.pssPerRoot MiB | 462 (445–488) | 253 (251–255) | -45% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% noise |
| load-50 | Stop +0s.boundary PSS MiB | 462 (445–488) | 253 (251–255) | -45% |
| load-50 | Stop +0s.boundary RSS MiB | 605 (588–631) | 294 (291–295) | -51% |
| load-50 | Stop +0s.store bytes | 7213056 (7024640–7430144) | 7311360 (7303168–7323648) | +1% noise |
| load-50 | Stop +0s.store WAL bytes | 5947939 (4799832–7568472) | 2531085 (2228952–3098272) | -57% |
| load-50 | Stop +0s.code bytes | 6959104 (6946816–6975488) | 7385088 (7380992–7389184) | +6% |
| load-50 | Stop +0s.code WAL bytes | 14458485 (14263472–14555992) | 2410232 (2352552–2484392) | -83% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 27546 (22529–36156) | 15238 (13128–16986) | -45% |
| load-50 | session.pushRecovery.p50 ms | 1344 (1321–1359) | 1672 (1499–1869) | +24% |
| load-50 | clone.idle CPU % | 0.6 (0.4–1.0) | 1.2 (1.0–1.4) | +86% noise |
| load-50 | clone.session CPU s | 296 (247–375) | 267 (244–286) | -10% noise |
| load-50 | clone.session CPU s/root | 296 (247–375) | 267 (244–286) | -10% noise |
| load-50 | res.cpuPerEdit | 16 (13–20) | 14 (13–15) | -10% noise |
| load-50 | cmd.impact.s | 0.6 (0.4–0.8) | 0.1 (0.1–0.2) | -85% |
| load-50 | res.impact.rss | 138 (129–142) | unknown |  |
| load-50 | store.longWrites | 2.3 (1–4) | 0 | -100% |
| load-50 | store.longWrite.maxMs | 485 (294–782) | 0 | -100% |
| load-50 | score | 74 (66–80) | 90 (88–93) | +22% |

## Diagnostics (not compared)

- load-50@ts-590d00a501af-r1: {"lockFailures":0,"storeExecutionMs":3357,"hookWriteWait":{"seen":true,"taken":53,"p95MaxMs":46,"maxMs":46,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-590d00a501af-r1: {"windows":{"stop+0":{"main":{"commits":271,"committedChanges":540622,"busyAttempts":0,"busyUs":0,"waitUs":109315,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":282,"committedChanges":36347,"busyAttempts":0,"busyUs":0,"waitUs":189793,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":4,"committedChanges":670522,"waitUs":357119,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":84289}
- load-50@rust-590d00a501af-r2: {"windows":{"stop+0":{"main":{"commits":259,"committedChanges":534511,"busyAttempts":0,"busyUs":0,"waitUs":77788,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":284,"committedChanges":36343,"busyAttempts":0,"busyUs":0,"waitUs":152851,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":664407,"waitUs":313839,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":102489}
- load-50@ts-590d00a501af-r2: {"lockFailures":0,"storeExecutionMs":1982,"hookWriteWait":{"seen":true,"taken":52,"p95MaxMs":14,"maxMs":14,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-590d00a501af-r3: {"lockFailures":0,"storeExecutionMs":4702,"hookWriteWait":{"seen":true,"taken":53,"p95MaxMs":51,"maxMs":51,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-590d00a501af-r3: {"windows":{"stop+0":{"main":{"commits":280,"committedChanges":544773,"busyAttempts":0,"busyUs":0,"waitUs":236174,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":180765,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":4,"committedChanges":674670,"waitUs":535733,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":110016}
