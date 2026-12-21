# R6 revision committed before planning (032-407)

Researcher, 2026-12-21. Source at `77c3342ab2c63ec2f657da970c289bacff7fa15a`.
Stable read at `squeal--v0.1.812` (commit `ace84ed8f3`) through `git archive`.
394 work in progress was **not** read. This file covers only the cut between
a committed Revision and the plan that would queue its work. Queued and
claimed work owed by a predecessor stays 394's.

Experiment: one disposable Boat `large` sandbox (8 vCPU, BogoMIPS 7099.99),
12:56 to 13:05 UTC, deleted afterwards. `git archive 77c3342ab2` plus one
throwaway test module (not committed, described below). `HOME`, all XDG
dirs, `TMPDIR`, `RUSTUP_HOME` and `CARGO_HOME` lived under one work directory.
Rust 1.100.1, `pnpm install --frozen-lockfile` (pnpm 12.15.0), the committed
`plugins/claude-code/dist`, Node 26.13.0 and 22.19.0 from nodejs.org, each as
`SQUEAL_NODE` with its own `bin` first on `PATH`, then reversed. No daemon,
user settings, CI, benchmark or full suite.

## Questions answered

| # | Question | Answer | Tag |
| --- | --- | --- | --- |
| 1 | Does a stop after the Revision COMMIT and before planning lose the edit? | Yes. 2 of 2 runs per Node order. Control without that COMMIT runs it | verified by experiment, read in source |
| 2 | When does stable persist pending? | In the same transaction as the revision row, the stat cache and the content re-key | read in source |
| 3 | Does `handover.ts` ever use an open move without a pending row? | No. Moves only classify rows that are already pending | read in source |
| 4 | Is this 394's queued or claimed work? | No. No queue entry ever existed. It is also not 404's case: the row was `(K,NULL)` | verified by experiment, read in source |
| 5 | Can unchanged unrelated misses stay idle? | Yes, today and under the repair below | verified by experiment |
| 6 | Smallest repair | A durable "planned through" marker plus the unplanned revisions' paths seeded as edits at start | inferred from source |
| 7 | Human decision needed? | No for parity. Possibly one D15 question, see Open questions | inferred |

## Findings

**F1. Stable writes the work with the revision.** `core/scheduler/batch.ts:16-21,70-96`
`reconcileBatch` runs `commitBatch` (revision row and stat flush),
`rekeyContent` and `ledger.commit()` in one `store.transaction`.
`rekeyContent` (`revision.ts:137-171`) settles every re-keyed file with
`queueMisses` unset, so a miss is enqueued under any policy
(`ledger.ts:444-452`). `#write` then stores `pending: file.phase` for each
dirty row (`ledger.ts:829-840`). 011 C4 states this split: "the revision
row, the stat cache flush, the content re-key ..., their `queued` pending
phase ... are written in one transaction". Read in source.

**F2. Stable handover needs the pending row.** `handover.ts:63-66` skips
every row with `pending === null`. `open` moves only set the range and the
group of a pending file (lines 65, 74-87). A move alone never creates work.
The start's `unseen` revisions (`bootstrap.ts` `scan`, from `readRefined`)
are reach for classification. Under `lookup-only` their misses stay idle
(`holds`, `queued` filter in `baseline`) unless a row is pending, a rest
resumes, a dormant edit is live or the fail is held. Read in source. So
stable keeps this edit only through F1's row, and 011 C4 requires it:
"a revision it recorded and never refined" is predecessor work.

**F3. Rust's Revision job withdraws without intent.** `journal/batch.rs:36-93`
applies `ledger::apply` (stat rows, the `revisions` row, a new stamp,
`exact` deleted; `ledger/revision.rs:132-147`) and `KEYS`
(`results/inventory.rs:10-11`: `key=NULL,pending=NULL`) together. No
`queued` is written anywhere in daemon source. Planning happens only at the
Inventory ack: `ack_with_retained` calls `publish` (`assembly/writer.rs:181-190`),
and `publish` decides `enqueue` (`assembly/plan.rs:205-285`). The only
record of the edit after the COMMIT is the in-memory `changed` set
(`writer.rs:343-346`). Read in source.

**F4. Restart cannot see the edit again.** `Journal::start` seeds the
engine from the ledger rows, which already hold the new hash
(`journal/mod.rs:92-104`). `Seed` carries no pending and no unplanned
revisions. `Staged::diff` finds equal hashes, so no numbered revision and an
empty `changed` (`revision/mod.rs:247-259`). The first `publish` has
`baseline` true and `edited` false, so `lookup-only` skips the miss
(`plan.rs:263-265`). Decision 16784 cannot apply: the saved snapshot
already contains the change. Read in source; F5 shows it.

**F5. Experiment.** Repository with `x.test.mjs` and `y.test.mjs`, default
`lookup-only`, `nodeTest`. Daemon A starts (nothing runs), a live edit of
`x` runs once (pass at K1), A retires. Daemon B starts idle, holds dispatch,
`x` gets a failing body, `reconcile` then `step` stage Revision 2. The cut
varies. Daemon C then starts with no edit and drives to ready plus 5 s.

| Cut before stop | Durable `x` at stop | C: `x` current / fail / phase | news | runs | `y` |
| --- | --- | --- | --- | --- | --- |
| Before Revision COMMIT (control) | `(K1,NULL)`, rev 1, revisions 1 | yes / fail / Settled | 1 | 2 | idle, no result |
| After Revision COMMIT | `(NULL,NULL)`, rev 1, revisions 2 | no / no / None | 0 | 1 | idle, no result |
| After Inventory ack (queued in memory) | `(K2,NULL)`, rev 2, revisions 2 | no / no / None | 0 | 1 | idle, no result |

Same outcome on Node 26.13.0 with 22.19.0 as peer and reversed, twice each.
C's key for `x` moved to K2 in every case. The third row is 394's queued
work, recorded only to place the boundary. Verified by experiment.

**F6. The cases the brief lists.** Read in source unless tagged.

- **Previously keyed edit**: F5. A prior result is not needed; the zero
  result variant was already shown by 362.
- **First start**: the seed pass is unnumbered, so nothing is lost by it.
  An edit during the first discovery is numbered, sets `changed`, and is
  lost the same way if a stop lands before the first publish. Inferred.
- **Failed start**: a start Revision that proves a stopped-time change
  (16784) commits before Inventory. A discovery error, host loss or journal
  error then retires the owner (`journal/NOTES.md`, Failure and retirement).
  The next start sees no change. So 16784's own evidence is consumed by an
  unfinished start, repeatedly. Inferred from F3 and F4.
- **Catch-up**: same loss. Order differs too: at `baseline` every edited
  miss is `Origin::Edit` (`plan.rs:270-275`); the edit cut and
  `EditCatchUp` apply only when `!baseline` (`edit.rs:130-170`). Stable
  classifies each unrefined revision by `affected` (C4 step 4, `reachOf`).
- **Sibling**: each root has its own ledger and revisions. A peer's
  withdrawal (`Invalidation::project`) is not a revision of this root and
  needs no recovery. A K2 hit stored by a sibling is a trusted lookup, not a run.
- **Tentative**: `publish` enqueues nothing while tentative but still clears
  `changed` (`plan.rs:253,282`). Whether a later wake re-derives the edit was
  not traced. Not determined, because the wake path through `poll_dormant`
  and `leave_dormant` was not followed to its publish.
- **Unrelated misses**: the `baseline && !warm && !edited` gate keeps them
  idle (F5, `y`). Any repair must seed only the unplanned revisions' paths.

**F7. The hook guard constrains the encoding.** `hook_read/owner/durable.rs:69-77`
rejects a Fresh cut unless every row of the root has `revision` equal to the
evidence revision (the ledger number) and `key` equal to the engine's
`verified_key()`, NULL only for an unkeyed file. In F5's window the rows sat
at revision 1 while revisions reached 2, so reads there fail closed, which
is correct. A repair that keeps a predecessor's revision on unresolved rows
(stable's 011-491 shape) would fail every Fresh read until all are resolved,
and forever for a row that never resolves. Keep the origin revision outside
`test_file_keys.revision`. Read in source; effect on hook output not traced.

## Recommendation

**Exact C4 parity, no new decision: a durable plan marker.**

1. Rust-private scratch meta `dev.ledger.<id>.planned` (decimal revision).
   No schema, key input or TS meta change (D3). The registration job sets it
   to the current latest revision only when absent, before any Rust
   Revision job.
2. Advance it to N only in the transaction that makes revision N's plan
   durable. If 394 writes queued intent in the Inventory transaction, the
   plan must be computed before capture and the marker goes there. If the
   plan stays at ack, add a plan job after `publish` that writes intent and
   the marker together. Never advance on a tentative publish, a failed or
   refused Inventory, or retirement.
3. At start, read the `revisions` changes in `(planned, latest]` in the same
   read snapshot as the ledger rows. Pass their paths in `Seed` and put them
   in `changed` before the first publish. They then queue as `Origin::Edit`
   at the new keys after lookup, under `lookup-only` too. Trusted hits,
   blocked, delisted and unmade keys follow the existing `publish` branches.
4. Do not touch the 401/404 `KEYS` rule for this: an idle `(K,NULL)` row
   has no intent to keep.

This also covers F5's third row for edit-caused work, since the marker lags
until intent is durable. It does not cover backlog, inherited, re-run or
claimed work, which stays 394's.

Rejected: writing `(NULL,queued)` for `impact.affected` in the Revision
transaction, as stable does. It needs a published index, so it fails at
restart and on any whole-root withdrawal, and it misses 16784's start
revision. It may be added for status visibility, not as the only record.

**Discriminating tests**: F5's three cuts as daemon journal tests, plus a
start that fails after its start Revision then a clean start; a catch-up
revision of 10 or more keyed paths; a sibling root at the same time; a TS
0.1.812 predecessor that left a revision unrefined (expect its pending rows,
not the marker, to carry the work); repeated stops before any publish.

## Open questions

- **D15 scope.** Stable queues only the files its stored index reached (F1).
  The marker also queues reach found only by the new inventory, such as a
  newly listed test file. This matches 16784's intent but extends its
  wording ("against this worktree's last saved snapshot"). Parent or human
  to confirm.
- **Catch-up order at baseline** (F6) is a scheduling-order difference that
  16784's start path already has. Owner: engine `plan.rs`.
- Tentative publish clearing `changed` (F6) needs its own trace.
- With a TS predecessor, Rust has no marker; this relies on 394 importing
  TS pending rows. TS writes `refined.<id>`, which Rust never writes.

## Sources

- 011 C4 (step split and "Explicit checkpoints", amendments 011-30, 011-491,
  decision 16784), 032 D3, D15, `tasks/beta-5-r6.md` 394, 395, 404,
  `research/beta-5-r6-stop.md`, `beta-5-r6-withdrawal.md`,
  `beta-5-r6-idle-wake.md`, `reviews/beta-5-r6-handover-early.md`.
- 0.1.812: `src/core/scheduler/{batch,revision,ledger,handover,bootstrap}.ts`,
  `src/core/revision/reconcile.ts`.
- `77c3342ab2`: `rust/crates/squeal-daemon/src/{journal/{mod,batch}.rs,
  journal/NOTES.md,ledger/{mod,revision}.rs,ledger/NOTES.md,
  results/inventory.rs,inventory/{mod,capture}.rs,hook_read/owner/durable.rs,
  registration/evidence.rs}`, `rust/crates/squeal-engine/src/assembly/{writer,
  plan,edit}.rs`, `revision/mod.rs`, `assembly/remote/dormant/mod.rs`.
- Probe: `squeal-daemon` test module `journal::unplanned` built on
  `tests/common/engine/journal.rs` (`Repo::init`, `drive`, `commit`), run
  with `cargo test --locked -p squeal-daemon --test store_and_engine
  journal::unplanned -- --include-ignored --test-threads=1`. Throwaway and
  not committed (brief). Available on request.
