# Scratch revision ledger (032-62, for 67)

Only the D5 **main** store from 61. All calls return `rusqlite::Result<T>`.
`tx` below is `&rusqlite::Transaction<'_>` belonging to the caller. Propagate
errors out of the job so the **whole** transaction rolls back. No opens,
commits, retries, waits, schema setup or engine acknowledgements here.

1. After validating canonical paths against `Scratch` and fencing any prior
   incarnation, `register(tx, root: &str, common_dir: &str, is_main: bool,
   at: i64)` records identity and epoch ms and returns the worktree id
   (`String`). Re-registration updates the time, not the identity or evidence.
   No daemon socket or heartbeat here. Conflicting identity is an error.
2. In one snapshot with 63/64 call `load(tx, &id)` for a `Snapshot`. Move
   `revision: i64`, `rows: Vec<(Vec<u8>, Record)>` and `exact: Option<ExactInputs>`
   together into `Seed`. Keep `cursor: Cursor` for this registration. Never
   filter rows, mix snapshots or restore from local path ids. Close the read
   before engine start. Only reconciliation verifies currentness.
3. For one `pending()` token at a time, capture **outside** the transaction
   from the same engine, not a later registration. Captures own the bytes and
   a copy of the precondition. Do not retain a borrowed index across the queue.
   - `Write::Revision(stage)`:
     `Revision::capture(&cursor, engine.worktree(), engine.ledger(), stage)?`.
     Submit `apply(tx, &pass)?`, including unnumbered and quiet passes.
   - `Write::Inventory(_)`: get `engine.inventory_inputs()?` (engine I/O
     result) while pending. `ledger::Inventory::capture(&cursor, engine.ledger(), inputs)?`.
     Submit `replace_exact(tx, &inventory)?` in **the same transaction** as
     inventory replacement, delisting and learned merges. Never merge exact sets.
   - Both jobs return a **new cursor**. Adopt it only on confirmed commit
     for this incarnation and token, then ack once. Result jobs leave it alone.
     Retry the identical capture on certain rollback only. A stale precondition
     is not transient. On ambiguity, stale state or failed ack, retire, fence
     and reload. The cursor does not replace the incarnation/token check.

`serving` (032-393, decision 22294) is the epoch ms that `Journal::start`'s
registration job samples and writes beside `register`, in the same
transaction. Only the serving daemon's engine owner calls `Journal::start`.
It ends told-start grace in hook headers and proves nothing else: no
heartbeat, liveness, eligibility or validation. `ledger::register` alone
never writes it.

## What the proof covers

`meta` keys `dev.ledger.<id>.*` are private to scratch. `stamp` holds a fresh
128-bit SQLite nonce and a digest of HEAD, dirty and raw merge state. The first
pass, a changed head state, a stat or hash delta, or a revision rotates the
stamp and invalidates `exact` atomically with the writes. Even after a crash,
its old proof cannot match the new stamp. Keeping the row lets SQLite reuse
unchanged pages of names at the next inventory (032-1151). A no-op, including
re-reading the same racy record, preserves both: quiet periodic passes need
not lead to another inventory. A path that nothing was known of and that is
absent is a no-op too (032-672): it has no row, and `exact` goes on naming the
inputs of the keys that are stored. Each inventory rotates the stamp
even at identical rows and revision. A stale captured write checks the prior
stamp and revision before any mutation.

`exact` holds hex names in engine order and a SHA-256 proof over the id,
revision, stamp, complete expected row digest and encoded names. Inventory
capture sorts borrowed references by raw path and hashes lengths, bytes, both
stat times, size, inode and hash on the **engine** side. This costs O(n log n)
time and O(n) temporary references. Revision writes only process the delta.
No writer-side full-table scan. `load` verifies against the actual rows, so
missing rows **even before inventory commit** cannot become proof of absence.
This detects incomplete snapshots, not deliberate forgery or rollback of the
whole database. It assumes one ordered owner and the trusted scratch boundary.

Missing, stale, malformed or mismatched proof means `exact: None`, retaining
readable rows for unverified comparison. Only `Some` with a missing member
row proves prior absence. Without it a stopped ignored re-add can remain
lookup-only. SQL errors, an unregistered identity or unreadable record fail
loading, not an empty seed. `Inventory::capture` rejects unobserved members
and a different worktree, revision or HEAD state.

UTF-8 names use `file_hashes` and compact TS `revisions.changes` JSON,
including `ignored` only when true. Size and inode must fit SQLite i64.
Non-UTF-8 names use `raw.<hex>` rows with lossless stat bits and hash, and
`changes.<revision>` with `pathHex` instead of `path`. They never alias U+FFFD.
A raw-only edit still advances the revision; the TS-visible projection is `[]`.
No schema, key input or JS path encoding extension. No live-store compatibility
claim for scratch metadata.

From `rust/`: `SQUEAL_NODE=<absolute node> ~/.cargo/bin/cargo test --locked
-j 1 -p squeal-daemon --test ledger -- --include-ignored --test-threads=1`.
The bundled host case observes two quiet intervals without replacement, then
restarts from committed SQLite evidence and sees the ignored add at revision 1.
It uses in-memory D5 with real git and engine, not 61's queue or a process kill.

## Revisions for the next start (032-783)

`unanswered::load` reads the newest revisions (100, or 4 MiB of changes) with
the marker `refined.<worktree>` in the start snapshot. A number above the marker
has no inventory. The others are read only when a row was left `queued` or
`running`, or after a kill. A store that a stable daemon left is read the same
way. Without a readable marker every revision
counts as listed, as in the stable's `isRefined`.

A clean stop marks each file that waits (`journal/owed.rs`). A kill marks only
the runs that were claimed, so 191 of 195 files were lost (032-885). The stable
marks each file at each edit. Here `dev.ledger.<id>.unfinished` is one number
for the worktree: each inventory sets it, in its own transaction, to the last
revision that an inventory followed before. It stays while the engine has work
of earlier ones (`has_unfinished_work`). Every later revision is a
reason to run a file that reads its paths and has not run since. No write is
added to a hook, an edit's file or a result. A clean stop deletes the number
when its marks name everything.

## The first look (032-1051)

The registration also calls `unlooked::owe`. The row goes away with the first
`Write::Revision` if that one withdraws, or if `engine.unlisted_stand()`; else
with the first whole `Write::Inventory`. Until then the CLI (`look::first`)
calls no stored result current. An install that changed without any file of the
ledger is not seen before the inventory.

Git does not tell of a name that it ignores. So each inventory notes the folders
whose names its keys have, with one digest (`dev.ledger.<id>.folders`), and each
look of the next start compares them until its first whole inventory. Another
name takes all keys back. Without that row, as after a partial inventory, the
first whole inventory is the look (032-1272).

An ignored file that a test read is compared by its stat in the same way
(`unlisted_moved`, 032-1442): once by the first look, then by each look until a
listing has verified it, if the first one found all as it was. That is one stat
for each such file and look, about 3 ms for 1,000 of them. The largest stores
here have 1,500 to 3,500.
