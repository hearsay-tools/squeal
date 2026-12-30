# Conditional delivery and turn writes (032-103)

Private scratch path. Use one shared `receipts::Authority<settlement::Held, P>`
per engine registration. `P` is the assembly's bounded continuation state.
Keep the registration, lifecycle, route, enrollment and wait ordering from
`../receipts/NOTES.md`. For delivery use the methods below **instead** of raw
`prepare`, `vote`, `submit`, `synchronize` or `advance`. The settlement gate
keeps the consumer busy through writer completion, not just enqueue.

## Build and settle

1. Resolve the actual requester on the pinned route. Keep both that
   `receipts::Pin` (`p`) and the current `consumers::Pin` (`c`). Call
   `book.reserve(&p, report_deadline)` before reading, or `book.claim(poll,
   report_deadline)` and read again. Do not hold a lease across Pending.
   Release an abandoned preparation with `book.release(lease)`. Recheck
   registration and fresh evidence after projection, before issuing output.
2. Start `Bundle::new(&c)` in the main snapshot. Set `tests` to
   `Some(Tests { view, updates, advance })` from the exact selected plan.
   `advance` is `Some(prepared_at)` only for a complete unrestricted plan.
   Use `None` for a peek or waiter. Add consumer slot patches or guards to
   `patches`, at most one per slot. Attach only admitted side effects via
   `bundle = bundle.side(patch)?` once per side. Keep nested silent effects
   with the outer report. The main and side snapshots are independent.
3. Set `contact` to `Contact::{None, Seen, Delivered}` as appropriate. For a
   tool or peek use `bundle.heard(tx, delivered)?` to include contact, clear
   leaving and retake idle. `heard_at_stop(tx, delivered)?` preserves leaving.
   Both leave active holds alone. `wake(tx)?` requires idle and binds delivery
   and takeover to its exact prior turn. Do not add a second turn patch.
   For an owed header attach `bundle.registration(owed.clear, |tx, c| {
   context::forget(tx, c)?; lifecycle::forget_lines(tx, c) })?`. `Cleanup`
   is a noncapturing function pointer. Run only local SQL there: failure
   rolls back the main batch. Even a silent Pi suppression needs this receipt.
4. `book.offer(lease, bundle)?` returns the one-shot `ReportId`. Ordinary
   EOF does nothing. On timely verdict call `book.verdict(&p, &id, accepted,
   at, by)`. Use actual contact time `at` in ms, not preparation time. `by`
   is the absolute operation deadline (`Instant`), also capped by the lease.
   `Ok(None)` consumes a rejection without writing. Acceptance acknowledges
   the displayed snapshot against the **prior consumer view**, never today's
   result. For standalone silence only, `book.silent(lease, bundle, at, by,
   check)` settles directly. No delivered contact or owed clear that way.
   A bundle for which `contact_alone` holds can go by `leave_silent`: no
   ticket is waited for and the slot stays free (032-624). Never widen that
   to a slot, a turn or a mark, which the next vote compares.
5. A `Settled` means main committed. Keep its `pin`. Check `code` and `lint`
   separately: `None` absent, `Some(Ok(true))` committed, `Some(Ok(false))`
   superseded, `Some(Err(e))` definite failure for that side. Submission order
   is main, code, lint. A main miss stops both sides. A definite code miss
   does not retire or suppress lint. No atomicity across stores. Retirement
   can return `Stale` after a prefix committed. Never replay a mutation.

## Immediate work

`book.immediate(&p, &c, action, by, check)` returns the pin to use next.
`book.immediate_reserved(lease, &c, action, by, check)` transfers a preparing
lease directly, e.g. after deciding a recognized test denial. Both and
`silent` require a read-only `Fn(&Transaction) -> rusqlite::Result<bool> +
Send + 'static`. Supply transaction-local proof such as `revalidate(tx)`.
False means `Stale`. Check all other decision inputs, including current
keys and withdrawals, handoff eligibility, policy and hold budget. No waits
or external I/O inside SQL. Recheck live authority and budget before reply.

- Paid prompt (032-128): use `Action::ResetPrompt` **before** preparing
  delivery. Check the generation and paid debt in the writer. This resets
  holds and rotates even at zero, without taking idle or clearing leaving.
  Advance to the returned pin, reserve again and use `Event::Prompt` (110
  builds `heard`). A rejected vote leaves just the reset. A null delta uses
  `silent`; like acceptance it takes idle, rotating again if needed, and
  clears leaving. Save the actual settled pin. Do not use the combined
  `Action::Prompt` here: that also activates immediately. `Resume`
  clears leaving and keeps holds. Taking idle rotates too. Use `p.turn()`
  only within this enrollment for `stop::View`. Pin identity is the fence,
  not that number or a stored timestamp. As in 94, TS's repeated idle check
  can see identical bytes after an intervening prompt. The native pin rejects
  that old wake and poll, even in the same ms (`tests/settlement/turns.rs`).
- `Leaving(Some(at))` marks without returning proof, `Leaving(None)` clears. `RecordWait` records
  this pin's harness. These actions, both prompt actions and `CountHold`
  may run beside preparing or held news, not an in-flight write. See the
  loss cuts below. `TakeHold { holds, handoff_ms, revision }` checks the slow
  takeover and increments before output. `Deny { revision, resume }` spends
  the absent slot before output. Lost output does not undo these actions.
- `End { idle, at_revision }` and `Trim { prior, next }` preserve turn epoch.
  Only `Moved` counts as a confirmed guarded end revision miss. Use
  `settlement::idle(&stored_idle)` to preserve legacy versus null keys.
  `Seen(at)` touches without delivery. A rejected wake stays idle.

## Fast and slow loss cuts (032-128)

- Speaking fast Stop: reserve **before** 122 projects Stop facts and delta
  together. Keep the reservation, original pin, `step.guard`, count from
  the decided view and the child's pre-ensure `LeaveStamp`. Check
  sides, policy, authority and deadlines outside SQL. For a required main
  hold or blocked child, consume the existing `prepared.bundle` like this
  before `offer` (one short `writer::snapshot` of scratch Main):

  ```rust
  let bundle = snapshot(scratch, StoreKind::Main, |tx| {
      let check = |tx: &rusqlite::Transaction<'_>| step.guard.revalidate(tx);
      if child {
          prepared.bundle.clear_marked_at_stop(tx, stamp, check)
      } else {
          prepared.bundle.count_at_stop(tx, holds, check)
      }
  })?;
  ```

  The example omits error cleanup. On failed comparison or read, abandon
  the reservation, never attach the original output to a newer decision.
  The guard must include 115's original Turn and Leaving slots, even for an
  active turn (110 does not retain an active turn patch). `holds: u64` is
  the prior count; the full stamp must match, not only its time. These methods require a
  delivered bundle; the driver owns event identity and hold eligibility.
  They bind both slot priors, merging the increment into any idle takeover.
  A changed slot at acceptance refuses the whole main batch. No second
  decision, latest-result read or external guard at vote. Keep 127's child
  departure separate: only for **nonblocking** child news after acceptance.
- No speaking delta: quiet has no delivery. Settle a standalone null delta
  via `silent` first. Use the resulting pin and a decision valid **after**
  that write (old guards can now fail). Apply `CountHold` or `Leaving(None)`
  immediately with the decision guard, including the child's exact mark.
  At-Stop registration is immediate, not a held delta. Slow Stop still uses
  `RecordWait`, then guarded `TakeHold` before any same-revision news. Loss
  of that news never undoes the slow decision. See `tests/settlement/loss*`.

## Real child Stop (032-150, for 119 and 142)

1. `let (pin, stamp) = book.mark_leaving(&p, &c, at, by, check)?;` on a
   registered real child **before** ensure. Same guard signature and writing
   gate as `immediate`. The one Main job returns 144's `consumers::LeaveStamp`
   on commit, without rotating either turn. Keep the receipt pin. For an
   already confirmed prelude, compare its stamp, generation and 133 turn
   instead of marking again. Never adopt an existing mark based on `{at}`.
   Check the caller's other priors in `check`, not in a separate read.
2. In the decision snapshot use `stamp.current(tx, &c)?` alongside the
   existing guard. Repeat in `silent` and immediate `Leaving(None)` jobs.
   For a delivered delta use `clear_marked_at_stop(tx, stamp, check)` on
   block. Otherwise use `end_marked_child_after_acceptance(tx, stamp, check)`
   even if the host suppresses the nonblocking text. Both take the stamp by
   value and return `rusqlite::Result<Bundle>`. Keep the exact bundle through
   `offer` and any private suspension. No caller-supplied Leaving/Turn patch.
   Both priors, including the private nonce, are checked again with the view
   and contact at acceptance. A lost or rejected vote authorizes no cleanup.
3. Advance the lifecycle fence to `settled.pin` first. Block clears the mark
   and returns `end_child: false, leave: None`. Nonblocking acceptance returns
   `end_child: true, leave: Some(stamp)` and **does not remove** the child.
   Use `owner.end_marked_child(root, (&c, &stamp), harness, at, fence, by)`
   with this stamp (or the original prelude stamp after a no-news decision).
   Resume can clear it without rotating; equal-ms re-mark can replace it.
   A conflict at removal does not undo accepted news. Never fall back to
   unmarked cleanup, rebind or replay. `end_child_after_acceptance()` still
   gives `true, None` for legacy callers only. The driver must distinguish
   these paths; settlement changes neither the service nor the wire.

TS stores only `{at}`. On scratch, a second mark with those same bytes
cannot pay the first Stop's report or remove a resumed child. No new TS
slot, timing or output contract. `tests/settlement/loss/{leave,departure}.rs`
use real scratch writers and lifecycle removal with a test receipt fence,
not the service, process, suspension or full event sequence.

## Limits and failure handling

- One held bundle per consumer, 256 consumers per registration. Reject over
  32 MiB of admission units or slot JSON nesting over 32. A complete first
  read holds one new pass, not all of them. Charge by reference
  for retained identities, views including implied passes, update and patch
  vectors, fingerprints, slot values and both side records. This is not an
  RSS cap or a bound on upstream reads. Bound inputs and reply bytes there.
- A writer in flight excludes new submissions for that consumer. Cancellation
  still works. A checked-out claim or defer losing to a write ends with Busy.
  No gate held during ticket waits. A write that has not begun at the
  deadline is withdrawn: `Expired`, nothing stored, the slot is free. For a vote
  that is the deadline of the call, not of the report: the service gives the
  write 2.5 s from the vote's arrival, and a Stop can end it sooner (032-569). After it has
  begun, a lost completion or none for 30 s means `Ambiguous`, not cancellation. The slot stays quarantined
  even past expiry. Under lifecycle exclusion revoke the pin, drain **outside
  locks**, reread durable state before enrollment. For retirement use `retire`
  then `fence` on all three FIFOs. Failed fence forbids replacement.
- `tests/settlement*` exercise actual writers on disposable clones, including
  a paused writer after commit, retirement between stores, changed priors,
  same-ms replacement, competing consumers and lost output. No service,
  process, host acceptance, live evidence acquisition or wire proof here.
  A crash after output can repeat news. Assembly still owns these boundaries.

## Durable pre-admission observation (032-133)

In one scratch Main snapshot read `let stamp = c.turn_stamp(tx)?` next to
`c.turn(tx)?` and the other decision facts for the verified `consumers::Pin`.
Retain that pin and the opaque `consumers::TurnStamp` for **pre-admission**
only. In the new Main snapshot or writer check for that same consumer, require
`stamp.current(tx)?` alongside the original guards. False means departure,
replacement or turn rotation, even when idle bytes and timestamps match.
Recheck actual turn contents too: End, Trim and hold counts can change them
without rotating. Never use a matching stamp to transfer a live registration,
receipt, poll or wait token, or as proof of engine freshness. No history route
or transport is provided here.

New generations seed their private `dev.consumer-turn:<worktree>` slot with
`<generation>:0`. Kept generations do not reset it. Departure drops the slot.
The counter is canonical decimal u64 text, not a JS number. Both immediate
and held (including silent) rotations increment it in the same Main job as
the turn effects, using exactly the decision that advances the receipt pin.
A lost reply can still mean a committed job. Do not retry it. Missing stamps
(including older scratch registrations), invalid values or mismatched stored
generations fail stamp reads and rotations. Overflow rolls back rotation.
No lazy initialization or migration. Use a fresh registration or disposable
fixture. `tests/turn_epoch*` closes and reopens actual scratch owners; the
TypeScript turn slot, schema and protocol are unchanged.

## Lost ordinary silence (032-518)

Only the live ordinary news and Edit peek **no-vote** branches opt in.
Only `Ambiguous` from their standalone Main submission, with no possible
turn advance, transfers the exact submitter to `LostSilent`. It cannot
submit a side afterward. This is not inferred from Busy, elapsed time,
missing output or contact. A displayed offer with a lost positive vote
could repeat if Main missed. Votes, side ambiguities, immediate writes,
Stop, startup and history keep their existing settlement rules.

A later ordinary live Prepare (including native EnginePreflight or stamped
Admit) checks the requester and active durable turn under lifecycle exclusion.
Claim rotates just the receipt pointer, not the turn. Live reports or waits,
even checked-out polls, prevent claim. Cancel still works on the current ID.
Progress needs a later ordinary entry after cancellation or expiry, not a
wake guarantee while Pending. A stale first park cannot use the new pointer.

A non-resolvable slot blocks enrollment during all three worktree barriers,
outside requester and lifecycle exclusion. Any interrupted claim stays fenced
with its original registration time, epoch and holds. Another eligible entry
must prove all three barriers anew. Under renewed exclusion compare the same
engine, requester, durable state, caller's original prior and claim pointer.
Even same-generation lifecycle rebind defeats the old finisher. Check the
one hook deadline again before publishing the pin. Then drive the **new**
request normally. Neither the fence nor a projection acknowledges output.

## Unchanged Resume (032-1203)

An ordinary PreToolUse can keep the writer's news epoch. It cannot skip
receipt admission, the deadline, or the Main job. In the same IMMEDIATE
transaction, after the generation and caller checks, the query-only guard
must prove that the turn is active, clearing Leaving changes nothing and
encoding the turn again changes nothing. Apply both equal patches there to
check their stamps as usual. This depends on `Take::Resume` preserving
holds and rotating only on idle takeover. Keep these paths in sync.

Taking idle, clearing a leave or normalizing the turn still goes through
the mutation path. Bad stamps still fail. A retained epoch is not a vote,
a contact or evidence that results are current. Post still reads its own
consumer's view and checks the result evidence. Never reuse a receipt across
an engine, daemon or version change. A lost offer leaves news owed.
