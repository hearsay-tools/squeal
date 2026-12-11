# Start writes: a cheaper dormant-start clear (025-60) and what holds `serving` (025-61)

Research for spec 025, 2026-12-11. Brief: `start-writes-brief.md`. Squeal at `c806ca5599` (0.1.787, main), its own repository as the project, one boat.dev sandbox.

**Answer in one line:** the clear costs 2.06 s, and 1.66 s of that is one statement shape: `INSERT OR REPLACE INTO known_states` on a table with triggers (92 µs a row). The same rows written as an upsert (`ON CONFLICT DO UPDATE`) take 0.58 s instead of 2.05 s on a store copy, with identical rows, the same marker move, and no change for any reader. `serving` waits because the watcher's start reconciliation queues on the scheduler lock behind the listing's apply turn (2.8 s; the listing took the lock first in 20 of 20 traced restarts). Serving before it moved `serving` from 9.5 to 5.0 s, but a named wait still ended only 1.7 s earlier.

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | The clear's cost, split | 2,058 ms transaction (runs 2 to 8). Statements 1,929 ms: `known_states` REPLACE 1,655 (18,067 rows); `known_states` read 67; results reads 59 (2,756); check ids 99 (2 × 18,067); key rows 39 (2,044); COMMIT 6. JavaScript about 130 ms. On a store copy: the triggers' presence 2.0 s, partial indexes under 0.3 s (inside the run spread) | verified by experiment |
| 2 | Cheaper writes with the same rows | Upsert in the states repository: 582 ms (−1.47 s). One set-based `UPDATE` per table: 52 ms (−2.0 s). The same plus marker triggers dropped and remade in the transaction: 40 ms. Per-row `UPDATE`: 102 ms. Every variant ends with identical rows. Recommend the upsert | verified by experiment (times, rows); reader safety read in source code |
| 3 | What holds `serving` | The change feed's start awaits its reconciliation pass. The pass's batch needs the scheduler `Mutex`, which "applying the dormant listing" holds for the whole `dormantLookup`. It is a promise wait on the lock, not the main thread | verified by experiment (lock trace), read in source code |
| 3 | Serving before the lookup | `serving` 5.0 s instead of 9.5 s. Plain status unchanged (it never waited). Named wait ends 9.3 s instead of 11.1 s. A start-scan marker written earlier is a semantic risk | verified by experiment (estimate build), inferred (risk) |

## Setup

- **Machine:** sandbox `bx_qespwje6`, `default` (4 vCPU, 8 GB), BogoMIPS 6290.54 (family 26, model 2), the class of both earlier restart probes. 200 × 4 KiB `dd oflag=dsync` in 0.107 s (0.54 ms each). No tmpfs, no eatmydata; only the probe ran.
- **Store:** one `squeal run --all --wait` (2,807 s, 9 known failures, 1 unknown file). 2,756 test files, 24,768 known states in the worktree.
- **Path:** (b1), the dormant stack with the dormant listing (`pools.json` with two `.invalid` ssh pools, plus the verified-machine `meta` row), as in `restart-profile.md`.
- **Builds:** `~/b` had `instrument.py` (copied from `probes/restart-profile-after/`) and `instrument-sw.py`. The latter adds statement timing inside `deferredStart`'s commit, a trace line per scheduler lock turn, and feed and loop marks. `~/bp` is the same build with `SW_SERVE_FIRST=1`, where the feed's start does not await its pass. That build is an estimate only.
- **Order:** 8 restarts of `b`, then the store copied as the next restart finds it, then 56 write-variant runs on copies of it, then 6 restarts of `bp`, then 3 + 3 restarts with clients. 15 more variant runs followed.

## Q1: what the 2.1 s is

`verified by experiment`, in the daemon (`raw/deferred-stmt.txt`, `raw/marks.txt`). Medians of restarts 2 to 8:

| Part of `deferredStart`'s commit | ms | Rows or calls |
|---|---:|---:|
| Whole transaction (`tx`) | 2,058 (1,962-2,413) | |
| Key rows, `INSERT OR REPLACE INTO test_file_keys` | 39 | 2,044 (712 were null already, skipped by 025-51) |
| **`INSERT OR REPLACE INTO known_states`** | **1,655** (1,579-1,858) | **18,067**: 92 µs each |
| `knownStates.list`, one read of the worktree | 67 | 1 |
| `results.byKey` select and touch, at null keys | 62 | 2,756 each |
| `ensureCheckId` (insert-ignore, then select) | 99 | 18,067 each |
| COMMIT | 6 | |
| JavaScript outside statements (`tx` minus statements) | about 130 | derive, `sameState`, maps |

**Rows:** the long-write log counts 40,224 rows:
- `known_states`: 18,067;
- `test_file_keys`: 2,044;
- `meta`: 20,111 marker upserts, one per row written, fired by the triggers;
- 2 more `meta` rows.

`state_born` and `checks` get none. 6,701 of the 24,768 states were already `stale` or `unknown`, and the sink skipped them. The brief's 48,324 rows were 0.1.785's, before 025-51 and on another fill. The first restart of the series came after the fill's local daemon: 55,050 rows in 3,630 ms.

**Split by removing a cost**, on store copies. `verified by experiment`, `raw/variants.jsonl`, 5 interleaved runs each. The probe reproduces `Ledger.#write`'s key rows plus `sink.refresh`, and writes all 2,756 key rows.

| Variant | Median ms (range) |
|---|---:|
| As the daemon (`sink`) | 2,374 (2,038-2,628); 2,052 (1,980-2,127) in the second batch |
| Without the 6 states-marker triggers | 1,963 |
| Without the 2 birth-mark triggers | 2,144 |
| **Without all 8 triggers** | **353** (323-431) |
| Without the partial indexes (`known_states_non_pass`, `known_states_import_origin`, `test_file_keys_by_key`) | 2,085: inside the spread |

The trigger bodies are cheap. The set-based `UPDATE` below fires 62,469 row changes, triggers included, in 52 ms. The cost is the REPLACE statement on a table that has any trigger: either kind alone costs nearly all of it. Why SQLite's REPLACE path is about five times slower then than an upsert with the same triggers was **not determined**: SQLite's source was not read, and no other source was named.

## Q2: cheaper writes of the same rows

`verified by experiment`: times on store copies (`raw/variants.jsonl`, `raw/variants-upsert.jsonl`, 5 runs each). Every variant was checked after its write against the sink's result, with SHA-256 digests of:
- every `known_states` column;
- every `test_file_keys` row;
- `state_born` with its `sqlite_sequence` (24,768 in all);
- the trigger definitions;
- whether the states marker moved.

All matched.

| Variant | ms | Changes (with triggers) | Reader of this or an earlier release could see a different state? |
|---|---:|---:|---|
| Now: sink, per-row `INSERT OR REPLACE` | 2,052-2,374 | 41,646 | (baseline) |
| **A. Sink unchanged; `knownStates.upsertMany` writes `INSERT ... ON CONFLICT (worktree_id, check_id) DO UPDATE SET` every column** | **582** (566-594) | 59,713 | **No.** One transaction as now, so a WAL reader sees the store before or after, never between. Same row values. The marker moves by the `UPDATE` trigger (twice per row, the last value random), so a holder of the old value reads again, as now. A new state still fires the `INSERT` triggers (birth mark). An existing one keeps its mark; REPLACE's insert trigger was a no-op for it (`state_born` sequence unchanged). Earlier releases keep writing with REPLACE, and the triggers fire for both. Only the rowid differs: REPLACE gave each row a new one. No reader orders `known_states` by rowid: the one rowid batch, the prune of a removed worktree, deletes rows nothing writes. |
| B. One `UPDATE` per table for `deferredStart`: validity `CASE WHEN outcome = 'unknown' THEN 'unknown' ELSE 'stale' END`, `pending_phase` NULL, keyed checks only | 52 (49-61) | 62,469 | No, for the same reasons. But it writes the no-key branch of `classify` (`derive.ts`, "the one validity rule of a check") a second time, in SQL, and bypasses the sink's checkpoint and hold handling (empty at a start, `inferred`). |
| C. B, with the 6 marker triggers dropped and remade in the transaction and the marker moved once | 40 (30-75) | 20,824 | Not in rows or markers: every committed snapshot has the triggers. It is DDL on a shared store: every other connection re-prepares its statements after the commit (first read 4.5 against 4.0 ms here). Saves 12 ms over B. Not worth it. |
| D. Per-row `UPDATE` of validity and phase | 102 (90-127) | 62,469 | No, as A. It shares B's duplicated rule. |

**Recommendation: A.** It saves about 1.5 s of the 2.1 s start write, and the write-lock hold drops with it. No reader changes, no SQL copy of the validity rule, no DDL. It covers every `known_states` write, not just this one: the dormant lookup's slices and the baseline's commits re-apply about 24,000 results a start through the same statement. That they save in the same proportion is `inferred`, not measured. B saves another 0.5 s on top, at the price of a second validity rule. Keep it in reserve. The key-row REPLACE (39 ms) has the same shape but is too small to matter.

## Q3: what `loop.start` waits on

`verified by experiment` (`raw/lock-timeline.txt`), restarts 1 to 8 of `b`, medians, ms from process start:

| Event | ms |
|---|---:|
| scheduler start frees the lock (`deferredStart` committed) | 4,736 |
| feed watching (watch spec built, backend subscribed) | 5,078 |
| **listing's apply turn takes the lock** (`dormantLookup` begins) | **5,291** |
| feed's start pass delivers its batch (30,763 paths); it asks for the lock | 6,580 |
| apply turn frees the lock; the batch takes it at once and runs 17 ms | 9,608 |
| `feed.start` returns, `loop.start` returns, `serving` | 9,644 / 9,658 / 9,662 |

The batch waited 2,826 ms (2,577-3,404) for the lock. `serving` came 41 to 62 ms after the apply turn ended in all 11 restarts of `b` (8 plus 3 with clients). In all 20 traced restarts, `bp` included, the listing took the lock first: the listing call took 0.56 to 0.77 s, while the feed's pass needed 1.5 s after its watch was made. The main thread was not what held it: the lookup's `trackUntracked` idles for about 1.9 s inside the turn. The chain, read in source at `c806ca5599`:
- `Feed.start` awaits `this.reconcile("interval")` (`src/core/watcher/change-feed.ts`);
- the delivered batch goes to `onBatch`, which calls `scheduler.handleBatch` (`src/core/daemon-loop/index.ts`);
- that calls `#lock.run` (`src/core/scheduler/scheduler.ts`);
- the lock is held by `DormantListingTask.launch`'s `ports.lock.run(...)`, "applying the dormant listing" (`src/core/scheduler/dormant-listing.ts`).

### Answering before the lookup

The estimate build (`bp`) returns from `feed.start` without awaiting the pass (`raw/lock-timeline.txt`, `raw/clients.txt`):

| | Now (`b`) | Serve first (`bp`) | Tag |
|---|---|---|---|
| `serving` | 9.53 s median (8.45-11.07, runs 2-8) | **5.01 s** (4.66-5.27, 6 runs) | verified by experiment |
| Lookup's apply turn ends | 9.61 s | 9.29 s: not delayed | verified by experiment |
| Plain `squeal status` | 0.22-0.63 s at any moment; it reads the store and never waited for `serving` | the same | verified by experiment |
| What status shows during the start | Before the clear commits (3 s): the old state. From about 4.5 s to the lookup's last slice: "not current: 2756 of 2756 test files (2756 unknown)". Then the lookup's result | the same | verified by experiment |
| Named wait (`status --wait 20000 <path>`) launched at `serving` | ends 11.06 s from spawn (10.51-13.25) | ends **9.33 s** (9.04-9.50) | verified by experiment |
| Hook writes | The 2.1 s clear holds the write lock before `serving` either way. The lookup commits in 14 slices of 19 to 87 ms, between which other writers get the lock | unchanged; the daemon's own post-start writes (scan mark, shared reader, code pass) move into the lookup's window | read in source code, marks |

Every daemon request except `requestHold` and `requestResume` awaits the start (`#gate().starting`, `src/core/daemon/running.ts`). So `serving` is the first answer of any request. A named wait does not gain the full 4.5 s. Its `requestSync` runs `loop.reconcile()`, whose pass also needs the lock, so it answers after the lookup either way. The named wait also tried to wake the dormant stack in both builds (the `.invalid` pools were unreachable).

**Risk (`read in source code`, `inferred`):** `#run` writes `markScanned` after `loop.start` (`src/core/daemon/daemon.ts`). A session registered after it is recorded as scanned (`scannedDaemon`, `src/core/delivery/registered.ts`), which "none of the files changed here" relies on. Today the mark follows the start pass, which holds edits made while the daemon started. Serving first writes it before that pass is delivered. A design that serves first should keep the scan mark after the start pass.

**A smaller change, not run (`inferred`):** let the listing's apply turn wait until the feed's start pass is delivered. Then `serving` comes at about the batch's arrival, 6.6 s (−3.0 s), the scan mark stays after the pass, and the lookup ends about 1.3 s later.

## Open questions

- Why SQLite's REPLACE on a table with triggers costs about 92 µs a row against 19 µs for an upsert. Measured, not explained.
- What A saves in the dormant lookup's slices and the baseline's commits (inferred proportional, not measured).
- Whether the scan mark's order (risk above) matters in practice. No session registered during the window in this probe.
- After every (b1) start, 925 of 2,756 files stay not current (712 unknown: their lists are not proven here; 213 stale: lookup misses). The 213 are the recheck misses `restart-profile.md` left open. No wrong verdict was seen: status names them unknown or stale.

## Sources and data

- **Code read at `c806ca5599`:**
  - `src/core/scheduler/bootstrap.ts` (`deferredStart`, `dormantLookup`), `ledger.ts` (`#write`, `#refresh`, `changedRows`), `scheduler.ts` (`start`, `#handleBatch`), `mutex.ts`, `dormant-listing.ts`, `runner-wake-listing.ts`;
  - `src/core/state/sink.ts`, `derive.ts` (`classify`, `stateWithoutResult`, `sameState`);
  - `src/core/store/repos/states.ts` (`upsertMany`), `repos/test-files.ts`, `write-markers.ts`, `state-born.ts`, `schema.ts`, `connection.ts`, `prune.ts`;
  - `src/core/watcher/change-feed.ts`, `src/core/daemon-loop/index.ts`, `src/core/daemon/daemon.ts` (`#run`, `#requests`), `running.ts`, `bootstrapped.ts`, `src/core/delivery/registered.ts`.
- **Probes and raw tables:** `probes/start-writes/` (README).
- **Daemon logs** of all 20 restarts, with every mark, trace and statement line: [sw-logs.tgz](/p/squeal/tasks/12de01b0-2882-4d04-98cc-77b0230c644e/files?artifact=68f0b80b-5e00-418e-9683-5798bd031237).
- **Sandbox** `bx_qespwje6`, 07:30:04 to 08:38:41 UTC: 4,117 s of `default`, about $0.04, inside the plan's hours. Deleted.
