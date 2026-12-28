# 032-1109. What the agent waits for after a single edit

[Ubuntu run 52379836220](https://github.com/hearsay-tools/squeal/actions/runs/52379836220), [rows](phases.csv), raw `steps.jsonl`, `clocks.txt` and per-edit status samples in the artifacts. S = tag `squeal--v0.1.812` bundle. H = `3c15c77bd7`, disposable [build 52379081739](https://github.com/hearsay-tools/squeal/actions/runs/52379081739). Clock insertions only in the probe, `bench/own-speed-clocks.py` and `bench/own-repo/clock-js.py` at `b3e7066d7a`. Same [settings, edits, store and independent Vitest check](README.md), two sides sequentially on each runner, S first in odd rounds. 13 = `parts.ts`, 67 = `output.ts`, few = `lookup.ts`, one = `pnpm.test.ts` itself. Break and fix track one named assertion, not all readers finishing.

These are medians, not additive. The extra reader, file appends and runner mix can affect timing. Use the original run for release figures. Its `pre` is write to DB launch, `run` launch to DB end, `deliver` DB end to hook. The old **3.52 s** figure is the difference of warm 13 break medians in [52342167533](../own-245/README.md) for **beta.245**, not H. S/beta.245 `pre` 2.765/6.286 (+3.521), `run` 1.163/1.550 (+0.387), `deliver` 0.739/1.168 (+0.429). DB end is not Vitest end. The numbers below separate them.

25 of 26 pairs complete. Warm 13 and few have ten pairs each, 67 and one nine each (right round 8 cancelled at the 60-minute job limit, no S rows). Excluded its unpaired H results: 67 break/fix 6.205/6.018 s (224/159 waiting), one break/fix 5.431/5.578 s (253/191 waiting). All four overlapped and agreed with Vitest. Fresh three each. All 200 writes overlapped a background group, all 200 named hook results agreed with plain Vitest. Pending + unknown including running S/H: warm 83-257/159-256, fresh 2841-2956/2879-2956. One H warm one fix outlier (round 9, 22.236 s) included two 2,956-file scans, not the small first part.

`status` is a separate **upper bound**, not the earliest instant a result could be read. A reader starts after a small group is saved, asking `status --json TEST` up to 60 times with a 250 ms gap. Keep only a verdict before the next write. H returned the correct verdict on the first call 100/100. S returned 79/100, all correct. Its first call after breaks often still said pending. S gave no verdict within the measured window for warm one break (9) or fresh breaks (12). A response after the fix is not an answer to the break. Repeated status calls themselves can perturb work; this is not evidence that a hook took 24 s.

## What to try, in order

1. **Overlap cancellation with observation.** Warm, S/H cut at 0.64/2.03 s. H spends about 1.20 s just inside tree operations before cancelling. `assembly/writer.rs:357-390,542` and `early.rs:17-52,106-116` wait for the ledger. A small change: treat one hinted path with an existing test reader as permission to request a backlog cut, not as evidence to key or report anything. Expect at most the overlapping cancel time (H median 0.31 s) plus any reduced contention for that first look, **not** the whole 1.39 s gap for free. A false cut wastes work. Do not lose the batch or cut a named run.
2. **Check for redundant observations while listing.** Warm, free to request 1.34/2.51 s. S overlaps refinement with cancellation. H waits (`assembly/drive.rs:264-308`), handles drains before discovery (`:178-185,226-232`), explicitly closes discovery (`:488-499`), then keys and publishes. Inventory submission to ack alone costs about 0.80 s, not all attributable to disk writes. Medium change: fold one hint-free periodic drain into the final fence only where nothing can be published or launched in between. About 0.54 s of earlier tree work after host return is the typical ceiling. New paths, deleted paths, checkouts, lost events and actual hints must still invalidate the scan. Never use a short listing to certify a whole one.
3. **Keep the completion check.** Warm test end to saved 0.10/0.71 s. H spends about 0.54 s looking again. Fresh 13+67 break 0.38/2.78 s, five H observations in all six samples (1.57 s combined median). H picks another part, fences, keys twice, publishes inventory and checks again before judgment. This matters more than cancellation for fresh some break. See `assembly/drive.rs:190-201,501-532`, `complete.rs:408-445`, `run.rs:117-184`. A larger follow-up could reduce the cost of the same view comparisons (`listing/trees.rs:219-263`, about 0.16 s on a warm discovery fence) by sharing traversal within one pass. A directory can change without an event. No reuse across fences. No estimate that assumes a save without revalidation.

The 30 s rule did **not** hold up any observed edit. The sole crossing group had 17 or more files, never an earlier small edit. Every H cut hit `early.rs:106-116` within 3.24 s. `squeal-scheduler/src/runs.rs:180-184` also handles ordinary backlog before `:202-207`. Stable similarly tests supersession and backlog first, then for eligible waiting work yields above 30 s remaining or at least 30 s past estimate with unfinished files (`src/core/scheduler/decide-yields.ts:39,220-237,276-292`). This probe spaces edits out, so cannot rule out that delay in a burst. Even S fresh one fix round 2 (44.63 s) spent 40.34 s **inside** its new Vitest group including `test/harness/antigravity/latency.test.ts`, not waiting for the old group to yield.

Tree times count each complete pair of `tree` through `declared_end` marks (`listing/mod.rs:246-419`), not necessarily a full reconcile: the same path also serves narrower hints. `before_ms` sums those before cut, `extra_n` and `extra_ms` count and sum all but the last between cut and request. `extra_after_free_ms` clips that sum to after owner return. `final_ms` is the last before request. `posttrees` and `post_ms` cover Vitest end to result ack. Excluded: incomplete observations, verification tail (`:420-447`), impact computation and writer ack. They are **not** all removable time. Warm last fence alone includes membership ~130 ms, selection and preflight ~130 ms, inspection ~75 ms, hashing ~38 ms, views ~163 ms, declared check below 1 ms.

## Clock key

- `event`: first delivered hint for the path. `tree` through `observed`: first membership start through first declared-input comparison on H (includes retries elapsed, excludes final validation and ack); first reconcile through diff on S. `seeing` is this elapsed interval. `cut` requests cancellation, `done` is the old Vitest promise resolving, `free` is the owner's return path (not a lease release). `cancel` = cut to done, `return` = done to free, `next` = free to request. S: `src/core/watcher/change-feed.ts:323,360`, `src/core/scheduler/batch.ts:44-93`, `yields.ts:161`, `scheduler.ts:1660`. H: `rust/crates/squeal-watch/src/lib.rs:92-121`, `squeal-engine/src/assembly/early.rs:106-116`, `run/poll.rs:95-103`.
- `pick` through `choice` (`pick_s`): S fetch to apply refinement (`runner-work.ts:406-423`), H last scan start to discovery fence (`drive.rs:465-502,568-630`, `first.rs:175-219`). Includes any other work in between, and on S often overlaps cancellation. `fence_s` ends at key start. `key` to `keyed` (`key_s`) is S rekey before cancellation (`batch.ts:93`), H refresh after listing (`complete.rs:7-32`). `publish_s` spans S apply to commit (`refine-apply.ts:69`), H inventory submission to ack (`complete.rs:161-218`, `writer.rs:211-264`). `published` marks ledger commit or index installation. These stages serve related purposes, not identical calls.
- `request` is runner invocation (`tiers.ts:343`, `run/claims.rs:44-84`), `dispatch` to `vitest` is adapter handoff. `test` spans `vitest` to `end` (`runTestSpecifications`, `src/runners/vitest/run.ts:89`), `modules` spans first `queued` to `last` module end (`reporter.ts:285-286`). Reuse counts the same Vitest object seen on an earlier invocation. `save` spans end to `saved` (S after record transaction `tiers.ts:555-563`, H result ack `run.rs:196-200`). `tohook` and `tostatus` are separate intervals from save. All times derive from wall-clock marks except the hook's monotonic clock.
## Warm store

### From write, seconds

| S/H | 13 break | 13 fix | 67 break | 67 fix | few break | few fix | one break | one fix |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| event | 0.001/0.003 | 0.001/0.004 | 0.001/0.002 | 0.001/0.003 | 0.001/0.004 | 0.002/0.002 | 0.001/0.002 | 0.001/0.005 |
| tree | 0.135/0.059 | 0.140/0.065 | 0.138/0.063 | 0.140/0.064 | 0.137/0.066 | 0.140/0.064 | 0.139/0.097 | 0.135/0.097 |
| observed | 0.330/1.275 | 0.345/1.191 | 0.354/1.969 | 0.361/1.564 | 0.349/1.831 | 0.340/1.063 | 0.364/1.087 | 0.351/1.526 |
| cut | 0.598/1.623 | 0.643/1.579 | 0.734/2.543 | 0.729/2.097 | 0.699/2.304 | 0.662/1.472 | 0.551/2.179 | 0.516/1.799 |
| done | 1.377/1.832 | 1.940/1.740 | 1.049/2.692 | 1.735/2.280 | 1.391/2.675 | 1.622/2.181 | 1.441/2.312 | 1.123/2.916 |
| free | 1.635/1.861 | 2.115/1.772 | 1.157/3.605 | 1.890/3.146 | 1.507/3.280 | 1.790/2.224 | 1.502/2.425 | 1.443/3.750 |
| pick | 0.601/1.963 | 0.645/1.869 | 0.735/4.353 | 0.732/3.874 | 0.701/3.920 | 0.664/2.343 | 0.554/2.965 | 0.518/4.012 |
| choice | 2.093/2.598 | 2.550/2.506 | 2.419/4.498 | 2.897/4.030 | 2.210/4.014 | 2.528/3.023 | 0.844/3.240 | 0.837/4.776 |
| key | 0.331/3.102 | 0.346/3.018 | 0.355/5.102 | 0.362/4.651 | 0.349/4.559 | 0.341/3.546 | 0.365/3.849 | 0.351/5.483 |
| keyed | 0.595/3.280 | 0.639/3.195 | 0.730/5.294 | 0.724/4.855 | 0.695/4.730 | 0.657/3.705 | 0.549/4.024 | 0.514/5.680 |
| published | 2.613/4.005 | 3.075/3.925 | 3.195/6.180 | 3.399/5.679 | 2.839/5.475 | 3.047/4.374 | 0.941/4.869 | 0.889/6.730 |
| request | 2.628/4.079 | 3.253/3.989 | 3.206/6.251 | 3.409/5.754 | 2.848/5.543 | 3.063/4.437 | 2.017/4.941 | 2.660/6.833 |
| vitest | 2.729/4.165 | 3.343/4.089 | 3.274/6.321 | 3.482/5.832 | 2.913/5.610 | 3.160/4.495 | 2.088/5.011 | 2.729/6.836 |
| queued | 2.848/4.326 | 3.508/4.247 | 3.385/6.464 | 3.593/5.979 | 3.030/5.697 | 3.298/4.577 | 2.231/5.106 | 2.842/6.992 |
| last | 3.561/5.451 | 4.223/4.777 | 4.393/7.366 | 4.469/6.965 | 3.671/5.731 | 3.960/4.601 | 2.765/5.129 | 4.151/7.012 |
| end | 3.564/5.454 | 4.227/4.780 | 4.395/7.369 | 4.471/6.967 | 3.673/5.735 | 3.963/4.603 | 2.768/5.132 | 4.157/7.014 |
| saved | 3.671/6.117 | 4.304/5.438 | 4.487/8.119 | 4.554/7.721 | 3.755/6.370 | 4.069/5.221 | 2.912/5.867 | 4.393/7.714 |
| hook | 4.545/6.621 | 5.083/6.053 | 5.552/8.396 | 5.247/8.319 | 4.597/7.405 | 4.825/5.457 | 3.830/6.461 | 5.364/7.993 |
| status | 24.145/7.127 | 5.516/6.394 | 27.510/9.053 | 5.873/8.654 | 24.154/7.325 | 5.346/6.149 | n/a/6.840 | 5.747/8.692 |
| reuse count | 10/10 | 10/10 | 9/9 | 9/7 | 10/10 | 10/10 | 9/7 | 9/0 |
| status count | 10/10 | 10/10 | 9/9 | 9/9 | 10/10 | 10/10 | 0/9 | 9/9 |

### Spans, seconds

| S/H | 13 break | 13 fix | 67 break | 67 fix | few break | few fix | one break | one fix |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| seeing | 0.194/1.210 | 0.205/1.125 | 0.213/1.910 | 0.230/1.484 | 0.211/1.771 | 0.201/1.005 | 0.214/0.985 | 0.211/1.457 |
| cancel | 0.558/0.342 | 1.345/0.321 | 0.330/0.168 | 0.909/0.157 | 0.597/0.633 | 0.974/0.279 | 0.896/0.261 | 0.494/1.117 |
| return | 0.154/0.038 | 0.185/0.032 | 0.067/0.446 | 0.196/0.861 | 0.088/0.329 | 0.168/0.038 | 0.065/0.394 | 0.397/0.668 |
| next | 1.367/2.228 | 1.118/2.218 | 1.909/2.591 | 1.519/2.848 | 1.438/2.287 | 1.402/2.148 | 0.603/2.417 | 1.217/2.593 |
| pick_s | 1.512/0.555 | 1.954/0.629 | 1.671/0.153 | 2.165/0.158 | 1.493/0.142 | 1.851/0.609 | 0.277/0.429 | 0.302/0.651 |
| fence_s | n/a/0.537 | n/a/0.544 | n/a/0.604 | n/a/0.607 | n/a/0.556 | n/a/0.528 | n/a/0.609 | n/a/0.610 |
| key_s | 0.261/0.178 | 0.295/0.177 | 0.381/0.198 | 0.362/0.197 | 0.359/0.175 | 0.317/0.162 | 0.175/0.175 | 0.174/0.175 |
| publish_s | 0.502/0.728 | 0.530/0.726 | 0.695/0.866 | 0.502/0.798 | 0.684/0.772 | 0.490/0.696 | 0.071/0.795 | 0.052/0.804 |
| dispatch | 0.089/0.098 | 0.079/0.090 | 0.071/0.075 | 0.071/0.084 | 0.077/0.084 | 0.086/0.086 | 0.076/0.070 | 0.072/0.003 |
| test | 0.861/1.232 | 0.768/0.731 | 1.090/0.992 | 0.841/1.087 | 0.789/0.136 | 0.789/0.127 | 0.646/0.133 | 1.121/0.166 |
| modules | 0.741/1.086 | 0.637/0.579 | 0.970/0.835 | 0.731/0.920 | 0.669/0.037 | 0.666/0.028 | 0.530/0.027 | 0.995/0.020 |
| save | 0.092/0.677 | 0.086/0.657 | 0.092/0.751 | 0.083/0.745 | 0.101/0.659 | 0.110/0.619 | 0.145/0.719 | 0.169/0.705 |
| tohook | 0.905/0.383 | 0.796/0.560 | 1.006/0.354 | 0.855/0.615 | 0.877/0.519 | 0.788/0.411 | 1.106/0.238 | 0.884/0.663 |
| tostatus | 20.532/0.968 | 1.188/0.946 | 22.007/0.943 | 1.297/0.962 | 20.145/0.982 | 1.214/0.972 | n/a/0.979 | 1.274/0.978 |

### H tree work, milliseconds and counts

| H | 13 break | 13 fix | 67 break | 67 fix | few break | few fix | one break | one fix |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| before_ms | 1210.0 | 1114.5 | 1366 | 1176 | 1227.5 | 1005.0 | 1348 | 1223 |
| extra_n | 1.0 | 1.0 | 2 | 2 | 2.0 | 1.0 | 2 | 2 |
| extra_ms | 482.5 | 482.0 | 1432 | 1438 | 1316.0 | 468.0 | 1374 | 1623 |
| extra_after_free_ms | 482.5 | 482.0 | 543 | 569 | 496.0 | 468.0 | 541 | 554 |
| final_ms | 483.0 | 491.0 | 540 | 542 | 500.5 | 473.5 | 546 | 549 |
| posttrees | 1.0 | 1.0 | 1 | 1 | 1.0 | 1.0 | 1 | 1 |
| post_ms | 491.0 | 476.0 | 545 | 541 | 498.0 | 471.5 | 543 | 544 |

### Uninstrumented 52368542157, seconds

| S/H | 13 break | 13 fix | 67 break | 67 fix | few break | few fix | one break | one fix |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| pre | 2.592/3.784 | 2.598/4.256 | 3.011/3.236 | 2.939/4.291 | 2.934/4.536 | 2.892/3.704 | 1.531/3.260 | 3.081/4.532 |
| run | 1.052/1.453 | 1.025/0.904 | 1.008/1.143 | 1.080/1.385 | 1.114/0.332 | 1.007/0.314 | 1.006/0.233 | 1.479/0.237 |
| deliver | 0.690/1.137 | 0.584/1.048 | 0.789/1.030 | 0.732/0.854 | 0.767/1.080 | 0.655/1.208 | 0.768/1.007 | 0.762/1.276 |
| hook | 4.451/6.613 | 4.272/6.105 | 4.670/5.115 | 4.514/6.618 | 5.041/5.760 | 4.472/5.056 | 3.216/4.411 | 5.369/6.367 |

## Fresh store

### From write, seconds

| S/H | 13 break | 13 fix | 67 break | 67 fix | few break | few fix | one break | one fix |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| event | 0.011/0.004 | 0.000/0.002 | 0.001/0.005 | 0.025/0.004 | 0.001/0.005 | 0.004/0.164 | 0.001/0.003 | 0.008/0.004 |
| tree | 0.451/0.104 | 0.371/0.054 | 0.138/0.105 | 0.256/0.052 | 0.132/0.105 | 0.320/0.181 | 0.136/0.103 | 0.382/0.104 |
| observed | 0.607/0.484 | 0.468/0.441 | 0.345/0.528 | 0.468/1.247 | 0.312/0.413 | 0.554/0.179 | 0.334/0.522 | 0.628/0.309 |
| cut | 0.645/0.512 | 0.500/0.574 | 0.421/0.561 | 0.537/1.583 | 0.371/0.447 | 0.596/0.396 | 0.346/0.553 | 0.635/0.340 |
| done | 1.201/0.567 | 1.091/1.423 | 1.636/1.087 | 1.820/1.645 | 0.443/0.566 | 1.813/0.802 | 0.387/0.839 | 1.035/0.642 |
| free | 1.367/0.780 | 1.246/1.462 | 1.815/1.151 | 1.961/2.196 | 0.478/0.659 | 2.092/1.015 | 0.467/0.904 | 1.117/0.683 |
| pick | 0.645/0.895 | 0.501/1.498 | 0.423/1.259 | 0.538/2.766 | 0.374/0.745 | 0.600/1.656 | 0.346/1.355 | 0.636/0.786 |
| choice | 1.357/1.202 | 1.344/1.865 | 1.677/1.852 | 3.248/2.908 | 1.284/1.224 | 2.219/1.760 | 0.592/1.457 | 1.011/1.295 |
| key | 0.608/1.412 | 0.469/2.090 | 0.346/2.251 | 0.469/3.319 | 0.313/1.556 | 0.555/2.111 | 0.335/1.863 | 0.628/1.709 |
| keyed | 0.642/1.536 | 0.497/2.216 | 0.417/2.442 | 0.534/3.520 | 0.367/1.710 | 0.594/2.315 | 0.343/2.035 | 0.632/1.887 |
| published | 1.512/1.814 | 2.643/2.482 | 1.896/2.492 | 3.503/4.023 | 2.035/1.749 | 2.700/2.593 | 0.611/2.541 | 2.295/2.396 |
| request | 1.898/1.869 | 2.861/2.525 | 2.818/2.564 | 3.752/4.095 | 2.097/1.812 | 3.204/2.645 | 0.625/2.613 | 3.032/2.469 |
| vitest | 1.953/1.955 | 2.895/2.568 | 2.918/2.641 | 3.861/4.167 | 2.193/1.874 | 3.265/2.701 | 0.691/2.688 | 3.105/2.540 |
| queued | 2.071/2.110 | 3.013/2.650 | 3.062/2.798 | 4.026/4.315 | 2.336/1.953 | 3.422/2.812 | 0.831/2.788 | 3.258/2.639 |
| last | 6.429/6.638 | 3.769/2.766 | 5.862/7.379 | 4.794/5.317 | 3.265/1.983 | 4.284/2.841 | 1.789/2.811 | 14.944/2.659 |
| end | 6.431/6.641 | 3.781/2.769 | 5.864/7.381 | 4.798/5.319 | 3.267/1.985 | 4.286/2.845 | 1.792/2.814 | 14.947/2.662 |
| saved | 6.539/8.960 | 4.052/3.070 | 6.557/10.620 | 4.876/7.062 | 3.325/2.419 | 4.428/3.346 | 1.905/3.315 | 15.120/3.169 |
| hook | 7.137/9.479 | 4.346/3.489 | 7.259/11.150 | 5.547/7.656 | 3.600/2.786 | 4.940/3.958 | 2.182/3.807 | 15.435/3.274 |
| status | n/a/9.780 | 5.309/3.902 | n/a/11.443 | 6.039/7.868 | n/a/3.222 | 5.505/4.158 | n/a/4.111 | 16.184/3.967 |
| reuse count | 3/3 | 3/3 | 3/3 | 3/3 | 3/3 | 3/3 | 3/3 | 3/3 |
| status count | 0/3 | 3/3 | 0/3 | 3/3 | 0/3 | 3/3 | 0/3 | 3/3 |

### Spans, seconds

| S/H | 13 break | 13 fix | 67 break | 67 fix | few break | few fix | one break | one fix |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| seeing | 0.167/0.330 | 0.121/0.377 | 0.206/0.422 | 0.212/1.195 | 0.180/0.312 | 0.234/-0.015 | 0.198/0.418 | 0.268/0.205 |
| cancel | 0.459/0.031 | 0.155/0.614 | 1.215/0.505 | 1.270/0.101 | 0.072/0.063 | 1.244/0.346 | 0.066/0.246 | 0.126/0.182 |
| return | 0.100/0.051 | 0.132/0.039 | 0.170/0.064 | 0.141/0.498 | 0.047/0.093 | 0.279/0.069 | 0.080/0.078 | 0.091/0.041 |
| next | 0.566/1.331 | 1.963/1.356 | 0.911/1.413 | 1.791/1.778 | 1.619/1.043 | 1.075/1.533 | 0.158/1.688 | 1.915/1.719 |
| pick_s | 0.617/0.307 | 1.043/0.435 | 1.254/0.593 | 2.267/0.142 | 0.882/0.449 | 1.855/0.106 | 0.246/0.097 | 0.409/0.496 |
| fence_s | n/a/0.272 | n/a/0.275 | n/a/0.392 | n/a/0.399 | n/a/0.271 | n/a/0.332 | n/a/0.406 | n/a/0.400 |
| key_s | 0.034/0.155 | 0.029/0.153 | 0.071/0.189 | 0.060/0.191 | 0.051/0.135 | 0.057/0.146 | 0.008/0.170 | 0.009/0.171 |
| publish_s | 0.155/0.350 | 0.555/0.330 | 0.217/0.048 | 0.535/0.495 | 0.530/0.037 | 0.481/0.330 | 0.019/0.498 | 1.284/0.494 |
| dispatch | 0.055/0.086 | 0.056/0.055 | 0.100/0.080 | 0.099/0.072 | 0.096/0.062 | 0.061/0.087 | 0.066/0.073 | 0.086/0.071 |
| test | 4.603/4.326 | 1.005/0.201 | 2.946/5.117 | 1.112/1.079 | 1.074/0.121 | 1.219/0.136 | 1.090/0.124 | 11.339/0.122 |
| modules | 4.484/4.197 | 0.829/0.116 | 2.800/4.961 | 0.970/0.922 | 0.929/0.031 | 1.100/0.028 | 0.958/0.023 | 11.182/0.020 |
| save | 0.117/2.226 | 0.081/0.356 | 0.693/3.239 | 0.082/1.743 | 0.069/0.370 | 0.098/0.399 | 0.070/0.494 | 0.179/0.493 |
| tohook | 0.663/0.492 | 0.294/0.362 | 0.702/0.453 | 0.539/0.536 | 0.275/0.367 | 0.451/0.608 | 0.485/0.505 | 0.476/0.620 |
| tostatus | n/a/0.820 | 1.226/0.832 | n/a/0.823 | 1.164/0.804 | n/a/0.805 | 1.077/0.810 | n/a/0.796 | 1.064/0.798 |

### H tree work, milliseconds and counts

| H | 13 break | 13 fix | 67 break | 67 fix | few break | few fix | one break | one fix |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| before_ms | 330 | 377 | 422 | 646 | 312 | 194 | 418 | 205 |
| extra_n | 2 | 2 | 1 | 2 | 1 | 3 | 2 | 1 |
| extra_ms | 333 | 418 | 332 | 804 | 231 | 1004 | 449 | 342 |
| extra_after_free_ms | 237 | 236 | 332 | 340 | 231 | 472 | 344 | 342 |
| final_ms | 233 | 237 | 332 | 340 | 233 | 282 | 347 | 341 |
| posttrees | 5 | 1 | 5 | 3 | 1 | 1 | 1 | 1 |
| post_ms | 1262 | 240 | 1804 | 1017 | 235 | 291 | 342 | 340 |

### Uninstrumented 52368542157, seconds

| S/H | 13 break | 13 fix | 67 break | 67 fix | few break | few fix | one break | one fix |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| pre | 1.212/3.216 | 1.254/2.083 | 2.877/2.869 | 1.921/2.542 | 2.265/1.805 | 1.770/1.978 | 0.717/2.649 | 1.335/2.283 |
| run | 4.545/6.120 | 0.882/0.330 | 3.981/9.031 | 1.384/2.345 | 1.062/0.268 | 0.842/0.291 | 1.365/0.309 | 22.831/0.303 |
| deliver | 0.570/1.040 | 0.073/1.141 | 0.480/1.114 | 0.279/0.989 | 0.381/1.049 | 0.574/0.937 | 0.336/0.834 | 0.417/0.771 |
| hook | 6.261/10.497 | 2.167/3.537 | 7.549/13.116 | 3.537/5.876 | 4.259/3.107 | 3.176/3.206 | 2.308/4.125 | 24.189/3.646 |
