# The execution host (rows 032-400, 032-556)

`Runtime::start(Options)` builds the clone's host-leased `Capacity`
(`Capacity::with_host`) and starts its one agent thread (389 `Host::spawn`).
The thread's factory opens the CPU source, makes the clone's `CloneSplit`
(375), the driver (`HostPools`, 363) and `Agent::with_cpu` (378, 388) on
that thread, so the non-`Send` source and agent never cross threads. The
service builds one per daemon (`service/mod.rs`), for all its worktrees.

## Inputs

- `limit`, `registrations`: as `Capacity::new` today (`Service::new`).
- `origin: Instant`: the clone's one monotonic origin. The thread's park
  clock, the agent's `mono`, the split's clock and `Runtime::now()` all read
  `origin.elapsed()` (whole ms for the first three as `Pool::now` in
  `registration/mod.rs`; fractional ms for the split). Owners must pass
  `Runtime::now()` (or the same origin) to `Admission::turn`:
  `Owners::hosted` takes it from here.
- `pause`: `PAUSE`, 60 s, in production.
- `Platform`: `Platform::current()` is the real uid
  (`squeal_presence::host::uid`), `std::process::id()`, the system wall clock
  in epoch ms (marks, holder rows, `since`; never compared with `origin`)
  and `CpuSource::Proc("/")`. `CpuSource::Absent` and another proc root are
  explicit choices for tests and for a caller that knows there is no tree.

## Source choice

The factory opens `ProcClone::open(root, pid, clock)`. `Runtime::source()`:

- `None`: the factory has not finished opening (initialization pending).
  Not the same as absent: limits and submissions work meanwhile.
- `Some(Absent)`: no tree (macOS, no `/proc/<pid>`, `CpuSource::Absent`).
  No gate, no `cores` in marks.
- `Some(Tree)`: the tree without `/proc/stat`; the pool gates on marks.
- `Some(TreeAndHost)`: both.

## Registrations

`Runtime::register(&Admission, Worktree)` is `Host::register`: limits are
set before it returns, so the first planning turn sees them even while the
factory is still opening; the thread registers the worktree with the driver
at its next wake. The worktree is already resolved by the caller (372
`settings::resolve` for `config`, the registration's own `HostEnv`);
`Runtime::worktree(env, config)` builds one without CPU readers (the agent
supplies the split's). The runtime never reads process-global settings.

## A thread that dies (`keeper.rs`, 032-556)

A panic in the factory, a registration or a round ends the thread, never the
daemon: a cause that repeats would make a loop of daemon starts, each with a
new listing and no results. The service calls `tend()` at every tick:

1. A dead thread: `Capacity::host_lost`. The clone's worktrees go on inside
   `hostSlots` and the ceiling on the clone's own count, and status shows
   why. The dead agent still holds the permits of the tiers that run.
2. When no tier holds one (`host_held`), the thread drops its agent, which
   closes the permit files, and exits. Never before: another clone would
   take the slot of a run that is still there.
3. After the pause a new thread starts on `Capacity::host_again`'s exchange
   and registers every live worktree. A registration during the pause sets
   its limits and waits for that thread.

The pause is 60 s and doubles with each death, to 32 minutes at most. A
thread that lived ten minutes starts the count again. `state()` gives the
thread's health and the number of new starts (`stats`, "capacity").

## Teardown

- `start` `Err`: no thread could start, and the daemon does not start.
- `stop()` never waits, and no other thread starts after it.
  `finish(within)` is bounded: `Ok(Ended)` nothing held; `Ok(Failed)` the
  agent forgotten with its permits; `Err(runtime)` still draining (a live
  root, demand or lease, or a quarantined `Admission` after a failed fence):
  keep it, never join it. Dropping the `Runtime` stops without joining.
  Drop the owners first.

## Untested seams

- A thread that cannot spawn (`start` `Err`): there is no production
  injection to force `std::thread::Builder::spawn` to fail. A failed start
  after a death counts as another death.
- macOS (`Source::Absent` from a real platform): covered only by an
  unreadable proc root and `CpuSource::Absent` on Linux.
- What a tier executes: the host sees claims and permits, not processes.
  `Stats::claims` and the marks' `grant` count permits taken for claimed
  tiers; a tier's worker processes are not counted here.

## Tests

`tests/host_runtime.rs`: the real source on Linux, a source held opening by
a FIFO at `proc/<pid>/stat` (pending, limits before planning, tree only),
absent and unreadable sources, two registrations holding real permits seen
by another process, a sibling surviving the other's retirement, a holder
elsewhere, every release and no leak after `finish`, idle parking, one clock
origin (an unrenewed stage lapses 250 ms after the owner's offer, not
before), and TypeScript 0.1.812's pool beside it (`SQUEAL_NODE`, ignored).
`host_runtime/restart.rs`: a death with a running tier, and a thread that
dies at every start.
