# Scratch journal (032-67 for 68 and 69)

## One owner, one registration

Keep `Writers` under the clone lifetime guard and pass the **main** `Writer`
for the same `Scratch`. Serialize owners for each canonical worktree. Cache
`squeal_store::layout::worktree_id_of_real_path(canonical_utf8_root)` outside
the owner's panic boundary. This stable id is the FIFO and fence key, even
if the root goes away. It is not a run id. Supply a new `Registration` with
**restart-unique** `incarnation`, fresh private temp, absolute bundle and
explicit worktree environment on every start. Never derive the incarnation
from the root, time or engine token alone. The engine starts at token 1 and
reuses its own run sequence. Neither the journal nor the engine is a lock.

`Journal::start(&scratch, &writer, reg, now_ms: u64, epoch_ms: i64)` returns
`io::Result<Journal>`. On that root's thread only, it validates the root,
fences earlier accepted jobs and registers identity. The writer connection
must match the validated scratch main path. It reads ledger rows, exact
membership and cursor, trusted local history, merged observations, globs
and growth stamp in **one** read transaction. No open read across engine
start, merge or other wait. Missing proof is not a hit. Unreadable evidence
can fail startup. Never fall back to an empty seed or to a live database.

## Loop

- Use `j.engine()` and `j.engine_mut()` for the [engine's control and drive
  calls](../../../squeal-engine/src/assembly/NOTES.md). Never swap engines,
  ack by hand or use an engine after a journal error. `j` is the sole
  producer. No detached retry or public reply handle exists.
- Call `j.sync_shared()?` before each step without an engine write pending,
  including during a flight and before admission. It also runs at startup.
  A true return revoked readiness and already requested reconciliation.
  Keep driving. While pending, continue stepping for input, cancellation
  and runner polls. A sync attempt then returns `WouldBlock` without mutation.
  Retry after ack, do not claim freshness meanwhile.
- `j.poll(epoch_ms)?` after each step and during waits (e.g. every 5 ms)
  advances at most one queue action. `Progress::Idle` means no pending token.
  `Pending` retains the exact submission or ticket. `Committed(notifications)`
  means that ticket committed, its incarnation and token matched, the engine
  acked once and shared growth was checked. Read `active_tier()` again and
  drive on ack, not just at the previous wake. Return only these notifications
  to a consumer, under the same registration. They describe committed history,
  not necessarily current results. No replay or delivery guarantee on loss.
- For explicit refresh, call `engine_mut().reconcile()` once for the request,
  then wait for `engine().control().ready && !quiet` without a pending write.
  **Immediately before a fresh reply** call `j.refresh_shared()?` and recheck
  engine readiness and quiet. True means drive again. Bound the wait and
  return unavailable if racing growth, failure or a hold prevents completion.
  A last observation isn't a fresh answer. Readiness isn't a pass.

Ordinary sync skips SQLite only at the identical idle `writer.stats().submitted`
watermark sampled **before** an earlier snapshot (no active job and zero
queue depth). Every later write increments submissions before it can commit.
An active job or a queue defeats the shortcut, even between COMMIT and stats
publication. Forced refresh and every successful ack always read a snapshot.
Otherwise an ordinary sync first asks a read connection that the journal keeps
(`writer/reader.rs`, 032-554): the same `data_version`, or the same growth stamp at the
same `schema_version`, in the same file, means that nothing moved. Any other
answer or error drops the connection and takes the validated snapshot below.
This assumes the one writer, no external mutations and 63's monotone stamp.
The check is as of that snapshot, not a lock against later activity.

A local delta advances the applied stamp only if `growth.before` matched.
Otherwise the transaction saw a peer that the engine may not have seen.
On a changed stamp take one pinned snapshot. Use only a complete chain of
committed additions since the journal's stamp in the same writer history
(032-1113, `inventory/replay.rs`). Keep 16 steps of at most 256 KiB charged
each. A gap, oversized step, forgetting mark or recursive promotion without
its directory needs the full union. So do an import, rollback, unknown job
or loss of the writer fence, even at the same stamp on forced refresh.
The Main epoch shares one decoded full report until growth or rest. Only
`Epoch::successor` advances the chain, after commit. Debug tests check a
digest around jobs that claim not to change those rows. The release dev
harness logs per-journal steps, full uses by reason and actual decodes at
retirement. No change to withdrawal in `shared::publish`.

Close the read, call `merge_shared` in step order and only on success adopt
**that** stamp. A peer can also commit between local COMMIT and ack, so a
matching `before` never replaces the post-ack check. Already submitted
results remain history at their own key. Another worktree's result comes in
only with an inventory (`results/NOTES.md`).

## Revision before inventory (032-67 repair 1)

Capture `pending_pass_changed()` with `Write::Revision`. Watch loss, listing
movement and a quiet wake on a named hint or changed environment can
leave the revision number and ledger cursor unchanged.
Conversely, an unnumbered seed or HEAD update can change the ledger alone.
If either changed, the revision job sets this root's `test_file_keys.key`
and `pending` to NULL and withdraws current and pending file and test
states atomically with the ledger. Setup checks are separate.
Do not rely on a later inventory: discovery can fail indefinitely, for
example on bad config.

Only when `pending_pass_changed()` is false **and** the captured ledger
pass is a no-op does the job use a deferred transaction (032-82).
`ledger::apply` still checks the cursor at the job's FIFO position. No
other writer can commit through this queue during that read. A stale
cursor still fails the job. A successful read still counts as a commit
and requires exact ack and forced peer refresh. Growth between commit
and ack can withdraw the key and wake the owner. The 42 quiet commits in
the Wave 6 smoke do not identify their jobs or count row changes.

A look at new paths that finds none of them is such a no-op (032-672). It
follows each run that learns of an absent path, and the listing after a first
part (032-560). When it took every key, a hook had no current result to tell
until the publication, 15 s later in a large repository.
The keys that it leaves still rest on what is absent. A path that appears
later has a number, or a row where there was none. In a nested checkout git
tells nothing, so there the engine forces the withdrawal
(`absent_input_appeared`). It also does for a first look at a path there:
that one is recorded for its place alone, and no stored key names it yet.

Every other pass is conservative for the entire root until the next
publication. The two updates visit this worktree's keys and states, not shared results. No check
is queued by these writes. Membership and its last inventory revision remain
for delisting and restore. `classOf` reads unknown, while `classify` and
late result writes see no matching key. Witnesses cover observations, not
validity. Inventory can revalidate a matching witness without another run.
No cross-root invalidation or inference from a peer's matching key.

## Shared growth before peer catch-up (032-67 repair 2)

In the journal use `shared::publish`, **not** `Delta::merge` alone. In the
same transaction `merge_projects` returns `Growth` and, per project whose
sets grew, what grew: `Files` when only reads of named test files did, `All`
for a startup read or a module's listing (032-525). On actual growth, walk
the compact root/project directory (`worktree_environment_hashes`) once.
Withdraw every other root's keys of those files, or of the whole project for
`All`, and reclassify their file and test states. A file is its project and
path. Key updates seek by root and project. State updates visit the affected
root's states only if a claim was withdrawn. A later result cannot put back
a key. Inactive peers remain unknown until their next inventory.

Two scratch `meta` stamps (decimal, like `dev.inventory.growth`):

- `dev.inventory.project.<project>`: last actual growth. A delayed inventory
  still commits the captured membership, exact evidence and additions.
  After replacing membership, compare its **applied** stamp with the stored
  project stamps **before advancing them**, even when this same job added
  evidence. Withdraw affected keys before local reclassification. The files
  of older growths are not stored, so this takes the whole project. It also
  covers a newly listed project with no rows at the earlier peer commit.
- `dev.inventory.withdrawn.<worktree_id>`: last actual peer withdrawal.
  Recompute on a delayed full replacement. Read on stamp mismatch alongside
  the union, with the files that have no key: the engine withholds those
  until its next publication. Both roots may already know identical inputs. If `merge_shared`
  requests no work but this root lost keys since its applied stamp, request
  one reconcile to restore them. Adopting the stamp consumes that signal.
  This adds no reconcile for an unrelated stamp or repeat report. No refresh
  of keys from a peer, replay loop or per-owner path cache. Continuous new
  growth can still defer a fresh reply.

## Linked folders that nobody reads (032-613)

`linked.rs` keeps one note of its topic for links to a folder that holds the
worktree or is the home folder. It compares what the engine says after each step
with the note in the store, so a start does not say it again. Nothing waits for
it, and a worktree without such a link never writes.

## Failure and retirement

Capture at `pending()` outside SQL. `Revision` applies the whole stage,
including no-ops, with ledger priority. `Inventory` replaces membership,
reclassifies or delists states, binds exact evidence and merges additions
in one reconciliation job. `Results` applies the terminal batch and merges
additions in one job (edit priority for an edit tier, ledger otherwise).
Only adopt a new cursor on a confirmed matching commit. No schema, encoded
key, TS source or frozen metadata encoding changes.

Registration has a 5 s monotonic budget. A submission, retries included, and
a fence have no total budget: they end after 30 s in which the store's writer
made no progress (`Writer::beats`: a job got the store, or SQLite ran 1000
more steps). A slow large write is not a stop (032-546). Poll retries `Full` on subsequent calls. Only certain
rollback with `WouldBlock` (busy BEGIN) allows resubmission, within that time,
same captured job. All other errors are terminal except the pending-write
sync case above. No wait inside SQL. These budgets do not bound synchronous
filesystem work, snapshot cost, engine shutdown or an already accepted job.

Seed and shared snapshots each have a 5 s admission deadline. The writer's
[read policy](../writer/NOTES.md#retirement-barrier) caps WAL recovery at
50 ms within it. Retrying setup does not advance the pre-read watermark or
replay a merge, write or ack. Exhaustion and all other read errors still
fail the journal.

On error including ambiguity, a lost reply or failed ack, **stop**. Consume
`j.retire()` before replacement. It drops unsent retries and tickets, shuts
the engine down and fences accepted writes, even on a shutdown error. Only
`Ok(())` proves both. Treat `Err` as **no fence proof**. On failed start,
unwind or missing proof, after the old owner and all producers are gone,
use `journal::fence(&writer, &cached_worktree_id)` explicitly. Only `Ok(())`
proves the queue drained for that id. Surface shutdown failures separately.
Keep admission charged and do not clean temp or replace on an unproven fence.
Dropping a ticket never cancels a write. Start afresh from durable state,
not the old cursor. `start` fences again, but cannot order future retries.

## Evidence

From `rust/`, with `SQUEAL_NODE` and `SQUEAL_PEER_NODE` set to absolute
22.19.0 and 26.13.0 executables, then reversed:

```sh
~/.cargo/bin/cargo test --locked -j 1 -p squeal-daemon --test journal -- --include-ignored --test-threads=1
```

The tests use real scratch writers, engines and linked roots. In
`tests/journal/recovery.rs` a separate `BEGIN IMMEDIATE` leaves each
unchanged pass at one commit and zero busy attempts. A same-byte inode
replacement still hits seven busy attempts, then withdraws on retry, as
does listing-only movement in `revision.rs`. The cuts stop
or retire the owner before submission or without polling its accepted ticket.
A test-only TEMP trigger makes rollback proof impossible. A separate lost
reply has committed. The peer retry uses a real busy lock and two distinct
runtime imports. The post-commit glob case supplies stored peer markers
because node:test does not report module globs. 64's TS reader checks stale
classification at the inventory cut. `tests/journal/read.mjs` uses the TS
repositories, `classify` and `classOf` at the revision cut and after recovery.
The listing test seeds one observed marker. A fault test holds an accepted
batch past retirement and submits it directly to the result writer, an
ordering the journal fence normally prevents. A TEMP trigger aborts another
revision after a state update to prove the whole transaction rolls back.
`tests/journal/visibility.rs` checks the same reader immediately at peer
growth, after a delayed result and after a delayed inventory, before ack.
It also covers rollback, unchanged keys, duplicate learning and an unrelated
project. Process death belongs to 70. No D15 exception, platform claim
beyond the local run or benchmark here.


032-1176: after a complete inventory is acknowledged, `edits::Edits`
publishes the engine's exact `EditMove` spans once for that revision, before
the owner can answer a hook. It writes one bounded `rekeyed.<worktree>` row
only with a registered consumer. Results do not rewrite it. A native marker
tells the context reader to resolve its open spans from fresh current-key
evidence, including confirmation/re-run results and terminal UNKNOWN. Old
rows retain their legacy interpretation. The small per-consumer edit-progress
cache binds its deadline to the engine incarnation, revision and existing
resolution sequence, so a silent hook does not decode the file map again.
Cache marks consume no news or edit cursor. Attribution-only writes are
`Settlement`, preserving the writer's verified membership mirror.
