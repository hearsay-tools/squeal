# R6 early challenge: durable plan boundary (032-413)

Source inspection at `d386b6abf201cb8b657f2e3a04a169cd41daf5de`,
2026-12-21. **Early design challenge only. No verdict or approval.**
Scope: 407's pre-planning recovery proposal and its boundary with 397.
The final candidate needs an independent review.

Verification performed, with `GIT_NO_REPLACE_OBJECTS=1` exported for every
shell command:

```text
git rev-parse HEAD
d386b6abf201cb8b657f2e3a04a169cd41daf5de
git status --short
(empty before writing this report)
git diff squeal--v0.1.812 -- src/core/scheduler/batch.ts \
  src/core/scheduler/bootstrap.ts src/core/scheduler/handover.ts \
  src/core/scheduler/refined.ts src/core/store/repos/worktrees.ts
(empty)
```

Document verification: `git diff --cached --check` returned no output;
all local Markdown link targets exist. Only this review file is staged.

Read 032 D3/D15 and status amendments, 011 C4, R6 rows 394/395/397/404/413,
[407](../research/beta-5-r6-unplanned.md),
[401](../research/beta-5-r6-withdrawal.md),
[395](beta-5-r6-handover-early.md), and
[405 F4](beta-5-r6-withdrawal-early.md#f4-ab-need-takeover-and-publication-provenance-not-revision-equality).
Read the committed 394 worker tree `077334821d` separately using `git show`;
its changes are not assumed integrated at the pinned HEAD.

No experiments, installs, tests, builds, live-store or CI access, benchmark,
product/board edits, workers or push. Squeal's session report says no
dependencies are installed and no tests run here. The brief forbids installs
and experiments, overriding the reviewer's usual executable checks.
407's measured outcomes are cited evidence, not reproduced here.
Runtime outcomes and frequency below remain **unverified**. Source facts
and inferred counterexamples are distinguished explicitly.

## F1. A private planned-through number includes TS work Rust never owed

**Read in source:** stable commits the revision, hashes, content re-key and
pending work together (`scheduler/batch.ts:70-95`, `revision.ts:137-171`,
`ledger.ts:829-841`). Stable handover only admits rows with non-NULL pending
(`handover.ts:63-65`). Under lookup-only, baseline misses outside actual
handed/live/rest/held-failure work stay idle (`bootstrap.ts:270-308`). Rust's
private ledger stamp is not updated by these TS paths.

**Inferred counterexample to 407:** Rust completes planning through N. TS
then records and finishes N+1, stopping with no pending work. The proposed
private marker still says N. A new Rust start turns TS's N+1 paths into
edits. Trusted hits hide the mistake; make one reached file a genuine miss
at the new environment/key or newly discovered reach and it runs under
lookup-only without a new edit. Pair an unrelated miss that remains idle.
This changes side effects, not prose, under D15. A current-key hit-only
test would not distinguish the designs.

Initializing an absent marker to latest avoids synthesizing pre-Rust
history. It does not fix a stale marker after Rust has run once. Resetting
an existing marker to latest at every registration loses Rust's real
revision-before-plan cut instead. 404 preserves existing demand; its
`KEYS` (`results/inventory.rs:13-15`) correctly gives `(K,NULL)` no demand.
It cannot manufacture the missing pre-plan obligation.

## F2. Same-revision refinement and takeover do not prove consumption

**Read in source:** `scheduler/refined.ts:61-68` raises `refined.<wt>` after
refinement fails; `refine-apply.ts:97-104` calls that path. Even successful
baseline refinement can skip the same lookup-only miss with no pending row
and then commit `refined=N` (`bootstrap.ts:293-308`). This is refinement
accounting, not a per-file execution or durable queue receipt.

**Inferred loss case:** Rust records edit N and an outstanding Rust-only
record, then dies before planning, with no pending row. TS starts at the
same N, sees no new disk change, skips that miss under lookup-only and
commits refined N. Clear the private record merely because TS refined N,
and the final Rust start loses the edit. The failure-refinement variant
rules out treating refined equality as a successful planning receipt too.
Both need tests, distinct from TS actually queueing/completing the file.

**Read in source, existing takeover evidence:** stable draws a UUID
(`daemon/daemon.ts:274`) and registers it before bootstrap in its registration
transaction (`:811-844`). `store/repos/worktrees.ts:45-92` stores
`daemon-token:<wt>` with start time/version and validates that association.
`setDaemon(null)` (`:135-149`) retains the token and last start/version.
A captured and later validated token change can detect this TS registration
even at the same revision, with tied clocks, and after TS stopped.
Read it with the worktree and recovery records in one snapshot, before a
Rust registration can replace relevant evidence. A malformed, missing or
detached token is not proof of uninterrupted ownership. `registered_at`,
the Rust stamp, or 393's serving timestamp cannot replace this identity.

**Limit:** registration proves neither successful bootstrap nor consumption
of a particular Rust obligation. Clearing on token change loses the case
above. Ignoring token change and treating every old record as fresh edits
can replay work TS actually settled when its settlement evidence is no
longer available. Neither `refined` nor the token settles that distinction.
An equal token also says nothing about a sibling, import or one-shot write.
This is a provenance limit, not a measured indistinguishability proof of
the entire database.

## F3. An outstanding Rust edit record is narrower, with a bounded guarantee

**Inferred design option:** write a root-scoped outstanding record only in
the Rust transaction that appends a numbered edit revision. Retain its
revision identity and original changes, including raw-path changes already
stored under `dev.ledger.<wt>.changes.<N>` (`ledger/revision.rs:71-126`).
Do not create it on registration, first seed, peer withdrawal, a mere stamp
rotation, or an unnumbered Inventory replacement. Record the observed TS
registration identity as a crossing detector, not a completion receipt.

Consume exact records only with the durable plan that decides their work.
Use existing pending rows, including `(NULL,queued)`, for work already
owed by TS/394; the new record is not a second meaning for an idle
`(K,NULL)` row. Read records, ledger, pending and lookup evidence in one
startup snapshot.
Keep the original revision boundaries and old/new changes; one union of
paths loses classification evidence. No reusable claim or current result
comes from the record itself.

The narrow justified guarantee is: **within a validated Rust-only root
lineage, recorded revisions cannot fall out of recovery between their
Revision COMMIT and a matching durable plan.** Recording only Rust's own
appends also avoids inventing TS-only revisions as Rust edits. That is
stronger provenance than scanning `(planned, latest]`, but not complete
mixed-version parity. TS does not read or consume private records.

Across a detected TS registration, retain the distinction between an
unresolved obligation and an automatically runnable new edit. A still-valid
trusted result at the newly proven key can avoid a run; TS pending rows can
prove positive inherited demand. Absence of either is not proof of
consumption. Parent must settle the remaining recovery semantics before
claiming closure: retaining Rust debt until a proven disposition can rerun
previously consumed/pruned work; discarding it on takeover can lose a real
edit. Deferring the ambiguity also does not fulfill automatic recovery.
No option is silently approved by this report.

Pruning is a concrete constraint, not permission to delete a live-key
result for a convenient test. Stable pruning protects live keys
(`store/prune-rules.ts:61`, `prune.ts:284-305`). Use an old key no longer
protected, or an environment change that makes the new key a real miss.
Stable worktree removal deletes revisions/hashes/keys and only its known
meta families (`store/repos/worktrees.ts:19-27,169-177`), leaving unknown
Rust-private records. Recreation at the same root can reuse revision
numbers. Reject orphan/mismatched record lineage; a number or path hash
alone is not root-incarnation proof. Missing or invalid evidence cannot
turn a new first baseline into an edit or silently erase valid owed work.

## F4. Queue capture must follow the actual plan, not precede it

**Read in source:** `journal/batch.rs:95-133` captures Inventory before
submission. `inventory/capture.rs:103-117` captures no fresh queued work.
Only after COMMIT, `assembly/writer.rs:180-190` calls `publish`, which
enqueues in `plan.rs:253-278`. In 394's `077334821d`, `owed_rows()` adds
only inherited debt to capture; new enqueue still occurs at ack. Retirement
handover is not crash durability before retirement runs.

**Inferred failure:** adding a planned marker and current queue capture to
the existing Inventory transaction can commit "planned" with no newly
queued rows. Kill before ack: neither 394 nor a later marker scan owes the
edit. Keep the Revision record until the transaction really makes the
plan's obligations durable.

| Boundary option | Required invariant and limit |
| --- | --- |
| Prepare a plan before Inventory capture | One prepared decision drives both durable keys/queue and eventual in-memory activation. It is not a second independently calculated queue. Inventory adoption can retain/reject inherited evidence inside the transaction (`batch.rs:110`); an optimistic candidate hit must not discharge debt that the committed result rejects. |
| Persist a plan after Inventory ack | Keep the outstanding record through the first commit. A matching Plan job writes intent and consumes only its covered records together. Prevent dispatch/readiness from outrunning that durable handoff. This adds a journal phase and cannot be advertised as the current single Inventory transaction. |

For either option, bind completion to root/cursor, submission token and
the exact captured record set. A late ack for N must not delete N+1's
record. Rollback, refused Inventory, failed discovery, lost ack and
retirement do not consume uncommitted debt. `journal/mod.rs:183-215`
already binds tickets to incarnation/token; preserve that exclusion.
`ledger/evidence.rs:65-75` rotates even a same-revision Inventory stamp.
Do not substitute revision equality for those guards.

**Fresh guard stays:** `hook_read/owner/durable.rs:69-77` requires each
published row's revision/key to match fresh Evidence. Keep current
Inventory revision in `test_file_keys.revision`. Preserve origin revisions
and ordering information separately, never by weakening this check or
leaving old revisions on unresolved rows indefinitely. A record is not
proof that Inventory, planning or validation is fresh.

## F5. Recovery must retain policy and ordering through partial publication

**Read in source:** `plan.rs:262-275` routes baseline reached misses as
`Origin::Edit`, bypassing the non-baseline edit cut. `edit.rs:130-174`
applies that cut only to its supplied new-edit work. C4 requires classifying
each original unrefined revision, including the 10-keyed-path catch-up
threshold, namesakes/direct importers and bounded edit slots. Ten unrelated
one-path edits are not one ten-path catch-up revision. Inherited backlog,
manual batches and promotions are not all edit work either.

**Inferred requirement:** restore revision-specific classification through
the existing scheduler rather than seed only `changed` and accept baseline
`Origin::Edit` for everything. Re-resolve current reach before queueing;
newly discovered reach beyond stable's stored index remains 407's explicit
D15 question. Decision 16784 authorizes a saved-snapshot restart edit,
not every newly listed baseline miss. A changed-back path can hit its old
trusted key and need no run; cancelling two change records by net hash
alone can instead erase real work when that key has no result.

**Read in source:** tentative publication enqueues no misses but clears
`changed` (`plan.rs:253,282`). Leaving dormant sets baseline and discards
the scan (`remote/dormant/mod.rs:124-133`), without reconstructing the
paths. The remote gate can also clear `changed` and bases its first wake
on dirty HEAD/relevant listing (`remote/mod.rs:186-205`).

**Inferred tests:** retain the durable edit through a tentative Inventory,
including a file with a usable tentative key and another unresolved file.
A subsequent full Inventory/wake must recover it without another prompt.
Also test recorded debt after the worktree has become clean at HEAD.
Merely leaving a private record on disk does not prove a dormant engine
will revisit it or wake appropriately. Do not repair this with a universal
remote wake, a validation launch while stopped, or withdrawal-as-demand.

## Dispatch cuts and smallest ownership boundaries

Tests below are proposed, not run. Observe durable rows, actual executions,
provenance and lane/order, not only successful CLI exits.

| Cut/control | Required distinguishing assertion |
| --- | --- |
| Before/after Revision COMMIT, before Inventory | A recorded edit with prior `(K,NULL)` survives; unrelated idle miss stays idle. Repeated deaths preserve the same obligation. Pair rollback and first-ever baseline. |
| Inventory COMMIT before ack; plan COMMIT before ack | No acknowledged or consumed edit without durable intent/disposition. Lost ack plus restart must neither lose work nor replay a completed trusted result. |
| TS-only N+1 between two Rust starts | Completed/no-pending TS work does not become new Rust edit work. Include an affected miss, not only trusted hits. |
| Rust outstanding N, TS at N | Lookup-only skip and failed-refinement cases must not be called consumption. Separate a real accepted completion. Repeat tied clocks with distinct tokens and after TS stop; malformed/missing token is uncertainty. |
| N plan captured, then N+1 admitted | Late N ack consumes only N. Repeat two edits to the same path and changed-back content, with and without a trusted hit. |
| Root removal/recreation and unavailable old results | No orphan record makes a first baseline run; protected live-key results are not pruned artificially. State the unresolved takeover disposition explicitly. |
| Peer growth and one-shot/result races | Sibling withdrawal alone creates no edit record; peer hit suppresses a duplicate only if accepted/trusted. Original K result after K2 cannot clear K2 debt or make NULL current. |
| Dormant/tentative, held, blocked, delisted, unmade | No early consumption on partial publication or borrowed claim. Recover eligible debt on a later valid plan; no validation while stopped. An unresolved neighbor cannot stall unrelated ready work. |
| Classification | Original 9/10 keyed-path boundary, ten separate one-path edits, failing/direct/transitive ordering, namesakes and missing runner affected answer. Pair inherited backlog and manual work; preserve earned ordering without restoring dead promotions. |

The narrow pre-planning owner needs daemon `ledger/revision.rs` (record
with the append), one private recovery codec beside `ledger/`,
`journal/mod.rs` startup snapshot, and the consume/queue boundary in
`journal/batch.rs`. Engine startup/plan/writer helpers must carry and consume
that exact evidence. No change to 404's withdrawal SQL, hook reads, waiter,
schema, public protocol, runner wire or key format follows from this work.

397 should own the already-planned side: eager queue persistence at every
queue mutation that must survive death, cancellation/requeue, result/claim
settlement and priority/batch inheritance. Reuse 394's committed recovery
and retirement paths; do not build a parallel owner. Allocate Inventory
capture and journal/engine plan changes together or agree their typed
prepared-plan handoff before either worker edits them. Persisting only at
retirement or the first startup Inventory cannot cover mid-life kill.

**Contract classification and remaining decisions:** a private non-key-feeding
meta record can avoid D3 schema/key/wire changes; it still needs explicit
writer, versioned decoding, root lifetime and mixed-writer semantics.
Changing TS to consume it, adding triggers/tables or changing public
encodings is a separate allocation and D3 assessment. Preserve D15's
execution, ordering and uncertainty contracts. Parent must decide the
mixed-TS ambiguous disposition, newly discovered reach and exact durable
plan phase before calling this boundary closed. No scope or parity waiver
is implied by a smaller Rust-only implementation.
