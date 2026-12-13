# Live idle decisions (032-121)

Private scratch service only. `drive` calls `idle::run(&mut Live, Step)` for
Interrupt, guarded Stop, EndTurn and Wait. No new packet or storage type.
Keep the registration, generation, turn and original entry clock. The
provider owns the waiter lock and pre-pin grace. Poll with the **last**
returned wait ID. Sleep on the client only. Use the existing [127 controls](../NOTES.md)
for Cancel and Verdict, never a second Prepare to continue a wait.

## Decisions

- `stop::enter` selects a plain end, not the fast Stop retry loop or its
  handoff and nudge. As in TS `delivery.endTurn`, a proven absent consumer
  needs no checkout. OpenCode continued ends save pending files only. Other
  ends include undelivered files. Capture keys, refinement and revision from
  122 Facts, recheck, and move its guard to 103 End. A revision miss or
  failed observation is a refusal, not a successful checkout.
- The first step parks and checks out **locally** through 127 before reading.
  This takes the one Idle slot even for a ready wake. The local ID is never
  sent. Otherwise a duplicate Prepare could leapfrog a parked poll. No
  reservation over a wait. An empty scope needs only a short Main turn read.
  A scoped probe uses 122 Pending Facts. Its disposable `IdleWait` has the
  original start, timeout and pin: a tentative Wake must not finish the
  retained machine before its exact read. No trailing change marker cache.
- 94 checks matching news **before** trimming. Recheck a proposed trim,
  win cancellation, then submit 103 Trim with the exact prior and the 122
  guard. Same-revision result movement can invalidate that guard. Refuse
  without replay. Legacy omitted keys and explicit null remain distinct.
  Keep revision, handoff and birth scope even after trimming the last file.
- Claim a candidate, read 122 Both(Idle) anew, recheck and poll the retained
  machine. A vanished wake abandons the reservation. Only offer the exact
  selected 110 bundle with a nonempty answer and a report. Claude gets
  Wake, shims get Text. A matching positive verdict alone retakes idle and
  delivers. No guard against newer results at vote, no complete-view advance.
  Old turns, rejection, expiry and cancellation grant no delivery authority.
- Setup consumes the original wait budget. A terminal timeout that reaches
  the driver wins once and touches Seen only. Only Claude has the extra 2 s
  for that touch. A client cancellation or hard operation expiry is not a
  terminal poll and does not touch the consumer.

## Evidence and limits

TS reads stored rows at end and when selecting idle news. A fresh Rust
reconcile can block behind a JS flight and miss the pending cut. Choose
before reading: when refining, unready, queued or running, use Pending for
end and deliberate [129 history](../../../../delivery/HISTORY_WAKE.md) for
a claimed wake. Otherwise use Fresh. Never downgrade a failed fresh read.
A matching durable key can authorize selection, not currency. In the gated
second-file test the first failure wakes as stale, not stored-current, while
the other call is still blocked. The next ordinary end still owes the other
file. This is not a filesystem fence or a promise to interrupt a stalled
owner. Inherit 122/110 read, output and deadline bounds.

TS's repeated idle check alone cannot distinguish identical bytes after a
prompt. The receipt turn rejects both an old poll and a lost vote even when
handoff milliseconds, revision and generation match. `tests/service/idle*`
uses real service calls, disposable Node projects and socket waiters. It
seeds sibling prompt, slow hold and refinement slots with 103. The trim
race splits a real 122 read and 103 submission around a gated completion,
then calls the live Poll. It does not simulate producer discovery timing,
prove other drivers, process ownership, offline routing, host stream
acceptance or launcher performance.
