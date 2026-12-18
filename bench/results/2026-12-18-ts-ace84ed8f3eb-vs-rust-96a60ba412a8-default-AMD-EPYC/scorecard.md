# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-96a60ba412a8 · oxlint · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1958/1996/1979. Installed: {"p2000-oxlint":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3","oxlint":"1.90.0"}}

**Correctness: PASS**

- size-l@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 85 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 266 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x); session.broad.verdict 186 s (healthy ≤ 180 s); res.treeRss.max 1218 MiB (healthy ≤ 1200 MiB); store.longWrites 16 (healthy ≤ 0)
- size-l@rust-96a60ba412a8-r1 outside healthy limits: hook.preToolUse.p95 575 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1371 ms (healthy ≤ 80 ms); hook.sessionStart.max 841 ms (healthy ≤ 750 ms); session.verdict.p50 4204 ms (healthy ≤ 3000 ms); session.broad.verdict 186 s (healthy ≤ 180 s); store.longWrites 13 (healthy ≤ 0)
- size-l@rust-96a60ba412a8-r2 outside healthy limits: hook.preToolUse.p95 630 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1347 ms (healthy ≤ 80 ms); hook.sessionStart.max 895 ms (healthy ≤ 750 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x); session.verdict.p50 3785 ms (healthy ≤ 3000 ms); store.longWrites 20 (healthy ≤ 0)
- size-l@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 95 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 242 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.55 x (healthy ≤ 1.30 x); session.broad.verdict 185 s (healthy ≤ 180 s); res.treeRss.max 1221 MiB (healthy ≤ 1200 MiB); store.longWrites 15 (healthy ≤ 0)
- size-l@ts-ace84ed8f3eb-r3 outside healthy limits: hook.preToolUse.p95 95 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 256 ms (healthy ≤ 80 ms); res.treeRss.max 1205 MiB (healthy ≤ 1200 MiB); store.longWrites 14 (healthy ≤ 0)
- size-l@rust-96a60ba412a8-r3 outside healthy limits: hook.preToolUse.p95 577 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1223 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x); session.verdict.p50 3742 ms (healthy ≤ 3000 ms); session.broad.verdict 185 s (healthy ≤ 180 s); store.longWrites 10 (healthy ≤ 0)

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-96a60ba412a8 | Δ% |
|---|---|---:|---:|---:|
| size-l | hook.preToolUse.p50 | 59 (54–62) | 521 (506–540) | +779% |
| size-l | hook.preToolUse.p95 | 92 (85–95) | 594 (575–630) | +546% |
| size-l | hook.preToolUse.p99 | 179 (170–193) | 620 (586–685) | +247% |
| size-l | hook.preToolUse.max | 200 (191–217) | 627 (588–698) | +213% |
| size-l | hook.postToolBatch.p50 | 95 (93–99) | 911 (899–926) | +858% |
| size-l | hook.postToolBatch.p95 | 254 (242–266) | 1314 (1223–1371) | +417% |
| size-l | hook.postToolBatch.p99 | 283 (255–302) | 1538 (1521–1555) | +444% |
| size-l | hook.postToolBatch.max | 290 (259–317) | 1611 (1593–1621) | +456% |
| size-l | hook.sessionStart.max | 239 (215–263) | 777 (595–895) | +225% |
| size-l | hook.stop.max | 278 (235–347) | 1314 (1218–1402) | +372% |
| size-l | hook.overTimeout | 0 | 0 |  |
| size-l | cmd.status.p95 | 202 (175–228) | 242 (201–283) | +19% noise |
| size-l | cmd.statusJson.p95 | 199 (179–217) | 237 (197–274) | +19% noise |
| size-l | cmd.start.main | 479 (382–552) | 267 (42–528) | -44% noise |
| size-l | cmd.start.others.max | unknown | unknown |  |
| size-l | cmd.runAll.overhead | 1.4 (1.2–1.5) | 1.3 (1.2–1.4) | -3% noise |
| size-l | cmd.runAll | 191 (182–200) | 187 (175–194) | -2% noise |
| size-l | cold.analysisSettle ms | 1421 (1379–1449) | 6765 (4997–7880) | +376% |
| size-l | session.pushFail.p50 | 1305 (1278–1322) | 2485 (2316–2589) | +90% |
| size-l | session.pushFail.missed | 0 | 0 |  |
| size-l | session.pushRecovery.missed | 0 | 0 |  |
| size-l | session.verdict.p50 | 2094 (1748–2309) | 3910 (3742–4204) | +87% |
| size-l | session.verdict.p95 | 4816 (4791–4853) | 7543 (7112–8045) | +57% |
| size-l | session.verdict.within60s | 100 | 100 | +0% noise |
| size-l | session.verdict.wrong | 0 | 0 |  |
| size-l | session.broad.verdict | 181 (172–186) | 179 (167–186) | -1% noise |
| size-l | notice.falseAlarm | 0 | 0 |  |
| size-l | notice.unnamed | 0 | 0 |  |
| size-l | notice.wrongTest | 0 | 0 |  |
| size-l | notice.wrongSession | 0 | 0 |  |
| size-l | cold.ready ms | 480 (382–552) | 263 (38–524) | -45% noise |
| size-l | cold.returned ms | 480 (382–552) | 267 (42–528) | -44% noise |
| size-l | cold.publication ms | 7542 (6404–9216) | 6413 (5605–7007) | -15% noise |
| size-l | cold.firstResult ms | 25994 (23835–29462) | 24560 (22243–26680) | -6% noise |
| size-l | cold.settled ms | 193192 (183979–201736) | 194254 (180131–201814) | +1% noise |
| size-l | cold.quiet ms | 195192 (185979–203736) | 196922 (182132–205815) | +1% noise |
| size-l | peak.rss MiB | 1214 (1205–1221) | 807 (800–822) | -34% |
| size-l | peak.pss MiB | 923 (913–930) | 538 (534–540) | -42% |
| size-l | peak.rssPerRoot MiB | 1214 (1205–1221) | 807 (800–822) | -34% |
| size-l | peak.pssPerRoot MiB | 923 (913–930) | 538 (534–540) | -42% |
| size-l | idle.rss MiB | 825 (786–882) | 365 (356–376) | -56% |
| size-l | idle.pss MiB | 682 (644–739) | 326 (317–336) | -52% |
| size-l | idle.rssPerRoot MiB | 825 (786–882) | 365 (356–376) | -56% |
| size-l | idle.pssPerRoot MiB | 682 (644–739) | 326 (317–336) | -52% |
| size-l | foreground peak.rss MiB | 233 (221–249) | 40 (40–41) | -83% |
| size-l | foreground peak.pss MiB | 185 (174–200) | 34 (34–35) | -81% |
| size-l | foreground peak.rssPerRoot MiB | 233 (221–249) | 40 (40–41) | -83% |
| size-l | foreground peak.pssPerRoot MiB | 185 (174–200) | 34 (34–35) | -81% |
| size-l | Stop +0s.rss MiB | 819 (792–860) | 416 (410–422) | -49% |
| size-l | Stop +0s.pss MiB | 675 (648–717) | 377 (370–383) | -44% |
| size-l | Stop +0s.rssPerRoot MiB | 819 (792–860) | 416 (410–422) | -49% |
| size-l | Stop +0s.pssPerRoot MiB | 675 (648–717) | 377 (370–383) | -44% |
| size-l | Stop +0s.observed children | 1 | 1 | +0% noise |
| size-l | Stop +0s.boundary PSS MiB | 675 (648–717) | 377 (370–383) | -44% |
| size-l | Stop +0s.boundary RSS MiB | 819 (792–860) | 416 (410–422) | -49% |
| size-l | Stop +0s.store bytes | 24838144 (24588288–25309184) | 25658709 (25645056–25669632) | +3% |
| size-l | Stop +0s.store WAL bytes | 7569845 (7457232–7642632) | 5332685 (5067632–5553792) | -30% |
| size-l | Stop +0s.code bytes | 27256149 (27222016–27324416) | 28196864 (28192768–28205056) | +3% |
| size-l | Stop +0s.code WAL bytes | 37700779 (30005992–42971632) | 5991885 (5949312–6056432) | -84% |
| size-l | Stop +0s.lint bytes | 688128 (638976–761856) | 790528 | +15% |
| size-l | Stop +0s.lint WAL bytes | 4151619 (4128272–4165352) | 0 | -100% |
| size-l | wait.p95 ms | 22255 (21349–22776) | 23620 (22157–24622) | +6% noise |
| size-l | session.pushRecovery.p50 ms | 1272 (1232–1300) | 2364 (2327–2422) | +86% |
| size-l | clone.idle CPU % | 0.6 (0.4–0.8) | 0.8 (0.6–1.0) | +38% noise |
| size-l | clone.session CPU s | 598 (569–612) | 678 (633–704) | +13% |
| size-l | clone.session CPU s/root | 598 (569–612) | 678 (633–704) | +13% |
| size-l | res.cpuPerEdit | 31 (30–32) | 36 (33–37) | +13% |
| size-l | cmd.impact.s | 0.8 (0.6–0.9) | 0.2 | -78% |
| size-l | res.impact.rss | 219 (210–229) | 18 (16–22) | -92% |
| size-l | store.longWrites | 15 (14–16) | 14 (10–20) | -4% noise |
| size-l | store.longWrite.maxMs | 1285 (1198–1354) | 621 (599–636) | -52% |
| size-l | score | 60 (58–63) | 63 (63–64) | +6% |

## Diagnostics (not compared)

- size-l@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":4721,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":35,"maxMs":35,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-96a60ba412a8-r1: {"windows":{"stop+0":{"main":{"commits":250,"committedChanges":2166136,"busyAttempts":0,"busyUs":0,"waitUs":21033,"checkpointBusy":5,"holdsOver250ms":11,"writeHoldsOver250ms":11},"code":{"commits":446,"committedChanges":130063,"busyAttempts":0,"busyUs":0,"waitUs":214956,"checkpointBusy":0,"holdsOver250ms":2,"writeHoldsOver250ms":2},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":14494,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":54,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":58,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":47,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":6,"committedChanges":2930525,"waitUs":450884,"holdsOver250ms":13,"recentHolds":{"main":[{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":459636,"changes":55527,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":362443,"changes":117,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":431212,"changes":55527,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":371340,"changes":55945,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":422600,"changes":55945,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":251118,"changes":18002,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":516932,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":362035,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":515775,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":636237,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":377437,"changes":5801,"rollback":false}],"code":[{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":352789,"changes":3653,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":394532,"changes":3824,"rollback":false}],"lint":[]},"maxHoldUs":636237}
- size-l@rust-96a60ba412a8-r2: {"windows":{"stop+0":{"main":{"commits":249,"committedChanges":2166136,"busyAttempts":0,"busyUs":0,"waitUs":13918,"checkpointBusy":6,"holdsOver250ms":12,"writeHoldsOver250ms":12},"code":{"commits":445,"committedChanges":130059,"busyAttempts":0,"busyUs":0,"waitUs":352872,"checkpointBusy":0,"holdsOver250ms":3,"writeHoldsOver250ms":3},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":14588,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":26,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":25,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":20,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":6,"committedChanges":2930521,"waitUs":642382,"holdsOver250ms":20,"recentHolds":{"main":[{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":500676,"changes":55983,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":471449,"changes":56004,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":599244,"changes":55831,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":396667,"changes":55869,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":521845,"changes":55869,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":505826,"changes":55527,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":328815,"changes":55983,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":332847,"changes":55527,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":361513,"changes":55945,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":406736,"changes":18002,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":511770,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":446026,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":436056,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":566436,"changes":5801,"rollback":false}],"code":[{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":329970,"changes":200,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":320911,"changes":200,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":447000,"changes":4031,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":259527,"changes":3770,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":358623,"changes":3968,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":415042,"changes":3980,"rollback":false}],"lint":[]},"maxHoldUs":599244}
- size-l@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":4832,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":46,"maxMs":46,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-ace84ed8f3eb-r3: {"lockFailures":0,"storeExecutionMs":4835,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":19,"maxMs":125,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@rust-96a60ba412a8-r3: {"windows":{"stop+0":{"main":{"commits":250,"committedChanges":2166136,"busyAttempts":0,"busyUs":0,"waitUs":13858,"checkpointBusy":6,"holdsOver250ms":7,"writeHoldsOver250ms":7},"code":{"commits":444,"committedChanges":130055,"busyAttempts":0,"busyUs":0,"waitUs":261504,"checkpointBusy":3,"holdsOver250ms":3,"writeHoldsOver250ms":3},"lint":{"commits":77,"committedChanges":116,"busyAttempts":0,"busyUs":0,"waitUs":22446,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"drain":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":44,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":30,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":21,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":11,"committedChanges":2930506,"waitUs":471773,"holdsOver250ms":10,"recentHolds":{"main":[{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":411996,"changes":18002,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":340187,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":490281,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":550681,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":437690,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":605479,"changes":5801,"rollback":false},{"kind":"results","root":"617fd94aec4040ab","mode":"immediate","holdUs":406340,"changes":5685,"rollback":false}],"code":[{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":431359,"changes":3785,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":325999,"changes":3827,"rollback":false},{"kind":"reconcile","root":"617fd94aec4040ab","mode":"immediate","holdUs":628336,"changes":4160,"rollback":false}],"lint":[]},"maxHoldUs":628336}
