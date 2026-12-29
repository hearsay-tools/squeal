# 032-1110. The first inventory after a save

**Invariant.** At the end of the inventory transaction, for this worktree every row of `known_states` must be exactly what a full `results::reclassify` would give on the same inputs. That includes unknowns, pending demand and its phase, not just passes. No observation outside this transaction can stand in for the writer's checks of schema, connection and intervening commits.

## What the two proofs mean

At `98a1d75080`, `squeal-daemon/src/writer/transaction.rs:100–140,345–405` samples the observer before and after acquiring the transaction, checks the schema and requires the same epoch with the worktree in the verified set. This is a lineage proof, not a result key. A proven inventory inserts this root. An arbitrary write discards the proof, a worktree-wide effect drops this root, and a declared files effect can preserve it (`test_news/cache.rs:424–472`). A shared withdrawal is visible on the affected files as missing keys. Only with the lineage, a matching growth stamp and no retained results can `journal/batch.rs` take the dirty-file route.

Separately `results/inventory.rs:184–189` calls `results/history.rs:94–159` for the file being classified. Does its witness name a result key we may compare? Reuse requires the exact witness, matching run or import checksum and actual observed cells of this worktree's checks. Otherwise verify the witness digest against the run and those rows. This supplies check IDs and a proven prior key, if any. It is not a lookup by shared key. Asking this question 2,956 times accounts for the [earlier](../own-one/README.md) 225 ms inside reclassification.

Stable 0.1.812 has no Rust epoch flag: `src/core/scheduler/ledger.ts:829,864–865,903–906,1005–1012` writes changed rows and refreshes the drained dirty set by checkpoint. On the 12-file Rust control (`journal::growth::a_run_with_new_reads_has_only_its_own_file_classified`, run 52423348465), all four edits withdrew one file without losing verification. Its first inventory visited one file and growth from a new runtime read cost one more visit.

## Which transaction withdrew the proof?

Run 52424203718, four warm right rounds at `98a1d75080` on Ubuntu. The previous timing run did not record transaction identities; this repeat adds the writer clocks in `802fe8062c`. [Writes](writes.csv) gives counts, offsets in ms relative to classification, and code locations in the instrumented build. `ms` is relative to the edit for the large repository, epoch ms for the 12-file control. Includes commits of zero changes. In these single-worktree processes 1 means verified and 0 unverified. `inv_all` 6 means not verified, shared stamp known, no retained results. For every edit the first withdrawing revision was 1→0, taking all the keys and changing 83,722–88,441 rows including trigger writes. It sometimes preceded the last five commits. The inventory visited 2,956 files in each case and re-established verification.

Last five Main transactions, oldest first. W = revision withdrawing all keys (1→0); w = subsequent withdrawal (0→0); N = no-op revision, S = settlement, C = receipt with no file change (all 0→0). Refusal is the **first** failed condition for a narrow withdrawal on the edit's revision, not on later empty passes. Installs = `Index::installs_match` not `Ok(true)`, moved = nonempty `pass.moved()`, environment = `!batch.environment_confirmed`. Those gates are in `squeal-engine/src/assembly/writer.rs:104–158`. No result write, claim or hook caused that 1→0 transition.

| Round | Edit | Refusal | −5 | −4 | −3 | −2 | −1 |
|---|---|---|---|---|---|---|---|
| 1 | some-2 break | installs | W | N | S | S | N |
| 1 | some-2 fix | installs | N | S | S | S | N |
| 1 | one break | installs | W | S | N | S | N |
| 1 | one fix | environment | w | S | N | S | N |
| 2 | some-2 break | installs | C | N | S | N | S |
| 2 | some-2 fix | installs | W | S | N | S | N |
| 2 | one break | installs | S | S | N | S | N |
| 2 | one fix | moved | S | S | N | N | S |
| 3 | some-2 break | installs | W | C | N | S | N |
| 3 | some-2 fix | installs | S | S | S | S | N |
| 3 | one break | installs | W | N | S | N | S |
| 3 | one fix | installs | W | S | N | S | N |
| 4 | some-2 break | moved | S | N | S | N | S |
| 4 | some-2 fix | moved | S | N | S | N | S |
| 4 | one break | installs | S | S | N | S | N |
| 4 | one fix | environment | S | N | S | N | S |

## Isolated change and proofs

`acb98be80c` → `a58efe197f` excludes the long-cut replay. No revision keeps a proof that it previously lost. `journal/batch.rs` keeps the original verified path first. Otherwise, only a **partial** inventory with a known growth stamp, no retained result and no removal takes the split. Full listings, unfamiliar growth, retains or removals without the ordinary proof still use full reclassification. A transaction error still aborts the write.

The split takes both sets from `test_file_keys` **in the inventory transaction**. A NULL key cannot equal a proven, non-NULL previous result. `results/inventory/partial.rs` derives validity and phase together in SQL: any demand wins, including over an unknown; without demand an unknown stays unknown and any other outcome is stale. No file row means no classification. Unchanged cells do not fire a marker write. For all surviving keys, not just keys this inventory brought, `results/inventory.rs` streams the usual witness check. The same runner metadata step runs at the end. There is no `verified` carry across another writer, and no new cache or persisted format.

`11f1153d1c` in 52429242087: a foreign connection changes known states before a direct edit. The next revision takes all twelve keys, then the first inventory brings one. Both Node 22.19.0 and 26.13.0 counted **12** files checked instead of one. In 52429292475 at `a58efe197f` both checked **one**. In the separate [12-file control](small.csv) with no foreign write, the existing narrow route stayed narrow, one visit on the edit and one after a new runtime read. On both versions the four edit publications changed 45/46/46/46 rows including triggers and each growth publication changed 17. Classification changed none; it took 0–1 ms; publication took 2–3 ms. Millisecond clock, separate Ubuntu jobs, no claim of a time gain on that control.

In that proof run 19 inventory unit and 5 journal integration tests passed on each Node. Formatting and Clippy passed. `every_first_inventory_agrees_with_a_whole_look` separately ran 20,000 seeded sequences in 153.92 s. In each comparison full reclassification runs under a savepoint; roll back to the same inputs, clear the witness cache and take the short way. Compare all columns of `known_states`, `state_born` and `meta`, across both worktrees, and the number of writes including triggers. The one intrinsically random field is the `states-marker.root` nonce; compare whether it changed, not the value of independent draws. A mismatch prints the seed and actions. Two connections can change keys, claims, results and state between commits. A restart reopens the connection and clears the cache. Inherited results and imports exercise adoption and verification, not the command-line transport. The three disposable mutations each failed in `known_states`: `a_withdrawn_key_keeps_debt_but_never_proves_a_result` caught omitting the set update and promoting NULL; `every_surviving_key_needs_its_own_witness` caught omitting a non-NULL file.

## Paired edit and background measurement

[Ubuntu run 52429991087](https://github.com/hearsay-tools/squeal/actions/runs/52429991087), `3796539505`. S = stable 0.1.812 from 52332466016; L = beta.247 sources `acb98be80c`, H = isolated `a58efe197f`, both built with clocks in disposable checkouts in 52429242015. [Method](../own-speed/phases.md). Sequential on the same runner, rotating SLH, LHS, HSL by round. [Hook and phase data](phases.csv), [inventory](inventory.csv), [tree observations](looks.csv). Each edit overlapped background work and all 312 hook answers matched plain Vitest. The separate status reader obtained 290 answers in its window, all correct. In fresh 67 fix round 3 L the large Vitest completion marker is missing; the hook and inventory are included, dependent timing fields are blank.

Warm hook medians S/L/H were 4.531/5.050/4.611 s, H/S 1.018. Across matched pairs H was faster than L in 59/80, median change −502 ms. Fresh: 5.271/3.626/3.341 s, 16/24 faster, median change −172 ms. Not every case improves. The small fresh samples are particularly variable. Warm 13 break, 67 fix and one fix, plus fresh 13, 67 and one breaks still exceed 1.1 times stable. **One** edits the test file itself; **few** edits `lookup.ts`; **13** edits `parts.ts`; **67** edits `output.ts`. The hook measures the named assertion rather than all readers completing.

| Store and case | n each | Hook seconds S/L/H | Paired H−L ms | Classify ms L/H | Files visited L/H | Classification writes L/H | Inventory ms L/H | Job writes L/H |
|---|---:|---|---:|---|---|---|---|---|
| warm all  | 80 | 4.531/5.050/4.611 | -502.0 | 729.5/29 | 2956/4 | 3801/3801 | 810/106 | 3833/3833 |
| warm one break | 10 | 3.543/3.933/3.555 | -459.0 | 619.5/28 | 2956/1 | 4398/4405.5 | 683.5/98 | 4409/4416.5 |
| warm one fix | 10 | 3.039/4.411/4.061 | -617.0 | 546.5/29 | 2956/1 | 3369/3153 | 708.5/135.5 | 3380/3164 |
| warm few break | 10 | 5.018/4.534/4.402 | -443.5 | 782.5/32 | 2956/1 | 3801/3801 | 849/102 | 3812/3812 |
| warm few fix | 10 | 5.065/4.774/4.202 | -536.5 | 729.5/29.5 | 2956/1 | 3858/3858 | 819/104.5 | 3869/3869 |
| warm 13 break | 10 | 4.427/5.796/5.028 | -578.0 | 765/30.5 | 2956/4 | 3798/3798 | 845.5/107 | 3833/3833 |
| warm 13 fix | 10 | 4.683/5.064/4.553 | -552.0 | 733.5/30.5 | 2956/4 | 3730.5/3723 | 810.5/105.5 | 3765.5/3758 |
| warm 67 break | 10 | 4.747/4.797/3.962 | -493.5 | 663.5/28.5 | 2956/4 | 3723/3723 | 732/108.5 | 3758/3758 |
| warm 67 fix | 10 | 4.457/6.120/5.850 | -279.5 | 667/29 | 2956/4 | 4458/4450.5 | 740.5/111.5 | 4493/4485.5 |
| fresh all  | 24 | 5.271/3.626/3.341 | -172.0 | 230.5/2 | 2956/1 | 0/0 | 274/44.5 | 25.5/25.5 |
| fresh one break | 3 | 2.112/3.290/3.339 | -475.0 | 423/2 | 2956/1 | 0/0 | 457/44 | 11/11 |
| fresh one fix | 3 | 31.795/2.917/3.343 | -164.0 | 429/2 | 2956/1 | 0/0 | 466/46 | 15/15 |
| fresh few break | 3 | 4.023/2.251/2.191 | -37.0 | 0/0 | 0/0 | 0/0 | 43/41 | 16/16 |
| fresh few fix | 3 | 4.506/2.974/1.729 | -1245.0 | 234/1 | 2956/1 | 0/0 | 274/40 | 11/11 |
| fresh 13 break | 3 | 6.930/8.951/9.527 | +450.0 | 227/2 | 2956/4 | 0/0 | 274/46 | 38/35 |
| fresh 13 fix | 3 | 4.212/2.834/2.436 | -634.0 | 231/2 | 2956/4 | 0/0 | 272/46 | 38/35 |
| fresh 67 break | 3 | 6.753/9.461/10.484 | +36.0 | 0/0 | 0/0 | 0/0 | 52/54 | 40/40 |
| fresh 67 fix | 3 | 5.624/5.470/4.955 | -515.0 | 423/3 | 2956/4 | 0/0 | 460/47 | 35/35 |

Medians per column. First inventory between the edit and the target launch. `rows` measures SQLite total changes across reclassification, including marker triggers. `writes` measures the enclosing final inventory job, not later jobs. `visited` counts per-file witness checks, not SQL rows scanned. `classify_ms` spans adoption complete to exact-ledger replacement starting; `inv_ms` includes capture through publication. A zero visit count in fresh runs can mean no known states yet. Different background progress means the compared databases need not have identical row counts; equivalence on identical inputs is tested above.

Warm classification fell from 729.5 to 29 ms and publication from 810 to 106 ms without reducing median writes. H used the split in 79/80 warm and 24/24 fresh edits; the other warm edit used a full listing. The long-cut issue remains: warm one fix reached a full listing on L round 4 (20.849 s to hook) and H round 6 (18.274 s). Neither was excluded.

### Background throughput

Three 15-minute windows per version with six edits per window, all 54 edits matched plain Vitest. Count the background groups launched in the window, not the group already open. [Groups](groups.csv) and [intervals](windows.csv). No material gain in saved background files over beta.247; both Rust versions remain behind stable. Every unsaved completed Rust file in this sample had a moved key.

| S/L/H | Completed | Saved | Not saved | Median wait for next group (s) |
|---|---:|---:|---:|---:|
| Stable | 1,883 | 1,720 | 163 | 22.803 |
| beta.247 | 1,838 | 1,534 | 304 | 30.501 |
| Isolated | 1,829 | 1,538 | 291 | 30.345 |

## What is left

Two warm fixes above 1.3 times stable. Seconds, 10 rounds per case, independent medians of intervals (they need not add to the total). Only the existing traces above.

| Interval | One stable | One isolated | 67 stable | 67 isolated |
|---|---:|---:|---:|---:|
| Write to cut | .488 | .079 | .499 | .064 |
| Cut to Vitest done | .486 | 1.043 | 1.093 | .432 |
| Done to owner back | .111 | .560 | .153 | .203 |
| Owner back to next request | .145 | 1.653 | 1.739 | 2.507 |
| Dispatch | .061 | .003 | .059 | .010 |
| Vitest | .404 | .183 | .872 | 1.258 |
| Save | .107 | .532 | .071 | .696 |
| Saved to hook | .948 | .456 | .782 | .386 |
| Write to hook | 3.039 | 4.061 | 4.457 | 5.850 |

For one, stable had published before the owner returned in 7/10, isolated in 0/10. After return, isolated had a 459 ms intermediate tree observation and a 391 ms fence observation. For 67, isolated got the owner back sooner but spent more time testing and saving. File work was 1.675 vs 3.280 seconds, with `turns.test.ts` the longest in 9/10 isolated runs. The post-run tree observations took 456 ms on isolated and 736–753 ms in rounds 3, 7 and 9. Both the intermediate and fence observations stay.
