# R6: execution-host policy (032-355, decision 15151)

Read [R6 common rules](beta-5-r6.md), 032 D15/D16, 011 C10, 021 D18,
030 D5 and [the design input](../research/beta-5-r6-host.md). The oracle
is TypeScript `squeal--v0.1.812`. Preserve the three CPU source cases,
including fair shares but no CPU gate with no tree source. This wave
provides the calculation and file operations separately, not production
enablement. Keep the scheduler dependency-free. The daemon will convert
file records to policy inputs. Both layers must preserve id, want, grant,
since, slow, least, project cap, optional cores and optional background.
Do not use the wall clock for clone expiry or monotonic time for marks.

Test first, show red and green, focused checks, fmt and Clippy on disposable
Boat after reading the notes. Isolate HOME, XDG and slot directories. No
live state, push, full suite, settings, TS or dependency edits. Request
wider ownership first. Send interface and constraints early. Commit locally.
Parent owns exact CI, independent review, paired `@scheduler` and `@hooks`
and live remote verification on the integrated candidate.

## 032-359. Host policy

Use /worker. Own `squeal-scheduler/src/capacity/host/`, its declaration
only in `capacity/mod.rs`, and `tests/capacity_host.rs` and its directory.
Start at `src/core/capacity/{pool,share,cores,background}.ts`. Port the
pure admission calculation over injected marks, demand, clocks and CPU
observations. Return the grant to seek, reserved slots for seniors, floor,
refusal, and bookkeeping needed after actual take or partial refusal.
Cover quiet demand, ties, projects, minima, grant shrink, slow priority,
checkpoint vs backlog, no tree vs no host, missing fields, floor rotation
and no starvation. Cross-check deterministic vectors against the tagged
TS functions, including multi-look sequences. Avoid a second estimator
rewrite here. No agent, file access in product, caller or daemon edits.

## 032-360. Permit files and demand marks

Use /worker. Own `squeal-presence/src/host/pool/`, its declaration in
`host/mod.rs`, dedicated pool tests, and only the extraction of `take`
from `squeal-cli/src/hold/permit/mod.rs` if identical. Start there and at
TS `slow/slot.ts`, `capacity/marks.ts`. Keep the actual SQLite connection
as ownership. Provide safe nonwaiting acquisition, exact holder records,
private directory checks, atomic mark publication, fresh peer reads and
cleanup. Preserve exec and runner-host demand, missing values, tmp files,
clock boundaries, busy vs failure and slot order. No scheduler policy.
Test real TS and Rust holders in both directions, kill/release, in-process
readers while a child verifies the lock, conflicting ownership, malformed
and unsafe paths. Use isolated temporary state only. No raw fd opens of
live permits. Report any change needed to CLI behavior first.

## Early challenge: host pool

Use /reviewer, non-verdict only. Own `reviews/beta-5-r6-host-early.md`.
Challenge 359/360 and the future bridge in the design input. Include
mixed processes, multi-root identity, failed or delayed grants, 250 ms
interest vs 2 s look, urgent bypass, queue head versus staged grants,
project caps, shutdown/ack, remote return, stale marks, CPU accounting
and SQLite reader safety. Send smallest actionable cases early. Source
only, no experiments or edits elsewhere. Final review stays independent.

## 032-361. Local return and remote classification

Use /worker. Repair the [routing findings](../research/beta-5-r6-routing.md)
G1 to G6. Start with P1 to P3 as regressions. Own scheduler
`capacity/{handoff,mod}.rs` (not 359's host module declaration), its
NOTES and dedicated transfer tests; engine `assembly/host/routed.rs`,
`assembly/run/launch.rs` routing only (354 retains its new `detached`
initializer), remote `lane/submit.rs` and focused routing tests/fixtures.
Ask before widening. Separate scheduler, caller and classification commits
where buildable. No host files, agent, wire change or destination pool port.

Keep immutable dispatch identity, entitlement and local width/minimum
through away/back, including a return before turn settlement. Direct-local
keeps the existing grant. Unleased stays unleased. Join the clone queue
for leased fallback, never jump a senior or renew a retired generation.
Test cancellation, repeated transitions, beside, late return after ack and
replacement. Preserve 353. Carry original policy for future host admission.
D16: remote-only including Slow/group costs no local permits; local return
pays here. Exercise all six fake-SSH controls in the report, including
checkpoint classification. Distinguish exempt edit vs permitted remote
grant sizing. Send early API and timing plan. Parent later verifies the
integrated cross-process pool and live providers.

## Bridge constraints from early challenge (non-verdict)

- 359 owns minimum and senior reserve subtraction. 360 returns the raw
  permits taken, not a second subtraction. Publish actual retained width;
  unwind failed publication. Account sibling cores once.
- At most one eligible head stages, keyed by incarnation, demand generation,
  kind, lane and bounds. Check eligibility at claim. Do not deadlock behind
  junior stages or transfer checkpoint permission to backlog. Distinguish
  permanent host/project maximum from temporary pressure in width planning.
- Renew interest only on real offers. Separate the 250 ms queue interest
  and unclaimed stage lifetime from the agent's 2 s expensive recheck.
  The owner can still step every 25 ms. Coalesce identical demand and count
  actual I/O. Ignore late replies. Claimed reservations do not expire, even
  on stalls. Keep the charge until settlement, transfer or exact ack and
  preserve quarantine on a failed fence. No I/O under the planner lock.

### 361 interface disposition

Keep named batch grants in remote sizing, not only background grants
(`src/core/runner-host/remote/lane.ts:1231`). Exclude ordinary edits.
Allow a narrow `Permits` distinction in `squeal-remote/src/lane/mod.rs`.
Keep original kind separate from clone urgency. After a second `away`,
use the actual grant just given back. A stalled planner cannot block a
polling return forever, nor a stalled return a live planner. Test both
without expiring claimed permits. Verify a permanent cap below minimum
against actual runner demand, not just pool arithmetic. No new fields on
the runner wire.

## Host agent components

Common rules above apply. Read [H1–H6 and the controls below them](../reviews/beta-5-r6-host-early.md),
`capacity/host/NOTES.md`, `host/pool/NOTES.md`. Test with controlled
clocks and private fixtures, not a loaded machine as a clock. Send API
early. These components run **only on the future agent thread**. No
service, owner, registration, scheduler or production enablement yet.
Keep the state bounded, synchronous and directly testable. The scheduler
bridge, thread and wiring follow. No new dependencies.

### 032-363. Host permit driver

Use /worker. Own `squeal-daemon/src/host_pool/`, its public module line
in `lib.rs` and dedicated tests `tests/host_pool.rs` and `tests/host_pool/`.
Join 359 and 360 in a synchronous driver. Accept supplied directory, uid,
worktree id, policy Config, injected CPU sources and clocks. One pool per
resolved directory and root id. Keep incarnation and lease identities
separate. Supply sibling demand in memory, exclude own disk ids. Provide
acquire, shrink, release, edit accounting, quiet demand, refresh, withdrawal
and retirement. No parallel writer for a mark. Preserve actual SQLite
ownership through release, return excess immediately. Distinguish busy,
failed and successful outcomes. No stale waiter or lost sibling on retirement.
Guard mark conversions and arithmetic against extreme counts, duplicate ids
and failed writes. Report policy seams needed first. Cover independent
processes including a real TS pool, equal-id overlap, aggregate cap, sibling
cores, mixed priority, crash, late release, private paths and partial takes.
No CPU sampling, settings resolution, queue or service edits. Test the
359 and 360 live TS checks on both development and floor Node too.

### 032-364. CPU windows

Use /worker. Own `squeal-ps/src/capacity/`, its public module line in
`lib.rs` and dedicated `tests/capacity.rs` and directory. Start with
`src/core/capacity/cores.ts`, existing `ProcSource` and `model::measure`.
Provide the per-clone, paired tree/host CPU measurements needed for 359.
Use existing arithmetic. Do not duplicate the `ps` collector or scan every
process on the machine. Limit reads to the daemon tree and necessary host
counters. Preserve missing-source distinctions, no tree on macOS, nice,
child reaping, resets, pid reuse, races and unreadable process files. No
scheduler dependency. Consumers will split one reading across registrations;
return measurements, not per-root policy or timers. Test deterministic
synthetic proc trees against stable and the real Linux child case on Boat.
Show sample cost. No reporting changes, daemon or config edits.

## 032-365. In-memory bridge after 361

Use /worker. Read the bridge constraints above, 353 and 361, and H1–H6.
Own scheduler `capacity/` except `host/`, `lib.rs`, `width.rs`, `groups.rs`
and focused tests. Request mechanical caller edits first. Start with
`Turn::offer` and `Permit::back`. Provide a bounded in-memory exchange with
a fake agent, preserving clone-only callers. No thread, I/O or daemon edits.
Separate the policy kind and priority from the clone queue. Carry explicit
requests and group priority through dispatch and fallback. Keep unleased
accounting and remote bypass. Separate permanent width, contention and
failure. Test alternatives in one turn, mixed priority, opposing ranks,
expiry vs renewal, stale replies across demand and incarnation changes,
withdrawal, cancellation, fallback before settlement, unwind and exact ack.
Prove claimed permits outlive a stalled owner, no release on a failed fence,
and a blocked agent cannot stall the owner. Count expensive requests under
25 ms polling. Include the analysis and quiet-demand interface; flag missing
caller inputs before widening. Send API and lifetime plan before coding.
Production wiring and end-to-end saturation checks follow separately.

### 363 interface disposition

An explicit cancellation of the last pending request may withdraw that
wait in `capacity/host/tiers.rs`, with focused policy tests. Do not lose
partial-service seniority, quiet demand, leases, edit accounting or a
sibling's request. Keep the 30 s forget rule otherwise. Distinguish a
configuration conflict on a shared root from temporary contention.
365 owns the in-memory claim versus expiry decision. The driver must not
expire a stage on its own while the claim is in transit.

### 365 interface disposition

Keep pending distinct from refusal. A named batch must be able to get a
checkpoint grant when permits are available. A real refusal or too narrow
a grant still permits an immediate edit-sized tier. A failed pool I/O
operation can run ungranted as in C10, with clone accounting and an error
signal. Never infer that failure from a timeout, retirement, conflict or
stale reply. Recheck eligibility using time after I/O. Bound outstanding
notices during registration churn even when the agent stalls.

Separate C4's budget denominator from the permanent width. A return cannot
truncate a tier. Preserve an impossible minimum as a distinct answer for a
later caller repair, not a narrow grant. Keep checkpoint and priority facts
for remote dispatch without a local offer. Group configuration and actual
routed widths follow 367. Allow the matching `Ask` field in the engine's
`remote/routing/capacity.rs` test. Follow the [driver contract](../../../../rust/crates/squeal-daemon/src/host_pool/NOTES.md)
for exact withdrawal, release and refresh.

## 032-371. Preserve routed width (367 F1)

Use /worker. Read [367](../research/beta-5-r6-width.md), 026 D8.3 and 361.
Own engine `assembly/host/routed.rs`, `host/routed/local.rs`, a dedicated
width module there, and the width lookup in `assembly/plan.rs`. Keep the
latest local `values.widths` on start and `Event::Values`. Use it as
`Host::Js` does for planning and implement `Adapter::tier_width` for
remote asks. No locking the client from the owner, stale table after
replacement or accidental sharing between instances. Keep cold remote
planning lazy. Do not treat destination settings as the local table.
Preserve explicit group caps. No changes to permits, scheduler, remote,
`routing/capacity.rs` or the meaning of insufficient width.

Own fake SSH `tests/assembly/remote/peer.cjs`, `routing.rs` registration
and `routing/width.rs` plus focused width tests. Prove 367 s1–3, s5–6,
project selection, updates, reset and no-table defaults. Test both Node
versions. Prove s4: ask 2/2 and accept a permanent destination grant of
one without splitting. Integrate with 376. Send the interface plan before coding.

## 032-372. Settings for the local host agent

Use /worker. Read 032 D14, 357 and 363. Own new daemon
`src/host_pool/settings.rs` and its directory, the module line in
`host_pool/mod.rs` and dedicated `tests/host_settings.rs` and directory.
Supply `host::Config` and diagnostics once per registration, for use by
the agent. Start at `squeal-ps/src/model/host.rs`, CLI
`status_at/estimate/pool.rs`, `hold/permit/mod.rs` and TS
`src/core/scheduler/capacity.ts`. Reuse readers. Use the registered
worktree's stored id and supplied environment, never the launching shell.
Bound reads and Git work off the owner. Match CPU count, default and
clamped host slots, project cap and repository key, background share and
logging. No process environment changes, new dependencies, CLI, service,
thread or activation edits. Send interface and source of each input first.

Compare with stable on isolated fixtures including linked worktrees, bare
and separate Git directories, conflicting environments, absent, malformed
and extreme values and a one-CPU host. Exercise development and floor Node
for live checks. Report differences and any missing registration inputs.

## Early challenge: permanent width

Use /reviewer, non-verdict only. Own `reviews/beta-5-r6-width-early.md`.
Read 367, 365 disposition, 371 and 011 C10, 026-33, 032 D15/D16. Challenge
returning a too-small destination grant by token before submission and
replanning just the unstarted files at one file per tier, instead of
stable's permanent clamp. Check partial remote results, repeat away/back,
cancellation, cold no-table, group per-file limits and whether a late
width update can invalidate an offer. Distinguish temporary from permanent,
and actual capacity from configured worker counts. Identify the smallest
counterexamples and tests, scope and policy choices. Send findings early.
Source only, no experiment or edits elsewhere. Not the candidate review.

### 372 interface disposition

Keep user-config loading in `squeal-policy/src/user.rs` using the existing
merge and parsing rules. Reuse `squeal-store/src/layout` for repository
identity. Keep Git file and user-config reads bounded on the agent. Leave
`squeal-remote/src/daemon_lane/factory.rs` unchanged: its handling of
malformed sections, whitespace and failed realpath differs at the edges.
Changing remote selection is not part of this row.

### Early width challenge disposition

[W1–W7](../reviews/beta-5-r6-width-early.md) are design constraints, not
a verdict. Preserve the 026-33 pool clamp and the distinction between
permanent capacity and temporary contention. Keep the existing foreground
exceptions. A permanent shortfall must not silently become cancellation.
Decision 19219 keeps the batch intact under the 026-33 clamp. Do not
repeat a completed file or discard its proof. A failed token return is not
an acknowledgement. Keep cold remote planning lazy: like stable, no local
width table is available for the first cold return. Do not promise every
process is charged. Check late table updates in 371. Group workers per
file are a separate quantity; one file is not necessarily one worker.

### 365: owner expiry and registration follow-up

An agent that supplied limits knows the root even when it never polled a
request. A drop must retire that mapping once. A renewed offer after a gap
of 250 ms cannot revive the old generation even if the agent never polled.
Use the latest clone clock for planner, return and analysis. Keep claimed
charges. Test both races before repair. Pin the exact sequence of width
queries on the singleton path.

## 032-375. One CPU sample per clone

Use /worker. Read 357 B/C, [the CPU constraints](../reviews/beta-5-r6-host-early.md),
363 and 364 NOTES. Adapt `CloneCpu` on the agent thread to per-pool
`TreeCpu` and `HostCpu` readers. Own daemon `src/host_pool/cpu.rs` and
its directory, only the `pub mod cpu;` line in `host_pool/mod.rs` (372
owns settings), `tests/host_cpu.rs` and its directory. Allow the existing
workspace `squeal-ps` dependency in daemon Cargo.toml and corresponding
Cargo.lock edge only. No driver, scheduler, agent thread or wiring edits.
Send the proposed interface and arithmetic first.

Supply injected worker weights per resolved pool (executing leased and
unleased, not idle stages). Include overlap, distinct directories, idle
and retiring roots. Split the tree once, not host busy. Prove with the
real 363 driver that four measured cores gate at four, not six or eight,
including a busy host, two roots, edits, shrink, reset, missing reads,
the three CPU source cases and mixed foreign marks. Bound sample count
across simultaneous looks and refreshes. Do not lose one root's history
on another's activation. Request any extra seam after a failing control.

## 032-376. Keep the batch at a permanent cap

Use /worker after 365. Read D16 decision 19219, [367](../research/beta-5-r6-width.md),
[W1–W7](../reviews/beta-5-r6-width-early.md) and `test/capacity/least-floor.test.ts`.
Start at scheduler `capacity/turn.rs` and `capacity/handoff.rs`. For leased
Vitest work with a known minimum, agree on the effective minimum before
reserving, staging, claiming or returning. Keep the actual remote ask:
only the execution host knows its permanent limit. Do not turn a valid
narrow grant into cancellation, an unknown result or singleton retries.

Own scheduler capacity, width planning and matching tests. Request any
engine metadata seam first. Leave 359 policy, clone-only behavior, generic
impossible requests, group multipliers, foreground exceptions, 371's
local tables and the remote protocol alone. Send the proposed distinction
between a runner floor and other minima before coding.

Test direct and away/back, host and project caps of one, temporary one
free of two, smaller background and fair budgets, exact charges through
acknowledgement, cancellation and repeated trips. Keep completed remote
files exactly once. With 371 prove a four-file floor-two tier at a permanent
one returns and completes intact. No unconditional process bound.

## 032-378. Drive the exchange, without a thread yet

Use /worker after 365. Read 363 and 365 NOTES and H1–H6. Own daemon
`src/host_pool/agent.rs` and its directory, `pub mod agent;` only in
`host_pool/mod.rs`, `tests/host_agent.rs` and its directory. Join one
`Exchange` to `HostPools` on the calling thread. Inject resolved worktrees,
limits and clocks. Report missing seams before widening. No production
wiring, timers, settings, CPU sampler or scheduler changes.

Drive one round and expose the next deadline. Keep monotonic expiry apart
from wall marks. Process outstanding releases and withdrawals before new
looks. Recheck live refusals after 2 s and promptly on release, shrink or
withdrawal. Bound work under churn. Publish executing weights separately
from held stages. Refresh quiet and active marks at 5 and 10 s respectively.

Prove real permit ownership and cleanup across delayed I/O, stale replies,
claim and retirement, same-id replacement, multiple purposes sharing one
mark, same-root and sibling contention, busy vs failure, quiet cancellation
and exact ack. A 250 ms stage must expire without a new owner call. Never
expire a claim. Show operation counts under repeated 25 ms offers. Send
interface, failure classification and next-wake needs first.

## 032-381. Analysis permits for lint

Use /worker. Read 357 D4, 365 `capacity/bridge/NOTES.md`, TS
`lint/pass/parts.ts`. Own daemon `registration/analysis/`, the analysis
start call only in `registration/mod.rs` and focused registration analysis
tests. Pass `Admission::analysis()` into the lane instead of a rootless
`Capacity`. No agent thread, scheduler, service, drive or activation edits.
Ask before widening. Send the proposed retry and cancellation contract.

Test with the real 365 exchange. Background work must acquire exactly one
slow backlog lease, edit lint must count as executing but not take a permit.
Prove pending to claim, renewal inside 250 ms, Busy, explicit I/O failure,
clone contention, no starvation under retries, and release on cancellation,
retirement and supersession. No persistence of synthetic waits or per-poll
provider work. Keep failed fences charged. Check clone-only behavior too.
Report any lost status, timing or logging details. Both Nodes for JS tests.

## 032-382. State quiet catch-up demand

Use /worker. Read 011-424, TS `scheduler/{quiet,step-live}.ts`, 365 bridge
NOTES, 378 above. Own scheduler `queue.rs` and `plan.rs` (not `width.rs`,
`lib.rs` or `capacity/`), engine `assembly/quiet.rs`, daemon
`registration/drive.rs` and focused quiet tests. Request wider ownership
first. Expose a count and deadline from the scheduler to the owner. Pass
it to `Admission::expect_backlog`. No host I/O, timer thread, group,
analysis, registration setup or activation changes. Send interface first.

Match stable's last 30 seconds, catch-up lanes only, 64-file cap. Prove
timely publication including cached planner sleeps, waits on claims, edit
restart, release, cancellation, removed lanes and retirement. Distinguish
short post-cancel waits, idle host closure and remote work. Show real 365
notices and bounded wakes with injected clocks. No fast polling to reach
the threshold. Agent owns unchanged rewrites. Keep clone-only behavior,
353 FIFO and 354 cancellation semantics. Both Nodes for JS tests.

### 371 update lifetime

At `61eeaaac91`, separate reads for `want` and `least` in one destination
ask can see different tables. A concurrent local comparison can deliver
`Values`. A switch from 1 to 2 can give want 1, least 2. Source finding,
not a reproduced production failure. Allow the internal `Adapter` sizing
method in `squeal-remote/src/lane/mod.rs`, its use in `submit.rs` and a
focused regression. Require one snapshot across all files and both bounds.
Do not patch the numbers afterward. No change to grants or wire. Still
check W7 separately between planning, dispatch and leased fallback when
integrating 371 and 376. Keep the cold no-table case distinct.

### 381 and 382 dispositions

- Lint's 2 s retry cannot claim a stage valid for 250 ms. Allow an additive
  `AnalysisWait`, `try_lint`, non-claiming `offer` and targeted withdrawal
  in scheduler `capacity/analysis.rs` with the re-export in `mod.rs`.
  Preserve clone-only cadence. Pending is not a recorded refusal. Keep
  retries in memory, no stash of claimed permits between passes, no
  unrelated work under a claim. Stop and supersession invalidate demand.
- `quietDemand` describes a queue, not admission. Match stable's count
  before routing rather than filtering on a cached placement. Never take
  local permits for a remote run. Cover release and deadline changes made
  by the step that observed the wait.

### 378 registration review

Registration at `35477e74a6` checks the pool directory twice. A second
failure can leave no retry and no CPU reader. Let the driver return the
unconsumed worktree on refusal and share one registration path. A repeated
registration for the same bridge Root must not change its limits while
leaving the driver unchanged. Cover both cases before integration.

## 032-386. Hosted engine width proof

Use /worker, tests only. Read 371, 376, D16 decision 19219 and
[W7](../reviews/beta-5-r6-width-early.md). Own engine tests in
`tests/assembly/remote/routing/hosted.rs`, a module line and narrow
`remote/peer.cjs` instrumentation. Start at `routing/{width,capacity}.rs`.
Drive real `Capacity::with_host`, exchange, host policy and routed engine
with fake SSH. No product edits or new dependencies. Agree design first.

Prove four-file Vitest floor and ceiling two, known permanent host or
project cap one: direct Local(1), destination ask 2/2, leased return one,
all four files once, no cancellation, unknown or split. Contrast temporary
one of two free, lazy cold and pre-Limits. Check release after ack, cancel,
partial remote completion without replay and repeated return. Distinguish
real worker option from process count. Try a Values change between planning
and dispatch. Compare stable behavior before proposing a correction.
Report any red separately. Run focused controls on both Node versions
with committed dist, canonical Node and matching PATH. Parent owns paired
`@scheduler` and `@hooks`.

## 032-388. Attach CPU accounting to synchronous rounds

Use /worker. Own daemon `host_pool/agent.rs`, `host_pool/agent/` and new
`tests/agent_cpu.rs` with helpers. Read 363, 375 and 378 NOTES. Keep the
current `Agent::new`, `register`, `round` and `wait` usable by 389.
Add an opt-in constructor or builder for the one non-Send `CloneSplit`
created on the agent thread. Send API first. No thread, service, settings,
policy, bridge or production activation changes.

Drive readers from actual registration. Share once per resolved directory
and id, including overlapping registrations, conflicts and retries. Weigh
on changes, including zero before final retirement. Sample before driver
reads on existing wakes, never per root or on a new timer. Cover claims,
unclaimed expiry, provisional releases, unleased work, shrink, away/back,
quiet, stale/missing CPU and reader reset. Use deterministic clocks and
actual Exchange and permit files. Prove 4 cores, weights 2+2, host gate 4
not 8; verify bounded samples, foreign marks and Linux source smoke. Report
any gaps between claim, settlement and actual execution. Ask before widening.

## 032-389. One sleeping host agent per clone

Use /worker. Own daemon `host_pool/thread.rs` and helpers, its module line
in `host_pool/mod.rs`, focused `tests/host_thread.rs` and helpers. Read
365 and 378 NOTES and [early risks](../reviews/beta-5-r6-host-early.md).
Start from `Agent::round` and `wait`. Create the agent inside the thread
(inject factory for 388's non-Send CPU source). No edits to `agent*`,
service, registration or activation. Propose the minimum additive Exchange
wake seam for registration and shutdown before editing scheduler files.

Send design and lifecycle first. Bound submissions and retained state.
No IO, waits or joins on planner/owner threads. A registration must expose
limits before planning. A dropped or late registration leaks nothing.
No lost wake between poll and park. Honor round deadlines, no timer churn
while idle. No ungranted work on delay, thread failure, panic or a missed
reply. Do not drop live leases under a failed fence. Define safe shutdown
and failure ownership for the integrating caller before implementing.
Test real Exchange and files, slow IO, concurrent churn, blocked or failed
registration, startup and retirement, shutdown races, cadence and bounds.

### 381 and 389 integration constraints

- 381 follow-up at `ac1e5d3b22`: an old lint pass can claim a stage
  before it checks for supersession. An input replacement can also reuse
  the previous input's stage. Serialize generation invalidation with the
  short ask and renewal. Release unclaimed interest on replacement, hold,
  stop or clone refusal. Keep a running part charged until it ends. Test
  both sides of the claim and prove a new input cannot inherit the stage.
- 389 may re-export `limits_of` in `agent.rs` and add a wake handle in
  scheduler `capacity/bridge` with its capacity re-export. Check pool
  identity. Publish initial limits once, without marking a root known to
  the agent. Otherwise a blocked agent leaves a retired record in the
  bridge for every short-lived registration, even with a bounded queue.
  Test both bounds. A kick survives a poll before the thread parks.
  A failed thread cannot justify clone-only work. Quarantine uncertain
  leases until process exit, without blocking a teardown join on them.

## 032-400. Construct the execution host, not yet enabled

Use /worker. Build the production factory joining 363/365/375/378/388/389.
Own new daemon `host_pool/runtime.rs` and directory, module line and
`tests/host_runtime.rs` and directory. No service, registration, settings,
policy, bridge or other edits without agreement. Send interface first.
Start at `thread/NOTES.md`, `Host::spawn` and `cpu/NOTES.md`. Supply the
paired host Capacity and handle with one owner clock origin, real process
identity, wall clock and platform CPU sources. Keep `Agent` on its thread.
Take already resolved worktree inputs, not process-global settings. No
activation, remote I/O or new dependency. Expose bounded teardown and failure
to the integrating caller, never silently substitute a clone-only budget.

Test real marks and permits from a second process under isolated HOME/XDG,
two registrations, a sibling surviving retirement, all releases, no leaks,
idle parking and source choice. Exercise the joined lint and agent seams,
including `agent_cpu`, `host_thread`, scheduler `capacity_bridge` and
registration analysis, with `dev-harness`. Distinguish actual claims from
process counts. Use both Nodes for process checks. Parent owns `@hooks`
and `@scheduler`, integrated service activation and saturation proofs.

## 032-402. Repository identity for a large Git config

Use /worker. Repair 372's repository identity, not user capacity parsing.
Read [399](../research/beta-5-r6-capacity-inputs.md) F5 and 011 C10. Own
daemon `host_pool/settings/repository.rs`, dedicated helpers there, its
NOTES, and `tests/host_settings` only. Start with a failing linked worktree
of a submodule whose common config exceeds 1 MiB with `core.worktree` last.
Compare the root and actual project cap against stable on both Nodes.
Use bounded memory, no git subprocess or new dependencies, no blocking
special files. Preserve path, whitespace, quoting, precedence, duplicate
and invalid input behavior. Cover long lines, independent layout variants,
symlinks and missing files. Check whether Git accepts a large `.git` file
before changing its bound. Send proposed limits and any parity gaps before
editing production code. No user loader, exec, daemon activation or other
changes. Run focused host settings, fmt, strict Clippy. Parent owns paired
`@scheduler` and `@hooks`.

## 032-410. Host admission before the first owner turn

Use /worker. Give `registration::Owners` a hosted construction path. Keep
`Owners::new` and service callers unchanged. Read 400 `runtime/NOTES.md`,
`registration/NOTES.md`, 389 and the early host challenge. Own daemon
`registration/mod.rs`, a dedicated helper, registration NOTES and focused
`tests/registration` only. No edits to service, journal, claims, settings,
agent, capacity, consumer or protocol. Send design and exact files first.

Use the runtime's Capacity and origin together. Resolve each root's own
settings once during asynchronous startup, not under exclusion or on the
agent. Make resolution fallible for 403. No policy change. Submit exactly
once before any engine, lint or return can plan. A refused setup cannot
run work, lift a stop or publish a serving timestamp. Retain all fences
and quarantine on failure. No second runtime, orphan, cloned budget or
change to history-only behavior. Spell out caller lifetime and failure
obligations before service activation.

Prove first-turn limits with real permits under contention, a surviving
sibling, slow resolution, startup failure, stop and replacement, bounded
teardown and no leak. Run focused registration and joined runtime tests on
both Nodes. Parent owns `@hooks`, `@scheduler`, policy and activation.

## 032-403. Honor valid personal settings

Use /worker. Repair 372 per decision 25924, D16 and [399](../research/beta-5-r6-capacity-inputs.md).
Own `squeal-policy/src/user.rs` and its modules, daemon `host_pool/settings.rs`,
its NOTES and host settings tests. Send design and exact files before product
edits, especially any additive `squeal-json` seam. Keep existing parser limits
elsewhere, project policy, dependencies and 402 unchanged. Return
`io::Result<UserConfig>` from `load_user_config(path, cpus)` and
`io::Result<HostSettings>` from `resolve(&Inputs)`. Send the interface commit
early for 412. Parent joins 410's test wrapper. No service activation.

Read one regular descriptor, nonblocking at open. Honor large, deep and
aliased inputs, field order, duplicate keys and valid siblings. Avoid
recursive parse, error handling or drop on arbitrary depth, quadratic
projects and unbounded amplification. No larger arbitrary cutoff as a fix.
Give an actionable error on a safety refusal or pipe/device. Preserve stable
notes and defaults for ordinary errors. Test red then green: both Nodes vs
stable, large, deep, numbers, invalid and truncated JSON, huge projects,
symlinks, FIFO without writer, device. Report resource bounds and gaps.

## 032-412. Local permits and estimates

Use /worker. Read 403 and 399. Own `squeal-cli/src/hold/permit/mod.rs`,
`status_at/estimate{.rs,/pool.rs}` and focused tests only. No `status_wait`,
queueing, promotion, admission, sidecar or wire changes. Start with red tests
on this base. Use 403's typed reader for both commands, 402's repository
identity for estimates, and stable's actual local permit rules. No project
cap added to host-only exec. Send design first, including refusal behavior.
No work or mark on setup refusal. Never report invented width. Do not
change missing or malformed settings or command output on normal paths.

Test `2`, `2.0`, `2e0`, invalid and huge inputs, normalized duplicate project
keys, linked layout, large and deep settings and special file refusal on
both Nodes. Hold both permitted slots using real stable locks. A third
local command must wait, run only after release and leak nothing. Use 403's
commits as a temporary overlay for joined Boat checks, not in your commits.
Send the exact base and overlay. Parent integrates in dependency order.

## 032-420. Check the real settings join before activation

Use /worker. Test only. Start at `tests/registration/hosted/startup.rs`.
Own daemon `tests/registration/hosted/` and CLI `tests/hold_exec/capacity.rs`
and its directory. No product, service, other fixture, policy or bundle
changes. Exercise the joined 403 reader with the real 410 resolver, not a
simulated gate failure. Test actual unsafe input, no false serving or work,
no lost old claim, a healthy sibling and clean replacement. Prove a valid
large, deep `hostSlots: 2.0` file binds on the first turn under contention.
Keep existing controls. Show a negative control without weakening assertions.

Split the long CLI capacity tests by subject. After child registration on
Linux compare the full original hold including its child across refusal.
Keep a meaningful check on other platforms. Re-run stable contention and
prior-hold cases. Both Nodes on disposable Boat: hosted registration,
`host_settings` including the ignored comparisons, policy user, CLI
`hold_exec::` and `status_at::` plus the corresponding unit tests, fmt
and strict Clippy with `dev-harness`. Report the exact tree, failed runs
and limits. No benchmark for tests alone. Service activation is separate.

### 420 checkpoint (2026-12-21)

`checkpoint/032-r6-02` (`662076ccf4359a1f669cfbc4c3c92521572618f3`)
adds tests only. Outside docs it matches the tested `6ce1ba950d` on
`788bd3d476` exactly. Hosted registration is not enabled. The public
refusal and stop issues in 419 remain open.

On disposable Linux Boat, Node 26.13.0 and 22.19.0 each passed hosted
registration 14/14, host settings 17/17 including ignored comparisons,
policy user 29/29, CLI hold and status integration 53/53 and unit 11/11.
Four contention and refusal tests passed five repeats per Node. The CLI
has no lib target. Its unit run used `--bins` after `--lib` failed.
Rustfmt and strict Clippy with `dev-harness` passed. A sandbox mutation
that defaulted on refusal failed two hosted tests. No macOS claim.
