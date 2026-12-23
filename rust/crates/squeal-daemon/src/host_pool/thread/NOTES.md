# One sleeping host agent thread (row 032-389)

`Host` owns the clone's one host agent thread. The thread builds the `Agent`
with the injected `Factory` (388's `Agent::with_cpu` makes it not `Send`),
so the agent never crosses threads. `Runtime` owns the `Host`, and starts
another one when its thread dies (`runtime/NOTES.md`).

## Seam (scheduler `capacity/bridge`)

- `Exchange::wake() -> Wake`, taken before the factory moves the `Exchange`.
- `Wake::prepare(&Admission, Limits) -> Prepared`: sets limits once, under
  the pool mutex. `Gone` for another pool's admission (checked by `Arc`
  identity: serials alias across pools) or a retired root; `Duplicate` when
  limits exist, even after the agent registered it. It never marks the root
  known: a root that retires before the agent registers it leaves nothing,
  however long the agent stalls. Only the agent's `Exchange::limits` or a
  poll marks it known.
- `Wake::live(root)`, for pruning the queue.
- `Wake::kick()`: a kick flag beside `dirty`, set under the pool mutex.
  `poll` leaves it set, and the next `Exchange::wait` returns and clears it
  (`Stats::kicks` counts its false-to-true changes). `wait(Duration::MAX)`
  waits with no timer.

## Lifecycle

1. `Host::spawn(factory, wake, mono)`. `Err`: no thread. The caller must
   not keep a host `Capacity` that nobody answers: `Capacity::host_lost`
   lets the clone go on inside its own limits.
2. `Host::register(&Admission, Worktree)` on the registration thread:
   `limits_of` (pure), `prepare`, queue, kick. Memory only, two brief locks
   (this handle's, then the pool's; the thread never takes them in the
   other order). No user value is dropped under either. The first planning
   turn sees the limits. `Queued` is always registered before the thread
   ends; `Dropped` and `Closed` keep nothing.
3. The loop: take the queue, register each (`Agent::register` answers
   `None` for a root that retired meanwhile), `round`, publish a
   `Snapshot`, park in `Agent::wait` until `Round::next` (from the injected
   clock) or a wake; no deadline parks with no timer. Taking the queue
   before the round, and consuming the kick only in `wait`, mean a
   submission between the take and the park returns the park at once.
4. `stop()` never waits. Later submissions are `Closed`. The thread keeps
   serving rounds (`Draining`) until the agent tracks no root, demand or
   token and the queue is empty, then drops the agent (`Ended`).
5. `finish(within)` stops, then waits at most `within`. `Ok(Ended)` or
   `Ok(Failed)`, or `Err(handle)`: still draining, not safe to join (a
   quarantined `Admission` after a failed fence holds it until process
   exit; `snapshot().tracked` says what). Only from a teardown thread.
   Dropping `Host` stops without joining.

## Failure ownership

A panic in the factory, a registration, a round, or anywhere else on the
thread is caught and makes the thread `Failed`, terminal:

- The agent sits in a `ManuallyDrop`, so unwinding never drops it. No more
  rounds. On `stop` alone the thread exits and the agent is forgotten: its
  SQLite permit connections and marks stay until the process exits, as
  after a TS crash. Peers already age stale marks.
- Work granted before the failure keeps its permits: a claimed lease, and a
  stage installed before it that an owner claims afterwards. The thread
  releases nothing of its own accord, not even after the exact ack.
- `discard()` is the one way out: called when no tier holds a permit any
  more, it lets the thread drop the agent (inside `catch_unwind`), so its
  permits are free for others, and exit.
- New demands stay pending until `Capacity::host_lost`. Submissions are
  `Closed`, queued worktrees are dropped: `Runtime` keeps its own list.
- The payload is never dropped (its drop could panic again). The handle's
  lock recovers from poisoning. Remaining hazard: a panic inside a bridge
  call under the pool mutex would poison it for owners; bridge code calls
  nothing foreign under it.

## Not here

The restart (`runtime/keeper.rs`), the settings (372) and the CPU (388)
inputs the factory and worktrees carry.
