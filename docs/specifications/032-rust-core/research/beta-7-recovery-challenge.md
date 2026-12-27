# 032-519: recovering a silent receipt without paying for a display

**Limit recovery to a later ordinary live request for the same consumer after
an ambiguous, standalone, non-Stop silent Main submission.** The deciding
fact is that this write had no displayed news to acknowledge. A drain proves
completion, not payment. This is a challenge to the narrowed 518 plan, not
an implementation review or a verdict.

2026-12-22. `git show` with `GIT_NO_REPLACE_OBJECTS=1`. All code references
are [R9](https://github.com/hearsay-tools/squeal/tree/590d00a501afe8b07e31dfb26066639193de36ab/rust/crates),
`590d00a501afe8b07e31dfb26066639193de36ab`, relative to
`rust/crates/squeal-daemon/src/` unless noted. H and C are the sibling
`squeal-hooks/src/` and `squeal-cli/src/`. No experiment or candidate read.

| Question | Answer | Evidence |
| --- | --- | --- |
| Did this cause the R9 failure? | Not determined. No receipt trace at the miss. | inferred, R9 |
| Can losing one reply block later news? | Yes, even after SQL finishes. Native batches can stop before Admit. | read in source code, R9 |
| Is every ambiguous submission eligible? | No. An unpaid display can repeat. Side payments and turn changes are independent hazards. | inferred, R9 |
| Can lifecycle rules support the narrow case? | Conditionally, with per-slot exclusion across the drain and fresh checks on return. Not by ordinary revoke and re-enroll alone. | inferred, R9 |
| Can this guarantee an active idle wake? | No. Keeping a wait valid and making it runnable are different. | inferred, R9 |

## What failed (read in official docs, `4283c8f12556913fad34fd36ff9a3d994e8e5f90`)

[435 evidence](beta-7-stress-recovery.md#retained-evidence-verified-by-experiment-saved),
lines 14–26,32: wt5 got the first push, missed seven, had correct pulls and
no idle waiter. [517](beta-7-delivery-counts.md), lines 33–45,59–95,104–133:
on diagnostic `1efeab216047`, wt3 registered but missed eight pushes. One
ambiguous silent Main result, 500 writing refusals (484 Preflight), no
successful ordinary projection. An Edit peek fits, not an identified call,
SQL outcome or continuous pin. wt5 missed startup text but got eight pushes.
TS stress did not run in that pair. Neither earlier controls nor later
current passes prove parity. R9 remains failed.

[Decision 71425](../tasks/beta-7.md#decision-71425-bounded-receipt-recovery),
lines 4286–4331, [032 D3/D5/D13–D15](../spec.md), lines 58–69,79–85,
150–167,179–193, and [011 C9](../../011-core/spec.md#c9-daemon-lifecycle),
lines 322,334–338,354: no new persistent evidence, contract or TS change.
Keep stopped roots stopped, preserve history and sibling validation. Neither
restart-only wake delay nor broad-edit overload covers lost in-turn pushes
or an uninterrupted idle session.

## Where the next request stops (read in source code, R9)

`receipts/submission.rs:21–68,104–120` sets `writing` before submission.
An accepted vote takes the report. Silence consumes its preparation. Each
enqueue checks the same pointer. `writer/mod.rs:193–224,237–254` allows a
timeout or lost reply while the write still runs. `settlement/mod.rs:127–176`
skips `finish` on ambiguous Main, Code or Lint. A known Main miss, rejection
or rollback releases instead. `settlement/turn.rs:186–225` separately
quarantines ambiguous immediate work. An expired report, empty queue or
Busy response identifies none of these causes.

`invocation/plan.rs:65–70,82–95`, C `hook/provider.rs:166–178,275–289`:
PostToolBatch requires Preflight first. On an engine it already carries
Prepare. `service/hooks/native.rs:103–118`, `service/hooks.rs:239–290` and
`service/hooks/prelude.rs:21–63` bind, read Main, then require quiescence.
`receipts/mod.rs:122–162,226–231` finds the old pin but refuses the writer.
Admit-only repair misses this route. Before and an existing prompt can go
directly to stamped Admit (`service/hooks/native.rs:190–233`).

## Minimal counterexamples and focused checks (inferred, R9; proposed, not run)

1. **Origin and live writer.** Freeze a submitter before enqueue, while waiting,
   and between Main and Code. No recovery, even past deadline. Require the exact
   submitter's terminal Main ambiguity, not just `writing`. Carry eligibility
   from the no-vote branch in `service/hooks/drive/{before/peek.rs:48–87,
   boundary/ordinary.rs:127–189}`. The same silent helper serves Stop
   (`fast/decide.rs:19–67`, `slow/report.rs:51–66,87–123` there). Empty text
   can still require a vote (`delivery/mod.rs:236–285`). Never infer origin
   from the next event, missing report or Seen contact. Test the trigger
   separately: neither controls (Poll, Cancel, Verdict), startup, Stop,
   history nor private access may initiate recovery.
2. **Unpaid display.** Start told PASS. Write FAIL to the host, vote yes, lose
   Main's reply, force rollback. A new read with FAIL unchanged repeats it.
   If PASS returns first, the recovery disappears. A late commit instead
   leaves FAIL told. Output precedes the vote (H `shell/mod.rs:179–220`);
   H `news/delta.rs:15–30,91–160` compares the latest state with the told
   view, not an output log. Quarantine either outcome of a lost yes. Repeat
   with Main paid and Code ambiguous: Lint was never submitted. A missing
   side mark can repeat displayed news. Never replay a suffix or infer either
   mark from Main. Exclude side ambiguity, immediate actions and held reports,
   including an alongside write racing a vote. Wider recovery needs a decision
   on unproved display effects, not a guessed acknowledgement.
3. **Two silent outcomes.** Pay a failure, then force a silent Edit peek.
   Stall before its guard until expiry for no application. Separately lose
   the reply after a successful guard and commit. Verify distinct durable
   contact/view effects, not just counters (`hook_read/guard.rs:67–92`,
   `settlement/bundle.rs:259–285`). On both paths publish PASS, use real
   EnginePreflight then stamped Admit, accept one recovery, expect quiet,
   then one distinct failure. Compare a timely control. Peek cannot consume
   recovery or side news (`delivery/scope.rs:86–90`, `delivery/sides.rs:39–50`).
   Repeat for a null ordinary batch. Any bundled side patches were not
   submitted after Main ambiguity. Check explicit views, implied passes,
   registration debt and side marks from storage, never cached projections
   (`consumers/view.rs:125–175`, `service/hooks/drive/boundary/ordinary.rs:67–100`).
4. **Interrupted drain.** Under `live_requester`, invalidate only the exact
   pointer and leave a non-resolvable placeholder. It must block fallback
   enrollment, even a kept open, and not accept a wait. Race two claimants.
   Release clone-wide admission before waiting, with no map lock or SQL read.
   Require all three same-worktree FIFO barriers inside the one original
   deadline. `journal/queue.rs:8,85–107` starts a fresh five seconds each;
   `writer/mod.rs:208–219,260–275` can return a queued answer even at expiry.
   Check time again. Interrupt after each barrier, on full/closed queue,
   failed read and lost re-entry. No usable pin. A later eligible request
   must still be able to fence anew; a stale finisher cannot unlock it.
   Stall Code and require another consumer and another root to complete
   Preflight and Cancel, not a write behind the stalled FIFO. See
   `lifecycle/mod.rs:70–117`, `service/hooks.rs:146–171`, `writer/queue.rs:63–76`.
   Do not route these barriers through lifecycle `Owner::submit`: ambiguity
   there closes admission for the clone (`lifecycle/mod.rs:171–194`).
5. **Stale restoration.** Under renewed exclusion require the original live
   engine, settings, route, key, harness, durable consumer and unique claim.
   Read generation, turn stamp and actual turn together. Reject absent,
   corrupt or replaced identity. Compare the caller's *original* native prior;
   never refresh it to pass. Prepare can omit the generation carried in Prior.
   Test wrong generation before claim and late rotation before restoration.
   Even a silent tool can retake idle and increment the durable epoch
   (`settlement/bundle.rs:126–155,278–280`). Do not treat it as a guaranteed
   no-op or restart a turn. Require normal fresh projection and guards.
   See `consumers/{mod.rs:70–145,comparison.rs:25–75,epoch.rs:25–67}`.
6. **Departure wins.** Race session end, replacement, expiry and engine
   retirement against a paused drain. Guarded old revocation must fail.
   Legitimate lifecycle revocation must still find and drain the placeholder.
   Expiry can lose to late contact and rebind the *same* generation. Reject
   the old finisher by pointer even then. No resurrected engine, session-wide
   reset by recovery or weakened retirement failure. `service/hooks/fence.rs:118–179`,
   `lifecycle/departure.rs:164–198,203–239`, `service/supervise.rs:73–110`.

## Active waits: the progress limit (inferred, R9)

Stamped Claude Idle and Slow can park during writing. Poll can return Pending
with a new ID without reading news. A checked-out poll still occupies its
slot with `state = None`. Test all three kinds, parked and checked out, plus
a first Idle between comparison and park. Check for live waits and reports
**atomically with claim**. If park wins, leave the original pin, clock, policy,
news cutoff and cancellation intact. If revocation wins, no Pending may escape
on that pin. Also race an already checked-out claim against the writer:
R9 can remove the wait on Busy (`receipts/waits.rs:182–194`). Distinguish
that from losing it to recovery. Never transplant a token or equate matching timestamps with
permission (`receipts/waits.rs:95–221`, `service/hooks/native/admission.rs:55–114`,
`service/hooks/drive.rs:57–80`, `settlement/NOTES.md:177–188`).

Require progress on a later ordinary request after Cancel of the latest ID or
actual expiry, even with expired entries still stored. Reject old polls,
claims, defers and votes. Claude's extra two seconds are for Seen only
(`service/hooks/drive/step.rs:196–235,251–285`, `drive/clock.rs:50–67` under
`service/hooks/`). Test normal same-turn wake once on matching keys, no wake
on temporary withdrawal, then wake on reconfirmation. A wait parked behind
an ambiguous write can keep deferring until expiry even after SQL completes.
Refusing recovery while it lives preserves authority, **not** wake progress.
Whether this overlaps the observed failure is not established by 517.
If progress during that overlap is required, stop for a decision. Revocation
alone cannot preserve a live poll, and a matching durable stamp does not
license moving it. No Stop fix or uninterrupted-wake exception follows.

R9 fixture anchors under `rust/crates/squeal-daemon/tests/` (read in source
code): `service/boundary/post_edit.rs:38–76`, `service/votes.rs:137–198`,
`settlement/sides.rs:141–244`, `service/idle/admission.rs:60–90,155–187,244–278`.
These are starting points, not proof of recovery.
