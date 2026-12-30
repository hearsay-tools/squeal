# Scratch writers (032-61)

## Read ahead (032-714)

`Ahead` reads the rows of one worktree on eight read-only connections, so that
a job or a hook that needs them soon finds them in memory. Give it the ends of
the parts and the read of one part. It returns nothing but a count: the job
still reads for itself. Do not wait for it on a hook's way.

## Lifetime (69)

Under the clone lifetime guard, call `Writers::open(&scratch)?` **once**.
Use `writers.writer(StoreKind::Main)` (or `Code`, `Lint`) for a cloneable
`Writer`. All handles for one database share one queue, thread and write
connection. No ordering or atomicity across databases. Startup is synchronous.
`open_while` also waits for another process's lock (032-592,
[service](../service/NOTES.md)).
It can initialize one file before a later file fails. A failed startup joins
the threads it already started. Do not serve on partial success.

The only disk open takes a `Scratch` and `StoreKind`. Every open rechecks
`scratch.database(kind)?`, then uses existing-only SQLite `NOFOLLOW` without
URI support. Trust [58's private layout](../scratch/NOTES.md), including the
no-concurrent-replacement rule. Only startup can initialize a zero-byte
file, or one cut off after its first page: no version, no table and at most
4096 bytes (032-703, `squeal_store::unmade`, which `squeal start` asks too).
Before that, a kill during nearly all of the creation left
a store that every later start refused. Anything more in the file is somebody's
data and never made again, however damaged. The creation has two syncs per
store, both for that first page; on a slow disk more of them took longer than a
hook waits. The page is WAL from its first write. Tables and version follow as
one commit in the log with `synchronous=OFF`: a loss of power keeps all of it or
none, by the log's checksums, and a checkpoint syncs before it writes the store.
`OFF` ends with the creation and is for nothing else. Use the complete
corresponding section of `test/contracts/store/schema.sql`,
including lazy objects. Set incremental auto-vacuum before the first page,
WAL, foreign keys, NORMAL synchronous and 64 MiB journal limit. Compare file
pragmas, user version and the SHA-256 of sorted schema objects against D5 at
open and **in** the transaction before applying a job or reading evidence.
Refuse incompatible or partial files. No migrations or live-store fallback.

Stop producers first. `writers.close()?` stops intake, drains accepted entries,
closes connections and joins all three threads. It does not need submission
handles or tickets dropped. Drop drains too, but use `close` to see errors.
Release the lifetime guard only afterwards. Shutdown bounds are the queue
capacity, SQLite retry bound and time for each trusted job. No deadline can
safely detach an active SQLite writer. Local filesystem stalls, hung callbacks
and process abort are outside this bound.
`Writer::beats()` moves when a job gets the store and every 1000 steps of a statement,
so a waiter can tell slow work from no work. It says nothing during a COMMIT.

## Journal (67, 68)

- Capture the one pending token and resolved inputs **before** submission.
  `Job::new(root, priority, move |tx| apply(tx, &batch))` takes an owned
  `Fn(&rusqlite::Transaction) -> rusqlite::Result<T> + Send + 'static`.
  `T: Send + 'static`. Use the same stable worktree string across producers
  and incarnations. Keep incarnation and token with the ticket. No socket
  SQL. Trusted internal jobs only: no waits, transaction or connection
  control, DDL, external effects or mutation of captured inputs. No job
  waits on a peer or an engine. The delayed and misbehaving callbacks in
  `tests/writer*` are fault injections.
- `writer.submit(job)` returns `Ok(Ticket<T>)`, `Err(Rejected::Full(job))`
  or `Err(Rejected::Closed(job))`. No waiting for capacity, SQLite or a
  reply. The mutex only protects queue bookkeeping. `CAPACITY` = 64 waiting
  per database plus one active. Keep a full rejection for bounded later
  retry. Closed is terminal. Caller bounds payload sizes and held tickets.
- FIFO per root in acceptance order. Among heads, first `Priority::Edit`
  (edit results or interactive), `Ledger` (tier, ledger, revision),
  `Reconcile` (reconciliation or code), then `Prune`. Oldest wins ties.
  No preemption or splitting. Sustained higher priority can delay a lower
  priority head. Slice separable work before submitting.
- Poll `ticket.poll()` while continuing to step. `None` means pending.
  Consume the first `Some(Completion::...)` once. `Committed(value)` is
  after COMMIT. Only then acknowledge the exact token and publish committed
  notifications. `RolledBack { job, error }` means no transaction started
  or explicit ROLLBACK succeeded, including on an apply panic. Only this
  completion returns the same closure for resubmission. Never rerun the
  engine or rebuild its data for a retry. Limit retries and surface permanent
  errors. A retry is a **new queue entry**. No dependent job in between.
- `Job::new` uses `BEGIN IMMEDIATE`. Only the journal's proven no-op
  revision jobs opt into `BEGIN DEFERRED` (032-82). They validate the
  schema and cursor on the same connection in FIFO order. This relies
  on the single writer and a read-only callback, not a SQLite prohibition
  on writes. Never defer a job that may need a write lock during apply.
- BEGIN retries only SQLITE_BUSY, sleeping 1, 2, 4, 8, 16, 32 ms
  outside the transaction. Seventh busy returns `WouldBlock`. No internal
  replay of the closure. SQLite busy timeout is zero. Failed jobs discard
  the connection. The next job reopens and validates or fails before apply.
- `ticket.settle(deadline)` returns `None` when the write had not begun by then:
  it is withdrawn and never runs. A write that has begun is waited for up to
  30 s more. Prefer it to `wait_until` where a hook's deadline ends the wait.
- `Ambiguous(error)` means rollback was not proven or the reply was lost.
  Never replay. Dropping a ticket does not cancel the accepted write. On
  ambiguity, abandoned reply or failed ack, retire and reseed as below.

### Retirement barrier

**Quiesce all old producers before fencing**, including timers and holders
of `Full` rejections or `RolledBack` jobs. `writer.fence(root)` returns
`Result<Ticket<()>, Rejected<()>>`. Retry a full fence later. Wait for
`Some(Completion::Committed(()))` on each database used. A fence is an
edit-priority FIFO entry, not SQL. It covers all **previously accepted**
entries on that database and root, including active work, dropped tickets,
cloned handles and repeated `writers.writer(kind)` calls. It does not prove
success, prevent later submissions or cover a retry accepted after the
fence. Do not reseed on rejection, timeout or a missing reply.

Then use `writer::snapshot_until(&scratch, StoreKind::Main, deadline, |tx| ...)`
with one `rusqlite::Result<T>` callback for **all** seed evidence. Synchronous,
short, read-only, one pinned transaction. Never hold it across waits. An
error means no seed. `writer::snapshot` remains a single attempt.

After a rollback discards the writer connection, two readers can race to
rebuild the WAL index. Only `SQLITE_BUSY_RECOVERY` (261) at connect, BEGIN or
validation permits another `snapshot_until` attempt. Drop both handles before
backoff (1, 2, 4, then 8 ms), reopen and validate afresh. Stop at the earlier
of the caller's `Instant` and 50 ms from entry. The local cap applies only
to recovery. Never retry plain busy, a callback or COMMIT. The deadline
bounds admission, not synchronous I/O or the duration of a callback.

## Telemetry (69, 71)

`writer.stats()` returns `Stats` per database, no history. `submitted` counts
accepted entries including fences. `commits` counts confirmed job commits
including deferred reads, not changed rows or acquired write locks.
`failures` includes `ambiguous`, `fences` counts completed barriers, `full`
counts capacity rejections. `depth` and `peak_depth` exclude `active` work.
`wait` sums queue residence to dispatch including fences. `busy_attempts`
counts busy BEGINs. `busy` sums their elapsed time including backoff, not
execution or queue time. Both totals are `Duration`. `closed` means intake
stopped, not necessarily drained.

After one second empty, attempt `wal_checkpoint(TRUNCATE)` without waiting for
readers, then `shrink_memory`. That drops what hooks read, so Main waits 30 s
while it keeps a hook's read (032-549), and each commit looks for reads that no
hook used for 60 s (032-1245). The trust in the rows stays: a quiet
edit after a pause withdraws only its own files (032-616). It ends when the
writer's own `data_version` moved during the clean-up, when the observer's moved
after it, or when the store's file is not the one the writer left (inode, size
and times; SQLite does not see a copy put in its place). A checkpoint by another
connection moves `data_version` too, and so ends it. `shrinks` counts successful
maintenance cycles, `checkpoint_busy` counts reader/lock deferrals and
`maintenance_errors` counts errors. `idle` marks a parked writer after that
pass, including if no connection remains. A submission resets it. For allocator
purge, observe all three idle and shrink counters, purge **once** per idle
period, not on each poll. Neither a checkpoint nor a shrink proves an RSS
reduction.

## Damaged stores (032-1124)

`writer::recovery` is for live startup only, before **any** local connection
can still be open. `start` needs it before reading the stop mark. The daemon
needs it for a launch by a hook. It checks for a page too short to be SQLite,
`SQLITE_CORRUPT`, `SQLITE_NOTADB`, or stable's mark naming this main file's
exact device and inode. No full check on the start path. A busy, newer,
unreadable or unsupported store is not evidence of damage.

A deeper page can fail first during registration, before a daily check.
Only the serving daemon arms its store handles. A CORRUPT or NOTADB at
writer open, transaction or snapshot records the exact file in the same
mark format (`found: daemon`) and asks the service to stop. The failed
request can return `Unavailable`. The next owner checks the mark and locks
again before replacement. Read-only CLI snapshots never write a mark.

The native lifetime guard excludes the other native owner. The stable
recovery and existing worktree locks exclude stable owners. Recheck under
those locks. Take a nonblocking POSIX write lock on **every** damaged file
before replacing any. This excludes even an idle WAL connection. A bare open
before SQLite's first lock is not detectable. Never close another descriptor
of that inode in this process while locked: that would drop the lock.
`Scratch::database` revalidates the live layout by stat only.

Build in a private directory on the same filesystem. Require a successful
commit and TRUNCATE checkpoint before moving anything: SQLite close can
hide a failed checkpoint on a full disk. A failure discards only this
attempt's new files. Move the sidecars beside the archive, then atomically
exchange the database with the replacement. No old data is removed.
This is not one transaction across files: a crash can leave separated
sidecars or a staged replacement. Main's `store.recovered` gives the status
note. Stable reports corrupt code and lint stores without moving them. Native
opens both on every launch, so it archives and rebuilds those too, with a
message on stderr. A SessionStart that triggered recovery can report
`unsafe clone layout` and suggest `squeal start`: the greeting still pins
the old inode. The next SessionStart registers and sees intervening edits.
Do not weaken layout validation to hide that first miss.

As in stable, only main gets `integrity_check(10)`. The cleaner looks once
per daemon start, after Ready and a quiet moment. It shares the 24-hour
claim and live holder with stable. The read-only thread runs at lower
priority. Its SQLite progress callback yields on activity, shutdown or after
3 seconds, not a deadline on a blocking filesystem call. No answer gives
back the claim for the next start. A confirmed problem marks the exact file
under the recovery lock and stops the daemon. Only a new owner replaces it.
On a warm 1,097,879,552-byte store (run 52562914470), two reads cost 0.56
and 0.58 CPU seconds in Rust, 0.58 and 0.56 in Node.
