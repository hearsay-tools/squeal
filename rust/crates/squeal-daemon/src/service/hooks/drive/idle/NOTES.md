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
  122 Facts, recheck, and move its guard to 103 End. Evidence that
  moved during the read or at the write costs a new read, as in the fast Stop
  (032-562, `../reread.rs`: five at most, inside the hook's deadline). Nothing
  is written or offered before the End, so no read repeats an effect. The last
  miss, and any other failure, is a refusal: Pi and OpenCode send the end
  again (`rust/shims/*/NOTES.md`), Claude's waiter records it (032-510).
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

## Giving up a watch under pressure (032-1104)

Only a confirmed, stamped Claude wait can yield. A poll that sees no saved
files and no new-file scope marks the parked receipt. A write to that
consumer clears the mark, even between checkout and return: a late End can
leave debt on the same turn. Checkout itself still pins the engine. A poll
and its identity checks count as contact for expiry, not as fresh use for
`make_room`. Admission and other hooks still count as use.

The displaced waiter keeps its lock and original deadline. `resume_wait`
looks for a replacement but never starts one. A new edit outside the old
Stop scope belongs to the next turn, not to that waiter.

## Sleeping on the line (032-1429)

Claude's waiting hook does not ask while there can be no news. The daemon keeps
the connection of its last poll (`Service::hold`), and closes it when news can
come. The hook pauses for `retry_ms` as always, then sleeps on that connection
for 60 s at most, and asks. Nothing is sent on the line, so a daemon or a hook
of before only closes it and both go on as they did.

News needs an ended turn with scope, and a file that counts for it. While the
turn goes on no line is kept: other programs can write its end into the store,
as the hooks of the stable do, and only a question finds that. After it the line
is kept

- without scope, until a write to this consumer (`may_yield`, as in 1104), or
- with scope, while the engine has nothing queued, running, held, grown or
  ended and unsaved, and stands where it stood before the look (`Moves`:
  revision, events, readiness, and how many commits under this worktree's
  name changed a row: the writer counts them, whoever asked for them).

The times of the clock are all in that list: a hold of the worktree, a second
look at a new failure, a run that ended but is not saved. Then the hook asks as
before. An engine that comes out of one of them writes or changes `Moves`.

`Book::hold` looks at the wait's ID, `may_yield` and `Moves` under the lock in
which a write clears them: what came between the answer and the hold is seen.
`tick` compares `Moves` each 25 ms. Everything that ends a wait drops its line.
Another program that writes the rows of an idle session is heard at the next
question, after 60 s at most. The line is
one file handle and no thread, and none is kept once half of the process' file
handles are in use (`sys::spare`).

Pi and OpenCode share the loop, without a stamp, and ask four times a second.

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

## Claude before a service exists (032-211)

After 116 exclusion and registration grace, keep the original `TurnStamp`
(from `pin.turn_stamp(tx)?`), literal settings, loaded policy, normalized
Claude main Wait `Hook` and monotonic `news_by` (not the extra 2 s). Only
on proven service absence, before **any** private acquisition:

```rust
stamp.select_history_idle(&scratch, &settings.root, &policy, &hook, news_by)?
```

- `Continue(delay)`: no work selected. Check cancellation, sleep outside
  ownership for at most that delay (250 ms or less), then select the owner
  again. No change-marker cache. This does not prove continued absence.
- `Break(())`: re-select immediately. No information about *which* action
  to take. On a historical route admit with `Some(&stamp)` and use 195
  `ctx.history_idle(&hook, news_by, win)` from scratch. It may still delay.
  Only this admission can Trim or touch Seen, or reserve and confirm a Wake.
  Suspend the private book before output. Keep 116 through vote or exit.
- `Err(Refusal)`: not quiet or permission to launch. Never downgrade after
  first service contact or a failed operation. Bind any arriving engine on
  its own checked path. The caller owns cancellation, host deadline, and
  pinning the original settings and policy through admission.

This default-feature hint reads one validated Main snapshot. In-turn,
empty and timed-out waits skip the test inventory. Otherwise it uses the
bounded 102 history read, stored pending checks and queue phases from that
same snapshot, 129 key matching and 94 polling. Planning runs after SQL.
There is no child temp directory to normalize against; guarded admission
replans with its own. No result or guard crosses the gap. A rekey selects
immediate admission even without news. Once 195 confirms and commits the
trim, a return to the original key cannot revive the debt. A rekey entirely
between guarded reads cannot be proven from a hint. No durable history of
every intermediate key is available. Tests use synthetic scratch rows and
real guards, not CLI routing, cancellation wiring or timing measurements.

## Peer Claude Wait (032-230)

- 223 keeps the waiter on one Ready service. For a validated main Wait
  with `Prior::Expected(stamp)`, call `hooks::peer_idle::IdleInput::expected(hook,
  &stamp)?` once before reserving 213. Use `input.expiry()` for that slot:
  the original timeout plus 2 s for Seen, debiting setup. `end` below bounds
  one operation only. No cancellation or receipt authority in the resume.
- `service.peer_idle_step(settings, original, input, engine.as_deref(),
  end, &mut output)?` takes the original literal settings
  and Prepare, not Poll. First peer admission uses `None`; on each Poll
  check out the original before selecting this root's current engine. Use
  the same checkout for the win and any subsequent park. Cancellation of a
  quiet poll is checked at park, not by spending its token in the driver.
- `Continue((resume, delay))`: `output.publish` charges `resume.retention()?`
  and publishes the already encoded ID. Client sleeps. On the next
  call use `IdleInput::Resume(resume)`. Only the same peer epoch or a first
  checked engine can continue. Both require the original generation, durable
  turn and policy. A transient engine between observations cannot be tracked
  continuously. A different history epoch is refused.
- `Break(value)`: return the already encoded answer, drop checkout. A peer
  Wake stays on its History epoch for the vote. Even a first live Pending
  is bound: Poll/Cancel/Verdict on tag 9 only. Never return to the table,
  retry on loss or fall back from refused selection. Scratch callback tests
  cover this handoff, not socket dispatch or the caller's waiter lock.
