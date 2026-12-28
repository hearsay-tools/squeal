# Squeal on its own repository: 032-1109

[Paired Ubuntu run 52368542157](https://github.com/hearsay-tools/squeal/actions/runs/52368542157), `6e116cf8fd`. Same [method and files](../own-245/README.md) and same two reference bundles ([52332466016](https://github.com/hearsay-tools/squeal/actions/runs/52332466016)). S = tag `squeal--v0.1.812`, B = beta.245 `03d6cca17c`, H = `3c15c77bd7` on beta.246 source `563be17803`, [build 52367547176](https://github.com/hearsay-tools/squeal/actions/runs/52367547176) labeled beta.247 for this probe only. Not a comparison with an unmodified beta.246. Each trio ran on the same runner, order SBH, BHS, HSB. Every measured verdict matched independent plain Vitest: 288/288 edits and 54/54 steady. Zero lost rounds. [Rows](rows.csv), [groups](groups.csv), [intervals](windows.csv); `new` = H. Raw reports in the run artifacts.

## Background work

15 minutes each, six edits 150 s apart. Groups launched within the window, followed to their final report. Completions include repeats. Active time includes carry-in clipped at both boundaries. `launch_interval=0` marks the incoming group, excluded from counts. End-of-window comment within 1.16 s of nominal. Every group selected 200 files. No missing reports.

| Round | S finished / saved | B finished / saved | H finished / saved | H / S finished |
|---|---:|---:|---:|---:|
| 1 | 630 / 559 | 345 / 321 | 561 / 533 | 89.05% |
| 2 | 548 / 504 | 340 / 329 | 500 / 449 | 91.24% |
| 3 | 553 / 508 | 356 / 321 | 477 / 431 | 86.26% |
| Total | 1731 / 1571 | 1041 / 971 | 1538 / 1413 | 88.85% |

H gained 47.7% in finished files against B but missed 90% of S by 20 completions. Saved 89.94% of S. Distinct finished per machine summed S/B/H 1708/1005/1450. Each interval shows median seconds to launch / active seconds, then summed finished / saved / not saved.

| Interval | S | B | H |
|---|---:|---:|---:|
| 1 few-1 break | 21.7/129.9/217/188/29 | 25.1/130.1/230/210/20 | 35.2/116.6/190/178/12 |
| 2 few-1 fix | 22.2/129.6/374/348/26 | 26.7/130.7/204/174/30 | 35.5/115.6/326/326/0 |
| 3 some-1 break | 23.3/126.8/626/559/67 | 51.1/99.9/156/151/5 | 49.6/101.1/524/448/76 |
| 4 some-1 fix | 23.7/128.0/210/205/5 | 38.1/114.0/99/91/8 | 37.5/113.9/185/185/0 |
| 5 one break | 20.8/130.4/278/257/21 | 24.6/127.3/273/273/0 | 24.9/127.0/236/236/0 |
| 6 one fix | 129.1/22.5/26/14/12 | 25.2/128.0/79/72/7 | 23.6/128.1/77/40/37 |
| Active seconds; totals | 2074; 1731/1571/160 | 2186; 1041/971/70 | 2099; 1538/1413/125 |

Rotation changed the mix. In `test/code` S/B/H finished 453/0/523, in `test/daemon` 202/0/75. Interval 3 accounts for 102 of the remaining 193 completions behind S. H resumed 26 s later there; the overall active totals mask S's long sixth delay. Of 160/70/125 unsaved finishes, 153/70/125 changed keys between snapshots. A changed key alone cannot distinguish new inputs and refused results. Seven S cases unexplained. No pass inferred from a cut.

Stable takes one lane in queue order up to the size and time budget (`src/core/scheduler/tier-pick.ts:60-80,136-154`, `claims.ts:107-112`, default 200 `src/core/types/policy.ts:592`). The queue ranks by group, promotion, priority, evidence and duration before sequence (`queue.ts:647-655`); Vitest runs the specs (`src/runners/vitest/run.ts:89`). Actual start order within Vitest is not asserted. H changes only the sequence of silent ordinary backlog ties after a cut (`rust/crates/squeal-scheduler/src/runs.rs:44-60,316-318`), not size or ordering within a selected group. A finite queue of equal ties cycles even with repeated cuts. Completion still requires a long enough turn. The existing safeguard spares a run after three fruitless cuts absent intervening edits (`early.rs:25-56`). No guarantee under perpetual interruption.

## Write to first named hook verdict

Median / worst seconds, n per side. “Some” pools 13 and 67 equally, split below. “Few” is `lookup.ts`. “One” edits `pnpm.test.ts` itself. Paired delta is the median of H minus B on the same runner. Waiting = pending + unknown including running, ranges S/B/H. All 288 writes overlapped a background group. B warm round 8 one fix had 122 running, zero queued, one unknown. The group was still open.

### Warm

| Edit | n | S | B | H | H/S median / max | Paired Δ s | Waiting |
|---|---:|---:|---:|---:|---:|---:|---|
| some break | 18 | 4.507/6.983 | 6.130/11.046 | 6.381/10.436 | 1.416/1.494 | +0.014 | 217-221 / 221-224 / 221-224 |
| some fix | 18 | 4.311/6.796 | 5.771/8.857 | 6.304/8.911 | 1.462/1.311 | +0.271 | 204-257 / 211-255 / 209-256 |
| few break | 9 | 5.041/6.551 | 5.306/9.603 | 5.760/9.606 | 1.143/1.466 | +0.003 | 221-227 / 221-224 / 221-224 |
| few fix | 9 | 4.472/5.238 | 5.072/8.371 | 5.056/8.125 | 1.131/1.551 | -0.017 | 217-221 / 224-224 / 224-224 |
| one break | 9 | 3.216/5.230 | 3.920/8.877 | 4.411/8.888 | 1.372/1.699 | +0.000 | 248-252 / 249-254 / 253-254 |
| one fix | 9 | 5.369/6.596 | 5.866/8.983 | 6.367/8.667 | 1.186/1.314 | +0.031 | 169-183 / 123-229 / 210-235 |
| 13 break | 9 | 4.451/5.553 | 6.133/9.913 | 6.613/9.987 | 1.486/1.798 | +0.016 | 217-221 / 224-224 / 224-224 |
| 13 fix | 9 | 4.272/4.826 | 5.582/8.386 | 6.105/8.349 | 1.429/1.730 | +0.508 | 204-214 / 211-217 / 209-217 |
| 67 break | 9 | 4.670/6.983 | 5.573/11.046 | 5.115/10.436 | 1.095/1.494 | -0.540 | 221-221 / 221-224 / 221-224 |
| 67 fix | 9 | 4.514/6.796 | 6.173/8.857 | 6.618/8.911 | 1.466/1.311 | +0.097 | 255-257 / 250-255 / 254-256 |

### Fresh

| Edit | n | S | B | H | H/S median / max | Paired Δ s | Waiting |
|---|---:|---:|---:|---:|---:|---:|---|
| some break | 6 | 6.607/8.803 | 10.695/13.846 | 11.066/13.872 | 1.675/1.576 | +0.008 | 2872-2956 / 2873-2956 / 2896-2956 |
| some fix | 6 | 3.123/4.366 | 5.574/7.700 | 4.772/6.636 | 1.528/1.520 | -0.522 | 2856-2902 / 2857-2896 / 2884-2896 |
| few break | 3 | 4.259/4.447 | 12.986/16.512 | 3.107/3.755 | 0.730/0.844 | -9.879 | 2956-2956 / 2956-2956 / 2956-2956 |
| few fix | 3 | 3.176/3.316 | 14.497/20.027 | 3.206/3.270 | 1.009/0.986 | -11.798 | 2896-2901 / 2893-2896 / 2897-2900 |
| one break | 3 | 2.308/2.772 | 4.486/4.849 | 4.125/4.344 | 1.787/1.567 | -0.361 | 2875-2899 / 2889-2895 / 2890-2895 |
| one fix | 3 | 24.189/66.300 | 5.289/5.365 | 3.646/4.302 | 0.151/0.065 | -1.063 | 2858-2890 / 2888-2893 / 2887-2890 |
| 13 break | 3 | 6.261/6.954 | 9.369/12.022 | 10.497/11.634 | 1.677/1.673 | -0.388 | 2872-2882 / 2873-2882 / 2896-2900 |
| 13 fix | 3 | 2.167/4.159 | 2.694/6.615 | 3.537/5.046 | 1.632/1.213 | +0.140 | 2856-2868 / 2857-2860 / 2884-2887 |
| 67 break | 3 | 7.549/8.803 | 13.070/13.846 | 13.116/13.872 | 1.737/1.576 | +0.026 | 2956-2956 / 2956-2956 / 2956-2956 |
| 67 fix | 3 | 3.537/4.366 | 6.885/7.700 | 5.876/6.636 | 1.661/1.520 | -1.009 | 2896-2902 / 2889-2896 / 2890-2896 |

Lookup met the median limit 1.1 × S + 0.5 s all four times, not the warm maxima. H exceeded 1.1 × S on every pooled warm median and on fresh some break/fix and one break. The no-slower-than-245 goal missed on all pooled warm medians except few fix and on fresh some break. Small paired differences are not evidence of equivalence or of a reliable regression. Hooks are tried again after 0.5 s.

Scheduler test/repair `2c2661083e` / `ce19e18497`; engine `b54ccde42a` / `3c15c77bd7`. Red proofs 52366340762 and 52366924965. [Green 52367547095](https://github.com/hearsay-tools/squeal/actions/runs/52367547095): 128 focused scheduler and 41 assembly tests each on Node 22.19.0 and 26.13.0; rustfmt and all-target clippy on both crates.
