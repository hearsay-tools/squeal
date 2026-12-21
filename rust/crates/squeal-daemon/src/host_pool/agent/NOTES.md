# Host agent rounds (row 032-378)

`Agent` joins the clone's one scheduler `Exchange` (032-365) to `HostPools`
(032-363) on the calling thread. No thread, timer, settings resolution, CPU
sampler or production wiring exists yet: the future agent thread calls
`round`, then `wait` until `Round::next` or an owner's wake.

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
| `Failed` Dir(Io, Sqlite), Marks, Permits(Io, Sqlite), Publish | `refused(Failed)` (C10) | nothing |
| `Failed` Moved, Dir/Permits(Refused), Retired | none: pending | due in 2 s, `Standing::Closed` |

A registration that the directory refuses is `Closed`; one in conflict with
a live same-id root of other settings is `Conflict` (pending, never Busy or
Failed); one that fails with I/O is `Failed` and its demands are answered
`Failed`. The driver's `enter` (one directory check, one conflict check)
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

## Executing weights (for 032-375)

`weights()` per resolved pool: claimed leases' permits plus the root's
unleased workers. Unclaimed stages never count. A claim counts from the
round that reports it, before its turn settles: a turn that then launches
nothing releases it one round later. The bridge has no settlement signal
that would close that window.

## Not here

The thread and its cadence; mapping `Admission::root()` at registration;
settings (372); CPU sampling and the share split (375); remote return
policy (361); tail shrink per ended file; the lint permit and D18 pool-wait
publication.
