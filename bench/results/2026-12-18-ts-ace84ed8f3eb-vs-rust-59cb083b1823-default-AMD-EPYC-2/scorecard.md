# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-59cb083b1823 · oxlint · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1925/1916/1904. Installed: {"p2000-oxlint":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3","oxlint":"1.90.0"}}

**Correctness: PASS**

- size-l@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 83 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 260 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x); res.treeRss.max 1234 MiB (healthy ≤ 1200 MiB); store.longWrites 14 (healthy ≤ 0)
- size-l@rust-59cb083b1823-r1 outside healthy limits: hook.preToolUse.p95 312 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1207 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.38 x (healthy ≤ 1.30 x); session.broad.verdict 202 s (healthy ≤ 180 s)
- size-l@rust-59cb083b1823-r2 outside healthy limits: hook.preToolUse.p95 363 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1336 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.47 x (healthy ≤ 1.30 x); session.broad.verdict 193 s (healthy ≤ 180 s)
- size-l@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 98 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 301 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.51 x (healthy ≤ 1.30 x); session.broad.verdict 188 s (healthy ≤ 180 s); store.longWrites 16 (healthy ≤ 0)
- size-l@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 103 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 226 ms (healthy ≤ 80 ms); session.broad.verdict 191 s (healthy ≤ 180 s); store.longWrites 14 (healthy ≤ 0)
- size-l@rust-59cb083b1823-r3 outside healthy limits: hook.preToolUse.p95 288 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1156 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x); session.broad.verdict 184 s (healthy ≤ 180 s); store.longWrites 8 (healthy ≤ 0)

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-59cb083b1823 | Δ% |
|---|---|---:|---:|---:|
| size-l | hook.preToolUse.p50 | 63 (60–66) | 277 (267–293) | +339% |
| size-l | hook.preToolUse.p95 | 95 (83–103) | 321 (288–363) | +239% |
| size-l | hook.preToolUse.p99 | 177 (157–212) | 335 (298–384) | +90% |
| size-l | hook.preToolUse.max | 197 (171–240) | 339 (301–389) | +72% |
| size-l | hook.postToolBatch.p50 | 97 (93–101) | 894 (809–987) | +822% |
| size-l | hook.postToolBatch.p95 | 262 (226–301) | 1233 (1156–1336) | +370% |
| size-l | hook.postToolBatch.p99 | 280 (243–327) | 1340 (1263–1422) | +379% |
| size-l | hook.postToolBatch.max | 284 (249–332) | 1371 (1271–1442) | +384% |
| size-l | hook.sessionStart.max | 224 (197–256) | 499 (457–561) | +123% |
| size-l | hook.stop.max | 264 (216–294) | 434 (372–510) | +64% |
| size-l | hook.overTimeout | 0 | 0 |  |
| size-l | cmd.status.p95 | 249 (227–277) | 250 (242–264) | +0% noise |
| size-l | cmd.statusJson.p95 | 246 (223–282) | 229 (204–245) | -7% noise |
| size-l | cmd.start.main | 489 (393–617) | 47 (37–61) | -90% |
| size-l | cmd.start.others.max | unknown | unknown |  |
| size-l | cmd.runAll.overhead | 1.4 (1.2–1.5) | 1.4 (1.4–1.5) | +4% noise |
| size-l | cmd.runAll | 200 (185–224) | 204 (184–226) | +2% noise |
| size-l | cold.analysisSettle ms | 1459 (202–2760) | 7066 (6316–7566) | +384% |
| size-l | session.pushFail.p50 | 1318 (1302–1348) | 2159 (2079–2317) | +64% |
| size-l | session.pushFail.missed | 0 | 0 |  |
| size-l | session.pushRecovery.missed | 0 | 0 |  |
| size-l | session.verdict.p50 | 2107 (1743–2294) | 1851 (1696–2080) | -12% noise |
| size-l | session.verdict.p95 | 5178 (4761–5919) | 4607 (4038–5180) | -11% noise |
| size-l | session.verdict.within60s | 100 | 100 | +0% noise |
| size-l | session.verdict.wrong | 0 | 0 |  |
| size-l | session.broad.verdict | 184 (172–191) | 193 (184–202) | +5% noise |
| size-l | notice.falseAlarm | 0 | 0 |  |
| size-l | notice.unnamed | 0 | 0 |  |
| size-l | notice.wrongTest | 0 | 0 |  |
| size-l | notice.wrongSession | 0 | 0 |  |
| size-l | cold.ready ms | 489 (393–617) | 43 (34–55) | -91% |
| size-l | cold.returned ms | 489 (393–617) | 47 (37–62) | -90% |
| size-l | cold.publication ms | 9278 (7208–10614) | 8824 (6048–13017) | -5% noise |
| size-l | cold.firstResult ms | 29011 (25234–34752) | 28517 (23366–34314) | -2% noise |
| size-l | cold.settled ms | 202312 (187493–226896) | 211131 (190016–234121) | +4% noise |
| size-l | cold.quiet ms | 204313 (189494–228896) | 214465 (194016–238123) | +5% noise |
| size-l | peak.rss MiB | 1197 (1164–1234) | 968 (941–985) | -19% |
| size-l | peak.pss MiB | 908 (875–943) | 630 (611–643) | -31% |
| size-l | peak.rssPerRoot MiB | 1197 (1164–1234) | 968 (941–985) | -19% |
| size-l | peak.pssPerRoot MiB | 908 (875–943) | 630 (611–643) | -31% |
| size-l | idle.rss MiB | 780 (769–793) | 381 (375–390) | -51% |
| size-l | idle.pss MiB | 637 (627–650) | 341 (335–351) | -46% |
| size-l | idle.rssPerRoot MiB | 780 (769–793) | 381 (375–390) | -51% |
| size-l | idle.pssPerRoot MiB | 637 (627–650) | 341 (335–351) | -46% |
| size-l | foreground peak.rss MiB | 241 (226–253) | 41 (40–41) | -83% |
| size-l | foreground peak.pss MiB | 193 (179–204) | 34 (34–35) | -82% |
| size-l | foreground peak.rssPerRoot MiB | 241 (226–253) | 41 (40–41) | -83% |
| size-l | foreground peak.pssPerRoot MiB | 193 (179–204) | 34 (34–35) | -82% |
| size-l | Stop +0s.rss MiB | 833 (814–862) | 478 (471–483) | -43% |
| size-l | Stop +0s.pss MiB | 688 (669–717) | 439 (431–444) | -36% |
| size-l | Stop +0s.rssPerRoot MiB | 833 (814–862) | 478 (471–483) | -43% |
| size-l | Stop +0s.pssPerRoot MiB | 688 (669–717) | 439 (431–444) | -36% |
| size-l | Stop +0s.observed children | 1 | 1 | +0% noise |
| size-l | Stop +0s.boundary PSS MiB | 688 (669–717) | 439 (431–444) | -36% |
| size-l | Stop +0s.boundary RSS MiB | 833 (814–862) | 478 (471–483) | -43% |
| size-l | Stop +0s.store bytes | 24574635 (24539136–24608768) | 25643691 (25640960–25649152) | +4% |
| size-l | Stop +0s.store WAL bytes | 7594565 (7584952–7613792) | 5369765 (5125312–5755672) | -29% |
| size-l | Stop +0s.code bytes | 27271168 (27238400–27336704) | 28199595 (28188672–28209152) | +3% |
| size-l | Stop +0s.code WAL bytes | 32034405 (27282672–40244192) | 6015232 (5924592–6155312) | -81% |
| size-l | Stop +0s.lint bytes | 652629 (643072–663552) | 790528 | +21% |
| size-l | Stop +0s.lint WAL bytes | 4163979 (4152992–4169472) | 0 | -100% |
| size-l | wait.p95 ms | 22875 (21419–23933) | 22409 (21072–23196) | -2% noise |
| size-l | session.pushRecovery.p50 ms | 1298 (1271–1318) | 2244 (2179–2351) | +73% |
| size-l | clone.idle CPU % | 0.9 (0.5–1.1) | 0.6 (0.6–0.7) | -25% noise |
| size-l | clone.session CPU s | 608 (575–627) | 708 (669–736) | +16% |
| size-l | clone.session CPU s/root | 608 (575–627) | 708 (669–736) | +16% |
| size-l | res.cpuPerEdit | 32 (30–33) | 37 (35–39) | +16% |
| size-l | cmd.impact.s | 0.6 (0.6–0.7) | 0.2 | -73% |
| size-l | res.impact.rss | 218 (199–230) | 19 (17–20) | -91% |
| size-l | store.longWrites | 15 (14–16) | 2.7 (0–8) | -82% |
| size-l | store.longWrite.maxMs | 1330 (1210–1440) | 139 (0–418) | -90% |
| size-l | score | 66 (60–71) | 79 (66–86) | +19% noise |

## Diagnostics (not compared)

- size-l@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":4059,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2,"maxMs":2,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-59cb083b1823-r1: {"windows":{"stop+0":{"main":{"commits":171,"committedChanges":1998113,"busyAttempts":0,"busyUs":0,"waitUs":33488,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":437,"committedChanges":130058,"busyAttempts":0,"busyUs":0,"waitUs":131663,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":16201,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":1,"committedChanges":98,"busyAttempts":0,"busyUs":0,"waitUs":282,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":101,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":2,"busyAttempts":0,"busyUs":0,"waitUs":113,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":5,"committedChanges":2672639,"waitUs":384189,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":235896}
- size-l@rust-59cb083b1823-r2: {"windows":{"stop+0":{"main":{"commits":171,"committedChanges":1998113,"busyAttempts":0,"busyUs":0,"waitUs":18892,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":438,"committedChanges":130054,"busyAttempts":0,"busyUs":0,"waitUs":134693,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":20712,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":66,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":35,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":27,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":6,"committedChanges":2672555,"waitUs":437813,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":233571}
- size-l@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":5301,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":46,"maxMs":46,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":4381,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":29,"maxMs":29,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-59cb083b1823-r3: {"windows":{"stop+0":{"main":{"commits":171,"committedChanges":1998113,"busyAttempts":0,"busyUs":0,"waitUs":106661,"checkpointBusy":4,"holdsOver250ms":5,"writeHoldsOver250ms":5},"code":{"commits":442,"committedChanges":130048,"busyAttempts":0,"busyUs":0,"waitUs":138602,"checkpointBusy":1,"holdsOver250ms":2,"writeHoldsOver250ms":2},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":10967,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":35,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":26,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":27,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":5,"committedChanges":2672538,"waitUs":481838,"holdsOver250ms":8,"recentHolds":{"main":[{"kind":"reconcile","root":"35dcf7623ee281a5","mode":"immediate","holdUs":289979,"changes":55527,"rollback":false},{"kind":"reconcile","root":"35dcf7623ee281a5","mode":"immediate","holdUs":297521,"changes":55983,"rollback":false},{"kind":"results","root":"35dcf7623ee281a5","mode":"immediate","holdUs":306936,"changes":5801,"rollback":false},{"kind":"results","root":"35dcf7623ee281a5","mode":"immediate","holdUs":418192,"changes":5801,"rollback":false},{"kind":"results","root":"35dcf7623ee281a5","mode":"immediate","holdUs":283969,"changes":5801,"rollback":false}],"code":[{"kind":"reconcile","root":"35dcf7623ee281a5","mode":"immediate","holdUs":283243,"changes":64,"rollback":false},{"kind":"reconcile","root":"35dcf7623ee281a5","mode":"immediate","holdUs":258013,"changes":3797,"rollback":false},{"kind":"reconcile","root":"35dcf7623ee281a5","mode":"immediate","holdUs":375187,"changes":3866,"rollback":false}],"lint":[]},"maxHoldUs":418192}
