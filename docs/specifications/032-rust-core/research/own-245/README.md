# Own repository: beta.245 (032-1076, part 2)

**All six warm medians exceed 1.1 times stable.** Within “some”, only the 67-file break is below it. On a fresh store all but one fix exceed it. This is time to the first hook verdict on the named failing/recovering test, not to settle the whole affected set. [Rows](rows.csv) include the queue at every write. No product changes.

## Edit to Claude PostToolBatch verdict

Seconds **median / worst**. S = stable, B = beta.244, N = new. Ratio N/S of medians / maxima, not median of ratios. Waiting = pending + unknown per `status`, including running files. Last column is its range in S / B / N order. `n` per version, with two equally weighted edits per round in the combined “some” row. The two indented cases are the split, not extra rounds.

### Warm

| Edit | n | S | B | N | N/S | Waiting |
|---|---:|---:|---:|---:|---:|---|
| some break | 18 | 4.931/7.036 | 8.701/13.354 | 6.769/10.956 | 1.373/1.557 | 217-221 / 221-224 / 221-224 |
| some fix | 18 | 4.669/6.816 | 9.072/15.319 | 6.617/8.938 | 1.417/1.311 | 205-256 / 212-261 / 212-256 |
| few break | 9 | 5.795/6.123 | 6.075/9.988 | 8.824/10.111 | 1.523/1.651 | 221-227 / 221-221 / 221-224 |
| few fix | 9 | 4.711/5.817 | 6.413/9.411 | 6.122/8.723 | 1.300/1.500 | 217-221 / 224-224 / 224-224 |
| one break | 9 | 4.199/5.047 | 12.962/17.044 | 4.694/8.903 | 1.118/1.764 | 248-253 / 260-261 / 248-254 |
| one fix | 9 | 5.525/7.238 | 17.551/30.117 | 6.486/9.274 | 1.174/1.281 | 169-185 / 124-230 / 198-219 |
| ↳ 13 break | 9 | 4.807/5.689 | 10.288/13.354 | 9.325/10.956 | 1.940/1.926 | 217-221 / 224-224 / 224-224 |
| ↳ 13 fix | 9 | 4.653/4.787 | 11.527/15.319 | 6.750/8.360 | 1.451/1.746 | 205-212 / 212-217 / 212-216 |
| ↳ 67 break | 9 | 5.858/7.036 | 6.335/10.411 | 6.334/10.416 | 1.081/1.480 | 221-221 / 221-224 / 221-224 |
| ↳ 67 fix | 9 | 5.118/6.816 | 6.121/8.927 | 6.418/8.938 | 1.254/1.311 | 255-256 / 260-261 / 250-256 |

### Fresh

| Edit | n | S | B | N | N/S | Waiting |
|---|---:|---:|---:|---:|---:|---|
| some break | 6 | 7.488/9.780 | 16.430/18.973 | 13.250/14.408 | 1.770/1.473 | 2876-2956 / 2882-2956 / 2882-2956 |
| some fix | 6 | 3.562/14.068 | 11.777/24.006 | 6.643/8.594 | 1.865/0.611 | 2860-2905 / 2859-2895 / 2858-2895 |
| few break | 3 | 3.526/6.309 | 14.617/21.834 | 14.074/21.292 | 3.991/3.375 | 2956-2956 / 2956-2956 / 2956-2956 |
| few fix | 3 | 2.584/3.394 | 15.064/26.388 | 15.628/31.215 | 6.048/9.197 | 2896-2904 / 2894-2897 / 2893-2897 |
| one break | 3 | 2.966/3.236 | 13.285/13.850 | 4.866/4.882 | 1.641/1.509 | 2888-2902 / 2893-2895 / 2890-2894 |
| one fix | 3 | 64.469/70.053 | 75.955/77.517 | 4.814/5.366 | 0.075/0.077 | 2872-2891 / 2880-2885 / 2889-2893 |
| ↳ 13 break | 3 | 6.732/8.243 | 14.026/18.973 | 9.459/14.198 | 1.405/1.722 | 2876-2887 / 2882-2883 / 2882-2883 |
| ↳ 13 fix | 3 | 2.910/3.404 | 5.708/24.006 | 4.337/5.614 | 1.490/1.649 | 2860-2873 / 2859-2861 / 2858-2860 |
| ↳ 67 break | 3 | 9.731/9.780 | 18.128/18.165 | 13.778/14.408 | 1.416/1.473 | 2956-2956 / 2956-2956 / 2956-2956 |
| ↳ 67 fix | 3 | 3.904/14.068 | 13.925/13.937 | 8.239/8.594 | 2.110/0.611 | 2901-2905 / 2892-2895 / 2891-2895 |

[Edit run 52342167533](https://github.com/hearsay-tools/squeal/actions/runs/52342167533), `2f7eb40ffa`. **288/288** named verdicts match independent plain Vitest: 216 warm, 72 fresh. **0 wrong and 0 lost** in every cell. Each write had an open background group and outstanding files. Warm B round 7 one fix had 123 running, 0 queued, 1 unknown; the open group had not run dry. No replacements. [Pilot 52333628734](https://github.com/hearsay-tools/squeal/actions/runs/52333628734) separate: 24/24 named verdicts correct but both jobs failed the live check. Rust inserts a run at its end (`rust/crates/squeal-daemon/src/results/mod.rs:197-201`). Production required live `running > 4` and pending, then verified a background group straddled the write from stored run times. The probe does not test unrelated notifications.

[Build 52332466016](https://github.com/hearsay-tools/squeal/actions/runs/52332466016) once, reused unchanged: `git archive` of tag `squeal--v0.1.812` (`ace84ed8f3`), Rust Linux musl release builds at `a0d18f4d3d47c1bb9aa349fa1e6a0e7b4f79c50c` and `03d6cca17c46ba348ae54286cff0f5e5f44779f5` with package versions set to 244 and 245. Same `c829e59066` project (2,956 test files), Node 26.13.0, lookup-then-run-missing, `idleExitMinutes: 600`. From `19c50fb18e` (run 52283349728): warm preloads `pair-1` from 52161023016, S and B stores respectively, primes background with a comment, waits 135 s before each edit. Fresh has no store, waits 30 s. Each group and round shares one Ubuntu 24.04 runner between S/B/N sequentially, rotating SBN, BNS, NSB. Separate homes, clones and caches.

`bench/own-repo/pairs.py`: left = few (`lookup.ts`, one direct importer plus declared lint inputs), then some-1 (`parts.ts`, 13); right = some-2 (`output.ts`, 67), then one (**edit of `pnpm.test.ts` itself**). Break then restore with a novel comment. `measure.py:79-89,101-105,129-148`: monotonic clock starts at write, ends at return of first matching named verdict on Edit or subsequent Read (500 ms between calls), regardless of correctness. Replay from initial files with daemon stopped. `launch` and `end` are offsets of the first new run containing that file and its database end, not the clock stop. `delivery` includes hook cadence. Each workflow's raw `steps.jsonl` remains in its artifacts.

## Steady edits

[30 minutes, run 52349457983](https://github.com/hearsay-tools/squeal/actions/runs/52349457983), `6a78b6f32e`. Two independent machines per version, fresh, break/fix every 150 s (few, 13, one, 67, few, 13), 72/72 hook verdicts correct. Counts below are distinct non-target files in background groups (>4 files) whose **database end** fell in the window, including the group open at the first write. Saved means at least one result under that run ID, not necessarily still current at the end.

| Files | S | B | N |
|---|---:|---:|---:|
| Saved | 1241 / 1567 | 442 / 435 | 401 / 947 |
| Vitest finished | 1372 / 1663 | unknown | unknown |

Rust retired every group report (12 and 12 in B, 12 and 13 in N) before the final query. The zero `series.finished` values there are **missing**, not zero work. Both B jobs saved zero in each of the five groups launched about 925–1,535 s after the start. End times 0.4–1.4 s after a subsequent write in B round 1 suggest a cut with no judgment, consistent with `a0d18f4d3d` `rust/crates/squeal-engine/src/assembly/first/needed.rs:44-56` and `run/flight.rs:331-332` discarding the report. The missing reports cannot establish how many actually completed.

### Paired 15-minute repeat

[Run 52355787986](https://github.com/hearsay-tools/squeal/actions/runs/52355787986), `dbae8e256f`. Three machines, each all three versions, rotated as above. First six writes of the 30-minute schedule plus a comment at the boundary to cut the last group. All **54/54** named hook verdicts correct. No lost groups or rounds. `detail.py` sampled runner summaries before retirement. Each cell below: **median seconds to first background launch / median seconds active / files completed / files saved / completed but not saved**, counts summed across three rounds. Active = from launch to runner report mtime clipped to the interval, including carry-in. Counts follow groups **launched** in each interval through final report, including retries, excluding carry-in. Unlike the 30-minute distinct counts, these measure work done. Do not double the 15-minute numbers to project 30 minutes.

| Interval | S | B | N |
|---|---:|---:|---:|
| 1 few break | 21.9/129.6/224/193/31 | 24.6/129.7/259/211/48 | 24.4/130.3/256/208/48 |
| 2 few fix | 23.0/128.6/448/410/38 | 23.3/131.4/249/214/35 | 23.2/130.5/246/211/35 |
| 3 parts break | 22.3/126.7/660/580/80 | 33.2/118.7/141/134/7 | 47.6/103.6/128/121/7 |
| 4 parts fix | 22.3/128.6/265/262/3 | 25.0/126.0/145/141/4 | 34.1/117.0/121/117/4 |
| 5 one break | 25.8/125.3/282/264/18 | 25.6/125.5/277/277/0 | 23.3/127.6/266/265/1 |
| 6 one fix | 77.3/74.2/65/34/31 | 95.8/56.7/68/67/1 | 24.1/128.1/95/68/27 |
| **Total active seconds; completed / saved / unsaved** | **2161; 1944/1743/201** | **2122; 1139/1044/95** | **2208; 1112/990/122** |

**Where the files went, in order:**

1. **Different work after a cut.** N finished 832 fewer files than S despite 47 more active seconds. Interval 3 accounts for 532. All groups selected 200 files. S finished all 200 three times; neither beta did once. S finished 512 `test/code` and 236 `test/daemon` files, B and N zero in both directories. Summed reported file seconds per completion S/B/N 2.64/4.72/5.03; summed file seconds divided by runner seconds 2.38/2.56/2.55 (overlap, not a count of configured workers). Not evidence that identical tests run twice as slowly. In all rounds, sorting tracked `test/*.test.ts` recursively at `c829e59066` in git order, the first three resumed S groups' lowest finished ranks were 219, 418, 618. N's were 84/172/209, 58/139/147, 81/169/209. The rank list includes excluded tests; it shows progression, not selection. Rust `squeal-scheduler/src/runs.rs:52-55,281-298` requeues silent files in place; `plan.rs:49-53,392` breaks ties on the original sequence. Stable `src/core/scheduler/record-tier.ts:172-177`, `queue.ts:284-288,654-655` re-enqueues with a new sequence. Try rotating only unfinished ordinary background ties as stable does. The ceiling if it fully closes the observed gap is 832 completions in these three windows, not a gain in CPU speed. Risk: long files may starve. Preserve priority and explicit waits, test repeated cuts, never count a partial as a pass.
2. **Waiting affects individual intervals, not the aggregate loss.** Rust `squeal-scheduler/src/queue.rs:3,19-26,43-51` starts a 20 s quiet period on a cut and can restart it. In interval 3 N gives up ~23 active seconds against S, but interval 6 wins ~54. Even matching S's 126.7 active seconds at N's interval 3 rate recovers only about 29 completions over three machines. Do not shorten quiet without measuring repeated lost work. A separate issue in B's later 30-minute groups is consistent with giving up cuts outright; N already defers judgment (`assembly/first/aside.rs:34-58`). No inference about beta.241 from these rounds.
3. **Unsaved completions.** S lost 201, B 95, N 122. Even keeping all 122 would not bridge the 753-save gap. Of those, 189/95/122 changed keys across snapshots. No missing keys or persisted refusal tags; 12 S unexplained. Every short report said `completed`; fewer completions than selected across the next edit indicates a cut, not that every unfinished file ran. Stable `src/core/scheduler/tiers.ts:478-507` and Rust `squeal-engine/src/outcomes/mod.rs:388-424,444-448` distinguish a new proven input from a stale or unstable one. A key change alone does **not** distinguish them. Rust `assembly/run/unresolved.rs:76-95` omits immediate retries. Do not relax those checks. To distinguish cases record per-file decisions at judgment with no input values; no performance gain claimed.

## What delayed an answer

[Diagnostic 52349854962](https://github.com/hearsay-tools/squeal/actions/runs/52349854962), `12522684ac`, 36/36 correct, not pooled. Sampled `report.json` before retirement and inventory counts every ~125 ms. File lines below refer to `03d6cca17c`, Rust paths under `rust/crates/squeal-engine/src/assembly/` unless stated. Differences of medians are not additive. These are bounds, not predicted gains.

1. **Fresh one fix: real group wait, not hook lag.** Median group times through judgment S/B/N 62.632/68.234/0.360 s, four/four/one files. Diagnostic S/B spent 51.150/48.509 s running `test/harness/antigravity/latency.test.ts:39-46,222-255` (repeated hook launches) beside a 26/34 ms pnpm test. N ran pnpm alone (22 ms). `first/needed.rs:7-32`, `first.rs:70-104` let a small first part run even when the previous listing's walks still hold. Preserve that isolation; the roughly 60 s gain is already present and depends on companions. Do not mark the others current or leave them unscheduled.
2. **Fresh few: delayed cut and whole listing, not a 14 s lint test.** Median launches S/B/N break 2.173/10.312/10.007 s, fix 1.359/10.430/11.199 s. Diagnostic N break: 2,956 keys published by 3.411 s, prior runner reported at 3.733, judgment ended 9.100, next group launched 9.770 (B 3.684/4.054/9.516/10.194; S 136 keys by 0.534/0.558/1.410/1.865). The same four files ran, lookup itself took 55 ms in N. `squeal.config.json:51-54` declares lint inputs even for `test/lint/provider/lookup.test.ts:10`'s import. `early.rs:38-53` gates the early cut on `edit.rs:313-321`, which needs a prior observation for declared paths (`../keying/mod.rs:119-125`). Without that cut `run/poll.rs:219-225` blocks going first. This fits the trace; the internal branch was not instrumented. Try counting a proven direct static import **only for preemption**, keeping the settings exclusion and all key checks. At most ~7.8/9.8 s of N's median pre-launch excess. False triggers can repeatedly cut productive groups. A declaration or an old import alone cannot authorize a pass.
3. **Warm some: mostly before launch.** For 13 break, median write-to-launch S/N 2.765/6.286 s, launch-to-DB-end 1.163/1.550, DB-end-to-hook 0.739/1.168. In N's worst round 9 those were 7.033 + 1.610 + 2.313 = 10.956 s. Diagnostic S/N runner cut reports at 0.826/1.380 s, launches 1.747/2.877, ends 2.483/4.175, hook 2.928/4.923. N published only four keys first. Prior DB end 11.945 is deferred judgment, not active Vitest. `drive.rs:264-308,616-618`, `first.rs:175-219`, `first/aside.rs:34-47` wait for the cut before the small listing. Try preparing the direct-import candidate list (`first.rs:245-282`) while the cut drains, revalidate on any new change and never publish from it. Upper bound the overlap by the cut itself (1.38 s in this sample), not the full 3.52 s median pre-launch gap. The trace cannot price the internal work. A separate small experiment: run the unique namesake first, leaving siblings queued. In the diagnostic `parts` took 186 ms beside 1,044 ms `rearm`; at most the 1.298 s group, at risk of delaying the actual failing sibling. Across both “some” edits paired **mean** excess was 1.94 s before launch, 0.23 s in group, 0.35 s to hook on break, and 1.37, -0.03, 0.44 on fix.
4. **Warm few: medians straddle a gap.** B/N launch 4.236/6.066 s, group 0.341/0.359, delivery 1.498/2.076. Paired median slowdown **0.508 s**, mean 0.551 (0.387 before launch, 0.020 group, 0.144 delivery). Round 3 alone moved 6.075 → 8.827 s, crossing the middle of nine observations. Both diagnostic runs published one key first and returned in 4.054/4.026 s. No evidence of a new whole-listing cost on warm lookup. Try the same overlap only after timing the cut separately on slower runners; even removing the mean extra pre-launch cost explains only 0.387 s, not 2.749 s. Avoid bypassing any judgment or hook freshness check.

## Separate check: CI env additions (032-1102)

[Run 52356763592](https://github.com/hearsay-tools/squeal/actions/runs/52356763592), [fixture](select.py), same S and N artifacts. Four passing Vitest files assert a synthetic flag is absent. `ci record`, `ci export --with-input-hashes`, unchanged `ci select` keeps four. Add a tracked `.env.test` or ignored `.env.local` after export: **both versions selected zero and kept four, plain Vitest failed four**, even using `--match-runner-env`. The two keep rules compare only listed paths (`squeal--v0.1.812` `src/core/ci/select-keep.ts:88,139`; N `rust/crates/squeal-ci/src/select/keep.rs:37-40,53-61`). Changing an existing tracked `.env.test` after export: S kept four, N selected four. Changing an existing ignored `.env.local` from a comment to the flag between record and export: both refused export (exit 1) here. First probe 52356467455 invalid: unchanged control fell back to full before files had settled. The repeat waits 2.5 s before record and checks the control.

## Full background rows

Seconds relative to first write. Blank = not measured. Interval 0 = carry-in. The 30-minute rows cover database ends in the window only; the last incomplete tail cannot be timed. `db_open_s` includes judgment; it is not `active_s`. The 15-minute rows cover launches through the boundary. `wait_s` measures to the next start, not time idle. `moved`, `missing_key`, `other` partition unsaved files using the nearest sampled keys, not rejection codes. See reasons and source lines above. Runner and file seconds are Vitest durations; slowest is by reported file duration.

<details><summary>Each 150-second interval</summary>

```csv
minutes,side,round,interval,case,action,wait_s,active_s,db_open_s,groups,completed,saved,unsaved,moved,missing_key,other
30,beta244,1,1,few-1,break,23.779,,136.216,1,,59,,,,
30,beta244,1,2,few-1,fix,23.7,,138.807,1,,74,,,,
30,beta244,1,3,some-1,break,31.731,,124.662,1,,95,,,,
30,beta244,1,4,some-1,fix,24.678,,130.618,1,,25,,,,
30,beta244,1,5,one,break,31.58,,124.361,1,,70,,,,
30,beta244,1,6,one,fix,90.231,,67.073,1,,95,,,,
30,beta244,1,7,some-2,break,26.722,,130.061,1,,25,,,,
30,beta244,1,8,some-2,fix,30.7,,119.767,1,,0,,,,
30,beta244,1,9,few-1,break,30.275,,121.355,1,,0,,,,
30,beta244,1,10,few-1,fix,28.021,,121.602,1,,0,,,,
30,beta244,1,11,some-1,break,34.755,,117.036,1,,0,,,,
30,beta244,1,12,some-1,fix,,,,1,,0,,,,
30,beta244,2,1,few-1,break,23.861,,134.646,1,,58,,,,
30,beta244,2,2,few-1,fix,23.139,,138.749,1,,73,,,,
30,beta244,2,3,some-1,break,31.313,,124.58,1,,89,,,,
30,beta244,2,4,some-1,fix,24.09,,130.641,1,,36,,,,
30,beta244,2,5,one,break,32.719,,122.796,1,,59,,,,
30,beta244,2,6,one,fix,39.363,,116.731,1,,90,,,,
30,beta244,2,7,some-2,break,24.986,,130.153,1,,31,,,,
30,beta244,2,8,some-2,fix,32.027,,119.421,1,,0,,,,
30,beta244,2,9,few-1,break,30.912,,120.447,1,,0,,,,
30,beta244,2,10,few-1,fix,29.064,,121.072,1,,0,,,,
30,beta244,2,11,some-1,break,36.289,,115.242,1,,0,,,,
30,beta244,2,12,some-1,fix,,,,1,,0,,,,
30,new,1,1,few-1,break,27.151,,137.731,1,,52,,,,
30,new,1,2,few-1,fix,29.542,,141.762,1,,66,,,,
30,new,1,3,some-1,break,53.653,,121.557,1,,26,,,,
30,new,1,4,some-1,fix,40.539,,131.604,1,,60,,,,
30,new,1,5,one,break,24.043,,141.404,1,,47,,,,
30,new,1,6,one,fix,24.028,,141.951,1,,65,,,,
30,new,1,7,some-2,break,40.003,,128.803,1,,11,,,,
30,new,1,8,some-2,fix,37.346,,130.682,1,,21,,,,
30,new,1,9,few-1,break,36.041,,129.191,1,,9,,,,
30,new,1,10,few-1,fix,35.183,,130.065,1,,9,,,,
30,new,1,11,some-1,break,48.932,,121.313,1,,6,,,,
30,new,1,12,some-1,fix,,,,1,,30,,,,
30,new,2,1,few-1,break,23.7,,134.636,1,,59,,,,
30,new,2,2,few-1,fix,23.292,,138.493,1,,73,,,,
30,new,2,3,some-1,break,45.058,,122.201,1,,94,,,,
30,new,2,4,some-1,fix,33.084,,130.592,1,,25,,,,
30,new,2,5,one,break,22.988,,138.544,1,,44,,,,
30,new,2,6,one,fix,22.854,,139.114,1,,99,,,,
30,new,2,7,some-2,break,33.452,,129.106,1,,27,,,,
30,new,2,8,some-2,fix,44.485,,118.205,1,,85,,,,
30,new,2,9,few-1,break,32.059,,129.818,2,,336,,,,
30,new,2,10,few-1,fix,28.441,,129.257,1,,0,,,,
30,new,2,11,some-1,break,37.304,,127.64,1,,84,,,,
30,new,2,12,some-1,fix,,,,1,,22,,,,
30,stable,1,1,few-1,break,21.427,,130.645,1,55,52,3,,,
30,stable,1,2,few-1,fix,22.034,,130.788,1,74,64,10,,,
30,stable,1,3,some-1,break,23.557,,129.027,2,343,315,28,,,
30,stable,1,4,some-1,fix,22.377,,129.154,1,17,0,17,,,
30,stable,1,5,one,break,47.289,,107.648,1,91,90,1,,,
30,stable,1,6,one,fix,22.479,,128.923,1,46,44,2,,,
30,stable,1,7,some-2,break,22.976,,129.541,1,48,6,42,,,
30,stable,1,8,some-2,fix,23.148,,129.404,1,92,86,6,,,
30,stable,1,9,few-1,break,21.962,,132.543,1,138,116,22,,,
30,stable,1,10,few-1,fix,42.343,,126.28,1,138,126,12,,,
30,stable,1,11,some-1,break,21.7,,132.629,1,67,66,1,,,
30,stable,1,12,some-1,fix,27.871,,,2,285,278,7,,,
30,stable,2,1,few-1,break,21.841,,130.764,1,54,51,3,,,
30,stable,2,2,few-1,fix,22.131,,130.785,1,74,64,10,,,
30,stable,2,3,some-1,break,32.067,,128.404,2,341,314,27,,,
30,stable,2,4,some-1,fix,23.377,,128.934,1,12,0,12,,,
30,stable,2,5,one,break,20.948,,134.838,1,84,83,1,,,
30,stable,2,6,one,fix,126.077,,25.854,1,94,88,6,,,
30,stable,2,7,some-2,break,22.155,,130.289,2,213,205,8,,,
30,stable,2,8,some-2,fix,22.673,,129.654,1,0,0,0,,,
30,stable,2,9,few-1,break,31.108,,129.442,1,112,91,21,,,
30,stable,2,10,few-1,fix,29.53,,137.701,1,93,82,11,,,
30,stable,2,11,some-1,break,21.999,,135.621,1,109,107,2,,,
30,stable,2,12,some-1,fix,21.604,,,3,495,487,8,,,
15,beta244,1,1,few-1,break,23.723,129.716,,1,98,73,25,25,0,0
15,beta244,1,2,few-1,fix,23.28,130.603,,1,99,94,5,5,0,0
15,beta244,1,3,some-1,break,31.605,119.941,,1,29,28,1,1,0,0
15,beta244,1,4,some-1,fix,23.928,126.756,,1,60,60,0,0,0,0
15,beta244,1,5,one,break,24.755,126.526,,1,95,95,0,0,0,0
15,beta244,1,6,one,fix,95.818,56.71,,1,23,23,0,0,0,0
15,new,1,1,few-1,break,23.822,129.671,,1,98,73,25,25,0,0
15,new,1,2,few-1,fix,23.239,130.485,,1,97,92,5,5,0,0
15,new,1,3,some-1,break,45.238,105.892,,1,28,27,1,1,0,0
15,new,1,4,some-1,fix,32.742,117.873,,1,45,45,0,0,0,0
15,new,1,5,one,break,23.269,128.311,,1,100,99,1,1,0,0
15,new,1,6,one,fix,22.871,128.807,,1,32,30,2,2,0,0
15,stable,1,1,few-1,break,21.357,130.44,,1,77,65,12,11,0,1
15,stable,1,2,few-1,fix,21.911,128.596,,1,164,149,15,15,0,0
15,stable,1,3,some-1,break,21.79,127.118,,2,224,208,16,16,0,0
15,stable,1,4,some-1,fix,23.077,128.357,,1,82,81,1,1,0,0
15,stable,1,5,one,break,26.794,123.929,,1,96,87,9,7,0,2
15,stable,1,6,one,fix,88.262,63.944,,1,26,17,9,6,0,3
15,beta244,2,1,few-1,break,26.197,130.207,,1,69,68,1,1,0,0
15,beta244,2,2,few-1,fix,26.056,131.355,,1,66,37,29,29,0,0
15,beta244,2,3,some-1,break,38.172,112.945,,1,70,69,1,1,0,0
15,beta244,2,4,some-1,fix,28.304,123.958,,1,43,39,4,4,0,0
15,beta244,2,5,one,break,28.513,123.415,,1,86,86,0,0,0,0
15,beta244,2,6,one,fix,27.09,124.003,,1,23,22,1,1,0,0
15,new,2,1,few-1,break,25.975,130.263,,1,67,66,1,1,0,0
15,new,2,2,few-1,fix,26.957,130.307,,1,65,36,29,29,0,0
15,new,2,3,some-1,break,50.4,101.293,,1,61,60,1,1,0,0
15,new,2,4,some-1,fix,40.528,110.735,,1,47,43,4,4,0,0
15,new,2,5,one,break,24.208,126.972,,1,67,67,0,0,0,0
15,new,2,6,one,fix,24.088,127.732,,1,35,11,24,24,0,0
15,stable,2,1,few-1,break,22.223,129.575,,1,73,64,9,8,0,1
15,stable,2,2,few-1,fix,22.952,128.469,,1,125,119,6,6,0,0
15,stable,2,3,some-1,break,23.888,125.231,,2,211,183,28,28,0,0
15,stable,2,4,some-1,fix,22.147,128.57,,1,75,74,1,1,0,0
15,stable,2,5,one,break,25.776,125.325,,1,88,85,3,3,0,0
15,stable,2,6,one,fix,48.227,103.636,,1,3,1,2,2,0,0
15,beta244,3,1,few-1,break,24.599,129.476,,1,92,70,22,22,0,0
15,beta244,3,2,few-1,fix,22.721,131.394,,1,84,83,1,1,0,0
15,beta244,3,3,some-1,break,33.181,118.725,,1,42,37,5,5,0,0
15,beta244,3,4,some-1,fix,25.027,125.978,,1,42,42,0,0,0,0
15,beta244,3,5,one,break,25.615,125.475,,1,96,96,0,0,0,0
15,beta244,3,6,one,fix,98.516,55.203,,1,22,22,0,0,0,0
15,new,3,1,few-1,break,24.428,130.842,,1,91,69,22,22,0,0
15,new,3,2,few-1,fix,23.135,132.026,,1,84,83,1,1,0,0
15,new,3,3,some-1,break,47.595,103.609,,1,39,34,5,5,0,0
15,new,3,4,some-1,fix,34.058,116.981,,1,29,29,0,0,0,0
15,new,3,5,one,break,23.205,127.606,,1,99,99,0,0,0,0
15,new,3,6,one,fix,24.087,128.108,,1,28,27,1,1,0,0
15,stable,3,1,few-1,break,21.906,128.661,,1,74,64,10,9,0,1
15,stable,3,2,few-1,fix,22.981,128.676,,1,159,142,17,17,0,0
15,stable,3,3,some-1,break,22.273,126.747,,2,225,189,36,36,0,0
15,stable,3,4,some-1,fix,22.255,129.084,,1,108,107,1,1,0,0
15,stable,3,5,one,break,20.783,130.866,,1,98,92,6,5,0,1
15,stable,3,6,one,fix,77.324,74.228,,1,36,16,20,17,0,3
```

</details>

<details><summary>Each background group</summary>

```csv
minutes,side,round,launch_interval,start_s,report_s,db_end_s,selected,completed,unfinished,saved,unsaved,moved,missing_key,other,reason_tags,runner_end,file_seconds,runner_seconds,slowest
30,beta244,1,0,-31.594,,10.001,200,,,59,,,,,,,,,
30,beta244,1,1,23.779,,162.501,200,,,74,,,,,,,,,
30,beta244,1,2,173.694,,306.344,200,,,95,,,,,,,,,
30,beta244,1,3,331.725,,455.349,200,,,25,,,,,,,,,
30,beta244,1,4,474.715,,605.943,200,,,70,,,,,,,,,
30,beta244,1,5,631.601,,757.334,200,,,95,,,,,,,,,
30,beta244,1,6,840.271,,906.931,200,,,25,,,,,,,,,
30,beta244,1,7,926.772,,1050.371,200,,,0,,,,,,,,,
30,beta244,1,8,1080.652,,1200.766,200,,,0,,,,,,,,,
30,beta244,1,9,1230.275,,1351.384,200,,,0,,,,,,,,,
30,beta244,1,10,1378.885,,1501.209,200,,,0,,,,,,,,,
30,beta244,1,11,1534.722,,1651.833,200,,,0,,,,,,,,,
30,beta244,2,0,-31.261,,8.566,200,,,58,,,,,,,,,
30,beta244,2,1,23.861,,161.817,200,,,73,,,,,,,,,
30,beta244,2,2,173.08,,305.79,200,,,89,,,,,,,,,
30,beta244,2,3,331.266,,454.789,200,,,36,,,,,,,,,
30,beta244,2,4,474.099,,605.433,200,,,59,,,,,,,,,
30,beta244,2,5,632.679,,756.155,200,,,90,,,,,,,,,
30,beta244,2,6,789.365,,905.084,200,,,31,,,,,,,,,
30,beta244,2,7,924.929,,1051.356,200,,,0,,,,,,,,,
30,beta244,2,8,1081.968,,1200.585,200,,,0,,,,,,,,,
30,beta244,2,9,1230.886,,1351.577,200,,,0,,,,,,,,,
30,beta244,2,10,1379.786,,1500.819,200,,,0,,,,,,,,,
30,beta244,2,11,1536.292,,1651.577,200,,,0,,,,,,,,,
30,new,1,0,-34.602,,14.319,200,,,52,,,,,,,,,
30,new,1,1,27.151,,172.398,200,,,66,,,,,,,,,
30,new,1,2,180.105,,325.259,200,,,26,,,,,,,,,
30,new,1,3,353.685,,472.146,200,,,60,,,,,,,,,
30,new,1,4,490.554,,615.433,200,,,47,,,,,,,,,
30,new,1,5,624.07,,766.078,200,,,65,,,,,,,,,
30,new,1,6,774.096,,918.874,200,,,11,,,,,,,,,
30,new,1,7,940.04,,1068.054,200,,,21,,,,,,,,,
30,new,1,8,1087.352,,1215.201,200,,,9,,,,,,,,,
30,new,1,9,1236.027,,1365.236,200,,,9,,,,,,,,,
30,new,1,10,1385.186,,1519.183,200,,,6,,,,,,,,,
30,new,1,11,1548.95,,1671.515,200,,,30,,,,,,,,,
30,new,2,0,-33.137,,8.335,200,,,59,,,,,,,,,
30,new,2,1,23.7,,161.813,200,,,73,,,,,,,,,
30,new,2,2,173.293,,317.216,200,,,94,,,,,,,,,
30,new,2,3,345.032,,463.609,200,,,25,,,,,,,,,
30,new,2,4,483.075,,611.608,200,,,44,,,,,,,,,
30,new,2,5,623.037,,761.976,200,,,99,,,,,,,,,
30,new,2,6,772.876,,912.65,200,,,27,,,,,,,,,
30,new,2,7,933.488,,1062.635,200,,,85,,,,,,,,,
30,new,2,8,1094.465,,1211.658,200,,,136,,,,,,,,,
30,new,2,9,1232.074,,1345.459,200,,,200,,,,,,,,,
30,new,2,9,1346.03,,1359.299,122,,,0,,,,,,,,,
30,new,2,10,1379.261,,1514.134,200,,,84,,,,,,,,,
30,new,2,11,1537.343,,1664.292,200,,,22,,,,,,,,,
30,stable,1,0,-34.543,,2.091,200,55,145,52,3,,,,,,,,
30,stable,1,1,21.427,,152.868,200,74,126,64,10,,,,,,,,
30,stable,1,2,172.015,,302.9,200,143,57,126,17,,,,,,,,
30,stable,1,3,323.473,,432.344,200,200,0,189,11,,,,,,,,
30,stable,1,3,432.784,,451.415,200,17,183,0,17,,,,,,,,
30,stable,1,4,472.333,,605.135,200,91,109,90,1,,,,,,,,
30,stable,1,5,647.317,,751.011,200,46,154,44,2,,,,,,,,
30,stable,1,6,772.337,,902.667,200,48,152,6,42,,,,,,,,
30,stable,1,7,923.083,,1052.762,200,92,108,86,6,,,,,,,,
30,stable,1,8,1073.212,,1204.306,200,138,62,116,22,,,,,,,,
30,stable,1,9,1221.88,,1368.911,200,138,62,126,12,,,,,,,,
30,stable,1,10,1392.378,,1504.096,200,67,133,66,1,,,,,,,,
30,stable,1,11,1521.482,,1657.259,200,85,115,81,4,,,,,,,,
30,stable,1,12,1677.668,,1751.709,200,200,0,197,3,,,,,,,,
30,stable,2,0,-30.883,,2.531,200,54,146,51,3,,,,,,,,
30,stable,2,1,21.841,,153.09,200,74,126,64,10,,,,,,,,
30,stable,2,2,172.205,,310.835,200,141,59,125,16,,,,,,,,
30,stable,2,3,332.041,,443.552,200,200,0,189,11,,,,,,,,
30,stable,2,3,443.994,,452.312,200,12,188,0,12,,,,,,,,
30,stable,2,4,473.403,,605.801,200,84,116,83,1,,,,,,,,
30,stable,2,5,620.999,,752.082,200,94,106,88,6,,,,,,,,
30,stable,2,6,876.164,,902.565,200,13,187,8,5,,,,,,,,
30,stable,2,7,922.178,,1045.52,200,200,0,197,3,,,,,,,,
30,stable,2,7,1046.131,,1053.447,96,0,96,0,0,,,,,,,,
30,stable,2,8,1073.209,,1210.534,200,112,88,91,21,,,,,,,,
30,stable,2,9,1231.06,,1367.12,200,93,107,82,11,,,,,,,,
30,stable,2,10,1379.45,,1507.649,200,109,91,107,2,,,,,,,,
30,stable,2,11,1521.95,,1657.742,200,95,105,91,4,,,,,,,,
30,stable,2,12,1671.477,,1726.601,200,200,0,196,4,,,,,,,,
30,stable,2,12,1727.307,,1775.877,200,200,0,200,0,,,,,,,,
15,beta244,1,0,-33.033,3.46,8.529,200,66,134,59,7,7,0,0,,completed,88.069,36.23,test/ci-action/record-action.test.ts
15,beta244,1,1,23.723,153.855,161.429,200,98,102,73,25,25,0,0,,completed,338.198,129.802,test/cli/code-gate-keep-kill.test.ts
15,beta244,1,2,173.259,301.478,306.144,200,99,101,94,5,5,0,0,,completed,329.299,128.028,test/cli/code-gate-keep.test.ts
15,beta244,1,3,331.591,450.782,454.554,200,29,171,28,1,1,0,0,,completed,307.007,118.939,test/cli/install-sh-rust.test.ts
15,beta244,1,4,473.968,601.213,605.39,200,60,140,60,0,0,0,0,,completed,366.149,126.938,test/cli/proof-inputs.test.ts
15,beta244,1,5,624.737,752.592,757.642,200,95,105,95,0,0,0,0,,completed,321.634,126.905,test/harness/codex/latency.test.ts
15,beta244,1,6,845.85,900.552,904.891,200,23,177,23,0,0,0,0,,completed,131.785,54.611,test/lint/provider/finished-first.test.ts
15,new,1,0,-32.187,3.517,8.543,200,66,134,59,7,7,0,0,,completed,87.406,35.438,test/ci-action/record-action.test.ts
15,new,1,1,23.822,153.677,161.345,200,98,102,73,25,25,0,0,,completed,337.48,129.524,test/cli/code-gate-keep-kill.test.ts
15,new,1,2,173.215,301.119,317.339,200,97,103,92,5,5,0,0,,completed,333.165,127.691,test/cli/code-gate-keep.test.ts
15,new,1,3,345.237,450.624,463.313,200,28,172,27,1,1,0,0,,completed,263.753,105.165,test/cli/install-sh-rust.test.ts
15,new,1,4,482.751,601.592,611.582,200,45,155,45,0,0,0,0,,completed,342.15,118.474,test/cli/proof-with.test.ts
15,new,1,5,623.278,751.69,762.04,200,100,100,99,1,1,0,0,,completed,331.713,128.106,test/integration/node-test.test.ts
15,new,1,6,772.877,901.432,912.531,200,32,168,30,2,2,0,0,,completed,341.779,128.376,test/lint/integration/injection.test.ts
15,stable,1,0,-32.345,1.863,2.84,200,64,136,57,7,6,0,1,,completed,82.732,34.129,test/ci-action/record-action.test.ts
15,stable,1,1,21.357,150.432,151.536,200,77,123,65,12,11,0,1,,completed,362.462,128.96,test/cli/install-sh-rust.test.ts
15,stable,1,2,171.845,301.075,302.604,200,164,36,149,15,15,0,0,,completed,335.752,129.151,test/cli/status-at-setup-bound.test.ts
15,stable,1,3,321.733,411.998,413.76,200,200,0,189,11,11,0,0,,completed,247.244,90.166,test/code/gate/collect-crash.test.ts
15,stable,1,3,414.117,451.165,453.438,200,24,176,19,5,5,0,0,,completed,65.69,36.938,test/daemon/busy-edit.test.ts
15,stable,1,4,472.915,600.529,603.617,200,82,118,81,1,1,0,0,,completed,288.965,127.388,test/daemon/unused-stop.test.ts
15,stable,1,5,626.739,752.374,752.976,200,96,104,87,9,7,0,2,,completed,320.256,124.81,test/harness/codex/latency.test.ts
15,stable,1,6,838.346,900.888,901.375,200,26,174,17,9,6,0,3,,completed,156.245,62.464,test/lint/provider/finished-first.test.ts
15,beta244,2,0,-34.565,6.38,14.443,200,55,145,53,2,2,0,0,,completed,79.664,40.613,test/ci-action/fallback-usage.test.ts
15,beta244,2,1,26.197,157.452,169.234,200,69,131,68,1,1,0,0,,completed,351.366,130.819,test/ci/export-wrapper.test.ts
15,beta244,2,2,176.08,301.101,309.041,200,66,134,37,29,29,0,0,,completed,346.037,124.616,test/cli/code-gate-keep.test.ts
15,beta244,2,3,338.179,452.223,460.302,200,70,130,69,1,1,0,0,,completed,315.351,113.69,test/cli/code-gate.test.ts
15,beta244,2,4,478.334,602.106,608.713,200,43,157,39,4,4,0,0,,completed,223.568,123.402,test/cli/install-sh-native-stop.test.ts
15,beta244,2,5,628.612,751.133,758.158,200,86,114,86,0,0,0,0,,completed,342.294,121.861,test/cli/proof-conditions.test.ts
15,beta244,2,6,777.11,901.985,909.865,200,23,177,22,1,1,0,0,,completed,241.889,124.66,test/integration/node-test.test.ts
15,new,2,0,-33.252,6.159,14.223,200,55,145,53,2,2,0,0,,completed,79.577,39.176,test/ci-action/fallback-usage.test.ts
15,new,2,1,25.975,157.453,169.177,200,67,133,66,1,1,0,0,,completed,342.829,131.047,test/ci/export-wrapper.test.ts
15,new,2,2,177.036,301.602,326.929,200,65,135,36,29,29,0,0,,completed,351.511,124.154,test/cli/code-gate-keep.test.ts
15,new,2,3,350.369,451.228,472.483,200,61,139,60,1,1,0,0,,completed,280.821,100.517,test/cli/code-gate.test.ts
15,new,2,4,490.557,601.309,616.296,200,47,153,43,4,4,0,0,,completed,258.715,110.518,test/cli/install-sh-native-stop.test.ts
15,new,2,5,624.301,751.934,767.082,200,67,133,67,0,0,0,0,,completed,221.955,127.093,test/harness/codex/latency.test.ts
15,new,2,6,774.145,901.874,919.132,200,35,165,11,24,24,0,0,,completed,269.859,127.433,test/integration/node-test.test.ts
15,stable,2,0,-33.489,1.852,2.89,200,53,147,51,2,1,0,1,,completed,74.336,35.208,test/ci-action/fallback-usage.test.ts
15,stable,2,1,22.223,151.406,152.454,200,73,127,64,9,8,0,1,,completed,287.965,129.043,test/cli/install-sh-native-stop.test.ts
15,stable,2,2,172.898,301.734,303.294,200,125,75,119,6,6,0,0,,completed,355.324,128.707,test/cli/status-at-setup-bound.test.ts
15,stable,2,3,323.795,441.206,443.503,200,200,0,183,17,17,0,0,,completed,316.278,117.211,test/code/gate/collect-crash.test.ts
15,stable,2,3,443.932,450.698,451.463,200,11,189,0,11,11,0,0,,completed,7.204,6.651,test/harness/antigravity/fast-path.test.ts
15,stable,2,4,472.072,600.789,605.224,200,75,125,74,1,1,0,0,,completed,292.801,128.387,test/daemon/hold.test.ts
15,stable,2,5,625.645,751.963,753.949,200,88,112,85,3,3,0,0,,completed,315.857,125.905,test/harness/opencode/latency.test.ts
15,stable,2,6,798.277,900.101,901.068,200,3,197,1,2,2,0,0,,completed,9.993,101.685,test/lint/integration/b3.test.ts
15,beta244,3,0,-33.605,4.128,9.88,200,62,138,58,4,4,0,0,,completed,91.984,37.456,test/ci-action/record-action.test.ts
15,beta244,3,1,24.599,154.023,162.296,200,92,108,70,22,22,0,0,,completed,337.398,129.025,test/ci/export-wrapper.test.ts
15,beta244,3,2,172.668,301.869,307.59,200,84,116,83,1,1,0,0,,completed,323.098,128.88,test/cli/code-gate-keep.test.ts
15,beta244,3,3,333.167,450.997,455.833,200,42,158,37,5,5,0,0,,completed,318.232,117.568,test/cli/install-sh-rust.test.ts
15,beta244,3,4,475.036,601.108,605.926,200,42,158,42,0,0,0,0,,completed,336.46,125.747,test/cli/proof-inputs.test.ts
15,beta244,3,5,625.641,753.787,759.28,200,96,104,96,0,0,0,0,,completed,320.136,126.675,test/cli/proof-with.test.ts
15,beta244,3,6,848.55,900.972,906.259,200,22,178,22,0,0,0,0,,completed,128.294,52.307,test/lint/provider/finished-first.test.ts
15,new,3,0,-33.007,5.34,11.166,200,63,137,58,5,5,0,0,,completed,95.352,38.161,test/ci-action/record-action.test.ts
15,new,3,1,24.428,154.379,162.556,200,91,109,69,22,22,0,0,,completed,338.929,129.563,test/cli/ci-record-withheld.test.ts
15,new,3,2,173.065,302.463,320.448,200,84,116,83,1,1,0,0,,completed,327.679,129.126,test/cli/code-gate-keep.test.ts
15,new,3,3,348.237,451.057,464.823,200,39,161,34,5,5,0,0,,completed,280.623,102.576,test/cli/install-sh-rust.test.ts
15,new,3,4,484.083,600.844,611.237,200,29,171,29,0,0,0,0,,completed,305.619,116.442,test/cli/proof-inputs.test.ts
15,new,3,5,623.237,752.257,763.399,200,99,101,99,0,0,0,0,,completed,318.686,128.435,test/cli/proof-review.test.ts
15,new,3,6,774.118,900.868,912.415,200,28,172,27,1,1,0,0,,completed,347.317,126.56,test/lint/integration/injection.test.ts
15,stable,3,0,-31.897,0.556,1.425,200,58,142,55,3,2,0,1,,completed,79.684,32.352,test/ci-action/record-action.test.ts
15,stable,3,1,21.906,151.746,152.732,200,74,126,64,10,9,0,1,,completed,253.003,129.668,test/cli/install-sh-native-stop.test.ts
15,stable,3,2,172.992,300.511,301.807,200,159,41,142,17,17,0,0,,completed,339.95,127.414,test/cli/status-at-setup-bound.test.ts
15,stable,3,3,322.206,422.834,424.416,200,200,0,189,11,11,0,0,,completed,273.854,100.442,test/code/gate/collect-crash.test.ts
15,stable,3,3,424.728,451.835,452.31,200,25,175,0,25,25,0,0,,completed,31.775,26.996,test/harness/codex/bundles.test.ts
15,stable,3,4,472.524,601.69,605.246,200,108,92,107,1,1,0,0,,completed,342.086,128.887,test/daemon/lifecycle.test.ts
15,stable,3,5,620.825,751.689,752.64,200,98,102,92,6,5,0,1,,completed,343.34,130.59,test/integration/node-test.test.ts
15,stable,3,6,827.367,899.949,900.824,200,36,164,16,20,17,0,3,,completed,185.887,72.496,test/lint/provider/replay-eslint9.test.ts
```

</details>
