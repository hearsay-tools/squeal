# WS1: where `size-l` spends time, 2026-12-18

**Recommendation:** target repeated test-news proofs and forced full discovery before IPC or worker retirement. Keep the final evidence checks. A silent hook is not proof of a successful decision.

**Verified by experiment, `96a60ba412a8`** (all timing tables below). One `default` boat, AMD EPYC 4465P, Node 26.13.0, Rust 1.100.1 release with `daemon-allocator`, Vitest 5.0.3, Vite 8.4.0, oxlint 1.90.0. Ran the Rust leg of `bench/boat-run.sh --rust 96a60ba412 --ref ace84ed8f3 --cells size-l --profile oxlint --steps 24 --repeat 1 --keep` with temporary archive-only probes and a Rust-only cell filter. Kept the paired fixture (2,000 test files), preflight, idle, broad edit, Stop and drain. No local benchmark. SHA-256 calibration 2369/2381/2316 MiB/s versus Run 6's 1958/1996/1979. These are new measurements, not a reconstruction of Run 6 wall times.

**Verified by experiment, `96a60ba412a8`.** The paired reporter exited 1: `missing leg or unmatched clone, keys, work or edits`. TS was intentionally omitted. Not a paired pass. Rust `cell.errors` and `bench/paired-sessions.mjs:checkSession(rows, 24, cell)` both returned `[]`. All 24 steps, 48 hooks and the final drain completed. Edit hashes matched all three Run 6 Rust legs. Main, Code and Lint integrity: `ok`, zero FK violations.

**Verified by experiment, `96a60ba412a8`.** 184,348 timestamped records. `Instant` elapsed spans in microseconds, per-thread sums for tight loops, event markers for control flow. Joined to session windows by clock and to transactions by writer thread. Instrumentation includes per-file logging, not subtracted. Values are ms, **p50/p95/max** by linear interpolation (`bench/lib.mjs`), single observations shown once. Sum repeated calls within each hook or hold before taking percentiles. Spans nest and overlap. Do not sum rows or subtract percentiles. `-` means no measured time at that probe.

## 1. Hooks

**Verified by experiment, `96a60ba412a8`.** All hooks exited 0. Pre-Edit 19/19 and Stop 1/1 succeeded `Silent`, without a vote. Start and all eight spoken Reads voted accepted (`Some(true)`). **All 19 post-Edit silences were refusals.** Server `admit_native` and client both recorded `Unavailable`, then `Miss`, no guard, settlement or vote. In every case Fresh captured and stamped evidence, Edit dispatched, then Confirm captured and stamped a second time before any flight reply. The fresh comparison ended before Main revalidation.

**Read in source code, `96a60ba412a8`.** `service/hooks/drive/boundary/ordinary.rs:news` rechecks the fresh view. `hook_read/guard.rs:compare` confirms before the SQL guard. `registration/drive/refresh.rs` and `registration/evidence.rs` bind a ledger when running (`assembly/status.rs`: flight present). A pre-dispatch idle snapshot cannot equal the running Confirm. `hook_read/owner/projection.rs:confirm` rejects inequality as `engine changed`. This explains why the observed ordering cannot pass. The probe recorded the wire refusal, not the inner `io::Error` or every changed field.

**Verified by experiment, `96a60ba412a8`.** Wall is the session's whole invocation. Admission is `exchange::admit`, inclusive of live server work. IPC residual is summed native `live` RPC time less corresponding server `native` spans, not a socket-only benchmark. Start also spent 143.13 opening the consumer, including a 121.43 Main transaction with a 92.97 news read. Its first owner read used `published`, not Fresh.

| Span | Edit pre (19) | Read post (8) | Edit post (19) | Start | Stop |
|---|---:|---:|---:|---:|---:|
| Wall | 375.63/442.32/460.72 | 304.16/406.64/418.06 | 758.47/974.85/1146.55 | 520.99 | 1386.13 |
| Admission | 369.33/435.47/452.39 | 295.62/393.40/404.22 | 747.67/967.83/1132.68 | 366.05 | 1374.93 |
| IPC residual | 0.40/0.48/0.58 | 0.71/1.10/1.13 | 0.82/2.57/2.77 | 0.82 | 1.22 |
| Fresh or published | 25.51/29.60/33.73 | 25.51/35.54/37.98 | 506.64/659.53/877.36 | 26.79 | 39.86 |
| Confirm | 25.24/33.35/35.17 | 25.75/37.05/39.20 | 36.64/55.56/61.16 | 27.44 | 82.49 |
| Disk `observe`, all passes | 36.96/41.54/43.62 | 36.71/50.46/52.94 | 96.88/112.08/114.87 | 38.95 | 89.51 |
| `full_pass` | 36.96/41.54/43.63 | 36.72/50.47/52.95 | 52.63/69.77/70.98 | 38.96 | 89.53 |
| `git status` | 9.57/11.19/11.84 | 9.45/12.53/12.79 | 23.54/31.86/32.17 | 10.49 | 24.32 |
| Stat walks | 9.98/12.33/13.05 | 10.57/14.73/15.50 | 24.15/30.77/34.32 | 9.60 | 24.36 |
| Environment comparison | 3.66/4.26/4.35 | 3.87/4.89/5.21 | 3.83/4.64/4.77 | 3.60 | 7.06 |
| `registration/evidence.rs:capture` | 6.87/9.97/10.20 | 6.39/11.46/12.81 | 6.64/12.53/13.33 | 8.04 | 16.88 |
| `test_news::read` | 105.41/127.47/128.21 | 107.04/136.73/138.94 | 131.68/190.20/255.66 | 199.05 | 372.90 |
| `test_news::Guard::revalidate` | 163.43/207.68/209.34 | 85.23/110.98/112.23 | - | 157.46 | 539.25 |
| Within both: `rows::collect` | 127.08/149.19/158.37 | 94.01/123.64/125.32 | 68.85/97.36/98.60 | 170.92 | 429.61 |
| Within both: history inventory | 122.33/148.64/160.40 | 81.41/96.53/97.83 | 45.01/70.16/112.93 | 151.88 | 405.16 |
| Within inventory: file digests | 81.37/96.75/103.51 | 54.54/63.38/63.84 | 31.76/52.71/83.08 | 101.44 | 258.74 |
| Separate `owner::durable::scan` | 7.73/10.04/11.04 | 6.05/8.16/8.26 | 4.41/6.36/6.73 | 8.53 | 29.51 |
| Context status | 30.95/34.25/37.95 | 31.22/43.10/44.91 | 36.33/52.62/55.07 | 30.45 | 254.97 |
| Code projection | - | 4.23/5.34/5.43 | 3.89/9.07/9.95 | - | <0.001 |
| Lint projection | - | 0.52/0.73/0.74 | 0.50/0.78/1.30 | - | 0.63 |
| Settlement | 87.99/109.25/116.56 | 1.29/1.84/1.94 | - | 0.48 | 143.51 |
| Client vote | - | 2.61/3.79/4.02 | - | 1.92 | - |

**Verified by experiment, `96a60ba412a8`.** In column order, reads + guards per hook were 1+2, 1+1, 1+0, 2+2, 3+5. Each of the 104 passes collected 14,000 states and walked 2,000 files with 14,000 witnessed states. Prior consumer entries ranged from 0 to 84. Read plus guards took a median 71.77% of pre-Edit wall and 62.51% of spoken Read wall. The two pre-Edit guards cost 83.11 and 83.12 median. The second was inside the Main edit hold (87.43/108.44/115.54) and silent settlement. Stop also had a 129.01 immediate action. Disk observations selected 6,017 paths each, respectively 2, 2, 4, 2, 3 times. Side rows time `prepare_code` and `prepare_lint`, not concurrent analysis workers.

**Verified by experiment, `96a60ba412a8`.** Inside the 19 post-Edit Fresh calls: revision ledger transaction 32.08/45.00/49.52, discovery to fence 125.96/188.73/451.47, key 135.21/172.96/184.55, journal capture 17.03/23.24/23.56, inventory transaction 105.69/122.00/126.07, journal acknowledgements 8.08/11.24/13.14. One invalidation with 2,000 cached walks led to 9 and 25 host walks on steps 2 and 5, but 2,000 on the broad edit.

## 2. Waiting checkpoints

**Verified by experiment, `96a60ba412a8`.** Both settled pass. Offsets in ms from `step.t - step.ms` (session clock within about 1 ms). Dispatch is the engine send point, reply the first terminal report seen by the owner, not the instant Vitest stopped executing. Ack marks entry to flight acceptance.

| Event | Step 2: 9 tests, revision 4 | Step 5: 25 tests, revision 7 |
|---|---:|---:|
| Tier 1 Edit (4) dispatch / first forced reconcile | -392.61 / 3.39 | -256.93 / 8.78 |
| Tier 1 reply / ack / next Batch (4) dispatch | 103.71 / 1015.56 / 1024.64 | 132.80 / 892.53 / 901.46 |
| Second instance creation duration / beside Edit (1) dispatch | 605.96 / 1631.02 | 396.82 / 1298.69 |
| Warm Batch reply / beside reply | 1631.22 / 1918.89 | 1298.89 / 1537.46 |
| Warm ack / beside ack | 2787.84 / 3672.20 | 2302.19 / 3086.89 |
| Next warm dispatch / async close finished / reaped | none / 3693.63 / 3705.39 | 3094.85 / 3112.03 / 3115.71 |
| Final status read duration / total wait wall | 125.00 / 3815.63 | 94.58 / 4818.82 |

**Verified by experiment, `96a60ba412a8`.** First poll: `refresh=true`, ready, running and executing, `try_confirm=false`, forced reconcile, then a clean first report with state no longer Ready. First reply to Batch dispatch took 920.94 / 768.66. Both paired reports were clean, but `can_verify_tier=false` even for the first, still Ready report. Warm reply to beside ack took 2040.98 / 1788.01. Discovery began at 1639.45 / 1306.09, then restarted at 1920.18 / 1538.22 after the beside reply. Warm ack forced another reconcile for its already inactive sibling. Each step had four scan starts with zero invalidations and cached counts 2,000 / 2,000 / 0 / 2,000. Three reached a fence, each with 2,000 new host walks. No count for the interrupted partial scan.

**Verified by experiment, `96a60ba412a8`.** Completed scans only. Discovery starts after cache clear. `key` includes the first refresh. `complete` includes the second re-key shown separately. Inventory writes each changed 8,002 rows by SQLite's counter. Result ack is the `accept_results` portion of the journal ack. Disk fences, other owner work and polling also consume time.

| Step / flight | Discovery | Key | Inventory write | Inventory ack | Complete | Of which re-key | Results write | Result ack |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 / Edit | 380.77 | 175.29 | 59.52 | 6.59 | 209.15 | 179.64 | 7.49 | 0.16 |
| 2 / Batch | 387.52 | 160.84 | 73.82 | 6.60 | 167.67 | 140.51 | 6.22 | 0.16 |
| 2 / beside | 357.54 | 171.86 | 65.26 | 6.18 | 184.73 | 158.62 | 7.04 | 0.14 |
| 5 / Edit | 364.95 | 124.83 | 58.99 | 4.65 | 142.09 | 121.14 | 6.31 | 0.15 |
| 5 / Batch | 367.49 | 129.60 | 55.38 | 5.00 | 146.28 | 125.92 | 5.98 | 0.14 |
| 5 / beside | 346.62 | 142.11 | 53.94 | 5.08 | 152.38 | 129.71 | 5.67 | 0.10 |
| Six passes | 366.22/385.83/387.52 | 151.48/174.44/175.29 | 59.26/71.68/73.82 | 5.63/6.60/6.60 | 160.02/203.05/209.15 | 135.11/174.39/179.64 | 6.27/7.38/7.49 | 0.15/0.16/0.16 |

**Verified by experiment, `96a60ba412a8`.** Full journal result ack took 0.80/0.94/0.97. Synchronous retirement took 0.056 / 0.042, asynchronous close 21.24 / 24.99. Step 5 resumed warm dispatch **17.18 ms before close finished**. Its four remaining four-file batches used clean verification (37.8, 32.3, 32.1, 34.9), without another discovery. No observed `blockedRetiring` branch in either wait.

**Read in source code, `96a60ba412a8`.** `bin/squeal_dev/bench.rs` and `registration/drive.rs:control` request the first refresh but exclude running from `try_confirm`. In `squeal-engine/src/assembly`, `complete.rs:can_verify_tier` requires Ready and no sibling. `drive.rs` makes an unverified end Dirty. `scan/cache.rs:begin_scan` clears on empty invalidations. `run.rs:accept_results` reconciles an inactive survivor. `quiet.rs:schedule` gates on a beside flight or sibling. Worker exit was not the observed gate.

## 3. SQLite holds

**Verified by experiment, `96a60ba412a8`.** **Zero holds over 250 ms**, zero SQLite busy attempts. The Run 6 tail did not reproduce. These are matched transaction shapes across the whole Rust leg, including preflight, not timings inside the original outliers. Immediate transactions, after BEGIN through COMMIT. Changes are `total_changes` deltas, not distinct rows. Nested spans include Rust binding, iteration and decoding, not just SQLite VM time.

| Store / job / changes (n) | Hold p50/p95/max | COMMIT p50/p95/max | Main work p50/p95/max |
|---|---:|---:|---|
| Main reconcile 55,527-55,983 (19) | 105.69/122.00/126.07 | 16.45/22.09/24.22 | Reclassify 58.51/68.06/72.72; inventory replace 26.01/35.17/36.48 |
| Main results 5,801 (9) | 77.55/97.05/99.00 | 22.73/29.31/29.99 | Apply 47.82/62.22/64.05; shared publish 6.03/7.56/7.93 |
| Code reconcile 3,677-4,758 (20) | 29.56/44.49/48.59 | 18.25/26.40/27.14 | CRAP publish 9.96/22.69/24.36; within it adopt states 8.40/20.22/21.92 |
| Code reconcile 200 (20) | 5.63/44.68/47.67 | 2.49/39.63/45.17 | Complexity stage 1.78/6.59/6.67; 200 count inserts 1.76/6.57/6.64 |

**Verified by experiment, `96a60ba412a8`.** No news read or guard in these four classes. The pre-Edit guard held a different Main `edit` transaction. Breakdown by writer:

- **Main reconcile:** membership 6,000 changes (8.50 median), closures 8,002-8,050 (14.57). Reclassification changed 41,475-41,979. Verifying 2,000 files took 27.07, including 22.60 digest. Two batched `known_states` restores took 30.16. Shared publish 0.05, exact ledger replacement 0.68. The broad 18,002-change hold was 110.00: replace 46.00, reclassify 49.40, commit 13.54.
- **Main results:** 200 file replacements took 45.05 median. Per transaction: 1,400 check insert/lookups 4.74, 1,400 result inserts 13.50, 1,400 state upserts 7.88, 200 result deletes 5.07, 200 obsolete-state deletes 6.72, 200 history saves 4.50. At the 99.00 maximum, result deletes took 19.29 and commit 28.30. The smaller 117-change class held 7.42/13.49/14.79 (27 samples).
- **Code:** 293-672 metadata sets per CRAP publish took 1.28 median. At exactly 4,160 changes, hold 34.38, adopt states 11.77, metadata 2.40, commit 20.04. At the 200-change maximum, commit alone took 45.17 of 47.67. The largest Code hold was a different 22,005-change publish: 170.44, including 86.82 state adoption, 10.39 file adoption and 72.82 commit. Overall maximum was Main `ledger` 229.53, including 226.66 invalidation.

**Read in source code, `96a60ba412a8`.** Timing boundaries: `squeal-daemon/src/writer/transaction.rs:run`, `inventory/mod.rs`, `results/{inventory,history,write}.rs`, `journal/shared.rs`, `squeal-code-pass/src/{crap/batch,pass/stage,store/states}.rs` under `rust/crates`. The history digest includes SQL row visits. The separate `hook_read/owner/durable.rs` scan checks ordered keys and hashes metadata and closure bytes. `test_news/{rows,proof}.rs` cover collection and proof. Run 6 reference: `bench/results/2026-12-18-ts-ace84ed8f3eb-vs-rust-96a60ba412a8-default-AMD-EPYC/`, `scorecard.md`, Rust `size-l` cells' `cell.json` and `session-wt0.jsonl`.

**Open:** not determined whether Run 6's 328-599 ms Main reconcile, 340-636 ms Main results or 259-628 ms Code holds stalled in COMMIT or the body. Run 6 logged totals only. Recheck both spans on a host that reproduces the tail. This single leg does not measure a proposed change's speedup or prove that any guard can be omitted.

**Verified by experiment, cleanup (`96a60ba412a8`).** One sandbox created with `boat new --type default --no-env --ttl 7200 --name squeal-prof-ws1 --json`. Deleted after trace collection. Temporary archive and instrumentation removed. Confirmation:

```text
$ boat delete bx_92s9au4p --yes
{"operation":{"attemptCount":0,"completedAt":null,"expectedBy":null,"id":"bdop_37ab2f87dc6044c8b238e8e971c86b02","kind":"sandbox","reason":"explicit","requestedAt":"2026-12-18T08:37:45.894Z","stage":"removing","status":"pending","targetId":"bx_92s9au4p"}}
$ boat info bx_92s9au4p
{"code":"not_found","error":"not found (404). check the sandbox ID with `boat list` (or use `current` if you created one in this shell)","event":"error","status":404}
$ echo $?
1
```
