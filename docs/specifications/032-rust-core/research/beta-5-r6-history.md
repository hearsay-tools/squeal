# beta.5 R6: concurrent historical requests (032-350)

Row 032-350, `tasks/beta-5-r6.md`, 2026-12-21. Base R6 `a9bfb41f2f`
(product as R5 `ac1358675531`). `GIT_NO_REPLACE_OBJECTS=1` throughout.

- Failing runs: Rust CI `50722575118` (macOS, R5) and `50563879643`
  (Linux, `cand/032w11c-r7`, 2026-12-20). Both failed
  `status_at::live::regressions::simultaneous_zero_wait_runs_serialize_admission`
  the same way: the join (`status --at=HEAD~1 --wait=12000`) exited 3 with one
  `pass -> fail` and one `unknown`. The unknown file read `now` as
  `no result`, not pending. `run.now.files` was 0 and `idle.now` 1. Its
  commit side was `pass`. No other of the 68 failed Rust runs since
  2026-12-12 failed this test.
- Experiment: one disposable Boat `large` sandbox (8 vCPU, BogoMIPS 8583.86,
  Node 24.22.1, Rust 1.100.1, debug builds). Probes were sandbox-only and not
  committed.

## Findings

**F1. The unknown is legitimate. The defect is admission on the current
side** (verified by experiment, Linux). A probe copy of the test printed
both `--wait=0` outputs and ran six loops at once, in both A/B orders.
Unpatched, 21 of 240 and 8 of 150 iterations showed the CI signature. In
every miss, that file's zero-wait caller reported `run.now.problem`
`daemon refused the request (Unavailable)`, raised by `enqueue_changed`.
Nothing was queued for that file, so the join had nothing to join and
correctly reported it as unknown. The commit side, completion, file
visibility and selection were all correct in these misses. The original
test never asserted `run.now.problem`, so the failure showed up only at
the join.

**F2. Cause: a pending write refused a named request with a terminal
error** (verified by experiment). `squeal-engine/src/assembly/groups.rs`
`request_local` returned `io::Error::other("not ready to request tests")`
while `control().ready` was false. All 8 instrumented refusals had a
pending write (`pending=true`), state ready, revision 0 and no problem:
the other caller's file was publishing its result. The daemon maps that
error to `Refusal::Unavailable` (`squeal-daemon/src/service/mod.rs`,
`unavailable`). `request_groups` and `move_up` already return `WouldBlock`
for the same condition, which the daemon answers as `Busy`.

**F3. TypeScript** (read in source, `squeal--v0.1.812`,
`src/cli/status-at-join.ts` header). The TS daemon records a narrow request
even while startup or a listing keeps the scheduler from taking it. The
join asks for recorded requests (`PingResponse.recorded`). TS does not
refuse in this window. Native admission is synchronous, so the native join
needs no recorded-request list once admission cannot be refused.

**F4. Repair** (`e3d0cdee80`). `request_local` now returns `WouldBlock`
when not ready. The readiness check precedes every mutation in
`request_local`, so a Busy reply means nothing was admitted. A request for
an unlisted file stays a terminal error. Patched, the probe showed 0
misses in 240 iterations, both orders, and every caller's problem was null.
11 not-ready refusals in that run were all replayed. Clients differ:
`run/live.rs` `send` replays an explicit `Busy` per chunk. `status_wait/live.rs`
`call` maps every refusal to an error and does not replay. That path is
unchanged.

**F5. Busy stays pre-admission for every caller of `request_local`** (read in
source).

- `request` (socket `Run`): a dormant remote or owed work returns before
  `request_local`. With a live remote, `reach_now` runs first. It starts a
  connect only when none is running or connected (`squeal-remote`
  `lane/lifecycle.rs` `start`), so a replay repeats a no-op nudge, as the
  CLI's `wake` loop already does.
- `resume_remote` calls `request` only when `control().ready` holds.
- `request_live_forced` already returns `WouldBlock` before `request_local`.
- `request_backlog` and `request` from `registration/analysis/checkpoint.rs`
  run only when that function's `ready` holds, which includes `!quiet`. In
  between, `select` and `selected_lint` borrow the engine read-only and
  `promote_lint` changes only the analysis state.
- `registration/drive/checkpoint.rs:72-97` dispatches several chunks. Its
  entry guard needs ready, the same revision, not quiet, no tentative
  inventory and the same withdrawals. The receipt is sent before dispatch
  (`checkpoint/slot.rs:27-33`). A dispatch error only abandons that
  checkpoint and never reaches a client as `Busy`. So a later chunk cannot
  turn into a replay of a partly admitted request, as a single `Run` might.

**F6. Tests.** The engine test
`groups::named_request_during_publication_is_busy_before_admission` holds a
result publication unacknowledged. It requires `WouldBlock` with no change
of phase, then a terminal error for an unlisted file, then admission after
the ack. Unpatched it failed with "not ready to request tests" (`Other` vs
`WouldBlock`). The CLI test asserts `run.now.problem` for both callers. It
keeps exit 3 for the cold asks and adds a reversed round on the reused
checkout and daemons. A new test joins a shared key. On six loops of 15
runs of both tests, 10 of 90 failed unpatched (9 at the new assertion) and
90 of 90 passed patched.

On the same sandbox, after `pnpm install --frozen-lockfile` (pnpm 12.15.0,
vitest 5.0.3), `cargo test -p squeal-engine --test assembly -- --ignored
--test-threads=2 groups::` passed 19 of 19 with `SQUEAL_NODE` and
`SQUEAL_PEER_NODE` set to Node 24.22.1. Without the install, 14 of those
tests had failed because `vitest` was missing. The parity job's second Node
(the 22.19 floor) was not run here.

## Not explained here

- **macOS.** This proves a Linux cause. The macOS log shows the same join
  output but not the callers' outputs, so it does not show that macOS hit
  this refusal.
- **Accepted, then missing, on the commit side** (1 of 90 unpatched test
  runs, not seen in 630 probe iterations). Both callers reported no problem.
  The join read b as admitted at the commit (`commit.files` 2) but
  `no result` and not pending. It is not known whether the run was lost or
  its proof was not yet sealed (`checkout/proven.rs` `Proofs::accepts`).
  No dump was kept.
- **Commit daemon stopped** (1 of 480 patched probe iterations). The lease
  accepted both asks (`ask-1`, `ask-2`) and wrote no reply. Its daemon
  process was gone, and both callers reported `commit daemon stopped`. No
  daemon log survived. The cause was not determined. The original test's
  caller assertion would catch this case.

  The kept copy (read in files, 2026-12-21) adds when it failed. The
  checkout marker was written at 07:17:50.010 UTC, `ask-1` at .029, the
  owner's `activity` at .057, and `ask-2` with `accepted` 2 at .224. The
  inbox has no `checked` watermark. `proven::begin` writes it before it
  admits an ask, so the lease served neither ask. The main store has one
  worktree row, the caller's own clone, and two completed runs, both from
  that clone (b, then a). It has no row for the commit checkout. The copy
  holds no socket or log for the commit daemon. So the commit daemon
  stopped after the checkout was made and before it registered. This was not
  a lost or unproven result. Why it stopped is still not known.
