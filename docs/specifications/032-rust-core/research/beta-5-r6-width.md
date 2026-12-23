# R6 routed width (032-367)

Researcher, 2026-12-21. Topic: `research/README.md`, "R6 routed width (032-367)". Compared Rust
at HEAD `0a4013b37b` (after 361 `3c44d373f8`) with TypeScript `squeal--v0.1.812`. Read source
first. Then one throwaway probe ran on one disposable default Boat sandbox, 09:51 to 09:56Z: the
existing fake-SSH routing harness, plus real Vitest 5.1.2. The sandbox and the local scratch are
deleted. No product, test, live-provider, CI or benchmark change.

**Verdict.** Routed Vitest honours no project floor and no project ceiling anywhere: not in
destination admission, not in direct local, not in fallback. It honours only the explicit group
`maxWorkers`, and only as a cap. The width table reaches the engine and is dropped. Restore it in
one engine seam. Then give a permanent minimum its own outcome before the floor makes
`Unsatisfiable` reachable. Today that outcome reads "cancelled" and parks the files as unknown.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Does routed Vitest get the project floor and ceiling? | No. `plan.rs:170` reads `values().widths` only for `Host::Js`. `routed/local.rs:166,215` keep only `omitted_test_files` from start and `Values`. | verified by experiment |
| 2 | Destination admission | `ask_for` uses `Adapter::tier_width`, whose default returns the grant (`lane/mod.rs:109`); routed `Local` does not override it. 4 files, ceiling 2, floor 2: Rust asks want 4, least 1, TS asks 2 and 2. | verified by experiment |
| 3 | Direct local through a routed host | `alwaysLocal`: `Ask{Backlog, want 4, least 1}`, `Local(4)`, workers 4. | verified by experiment |
| 4 | Fallback | Leases local 4 and sends workers 4. TS `back(widest 2, least 2)`. | verified by experiment |
| 5 | Explicit group limits | `plan.rs:166` caps `Work.max_workers` at group `maxWorkers` for every host. `groups.rs:239` uses the same value as workers per file. | read in source code |
| 6 | Cold remote-only: does local open? | No (probe s1; committed `lazy_local_opens_only_for_fallback`). TS also asks the runner here nothing under remote planning (`lane.ts:110`, 026 D8.3), so neither side has a table: parity. | verified by experiment (Rust), read in source code (TS) |
| 7 | Can a permanent refusal look cancelled and requeue forever? | Looks cancelled: yes. Requeues forever: no, it parks Unknown. Not reachable today; reachable once the floor is plumbed. A separate group case waits forever today. | read in source code |
| 8 | Real width vs raised config | Vitest runs min(maxWorkers, files) files at once, with isolate true or false. A floor of 2 is real for 2 or more files and changes only config for one file. | verified by experiment |

## Findings

**F1. The table is dropped (Q1 to Q4).** The patched peer sent `widths: {projects: [{ceiling: 2,
floor: 2}]}` in every start reply. Probe lines, verbatim:

```text
s1 cold remote plan:   local-host-starts 0;  admit background want=4 least=1; run workers=4 admitted=true
s2 local plan:         local start (table) before remote; admit want=4 least=1; run workers=4
s3 fallback (local plan):  Usage{local:4} at result; run workers=4 admitted=false
s4 destination grant 1: run workers=1 admitted=true
s5 alwaysLocal direct: local ask Ask{kind: Backlog, want: 4, least: 1}; run workers=4
s6 one file:           admit want=1 least=1; run workers=1
```

Planning defaults to `local` unless `edit` is in the lanes (`settings/lane.rs:199-208`). The local
host then opens for listing before the first run, so the table exists and is dropped. In 0.1.812
the remote lane spreads `local.traits` (`lane.ts:1626`). `admitRun` asks
`widthOver(traits.tierWidth)` (`admission.ts:269-272`) and `tierPermits` gives `widest` and
`fewest` (`tiers.ts:384-400`). Both answer from the proxy's `WidthAnswers` (`proxy.ts:384`,
`vitest/width.ts`).

Effects: a ceiling-2 project leases and asks for up to `tierSize` workers. That over-charges the
pool and makes `fit` and the estimate too wide. An `isolate: false` project leases 1, and
`Widths.apply` then runs 2 workers.

**F2. Real width (Q8).** Peak concurrent files, real Vitest 5.1.2 with the forks pool:

| isolate | files | maxWorkers 1 / 2 / 4 |
|---|---|---|
| false | 1 | 1 / 1 / 1 |
| false | 2 | 1 / 2 / 2 |
| false | 4 | 1 / 2 / 4 |
| true | 4 | 1 / 2 / 4 (4 processes, sequential when 1) |

So a 1-permit grant raised to a floor of 2 runs 2 processes for 2 or more files. Probe s4 shows
the destination's half. The fake peer granted 1 and the run went with `workers=1`. The real
destination adapter applies the floor (`Widths.apply`, floor = max of `of(project, 1)`), so 2
processes run on 1 destination permit.

- In TS this happens only when the destination's permanent `#most()` is below `least`: the pool
  clamps `fewest = min(wanted, #most(), least)` (`pool.ts:339`, row 026-33). Under contention it
  waits instead.
- Rust sends `least = 1`, so the destination grants 1 under temporary contention too. This is
  Rust-only, and the right `least` removes it.

**F3. Cold remote-only (Q6).** In s3b the local host starts only inside `Lane::local`, after
`Permit::back` has fixed the width from the `Entitlement` staged at launch. A table kept at local
open therefore comes too late for the first cold fallback. The fix must either accept defaults
there (TS parity), or read the table from the remote's start reply, which TS does not do.

**F4. Permanent minimum vs cancellation (Q7).**

- **Today's mapping.** `back()` returns `Unsatisfiable` when `least > limit`
  (`handoff.rs:200`). `ReturnPermit::back` maps that to `None` (`routed/permit.rs:40`), and
  `Lane::local` returns `cancelled()` (`placement.rs:66-69`).
- **What that does.** `cancelled()` reports `end: "completed"` with `notRun.kind: "cancelled"`
  and the text "cancelled while it waited for permits". `abort_before_launch` is false because
  nothing was cancelled. `report.rs:90-95` turns that into `End::NotStarted`, and `run.rs:157`
  into `Finish::Lost`, since `f.not_started` is false. `runs.rs:193-214` then sets
  `Phase::Unknown`: the files park, they do not loop.
- **Reachability.** Routed `least` is always 1 and the limit is `NonZeroUsize`, so this is not
  reachable today. It becomes reachable as soon as F1 is fixed.
- **Fix trap.** Do not map it to `NotStarted` with requeue. `NotStarted` re-queues the same
  tier (`runs.rs:194`), which loops through remote and back again. Requeue with
  `entry.cap = 1`, the timeout split's shape (`plan.rs:49,70`): a one-file tier has `least = 1`.
- **TS.** TS never refuses: it clamps to `#most()` and under-charges there.

**F5. Group limits (Q5).** Reachable today, both direct local and remote:

- `groups.rs:239` sets `least = workers_per_file`. A Slow offer with `least > limit` is
  unsatisfiable (`capacity/mod.rs:200`; only Backlog and Turn fall back to (1,1)). The committed
  test `capacity.rs:44-71` asserts this: a group with `maxWorkers` 6 on a limit of 5.
- With slots = CPUs minus 1 (`service/mod.rs:34-39`), a group whose `maxWorkers` is at or above
  the CPU count never runs here. It rechecks every `RECHECK`, and only
  `observation.unsatisfiable` shows it.
- TS takes `files * perFile` with `least` 1 and keeps `max(1, grant / perFile)` files
  (`slow-tier.ts:704-721`).
- Remote: `Remote(Some(w))` with `w < perFile` waits forever (`groups.rs:247`).
- Entitlements disagree: a group remote return asks `min(files, maxWorkers)` with `least` 1
  (`Entitlement::of` over `Work::width`), while the direct group lease asks `files * perFile`.
- Which group runs start several processes: TS node:test and pytest group lanes start every file
  at once and ignore `workers` (`adapter-project.ts` `concurrencyOf(inGroup)`, pytest
  `adapter-run.ts`). So k files means k processes, plus whatever each file spawns.
- A Vitest group tier at `k * perFile` workers still runs min(workers, k) = k processes (F2).
  So `perFile > 1` only adds processes when the files spawn their own.
- Not traced: the Rust native pytest group concurrency (`python.rs:129` caps only by `slot_max`).

## Recommendation for Squeal

1. **Width table** (engine `host/routed/{local.rs,routed.rs}`, `plan.rs`). Keep the latest
   `values.widths` from start and `Event::Values` in an `Arc` shared by the routed host. Read it in
   `work()` for `Host::Routed` as for `Host::Js`, and implement `Adapter::tier_width` on `Local`
   from it. That one change fixes the destination ask, direct local and the fallback entitlement.
2. **Permanent vs temporary** (scheduler `capacity/`, the 365 owner). Separate the permanent
   maximum (TS `#most`: host slots and project slots) from the backlog budget denominator (TS
   `#fullWidth`: background ceiling share). Rust uses `pool.limit` for both (`width.rs:144,154`,
   `offer`, `back`). `full_width = min(clone limit, host most)` covers single-file direct local.
   It cannot cover a multi-file return: the files are fixed by then.
3. **Caller handling** (`squeal-remote` `lane/{mod.rs,placement.rs,submit.rs}`, engine
   `routed/permit.rs`).
   - `Permits::back` returns run, cancelled or permanent. Permanent becomes its own not-run
     reason, and the engine requeues with a one-file cap.
   - In `admitted()`, check `grant.width < ask.least` before `grant.submitted()`. Dropping the
     `Grant` sends `{want: 0, token}` (`admission.rs:211-227,268-275`), so nothing leaks. Accept
     the grant for TS parity, or return it and requeue capped. That is a policy choice.
4. **Groups** (scheduler `groups.rs`, engine `plan.rs:166`). Follow TS: ask `least` 1 and keep
   `max(1, grant / perFile)` files. Stop using `maxWorkers` as a per-file cap in `Work`, or give
   group returns the same `files * perFile` entitlement.

All-remote tiers that bypass the first offer have only `Entitlement::of` as their record:

- `width.rs` Backlog/Turn `Remote`, truncated by `fit` at the remote grant or `backlog_size`, not
  at local width;
- the two `Remote` exits in `width.rs` `batch`;
- `groups.rs` `Remote`.

For host admission each needs:

- a kind: TS gives promoted ? checkpoint : backlog. Slow and group need a mapping.
- a lane: TS returns always use the pool lane `fast`. `Entitlement` has no lane or priority.
- local `want` and `least` from the table.
- the group's per-file factor.

## Regressions to add (fake SSH, no private hosts)

- The harness above, with `peer.cjs` sending a table of ceiling 2 and floor 2 and logging the ask
  and `workers`. Assert want 2, least 2 for the destination (s2) and for direct local (s5), and a
  leased fallback of 2 (s3). Keep a no-table control (s1) at the defaults.
- A destination grant of 1 below a known least of 2: the run goes at 1 under policy A, or the
  grant is released by token and the files requeue capped under policy B. Either way, no
  `cancelled` text.
- Scheduler: a group with `perFile` above the limit runs one file; a remote `w < perFile` does not
  wait forever.
- Multi-file return with `least` above the permanent maximum: one-file requeue, no loop.

## Open questions

1. Accept the destination's undercharge for parity, or refuse and requeue? This is a policy
   choice, about cost against latency.
2. Should the first cold fallback use the remote's table, which TS does not do?
3. How often users set group `maxWorkers` at or above the CPU count is not determined: there is
   no telemetry.

## Sources

- TS `squeal--v0.1.812` (`adaecd7552`): `src/runners/vitest/{width,traits}.ts`,
  `src/core/scheduler/{tier-width,tiers,local-permits,capacity,slow-tier,group-limits}.ts`,
  `src/core/capacity/pool.ts`, `src/core/runner-host/{proxy.ts,remote/{lane,admission,lane-compare}.ts}`,
  `src/runners/{node-test/adapter-project,pytest/adapter-run}.ts`.
- Rust `0a4013b37b`: `squeal-engine/src/assembly/{plan.rs,host/mod.rs,host/routed.rs,host/routed/{local,permit}.rs,run.rs,outcomes/report.rs}`,
  `squeal-scheduler/src/{lib,width,groups,runs}.rs`, `capacity/{mod,handoff}.rs`,
  `tests/capacity.rs`, `squeal-remote/src/{admission.rs,lane/{mod,placement,submit,outcome}.rs,settings/lane.rs}`,
  `squeal-daemon/src/service/mod.rs`, and the engine harness `tests/assembly/remote/routing{.rs,/capacity.rs}`.
- Specs: 011 C10 (Capacity, Runner ceiling, remote-bound tiers), 021 D18, 026 D8.3 and Wave 13
  (`026-33`), 032 D15/D16. Prior research: `research/beta-5-r6-routing.md`.
