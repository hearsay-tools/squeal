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
- To resume 189, authenticate the observer, bind the original policy, clock,
  generation and durable turn, restore against the local receipt turn and
  compare any accepted stamp against Main. Use `State::slow(machine, stamp)?`
  with that **verified** `Option<HandoffStamp>` (None before acceptance).
  This checks time agreement only, not provenance. Supply this state in Step
  with the original deadline, clock and Git cache. `run` then skips `begin`
  and RecordWait. See 214 below for admission and history. Transport is separate.
- The 157 retry also converted an expired no-handoff Silent to Pending when
  Main moved during projection. `expired_without_handoff_is_terminal_even_if_main_moves`
  forces this by changing idle without a stamp. This reproduces the symptom,
  not the specific writer at f299509d97. On such movement confirm absence in
  Main before finishing. A raced stamp still gets live observation under the
  original clock. No extra RecordWait or sleep. `tests/service/slow/handoff.rs`
  also covers the stale boundary, same-ms End before and after acceptance,
  group admission and the real takeover guard. No shipping parity claim.

## Unbound observation (032-214)

These are service-only calls, not dispatch. Keep the original validated
Settings and unguarded main Prepare. Resolve pins under exclusion, compare
the entry prior and reserve capacity **before** mutation. One event, not
one RecordWait per observer. Do not retry refused or ambiguous effects.

1. Peer: `ctx.slow_seed(hook, &local)` then 192 `record_wait_stamped`.
   Private: `ctx.slow_private_seed(hook, &local, &turn)` also returns the
   207 Original from that same policy. Use `original.sample()` for
   `record_wait_issue`. Both require an eligible group, the original 190
   Local and the caller's Main guard. Advance on confirmed commit, then
   `seed.recorded(stamp)` with that commit's stamp, not a later read.
2. `ctx.history_slow(hook, state, win, burn)` takes one RecordedStop step.
   Pass `None` for a peer. For private, supply `Some(&mut callback)` to
   resample the binding and surrender Issued once, only on terminal win.
   `finish_observer` checks both guards and burns with the optional hold
   in one writer job. Keep the same owner for `SlowStep::Done(reply)` and
   any terminal vote. Never send a private Pending. After `Delay(state,
   duration)` or `Tree(probe, by)`, release ownership before waiting or
   probing. `probe.complete(head)` remembers even failure. Re-select the
   owner on each step. `state.retention()` gives 213 the machine to bound
   and other bytes to charge. No evidence guard or decision is retained.
3. Private to first Ready: consume `state.freeze(&original, local)` once.
   192 burn and 193/207 authentication belong to the trusted receiver.
   Under its deadline call `ctx.restore_slow(hook, &original, auth)` with
   the reverified local Original. Restoration checks a policy and handoff
   snapshot, not an outcome. Immediately step under that same Call.
4. First engine: `ctx.resume_slow(hook, state, win)` wins before handoff
   to the live book. Rebase only the local receipt turn after checking g,
   durable turn, accepted nonce and policy. The 207 admission limit caps
   the first Call, not future Polls. Only 127 may continue a live Pending.

D15: TS can speak from stored current rows. RecordedStop instead reports
matched history, not engine freshness. A deliberate stop excuses open
work but not an untold failure. `tests/service/slow/history.rs` and its
children exercise both, including a rejected vote after a charged hold,
movement, and arrival with a spent name and the original budget. These
are scratch service tests, not process transport or launcher parity.

## Direct engine admission (032-228)

For an already selected engine, send **one** tag 12 `Admit` with that
registration, `Prior::Expected` from preflight and an unpinned main
`Prepare(StopSlow { guarded: false })`. No RecordWait prelude. This is a
first entry, not 214 resumption. `Call::admit_native` uses `direct_slow`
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
replay on loss. No peer selection, observer transfer or CLI routing here.
