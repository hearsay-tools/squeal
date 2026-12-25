# Host bridge (032-365)

The in-memory exchange between owner steps and the future host agent.
`Capacity::with_host(limit, registrations)` returns the pool and the
agent's one `Exchange`. `Capacity::new` stays clone-only and unchanged.
Owners and the agent meet only under the pool mutex. Nothing here does
I/O, waits or calls foreign code. The agent polls, drops the lock, does its
363 file work (`squeal-daemon/src/host_pool/`), then replies. The
production daemon runs on it since 032-556.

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
4. **Lease.** Each running tier has its own lease, named by its run id
   (032-551). Settlement makes it follow the tier's clone charge:
   `Local(n)` keeps `n` (`Notice::Shrink` for the excess); no launch,
   `Remote` or `Unleased` releases. The lease then lasts until the flight
   retires after the exact ack, `away`, or the registration drops. A failed
   fence keeps the `Admission` (registration quarantine): nothing is
   released. An unwound turn releases only its provisional claim.

## One clock

Every entry (`Turn::offer`, `Permit::back`, `Analysis::try_backlog`,
`Exchange::poll`, `staged`, `refused`) first observes its `now` into the
clone clock (the latest any owner or the agent reported) and ends every
demand that lapsed on it, with its unclaimed stage (`State::host_clock`).
Only then does it look, renew or install. A renewal never revives a lapsed
demand, even one no sweep has removed yet: an identical offer after the
gap is a fresh generation and the old reply is stale. Claims and leases
are not demands and never lapse.

## Registration and retirement

`Exchange::limits` is the agent's registration of a root: `true` marks it
known, and its retirement then reaches the agent as exactly one `Retired`.
`false` means the `Admission` already dropped: the agent retires its own
363 incarnation. A root the agent never registered or heard of leaves
nothing at retirement, so unobserved churn stays at zero; a known root
leaves one tombstone until the next poll.

## Analysis lease and `Admission` drop

A lint permit's host lease lasts until its `AnalysisPermit` drops, even
after its `Admission` dropped: retirement releases the slot's lease and
every demand, but keeps analysis tokens, and `Retired` waits until the
last of them is released (the driver's `retire` would otherwise close a
lease a lint process still runs on). A retired root's `Analysis` asks for
nothing more. Required caller order: none for safety. The daemon should
still end or cancel its lint parts before dropping the registration, so
the root's mark is not held past the incarnation; the clone's own
`analysis` charge ends with each permit as before.

## Answers

- **The owner is told** (032-556). `Admission::on_answer` runs on the agent's
  thread after each installed answer to the planner, outside the mutex, never
  for a stale one, a return or a lint part. The daemon's alarm ends the
  owner's wait between two steps (`registration/handle/mailbox.rs`), with at
  most one in its mailbox. Looking every 25 ms put
  25 to 60 ms between a result and the next run, in which hooks met an engine
  that was about to change. The 25 ms look stays, for clone room and for an
  answer that got lost. The turn after an answer writes nothing by itself.
- **Pending** (no answer yet) is not a refusal. `Grant { wait: true }`:
  the planner starts nothing on that ask and retries at 25 ms. No slow
  file passes it either: a requested one needs no grant, so it would run
  before the fast files of the same `run --all` (`plan.rs`, `step`). A named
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

## Without the pool (032-556, `lost.rs`, `../fallback.rs`)

`Cap::Clone` is an ask the pool cannot serve: its root's pool answered
`Failed`, or no agent is there (`Capacity::host_lost`). It then runs on the
clone's own count, and all worktrees of the clone share one cap: `budget`
(the background ceiling) for backlog and lint, `most` (`hostSlots`) for a
checkpoint and a return of one. A runner that needs more workers than the
cap still gets its turn when nothing else runs. The clone does not see
other clones here: two clones that both fall back can together exceed the
ceiling, as two stable daemons without a grant do.

`host_lost(why)` ends every demand and unclaimed stage. Claims and leases
stay, because the gone agent still holds their permits: its owner drops it
only when `host_held()` is false. `host_again()` then gives the exchange
for a new agent, which registers each live root again. The clone stays on
its own count until that agent's first `poll`.

A test run, a return or a lint part that started on the clone's own count
holds no permit. It is part of `Running` until its ack or drop, so a pool
that works again adds its workers to this clone's mark: the background
ceiling of every clone counts them. It takes no permit file afterwards, so
another clone may still start one background worker (the floor), or a
checkpoint while less than half of `hostSlots` is granted, as beside an
edit's run. That is accepted: it lasts one run after a rare failure, and a
permit for a run that already goes would need a demand of its own kind.

`Exchange::report(root, gate, trouble)` carries what a look read and why
the pool cannot be used. `Decision::waits` lists the turn's denied asks
with that gate, `Decision::trouble` the reason, both for `squeal status`.
A named batch is never a wait: refused, it runs without a lease.

## Widths

`Exchange::limits(root, Limits { most, budget })` gives `Pool::most()` and
the backlog budget denominator (background share slots under the project
cap). Until then the clone limit stands in. `Grant::most` is the permanent
cap, `Grant::full_width` the budget denominator (backlog: `budget`;
checkpoint: `most`).

**Registered limits (032-376, decision 19219, 026-33).** A runner floor
above `most` runs at `most`, the tier whole. A runner floor is the
`least` of a Turn, Backlog or Batch ask (`width.rs`: the files' runner
width at one worker) and every return's `Entitlement` minimum. The agreed
minimum `least.min(most)` sizes the clone room, the demand's `host::Ask`
least, the claim and the return alike, and `Grant::least` states it so
`width.rs` keeps the tier. The 359 pool clamps `fewest` the same way, so
its stage installs. `want` stays raw, and so does the remote ask: only the
execution host knows its own cap. A background budget, a fair share, a
`Busy` refusal or one free permit of two is not a cap: the floor waits.
A Slow group ask's `least` is its workers per file and is never clamped:
above `most` it stays unsatisfiable. A batch's real refusal or too narrow
grant keeps its edit-sized `Unleased` exception.

**Before limits arrive** (and in a clone-only pool) the clone limit is
`most` and nothing is agreed (`Grant::least` is None). A Backlog or Turn
ask whose minimum exceeds `most` gets a no-reservation marker; `width.rs`
asks again for the head alone at its singleton width
(`width(&files[..1], 1)`, always 1), as TS `widthOver` does. The marker
records no demand, so retries keep one singleton generation. Temporary
shortage keeps the multi-file minimum. Slow and Batch above `most` are
unsatisfiable. A return whose minimum exceeds `most` is
`Back::Unsatisfiable`, holding no queue place.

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
- `Running` is the root's workers without a permit (edits, fallbacks,
  beside, rooted analysis edits, and every run or lint part that started
  without the pool, until its exact end); map it to 363 `running`/`end`.
  `Quiet` is the quiet
  backlog count: call 363 `expect_backlog` and rewrite it at least every
  5 s while unchanged and nonzero.
- `wait(timeout)` reads the wake flag under the pool mutex, so a change
  between `poll` and `wait` is never missed. `Stats::wakes` counts
  false-to-true changes; renewals add none.
- An owner's step notifies the agent only when it left the wake flag or a
  kick set (`Capacity::rouse`). `Stats::empty_wakes` counts the wakes that
  found neither; idle owners must add none (032-591).

## Caller assumptions (wiring rows)

- The daemon maps `Admission::root()` to a 363 incarnation and calls
  `Exchange::limits` at registration; on `false` it retires that
  incarnation itself.
- `Group::low` from the group's priority (engine `assembly/config.rs`).
- `Admission::expect_backlog(files)` from the lane's quiet wait.
- Analysis uses `Admission::analysis()`: an independent handle; with a host
  `Capacity::try_backlog` always refuses (no rootless bypass).
  `Capacity::running_edit` stays exempt but states no CPU on any root.

## Bounds

Per registration: three demands, one lease per running tier plus analysis tokens,
withdrawals and releases since the last poll. A root the agent never heard
of is forgotten at retirement; a known one stays only until the next poll
after its last analysis permit drops.
Tokens come only from the agent, so a stalled agent cannot grow the
bridge. Pool work per call is linear in registrations.
