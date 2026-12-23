# Host agent rounds (row 032-378)

`Agent` joins the clone's one scheduler `Exchange` (032-365) to `HostPools`
(032-363) on the calling thread. No thread, timer, settings resolution or
production wiring exists yet: the future agent thread calls `round`, then
`wait` until `Round::next` or an owner's wake. `Agent::with_cpu` adds the
clone's one CPU split (032-375; see "CPU accounting" below).

## Clocks

- `mono` is the clone's monotonic origin, the `now` owners pass. It decides
  interest, rechecks, registration retries, the 10 s refresh and the 5 s
  quiet rewrite. Replies to the bridge read it after the look's I/O.
- The driver's own wall clock stamps marks, holder rows and `since`.
  The two are never compared.

## One round

1. `poll(now)`. Before any look: withdrawals, releases (363 `release`),
   claims (363 `claim`, bookkeeping), shrinks, unleased workers (the new
   edit width is stated before the old one ends), quiet counts, retirements
   (363 `retire`). New demands are recorded.
2. Registration retries that are due (a conflict also retries at once when
   any root retires).
3. Looks: new demands of served roots (older roots first), then pending
   and refused demands that are due, or whose resolved directory had
   capacity given back in step 1 (release, shrink, withdrawal, retirement,
   fewer unleased or quiet). Each generation looks at most once a round. A
   stale stage released during the looks prompts the next round at once.
4. The refresh at 10 s while any pool ticks; each served root's unchanged
   nonzero quiet count again at 5 s.
5. `next`: the earliest of a recheck, a retry, the refresh, a quiet
   rewrite, `Exchange::next_expiry` (a 250 ms stage or a refused wait
   lapsing with no owner call), or now after a prompt.

Renewals by owners add no generation, no wake and no I/O: under 25 ms
offers against held permits for 4 s, 161 owner turns gave 17 rounds, 3
looks, 3 mark reads, 3 takes and 3 mark writes
(`repeated_25ms_offers_cost_no_io_between_two_second_rechecks`).

## Outcomes

| Driver | Bridge answer | Agent keeps |
|---|---|---|
| `Staged` | `staged`; `Stale` releases the lease now | token to lease |
| `Busy` | `refused(Busy)`; `Stale` drops it | refused, recheck in 2 s |
| `Failed` Dir, Moved, Marks, Permits, Publish | `refused(Failed)` (C10) | nothing |
| `Failed` Retired, Mismatch | none: pending | due in 2 s, `Standing::Closed` |

A registration in conflict with a live same-id root of other settings is
`Conflict` (pending, never Busy or Failed). One whose directory cannot be
used is `Failed`, and its demands are answered `Failed`: a directory that is
refused (another owner or mode) or has moved too (032-556). It waited for
ever before, so one wrong mode stopped all background tests without a word.
Stable also runs on. `Exchange::report` carries the reason to status, and
the next registration or look that works clears it. The driver's `enter` (one directory check, one conflict check)
hands a refused `Worktree` back with its CPU sources, so every refused
attempt waits as `Reg::Waiting` and registers again every 2 s; the conflict
also after any retirement. `HostPools::register` keeps its old meaning.

## Three purposes, one driver wait

The driver keeps one waiting generation per incarnation (the last `Busy`
look). The agent keeps the set of its root's refused generations and that
last `Busy` one. It calls 363 `withdraw` only when the set becomes empty,
so a cancelled or stale purpose never ends a surviving purpose's wait or
age; survivors look again at once to restate their want (TS's one pending
want per pool). Through the round order, the last `Busy` generation is
staged only when no other is refused (a survivor is always looked at in the
same pass), except when the survivor's last look stayed pending.

The scheduler limits overlap: analysis asks only while no engine waits in
the clone queue, and stops renewing behind one; a planner turn with an
active routed tier withdraws its own wait. Overlapping refused purposes of
one root are therefore brief, but each order is tested.

## Registration and leaks

`register` gives the bridge the root's `Limits` first (`Pool::most`, and
`backlog_share_slots(ceiling, slots, 1)` under it), so the bridge knows the
root and its retirement arrives exactly once, even for a root the driver
never registered. `false` (the `Admission` already dropped) keeps nothing.
A second `register` for a root already registered (served or waiting)
changes nothing, neither limits nor settings, retry or standing, and
answers its standing; one that arrives after the `Admission` dropped but
before the round that retires it answers the old standing, and the
retirement then removes everything. Demands of a root the daemon has not
registered yet wait unanswered until their interest lapses or the root
retires.

## Executing weights (032-375, used by 032-388)

`weights()` per resolved pool: claimed leases' permits plus the root's
unleased workers. Unclaimed stages never count. A claim counts from the
round that reports it, before its turn settles: a turn that then launches
nothing releases it one round later. The bridge has no settlement signal
that would close that window.

## CPU accounting (row 032-388)

`Agent::with_cpu(exchange, pools, mono, split)` takes the clone's one
`CloneSplit`. The split owns a non-`Send` source, so the agent is not
`Send` with either constructor: build it on the thread that runs it.
`Agent::new` keeps caller-supplied readers and does no CPU work.

- **Readers from registration.** `register` gives the worktree a new
  share's readers, replacing any it carried. A refused worktree keeps them
  for its retries (`Reg::Waiting` holds the share), so a retry makes no new
  share. Once served, the share is kept per (resolved directory, worktree
  id) only if the driver kept its readers: a joining same-key incarnation's
  readers are dropped by the driver, its share is dead and the live pool's
  share stays. Dead shares are forgotten at the next weigh.
- **Weights.** `weights()` drives `CloneSplit::weigh`, only on change and
  with 0 for a pool with no executing work: after the round's notices,
  after the looks and retries, after `register`, and before every driver
  `retire`. The last one makes a final retirement weigh 0 before its pool
  drops the readers, so the survivors are not charged its part
  (`a_dropped_root_weighs_zero_before_it_retires_so_the_survivor_is_not_overcharged`).
  `weighed()` shows what the split was last told.
- **Sampling.** `CloneSplit::sample` once at the start of each round, before
  any driver call, while any pool holds a live share; and when the driver
  accepts a registration (from `register` or a retry), before the agent
  serves it. Serving activates the pool and reads when the root's unleased
  work is already known, and its pending demands look in the same round.
  No round samples while no pool is served, so without that sample the
  first reads after a sole registration's long wait (or a registration
  after a long quiet gap) started from a sample minutes old and read the
  host over the whole gap: two idle minutes then 2 s of 10 busy cores read
  0.26 and granted 10, not 2
  (`a_long_idle_gap_before_a_registration_is_not_read_as_an_idle_host`,
  `a_retry_after_a_long_failure_activating_known_work_reads_no_pre_gap_host`,
  `a_retry_after_a_long_refusal_looking_at_once_reads_no_pre_gap_host`).
  Refused attempts read nothing: 59 failing retries over two minutes take
  no sample.
  The split's 500 ms gap bounds reads; no deadline or wake is added: four
  roots refused while offering every 25 ms for 4 s gave 23 rounds, 9 looks
  and 7 source reads (bound: one a round, 9 in 4 s)
  (`one_sample_a_round_however_many_roots_and_25ms_offers`).
- **Evidence.** `tests/agent_cpu.rs` over the real exchange, driver and
  permit files: two roots measuring 4 cores weighed 2 and 2 publish 2 and 2
  and grant 8 (12 less 4); a split per root grants 4 (12 less 8). Without
  the per-round sample 6 of 16 tests fail; without the weigh before retire
  the survivor reads 2.05 instead of 2.02.

### Gaps between claim, settlement and execution

- A claim weighs from the round that reports it, before its turn settles:
  a turn that unwinds or launches nothing is weighed back one round later
  (`a_provisional_claim_weighs_until_its_turn_unwinds`).
- A settled `Local(n)` weighs `n` from the round that applies the shrink;
  the claim's full width counts until then.
- The bridge has no start or end signal per worker: a leased tier weighs its
  permits from claim to release, including waits before its processes start
  and after they end, until the exact ack. A tier that went `away` weighs 0
  until `back` is claimed again.
- Unleased work weighs from the `Running` notice, as stated by the owner.

## Not here

The thread and its cadence; mapping `Admission::root()` at registration;
settings (372); remote return policy (361); tail shrink per ended file; the
lint permit and D18 pool-wait publication.
