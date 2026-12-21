# R6 early challenge: durable queue and exact idle scope (032-418)

Source inspected at `6963505ea31f8b060016021ab8eb417076af5d25`,
2026-12-21. **Early design challenge only. No verdict or approval.**
The final candidate needs an independent reviewer.

## Evidence and bounds

Every shell command exported `GIT_NO_REPLACE_OBJECTS=1`.

```text
git rev-parse HEAD
6963505ea31f8b060016021ab8eb417076af5d25
git status --short
(empty before writing this report)
git diff squeal--v0.1.812 -- src/core/delivery/turn.ts \
  src/core/store/repos/worktrees.ts src/core/store/repos/test-files.ts \
  src/core/scheduler/ledger.ts src/core/store/write-markers.ts \
  src/core/daemon/daemon.ts
(empty)
```

Read the R6 common rules, 397/415 disposition and 418, 032 D3/D15,
the status amendments, 011 C4/C5, [405 F4](beta-5-r6-withdrawal-early.md),
[406 and its probe description](../research/beta-5-r6-idle-cut.md),
[413](beta-5-r6-planned-early.md), [395](beta-5-r6-handover-early.md),
[401](../research/beta-5-r6-withdrawal.md) and
[407](../research/beta-5-r6-unplanned.md). Compared the ledger advance
and Inventory stamp paths in released beta.1 through beta.5 using
`git show <tag>:<path>`; beta.4's Inventory transaction order also matches
the relevant pinned order below. No moving worker branch was inspected.

No tests, installs, builds, experiments, dispatch, live-store/CI access,
benchmark or push. Squeal's session notice says dependencies are absent
and no tests run here. The source-only brief overrides the reviewer's
usual executable checks. The measured losses in 406/407 are prior research,
not reproduced here. Runtime occurrence and frequency of the new schedules
below are **unverified**. Each source fact and proposed-design consequence
is labelled separately. The cases were sent early to the parent.

## The join must keep two different obligations

The pinned tree contains 394's inherited debt and handover, plus 404's
withdrawal SQL. It does **not** contain the proposed prepared Plan,
Results requeue persistence or private prior-key record. Those proposals
are assessed as proposals, not credited as implemented fixes.

| Fact | Valid use | Insufficient to prove |
| --- | --- | --- |
| A genuine queued file, including `(NULL,queued)` | Resolve eligible validation demand at the next proven inputs | An exact idle key, a current result or a claim at NULL |
| A valid per-file prior K after actual withdrawal | Capture/retain this consumer's exact notification scope when a real reason exists | Demand to run, a current key or permission to wake at NULL |
| A result actually adopted and trusted by the plan | Discharge the covered validation debt | Host acceptance of an offered notification |
| A confirmed matching current K and eligible news | Select a wake under the original turn, policy, budget and vote | Permission to replay a lost or ambiguous offer |

This follows C4/C5 and decision 26902. 416's unplanned edit and 417's
inherited order remain separate work; a prior notification key cannot
stand in for either.

## F1. Finalize the plan against actual adoption, after possible withdrawal

**Proven source seam.** `assembly/owed.rs:94-110,126-140` currently leaves
inherited work unmarked when a peer candidate exists.
`inventory/capture.rs:103-117` captures those pending flags before the
writer. The Inventory job then does, in order
(`squeal-daemon/src/journal/batch.rs:108-127`):

1. Replace local membership.
2. Publish shared input growth, possibly withdrawing those new keys.
3. Attempt dormant result adoption.
4. Reclassify and replace exact ledger evidence, rotating the cursor stamp.

`results/dormant.rs:70-77` rejects the offered candidate if local states
appeared or the durable key no longer matches. Occupied local history may
be stale or untrusted; occupation is not a cache hit. The ack substitutes
the retained result before the existing planner runs
(`assembly/writer.rs:180-190`). Thus the offer at capture and the hit used
at ack can differ. The current row can lose `queued` before either decision
is settled; graceful handover cannot repair an abrupt death.

**Plausible counterexample to an optimistic prepared Plan.** Start with
inherited `(K,queued)` and a peer candidate at K. Prepare a hit, then make
the target occupied by an untrusted local result before Inventory commits.
Adoption rejects the candidate; commit still erases pending. Kill before
ack. Restart under lookup-only sees no inherited row and can skip the miss.
A second variant needs no competing local result: shared growth makes the
captured K NULL in step 2, so the keyed check rejects adoption in step 3.

**Required implementation constraint, 397 with 415.** One prepared plan
must resolve against the writer's actual trusted disposition and drive
both durable rows and ack activation. Keep inherited demand until that
disposition is positive. Do not treat successful insertion alone as proof
that `assembly/owed.rs:70-75`'s completeness/trust conditions hold. Bind
the decision to its original token/cursor and reject stale activation.

For 415 the second variant has an additional ordering trap:
`journal/shared.rs:70-92` can withdraw freshly replaced membership at the
same row revision. Definitive membership may clear the old record, but
the **subsequent actual withdrawal** must create its new prior-key record.
The final `replace_exact` must carry only that matching record to its new
stamp. A blanket clear at transaction end loses it; a blanket rebind can
revive old evidence.

**Smallest tests, proposed.** Reject a peer candidate through occupation
and shared growth separately. Gate immediately after COMMIT, before ack,
then crash without `retire`; restart twice with no waiter or fresh edit.
Read durable queue and scope independently. Pair a genuinely adopted,
trusted hit, which must avoid execution, and rollback, which must preserve
the old obligations. On the shared-growth branch assert NULL is neither
current nor a running claim, and the next valid Inventory resolves demand.

## F2. Results must persist the same requeue decision at withdrawn keys

**Proven source seam.** `journal/batch.rs:154-177` currently clears only
`running` rows at the batch's exact key, then applies results. The actual
finish/requeue decision happens after ack in `assembly/run.rs:156-177`.
`squeal-scheduler/src/runs.rs:193-219` distinguishes NotStarted, Accepted,
Unstable with its discard count, timeout splitting, cancellation and
terminal Unknown. It also ignores an entry no longer owned by that run
(`:187-191`). These are richer facts than result presence or `end_state`.
`results/mod.rs:87-105,138-147` can omit cancelled empty changes, records
Unknown without a reusable result key, and maps both Completed and
Cancelled to the stored run end `completed`.

**Plausible incomplete-repair cases.** Persisting `queued` only with
`WHERE key=selected_K` misses an actual requeue when 404 already withdrew
the row to `(NULL,queued)`. Conversely, clearing all selected paths can
erase another selection's K2 queue or a successor claim. Persisting every
non-keyed outcome as queued repeats terminal Unknown on each restart;
clearing every committed run loses cancelled unfinished files.

**Required constraint, 397.** Share the pure finish decision, including
run ownership and discard/split inputs, before Results COMMIT. Preserve
existing NULL demand on a requeue without assigning selected K to it.
Requeue only obligations still belonging to this finish; an old run must
not overwrite a replacement queue. Decide terminal outcomes separately
from cancelled work. Keep the existing late-result classification against
the actual durable key (`results/write.rs:159-163,197-202`). A saved prior K
has no role in this classification.

**Smallest tests, proposed.** Cancel two selected files after withdrawal;
one completed with an accepted result, the other owes a requeue. Crash
after Results COMMIT before ack, then restart without a waiter. The
unfinished file runs once at proven inputs; the accepted one is reused
when its inputs match. Pair terminal Unknown, first/third unstable report,
split timeout, rolled-back Results, a surviving running row after fencing,
and an entry already replaced by K2. Inspect NULL+queued as well as a
keyed row. Preserve the existing
`tests/journal/revision.rs::accepted_result_held_across_revocation_is_only_history`
and `tests/journal/handover.rs::a_committed_result_whose_ack_is_lost_is_not_marked_again`
controls; they were read, not run.

## F3. Semantic membership must end evidence even without a public-row write

**Proven source seam.** `inventory/mod.rs:131-143` compares key, pending
and revision. A non-tentative publication of genuine NULL can leave an
already identical `(NULL,NULL,r)` row untouched. NULL
is added to `dirty`, but no SQL upsert is required. The semantic decision
differs from tentative unresolved NULL even when the row bytes match.
`inventory/capture.rs:89-95` already distinguishes those two reasons.

**Plausible lifetime failures.** Clearing prior evidence only for SQL
`changed` rows preserves it through a definitive unkeyable publication.
Clearing it for every Inventory, or whenever pending becomes NULL, loses
tentative unresolved and completed-but-untold cases. Capturing only rows
whose pending is non-NULL misses the untold-only case from 406.

**Required constraint, 415.** Clear on the complete per-file membership
decision, including an identical definitive NULL, delisting and changed
key. Retain tentative unresolved NULL only while the original binding
remains valid. Save only an actual withdrawn non-NULL key; never overwrite
it with NULL on a repeated withdrawal, and never reconstruct one from
history. Pending is a later scope reason, not the sole capture filter.
Full, narrow and peer invalidation must all use the same lifetime rules.

`ledger/revision.rs:135-146` returns the old cursor on a no-op, otherwise
advances it **before** Revision's KEYS call. Inventory rotates the cursor
**after** membership/shared/adoption (`ledger/evidence.rs:65-75`). Therefore
carry must validate against the exact prior identity before changing its
binding. Repeated Revision passes at NULL must carry valid evidence rather
than invent a new withdrawal or drop the only K. Rollback must undo both
the public withdrawal and private record.

**Smallest tests, proposed.** With identical public row/revision/pending,
compare tentative unresolved NULL retaining K to definitive NULL clearing
it. Then restore K: old debt must not revive after the definitive branch.
Also observe K2 under a guarded idle decision, return K, and require the
committed trim to remain. Test two files so a definitive result for one
does not clear its unresolved neighbor. Repeat withdrawal, no-op ledger
passes, delist/re-add, full/narrow/peer calls and rollback. Observe private
metadata and committed idle scope, not only the row's final key.

## F4. First End, retention and Wake need different key semantics

**Proven source seam.** `stop_facts/files.rs:147-177` uses durable keys
and supplements queue facts from the live engine. End owes a file for
pending work, keyed queue, or plain-end untold news
(`squeal-hooks/src/stop/idle.rs:42-54`). Wake and Trim both reuse
`Saved::matches` (`:25-29,73-95`); Trim additionally requires pending or
queued. `news::plan` can include stale historical news, so replacing the
ordinary `File.key` with prior K would give that news an early match.

**Plausible partial-fix failures.** A trim-only repair cannot create exact
scope at the first End. A matching-only repair still trims completed untold
K when pending is NULL. Setting `queued=true` to retain it invents queue
facts. Substituting K into the current key can authorize a history wake
while the public key is NULL. A whole-root deferral can hide another
file's witnessed K2 or delay unrelated eligible news.

**Required constraint, 415.** Supply separate guarded evidence for End
capture and retention. Keep the actual key as the wake authority. A plain
End with real pending work or eligible untold K can save exact K even with
no earlier idle scope. An existing exact K obligation can remain through
valid withdrawal, including untold-only debt. Neither case wakes while
NULL. With no pending work and no untold news, prior K alone creates no
scope. Preserve pending-only End's exclusion of untold-only debt and the
distinction between missing, explicit saved NULL and Legacy.

Apply the distinction on live Pending and actual guarded History paths,
including `service/hooks/drive/idle.rs:87-105,183-225`, history's claimed
reobservation (`idle/history.rs:91-121`), and the Facts inputs used there.
`consumers/idle.rs:73-120` is only a pre-admission hint; its Break cannot
trim, vote or wake. A conservative hint may ask for real observation.

**Smallest test, proposed.** Complete y's untold failure at K, withdraw it
with no pending mark, and make the **first** plain End inside that cut.
Require exact saved K. A newly armed poll and guarded History observation
stay silent and retain K at NULL. Publish matching K within the original
wait and accept exactly once. Pair already-told/quiet completion, genuine
pending K, pending-only End, explicit saved NULL, rejection/lost output and
another keyed file whose eligible news can wake immediately. A key change,
turn advance, cancellation or original timeout must not be rescued by K.

## F5. Takeover identity is a crossing detector, not publication or execution

**Proven source facts.** Stable draws a fresh token before bootstrap
(`src/core/daemon/daemon.ts:274,811-844`); it preserves `registeredAt`.
`store/repos/worktrees.ts:45-92,135-167` binds the token to start/version
and keeps that last identity after stop. `lastDaemon` works after the live
socket disappears; the live-only daemon projection is insufficient then.
Native `ledger::register` changes registered_at but neither validates nor
rotates the TS token. Released beta.1 through beta.5 all rotate their
private stamp at `replace_exact`, including same-revision Inventory, but
know nothing about the proposed withdrawal record.

**Plausible failures.** Comparing only registered_at or the raw token
string misses TS takeover or accepts a detached token. Discarding all
evidence on every Rust registration instead loses the intended crash/stop
continuation. Blindly rebinding old records during the new cursor advance
revives records an intervening older beta invalidated. Treating a changed
TS token as execution also risks losing 397/416 validation debt; it proves
neither a hit nor consumption.

**Required constraints and controls.** Validate the captured TS identity
against stored last start/version, in the same snapshot as the record,
including after TS stops. Distinguish an initially absent stable identity
from missing/malformed/detached evidence after a captured valid one; do
not normalize every uncertainty to a matching `None`. Never let the
captured identity be overwritten by the successor before comparing it.
Keep the original binding through carry; a later writer cannot adopt an
invalid record merely by writing a fresh stamp.

Pair these source-backed writer cases:

| Writer/cut | Distinguishing control |
| --- | --- |
| Stable registers, publishes genuine NULL at r and stops | Same clock/revision but distinct token invalidates prior K; later K cannot revive it. Stop alone with unchanged last identity does not invalidate it. |
| Older beta publishes at the same r/time | Its new ledger stamp invalidates the old binding even if TS identity is unchanged; successor `advance` must not repair that mismatch. Pair pure retirement without a superseding publication. |
| Root removed and recreated at the same path | TS removal deletes only enumerated public meta families (`worktrees.ts:169-178`), leaving unknown private rows. Orphan prior metadata must not turn a first baseline into scope or work. Require a real matching membership and root/cursor lifetime. |
| Sibling learns shared inputs | `journal/shared.rs:104-118` can withdraw this root without changing its ledger cursor. Capture against the **target** root identity, never the publishing sibling's cursor. Preserve unrelated projects/files. |
| One-shot wait/retry | `status_wait/ask.rs:189-193,241-248` rechecks a non-NULL actual key under the Main write lock. Prior K must not satisfy this check, create a claim, consume queue debt or become a reusable key. |
| Late result or peer healing | Results/claim writes can change the states marker at the same revision; they are not definitive membership. Preserve valid prior scope when its real pending/news reason remains. |

TS identity cannot certify every one-shot/peer publication. Do not promote
it to a universal writer epoch. The cases above require per-writer proof,
not a blanket claim that token equality means no intervening writer.

## F6. Guard the private bytes through uncached and cached reads

**Proven source gap for the new proposal.** Public key/state writes move
`states-marker.<wt>` through triggers, but ordinary meta writes do not
(`src/core/store/write-markers.ts:7-35,64-82`). Ledger stamp changes and
stable registration can therefore change provenance without changing a
key row or states marker. `test_news/rows.rs:20-24` currently hashes the
ledger stamp, but not the proposed record or validated TS last identity.
An ordinary journal Inventory's stamp rotation therefore already fences
its earlier observation, even without public-row SQL. This is not a
proven bypass of that existing fence. The requirement concerns new private
mutations and registration identity changes that do not rotate the stamp.
`stop_facts::Guard` relies on this news guard plus its other inputs
(`stop_facts/guard.rs:156-178`). It cannot certify newly read private bytes
unless those bytes join the proof.

The cache matters too. `test_news::Guard::revalidate` can accept the same
epoch without recomputing a digest (`test_news/mod.rs:87-106`). A changed
epoch recomputes, so an omitted meta row can still compare equal.
`cache.rs:135-163,219-249` carries selected file evidence and other caches
according to the writer's Effect. `writer/transaction.rs:289-303` preserves
the epoch on `Effect::Unchanged`. New evidence must participate in both
full proof/replay and any retained data it actually uses.

**Plausible counterexample.** Observe a valid prior K at stable NULL.
Before End or Trim submission, remove only its private record or change
only stable token/start/version. All public keys, pending, revision and
states marker remain equal. An unchanged old digest can commit the earlier
scope decision even though the newly required binding is gone. The
inverse race can trim valid scope using an earlier absence observation.

**Required constraint, 415 with the journal owner.** Budget and hash the
complete relevant private record and identity in the read snapshot, repeat
the same ordered proof before the effect, and include missing/present
transitions. No prefix, truncated record or malformed identity can supply
authority. Mark metadata-only mutations with an appropriate Effect and
dirty set; never call a changed record Unchanged or retain a cache whose
binding it invalidates. Do not change the frozen triggers to obtain this.

**Smallest tests, proposed.** Read End/Trim Facts, mutate only evidence,
then submit: reject, leave the old turn/scope intact, make no vote. Cover
record removal, replacement, TS token with tied clock, last start/version,
same-revision cursor rotation, rollback, cold read, populated cache and a
metadata-only no-op membership publication. Pair an unchanged valid
record, which can retain scope, and an unrelated result write, which must
not permanently extinguish it. Exercise bounded/oversize decoding and a
missing record on both sides. Measure read cost and contention on Boat
with the implementation; no cost evidence was produced here.

## Inputs for implementation and independent review

- **397** owns the prepared/finalized Plan, durable demand, actual adoption
  disposition and Results requeue boundary. Preserve the existing token,
  incarnation, FIFO and fencing checks. A successful graceful retirement
  is not proof of crash durability. Gate process death before/after each
  COMMIT and before acknowledgement independently of waiter behavior.
- **415** owns actual withdrawal capture, per-file semantic membership
  lifetime, validated carry and guarded scope facts. Agree the exact
  cursor call sites with 397. Queue persistence and notification evidence
  must not clear, satisfy or create each other's obligations.
- **416 handoff:** consume only the exact covered edit records with a
  proven durable disposition in this Inventory transaction. A tentative
  plan, rejected peer offer or stale captured input does not establish that
  proof. **417 order:** keep original revision/lane classification; this
  report does not approve lost promotion or batch ordering.
- **D3:** a private non-key-feeding meta helper and scope-only fact can
  avoid schema/key/runner-wire changes. Keep existing consumer string/null
  idle encodings. No new table, trigger, wildcard or public current-key
  meaning is authorized by this challenge.
- **D15/C5:** preserving exact K debt through temporary NULL is authorized;
  a wake at NULL, validation while stopped, revival after a confirmed
  different/unkeyable/removed decision, longer deadline, extra acceptance
  retry or synthesized baseline demand is not. Preserve quiet completion
  and real host-acceptance semantics.

Implementation tests should use the existing deterministic boundaries,
real execution counts and durable rows, on both Node pairings. Parent
still owns paired `@hooks` and `@scheduler`, CI and any performance gate.
All those outcomes are **unverified in this source-only challenge**. This
report supplies cases for the repair and its independent final review;
it supplies no candidate verdict.

Document verification: only this review file is staged; `git diff --cached
--check` returned no output. All six local Markdown targets exist. No
absolute home paths or em dashes appear in the report.
