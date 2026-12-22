# Squeal paired benchmark (squeal-pair/1)

ts-af03e530a813 vs rust-af03e530a813 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1798/1793/1778. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-af03e530a813-r1 exit 1
- ref@ts-af03e530a813-r1 outside healthy limits: hook.preToolUse.p95 128 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 191 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.36 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@rust-af03e530a813-r1 outside healthy limits: hook.preToolUse.p95 108 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 326 ms (healthy ≤ 80 ms)
- ref@rust-af03e530a813-r2 outside healthy limits: hook.preToolUse.p95 106 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 288 ms (healthy ≤ 80 ms)
- ref@ts-af03e530a813-r2 outside healthy limits: hook.preToolUse.p95 101 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 128 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.39 x (healthy ≤ 1.30 x)
- ref@ts-af03e530a813-r3 outside healthy limits: hook.preToolUse.p95 86 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 130 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.32 x (healthy ≤ 1.30 x)
- ref@rust-af03e530a813-r3 outside healthy limits: hook.preToolUse.p95 107 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 297 ms (healthy ≤ 80 ms)
- stress@rust-af03e530a813-r1: Error: missing or invalid clone Stats
    at Module.stats (file:///home/user/bench/clone-socket.mjs:116:11)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5)
    at async stats (file:///home/user/bench/bridge.mjs:46:20)
    at async Object.status (file:///home/user/bench/bridge.mjs:78:17)
    at async settle (file:///home/user/bench/paired-start.mjs:65:30)
    at async Promise.all (index 4)
    at async startup (file:///home/user/bench/paired-start.mjs:133:23)
    at async measure (file:///home/user/bench/paired-cell.mjs:123:5)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:198:5)
    at async file:///home/user/bench/run-cell.mjs:150:3; ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-af03e530a813-r1/session-wt0.jsonl'; missing leg or unmatched clone, keys, work or edits
- stress@ts-af03e530a813-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-af03e530a813-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-af03e530a813-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-af03e530a813-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-af03e530a813-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-af03e530a813-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-af03e530a813-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-af03e530a813-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-af03e530a813-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-af03e530a813-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-af03e530a813 | rust-af03e530a813 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 68 (62–75) | 90 (87–94) | +33% |
| ref | hook.preToolUse.p95 | 105 (86–128) | 107 (106–108) | +2% noise |
| ref | hook.preToolUse.p99 | 112 (94–136) | 125 (112–149) | +12% noise |
| ref | hook.preToolUse.max | 114 (96–138) | 129 (113–159) | +14% noise |
| ref | hook.postToolBatch.p50 | 90 (90–91) | 243 (236–248) | +169% |
| ref | hook.postToolBatch.p95 | 149 (128–191) | 304 (288–326) | +103% |
| ref | hook.postToolBatch.p99 | 174 (151–208) | 335 (323–348) | +93% |
| ref | hook.postToolBatch.max | 182 (157–212) | 344 (331–350) | +89% |
| ref | hook.sessionStart.max | 138 (126–160) | 144 (136–149) | +4% noise |
| ref | hook.stop.max | 136 (117–157) | 100 (88–116) | -26% |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 218 (172–267) | 47 (45–49) | -78% |
| ref | cmd.statusJson.p95 | 198 (176–228) | 45 (39–50) | -77% |
| ref | cmd.start.main | 468 (399–509) | 142 (85–254) | -70% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.4 (1.3–1.4) | 1.2 | -10% |
| ref | cmd.runAll | 49 (46–52) | 44 (43–45) | -10% |
| ref | cold.analysisSettle ms | 155 (138–176) | 1083 (1068–1108) | +598% |
| ref | session.pushFail.p50 | 1207 (1190–1237) | 1354 (1321–1377) | +12% |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 1563 (1538–1603) | 1455 (1449–1463) | -7% |
| ref | session.verdict.p95 | 4844 (4582–5308) | 3408 (3277–3553) | -30% |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 46 (44–48) | 44 (44–45) | -4% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 468 (400–509) | 142 (85–254) | -70% |
| ref | cold.returned ms | 468 (400–509) | 142 (85–254) | -70% |
| ref | cold.publication ms | 3142 (2803–3605) | 2336 (2003–2603) | -26% |
| ref | cold.firstResult ms | 21529 (21042–21843) | 19390 (18853–20253) | -10% |
| ref | cold.settled ms | 50097 (46459–52605) | 45708 (44048–46761) | -9% noise |
| ref | cold.quiet ms | 52099 (48460–54609) | 47709 (46048–48762) | -8% noise |
| ref | peak.rss MiB | 951 (935–980) | 632 (621–639) | -34% |
| ref | peak.pss MiB | 651 (626–681) | 407 (393–415) | -37% |
| ref | peak.rssPerRoot MiB | 951 (935–980) | 632 (621–639) | -34% |
| ref | peak.pssPerRoot MiB | 651 (626–681) | 407 (393–415) | -37% |
| ref | idle.rss MiB | 615 (556–678) | 226 (219–236) | -63% |
| ref | idle.pss MiB | 473 (414–535) | 187 (180–197) | -60% |
| ref | idle.rssPerRoot MiB | 615 (556–678) | 226 (219–236) | -63% |
| ref | idle.pssPerRoot MiB | 473 (414–535) | 187 (180–197) | -60% |
| ref | foreground peak.rss MiB | 131 (130–132) | 27 | -80% |
| ref | foreground peak.pss MiB | 84 (83–86) | 20 | -76% |
| ref | foreground peak.rssPerRoot MiB | 131 (130–132) | 27 | -80% |
| ref | foreground peak.pssPerRoot MiB | 84 (83–86) | 20 | -76% |
| ref | Stop +0s.rss MiB | 624 (598–653) | 315 (296–327) | -50% |
| ref | Stop +0s.pss MiB | 481 (455–511) | 276 (256–287) | -43% |
| ref | Stop +0s.rssPerRoot MiB | 624 (598–653) | 315 (296–327) | -50% |
| ref | Stop +0s.pssPerRoot MiB | 481 (455–511) | 276 (256–287) | -43% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 481 (455–511) | 276 (256–287) | -43% |
| ref | Stop +0s.boundary RSS MiB | 624 (598–653) | 315 (296–327) | -50% |
| ref | Stop +0s.store bytes | 7169365 (7155712–7188480) | 7288149 (7278592–7307264) | +2% |
| ref | Stop +0s.store WAL bytes | 5890259 (4688592–7230632) | 2340192 (2303112–2364912) | -60% |
| ref | Stop +0s.code bytes | 6903125 (6893568–6909952) | 7382357 (7376896–7385088) | +7% |
| ref | Stop +0s.code WAL bytes | 11416552 (8561392–14477712) | 2414352 (2381392–2439072) | -79% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 9028 (8484–9745) | 7240 (7110–7401) | -20% |
| ref | session.pushRecovery.p50 ms | 1190 (1170–1216) | 1346 (1345–1347) | +13% |
| ref | clone.idle CPU % | 0.5 (0.5–0.7) | 0.7 (0.5–1.0) | +37% noise |
| ref | clone.session CPU s | 210 (200–221) | 198 (196–202) | -6% noise |
| ref | clone.session CPU s/root | 210 (200–221) | 198 (196–202) | -6% noise |
| ref | res.cpuPerEdit | 11 (11–12) | 10 (10–11) | -6% noise |
| ref | cmd.impact.s | 0.3 (0.2–0.4) | 0.1 (0.0–0.1) | -83% |
| ref | res.impact.rss | 129 (128–129) | unknown |  |
| ref | store.longWrites | 0.7 (0–2) | 0 | -100% noise |
| ref | store.longWrite.maxMs | 98 (0–295) | 0 | -100% noise |
| ref | score | 89 (83–93) | 93 | +4% noise |

## Diagnostics (not compared)

- ref@ts-af03e530a813-r1: {"lockFailures":0,"storeExecutionMs":1750,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":17,"maxMs":17,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-af03e530a813-r1: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":19277,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36344,"busyAttempts":0,"busyUs":0,"waitUs":54118,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658423,"waitUs":101848,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":99425}
- ref@rust-af03e530a813-r2: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":21261,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36348,"busyAttempts":0,"busyUs":0,"waitUs":44074,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658427,"waitUs":70944,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":56746}
- ref@ts-af03e530a813-r2: {"lockFailures":0,"storeExecutionMs":1119,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":20,"maxMs":20,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-af03e530a813-r3: {"lockFailures":0,"storeExecutionMs":1152,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":9,"maxMs":9,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-af03e530a813-r3: {"windows":{"stop+0":{"main":{"commits":247,"committedChanges":528526,"busyAttempts":0,"busyUs":0,"waitUs":16427,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":285,"committedChanges":36356,"busyAttempts":0,"busyUs":0,"waitUs":78767,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":658435,"waitUs":137058,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":81382}
