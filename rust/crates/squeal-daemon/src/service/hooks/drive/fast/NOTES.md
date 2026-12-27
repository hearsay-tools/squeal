# Fast Stop driver (032-119)

`drive` calls `fast::run(&mut Live, Step) -> Result<Reply>` for unguarded
Stop, both SubagentStop forms and Pi Settle, including resumed polls. Use
127's ordinary Poll, Cancel and Verdict routes. A `Silent` or `Report(None)`
with a report id **still requires a verdict**. There is no new wire field.

## Ownership and timing

- `State::Fast(FastState)` and `Step::take_fast()` carry the 94 machine,
  the optional `LeaveStamp` and, for a missing main, its original absence.
  First Stop does not park a rendered registration.
  No SQL snapshot, delivery, reservation, engine evidence or side projection
  survives a poll. Step keeps the original prepare, bounded HEAD and clock.
  The 2 s budget includes setup. Fast wait is capped at 1.5 s, the matching
  waiting entry has until start + 500 ms. Git only runs on `ReadTree`.
- `observe` uses 122 Facts before preparing news. An in-flight inspection
  can delay preparation, never authorize news, completion or a current
  failure. Re-read under claim with `Both` for an existing nonquiet consumer.
  Confirm the actual observation, then revalidate its guard in immediate
  writers or the snapshot adding nested effects. At vote only the original
  patches count. Refusal is not silence. A Fresh that did not answer is never
  replaced by a Pending for the same read.
- A read whose evidence moved before any effect is discarded whole and made
  again, under the rule and bounds of
  [`reread`](../boundary/NOTES.md#a-read-whose-evidence-moved-032-521)
  (032-556). The next read starts from a new comparison with the disk, in the
  same phase, with the machine as it was. With the shared pool a run starts
  some ms after the result before it, so "a run started" is a change of its
  own and meets a Stop in normal use. Without the second read that Stop was
  silent. A first Stop's opening ends inside its transition: `unopened` lets
  go of it and stands on the epoch that it made itself, and refuses if
  anything else moved it. Never after an offer or a committed opening.
  `tests/service/fast/moved.rs` starts a run just before the comparison.
  Without an engine another session's vote or start moves the store in the same
  way, so `history::run` reads again too (032-995).
- One comparison with the disk (032-1066): it reads every installed package,
  0.2 s where `node_modules` is linked. The first look takes the publication as
  it is, since all ways from there compare: the news before its write, any other
  action right before it. A silent end within 0.1 s of the news' comparison asks
  the engine only whether that evidence still stands, and the store as always.
  Text and a hold have their own comparison. Another read starts with one.
- `recorded.rs` (032-1059): while a recorded failure may be untold, the live
  reads end 0.5 s before the Stop does. When the last look saw none they end
  0.3 s before it. Then, or at a refusal without another read, it tells the
  failures that count at the key of now and whose files the hook has compared
  with the disk, as not confirmed. News only: no block, no hold, no end, no
  pass, nothing of code or lint. Without one it looks once more 0.3 s before
  the end: an engine that takes an edit in withdraws all keys first (032-1066).
  After that the live reads go on to the same end as before. Not for a child, a quiet Stop, a first Stop that opens its
  registration, or a poll that starts later than that.
- `arriving.rs` (032-1066): beside many short runs a result comes every few ms,
  so every read moved and the Stop used up its time (1.8 s with 2,000 files,
  stable 0.14). After a refused read it looks at an inspection and the store. It
  ends the turn there if tests run, the engine stands at the revision and the
  withdrawals of that read and knows of no edit (`Control::no_edit`), no failure
  and no other news is untold, and no policy can hold the turn
  (`Facts::may_hold`). The end is as that of the waiter's late end: it names
  what is pending, and has no proof of a current result. An untold failure is
  told as in `recorded.rs`. The write of the end is guarded by the same store
  read, so a failure recorded before it is told, not passed over. Not for a child.
- The job that writes the registration compares once more. When it meets the
  store of a run that started since, it rolls back to its savepoint and sets
  `StopSides.moved`, so the Stop reads again (032-894). Only that branch and
  `prepare` set it: a Conflict after Main committed is never read again.
- Speaking deltas nest main hold count or child Leaving clear. A departing
  child retains the mark guard through acceptance, even for suppressed Codex
  output. Fork cleanup and departures without a delta are immediate. For a
  silent Pi handed clear, `Bundle::split_registration(tx)` moves the original
  clear and cleanup to the held vote and leaves a guard on immediate contact.
  A rejected verdict, prompt or new generation cannot silently pay that debt.
- Null contact commits before deciding again. If an idle main would silently
  End, `Bundle::stay_idle_at_stop(tx)` preserves that prior until End instead
  of briefly retaking the parallel Slow poll's turn. A clone of `stop::Fast`
  only predicts that branch. It never replaces the actual attempts or clock.
  A blocking null contact may instead rotate our own pin. Re-reserve using
  the advanced Live pin, not the spent checkout. Any intervening prompt
  invalidates the old pin. No delta gets prepared twice on End retries.
- Only `Applied::Moved` retries a guarded End. Third miss blocks with the
  last decided status, not a claim about the new revision. For that count
  the old revision cannot match: compare the hold budget and waiting record
  under the same generation and turn. Only successful End can nudge pending
  work (best effort, 100 ms cap in Handle). Fast never requests groups.

## Registered Stop host limit (032-250)

- Use the original Stop delta's `news::render` at 10,000 UTF-16 units. It
  shares the complete render's assembly. Only an overflow can leave a cut
  disclosure. The tail, including `why`, stays in that assembly. Append
  the paired known or recorded lines afterwards. Policy, last hold, stopped
  notice and fallback status are outside this delta budget. No new read.
- Send the joined answer. The shell alone applies the Codex or Antigravity
  cut. A long command can even make the cut text exceed the nominal limit
  ([245](../../../../../../../../docs/specifications/032-rust-core/research/wave-7-host-limit.md)).
  Never use visible text to infer payment. The same Codex prefix can hide
  either an immediate hold or a held delta with its count. A rejected vote
  pays neither the delta nor that count. `checked` still requires the actual
  1 MiB encoded reply before spending or offering, including the report id
  when present. Ordinary Tool, Prompt and registration debt remain strict.

## Missing main on an engine (032-148, 204)

- Like `src/harness/shared/stop.ts`, wait before registering. Only a missing
  nonquiet main reaches `observe::grace`. Pair 101 `Owner::inspect` with
  `External::absent_status` in a short Main snapshot. Count runner refinement,
  stored pending minus group lanes and queued/running keyed test files.
  Holds skip grace. This can only postpone registration, never prove current
  outcomes. `stop::Fast::grace` shares the clock and cap with registered Stop.
- `Service::event` admits missing Poll and Cancel to `drive`, which routes
  them to `fast::control` before any receipt checkout. Keep using the original
  server and engine, harness, session and agent, and only the latest WaitId.
  `Engine.absent` holds at most 32 waits, one per consumer key, scavenged on
  admission. Each retains the original bounded entry and Fast state until the
  2 s deadline. No evidence or receipt. Any lifecycle epoch change of this
  session on this engine invalidates the wait, even a different agent or an
  open then end. Another session's opening is no change of this one: `Epochs`
  counts per session, and `first_stop` waits while another one opens or starts
  (032-895), then compares its evidence with the disk as always.
- Poll checks out once. Cancellation can still win until token rotation or
  removal immediately before first admission. The lifecycle fence rechecks absence
  under exclusion. Only this call's own committed registration can seed speech.
  A failure during grace is in that header, not a held delta. A failure after
  the seed remains owed. `tests/service/fast/first.rs` exercises both cuts.

## Missing main without an engine (032-231, 239)

- Only a nonquiet, unguarded main Stop with checked launch suppression and
  `Prior::Missing` can open here. A private pair releases lifetime and entry
  between observations. On Ready, `Observe` rotates an unbound token. Keep
  the same history epoch, literal inputs, Main inode, policy, clock and original
  absence. Recheck even after a Git probe. Never follow an arriving engine.
- Both routes use `Opening::open` and `Owner::first_stop` after grace. Check
  the [first answer](../../../../stop_text/NOTES.md#fast-envelope-032-201-249)
  on the actual uncommitted consumer. Only the live path can nudge. Success
  returns the opened generation without a vote or ordinary registration debt.
  Lost output does not undo a committed opening. The side stores commit
  separately; [the frozen plan](../../../../surfaces/NOTES.md) is not a
  cross-store transaction.

## Differences and integration limits

- Live 109 owns liveness and refuses stale observations. No engine launch,
  fallback to recorded history, or process assurance here. Only a fresh
  projection after grace can authorize a live current claim.
- The JS engine rejects lint-enabled registration. `tests/service/fast`
  exercises code with live evidence, and explicitly supplies 122 History
  for seeded lint and the requested-stop versus outage test. These run the
  same decision and settlement through `Service::event`, not a live lint
  producer. `first_dispatch_delivery.rs` separately checks seeded lint on
  an actual peer. Test-only `Step::fast_fixture`
  also injects real tracked edits just before three guarded writes.

## Child admission and removal (032-159)

- Ordinary `drive` marks each registered real child anew, active or not.
  A separate Leave before ensure must return the committed stamp (150/162).
  On distinct admission resolve the local pin first, compare harness,
  generation, durable turn and leave under exclusion and check quiescence.
  Use `let step = hooks::drive::Step::take(ctx, hook)?;` then
  `ctx.fast_after_leave(step, stamp)` with that `consumers::LeaveStamp`.
  Only a real child Prepare. This does not mark again. No authority from
  parsed bytes alone. Poll and verdict still use `drive`. No launch or new
  route here. A fork still uses unmarked immediate cleanup.
- `FastState.leaving_at` holds the stamp, not just TS's `{at}`. An equal-ms
  re-mark now supersedes the older Stop even on an unchanged active turn.
  Compare on polls, in silent contact and immediate clear, and bind the
  exact clear or departure to held news. A positive nonblocking vote
  advances the fence before `end_marked_child` checks again in Main.
  Failed removal does not undo accepted news. Never retry Busy or a stale
  decision, adopt another mark, or fall back to unmarked cleanup.
- For 142 the callback is now `depart(owner, book, (pin, stamp), by)`.
  Keep the original consumer and use this advanced pin in the fence and
  `owner.end_marked_child(root, (&consumer, &stamp), harness, at, fence, by)`
  before releasing lifetime. Veto or an accepted block does not call it.
  Unmarked private departure is refused even if the Main vote committed.
  Tests cover scratch service and suspended books separately, not private
  dispatch, caller output, or atomicity across stores.
