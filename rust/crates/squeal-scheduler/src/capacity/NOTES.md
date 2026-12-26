# Clone admission (032-60) for 68 and 69

Create one `squeal_scheduler::capacity::Capacity::new(limit, registrations)`
per clone. Both arguments are `NonZeroUsize`. Clone the handle, not the
budget. `register() -> Option<Admission>` takes one place until drop. Refuse
registration on `None` (full or checked u64 incarnation ids exhausted).
Use a fresh handle on restart. The handle is not cloneable. A retiring owner
can affect only its own place, even if a replacement has the same root,
writer token or planner run id. Do not send handles to writers. Filter old
replies by incarnation **before** calling the engine or touching admission.

## Drive one engine

Use one monotonic ms origin across the clone. Drive on input, ack and wake.
One turn per step, even with no asks or while waiting on the writer:

```rust
let mut turn = admission.turn(now);
let stepped = engine.step_with(now, epoch_ms, |ask| turn.offer(ask), event);
// A step that returned before planning, or kept a refused plan
// (`engine.kept_ask()`): `interrupted`, else `finish`.
let decision = turn.finish(engine.charged_tiers()); // before ?, publish or wait
let mut wake = stepped?;
if let Some(retry) = decision.retry_at {
    wake = wake.min(retry);
}
// Surface decision.unsatisfiable in the last observation, if present.
```

After `engine.ack(token)?`, immediately call
`admission.turn(now).interrupted(engine.charged_tiers())`. No other step between
ack and that observation. A tier stays in `charged_tiers()` through cancel,
report, rekey, write and rollback, except a backlog slot whose run ended
cleanly: it runs nothing more, and the next file can have its place while the
result is saved (032-602). For every other tier, neither `executing == false` nor a failed
ack is release. Fence and retire on ambiguity. Resolve outstanding writes,
shut down the engine, then drop `Admission`. On owner panic discard that
engine, never resume an interrupted turn. Dropping an unfinished turn clears
provisional width and queue position, not previously admitted work. Dropping
the registration removes all its accounting. This does not stop children.

## Rules and bounds

- Every tier of an engine has its own charge, from its start to its exact ack
  (032-551). One turn starts at most one tier. No call to `engine.step()` (unlimited grant), no
  lease from a callback count. Under the pool mutex, an offer reserves its
  width **before returning**. Alternative asks in one decision can reuse
  that width and grow it to the maximum granted, never the sum. Each
  `Grant.full_width` and `Grant.most` are `Some(limit)`. No lock spans a step, event, I/O,
  host call or writer wait. An owner that stalls after an offer keeps that
  reservation: expiring it could spend the same slots twice.
- `finish` replaces the reservation atomically with `Allocation::Local(n)`
  or returns it all on no launch or other allocation. A local width larger
  than this owner's reservation or continuing charge is a programming error.
  `Admission::tail` lowers it to the files that still run (032-777, TS
  `executeTier`): never below one before the ack, and nothing raises it again
  but a new ask. The caller leaves out slow tiers, whose workers are not files.
  `usage().local + reserved <= limit` in one snapshot. `Unleased` starts
  without permission (edits, requested groups and batch fallback). Charge
  `tier.files.len()` separately as `unleased`, like `tiers.ts:unleasedCpu`.
  Only new offers shrink, by this footprint down to zero. An unleased start
  can exceed the limit and race a prior offer. This is **not** a hard bound
  on processes or host CPU. `Remote` costs nothing here. No remote dispatch
  or cross-clone arbitration.
- `Edit` and promoted `Batch` asks precede `Turn`, `Backlog` and `Slow`.
  No preemption. FIFO within each class, including a wide head waiting for
  room. A change of class rejoins at the tail. A busy higher class can delay
  lower work. A denied turn without a grant or launch keeps one place and
  gives `retry_at = now + 25` (saturating). No release notification or
  sleep in the pool. Keep earlier engine wakes, including 5 ms runner polls.
  Bound same-time turns. A planned turn (`finish`) with no further
  ask withdraws interest at once. A step that returned before planning, one
  that kept a refused plan (`WorktreeEngine::kept_ask`, 032-602: it is polled
  more often than it plans, and the agent answers in between), or the
  observation after ack, calls `interrupted`: demand is unknown, so a
  waiter keeps its place without renewal or a retry wake, and a non-waiter
  gains none (032-353). Only an offer renews. After 250 ms without renewal
  another caller may bypass a stalled waiter, never a lease.
- `least > limit`, `least > want` or zero minimum: refuse, report the first
  such `Ask` in `unsatisfiable`, do not queue it or add a retry wake. A later
  lane can still run. Keep stepping on normal inputs and engine deadlines.
  Bound memory by one charge per running tier and one waiter for the planner and each return, no file
  lists or history. Pool work is at most linear in that registration bound
  per offer or observation. The engine owns its lane count and I/O deadlines.

## Remote dispatch and local return (032-361)

Remote work costs no local permit here, slow and group tiers included (032
D16). Each routed dispatch gets one `Handoff::flight(Entitlement::of(tier,
selected works))`, which charges its tier at once; a newer flight of the same
tier retires the old one and its wait. The
entitlement is fixed at dispatch: kind, what it holds (the tier's
`Local(n)` lease, its unleased charge, or nothing for `Remote`), and the
local width and minimum (`n` and `least.min(n)` for a lease; the files'
runner width and floor, as `width.rs` asks, for `Remote`).

- `back()` on a dispatch that still holds its lease or charge answers it
  and touches nothing, before or after its turn settles (TS
  `TierPermits.back` with `#gaveBack === null`).
- An unleased dispatch returns unleased at once, never waiting on slots.
- A `Remote` dispatch (`queues()`) never calls `back()`: the engine ends it
  and the planner starts its files again (032-551). What is below is for a
  dispatch with a local lease or charge that gave it back with `away()`.
- A leased return asks for the last grant it gave back (the entitlement
  at first), never below `least.min(want)`, and only as the head of the
  clone queue in its class (Edit and Batch first). `Busy` is a wait; a
  minimum above the clone limit is `Unsatisfiable`, permanent, holding no
  place, and is not clamped. With registered host limits it runs at the
  permanent cap instead (032-376, `bridge/NOTES.md`, "Widths"). The host
  pool answers a failure separately from `Busy`.
- `away()` gives back only what is held, idempotently, and remembers that
  grant. `cancel()` ends a wait or returns what `back` took before the run
  started; a dispatch's own lease stays the tier's. Charges otherwise end
  only at a settlement that no longer names the tier.
- A return's wait is its own queue entry keyed by generation. Planner
  turns and their withdrawal do not end it. It ages by `WAIT_INTEREST_MS`
  on the latest engine `now` any turn reported (the clone's one origin):
  a return that stops looking loses its place while its `Permit` lives,
  and a planner head that stops offering expires while the return's own
  engine keeps stepping. Engine steps move that clock; they renew no one.
  Expiry needs some registration to keep stepping. A return's owner
  always does while its flight is active (the daemon's 25 ms cap).
- A registration holds one waiter for its planner and one for each return.

## Evidence at the engine boundary

`cargo test --locked -j 2 -p squeal-scheduler --test capacity` includes real
planner alternatives, rounding, fallback and simultaneous owners. A scratch
probe linked to the Wave 5 `WorktreeEngine` also passed with the bundled
node:test host on 22.19.0 and 26.13.0 in both orders. Reproduce in 68's
engine fixture (no scheduler dependency on the engine):

1. Two node:test projects selecting the same file, lookup-then-run-missing,
   one edit-triggered check per project with `limits.maxWorkers` 3 then 2,
   clone limit 2. First ready step asks `[3, 2]`, admits `Local(2)`. Cancel,
   keep stepping, reject `token + 1` before each ack. Still charged 2 until
   the exact results ack, then 0.
2. As in `assembly/project_node.rs:changed_at_grant_does_not_launch_the_old_selection`,
   swap a project executable symlink to the peer Node **after** `turn.offer`
   grants 1. Reservation still 1 on step return, no active tier. `finish`
   gives no capacity retry and zero usage. Honor the engine's own wake.

## Execution-host term (032-365)

`Capacity::with_host` adds the host bridge: a leased offer also needs a
permit the host agent staged for this registration. Pending is not a
refusal (`Grant::wait`). See `bridge/NOTES.md` for the lifetimes, the
agent contract and the caller assumptions. `Capacity::new` is unchanged.
