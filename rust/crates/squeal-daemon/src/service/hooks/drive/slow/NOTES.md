# Live waiting Stop (032-120)

Private scratch service only. `drive` already routes `Event::StopSlow` to
`slow::run(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply>`, including
guarded skips. No new public types, wire fields, registration or launch.

## Call order

1. Skip guarded, absent and child calls. For main use 94 `Slow::begin` with
   the original 127 clock and receipt turn. With a waiting harness and a
   required group, commit 103 `RecordWait` before the first poll, even at
   max holds or on sequential Antigravity. This records the actual harness,
   version and registration. Check eligibility policy and exact consumer,
   harness and receipt pin, **not** a result guard. Startup can publish a
   new inventory during this write. Use 143 `Policy::begin_slow` before
   reading results or side stores. No historical current claims.
2. Keep 94's machine (including requested names and deadlines) in 127
   `State::Slow` or `State::AcceptedSlow`. Handoff is the stamped idle End, not mere idleness. Use
   `clean_head` once on `ReadTree`, caching even a failed probe. `Pending`
   releases the lane, not the turn fence. Never rebind an old wait.
3. On Request, win cancellation before calling 101 `request_groups` with
   all named test groups once under the original remaining budget. No
   promotion. Ignore the count as evidence. `request_lint_groups` is the
   Wave 9 seam, not a result. Wire it to the lint producer with the same
   deadline, not the test owner. Assembly `config.rs` currently rejects
   `lint.enabled: true` before JS engine startup (the attempted live lint
   fixture lost its handle with `BrokenPipe`). No live lint execution proof.
4. Capture 126 reason and status from the same 122 facts, display, status
   and ordered `untold`. `Decided::finish` consumes its input, so render
   twice from these inputs when eligible for news, never reread to create
   a fallback. Check the encoded fallback (1 MiB) before spending
   the hold. Confirm the original observation. Win the poll and commit
   `TakeHold` with holds, handoff, revision, receipt turn and the original
   writer guard. This rotates the pin and spends the hold even on loss.
5. Only after takeover reserve on the advanced pin and prepare 110 news
   at that revision. Missing, moved or over-wire news leaves the decided
   status and no receipt. Immediate silent delivery uses its own guard.
   Speech offers only the exact admitted bundle. A rejected vote leaves
   news owed. A later vote cannot acknowledge a recovery it did not show.
   Claude and Codex block, Antigravity continues. As for [registered Fast
   Stop](../fast/NOTES.md#registered-stop-host-limit-032-250), only the
   shell applies the host cut. Even a rejected news vote leaves the earlier
   takeover and hold intact. A refused fallback never takes the turn.

## Integration cuts and D15

- TS `stop-slow.ts` polls inside a hook process. Rust returns bounded polls
  on the original turn. Both require a stamped handoff and count a hold
  before speech. Native refuses a superseded poll even if a prompt or
  accepted wake is followed by identical handoff bytes in the same ms.
  The service tests force both cuts plus a rejected wake. For 119/134:
  initial idle, matching RecordWait, Fast silent null, End must preserve the
  receipt turn. On the pre-119 base, `heard_at_stop(tx, false)` followed by
  `book.silent` resumed idle before End, cancelling Slow. Fix the silent
  Fast path, not old-token rejection. These tests drive End directly.
- TS can use stored current rows. Rust requires 111 `Fresh`. Before handoff
  use only historical control state. During an all-required queued/running
  flight, inspect only to route, require the open paths proven queued or
  running in 122, and recheck before acting. A pending-only hold gives the
  decided status without news or a current claim. Never retry a failed
  fresh read as inspection. `running_required_file_uses_one_budget_and_one_request`
  gates a real JS flight across the original timeout and observes one start.
- Mixed flight integration for 136: settle `a.test.mjs` in `suite`, add
  gated `x.test.mjs` to that same required group, request through Slow and
  keep `x` running through the timeout. Only `x` should appear in the open
  reason. Pending would demote `a` too. This driver routes that case (and
  unrelated running tests) to Fresh. On this base a full refresh can wait
  behind JS, consuming the socket budget. Needs 136's stable fresh cut and
  integration test. Not claimed here.
- Test and lint request loss do not prove completion. TS ignores socket
  errors. A refused 101 submission fails the live call rather than replaying
  an ambiguous mutation. No absent-engine routing, process, host acceptance,
  benchmark or parity exception claimed. `tests/service/slow*` exercise
  service dispatch, control votes and scratch Node hosts. The recovery
  assertion uses 122 Stop delivery after two silent Slow entries, then two
  more delivery reads after acceptance. Tool delivery has separate initial
  registration debt in this fixture.

## Observation movement (032-157)

- A gated JS failure after an all-running projection changes 122's
  inspection. Previously `recheck()` returned `inspection changed` and the
  driver lost its checked-out wait to `Unavailable`. Separately a committed
  End can change Main without changing the receipt turn. `Pending` used to
  skip that comparison even though a poll can advance 94's clocks and names.
- `hook_read::Step::movement()` distinguishes inspection and Main inequality
  from errors. Other drivers keep strict `recheck()`. Slow polls a bounded
  clone. On inequality discard the entire proposal, including any rendered
  hold. Park the old machine with 127's original clock, HEAD cache, turn,
  deadline and cancellation checks. Return a 1 ms host poll, not a local
  retry. Never re-enter Prepare or replay dispatch, takeover or news.
- This cut is before effects only. Policy, side, authority, read and Fresh
  confirmation failures remain refusals. No inference from error text,
  Busy, or a failed writer guard. See `tests/service/slow/movement.rs` for
  both cuts, real dispatch counts, rejection and cancellation. The separate
  competing-writer case is 156; joined process coverage belongs to 139.
- Since 032-556 an engine that went on during a Fresh read is movement too,
  but only `hook_read::published`: a publication, or a run that started or
  ended. With the shared pool a run starts some ms after the result before
  it, and a poll in that gap lost its wait when the next run started. Policy,
  side and authority still refuse. See `movement/starts.rs`.
- An edit during the read makes the engine refuse as Busy until it has taken
  the edit in. The client gives a refused Stop up: no hold, no failure news.
  So the same poll asks again for up to one second, inside its own deadline
  and the original one of the wait for the groups, then refuses as before.
  The request for the required groups does the same: a refused one queued
  nothing, and each try compares handoff and policy. See `movement/edits.rs`
  and `movement/groups.rs`.

## First accepted handoff (032-200)

- A millisecond timestamp is not identity. TS checks idle and time. Here a
  second End can leave both the turn and the public idle bytes unchanged.
  The old waiter used to take that successor's hold. Scratch v4 pairs the
  first **accepted** timestamp with 191's nonce from `facts.guard.handoff()`
  in the decision snapshot. Compare on subsequent observations, including
  after Git, after winning cancellation before group dispatch and inside
  TakeHold via the same guard. No lock spans the call to the engine: a later
  End cannot recall an already submitted request. No replay. Trim retains
  the nonce. Movement before acceptance discards the tentative pair.
- The 157 retry also converted an expired no-handoff Silent to Pending when
  Main moved during projection. `expired_without_handoff_is_terminal_even_if_main_moves`
  forces this by changing idle without a stamp. This reproduces the symptom,
  not the specific writer at f299509d97. On such movement confirm absence in
  Main before finishing. A raced stamp still gets live observation under the
  original clock. No extra RecordWait or sleep. `tests/service/slow/handoff.rs`
  also covers the stale boundary, same-ms End before and after acceptance,
  group admission and the real takeover guard. No shipping parity claim.

## Unbound observation and Ready resume (032-267)

1. A private pair and a Ready peer use the same `observations::record`.
   Compare the original turn and generation under exclusion. Begin the
   policy from `Prepare.started_ms` and advance on confirmed RecordWait.
   Keep the stamp returned by that commit. It is not a receipt.
2. Each `history_slow` step checks the policy, registration, wait and
   accepted handoff again. Release ownership before sleeping or probing Git.
   Check cancellation at effects. Take a terminal hold through the ordinary
   guarded writer. Only a held offer can keep the pair for its verdict.
3. If Ready appears between private steps, the child redirects the caller
   once. `recorded_slow` on Ready rechecks Main and the original policy,
   including any accepted End nonce. Rebuild the wait on the local receipt
   turn with the original start, group budget and Git result. Do not write
   RecordWait again. Bind to the first live engine or continue unbound on
   this service. Never retry a refused or ambiguous call.

D15: TS spends a group name even when it has no endpoint to ask. Ready may
ask an open group that private could not dispatch, within the **original**
budget. No actual request is replayed. A live Pending stays on that engine.
`tests/hook_process/history/arrival.rs` checks dispatch, a stable wait row,
the group deadline, one hold and delivery debt after lost output. Historical
holds still describe matched history, not engine freshness.

## Direct engine admission (032-228)

For an already selected engine, send **one** tag 12 `Admit` with that
registration, `Prior::Expected` from preflight and an unpinned main
`Prepare(StopSlow { guarded: false })`. No RecordWait prelude. This is a
first entry, not a Ready resume. `Call::admit_native` uses `direct_slow`
to compare the caller's generation and durable turn to a local `TurnStamp`
under lifecycle exclusion. With required groups, `record_wait_stamped`
checks that same stamp and harness in Main. The live policy starts once
on the actual receipt turn (not the durable counter), with the original
127 clock. The same Step keeps the policy digest across polls. No groups:
silent, no write. A prior wait is neither required nor an event token.

Keep the first engine reply. Use tag 9 on the same server and registration
for Poll, Cancel and Verdict. As on tag 9, a parked Slow token survives a
concurrent Fast End writer (156). Parking is not a decision or a lease.
A pending writer still prevents checkout, and a turn advance discards the
token. Stale admission grants nothing. Once RecordWait commits it is
registration evidence even if later observation or transport fails. Never
replay on loss. No peer selection, private redirect or CLI routing here.
