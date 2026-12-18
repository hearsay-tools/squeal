# Pre-Wave 11 WS3: SQL news/guard proof reuse, Edit-post confirmation, and witness replay

**FAIL `4aa7a5d6f3aa83862f821fe1674ce38fde6462f2`** (`cand/032-pre11-ws3`, WS3 delta `926eccefa7..4aa7a5d6f3`). Two proven blockers reported by independent reviewer `@6424.7` (Codex `gpt-6.3-astra` @ `high`). Note: `@6424.7`'s session was interrupted by a false-positive provider content filter after reporting both proven blockers and verification output via progress messages (`f0ce780c`, `c1a3aa5d`); this file transcribes `@6424.7`'s reported findings verbatim for WS3 Repair R1. A fresh independent Codex `gpt-6.3-astra` @ `high` reviewer will perform a full independent review of the repaired WS3 R2 candidate.

## Verification (reported by `@6424.7`)

- Exact pinned SHA `4aa7a5d6f3aa83862f821fe1674ce38fde6462f2`, scope, formatting, lint, typecheck, private checks, and isolated build verified.
- 70 targeted tests passed per Node pairing (Node 26.13.0 and Node 22.19.0).
- Standalone SQLite probe (`Job::new` + consumer fixture) and live `edited_post` hold-end probe reproduced B1 and B2 below.

## Blockers

### B1 (proven): `writer::epoch` uses `total_changes`, missing in-progress `DML RETURNING`

`squeal-daemon/src/writer/transaction.rs` tracks same-transaction cleanliness via SQLite `total_changes`. In a standalone probe using public scratch `Job::new` and the consumer fixture: execute `INSERT INTO consumer_views VALUES (...) RETURNING check_id`, call `rows.next()` once, and keep the cursor open. SQL sees 1 view row, `total_changes` delta is still `0`, cached `Guard::revalidate` returns `true` vs independent full guard `false` on the same transaction, and cached `Read` sees `0` views; only after `DONE` do both guards return `false` and the scan sees `1` view. No DDL or transaction control is involved. This breaks required same-tx parity.

**Repair:** restrict `writer::epoch` cache eligibility to explicitly pre-mutation read-only/guard stages (e.g. `writer::snapshot` read-only transactions and explicit pre-mutation guard checks before any arbitrary callback SQL can execute on a write transaction; always run uncached for ordinary writer callbacks once any arbitrary SQL may have run). Add a regression test with an open `INSERT ... RETURNING` cursor proving cached and uncached `Read`/`Guard::revalidate` agree.

### B2 (proven): same-ledger Edit launch normalization can emit stale hold-end queued-vs-running counts

Reproduced on both Node pairings: seed the new `edited_post` test consumer with `Facts.holds = [{"id":"merge","ended":{"cause":"merge"}}]`. When a real same-ledger Edit starts between `Fresh` and `Confirm`, `Step::recheck` accepts a prepared spoken hold-end line saying `"1 test file queued"` even though the engine is already `Running(RunId(4))`; a fresh re-read of that same blocked flight instead says `"0 test files queued, 1 running"`. Queued and running collapse to `pending` for test news, but NOT in `context/delivery.rs:83-94` -> `squeal-hooks/header/holds.rs:138-151`.

**Repair:** restrict same-ledger launch normalization to phase-independent drafts (where prepared output/hold-end text does not depend on queued-vs-running phase counts), or reproject before offering when those counts differ (never at vote). Add a regression test covering a consumer with an ended hold during same-ledger Edit dispatch on both Node versions.
