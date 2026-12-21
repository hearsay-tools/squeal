# Host permit driver (row 032-363)

`HostPools` joins the pure policy (032-359, `squeal_scheduler::capacity::host`)
and the file layer (032-360, `squeal_presence::host::pool`). It is the
synchronous core of the future host agent: one owner, called in order, on
the agent thread only. Every call may open SQLite permits, read and write
marks and read the injected CPU sources, so no planner step, `Turn::offer`
or scheduler call may reach it. No thread, timer, queue, owner, service or
registration wiring exists yet.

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
   add each sibling's in-memory `Pool::mark`. Counts are clamped to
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
expiry (365), remote return (361), tail shrink per ended file, the lint
permit and the D18 pool-wait publication.

## Limits

- `config.host_slots` and `cpus` come from the caller unchecked: a huge
  `host_slots` makes `take_up_to` try that many files.
- A fractional foreign `since` is floored; TS compares the fraction.
- 359's `Pool::new` takes `Box<dyn TreeCpu + Send>`; a non-`Send` 364
  reader needs a `Send` adapter or a 359 bound change when wired.
