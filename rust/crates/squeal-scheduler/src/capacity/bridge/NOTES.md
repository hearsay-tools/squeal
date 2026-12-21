# Host bridge (032-365)

The in-memory exchange between owner steps and the future host agent.
`Capacity::with_host(limit, registrations)` returns the pool and the
agent's one `Exchange`. `Capacity::new` stays clone-only and unchanged.
Owners and the agent meet only under the pool mutex. Nothing here does
I/O, waits or calls foreign code. The agent polls, drops the lock, does its
363 file work (`squeal-daemon/src/host_pool/`), then replies. No thread,
daemon or production wiring exists yet.

## Four lifetimes (H1)

1. **Demand interest.** A leased offer the host has not served records a
   demand `(purpose, host::Ask)` with a bridge-wide generation that only
   grows. Purposes per registration: planner, one return (keyed by the
   dispatch generation), analysis. At most three. Only a real offer (`Turn::offer`,
   `Permit::back`, `Analysis::try_backlog`) renews it, for
   `WAIT_INTEREST_MS` (250 ms) of the clone clock. An identical renewal
   neither counts a generation nor wakes the agent. A different key
   replaces it: the old generation is withdrawn first.
2. **Unclaimed stage.** `Exchange::staged` installs the agent's token for
   a live generation. It lives exactly as long as its demand: expiry,
   replacement, a planned turn without an ask, settlement elsewhere,
   cancel or retirement releases it (`Notice::Release`). The agent never
   expires a stage itself.
3. **Claim.** Under the mutex, an offer whose generation, kind, lane, want
   and least match the stage, with clone room for the minimum, claims it.
   `workers = min(clone room, staged, want)`. Alternatives later in the
   same turn reuse the claim up to its grant (maximum, never sum), only
   under the same host kind and lane (H3: no checkpoint permission for
   backlog work). A claim never expires: a stalled owner keeps it.
4. **Lease.** Settlement makes the slot's lease follow the clone slot:
   `Local(n)` keeps `n` (`Notice::Shrink` for the excess); no launch,
   `Remote` or `Unleased` releases. The lease then lasts until the flight
   retires after the exact ack, `away`, or the registration drops. A failed
   fence keeps the `Admission` (registration quarantine): nothing is
   released. An unwound turn releases only its provisional claim.

## Answers

- **Pending** (no answer yet) is not a refusal. `Grant { wait: true }`:
  the planner starts nothing on that ask and retries at 25 ms. A named
  batch therefore waits for the first answer and then takes a checkpoint
  lease; only a real `Answer::Busy` gives its edit-sized `Unleased`
  exception (`width.rs`, `batch`).
- **Busy** is TS's ungranted wait. A refused waiter keeps its clone queue
  place and renews it by offering, but does not head the queue (H2): a
  runnable checkpoint or slow junior may pass. Pending waiters still head
  it. A refused demand renews without clone room (it holds no stage); any
  other demand is recorded only by a clone-eligible owner with room, so a
  junior never holds a stage ahead of a senior.
- **Failed** is only an explicit pool I/O failure (TS `capacity.ts:103`,
  C10). That generation runs on clone accounting alone, counted in
  `Stats::failures`, `Decision::host_failed`, `Handoff::host_failed` and
  `Analysis::host_failed` for a once-per-episode note. Never use it for a
  timeout, a lost or slow agent, a mismatch, an unknown root or cap, a
  retired root or a stale reply.

## Widths

`Exchange::limits(root, Limits { most, budget })` gives `Pool::most()` and
the backlog budget denominator (background share slots under the project
cap). Until then the clone limit stands in. `Grant::most` is the permanent
cap, `Grant::full_width` the budget denominator (backlog: `budget`;
checkpoint: `most`). A Backlog or Turn ask whose minimum exceeds `most`
gets a no-reservation marker; `width.rs` asks again for the head alone at
its singleton width (`width(&files[..1], 1)`, always 1), as TS
`widthOver` does. The marker records no demand, so retries keep one
singleton generation. Temporary shortage keeps the multi-file minimum.
Slow and Batch above `most` are unsatisfiable. A return whose minimum
exceeds `most` is `Back::Unsatisfiable`, holding no queue place.

## Policy (TS `poolKind`, `poolLaneOf`)

`Ask::pool` and `Tier::pool`: Turn and Backlog are backlog unless the
tier's head was requested; Batch and Slow are checkpoint; a low group's
Slow asks the slow lane (`Group::low`). A return asks the fast lane with
its original kind (TS `local-permits.ts:83`). An explicit group request is
`Unleased` locally, so its remote return comes back `Unleased` too. The
clone queue keeps only Edit/Batch urgency.

Not settled here (separate rows): group `maxWorkers` as a floor versus a
ceiling (`groups.rs` `workers_per_file`), and JS node:test/pytest groups
whose files all run at once. The fast queue sets `requested` nowhere
today; a requested file behind the head counts as backlog (gated).

## Agent contract

- `poll(now)` with `now` read after the agent's last I/O. Per root, in
  order: `Withdrawn`, `Release`, `Claimed`, `Shrink`, `Demand`, `Running`,
  `Quiet`, `Retired`. Withdrawn always precedes the replacing Demand.
- Look for each `Demand` once (363 `acquire` with that generation), then
  reply with `staged` or `refused`. `Reply::Stale` on `staged`: release the
  token now. `Reply::Stale` on `refused`: withdraw that generation in 363.
  A `Withdrawn` for a generation not yet looked at: drop the look. Never
  withdraw before its reply (363 Caller invariants).
- `staged` checks expiry against the agent's own `now`, so slow I/O cannot
  revive a lapsed demand. A stage below the ask's minimum is stale.
- Re-look a live refused demand on the 2 s recheck, and promptly after any
  `Release` or `Withdrawn` of the same root (363: a waiter looks again
  after a release of its root). Every such change wakes `wait`.
- `Running` is the root's unleased workers (edits, fallbacks, beside, rooted
  analysis edits); map it to 363 `running`/`end`. `Quiet` is the quiet
  backlog count: call 363 `expect_backlog` and rewrite it at least every
  5 s while unchanged and nonzero.
- `wait(timeout)` reads the wake flag under the pool mutex, so a change
  between `poll` and `wait` is never missed. `Stats::wakes` counts
  false-to-true changes; renewals add none.

## Caller assumptions (wiring rows)

- The daemon maps `Admission::root()` to a 363 incarnation and calls
  `Exchange::limits` at registration.
- `Group::low` from the group's priority (engine `assembly/config.rs`).
- `Admission::expect_backlog(files)` from the lane's quiet wait.
- Analysis uses `Admission::analysis()`: an independent handle; with a host
  `Capacity::try_backlog` always refuses (no rootless bypass).
  `Capacity::running_edit` stays exempt but states no CPU on any root.

## Bounds

Per registration: three demands, one slot lease plus analysis tokens,
withdrawals and releases since the last poll. A root the agent never heard
of is forgotten at retirement; a known one stays only until the next poll.
Tokens come only from the agent, so a stalled agent cannot grow the
bridge. Pool work per call is linear in registrations.
