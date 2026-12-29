# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-934b8358993f · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1637/1642/1670. Installed: {"p100":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

- size-s@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 143 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 169 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.43 x (healthy ≤ 1.30 x)
- size-s@rust-934b8358993f-r1 outside healthy limits: hook.postToolBatch.p95 105 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.40 x (healthy ≤ 1.30 x)
- size-s@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 116 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 109 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.39 x (healthy ≤ 1.30 x)
- wt-3@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 258 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 300 ms (healthy ≤ 80 ms); cmd.status.p95 378 ms (healthy ≤ 300 ms); cmd.statusJson.p95 314 ms (healthy ≤ 300 ms); session.broad.verdict 207 s (healthy ≤ 180 s); store.longWrites 9 (healthy ≤ 0)
- wt-3@rust-934b8358993f-r1 outside healthy limits: hook.preToolUse.p95 215 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 338 ms (healthy ≤ 80 ms); session.verdict.p95 10239 ms (healthy ≤ 10000 ms); session.broad.verdict 233 s (healthy ≤ 180 s)
- wt-3@rust-934b8358993f-r2 outside healthy limits: hook.preToolUse.p95 168 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 316 ms (healthy ≤ 80 ms); session.broad.verdict 190 s (healthy ≤ 180 s)
- wt-3@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 194 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 276 ms (healthy ≤ 80 ms); cmd.status.p95 422 ms (healthy ≤ 300 ms); cmd.statusJson.p95 355 ms (healthy ≤ 300 ms); session.broad.verdict 189 s (healthy ≤ 180 s); store.longWrites 8 (healthy ≤ 0)
- load-50@ts-ace84ed8f3eb-r1 outside healthy limits: hook.preToolUse.p95 260 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 411 ms (healthy ≤ 80 ms); cmd.statusJson.p95 356 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.73 x (healthy ≤ 1.30 x); session.broad.verdict 201 s (healthy ≤ 180 s); store.longWrites 5 (healthy ≤ 0)
- load-50@rust-934b8358993f-r1 outside healthy limits: hook.preToolUse.p95 126 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 150 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.50 x (healthy ≤ 1.30 x)
- load-50@rust-934b8358993f-r2 outside healthy limits: hook.preToolUse.p95 130 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 129 ms (healthy ≤ 80 ms); cmd.runAll.overhead 1.48 x (healthy ≤ 1.30 x)
- load-50@ts-ace84ed8f3eb-r2 outside healthy limits: hook.preToolUse.p95 161 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 248 ms (healthy ≤ 80 ms); cmd.statusJson.p95 306 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.58 x (healthy ≤ 1.30 x); store.longWrites 2 (healthy ≤ 0)
- load-100@ts-ace84ed8f3eb-r1: wt0: wrong or late broad 23; stale or missing result 2837d3f4ddeb1cbe/m2 revision 19; Error: stale or missing result 2837d3f4ddeb1cbe/m2 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:102:16)
    at measure (file:///home/user/bench/paired-cell.mjs:196:9)
    at runNextTicks (node:internal/process/task_queues:65:5); wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- load-100@rust-934b8358993f-r1: wt0: wrong or late broad 23; stale or missing result 2837d3f4ddeb1cbe/m3 revision 19; Error: stale or missing result 2837d3f4ddeb1cbe/m3 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:102:16)
    at measure (file:///home/user/bench/paired-cell.mjs:196:9)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5); wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- load-100@rust-934b8358993f-r2: wt0: wrong or late broad 23; stale or missing result 2837d3f4ddeb1cbe/m1 revision 19; Error: stale or missing result 2837d3f4ddeb1cbe/m3 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:102:16)
    at measure (file:///home/user/bench/paired-cell.mjs:196:9)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5); wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- load-100@ts-ace84ed8f3eb-r2: wt0: wrong or late broad 23; stale or missing result 2837d3f4ddeb1cbe/m0 revision 19; Error: stale or missing result 2837d3f4ddeb1cbe/m0 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:102:16)
    at measure (file:///home/user/bench/paired-cell.mjs:196:9)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5); wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-934b8358993f | Δ% |
|---|---|---:|---:|---:|
| size-s | hook.preToolUse.p50 | 89 (71–108) | 28 (25–31) | -69% |
| size-s | hook.preToolUse.p95 | 130 (116–143) | 43 (42–44) | -67% |
| size-s | hook.preToolUse.p99 | 134 (117–152) | 49 (48–49) | -64% |
| size-s | hook.preToolUse.max | 136 (117–154) | 50 | -63% |
| size-s | hook.postToolBatch.p50 | 104 (83–124) | 36 (31–41) | -65% |
| size-s | hook.postToolBatch.p95 | 139 (109–169) | 83 (61–105) | -40% |
| size-s | hook.postToolBatch.p99 | 142 (112–171) | 94 (74–114) | -34% noise |
| size-s | hook.postToolBatch.max | 142 (113–171) | 96 (77–116) | -32% noise |
| size-s | hook.sessionStart.max | 148 (137–159) | 111 (97–126) | -25% |
| size-s | hook.stop.max | 150 (101–199) | 80 (75–85) | -46% |
| size-s | hook.overTimeout | 0 | 0 |  |
| size-s | cmd.status.p95 | 201 (176–226) | 41 (35–47) | -80% |
| size-s | cmd.statusJson.p95 | 199 (166–232) | 33 (28–37) | -84% |
| size-s | cmd.start.main | 745 (656–833) | 150 (142–158) | -80% |
| size-s | cmd.start.others.max | unknown | unknown |  |
| size-s | cmd.runAll.overhead | 1.4 | 1.3 (1.2–1.4) | -6% noise |
| size-s | cmd.runAll | 14 (13–16) | 13 (13–14) | -7% noise |
| size-s | cold.analysisSettle ms | 1373 (1349–1397) | 1075 (1075–1076) | -22% |
| size-s | session.pushFail.p50 | 1216 (1168–1264) | 1107 (1092–1121) | -9% |
| size-s | session.pushFail.missed | 0 | 0 |  |
| size-s | session.pushRecovery.missed | 0 | 0 |  |
| size-s | session.verdict.p50 | 1307 (1007–1607) | 670 (617–723) | -49% |
| size-s | session.verdict.p95 | 2739 (2706–2772) | 2453 (2099–2808) | -10% noise |
| size-s | session.verdict.within60s | 100 | 100 | +0% noise |
| size-s | session.verdict.wrong | 0 | 0 |  |
| size-s | session.broad.verdict | 12 (11–14) | 12 (11–13) | -2% noise |
| size-s | notice.falseAlarm | 0 | 0 |  |
| size-s | notice.unnamed | 0 | 0 |  |
| size-s | notice.wrongTest | 0 | 0 |  |
| size-s | notice.wrongSession | 0 | 0 |  |
| size-s | cold.ready ms | 745 (656–834) | 150 (142–158) | -80% |
| size-s | cold.returned ms | 745 (656–834) | 150 (142–158) | -80% |
| size-s | cold.publication ms | 2831 (2412–3250) | 1406 (1404–1407) | -50% |
| size-s | cold.firstResult ms | 14799 (13845–15753) | 13550 (12835–14265) | -8% noise |
| size-s | cold.settled ms | 16605 (15101–18110) | 14677 (13945–15408) | -12% noise |
| size-s | cold.quiet ms | 18606 (17101–20112) | 16677 (15947–17406) | -10% noise |
| size-s | peak.rss MiB | 818 (812–823) | 740 (734–745) | -10% |
| size-s | peak.pss MiB | 458 (452–463) | 395 (391–399) | -14% |
| size-s | peak.rssPerRoot MiB | 818 (812–823) | 740 (734–745) | -10% |
| size-s | peak.pssPerRoot MiB | 458 (452–463) | 395 (391–399) | -14% |
| size-s | idle.rss MiB | 452 (452–453) | 216 (213–219) | -52% |
| size-s | idle.pss MiB | 310 (309–311) | 177 (174–179) | -43% |
| size-s | idle.rssPerRoot MiB | 452 (452–453) | 216 (213–219) | -52% |
| size-s | idle.pssPerRoot MiB | 310 (309–311) | 177 (174–179) | -43% |
| size-s | foreground peak.rss MiB | 95 (93–97) | 20 (20–21) | -79% |
| size-s | foreground peak.pss MiB | 58 (57–59) | 13 | -78% |
| size-s | foreground peak.rssPerRoot MiB | 95 (93–97) | 20 (20–21) | -79% |
| size-s | foreground peak.pssPerRoot MiB | 58 (57–59) | 13 | -78% |
| size-s | Stop +0s.rss MiB | 469 (462–476) | 313 (311–315) | -33% |
| size-s | Stop +0s.pss MiB | 326 (319–334) | 234 | -28% |
| size-s | Stop +0s.rssPerRoot MiB | 469 (462–476) | 313 (311–315) | -33% |
| size-s | Stop +0s.pssPerRoot MiB | 326 (319–334) | 234 | -28% |
| size-s | Stop +0s.observed children | 1 | 2 | +100% |
| size-s | Stop +0s.boundary PSS MiB | 326 (319–334) | 234 | -28% |
| size-s | Stop +0s.boundary RSS MiB | 469 (462–476) | 313 (311–315) | -33% |
| size-s | Stop +0s.store bytes | 1392640 (1384448–1400832) | 1480704 (1478656–1482752) | +6% |
| size-s | Stop +0s.store WAL bytes | 4853392 (4404312–5302472) | 933212 (927032–939392) | -81% |
| size-s | Stop +0s.code bytes | 1433600 (1429504–1437696) | 1593344 | +11% |
| size-s | Stop +0s.code WAL bytes | 4435212 (4433152–4437272) | 45352 | -99% |
| size-s | Stop +0s.lint bytes | unknown | 49152 |  |
| size-s | Stop +0s.lint WAL bytes | unknown | 0 |  |
| size-s | wait.p95 ms | 4367 (4191–4543) | 4253 (3618–4887) | -3% noise |
| size-s | session.pushRecovery.p50 ms | 1222 (1175–1269) | 1098 (1078–1118) | -10% |
| size-s | clone.idle CPU % | 1.0 (0.9–1.1) | 1.5 (1.4–1.6) | +51% |
| size-s | clone.session CPU s | 60 (53–67) | 68 (63–73) | +13% noise |
| size-s | clone.session CPU s/root | 60 (53–67) | 68 (63–73) | +13% noise |
| size-s | res.cpuPerEdit | 3.2 (2.8–3.6) | 3.6 (3.3–3.9) | +13% noise |
| size-s | cmd.impact.s | 0.3 (0.2–0.3) | 0.0 | -92% |
| size-s | res.impact.rss | 88 (80–95) | unknown |  |
| size-s | store.longWrites | 0 | 0 |  |
| size-s | store.longWrite.maxMs | 0 | 0 |  |
| size-s | score | 93 | 98 (95–100) | +5% |
| wt-3 | hook.preToolUse.p50 | 114 (113–115) | 36 (33–39) | -68% |
| wt-3 | hook.preToolUse.p95 | 226 (194–258) | 192 (168–215) | -15% noise |
| wt-3 | hook.preToolUse.p99 | 250 (202–298) | 294 (248–339) | +18% noise |
| wt-3 | hook.preToolUse.max | 251 (203–299) | 314 (268–359) | +25% noise |
| wt-3 | hook.postToolBatch.p50 | 166 (160–173) | 53 (46–61) | -68% |
| wt-3 | hook.postToolBatch.p95 | 288 (276–300) | 327 (316–338) | +14% |
| wt-3 | hook.postToolBatch.p99 | 351 (315–386) | 458 (405–511) | +31% |
| wt-3 | hook.postToolBatch.max | 502 (364–640) | 619 (452–786) | +23% noise |
| wt-3 | hook.sessionStart.max | 279 (214–344) | 280 (246–315) | +0% noise |
| wt-3 | hook.stop.max | 267 (232–302) | 257 (235–280) | -4% noise |
| wt-3 | hook.overTimeout | 0 | 0 |  |
| wt-3 | cmd.status.p95 | 400 (378–422) | 81 (62–100) | -80% |
| wt-3 | cmd.statusJson.p95 | 335 (314–355) | 76 (70–81) | -77% |
| wt-3 | cmd.start.main | 720 (537–903) | 225 (210–240) | -69% |
| wt-3 | cmd.start.others.max | 570 (466–674) | 220 (206–234) | -61% |
| wt-3 | cmd.runAll.overhead | unknown | unknown |  |
| wt-3 | cmd.runAll | 76 (56–95) | 84 (82–86) | +11% noise |
| wt-3 | cold.analysisSettle ms | 1505 (1490–1521) | 1150 (1143–1157) | -24% |
| wt-3 | session.pushFail.p50 | 1412 (1383–1441) | 2239 (2166–2311) | +59% |
| wt-3 | session.pushFail.missed | 0 | 0 |  |
| wt-3 | session.pushRecovery.missed | 0 | 0 |  |
| wt-3 | session.verdict.p50 | 1819 (1814–1824) | 1362 (1236–1488) | -25% |
| wt-3 | session.verdict.p95 | 7670 (7478–7862) | 8509 (6778–10239) | +11% noise |
| wt-3 | session.verdict.within60s | 100 | 100 | +0% noise |
| wt-3 | session.verdict.wrong | 0 | 0 |  |
| wt-3 | session.broad.verdict | 198 (189–207) | 211 (190–233) | +7% noise |
| wt-3 | notice.falseAlarm | 0 | 0 |  |
| wt-3 | notice.unnamed | 0 | 0 |  |
| wt-3 | notice.wrongTest | 0 | 0 |  |
| wt-3 | notice.wrongSession | 0 | 0 |  |
| wt-3 | cold.ready ms | 720 (538–903) | 227 (213–241) | -68% |
| wt-3 | cold.returned ms | 720 (538–903) | 227 (213–241) | -68% |
| wt-3 | cold.publication ms | 6360 (3802–8918) | 3643 (3230–4055) | -43% noise |
| wt-3 | cold.firstResult ms | 33581 (23441–43720) | 34499 (34084–34914) | +3% noise |
| wt-3 | cold.settled ms | 77795 (57753–97837) | 85382 (83824–86939) | +10% noise |
| wt-3 | cold.quiet ms | 80801 (59763–101839) | 88383 (85825–90941) | +9% noise |
| wt-3 | warm.ready ms | 570 (466–674) | 220 (206–235) | -61% |
| wt-3 | warm.returned ms | 570 (466–674) | 220 (206–235) | -61% |
| wt-3 | warm.publication ms | 2795 (2448–3141) | 5493 (5321–5665) | +97% |
| wt-3 | warm.firstResult ms | 2795 (2448–3141) | 5493 (5321–5665) | +97% |
| wt-3 | warm.settled ms | 4882 (4569–5196) | 7505 (7388–7622) | +54% |
| wt-3 | warm.quiet ms | 9379 (8997–9762) | 10651 (9737–11564) | +14% noise |
| wt-3 | peak.rss MiB | 1930 (1928–1932) | 1559 (1499–1618) | -19% |
| wt-3 | peak.pss MiB | 1254 (1244–1263) | 871 (844–898) | -30% |
| wt-3 | peak.rssPerRoot MiB | 643 (643–644) | 520 (500–539) | -19% |
| wt-3 | peak.pssPerRoot MiB | 418 (415–421) | 290 (281–299) | -30% |
| wt-3 | idle.rss MiB | 1458 (1424–1493) | 652 (649–655) | -55% |
| wt-3 | idle.pss MiB | 1094 (1059–1128) | 512 (509–516) | -53% |
| wt-3 | idle.rssPerRoot MiB | 486 (475–498) | 217 (216–218) | -55% |
| wt-3 | idle.pssPerRoot MiB | 365 (353–376) | 171 (170–172) | -53% |
| wt-3 | foreground peak.rss MiB | 415 (404–425) | 67 (66–67) | -84% |
| wt-3 | foreground peak.pss MiB | 262 (252–272) | 28 (28–29) | -89% |
| wt-3 | foreground peak.rssPerRoot MiB | 415 (404–425) | 67 (66–67) | -84% |
| wt-3 | foreground peak.pssPerRoot MiB | 262 (252–272) | 28 (28–29) | -89% |
| wt-3 | Stop +0s.rss MiB | 1438 (1396–1481) | 742 (701–784) | -48% |
| wt-3 | Stop +0s.pss MiB | 1042 (1016–1069) | 572 (553–592) | -45% |
| wt-3 | Stop +0s.rssPerRoot MiB | 479 (465–494) | 247 (234–261) | -48% |
| wt-3 | Stop +0s.pssPerRoot MiB | 347 (339–356) | 191 (184–197) | -45% |
| wt-3 | Stop +0s.observed children | 3 | 3.5 (3–4) | +17% noise |
| wt-3 | Stop +0s.boundary PSS MiB | 1042 (1016–1069) | 573 (553–593) | -45% |
| wt-3 | Stop +0s.boundary RSS MiB | 1438 (1396–1481) | 743 (701–785) | -48% |
| wt-3 | Stop +0s.store bytes | 16914432 (16723968–17104896) | 17416192 (17412096–17420288) | +3% |
| wt-3 | Stop +0s.store WAL bytes | 7247112 (5364272–9129952) | 2791332 (2772792–2809872) | -61% |
| wt-3 | Stop +0s.code bytes | 12605440 (12582912–12627968) | 13023232 (13017088–13029376) | +3% |
| wt-3 | Stop +0s.code WAL bytes | 14205792 (13797912–14613672) | 716912 (181312–1252512) | -95% |
| wt-3 | Stop +0s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +120s.rss MiB | 1193 (1186–1199) | 518 (514–521) | -57% |
| wt-3 | Stop +120s.pss MiB | 856 (846–866) | 412 (409–415) | -52% |
| wt-3 | Stop +120s.rssPerRoot MiB | 398 (395–400) | 173 (171–174) | -57% |
| wt-3 | Stop +120s.pssPerRoot MiB | 285 (282–289) | 137 (136–138) | -52% |
| wt-3 | Stop +120s.observed children | 3 | 4 | +33% |
| wt-3 | Stop +120s.boundary PSS MiB | 511 (497–525) | 242 (241–242) | -53% |
| wt-3 | Stop +120s.boundary RSS MiB | 727 (713–741) | 286 (286–287) | -61% |
| wt-3 | Stop +120s.store bytes | 17092608 (17080320–17104896) | 17780736 (17764352–17797120) | +4% |
| wt-3 | Stop +120s.store WAL bytes | 214272 (168952–259592) | 0 | -100% |
| wt-3 | Stop +120s.code bytes | 12638208 (12627968–12648448) | 13023232 (13017088–13029376) | +3% |
| wt-3 | Stop +120s.code WAL bytes | 14205792 (13797912–14613672) | 0 | -100% |
| wt-3 | Stop +120s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +120s.lint WAL bytes | unknown | 0 |  |
| wt-3 | Stop +420s.rss MiB | 729 (713–744) | 96 (94–97) | -87% |
| wt-3 | Stop +420s.pss MiB | 513 (497–528) | 93 (92–95) | -82% |
| wt-3 | Stop +420s.rssPerRoot MiB | 243 (238–248) | 32 (31–32) | -87% |
| wt-3 | Stop +420s.pssPerRoot MiB | 171 (166–176) | 31 (31–32) | -82% |
| wt-3 | Stop +420s.observed children | 0 | 4.5 (2–7) |  |
| wt-3 | Stop +420s.boundary PSS MiB | 511 (496–527) | 93 (92–94) | -82% |
| wt-3 | Stop +420s.boundary RSS MiB | 727 (712–743) | 95 (94–97) | -87% |
| wt-3 | Stop +420s.store bytes | 17092608 (17080320–17104896) | 17780736 (17764352–17797120) | +4% |
| wt-3 | Stop +420s.store WAL bytes | 214272 (168952–259592) | 0 | -100% |
| wt-3 | Stop +420s.code bytes | 12638208 (12627968–12648448) | 13023232 (13017088–13029376) | +3% |
| wt-3 | Stop +420s.code WAL bytes | 14205792 (13797912–14613672) | 0 | -100% |
| wt-3 | Stop +420s.lint bytes | unknown | 49152 |  |
| wt-3 | Stop +420s.lint WAL bytes | unknown | 0 |  |
| wt-3 | wait.p95 ms | 38729 (36277–41182) | 37282 (33013–41551) | -4% noise |
| wt-3 | session.pushRecovery.p50 ms | 1403 (1399–1407) | 1672 (1136–2209) | +19% noise |
| wt-3 | clone.idle CPU % | 3.6 (3.0–4.2) | 3.6 (3.4–3.8) | +0% noise |
| wt-3 | clone.session CPU s | 801 (777–826) | 920 (842–998) | +15% |
| wt-3 | clone.session CPU s/root | 267 (259–275) | 307 (281–333) | +15% |
| wt-3 | res.cpuPerEdit | 14 | 16 (15–18) | +15% |
| wt-3 | cmd.impact.s | 0.5 (0.5–0.6) | 0.1 | -82% |
| wt-3 | res.impact.rss | 130 (130–131) | unknown |  |
| wt-3 | store.longWrites | 8.5 (8–9) | 0 | -100% |
| wt-3 | store.longWrite.maxMs | 508 (505–511) | 0 | -100% |
| wt-3 | score | 64 (63–66) | 88 (86–91) | +37% |
| load-50 | hook.preToolUse.p50 | 111 (94–128) | 37 (34–39) | -67% |
| load-50 | hook.preToolUse.p95 | 211 (161–260) | 128 (126–130) | -39% |
| load-50 | hook.preToolUse.p99 | 233 (192–274) | 169 (169–170) | -27% |
| load-50 | hook.preToolUse.max | 239 (200–278) | 180 (179–181) | -25% |
| load-50 | hook.postToolBatch.p50 | 165 (144–187) | 48 (39–57) | -71% |
| load-50 | hook.postToolBatch.p95 | 330 (248–411) | 140 (129–150) | -58% |
| load-50 | hook.postToolBatch.p99 | 372 (259–486) | 184 (176–192) | -51% |
| load-50 | hook.postToolBatch.max | 383 (261–504) | 201 (186–217) | -47% |
| load-50 | hook.sessionStart.max | 168 (109–227) | 257 (221–293) | +53% noise |
| load-50 | hook.stop.max | 301 (265–338) | 237 (171–303) | -21% noise |
| load-50 | hook.overTimeout | 0 | 0 |  |
| load-50 | cmd.status.p95 | 285 (284–285) | 76 (68–84) | -73% |
| load-50 | cmd.statusJson.p95 | 331 (306–356) | 69 (62–76) | -79% |
| load-50 | cmd.start.main | 747 (618–877) | 156 (153–160) | -79% |
| load-50 | cmd.start.others.max | unknown | unknown |  |
| load-50 | cmd.runAll.overhead | 1.7 (1.6–1.7) | 1.5 | -10% |
| load-50 | cmd.runAll | 91 (82–100) | 101 (101–102) | +11% |
| load-50 | cold.analysisSettle ms | 1615 (1426–1804) | 1131 (1118–1144) | -30% |
| load-50 | session.pushFail.p50 | 1730 (1317–2144) | 1946 (1686–2207) | +12% noise |
| load-50 | session.pushFail.missed | 0 | 0 |  |
| load-50 | session.pushRecovery.missed | 0 | 0 |  |
| load-50 | session.verdict.p50 | 2295 (2258–2331) | 1741 (1719–1763) | -24% |
| load-50 | session.verdict.p95 | 7906 (6812–9000) | 8287 (8200–8375) | +5% noise |
| load-50 | session.verdict.within60s | 100 | 100 | +0% noise |
| load-50 | session.verdict.wrong | 0 | 0 |  |
| load-50 | session.broad.verdict | 189 (176–201) | 136 (131–140) | -28% |
| load-50 | notice.falseAlarm | 0 | 0 |  |
| load-50 | notice.unnamed | 0 | 0 |  |
| load-50 | notice.wrongTest | 0 | 0 |  |
| load-50 | notice.wrongSession | 0 | 0 |  |
| load-50 | cold.ready ms | 748 (618–877) | 158 (153–162) | -79% |
| load-50 | cold.returned ms | 748 (618–877) | 158 (153–162) | -79% |
| load-50 | cold.publication ms | 6026 (5207–6845) | 3928 (3227–4628) | -35% |
| load-50 | cold.firstResult ms | 40450 (37275–43625) | 43294 (41956–44631) | +7% noise |
| load-50 | cold.settled ms | 93511 (84384–102638) | 102788 (102196–103381) | +10% noise |
| load-50 | cold.quiet ms | 95517 (86385–104648) | 105789 (104201–107378) | +11% noise |
| load-50 | peak.rss MiB | 945 (930–959) | 799 (795–803) | -15% |
| load-50 | peak.pss MiB | 591 (584–598) | 453 (452–454) | -23% |
| load-50 | peak.rssPerRoot MiB | 945 (930–959) | 799 (795–803) | -15% |
| load-50 | peak.pssPerRoot MiB | 591 (584–598) | 453 (452–454) | -23% |
| load-50 | idle.rss MiB | 532 (508–555) | 302 (272–333) | -43% |
| load-50 | idle.pss MiB | 388 (364–412) | 262 (231–293) | -32% |
| load-50 | idle.rssPerRoot MiB | 532 (508–555) | 302 (272–333) | -43% |
| load-50 | idle.pssPerRoot MiB | 388 (364–412) | 262 (231–293) | -32% |
| load-50 | foreground peak.rss MiB | 140 (139–141) | 23 (23–24) | -83% |
| load-50 | foreground peak.pss MiB | 93 (92–94) | 15 | -84% |
| load-50 | foreground peak.rssPerRoot MiB | 140 (139–141) | 23 (23–24) | -83% |
| load-50 | foreground peak.pssPerRoot MiB | 93 (92–94) | 15 | -84% |
| load-50 | Stop +0s.rss MiB | 585 (562–609) | 289 | -51% |
| load-50 | Stop +0s.pss MiB | 440 (418–463) | 248 (248–249) | -44% |
| load-50 | Stop +0s.rssPerRoot MiB | 585 (562–609) | 289 | -51% |
| load-50 | Stop +0s.pssPerRoot MiB | 440 (418–463) | 248 (248–249) | -44% |
| load-50 | Stop +0s.observed children | 1 | 1 | +0% noise |
| load-50 | Stop +0s.boundary PSS MiB | 440 (418–463) | 248 (248–249) | -44% |
| load-50 | Stop +0s.boundary RSS MiB | 585 (562–609) | 289 | -51% |
| load-50 | Stop +0s.store bytes | 7116800 (7081984–7151616) | 7378944 (7376896–7380992) | +4% |
| load-50 | Stop +0s.store WAL bytes | 5442552 (4280712–6604392) | 2702752 (2686272–2719232) | -50% |
| load-50 | Stop +0s.code bytes | 6897664 | 7323648 (7319552–7327744) | +6% |
| load-50 | Stop +0s.code WAL bytes | 13587792 (12916232–14259352) | 626272 (181312–1071232) | -95% |
| load-50 | Stop +0s.lint bytes | unknown | 49152 |  |
| load-50 | Stop +0s.lint WAL bytes | unknown | 0 |  |
| load-50 | wait.p95 ms | 25934 (23616–28252) | 21335 (20641–22030) | -18% |
| load-50 | session.pushRecovery.p50 ms | 1367 (1290–1445) | 1406 (1154–1657) | +3% noise |
| load-50 | clone.idle CPU % | 0.8 (0.6–1.0) | 0.9 (0.7–1.0) | +10% noise |
| load-50 | clone.session CPU s | 284 (262–306) | 267 (261–274) | -6% noise |
| load-50 | clone.session CPU s/root | 284 (262–306) | 267 (261–274) | -6% noise |
| load-50 | res.cpuPerEdit | 15 (14–16) | 14 | -6% noise |
| load-50 | cmd.impact.s | 0.5 (0.5–0.6) | 0.1 | -88% |
| load-50 | res.impact.rss | 135 (132–138) | unknown |  |
| load-50 | store.longWrites | 3.5 (2–5) | 0 | -100% |
| load-50 | store.longWrite.maxMs | 430 (361–498) | 0 | -100% |
| load-50 | score | 70 (63–78) | 93 | +32% |

## Diagnostics (not compared)

- size-s@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":817,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":14,"maxMs":14,"longWaitsMs":[]},"sqliteBusyUs":null}
- size-s@rust-934b8358993f-r1: {"windows":{"stop+0":{"main":{"commits":166,"committedChanges":20059,"busyAttempts":0,"busyUs":0,"waitUs":56781,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":143,"committedChanges":1650,"busyAttempts":0,"busyUs":0,"waitUs":36964,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":1,"committedChanges":44,"busyAttempts":0,"busyUs":0,"waitUs":103,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":14,"committedChanges":5868,"busyAttempts":0,"busyUs":0,"waitUs":2101,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":1,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":344,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":45485,"waitUs":114430,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":76602}
- size-s@rust-934b8358993f-r2: {"windows":{"stop+0":{"main":{"commits":166,"committedChanges":20059,"busyAttempts":0,"busyUs":0,"waitUs":50851,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":143,"committedChanges":1642,"busyAttempts":0,"busyUs":0,"waitUs":26911,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":13,"committedChanges":5882,"busyAttempts":0,"busyUs":0,"waitUs":767,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":0,"committedChanges":45447,"waitUs":108663,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":40261}
- size-s@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":388,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":1,"maxMs":1,"longWaitsMs":[]},"sqliteBusyUs":null}
- wt-3@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":6532,"hookWriteWait":{"seen":true,"taken":158,"p95MaxMs":290,"maxMs":290,"longWaitsMs":[290]},"sqliteBusyUs":null}
- wt-3@rust-934b8358993f-r1: {"windows":{"stop+0":{"main":{"commits":724,"committedChanges":428408,"busyAttempts":0,"busyUs":0,"waitUs":660429,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1137,"committedChanges":96524,"busyAttempts":0,"busyUs":0,"waitUs":1013550,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":1480,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":18,"committedChanges":6962,"busyAttempts":0,"busyUs":0,"waitUs":12955,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":4771,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":758010,"waitUs":3088312,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":230650}
- wt-3@rust-934b8358993f-r2: {"windows":{"stop+0":{"main":{"commits":706,"committedChanges":431306,"busyAttempts":0,"busyUs":0,"waitUs":307553,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":1162,"committedChanges":97807,"busyAttempts":0,"busyUs":0,"waitUs":621712,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+120":{"main":{"commits":12,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":806,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":13,"committedChanges":5786,"busyAttempts":0,"busyUs":0,"waitUs":3006,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"stop+420":{"main":{"commits":30,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":17454,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":3,"committedChanges":761040,"waitUs":1988892,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":245257}
- wt-3@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":7293,"hookWriteWait":{"seen":true,"taken":157,"p95MaxMs":51,"maxMs":99,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@ts-ace84ed8f3eb-r1: {"lockFailures":0,"storeExecutionMs":3109,"hookWriteWait":{"seen":true,"taken":52,"p95MaxMs":22,"maxMs":22,"longWaitsMs":[]},"sqliteBusyUs":null}
- load-50@rust-934b8358993f-r1: {"windows":{"stop+0":{"main":{"commits":245,"committedChanges":96727,"busyAttempts":0,"busyUs":0,"waitUs":108148,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":288,"committedChanges":27042,"busyAttempts":0,"busyUs":0,"waitUs":112211,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":17,"committedChanges":8137,"busyAttempts":0,"busyUs":0,"waitUs":561,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":2,"committedChanges":220968,"waitUs":263966,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":112106}
- load-50@rust-934b8358993f-r2: {"windows":{"stop+0":{"main":{"commits":245,"committedChanges":96729,"busyAttempts":0,"busyUs":0,"waitUs":111315,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":292,"committedChanges":28005,"busyAttempts":0,"busyUs":0,"waitUs":116643,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":15,"committedChanges":7168,"busyAttempts":0,"busyUs":0,"waitUs":73,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":1,"committedChanges":220964,"waitUs":341192,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":104878}
- load-50@ts-ace84ed8f3eb-r2: {"lockFailures":0,"storeExecutionMs":2441,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":53,"maxMs":53,"longWaitsMs":[]},"sqliteBusyUs":null}
