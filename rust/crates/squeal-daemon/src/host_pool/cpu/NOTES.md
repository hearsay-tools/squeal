# One CPU sample per clone (row 032-375)

`CloneSplit` turns the clone's one CPU source (032-364 `CloneCpu`, wrapped by
`ProcClone`) into a `TreeCpu` and a `HostCpu` per resolved pool, for the
032-363 driver's `Worktree { tree, host }`. It runs on the future host agent
thread only. No thread, timer, settings, scheduler or service wiring here.

## Identity

- One `Share` per resolved pool: (pool directory, worktree id). The caller
  calls `readers()` before `HostPools::register`, gives the readers to the
  `Worktree`, and keeps the `Share` under that key after the register.
- Readers hold the share alive. When the driver drops a joining
  incarnation's readers (same key, 363 keeps the live pool's), that share is
  dead at once: `weigh` ignores it and it counts nothing. Weigh the live
  share of the key instead. When the last incarnation retires, the pool and
  its readers drop and the share dies.
- Shares in different pool directories split the same tree. The clone's
  cores are charged once across all directories; each directory's peers see
  only that directory's marks.

## Sources (three TS states)

- `CloneSplit::new(None, ..)`: no tree (macOS, or no `/proc/<pid>`). Readers
  are both `None`; the pool has no gate, writes no `cores`, `running` is a
  no-op. No source read ever happens.
- A source without a host: tree readers only; the host reader is `None`, so
  the pool gates on marks alone.
- Both: tree and host readers.

## Arithmetic

Each `sample()` gets the tree's cores `c` over the window `dt` since the
previous sample, on the source's own clock (`ProcClone` records the clock
values `CloneCpu` took, tree first, host last). The busy ms `c * dt` is
charged to the shares in proportion to their workers at each moment:

- Between samples, every `weigh` and `sample` integrates each live share's
  fraction `w / W` over the agent clock (`part`) and the time it had any
  workers (`active`). `W` is the sum of live weights; with `W = 0` nothing
  is charged (no executing root).
- At the sample, a share's charged busy grows by `c * dt * part / span` and
  its lived time by `dt * active / span` (`span`: agent time since the
  previous sample). Uniform CPU across the window is assumed.
- A tree reader returns `(busy now - busy at its last read) / (lived now -
  lived at its last read)`: the cores its root used while it had workers,
  over its own window since its last read, as TS's `TreeCpu` measures from
  its last read or reset.
- The host is not split. A host reader returns the host's busy cores over its
  own window. The pool computes `beyond = host - share`, then `busy = beyond
  + share = host`, and the marks term `foreign + own share + siblings'
  shares`. Two roots of a clone measuring 4 cores publish 2 and 2 and gate at
  4 (`two_roots_measuring_four_cores_publish_four_and_gate_at_four`); a
  reader per root of the whole tree gates at 8 (the control).

A reader answers `None`, never a measured zero, when there is no data: its
first read or the first after `reset`, a window without new samples or
without time its root had workers, a window across a failed sample (an epoch
break: recovery takes two good samples, as `CloneCpu`), and while the latest
sample is 30 s old or more (`SAMPLE_STALE_MS`; the window is kept for the
next fresh sample). The policy then keeps its last measurement, or one core
per worker before the first.

`reset` clears only that reader's window start. Another root's activation,
shrink or release never touches a sibling's history.

## Caller duties (the future agent)

- **Weights.** `weigh(share, workers)` with the root's executing workers:
  leased and unleased tiers that run, not staged permits waiting for a claim
  and not idle roots. Weigh on every change. Weigh a retiring root to 0
  before it retires: otherwise its share counts nothing from the last
  integration, and the survivors are charged its last part (more CPU, never
  less).
- **Sampling.** Readers never do I/O. Call `sample()` before a round of looks
  and refreshes; every reader in the round answers from that sample. It reads
  the source at most once per `SAMPLE_GAP_MS` (500 ms, half the policy's
  1 s host re-read) however many roots, looks or polls ask. It is not a
  timer: nothing here wakes. Sample on the agent's existing wakes (demand,
  release, the 2 s recheck, the 10 s refresh); a round without a newer sample
  reads `None` and the policy keeps what it had.

## Limits

- **Marks are asynchronous snapshots.** Each pool reads at its own moments
  (activation, a look's 1 s host re-read, its own 10 s refresh), so each
  mark's `cores` covers a different window. The marks sum to the clone's
  measurement only when their windows coincide and the load is steady
  (`a_shrink_resets_its_root_and_keeps_the_siblings_window`: 8/3 and 7/6).
  The split never charges more than measured within one window; across
  windows a reader of the marks sees a mix of older and newer averages.
- Within one sample window the CPU is assumed uniform; a burst by one root
  while another's weight is larger is charged by weight, not by who burned
  it. The tree has no per-root attribution to do better.
- The weights come from the caller, not from the pools: a stale weight
  mis-splits until the next `weigh`.
- A dead share stops counting at the last integration before its death was
  seen (see Weights).
- The clone's own CPU with no executing root (the daemon's idle work) is
  charged to nobody; TS charges it to its one mark.
