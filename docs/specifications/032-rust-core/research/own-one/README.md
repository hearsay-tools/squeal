# 032-1110. Why a one-test edit waited for a cancelled group

## The original timings

[Directory comparison](../own-views/README.md), Ubuntu run 52402978981. Warm right, one = `test/lint/provider/pnpm.test.ts`, break then fix in each worktree. This names one test file, not necessarily a batch of size one. Nine machines; round 7 timed out without an artifact. Seconds S/H, S stable 0.1.812, H `d6c06360b2`. Adjacent durations: write → cut, cut → owner free, free → request including the edit, request → Vitest end, Vitest end → saved, saved → first matching hook. Δ is the median paired difference; medians need not add.

```
break r | cut | return | free→request | request→end | save | hook | total (S/H s)
1 0.47/0.11 0.10/1.00 0.61/1.91 0.87/0.23 0.19/0.48 1.02/0.50 3.26/4.24
2 0.53/0.07 1.12/0.81 0.49/2.23 0.69/0.17 0.14/0.55 1.11/0.61 4.08/4.44
3 0.34/0.03 0.44/0.44 0.56/1.48 0.60/0.13 0.10/0.33 0.83/0.31 2.88/2.72
4 0.38/0.04 0.29/0.88 0.57/1.33 0.58/0.13 0.10/0.38 0.87/0.65 2.78/3.41
5 0.37/0.05 0.28/0.88 0.58/1.78 0.59/0.13 0.10/0.35 0.87/0.62 2.79/3.81
6 0.32/0.05 0.32/0.47 0.58/1.45 0.62/0.13 0.10/0.36 0.80/0.36 2.74/2.82
8 0.37/0.88 0.74/0.73 0.51/1.82 0.64/0.12 0.12/0.49 1.03/0.36 3.40/4.40
9 0.68/0.10 1.01/0.84 0.65/2.77 0.91/0.32 0.21/0.64 1.50/0.34 4.96/5.03
10 0.49/0.79 0.34/0.65 0.54/1.77 0.60/0.12 0.12/0.47 0.81/1.22 2.90/5.02
Δ H−S -0.314 0.156 1.224 -0.491 0.295 -0.498 0.624
fix r | cut | return | free→request | request→end | save | hook | total (S/H s)
1 0.59/0.07 1.19/1.91 1.23/1.90 1.62/0.20 0.20/0.43 0.93/0.76 5.75/5.27
2 0.51/0.07 0.85/0.74 0.05/2.22 0.51/0.16 0.10/0.54 0.73/0.25 2.75/3.98
3 0.29/0.06 0.08/0.73 0.21/1.49 0.44/0.16 0.13/0.36 0.72/0.58 1.87/3.37
4 0.34/0.04 0.42/0.87 0.07/1.46 0.47/0.15 0.08/0.36 0.50/0.56 1.88/3.44
5 0.38/0.81 1.03/1.50 0.16/1.43 0.42/0.15 0.09/0.36 0.98/1.63 3.07/5.86
6 0.36/0.06 0.68/0.59 0.15/1.47 0.44/0.15 0.09/0.35 0.78/1.66 2.50/4.27
8 0.52/0.07 1.10/3.83 0.06/9.13 0.45/1.06 0.09/0.63 0.45/1.07 2.67/15.79
9 0.73/0.10 2.15/4.62 1.44/13.32 1.45/1.57 0.19/0.84 0.94/0.79 6.90/21.24
10 0.49/0.66 1.19/0.91 0.06/1.89 0.45/0.14 0.09/0.45 0.94/0.69 3.22/4.74
Δ H−S -0.306 0.467 1.388 -0.289 0.288 -0.147 1.557
```

All 18 free → request intervals were longer on H. Among the 16 normal first parts the break/fix medians were 1.777/1.488 s: 0.936/0.787 to key (includes observations), 0.150/0.126 to finish keying, 0.650/0.529 inventory submission to publication, 0.062/0.047 publication to request. On those 16 the old group's save came **after** the edit's request. Stable saved it **before** the edit's request on all 18, doing refinement alongside the old group (`src/core/scheduler/scheduler.ts:1645–1661,1674–1685`, `record.ts:149–161,242–252`, `tiers.ts:543–563` at the tag). Seven of nine stable fixes cut groups of just 17 or 33, against 107–131 on H.

## Two long fixes

The owner of a cancelled background group kept its session longer than two seconds. A whole listing began beside it. By the time the owner returned the engine owed another listing: a scan begun **before** the owner returned cannot judge those results. But the first publication consumed the changed paths (`plan.rs:428–447`). `first/aside.rs:35–40` remembered that a first part was due, not which tests to consider. `first.rs:176–220` could no longer pick anything. Paths here are under `rust/crates/squeal-engine/src/assembly` at `acb98be80c`.

* Round 9: cut at 0.102, Vitest ended at 1.226, listing began at 2.102, reply at 3.113, first key 3.117–4.653, first inventory submitted at 4.661, owner free at 4.720, relist at 4.721, published at 5.430. Second key 7.118–8.649, second inventory submitted at 8.654, published at **8.817**. Both lists had 2,956 files. No further clock before **16.823**, then a full observation, judgement at 17.616, results submitted at 17.718, saved at 17.927. The next request for four files followed at 18.044, hook at 21.243.
* Round 8: 6.970 to 12.101 unaccounted for, hook at 15.787.

`drive.rs:501–532` deals with an ended run before scheduling. This Vitest run has no refill slot (`quiet.rs:179–194`). Until each unbarred file's shared import walk is confirmed here, no result can be saved under its key (`shared_walks/confirm.rs:1–12,108–130,140–145,163–201`). The engine asks a serial session up to eight questions at a time. Only after confirmation does it verify, judge and save. The scheduler releases the run at result acknowledgement (`writer.rs:221–265`, `run.rs:196–261`). The edit's normal first part avoids this order by setting the ended run aside for a subsequent whole listing; any file listed anew is barred from the old result (`first/aside.rs:35–60`, `plan.rs:296–300`).

## Controlled reproduction

The original trace does not show the inside of the gap. [Run 52413819607](https://github.com/hearsay-tools/squeal/actions/runs/52413819607), `6a7d5917f8`, used more clocks, on `262cbcae77` (same tree as `acb98be80c`). [Raw timings](gap.csv): `../views/paired` = original, `paired` = diagnostic. Times in ms relative to write, durations for `gap` (publication to next full observation or request), `after` (owner free to request), `until_key` (owner free to last key start), `key_ms`, `write_ms`. Empty `old` means no old save before request. All 32 edits agreed with plain Vitest. All 12 natural one edits used a first part and took 48–107 ms from publication to request. On four fixes only, the JS host held its last reply for 2,900 ms **before** the gap. All four then listed 2,956 files twice and saved the old group before the request. Inside each gap, every poll saw an ended run, no slot and no refill. Exactly when the unconfirmed count fell to zero, `complete()` began. This identifies the wait in the reproduction and explains the otherwise unmarked original intervals; it cannot measure the original inner spans retrospectively.

| Round | Publication → full observation (ms) | Polls | Unconfirmed |
|---|---:|---:|---:|
| 5 | 5,027 | 1,014 | 95 → 0 |
| 6 | 5,973 | 1,217 | 101 → 0 |
| 7 | 6,571 | 1,305 | 88 → 0 |
| 8 | 5,240 | 1,046 | 97 → 0 |

## Repair

`2303738a5a` keeps only the tentative test and path names (`First::after_cut`) while the cut still runs. Discard these names on a new edit or restart. Reconsider them if a whole publication consumed the paths and the edit is still due, with the same checks for a worthwhile first part and for the cut to have ended cleanly. The two-second bound, discovery, publication, and all result checks stay in place. [Proof 52417998897](https://github.com/hearsay-tools/squeal/actions/runs/52417998897) at `98a1d75080`: with just `first.rs` replaced by the old one, the late single edit and wide edit lost first place. With the repair, 59 focused tests passed on each of Node 22.19.0 and 26.13.0. The final two commits changed only the tests.

## Paired timing

[Ubuntu run 52418852511](https://github.com/hearsay-tools/squeal/actions/runs/52418852511), `adde7aea46`, [bundles](https://github.com/hearsay-tools/squeal/actions/runs/52417117367). `line247` = `acb98be80c`, `new` = `2303738a5a`. Each machine ran both sides in alternating order from the same warm store, in separate copies. [Individual edits](pairs.csv). Every one of 192 edits had work waiting, more than four files active, recorded background overlap, and a hook answer that agreed with separate plain Vitest. No exclusions. Only the last fix in rounds 13–24 used the artificial reply delay (2,900–2,901 ms). No clock or delay code in the product.

Milliseconds to hook, median / worst. Paired Δ is the median of per-machine differences. The hook is polled after each 500 ms pause, so read small timing changes as noise, not wins or losses. The median paired change over all 84 natural pairs was +2.5 ms.

| Edit | Pairs | Base | Repair | Paired Δ | Faster |
|---|---:|---:|---:|---:|---:|
| 67 break | 24 | 5273 / 7982 | 5170.5 / 8079 | −13 | 14 |
| 67 fix | 24 | 5646 / 8118 | 5762.5 / 7184 | +15 | 12 |
| One break | 24 | 4427.5 / 7353 | 4430.5 / 5984 | +21.5 | 8 |
| One fix | 12 | 5269.5 / 8482 | 4949.5 / 8228 | −39 | 7 |
| One fix, delayed | 12 | 18238.5 / 29873 | 7781 / 11418 | −9449 | 12 |

Every delayed pair hit the long cut. Every base relist published 2,956 entries and saved the cancelled group before the request. Every repaired relist published one and requested the edit before that save. From owner free to request, the median fell from 8,550 ms to 1,660.5. From last publication to the next full observation or request it fell from 5,144 ms to 67.5. The natural edits all kept the original first part. This addresses the tail, not the normal gap to stable.

## What the normal first publication costs

[Split timings](publish.csv) of the last one-file inventory before request, ms. For all **72 natural one-file inventories**, `verified` was false, `known` true, `retained` empty. The column `all` is the bit sum 1, 2 and 4 for these booleans (`6`); a blank there means the narrow branch, with `files` the dirty count. These are counts too: `visited` for files classified, `round` for machine. `membership` is included in `replace`, `proof` in `classify`. Medians do not add.

| Natural edit | n | Total | Capture | Replace | Membership | Shared + adopt | Reclassify | Of which proof | Exact + stamps | Commit | Ack |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Base break | 24 | 761 | 37 | 2 | 1 | 25 | 683.5 | 226 | 3 | 0 | 1 |
| Repair break | 24 | 771 | 37 | 2 | 1 | 26.5 | 692 | 229.5 | 3 | 0 | 1 |
| Base fix | 12 | 811.5 | 38 | 2 | 1 | 56.5 | 713 | 225 | 2 | 0 | 1 |
| Repair fix | 12 | 779.5 | 38 | 2 | 1 | 56 | 678 | 224 | 3 | 0 | 1 |

At `rust/crates/squeal-daemon/src/journal/batch.rs:154–169`, this means a full `results::reclassify`, not `reclassify_files`. Every one visited 2,956 files (`results/inventory.rs:216–231`). The median share of the inventory-to-publication interval was **88.8%**, including `evidence.verified` (`:184–189`). Only 1 of 12 delayed repaired cases took this path: 11 had the narrow path with zero dirty files on their second inventory. No writer change here.

## Repeat with the first request guard (not a release candidate)

[Repeat rows](repeat.csv), `8183f31944`, build 52426626220, run 52427170530. This was an **unpaired** repeat of the 12 delayed fixes only. All 12 returned through the first part before saving the old group; 2,900 ms injected on each. Median hook 7.822 s (6.001–11.878); all 48 edits, including the preceding natural edits, agreed with plain Vitest. This timing did not establish safety: the second review found a request joining a running file before an edit could still be held behind the edit (52428024935). The replay and first request guard are excluded from the isolated inventory comparison.

## Repeat with the request kept on its key

[Repeat rows](joined.csv), `72b904956e` on `a58efe197f` (beta.248 sources), build 52439004759, run 52439780149. One **unpaired** repeat: all 12 delayed fixes (2,900–2,901 ms injected) started the edit's one-file run before saving the cut group. Median hook **7.967 s** (5.954–11.342); median host-free to request 1.619 s. All 48 edits, including the preceding natural edits, agreed with plain Vitest. The earlier 18.239 s baseline is from the beta.247 pair, not a simultaneous comparison.

The before-edit join passed on the beta.248 sources and failed on the port of the first guard (52438327660). Run 52439004593 checks all seven requests before and during a cut, queued and running, on Node 22.19 and 26.13. A group run cannot be cut, so its request joins beside the cut; the commit case changes the group's moment after dispatch to test a join without a previous ask. The real Vitest controls use automatic baseline work, not an explicit broad checkpoint.
