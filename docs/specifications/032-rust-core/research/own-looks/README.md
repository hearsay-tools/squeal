# 032-1110. Cut on a hint, then observe

[Ubuntu run 52390811133](https://github.com/hearsay-tools/squeal/actions/runs/52390811133), `8b0c0b8741`. Same [edits and method](../own-speed/phases.md). Sequential on each machine in order SLH, LHS, HSL by round. S = stable `squeal--v0.1.812` tag bundle from 52332466016. L = line247 `4e58f49e0b`, identical git tree `a99135228a` to `3c15c77bd7`, reusing the clock build 52379081739. H = `22fc265b72`, build 52389925666. Clocks only in disposable copies. [Edit rows](phases.csv), [each measured look](looks.csv), [groups](groups.csv), [intervals](windows.csv). Raw clocks, reports and hook samples in run artifacts. CSV `new` = H.

## Edit to first hook verdict

Seconds, median / worst. H/S is the ratio of medians. Delta is median paired H minus L. Waiting = pending plus unknown including running, range S/L/H. 13 = `parts.ts`, 67 = `output.ts`, few = `lookup.ts`, one = `pnpm.test.ts` itself. Measures the named assertion, not all readers finishing. 312 of 312 single edits overlapped an open background group and agreed with independent plain Vitest. No lost rounds. Separate named status after a small group saved: 82/104 S, 104/104 L, 104/104 H answered within the window, all correct. Status is an upper bound and the extra reader can perturb timings.

| Store and case | n each | S | L | H | H/S | Delta | Waiting S/L/H |
|---|---:|---:|---:|---:|---:|---:|---|
| warm 13 break | 10 | 4.628/5.918 | 7.859/10.555 | 6.556/9.321 | 1.417 | -1.232 | 217-220/220-224/224-224 |
| warm 13 fix | 10 | 4.463/6.020 | 6.697/8.436 | 5.542/7.291 | 1.242 | -1.132 | 209-215/209-215/211-216 |
| warm 67 break | 10 | 5.407/7.512 | 8.745/10.100 | 7.158/8.560 | 1.324 | -0.893 | 221-221/221-224/221-224 |
| warm 67 fix | 10 | 5.100/7.581 | 7.668/9.182 | 7.123/8.010 | 1.397 | -1.125 | 255-257/252-255/250-256 |
| warm few break | 10 | 4.920/6.306 | 7.003/10.166 | 5.112/8.286 | 1.039 | -1.192 | 221-227/221-224/221-224 |
| warm few fix | 10 | 4.736/6.299 | 6.131/7.764 | 4.981/6.526 | 1.052 | -0.730 | 217-221/224-224/224-224 |
| warm one break | 10 | 3.535/4.906 | 6.215/8.934 | 5.562/7.018 | 1.573 | -0.496 | 237-244/251-254/248-255 |
| warm one fix | 10 | 5.046/6.807 | 8.160/10.227 | 7.457/17.851 | 1.478 | -0.700 | 83-214/120-220/129-221 |
| fresh 13 break | 3 | 8.120/9.815 | 11.790/12.903 | 11.090/12.850 | 1.366 | -0.541 | 2862-2871/2897-2902/2897-2906 |
| fresh 13 fix | 3 | 4.727/21.675 | 5.685/6.172 | 3.972/4.588 | 0.840 | -2.200 | 2846-2857/2882-2890/2881-2894 |
| fresh 67 break | 3 | 6.468/6.508 | 9.423/9.476 | 8.910/8.915 | 1.378 | -0.513 | 2956-2956/2956-2956/2956-2956 |
| fresh 67 fix | 3 | 4.729/4.974 | 4.351/5.927 | 4.111/4.479 | 0.869 | -0.588 | 2896-2897/2890-2890/2890-2891 |
| fresh few break | 3 | 4.431/6.242 | 3.968/4.881 | 3.824/3.877 | 0.863 | -1.004 | 2956-2956/2956-2956/2956-2956 |
| fresh few fix | 3 | 6.378/6.523 | 3.466/3.930 | 3.258/3.822 | 0.511 | -0.108 | 2897-2902/2898-2903/2899-2907 |
| fresh one break | 3 | 2.037/2.650 | 3.257/4.354 | 3.243/4.349 | 1.592 | -0.005 | 2860-2861/2890-2890/2888-2890 |
| fresh one fix | 3 | 12.140/31.108 | 2.693/2.770 | 2.701/2.865 | 0.222 | +0.031 | 2843-2844/2886-2889/2880-2889 |

**Above 1.1 times stable:** warm 13, 67 and one in both directions. Fresh 13, 67 and one breaks. All few cases meet the target. Pooled warm median 4.678/6.886/5.579 s, fresh 6.053/4.353/3.850 s. The faster cut did not close the whole warm gap.

## Medians by phase

Seconds S/L/H from write through request. Then durations: Vitest, Vitest end to saved, saved to hook. Last four columns are milliseconds **L/H** summed within each edit before taking medians: first complete tree observation, all intervening ones, last one before request, all after Vitest until saved. The first can overlap cancellation. Look spans `tree` through `declared_end` (`listing/mod.rs:246-419`), not the verification tail or writer. A narrow hint can use this code too. `reconcile` in looks.csv is the H incoming full flag, not proof of actual breadth. Medians do not add.

| Case | n S/L/H | Hook | H/S | Cut | Owner back | Request | Vitest | Save | To hook | First | Between | Fence | Post |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| warm all | 80/80/80 | 4.678/6.886/5.579 | 1.193 | 0.657/1.804/0.07 | 1.469/2.368/1.231 | 2.798/5.067/3.947 | 0.853/0.414/0.545 | 0.1/0.739/0.75 | 0.852/0.423/0.417 | 1177.5/994.5 | 619.5/564.0 | 546.5/545.0 | 545.0/546.0 |
| warm 13 break | 10/10/10 | 4.628/7.859/6.556 | 1.417 | 0.639/2.136/0.064 | 1.845/2.856/1.289 | 2.807/5.219/3.95 | 0.903/1.264/1.274 | 0.075/0.757/0.756 | 0.841/0.484/0.358 | 1315.5/1078.5 | 992.0/544.5 | 548.5/542.5 | 542.5/542.0 |
| warm 13 fix | 10/10/10 | 4.463/6.697/5.542 | 1.242 | 0.621/1.776/0.071 | 1.487/2.365/1.139 | 2.73/4.899/3.825 | 0.792/0.683/0.639 | 0.075/0.752/0.752 | 0.786/0.338/0.466 | 1177.5/919.0 | 549.5/548.0 | 550.5/549.5 | 550.0/547.0 |
| warm 67 break | 10/10/10 | 5.407/8.745/7.158 | 1.324 | 0.803/2.604/0.068 | 1.435/3.753/1.59 | 3.319/6.447/4.815 | 1.01/1.042/1.025 | 0.104/0.782/0.795 | 0.895/0.395/0.378 | 1539.0/1091.0 | 1559.5/868.5 | 564.0/578.0 | 571.0/573.5 |
| warm 67 fix | 10/10/10 | 5.1/7.668/7.123 | 1.397 | 0.726/1.91/0.086 | 1.089/2.171/1.381 | 3.176/5.105/4.476 | 0.975/1.173/1.206 | 0.084/0.782/0.787 | 0.75/0.43/0.317 | 1251.0/1029.5 | 611.5/704.5 | 563.0/573.0 | 568.5/570.5 |
| warm few break | 10/10/10 | 4.92/7.003/5.112 | 1.039 | 0.68/1.979/0.057 | 1.143/3.01/1.222 | 2.939/5.53/3.901 | 0.873/0.141/0.143 | 0.095/0.734/0.728 | 0.861/0.455/0.363 | 1207.5/1019.0 | 1019.5/549.0 | 542.0/542.5 | 545.0/544.5 |
| warm few fix | 10/10/10 | 4.736/6.131/4.981 | 1.052 | 0.693/1.901/0.059 | 1.841/2.175/1.183 | 2.918/4.849/3.785 | 0.851/0.131/0.133 | 0.089/0.72/0.714 | 0.8/0.349/0.576 | 1180.5/973.0 | 577.0/538.0 | 537.0/537.5 | 542.5/544.0 |
| warm one break | 10/10/10 | 3.535/6.215/5.562 | 1.573 | 0.527/1.536/0.065 | 0.834/1.856/1.11 | 1.607/4.673/4.081 | 0.711/0.155/0.154 | 0.147/0.751/0.759 | 0.952/0.569/0.396 | 1194.0/945.5 | 616.5/638.5 | 567.5/569.5 | 569.0/574.0 |
| warm one fix | 10/10/10 | 5.046/8.16/7.457 | 1.478 | 0.536/1.29/0.091 | 1.528/2.994/2.966 | 2.647/6.12/6.065 | 1.083/0.172/0.203 | 0.179/0.736/0.799 | 1.019/0.615/0.564 | 1001.0/985.0 | 1083.5/1059.5 | 578.0/574.0 | 571.5/580.0 |
| fresh all | 24/24/24 | 6.053/4.353/3.85 | 0.636 | 0.48/0.5/0.102 | 1.538/0.978/0.663 | 2.571/2.344/1.961 | 1.409/0.205/0.187 | 0.118/0.554/0.529 | 0.462/0.436/0.459 | 346.5/278.0 | 363.0/329.5 | 272.0/255.0 | 373.0/362.5 |
| fresh 13 break | 3/3/3 | 8.12/11.79/11.09 | 1.366 | 1.311/0.642/0.105 | 1.662/1.046/0.767 | 2.642/3.14/2.647 | 4.954/4.846/4.846 | 0.128/3.296/3.229 | 0.649/0.569/0.563 | 452/421 | 400/343 | 355/364 | 1928/1870 |
| fresh 13 fix | 3/3/3 | 4.727/5.685/3.972 | 0.84 | 0.482/2.118/0.057 | 0.694/2.866/0.844 | 3.277/4.463/2.57 | 1.055/0.242/0.23 | 0.094/0.499/0.471 | 0.363/0.436/0.453 | 612/515 | 1676/336 | 350/353 | 347/327 |
| fresh 67 break | 3/3/3 | 6.468/9.423/8.91 | 1.378 | 0.344/0.443/0.105 | 1.244/0.669/0.354 | 2.422/1.712/1.418 | 2.423/4.841/4.809 | 0.608/2.155/2.125 | 0.426/0.437/0.51 | 311/246 | 211/215 | 211/222 | 1152/1143 |
| fresh 67 fix | 3/3/3 | 4.729/4.351/4.111 | 0.869 | 0.443/0.596/0.051 | 1.759/0.983/0.453 | 3.009/2.026/1.702 | 1.269/0.858/0.814 | 0.098/1.137/1.162 | 0.204/0.517/0.38 | 434/219 | 361/324 | 215/216 | 643/652 |
| fresh few break | 3/3/3 | 4.431/3.968/3.824 | 0.863 | 0.478/0.575/0.053 | 1.78/1.236/1.141 | 2.467/2.59/2.563 | 1.061/0.148/0.152 | 0.079/0.522/0.513 | 0.6/0.587/0.314 | 425/631 | 361/354 | 354/353 | 355/343 |
| fresh few fix | 3/3/3 | 6.378/3.466/3.258 | 0.511 | 0.905/0.379/0.103 | 2.546/0.667/0.338 | 4.322/2.357/2.208 | 1.3/0.132/0.131 | 0.139/0.497/0.514 | 0.378/0.407/0.571 | 246/228 | 456/394 | 348/356 | 342/351 |
| fresh one break | 3/3/3 | 2.037/3.257/3.243 | 1.592 | 0.214/0.456/0.32 | 0.36/1.266/1.24 | 0.486/2.241/2.242 | 0.808/0.112/0.112 | 0.075/0.331/0.333 | 0.602/0.441/0.498 | 323/281 | 365/350 | 213/218 | 217/217 |
| fresh one fix | 3/3/3 | 12.14/2.693/2.701 | 0.222 | 0.289/0.287/0.101 | 0.834/0.848/0.72 | 2.405/1.935/1.816 | 9.227/0.104/0.104 | 0.162/0.319/0.321 | 0.434/0.361/0.421 | 154/149 | 217/217 | 205/215 | 214/208 |

Warm one break, the largest warm ratio: from owner return to request S/H 0.611/2.952 s. H includes a post-end look, 0.635 s from discovery fence to key, 0.185 s keying, 0.843 s inventory submission to ack (not necessarily SQL time). Vitest itself 0.711/0.154 s. Save 0.147/0.759 s. H warm one fix round 8 took 17.851 s: two 2,956-file inventories, old group saved at 14.958, new request 15.047. Fresh one break S/H request 0.486/2.242 s. All six H fresh 13 and 67 breaks had five post-Vitest looks before save.

### Discovery fence costs on H

Median ms per stage, warm / fresh. Paths relative to `rust/crates/squeal-engine/src/`.

| Operation | Warm | Fresh | Source |
|---|---:|---:|---|
| Git membership, including status | 137 | 106 | `listing/git.rs:121-161` |
| Select | 6 | 4 | `listing/mod.rs:469-508` |
| Prepare ignore check | 74.5 | 53 | `listing/inspect.rs:222-265` |
| Git ignore to inspection | 51 | 23 | `listing/mod.rs:283-289` |
| Inspect entries | 69.5 | 51 | `listing/inspect.rs:270-285` |
| Classify | 5 | 4 | `listing/mod.rs:290-401` |
| Stage inspected hashes | 39 | 19 | `listing/mod.rs:414` |
| Directory views | 164 | 1 | `listing/trees.rs:219-263` |

Warm selected 45,849 entries, fresh 44,100. Of the 164 ms warm view cost, 160 ms pre-read 7,087 known directory views (`listing/trees.rs:92-105,233`). Walking recursive roots took under 1 ms, comparing views about 3 ms. Fresh median 5.5 known views. `listing/views.rs:228-306` inspects from root, reads directory entries where present, reopens and checks identity, sorts and hashes. The clocks do not split those operations. These are registered views, not necessarily existing directories. First place to look for savings: repeated parent traversal within one observation, preserving identity and topology checks. Do not reuse a prior observation on watch silence.

### Invariant

A hint can cancel a backlog group, never make a key, publish, or accept a result (`assembly/early.rs:12-31`, `writer.rs:373-390`). A false cut wastes time. The observation still passes through revision ack. H cut before revision in 97/104 edits, L in none. The post-return look and final discovery fence serve different windows (`assembly/drive.rs:175-201,226-232,344-345,488-499,558-566`, `scan/cache.rs:198-201`). A run can change files before returning, discovery can see another change before it ends. Retain both and the completion look (`assembly/complete.rs:408-445`). Between owner return and the final discovery fence H started two looks on 13/80 warm and 3/24 fresh edits. In 11 warm cases both were full and hint-free. Only a genuinely deferred observation starting after return could share a forced post-return drain, preserving all hints and losses. No such change here.

## 15-minute background series

Three paired rounds. Six edits 150 s apart, no extra status reader. All 54 hook answers correct, none lost. As [before](../own-speed/README.md), count groups over four files launched during the window, followed to their final report. Interval zero is carry-in, excluded from completions. Active time includes carry-in clipped at both boundaries. Boundary comment within 0.60 s of nominal. All group reports present. Completions include repeats.

| Round | S finished / saved | L finished / saved | H finished / saved |
|---|---:|---:|---:|
| 1 | 640/568 | 568/524 | 590/547 |
| 2 | 673/612 | 669/545 | 662/537 |
| 3 | 676/616 | 680/556 | 678/554 |
| Total | 1989/1796 | 1917/1625 | 1930/1638 |

H finished 0.7% more than L and saved 0.8% more in aggregate, slightly behind in two rounds. Not evidence of a reliable increase. H finished 97.0% and saved 91.2% of S. Distinct finished files per machine summed S/L/H 1970/1854/1866. Unsaved 193/292/292, of which 179/292/292 had a changed key between snapshots. A changed key alone cannot tell why. No explanation for 14 on S. Median wait until another background group started 23.36/30.85/30.36 s. Total active seconds 2085/2137/2137.
