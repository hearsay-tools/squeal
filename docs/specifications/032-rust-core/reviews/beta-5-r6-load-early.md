# Beta.5 R6: load early challenge

2026-12-21. **Non-verdict analysis of planned 032-353 and 032-354.**
This is neither candidate approval nor a repair review. A fresh independent
reviewer must inspect the final candidate and its evidence.

## Evidence and limits

Read-only source baseline:

```text
$ GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD
5d10915ba7ab5d7d57911e8ef9fb8a6fda205e7d
$ GIT_NO_REPLACE_OBJECTS=1 git status --short
(no output before writing this note)
```

Read the common and Load follow-ups in `tasks/beta-5-r6.md`, 032 D15,
`status.md`, 011 C4/C6/C10/C15, 013 V7, and
`research/{beta-5-validation,beta-5-r6-load,beta-5-r5-post-edit,wave-6-fairness}.md`.
Read stable source with `GIT_NO_REPLACE_OBJECTS=1 git show
squeal--v0.1.812:<path>`, including Vitest `gate.ts`, `adapter.ts` and
`src/core/capacity/pool.ts`. Rust paths below are relative to `rust/crates/`.
Line numbers name this baseline, not a future repair.

No experiments, tests, builds, installs, benchmarks or live-state changes
were run. Future test cases below are recommendations, not results. CI and
affected checks for the eventual candidate are **unverified** here. Research
measurements remain attributed to their reports; I did not reproduce them.

Actionable cases were sent early to parent `@1825` through progress messages
`d02ed5c4-e603-46d8-a996-8fbd606c7a69`,
`d8414eb5-48be-4c8c-8146-6b3b208b0a8e`,
`dcc339ce-6005-481b-98f9-e869c11da88e` and
`d0964565-54ee-45ba-a5a2-f52f86ef3d3f`.

## Scope settled during challenge

353 preserves queue order, not throughput capacity. 354 separates listing,
policy cancellation, actual test completion and accepted hook delivery.
Neither establishes completion of six 500-file edits in five minutes.
Host-wide ceiling/share restoration belongs to parent-owned 032-355.
The paired gates and their deadlines remain unchanged.

The parent accepted 354's requested **separate second commit**, limited to
`squeal-scheduler/src/runs.rs` and `squeal-scheduler/tests/runs.rs`, with
`squeal-engine/src/assembly/run.rs` for proof if necessary: target a local
Vitest **Backlog** flight by pinned `RunId` after re-key, applying existing
`preempt` policy. It must start no work, introduce no general Yield, and
change no `quiet.rs`. This supersedes any suggestion to broaden scheduler
driving generally. The first commit retains the original engine ownership.
Further ownership expansion still needs evidence and the parent's decision.

## 353: retain a waiter without manufacturing demand

### L1. Head preservation needs the real no-ask path

**Proven source mechanism; repair outcome unverified.**
`squeal-scheduler/src/capacity/mod.rs:247` retains interest only when this
turn was denied, has no active tier and has no reservation. A no-ask
`finish(None)` withdraws the waiter immediately. `State::first` at line 73
then appends its next offer behind surviving peers.
`squeal-daemon/src/registration/drive.rs:211` finishes every engine step;
line 120 also finishes after a committed journal write. The timer path in
`squeal-engine/src/assembly/confirm.rs:54` can await producer comparison
before reaching scheduling. The load report infers that precise branch
from timing; it did not trace the branch itself.

**Minimum checks:** A holds the pool. Deny B, then C, at the same priority.
Only B receives a no-ask turn. B genuinely reoffers before its original
expiry. Release A and let C and A retry first: both must lose to B; C must
then precede A's new demand. Using C for the no-ask turn cannot discriminate
the defect because C was already last. Add the daemon twin through a real
timer-only reconcile and its journal acknowledgement using controlled clocks
and producer barriers. A capacity-only call sequence does not prove that
the daemon preserves the position through both finish sites.

**D15:** required observable ordering and lifecycle. This is not a prose
exception. Exact cross-user host policy is a separate scope question.

### L2. An inactive head must stop blocking real demand

**Plausible repair hazard.** Blind preservation can keep a cancelled or empty
head ahead of C; blind renewal can do so indefinitely. The pool cannot infer
remaining demand just from the absence of an offer. Preserve an existing
position without advancing its expiry or inventing a reservation. Distinguish
explicit withdrawal from a comparison turn. If the owner cannot establish
that distinction within its allowed interfaces, report the limitation before
adding an engine interface.

**Minimum checks:** B last offers at time 1, so expiry is 251. Give B only
no-ask turns through time 240. C may bypass B at 251; a no-ask turn must not
renew B to 490. As the positive twin, let B actually reoffer at 249 and
retain the head. Explicit cancellation/no remaining demand must retire
interest when established; dropping admission retires it immediately. With
no explicit withdrawal signal, the old expiry remains the upper bound on
retained interest, not evidence that B still has work.

Also check priority change rejoins, stale-owner expiry does not release a
lease, dropped unfinished turns clear provisional reservations, impossible
asks do not become waiters, and alternatives reserve their maximum, not
their sum. Preservation alone must add no capacity retry wake. Keep the
engine's earlier wake and charge active tiers through exact result ack,
including cancellation and writer rollback.

**D15:** required liveness, side effects and capacity accounting. Existing
tests such as `capacity.rs:172` explicitly treat no-ask as withdrawal; update
coverage to distinguish the two meanings, not just reverse that assertion.

## 354: isolate listing while retaining the producer

### L3. A replacement listing cannot attest the original flight

**Proven source boundary; plausible repair hazard.**
`squeal-engine/src/assembly/drive.rs:158-199` grants the busy listing path
only to Vitest Batch. It removes the cache entry and moves the original host
into `f.owned`. `run/poll.rs:130` requires producing-session proof only for
paired batches or an owned Batch. `run.rs:59` gates accepted completions on
`environment_matches` only when that predicate holds. Extending detachment
to Backlog/Edit/Turn without revisiting proof leaves those producing sessions
outside the existing guard. `HostStarted` equality alone proves neither the
later environment nor the exact selected files.

**Minimum check:** Hold original flight F0 in session H0. Edit to K1 and
discover with H1. Make H0's environment differ or its recheck fail while H1
reports a clean listing. Complete F0, including a partial-cancel variant:
unproven completions must not be accepted under H1's proof. Repeat with
matching environments as a positive control, both completion orders, and
F0's results awaiting write retry. Existing
`groups/batch/paired.rs:282,325,419` provide producer-mismatch, partial-cancel
and local-proof-failure patterns worth reusing for newly detached kinds.

**D15:** required producer identity, current/stale distinction and stored
result correctness. No incidental-runtime exception applies.

### L4. Re-key, invalidate and cancel the right session

**Plausible repair hazard, supported by ownership paths.**
`run/flight.rs` directs cancellation and its receipts to `f.owned` when
present. `host/events.rs:39` returns BeforeForce acknowledgements through
the session that emitted them. Meanwhile discovery invalidates
`self.hosts[part]` (`scan.rs:152`). After detachment these are different
hosts, with independent protocol request ids. Invalidating H1 is not proof
that H0 forgot an old transform or read current bytes.

**Minimum checks:** Run K0 on H0; edit to K1 on H1; deliver H0's result and
cancel receipt in both orders, before and after K1 inventory publication.
The old key cannot satisfy K1 or pay K1's news. Repeat K0 -> K1 -> K2 and
edit/revert during the flight; verify the producing bytes and original
selection still gate acceptance. Unchanged files may retain their proven
whole-file results. Do not blanket-discard good results to hide wrong-host
proof. Force overlapping numeric wire ids on the sessions: neither a receipt
nor BeforeForce ack may cross hosts. Keep H0, pending frames and logs through
its own exact results ack. Exercise hold, cancellation error and shutdown
with both hosts present.

**D15:** required protocol, lifecycle, side effects and provenance. Preserve
the specifically named D14 exception without widening it to other edits.

### L5. Listing progress, cancellation and hook delivery are distinct

**Proven source constraint; candidate behavior unverified.**
`quiet.rs:112-134` attempts only the existing beside-start paths when a
flight exists. `squeal-scheduler/src/beside.rs:23` admits those starts only
beside Batch/Slow. Thus detached discovery by itself can restore readiness
and permit old owed news, but cannot demonstrate a new leaf failure before
a Backlog ends. The accepted narrow second commit above addresses that
specific Backlog case through existing policy, not a new parallel run.

**Minimum checks for that commit:**

1. Pin F0's scheduler `RunId` after re-key publication. A real same-lane edit
   makes a local cancellable Vitest Backlog eligible under existing preempt.
   An unrelated edit with no reader or queued edit work does not. Keep hold,
   slot, fully-ended-file and policy exclusions. Turn/Edit/Batch/Slow and
   remote/non-Vitest flights do not enter this new Backlog entry point.
2. F0 ends or slots rotate before the targeted call. Its stale id must not
   cut a newer F1. Repeated calls produce no duplicate cancellation or receipt.
   Retain incarnation/selection fences if policy reload reuses planner ids.
3. Use the existing scheduler cancellation transition, including its reason,
   unfinished-file requeue, force provenance and Backlog quiet accounting.
   Sending a host Stop alone does not establish that transition. The new
   operation must not invoke a start or silently become general Yield.
4. Cancel delivery and terminal report may overtake each other. Keep both on
   H0, with its allocation charged until exact result ack. Then the ordinary
   planner, under unchanged policy, may start the leaf. Do not release at a
   cancel request, a receipt, a file-end event or write submission.

One additional seam matters before applying preempt: `host/events.rs:15`
feeds `FileEnded` to `scheduler.file_ended` for unowned flights; the owned
drain in `run/poll.rs:20` currently forwards events without that update.
**Plausible extension hazard:** detaching ordinary Backlog must retain the
original tier's progress, rejecting foreign run/session events, so the
policy's already-ended-file tests remain meaningful. Test a file ending
just before the cancellation decision and a terminal reply overtaking drain.

At the service boundary, distinguish two assertions. Previously owed x
recovery can speak from a fresh cut while unrelated F0 remains active. A
new y failure can speak only after y really runs or inherits valid evidence.
Use a real Vitest fixture for the new positive case; the existing
`service/boundary/post_edit.rs` fixture uses node:test and should retain its
non-Vitest behavior. Accept once, then require silence. A Busy refusal or
negative vote must leave the obligation owed. A second edit between offer
and confirmation cannot spend a stale offer.

**D15:** required policy, observable timing/order, machine state and exactly
once delivery. Shorter listing time alone is not delivery evidence.

### L6. Extra instances require bounds and measured cost

**Proven implementation difference; cost unverified.** Stable V7's gate
overlaps the part and run lanes in one Vitest instance, while recreates and
close stay exclusive (`gate.ts:12-18`). Rust's `vitest_instance` starts
another host and checks its identity. Reusing the existing mechanism is a
reasonable bounded implementation direction, but its process cost is not
TypeScript's two-lane cost. The load report explicitly leaves this cost
unmeasured.

**Minimum checks:** quiet timer-only reconciliation creates no instance;
one actual edit creates only the necessary listing instance; repeated edits
while F0 runs do not create an instance per turn; old instances retire after
ack and retirement errors remain visible. Count listing hosts, original
producers, parked/retiring hosts and every descendant worker. Do not count
listing as a second test flight or reserve a second test grant for it. Keep
remote/routed guards explicit: a Vitest spec does not imply the live host is
`Host::Js`. Preserve existing Batch/owned paths, errors and shutdown.

The implementer must compare same-host before/after real Vitest Backlog plus
leaf edit on disposable Boat, including quiet and repeated controls. Record
listing-ready time, actual leaf completion, accepted hook time, daemon and
children CPU, peak RSS/PSS and concurrent instance counts, with both SHAs and
the unchanged settings. A daemon-only RSS number misses the new expense.
No new benchmark is requested by this challenge. Parent-owned paired
`@hooks` and `@scheduler` gates remain independent evidence requirements.

**D15:** process topology can differ internally only while lifecycle,
provenance and resource policy hold. Unmeasured extra processes cannot be
declared harmless; CPU/RSS and any broader host-policy gap remain open.

## Minimum completion evidence for the implementation and final review

- 353: deterministic head-loses-place red/green, real timer/journal twin,
  non-renewal/expiry and withdrawal controls, priority and reservation/ack
  accounting. State any residual bounded inactive-head delay explicitly.
- 354 first commit: controlled Vitest busy listing, detached producer proof,
  re-key and session routing, repeated edits, Edit/Turn and unchanged
  Batch/owned/remote/non-Vitest controls, holds/errors/shutdown, owed-news
  acceptance and refusal. Count instances and clean them up.
- 354 second commit: targeted pinned-RunId Backlog policy cancellation,
  stale-id and repeated-call controls, progress events, partial completion,
  both receipt/report orders and ack accounting. No starts/general Yield.
- Implementers supply affected checks, fmt and Clippy on disposable Boat,
  plus the specified real-workload cost comparison. The final reviewer checks
  those exact-commit results and the final delta independently. No execution
  result or candidate verdict is supplied by this note.
