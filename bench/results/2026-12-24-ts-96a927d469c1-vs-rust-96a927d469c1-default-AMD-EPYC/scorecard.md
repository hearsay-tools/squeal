# Squeal paired benchmark (squeal-pair/1)

ts-96a927d469c1 vs rust-96a927d469c1 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1677/1726/1731. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: PASS**

- ref@ts-96a927d469c1-r1 outside healthy limits: hook.preToolUse.p95 176 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 235 ms (healthy ≤ 80 ms); cmd.status.p95 315 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.35 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@rust-96a927d469c1-r1 outside healthy limits: hook.preToolUse.p95 165 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 569 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.46 x (healthy ≤ 1.30 x)
- ref@rust-96a927d469c1-r2 outside healthy limits: hook.preToolUse.p95 131 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 434 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.32 x (healthy ≤ 1.30 x)
- ref@ts-96a927d469c1-r2 outside healthy limits: hook.preToolUse.p95 208 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 302 ms (healthy ≤ 80 ms); cmd.status.p95 451 ms (healthy ≤ 300 ms); cmd.statusJson.p95 577 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@ts-96a927d469c1-r3 outside healthy limits: hook.preToolUse.p95 151 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 178 ms (healthy ≤ 80 ms); cmd.status.p95 317 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.33 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- ref@rust-96a927d469c1-r3 outside healthy limits: hook.preToolUse.p95 156 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 412 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.49 x (healthy ≤ 1.30 x)
- size-l@rust-96a927d469c1-r1 outside healthy limits: hook.preToolUse.p95 354 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1035 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.31 x (healthy ≤ 1.30 x); session.verdict.p50 3732 ms (healthy ≤ 3000 ms); session.broad.verdict 208 s (healthy ≤ 180 s); store.longWrites 1 (healthy ≤ 0)
- size-l@ts-96a927d469c1-r1 outside healthy limits: hook.preToolUse.p95 113 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 341 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.34 x (healthy ≤ 1.30 x); session.broad.verdict 209 s (healthy ≤ 180 s); store.longWrites 17 (healthy ≤ 0)
- size-l@ts-96a927d469c1-r2 outside healthy limits: hook.preToolUse.p95 183 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 404 ms (healthy ≤ 80 ms); cmd.status.p95 439 ms (healthy ≤ 300 ms); cmd.statusJson.p95 369 ms (healthy ≤ 300 ms); session.broad.verdict 271 s (healthy ≤ 180 s); store.longWrites 17 (healthy ≤ 0)
- size-l@rust-96a927d469c1-r2 outside healthy limits: hook.preToolUse.p95 370 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 973 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.37 x (healthy ≤ 1.30 x); session.verdict.p50 3891 ms (healthy ≤ 3000 ms); session.broad.verdict 247 s (healthy ≤ 180 s); store.longWrites 2 (healthy ≤ 0)
- size-l@rust-96a927d469c1-r3 outside healthy limits: hook.preToolUse.p95 338 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 1025 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.38 x (healthy ≤ 1.30 x); session.verdict.p50 3750 ms (healthy ≤ 3000 ms); session.broad.verdict 214 s (healthy ≤ 180 s); store.longWrites 1 (healthy ≤ 0)
- size-l@ts-96a927d469c1-r3 outside healthy limits: hook.preToolUse.p95 188 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 409 ms (healthy ≤ 80 ms); cmd.status.p95 375 ms (healthy ≤ 300 ms); cmd.statusJson.p95 362 ms (healthy ≤ 300 ms); session.broad.verdict 230 s (healthy ≤ 180 s); store.longWrites 17 (healthy ≤ 0)

## Matched repetitions

| Cell | Metric | ts-96a927d469c1 | rust-96a927d469c1 | Δ% |
|---|---|---:|---:|---:|
| ref | hook.preToolUse.p50 | 105 (79–133) | 105 (95–114) | -1% noise |
| ref | hook.preToolUse.p95 | 178 (151–208) | 151 (131–165) | -15% noise |
| ref | hook.preToolUse.p99 | 194 (179–226) | 162 (132–185) | -17% noise |
| ref | hook.preToolUse.max | 199 (179–230) | 165 (132–190) | -17% noise |
| ref | hook.postToolBatch.p50 | 154 (111–199) | 285 (274–293) | +85% |
| ref | hook.postToolBatch.p95 | 238 (178–302) | 471 (412–569) | +98% |
| ref | hook.postToolBatch.p99 | 314 (188–478) | 528 (433–697) | +68% noise |
| ref | hook.postToolBatch.max | 341 (192–544) | 542 (439–725) | +59% noise |
| ref | hook.sessionStart.max | 187 (136–262) | 228 (181–261) | +22% noise |
| ref | hook.stop.max | 206 (147–320) | 146 (113–170) | -29% noise |
| ref | hook.overTimeout | 0 | 0 |  |
| ref | cmd.status.p95 | 361 (315–451) | 72 (63–85) | -80% |
| ref | cmd.statusJson.p95 | 364 (253–577) | 67 (64–69) | -81% |
| ref | cmd.start.main | 619 (572–703) | 164 (119–233) | -74% |
| ref | cmd.start.others.max | unknown | unknown |  |
| ref | cmd.runAll.overhead | 1.3 (1.3–1.4) | 1.4 (1.3–1.5) | +6% noise |
| ref | cmd.runAll | 57 (55–59) | 70 (58–89) | +24% noise |
| ref | cold.analysisSettle ms | 592 (199–1369) | 1143 (1101–1184) | +93% noise |
| ref | session.pushFail.p50 | 1352 (1268–1435) | 1435 (1413–1459) | +6% noise |
| ref | session.pushFail.missed | 0 | 0 |  |
| ref | session.pushRecovery.missed | 0 | 0 |  |
| ref | session.verdict.p50 | 2067 (1718–2669) | 1642 (1596–1684) | -21% |
| ref | session.verdict.p95 | 6829 (5740–8289) | 5418 (5398–5437) | -21% |
| ref | session.verdict.within60s | 100 | 100 | +0% noise |
| ref | session.verdict.wrong | 0 | 0 |  |
| ref | session.broad.verdict | 58 (51–63) | 54 (50–60) | -8% noise |
| ref | notice.falseAlarm | 0 | 0 |  |
| ref | notice.unnamed | 0 | 0 |  |
| ref | notice.wrongTest | 0 | 0 |  |
| ref | notice.wrongSession | 0 | 0 |  |
| ref | cold.ready ms | 619 (572–704) | 164 (119–233) | -74% |
| ref | cold.returned ms | 619 (572–704) | 164 (119–233) | -74% |
| ref | cold.publication ms | 5216 (4424–5614) | 4978 (3429–7898) | -5% noise |
| ref | cold.firstResult ms | 26020 (24466–27661) | 29978 (26357–35888) | +15% noise |
| ref | cold.settled ms | 58019 (55299–61529) | 71741 (59202–90181) | +24% noise |
| ref | cold.quiet ms | 60025 (57300–63529) | 75078 (61202–96189) | +25% noise |
| ref | peak.rss MiB | 955 (949–965) | 628 (614–639) | -34% |
| ref | peak.pss MiB | 649 (619–677) | 407 (395–416) | -37% |
| ref | peak.rssPerRoot MiB | 955 (949–965) | 628 (614–639) | -34% |
| ref | peak.pssPerRoot MiB | 649 (619–677) | 407 (395–416) | -37% |
| ref | idle.rss MiB | 524 (515–533) | 237 (232–241) | -55% |
| ref | idle.pss MiB | 381 (373–391) | 198 (192–201) | -48% |
| ref | idle.rssPerRoot MiB | 524 (515–533) | 237 (232–241) | -55% |
| ref | idle.pssPerRoot MiB | 381 (373–391) | 198 (192–201) | -48% |
| ref | foreground peak.rss MiB | 134 (132–136) | 28 (27–28) | -79% |
| ref | foreground peak.pss MiB | 87 (85–90) | 21 (20–21) | -76% |
| ref | foreground peak.rssPerRoot MiB | 134 (132–136) | 28 (27–28) | -79% |
| ref | foreground peak.pssPerRoot MiB | 87 (85–90) | 21 (20–21) | -76% |
| ref | Stop +0s.rss MiB | 614 (585–640) | 287 (283–290) | -53% |
| ref | Stop +0s.pss MiB | 470 (440–495) | 248 (243–250) | -47% |
| ref | Stop +0s.rssPerRoot MiB | 614 (585–640) | 287 (283–290) | -53% |
| ref | Stop +0s.pssPerRoot MiB | 470 (440–495) | 248 (243–250) | -47% |
| ref | Stop +0s.observed children | 1 | 1 | +0% noise |
| ref | Stop +0s.boundary PSS MiB | 470 (440–495) | 248 (243–250) | -47% |
| ref | Stop +0s.boundary RSS MiB | 614 (585–640) | 287 (283–290) | -53% |
| ref | Stop +0s.store bytes | 6778880 (6406144–7524352) | 7546197 (7409664–7794688) | +11% noise |
| ref | Stop +0s.store WAL bytes | 6810392 (5759792–8787992) | 3333112 (2088872–5504352) | -51% |
| ref | Stop +0s.code bytes | 6908587 (6901760–6918144) | 7383723 (7376896–7393280) | +7% |
| ref | Stop +0s.code WAL bytes | 12085365 (9846832–13958592) | 1334912 (181312–2480272) | -89% |
| ref | Stop +0s.lint bytes | unknown | 49152 |  |
| ref | Stop +0s.lint WAL bytes | unknown | 0 |  |
| ref | wait.p95 ms | 12010 (11201–13499) | 10340 (10025–10964) | -14% |
| ref | session.pushRecovery.p50 ms | 1345 (1276–1455) | 1431 (1391–1485) | +6% noise |
| ref | clone.idle CPU % | 0.8 (0.7–0.9) | 1.4 (1.2–1.5) | +68% |
| ref | clone.session CPU s | 271 (249–294) | 245 (235–265) | -9% noise |
| ref | clone.session CPU s/root | 271 (249–294) | 245 (235–265) | -9% noise |
| ref | res.cpuPerEdit | 14 (13–15) | 13 (12–14) | -9% noise |
| ref | cmd.impact.s | 0.4 (0.3–0.5) | 0.1 (0.0–0.1) | -87% |
| ref | res.impact.rss | 134 (126–147) | unknown |  |
| ref | store.longWrites | 2 | 0 | -100% |
| ref | store.longWrite.maxMs | 313 (286–366) | 0 | -100% |
| ref | score | 77 (73–80) | 90 | +17% |
| size-l | hook.preToolUse.p50 | 97 (80–109) | 209 (197–219) | +117% |
| size-l | hook.preToolUse.p95 | 161 (113–188) | 354 (338–370) | +120% |
| size-l | hook.preToolUse.p99 | 243 (241–247) | 419 (391–463) | +72% |
| size-l | hook.preToolUse.max | 263 (255–280) | 435 (397–494) | +65% |
| size-l | hook.postToolBatch.p50 | 168 (126–192) | 609 (584–638) | +262% |
| size-l | hook.postToolBatch.p95 | 385 (341–409) | 1011 (973–1035) | +163% |
| size-l | hook.postToolBatch.p99 | 598 (366–1003) | 1051 (1027–1081) | +76% |
| size-l | hook.postToolBatch.max | 671 (373–1210) | 1062 (1044–1092) | +58% noise |
| size-l | hook.sessionStart.max | 242 (225–260) | 537 (507–584) | +121% |
| size-l | hook.stop.max | 370 (291–470) | 493 (460–555) | +33% noise |
| size-l | hook.overTimeout | 0 | 0 |  |
| size-l | cmd.status.p95 | 364 (277–439) | 203 (182–232) | -44% |
| size-l | cmd.statusJson.p95 | 338 (283–369) | 208 (192–228) | -38% |
| size-l | cmd.start.main | 594 (585–599) | 180 (153–196) | -70% |
| size-l | cmd.start.others.max | unknown | unknown |  |
| size-l | cmd.runAll.overhead | 1.3 | 1.4 (1.3–1.4) | +3% noise |
| size-l | cmd.runAll | 228 (220–236) | 234 (222–243) | +3% noise |
| size-l | cold.analysisSettle ms | 2392 (1376–2916) | 1371 (1307–1408) | -43% noise |
| size-l | session.pushFail.p50 | 1476 (1420–1506) | 1978 (1880–2053) | +34% |
| size-l | session.pushFail.missed | 0 | 0 |  |
| size-l | session.pushRecovery.missed | 0 | 0 |  |
| size-l | session.verdict.p50 | 2464 (2414–2494) | 3791 (3732–3891) | +54% |
| size-l | session.verdict.p95 | 6628 (5472–7213) | 7461 (6715–8373) | +13% noise |
| size-l | session.verdict.within60s | 100 | 100 | +0% noise |
| size-l | session.verdict.wrong | 0 | 0 |  |
| size-l | session.broad.verdict | 237 (209–271) | 223 (208–247) | -6% noise |
| size-l | notice.falseAlarm | 0 | 0 |  |
| size-l | notice.unnamed | 0 | 0 |  |
| size-l | notice.wrongTest | 0 | 0 |  |
| size-l | notice.wrongSession | 0 | 0 |  |
| size-l | cold.ready ms | 594 (585–599) | 181 (153–199) | -69% |
| size-l | cold.returned ms | 594 (585–599) | 181 (153–199) | -69% |
| size-l | cold.publication ms | 13284 (11211–14621) | 13494 (8209–19454) | +2% noise |
| size-l | cold.firstResult ms | 36275 (33455–37888) | 36595 (28491–42826) | +1% noise |
| size-l | cold.settled ms | 231186 (222325–239660) | 235975 (223398–244263) | +2% noise |
| size-l | cold.quiet ms | 233193 (224336–241664) | 237981 (225412–246264) | +2% noise |
| size-l | peak.rss MiB | 1185 (1170–1195) | 762 (761–764) | -36% |
| size-l | peak.pss MiB | 892 (882–906) | 535 (533–540) | -40% |
| size-l | peak.rssPerRoot MiB | 1185 (1170–1195) | 762 (761–764) | -36% |
| size-l | peak.pssPerRoot MiB | 892 (882–906) | 535 (533–540) | -40% |
| size-l | idle.rss MiB | 775 (700–834) | 374 (370–379) | -52% |
| size-l | idle.pss MiB | 632 (557–691) | 335 (331–339) | -47% |
| size-l | idle.rssPerRoot MiB | 775 (700–834) | 374 (370–379) | -52% |
| size-l | idle.pssPerRoot MiB | 632 (557–691) | 335 (331–339) | -47% |
| size-l | foreground peak.rss MiB | 265 (250–282) | 48 (47–49) | -82% |
| size-l | foreground peak.pss MiB | 218 (202–234) | 41 (40–41) | -81% |
| size-l | foreground peak.rssPerRoot MiB | 265 (250–282) | 48 (47–49) | -82% |
| size-l | foreground peak.pssPerRoot MiB | 218 (202–234) | 41 (40–41) | -81% |
| size-l | Stop +0s.rss MiB | 883 (853–922) | 464 (448–477) | -47% |
| size-l | Stop +0s.pss MiB | 738 (708–776) | 425 (409–437) | -42% |
| size-l | Stop +0s.rssPerRoot MiB | 883 (853–922) | 464 (448–477) | -47% |
| size-l | Stop +0s.pssPerRoot MiB | 738 (708–776) | 425 (409–437) | -42% |
| size-l | Stop +0s.observed children | 1 | 1 | +0% noise |
| size-l | Stop +0s.boundary PSS MiB | 738 (708–776) | 425 (409–437) | -42% |
| size-l | Stop +0s.boundary RSS MiB | 883 (853–922) | 464 (448–477) | -47% |
| size-l | Stop +0s.store bytes | 24824491 (24555520–25358336) | 26269013 (26243072–26300416) | +6% |
| size-l | Stop +0s.store WAL bytes | 7464099 (7345992–7535512) | 3753352 (16512–5759792) | -50% |
| size-l | Stop +0s.code bytes | 27243861 (27226112–27258880) | 28194133 (28184576–28209152) | +3% |
| size-l | Stop +0s.code WAL bytes | 27778445 (25539912–31485072) | 4015648 (0–6155312) | -86% |
| size-l | Stop +0s.lint bytes | unknown | 49152 |  |
| size-l | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-l | wait.p95 ms | 29855 (26045–34220) | 28223 (26746–29907) | -5% noise |
| size-l | session.pushRecovery.p50 ms | 1428 (1358–1494) | 2099 (1995–2206) | +47% |
| size-l | clone.idle CPU % | 0.6 (0.4–0.8) | 1.2 (1.1–1.4) | +93% |
| size-l | clone.session CPU s | 757 (683–831) | 756 (727–797) | -0% noise |
| size-l | clone.session CPU s/root | 757 (683–831) | 756 (727–797) | -0% noise |
| size-l | res.cpuPerEdit | 40 (36–44) | 40 (38–42) | -0% noise |
| size-l | cmd.impact.s | 1.1 (0.9–1.4) | 0.2 | -79% |
| size-l | res.impact.rss | 228 (220–235) | 25 (18–31) | -89% |
| size-l | store.longWrites | 17 | 1.3 (1–2) | -92% |
| size-l | store.longWrite.maxMs | 1867 (1485–2060) | 294 (263–347) | -84% |
| size-l | score | 66 (66–68) | 74 | +11% |

## Diagnostics (not compared)

- ref@ts-96a927d469c1-r1: {"lockFailures":0,"storeExecutionMs":1999,"hookWriteWait":{"seen":true,"taken":51,"p95MaxMs":21,"maxMs":21,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-96a927d469c1-r1: {"windows":{"stop+0":{"main":{"commits":248,"committedChanges":449748,"busyAttempts":0,"busyUs":0,"waitUs":55093,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":271,"committedChanges":28473,"busyAttempts":0,"busyUs":0,"waitUs":65146,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":14,"committedChanges":6499,"busyAttempts":0,"busyUs":0,"waitUs":1906,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":573773,"waitUs":141789,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":142528}
- ref@rust-96a927d469c1-r2: {"windows":{"stop+0":{"main":{"commits":250,"committedChanges":448802,"busyAttempts":0,"busyUs":0,"waitUs":36155,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":283,"committedChanges":34972,"busyAttempts":0,"busyUs":0,"waitUs":52193,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":572827,"waitUs":112175,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":182207}
- ref@ts-96a927d469c1-r2: {"lockFailures":0,"storeExecutionMs":2756,"hookWriteWait":{"seen":true,"taken":52,"p95MaxMs":16,"maxMs":16,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@ts-96a927d469c1-r3: {"lockFailures":0,"storeExecutionMs":1748,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":23,"maxMs":23,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-96a927d469c1-r3: {"windows":{"stop+0":{"main":{"commits":251,"committedChanges":471292,"busyAttempts":0,"busyUs":0,"waitUs":46407,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":278,"committedChanges":31178,"busyAttempts":0,"busyUs":0,"waitUs":101271,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":5,"committedChanges":3794,"busyAttempts":0,"busyUs":0,"waitUs":83,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":595317,"waitUs":284589,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":134206}
- size-l@rust-96a927d469c1-r1: {"windows":{"stop+0":{"main":{"commits":302,"committedChanges":1061225,"busyAttempts":0,"busyUs":0,"waitUs":457217,"checkpointBusy":2,"holdsOver250ms":1,"writeHoldsOver250ms":1},"code":{"commits":449,"committedChanges":125736,"busyAttempts":0,"busyUs":0,"waitUs":112453,"checkpointBusy":6,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":9,"committedChanges":1543017,"waitUs":722971,"holdsOver250ms":1,"recentHolds":{"main":[{"kind":"edit","root":"c70be63570e15b14","mode":"immediate","holdUs":272507,"changes":0,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":272507}
- size-l@ts-96a927d469c1-r1: {"lockFailures":0,"storeExecutionMs":6152,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":33,"maxMs":33,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-l@ts-96a927d469c1-r2: {"lockFailures":0,"storeExecutionMs":7271,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":2170,"maxMs":2170,"longWaitsMs":[2170]},"sqliteBusyUs":null}
- size-l@rust-96a927d469c1-r2: {"windows":{"stop+0":{"main":{"commits":299,"committedChanges":1061223,"busyAttempts":0,"busyUs":0,"waitUs":161969,"checkpointBusy":3,"holdsOver250ms":2,"writeHoldsOver250ms":2},"code":{"commits":450,"committedChanges":125740,"busyAttempts":0,"busyUs":0,"waitUs":133464,"checkpointBusy":11,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":16,"committedChanges":1543019,"waitUs":543783,"holdsOver250ms":2,"recentHolds":{"main":[{"kind":"reconcile","root":"c70be63570e15b14","mode":"immediate","holdUs":278367,"changes":16003,"rollback":false},{"kind":"results","root":"c70be63570e15b14","mode":"immediate","holdUs":347254,"changes":6401,"rollback":false}],"code":[],"lint":[]},"maxHoldUs":347254}
- size-l@rust-96a927d469c1-r3: {"windows":{"stop+0":{"main":{"commits":307,"committedChanges":1150100,"busyAttempts":0,"busyUs":0,"waitUs":769481,"checkpointBusy":3,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":448,"committedChanges":125732,"busyAttempts":0,"busyUs":0,"waitUs":146904,"checkpointBusy":11,"holdsOver250ms":1,"writeHoldsOver250ms":1},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":14,"committedChanges":1631888,"waitUs":1147032,"holdsOver250ms":1,"recentHolds":{"main":[],"code":[{"kind":"reconcile","root":"c70be63570e15b14","mode":"immediate","holdUs":263286,"changes":3837,"rollback":false}],"lint":[]},"maxHoldUs":263286}
- size-l@ts-96a927d469c1-r3: {"lockFailures":0,"storeExecutionMs":6621,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":44,"maxMs":44,"longWaitsMs":[]},"sqliteBusyUs":null}
