# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-934b8358993f · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1672/1650/1674. Installed: {"p2550-c17-f0-used":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS, with 1967 coverage records lost by stable**

- used-store@ts-ace84ed8f3eb outside healthy limits: hook.preToolUse.p95 1114 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1193 ms (healthy ≤ 80 ms); hook.sessionStart.max 923 ms (healthy ≤ 750 ms); cmd.status.p95 1478 ms (healthy ≤ 300 ms); cmd.statusJson.p95 1473 ms (healthy ≤ 300 ms); session.pushFail.p50 5077 ms (healthy ≤ 3000 ms); session.verdict.p50 8025 ms (healthy ≤ 3000 ms); session.verdict.p95 33176 ms (healthy ≤ 10000 ms); session.broad.verdict 1876 s (healthy ≤ 180 s); res.treeRss.max 1901 MiB (healthy ≤ 1200 MiB); store.longWrites 111 (healthy ≤ 0)
- used-store@rust-934b8358993f outside healthy limits: hook.preToolUse.p95 812 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 699 ms (healthy ≤ 80 ms); hook.sessionStart.max 1053 ms (healthy ≤ 750 ms); hook.stop.max 1817 ms (healthy ≤ 1500 ms); cmd.status.p95 319 ms (healthy ≤ 300 ms); cmd.statusJson.p95 313 ms (healthy ≤ 300 ms); cmd.start.main 20158 ms (healthy ≤ 2000 ms); cmd.start.others.max 3207 ms (healthy ≤ 2000 ms); session.pushFail.p50 4538 ms (healthy ≤ 3000 ms); session.verdict.p50 4657 ms (healthy ≤ 3000 ms); session.verdict.p95 20831 ms (healthy ≤ 10000 ms); session.broad.verdict 1401 s (healthy ≤ 180 s); res.treeRss.max 1251 MiB (healthy ≤ 1200 MiB); store.longWrites 127 (healthy ≤ 0)

## Used store: used-store, run 1

| | TS | Rust |
|---|---|---|
| Leg | **pass, with 1967 coverage records lost by stable** | correct |
| Harness samples each process's memory | every 500 ms | every 500 ms |
| store.sqlite before the start | 4.99 GB | 4.99 GB |
| store.worktrees rows | 91 | 91 |
| store.known_states rows | 3,474,630 | 3,474,630 |
| store.state_born rows | 3,474,630 | 3,474,630 |
| store.test_file_keys rows | 193,035 | 193,035 |
| store.file_hashes rows | 487,602 | 487,602 |
| store.results rows | 3,717,900 | 3,717,900 |
| store.runs rows | 20,413 | 20,413 |
| store.imports rows | 815 | 815 |
| store.import_files rows | 921,060 | 921,060 |
| store.import_rekeys rows | 717,764 | 717,764 |
| code.sqlite before the start | 2.24 GB | 2.24 GB |
| code.files rows | 471,915 | 471,915 |
| code.coverage rows | 206,550 | 206,550 |
| First session message, wt0 (known) | 5.37 s (ask 1) | 24 s (ask 2) |
| First session message, wt1 (new) | 0.47 s (ask 1) | 3.32 s (ask 1) |
| Test files listed, wt0 / wt1 | 9.05 s / 13 s | 24 s / 87 s |
| Longest store lock (own count; seen in the kernel) | 160 s; 160 s | 22 s; 21 s |
| Locks over 250 ms (own count; seen in the kernel) | 111; 111 | 127; 156 |
| Writes behind the longest locks (own count) | 160 s store reconcileBatch < #pass < withBusySlice, 142,804 rows; 132 s store reconcileBatch < #pass < withBusySlice, 142,804 rows; 25 s store #write < #record, 14,803 rows | 22 s store results, 844,815 rows; 16 s store results, 824,181 rows; 15 s store results, 863,910 rows |
| Failures the daemon counts itself (owner; cleanup) | not measured | 0; 0 |
| Daemons started (TS: one for each worktree) | 2; lived 2738 s to 2869 s | 1; lived 2859 s to 2859 s |
| Hooks silent where text is expected | 0 of 18 | 0 of 18 |
| Hooks refused or failed | 0 of 126 | 0 of 126 |
| Edit to result | p50 9.74 s, longest 127 s; 0 of 36 never | p50 4.66 s, longest 21 s; 0 of 36 never |
| Limit for one edit | wt0 180 s; wt1 180 s | wt0 180 s; wt1 180 s |
| Edits slower than 60 s | 1 of 36; wt1 benign 22: 127 s (store lock 132 s) | 0 of 36 |
| Edit to alert | p50 5.00 s, longest 9.50 s; 0 of 16 never | p50 3.63 s, longest 6.17 s; 0 of 16 never |
| Broad edit to the whole result | longest 1876 s; 0 of 2 never | longest 1401 s; 0 of 2 never |
| Coverage records lost, wt0 / wt1 | 1,109 / 858 | 0 / 0 |
| Test files run at the start, wt0 / wt1 | 13 / 0 | 26 / 0 |


## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-934b8358993f | Δ% |
|---|---|---:|---:|---:|
| used-store | hook.preToolUse.p50 | 177 | 32 | -82% |
| used-store | hook.preToolUse.p95 | 1114 | 812 | -27% |
| used-store | hook.preToolUse.p99 | 1185 | 926 | -22% |
| used-store | hook.preToolUse.max | 1219 | 957 | -21% |
| used-store | hook.postToolBatch.p50 | 408 | 89 | -78% |
| used-store | hook.postToolBatch.p95 | 1193 | 699 | -41% |
| used-store | hook.postToolBatch.p99 | 1374 | 842 | -39% |
| used-store | hook.postToolBatch.max | 1377 | 862 | -37% |
| used-store | hook.sessionStart.max | 923 | 1053 | +14% |
| used-store | hook.stop.max | 1487 | 1817 | +22% |
| used-store | hook.overTimeout | 0 | 0 |  |
| used-store | cmd.status.p95 | 1478 | 319 | -78% |
| used-store | cmd.statusJson.p95 | 1473 | 313 | -79% |
| used-store | cmd.start.main | 1530 | 20158 | +1218% |
| used-store | cmd.start.others.max | 347 | 3207 | +823% |
| used-store | cmd.runAll.overhead | unknown | unknown |  |
| used-store | cmd.runAll | 88 | 933 | +964% |
| used-store | cold.analysisSettle ms | 94240 | 4196 | -96% |
| used-store | session.pushFail.p50 | 5077 | 4538 | -11% |
| used-store | session.pushFail.missed | 0 | 0 |  |
| used-store | session.pushRecovery.missed | 0 | 0 |  |
| used-store | session.verdict.p50 | 8025 | 4657 | -42% |
| used-store | session.verdict.p95 | 33176 | 20831 | -37% |
| used-store | session.verdict.within60s | 97 | 100 | +3% |
| used-store | session.verdict.wrong | 0 | 0 |  |
| used-store | session.broad.verdict | 1876 | 1401 | -25% |
| used-store | notice.falseAlarm | 0 | 0 |  |
| used-store | notice.unnamed | 0 | 0 |  |
| used-store | notice.wrongTest | 0 | 0 |  |
| used-store | notice.wrongSession | 0 | 0 |  |
| used-store | cold.ready ms | 1530 | 20159 | +1217% |
| used-store | cold.returned ms | 1530 | 20159 | +1217% |
| used-store | cold.publication ms | 5320 | 4478 | -16% |
| used-store | cold.firstResult ms | 5320 | 4478 | -16% |
| used-store | cold.settled ms | 191005 | 960901 | +403% |
| used-store | cold.quiet ms | 193006 | 964903 | +400% |
| used-store | warm.ready ms | 348 | 3207 | +822% |
| used-store | warm.returned ms | 348 | 3207 | +822% |
| used-store | warm.publication ms | 12744 | 87572 | +587% |
| used-store | warm.firstResult ms | 12744 | 87572 | +587% |
| used-store | warm.settled ms | 25063 | 117913 | +370% |
| used-store | warm.quiet ms | 93097 | 143925 | +55% |
| used-store | peak.rss MiB | 3802 | 2502 | -34% |
| used-store | peak.pss MiB | 3408 | 2181 | -36% |
| used-store | peak.rssPerRoot MiB | 1901 | 1251 | -34% |
| used-store | peak.pssPerRoot MiB | 1704 | 1090 | -36% |
| used-store | idle.rss MiB | 1483 | 985 | -34% |
| used-store | idle.pss MiB | 1326 | 949 | -28% |
| used-store | idle.rssPerRoot MiB | 742 | 492 | -34% |
| used-store | idle.pssPerRoot MiB | 663 | 475 | -28% |
| used-store | foreground peak.rss MiB | 1365 | 60 | -96% |
| used-store | foreground peak.pss MiB | 1266 | 41 | -97% |
| used-store | foreground peak.rssPerRoot MiB | 1365 | 60 | -96% |
| used-store | foreground peak.pssPerRoot MiB | 1266 | 41 | -97% |
| used-store | Stop +0s.rss MiB | 2731 | 1865 | -32% |
| used-store | Stop +0s.pss MiB | 2540 | 1777 | -30% |
| used-store | Stop +0s.rssPerRoot MiB | 1366 | 933 | -32% |
| used-store | Stop +0s.pssPerRoot MiB | 1270 | 889 | -30% |
| used-store | Stop +0s.observed children | 1 | 2 | +100% |
| used-store | Stop +0s.boundary PSS MiB | 2540 | 1777 | -30% |
| used-store | Stop +0s.boundary RSS MiB | 2731 | 1865 | -32% |
| used-store | Stop +0s.store bytes | 4994953216 | 5008830464 | +0% |
| used-store | Stop +0s.store WAL bytes | 10959232 | 11622552 | +6% |
| used-store | Stop +0s.code bytes | 2326155264 | 2373296128 | +2% |
| used-store | Stop +0s.code WAL bytes | 67108864 | 0 | -100% |
| used-store | Stop +0s.lint bytes | unknown | 49152 |  |
| used-store | Stop +0s.lint WAL bytes | unknown | 0 |  |
| used-store | wait.p95 ms | 357624 | 223348 | -38% |
| used-store | session.pushRecovery.p50 ms | 4856 | 3090 | -36% |
| used-store | clone.idle CPU % | 3.4 | 2.9 | -16% |
| used-store | clone.session CPU s | 5060 | 3433 | -32% |
| used-store | clone.session CPU s/root | 2530 | 1717 | -32% |
| used-store | res.cpuPerEdit | 133 | 90 | -32% |
| used-store | cmd.impact.s | 15 | 8.1 | -46% |
| used-store | res.impact.rss | 928 | 309 | -67% |
| used-store | store.longWrites | 111 | 127 | +14% |
| used-store | store.longWrite.maxMs | 160297 | 22045 | -86% |
| used-store | score | 36 | 33 | -8% |

## Diagnostics (not compared)

- used-store@ts-ace84ed8f3eb: {"lockFailures":0,"storeExecutionMs":123160,"hookWriteWait":{"seen":true,"taken":133,"p95MaxMs":1288,"maxMs":1288,"longWaitsMs":[886,1288,369,529,252]},"sqliteBusyUs":null}
- used-store@rust-934b8358993f: {"windows":{"stop+0":{"main":{"commits":744,"committedChanges":1938399,"busyAttempts":0,"busyUs":0,"waitUs":7775013,"checkpointBusy":8,"holdsOver250ms":61,"writeHoldsOver250ms":61},"code":{"commits":2656,"committedChanges":2199940,"busyAttempts":0,"busyUs":0,"waitUs":852341,"checkpointBusy":16,"holdsOver250ms":32,"writeHoldsOver250ms":32},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":3041,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":898,"busyAttempts":0,"busyUs":0,"waitUs":92,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1,"committedChanges":1118,"busyAttempts":0,"busyUs":0,"waitUs":291,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":168,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":27,"committedChanges":17016535,"waitUs":18273043,"holdsOver250ms":127,"recentHolds":{"main":[{"kind":"results","root":"6c4da1202b732c4b","mode":"immediate","holdUs":648395,"changes":6841,"rollback":false},{"kind":"results","root":"f4a5246219883f92","mode":"immediate","holdUs":383842,"changes":6841,"rollback":false},{"kind":"results","root":"6c4da1202b732c4b","mode":"immediate","holdUs":431042,"changes":6461,"rollback":false},{"kind":"results","root":"6c4da1202b732c4b","mode":"immediate","holdUs":694053,"changes":6157,"rollback":false},{"kind":"results","root":"f4a5246219883f92","mode":"immediate","holdUs":874014,"changes":6461,"rollback":false},{"kind":"results","root":"6c4da1202b732c4b","mode":"immediate","holdUs":517293,"changes":5853,"rollback":false},{"kind":"results","root":"f4a5246219883f92","mode":"immediate","holdUs":403082,"changes":6157,"rollback":false},{"kind":"results","root":"6c4da1202b732c4b","mode":"immediate","holdUs":538683,"changes":5549,"rollback":false},{"kind":"results","root":"f4a5246219883f92","mode":"immediate","holdUs":336247,"changes":5853,"rollback":false},{"kind":"results","root":"6c4da1202b732c4b","mode":"immediate","holdUs":423621,"changes":5169,"rollback":false},{"kind":"results","root":"f4a5246219883f92","mode":"immediate","holdUs":302063,"changes":5473,"rollback":false},{"kind":"results","root":"6c4da1202b732c4b","mode":"immediate","holdUs":332471,"changes":4713,"rollback":false},{"kind":"results","root":"f4a5246219883f92","mode":"immediate","holdUs":319004,"changes":5169,"rollback":false},{"kind":"results","root":"6c4da1202b732c4b","mode":"immediate","holdUs":377075,"changes":5093,"rollback":false},{"kind":"results","root":"f4a5246219883f92","mode":"immediate","holdUs":378295,"changes":4637,"rollback":false},{"kind":"results","root":"f4a5246219883f92","mode":"immediate","holdUs":579336,"changes":4637,"rollback":false}],"code":[{"kind":"ledger","root":"6c4da1202b732c4b","mode":"immediate","holdUs":430166,"changes":27235,"rollback":false},{"kind":"ledger","root":"f4a5246219883f92","mode":"immediate","holdUs":863017,"changes":27468,"rollback":false},{"kind":"ledger","root":"6c4da1202b732c4b","mode":"immediate","holdUs":557853,"changes":25890,"rollback":false},{"kind":"ledger","root":"f4a5246219883f92","mode":"immediate","holdUs":661405,"changes":26113,"rollback":false},{"kind":"ledger","root":"6c4da1202b732c4b","mode":"immediate","holdUs":801957,"changes":24729,"rollback":false},{"kind":"ledger","root":"f4a5246219883f92","mode":"immediate","holdUs":999247,"changes":24727,"rollback":false},{"kind":"ledger","root":"6c4da1202b732c4b","mode":"immediate","holdUs":725819,"changes":23598,"rollback":false},{"kind":"ledger","root":"f4a5246219883f92","mode":"immediate","holdUs":396278,"changes":23594,"rollback":false},{"kind":"ledger","root":"f4a5246219883f92","mode":"immediate","holdUs":582351,"changes":22674,"rollback":false},{"kind":"ledger","root":"6c4da1202b732c4b","mode":"immediate","holdUs":321165,"changes":21517,"rollback":false},{"kind":"ledger","root":"f4a5246219883f92","mode":"immediate","holdUs":275094,"changes":21519,"rollback":false},{"kind":"ledger","root":"f4a5246219883f92","mode":"immediate","holdUs":259823,"changes":20620,"rollback":false},{"kind":"ledger","root":"6c4da1202b732c4b","mode":"immediate","holdUs":326858,"changes":18551,"rollback":false},{"kind":"ledger","root":"6c4da1202b732c4b","mode":"immediate","holdUs":332154,"changes":17630,"rollback":false},{"kind":"ledger","root":"f4a5246219883f92","mode":"immediate","holdUs":326324,"changes":18551,"rollback":false},{"kind":"ledger","root":"f4a5246219883f92","mode":"immediate","holdUs":329304,"changes":17626,"rollback":false}],"lint":[]},"maxHoldUs":22045230}
