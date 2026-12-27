PASS e836c846a5efdfb67ac3b3b3e68398bb84b8a6a2

# Integrated beta.237 review: messages, case D

This review covers case D only: the 2,600-file branch switch and return with 40 tests, including 20 lazy imports. Base is `7971740a7bd22e76df11867f5df99eeca3bbdf1f`; the candidate is `e836c846a5efdfb67ac3b3b3e68398bb84b8a6a2`.

## Not tested

Published packages, Node 22, macOS, Windows, stable rollback, benchmarks, remote runners, and a full local suite were not tested. The evidence below uses the paired GitHub release artifacts and Ubuntu 24.04 jobs only.

## Verification and provenance

The exact base and candidate release artifacts came from GitHub build `52109427767` (`release-base` and `release-head`), with commit files checked before every probe. The deciding full run was GitHub run `52117839842`: five parallel shards, four rounds per shard, both versions in alternating order in each round. It produced 80 raw rows: 20 base and 20 head rows for each of `node:test` and Vitest. The pilot run `52120302585` supplied the post-repair oracle for `tests/t0.test.mjs` once per runner; its raw rows were also inspected.

The first full evaluation incorrectly judged `repair_hooks` alone, so the still-broken `t1` and `t2` appeared to have a wrong last word. I re-evaluated the saved rows using all session hooks through each phase, and used the pilot's plain result for the repaired `t0` bytes. No product or fixture run was repeated for this correction.

## Measured result

The four counts below are counts of rows. `stored/plain` is rows where either branch's read-only SQLite state differed from its plain runner oracle. `untold` is the switch failure count; repair and return counts are shown below it. `wrong last` uses the full hook history through the named phase. `twice` is a repeated same event for a file without a source change.

| runner | version | rows | stored/plain | untold switch failures | wrong last | twice |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| node:test | base | 20 | 0 | 20 | 0 | 0 |
| node:test | head | 20 | 0 | 0 | 0 | 0 |
| Vitest | base | 20 | 0 | 20 | 0 | 0 |
| Vitest | head | 20 | 0 | 0 | 0 | 0 |

Thus base has switch failures untold in 40/40 rows across both runners. This is the expected base silence for row 1042 and is the measured difference from head. Head names all three failures in every row. Base repair untold counts are 20/20 per runner because no switch failure was delivered; head repair untold is 0/40. Base return untold counts are 1/20 node rows and 4/20 Vitest rows; head return untold is 0/40. These base counts are expected silence, not candidate blockers.

Every row had 40/40 stored checks agreeing with its plain branch oracle on both `other` and `main`. No row had a duplicate event. All hook calls were below 1.8 seconds: maximum 0.283 s for node:test and 0.237 s for Vitest.

For head, the number of hooks until all three switch failures were told was 2 in 10 node rows and 3 in 10; Vitest was 3 in 19 rows and 4 in 1. The elapsed seconds until all three were told ranged from 1.136 to 2.570 for node:test and 2.256 to 3.439 for Vitest. The subsequent repair of `t0` and return recoveries were delivered in every head row.

## Verdict

**Zero proven blockers. PASS for case D on `e836c846a5efdfb67ac3b3b3e68398bb84b8a6a2`.** The candidate preserves the stored/plain verdict across the branch switch and return, delivers all three head failures and all head recoveries, and emits no duplicate event in the 20 head rows of each runner.
