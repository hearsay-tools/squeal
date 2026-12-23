# The execution host, constructed but not enabled (row 032-400)

`Runtime::start(Options)` builds the clone's host-leased `Capacity`
(`Capacity::with_host`) and starts its one agent thread (389 `Host::spawn`).
The thread's factory opens the CPU source, makes the clone's `CloneSplit`
(375), the driver (`HostPools`, 363) and `Agent::with_cpu` (378, 388) on
that thread, so the non-`Send` source and agent never cross threads. Nothing
calls it in production yet: no service, registration or activation edit.

## Inputs

- `limit`, `registrations`: as `Capacity::new` today (`Service::new`).
- `origin: Instant`: the clone's one monotonic origin. The thread's park
  clock, the agent's `mono`, the split's clock and `Runtime::now()` all read
  `origin.elapsed()` (whole ms for the first three as `Pool::now` in
  `registration/mod.rs`; fractional ms for the split). Owners must pass
  `Runtime::now()` (or the same origin) to `Admission::turn`.
  `registration::Owners::new` makes its own `Instant` today; the integrating
  caller must give it this one.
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

## Failure and teardown (the integrating caller's duties)

- `start` `Err`: no thread. The paired `Capacity` and `Exchange` are dropped
  inside, so the caller never holds a host `Capacity` that nobody answers.
  It must refuse host-leased work for the clone, never substitute a
  clone-only `Capacity::new` (only an actual pool I/O failure runs ungranted,
  C10).
- `health()`: `Failed` is terminal (a panic in the factory, a registration
  or a round): stop serving host-leased work; work already granted keeps its
  permits until the process exits; new demands stay pending.
- `stop()` never waits. `finish(within)` is bounded: `Ok(Ended)` nothing
  held; `Ok(Failed)` the agent forgotten with its permits; `Err(runtime)`
  still draining (a live root, demand or lease, or a quarantined
  `Admission` after a failed fence): keep it, never join it. Dropping the
  `Runtime` stops without joining. `Capacity` clones the owners keep stay
  valid but unanswered after the thread ends; drop the owners first.

## Untested seams

- A thread that cannot spawn (`start` `Err`): there is no production
  injection to force `std::thread::Builder::spawn` to fail. The 389 tests
  cover the factory panic and failed thread with an injected factory; this
  factory panics only on a bug.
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
