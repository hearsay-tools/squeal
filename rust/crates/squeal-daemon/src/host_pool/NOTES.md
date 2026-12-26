# Host permit driver (row 032-363)

`HostPools` joins the pure policy (032-359, `squeal_scheduler::capacity::host`)
and the file layer (032-360, `squeal_presence::host::pool`). It is the
synchronous core of the host agent: one owner, called in order, on the
agent thread only. Every call may open SQLite permits, read and write
marks and read the injected CPU sources, so no planner step, `Turn::offer`
or scheduler call may reach it.

## In the production daemon (032-556)

One `Runtime` per daemon (`service/pool.rs`), one thread, for all worktrees
of the clone. Every daemon of the user, stable's too, uses the same files in
`$XDG_RUNTIME_DIR/squeal`, else `/tmp/squeal-<uid>`:

- Background tests of all clones together never hold more than `hostSlots`
  permits. The ceiling (75 % of the CPUs) holds back background tests when
  the computer is busy, whoever makes the load.
- An edit's run never asks. It counts on the mark, so others hold back. A
  named batch waits only for the first answer, then runs at edit size.
- A remote run takes no permit. One that comes back asks for one.
- A daemon that is killed frees its permits at once: they are file locks.
  Its mark stops counting after 30 s.
- A refused clone looks again after 2 s, as stable does. With one slot, a
  hand-over between clones can leave it unused for that long.
- A runtime directory that is named but missing is never made (`existing`,
  `registration/hosted.rs`): the pool is then in `/tmp/squeal-<uid>`, as the
  daemon's socket is. Stable makes it, so the two do not share in that case
  until one of them has made it.
- If the files cannot be used, or the thread died, the worktrees of one
  clone share `hostSlots` and the ceiling between them, and status says why.
  **Two clones that both fall back can together exceed the ceiling**, as two
  stable daemons without a grant do. Status shows it for each.

Time from an edit of a test to the start of its run, with an idle pool
(`measure_edit_to_start`, debug build, 4 alternating pairs of 15 edits, load
14 to 19 on 16 CPUs): medians 237 to 242 ms before, 233 to 253 ms after. No
difference shows: the edit does not ask the pool.

## Identity

- A pool is keyed by (resolved directory, worktree id). The directory comes
  from `slow_slot_dir` of the worktree's own `HostEnv` (032 D14), resolved by
  `PoolDir::prepare` (real parent, own name). Roots whose environments name
  the same real directory are siblings; other directories share nothing.
- `Incarnation`, `Lease` and `Edit` are driver-wide serials, never reused,
  and separate from 359's `LeaseId`/`EditId`. A lease owns the exact
  `Permit` connections it took; release and shrink close those, nothing else.
- A second incarnation of a key joins the live pool (one mark, one writer)
  only with equal settings after `Pool::new`'s normalisation; otherwise
  `Failed::Mismatch` carries the live config and the live pool is untouched.
  A joining incarnation's CPU sources are dropped: the live pool's serve.

## A look (`acquire`)

1. Re-prepare the directory (TS checks it on each acquire); a different
   resolution is `Failed::Moved`.
2. `read_marks` excluding **every** root id this driver serves there, then
   add each sibling's in-memory `Pool::mark` while its file would be fresh:
   last written successfully less than 30 s ago (`Root::written`). A sibling
   that stopped looking and holds nothing ages out as a peer's file does;
   a ticking one stays through `refresh`. Counts are clamped to
   `usize::MAX / (n + 2)` before any sum; duplicate ids merge by summing
   want, grant, background and cores (missing ones count the grant, as the
   gate does), oldest `since`, fast if either waits fast, largest least.
3. `look`, `take_up_to(seek + reserve)`, `keep`, drop the excess at once,
   `settle` writing the mark. A failed write closes the kept permits and
   359 restores the wait: `Failed::Publish`. A failed take drops the plan.
4. Grant: `Acquired::Staged`. None: `Acquired::Busy` (backlog refusal
   cause; a checkpoint's is not classified). Errors: `Acquired::Failed`.

## Stage, claim, release

- `claim(lease, incarnation, generation, ask)` is bookkeeping only. The
  clone's atomic claim against stage expiry belongs to 365's in-memory
  capacity; no driver timer releases a lease.
- `unstage` releases only an unclaimed lease and answers `Claimed` for a
  claimed one: a claimed reservation never expires. `release` closes any
  lease (settlement, ack, retirement). Permits close before the mark is
  restated, so a peer may briefly see our grant after the permit is free
  (conservative).

## Withdrawal (seam `Pool::withdraw`, granted 2026-12-21)

The driver keeps each incarnation's latest refused generation (bounded by
the incarnations). `withdraw(inc, generation)` acts only on that latest
generation; when no incarnation of the root still has a refused demand it
calls `Pool::withdraw`. A held lease keeps its `since`. Retiring an
incarnation withdraws its refused demand the same way. Polling gaps,
grants and obsolete generations keep TS's 30 s forget.

## Caller invariants (for 365 and the agent)

- **Outcomes.** Only `Acquired::Staged` holds permits. `Busy` is TS's
  ungranted wait; every `Failed` (retired, dir, moved, marks, permits,
  publish) holds nothing and must not be treated as a grant; the clone's own
  accounting is the caller's. A `Failed::Mismatch` registration leaves the
  live pool untouched.
- **Generations.** Give each demand of an incarnation a larger generation
  than its last. `withdraw` and `claim` name the generation they answer; an
  older one is a no-op (`withdraw`) or `Stale` (`claim`). Withdraw after the
  last refusal of that demand, never before its `acquire` returns: a
  withdraw that loses the race leaves the next refusal outstanding.
- **One mark per root.** The mark states the root's held leases plus the
  latest refused look's want (TS `#pending`, one per daemon), not the sum of
  the incarnations' waits. After one incarnation withdraws or retires while
  another waits, the cancelled want stays until the survivor's next look
  (the agent's 2 s recheck) or TS's 30 s forget
  (`overlapping_waits_state_the_latest_refused_want_until_the_survivor_looks`).
- **Last lease ends while another tier waits.** As TS `#release` and
  `#deactivate`, the mark is cleared although the wait and its age stay in
  memory; the waiter's next look restates both. A waiter must look again
  after any release of its root, as TS's waiter looks when a tier ends
  (`releasing_the_last_lease_clears_the_mark_until_the_other_waiter_looks`).
  Changing that is a 359 deviation from TS, not taken here.
- **Quiet demand.** Nothing refreshes a quiet-only mark (`refresh` covers
  ticking pools: a lease or an edit). The lane calls `expect_backlog` again
  at least every 30 s while it waits; an unchanged count is rewritten at
  most every 5 s. Otherwise the file, and the in-memory sibling copy, go
  stale after 30 s.
- **Refresh.** Call `refresh` every `MARK_REFRESH_MS` while it returns
  `true`, or leases and edits go stale for peers and siblings after 30 s.

## Retirement

`retire` releases the incarnation's leases, ends its edits, drops its quiet
files and withdraws its refused demand. A surviving incarnation keeps the
pool, its permits and the mark; the last one closes the pool and clears the
mark; an empty directory group is dropped.

## Mark writes outside a look

Release, shrink, end, refresh, withdraw and close write through `apply` and
swallow errors as TS does (counted in `Io::failed_writes`); the next
refresh writes again. `running` and `expect_backlog` re-prepare the
directory first and skip only the write when it fails; the CPU and demand
stay counted.

## Not here

CPU sampling (364 `CloneCpu`; its split per root reaches this driver as the
injected `TreeCpu`/`HostCpu`), settings resolution, the thread and its
cadence (2 s recheck, 10 s refresh), clone queue eligibility (H2), claim vs
expiry (365), remote return (361) and the lint permit. The step says which
files of a run ended (`Admission::tail`, 032-777), so its permits come back
here as a shrink. Status rows: `registration/drive/host_wait.rs`.

## Limits

- `config.host_slots` and `cpus` come from the caller unchecked: a huge
  `host_slots` makes `take_up_to` try that many files.
- A fractional foreign `since` is floored; TS compares the fraction.
- 359's `Pool::new` takes `Box<dyn TreeCpu + Send>`; a non-`Send` 364
  reader needs a `Send` adapter or a 359 bound change when wired.
