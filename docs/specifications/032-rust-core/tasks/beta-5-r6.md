# Beta.5 follow-up: R6 (2026-12-21)

Human decision 11468: one bounded fourth wait repair. Investigate and fix native load failures, including concurrent discovery only if supported by measurements. Not a release. Product baseline R5 `ac1358675531`. Read 032 D15, 011 C6/C15, `research/beta-5-validation.md` and the relevant evidence it links. Check the original TypeScript behavior (`squeal--v0.1.812`) first. Explain any difference, including what should be reused. No weakening tests, freshness, host limits, policies or protocols. No live state or install changes. Set `GIT_NO_REPLACE_OBJECTS=1`. Keep heavy work on disposable Boat after reading the notes. Commit locally only. Report evidence before widening ownership. Parent owns CI, remote checks and paired `@hooks` and (for scheduling) `@scheduler`, default 24 × 3, TypeScript `5ccbbc7cc169` against the final candidate.

## 032-348. Wait (repair 4)

Use /worker. Own `rust/crates/squeal-cli/src/status_wait/`, `tests/status_wait/` and `tests/daemon/deadline.rs` in that crate. Start from `research/beta-5-r5-confirmation.md` F4. First prove the missed result with a 70 ms plain Status cost. One pacing owner should allow bounded fresh rechecks when a cut moves, accounting for the complete replacement call, not just a previous refresh. Keep ordinary one-second pacing, initial reads, short waits and promotion. No tight retry loop, extension, stale proof or production test switch. Cover controlled publication before and after the actual deadline, movement during the last read, expensive first refresh, bounded read counts, 9/62 readers and mixed manual work. Add failure diagnostics suitable for macOS CI. Show red/green, affected checks, fmt and Clippy. Report any required test seam outside ownership first.

## 032-349. Hook deadlines and cold registration

Use /worker. Own `squeal-cli/src/hook/`, its dedicated hook tests (not `deadline.rs`) and `squeal-daemon/tests/hook_process/`. Trace both the first PreToolUse overrun (`wt-3` R5 r2) and dev-first startup failure (`50722575094`, `endings/slow.rs:184`), distinguishing outer time from registration. For watchdog repair 3, one budget owner must cover the whole applicable 2 s family including launcher and teardown, not shorten unrelated events or merely drop output. Stop and PostToolBatch already have a reserve. First prove which calls need it. Preserve registration, cancellation and owed news. Check blocked and healthy real endpoints, parallel startup, Stop and recovery. Trace readiness vs parent timeout before changing startup. Send evidence and request specific ownership for daemon-side work. Report separate causes separately. Show red/green, affected checks, fmt and Clippy.

## 032-350. Concurrent historical requests (first repair if proven)

Use /worker. Own `squeal-cli/src/status_at/` and `squeal-cli/tests/status_at/`. Trace `live/regressions.rs:501` against macOS `50722575118`. Distinguish admission, completion, file visibility and selection on both sides. Prove a minimal interleaving with two zero-wait requests then the join. Is the unexpected unknown legitimate? Do not infer a production cause from timing. Repair only a demonstrated defect within this seam, preserving both independent callers, shutdown, no duplicate work and comparison provenance. Test reversed ordering and reused state. No sleeps, weaker expectations, CLI wait or protocol changes. Show red/green, affected checks, fmt and Clippy. Report evidence and request ownership if elsewhere; if unproven, commit findings only to `research/beta-5-r6-history.md`.

### Admission scope after reproduction (2026-12-21)

The Linux reproduction observed `run.now.problem` on each missing request.
The engine refused it before scheduling while the other write was pending.
The join correctly lacked that result. For 032-350, add only the not-ready
error in `squeal-engine/src/assembly/groups.rs` `request_local`, a deterministic
engine regression and `research/beta-5-r6-history.md`. Verify a busy reply
before admission, then success after publication. Check remote wake and
backlog callers. No replay after ambiguous acceptance, no client edits,
no change to any deadline. Keep other errors terminal. The macOS cause
is unconfirmed. This is the first repair to admission, not a wait change.

## 032-351. Broad edits and delivery

Use /researcher. Follow `research/README.md`, topic R6 broad edits. No engine patch until the findings identify the cause and the implementation brief is assigned.

## Early challenge

Use /reviewer for non-verdict analysis of 348 through 350. Check counterexamples against 032 D15 and the TypeScript behavior: late publication vs delayed observation, budget changes that lose registration or votes, a joined request exposing half the work. Send actionable cases immediately, with smallest distinguishing test. No experiments or product edits. Commit only `reviews/beta-5-r6-early.md`. A fresh reviewer will check the candidate.

## 032-352. Cold registration after deadline

Use /researcher. Follow `research/README.md`, topic R6 cold registration. Own only `research/beta-5-r6-start.md`. Separate from scheduler research and 032-349. No product edits or changes to the hook budget.

## Load follow-ups, 2026-12-21

Read `research/beta-5-r6-load.md` and the common instructions above. Two first repairs on separate mechanisms. Neither makes a promise about 3,000 files in five minutes. Parent owns 032-355 and the unchanged paired gates. No new behavior on other runners, public settings, pool widths, protocol, wait or hook deadlines. Verify with affected tests, fmt and Clippy on disposable Boat. Commit locally only. Request ownership changes first.

### 032-353. Fair order

Use /worker. Own `squeal-scheduler/src/capacity/`, its capacity tests and `squeal-daemon/src/registration/drive.rs` and dedicated registration tests if necessary. Read `capacity/NOTES.md`, `research/wave-6-fairness.md` and 011 C10. Prove a **head** waiter loses its place: A holds, B then C denied, B alone sees a no-ask turn, B reoffers before expiry, A releases. B must win before C and A. Distinguish timer-only reconciliation from actual withdrawal. Exercise the real timer path deterministically. Keep bounds: no renewal without demand, no spurious wakes, priority change rejoins, stale owners expire, drop retires, and no release before ack. Test cancellation, no remaining work, repeated turns and grant accounting. Do not copy the report's example using C: C was already last. No engine edits or new host policy. Report red/green and any cost.

### 032-354. Busy Vitest delivery

Use /worker. Own `squeal-engine/src/assembly/drive.rs`, its `run/` implementation, engine `tests/assembly/discovery*` and `tests/assembly/groups/batch*`, `squeal-daemon/tests/service/boundary/post_edit.rs`, and `research/beta-5-r6-busy.md`. Read 011 C4/C15, 013 V7 and `research/beta-5-r5-post-edit.md`. Prove the Backlog delay first. Use existing Vitest listing isolation where safe on edits, not timer-only traffic. Distinguish discovery, a yield allowed by policy, running a test and actual hook delivery. Do not invent a parallel run or cancel an ineligible tier. Keep Batch, owned, remote and non-Vitest semantics. Cover Edit and Turn behavior, repeated changes, stale keys, cuts, cancellation, hold, errors, shutdown, no leak and exactly-once owed news. Check the original flight retains its own session through ack. Compare same-host before/after latency, daemon and children CPU, peak RSS/PSS and instance counts on Boat with a real Vitest backlog and a leaf edit, plus quiet and repeated controls. No benchmark. If a separate scheduler change is required, send evidence before widening. No unmeasured extra process.

### Early challenge: load

Use /reviewer, non-verdict only. Own `reviews/beta-5-r6-load-early.md`. Challenge the 353 and 354 plans against 032 D15. Check for an inactive head stalling real peers, stale receipt or result after re-key, invalidation of the wrong host, yield versus cancellation, overlapping demand and unaccounted instances. Send the smallest actionable counterexamples and tests early. Read only, no experiments. Final review remains independent.

### Load challenge disposition (2026-12-21)

353: `capacity.rs:190` tests immediate withdrawal. A turn interrupted
before planning is not a planner finding no demand. Preserve the existing
withdrawal test, the original expiry, and no retry wake on an interruption.

354: the engine does not call `Scheduler::step` while a flight is active.
Discovery alone cannot invoke 011 C4 step 5's backlog cancellation. After
testing discovery separately, allow a second commit in scheduler
`src/runs.rs` and its runs tests. Use the existing cancellation rules and
accounting on the exact local Vitest Backlog run after re-key. No new tier,
general yield, timeout or unrelated lane change. Test held and ended files,
a stale run id, unrelated edits and repeat calls. Confirm quiet starts once,
unfinished files requeue and leases stay charged until ack. No `quiet.rs`.

Also allow engine `assembly/run.rs` for proof. The detached original host
must prove its own environment, even on partial cancellation. Route file
progress to the original run and keep terminal and cancellation receipts
through ack. A clean listing cannot pay news for a stale completion.
Report any need to change the cancellation reason path first.

### 032-356. First registration after late Ready (repair 1)

Use /worker. Read `research/beta-5-r6-start.md`, 011 C8/C9 and the hook contracts. Own `squeal-cli/src/hook/provider.rs`, `squeal-daemon/src/invocation/plan.rs` and focused tests there or under `squeal-cli/tests/daemon/`. No other owners' files. Start with a deterministic red shipping CLI test, not a product delay switch. Fresh worktree, SessionStart misses Ready, no prompt, actual PreToolUse(Edit), immediate failing write, PostToolBatch. Require a real run and exactly one delivery. Compare stable. Check whether an eligible missing root can safely use existing preflight before an edit, without opening a consumer. Registration must actually watch before the write. Check contract first. Keep identity, stop, settings and vote guards. Test half-open, noninteractive and interactive prompt, repeated and concurrent calls, prior results, held/ordinary stop, conflict and negative vote. Report what happens without a pre-hook or if Ready comes later still. No budget, protocol, baseline or policy change, synthetic edit or blanket replay. Request scope if needed. Show red/green, fmt, Clippy and shipping control on Boat. Parent owns `@hooks`.

### Early challenge: first registration

Use /reviewer, non-verdict only. Own `reviews/beta-5-r6-start-early.md`. Challenge the 356 plan against stable, 032 D15, stop policy and the Before contract. Check for unrequested starts, a kill between open and registration, immediate mutation before the watch is armed, missing pre-hook, stale lifecycle and settings conflict. Send smallest counterexamples and checks early. No experiments or product edits. Final review remains independent.

### First registration challenge disposition (2026-12-21)

Do not start validation from Before. Its no-engine path skips ensure
(`service/hooks/drive/before/NOTES.md`, 032-194). Keep the pre-edit hook
in the regression, but fix the eligible SessionStart path instead. A
`Register` reply identifies the engine, not a live watch: the owner
bootstraps asynchronously. Require a real edit and resulting run. Keep
registration data out of launch arguments and the daemon environment
(`launch/NOTES.md`). Request a decision before widening the design.

Prompt-only recovery does not cover the demonstrated loss. Stable
`src/harness/shared/prompt.ts` does nothing for an unregistered,
noninteractive prompt. Do not start a root from that event. A first
observation is stronger than registration, but check whether a write can
still be folded into initial inventory. Keep the positive regression
on the worker branch until green, not ignored or inverted. Record
controls and alternatives in `research/beta-5-r6-start-repair.md`.
A continuation beyond SessionStart needs a design decision. No new
process, persisted settings, launch handoff or protocol change approved.

### 032-355. Does the CPU policy still apply with remotes?

Scope question 14001, 2026-12-21. Recommendation, not approval: keep
the threshold on **the machine executing the work**. [021 D18](../../021-remote-store-and-execution/spec.md#d18-a-cpu-budget-for-background-runs)
was amended on December 7 (021-46) and December 12 (011-499). At
`squeal--v0.1.812`, `src/core/scheduler/tiers.ts`,
`runner-host/remote/admission.ts` and `runner-host/remote/lane.ts` skip
local permits for remote work, enforce the destination's pool and acquire
local permits before fallback. Rust's `squeal-remote/src/lane/submit.rs`
already asks the remote. Do not introduce a local gate in front of it.

Protect shared hosts by default. Keep `capacity.backgroundShare`
configurable. The [quiet VM experiment](../../021-remote-store-and-execution/research/cpu-ceiling-measured.md)
found a 5.7% slower drain with 0.75 than with 1.0, with no CPU saving.
That supports allowing a dedicated runner to use 1.0, not changing all
machines' defaults. Do not infer that every leased guest is dedicated.

Test local saturation with an idle destination and the reverse. Check
that remote work consumes no local test permit, local fallback pays once,
`not-run` never falls back, priority work stays outside the background
ceiling and a waiting background job can still progress. R5 provider
success did not exercise these saturation cases. No settings change or
benchmark exemption requested.

### 032-354. Cancellation signal scope

Listing alone did not cut the running tier. In the new local Vitest
policy path, keep the scheduler's actual reason (`backlog` or
`supersession`). Stable `src/core/scheduler/yields.ts` aborts the tier's
signal, not the stop controller. Allow a separate internal mapping in
`squeal-wire/src/runner/run.rs`, its client session tests and necessary
exhaustive matches in daemon `tests/kit/tree.rs` and engine
`tests/assembly/cancel.rs`. No new protocol or kit input. Check signal,
reason, terminal and receipt ordering. Do not change unrelated cuts,
StepDown, Stop or remote routing. Record which build was measured.

### Approved scope (D16, 2026-12-21)

Decisions 14950 and 15151 supersede the scope holds above, not the repair or verification gates. See D16. For 356, keep the red test and propose the smallest internal daemon handoff in the repair note. Check privacy, bounded pending data and work, concurrent joiners, obsolete settings, held stop, shutdown, expiry and same-incarnation authority. No helper, prompt workaround or registration data on disk. Send the proposed sequence and file ownership before implementing; stop and report if unsafe. Internal startup IPC only. Preserve all frozen surfaces and existing deadlines. For 355, get the exact host and routing contracts before assigning the port. Parent owns `@hooks`, `@scheduler`, candidate gates and live-provider verification.

### 032-357 and 032-358. Execution host design

Use /researcher. Follow `research/README.md` topic R6 local host capacity (357) or R6 remote admission (358) respectively. No implementation here. Keep findings separate.

### Early challenge: startup handoff

Use /reviewer, non-verdict only. Own `reviews/beta-5-r6-handoff-early.md`. Read D16, `research/beta-5-r6-start.md` and `reviews/beta-5-r6-start-early.md`. Challenge the actual startup boundary: when can the same Starting clone accept a validation intent without weakening the lifecycle? Check multiple roots, replay and identity, superseding stop or settings changes, partial transfer, delayed bind, untrusted or oversized input, expiry, shutdown, cleanup and old peers. Send the smallest disqualifying cases and tests promptly. No experiments or product edits; final review remains independent.

### 032-356. Handoff disposition after the red controls

Use the bound socket only. Grant `squeal-daemon` startup code in
`launch/mod.rs`, `socket/{mod,desk,client,message*,intake}` and
`service/{mod,preflight,intake}`, CLI `hook/provider.rs` and focused tests.
Keep healthy cold SessionStart on its normal path. Only near expiry, if
still Starting, submit one intent on the validated incarnation. Confirmed
nonacceptance across Ready may resume that same owner. No replay on loss.
Serialize intake, Ready and shutdown. Up to 16 entries, 1 MiB aggregate,
30 s from acceptance without renewal and one drain worker. Coalesce equal
settings. Invalidate conflicting intents. Check fresh authority at actual
registration. Keep consumer and vote state untouched. Follow C1 to C6 in
[the challenge](../reviews/beta-5-r6-handoff-early.md).

Use a Rust test-only post-bind barrier and repeat the original launcher
experiment: delay about 2.6 s, edit at 11 s, immediate write after Before,
no readiness wait. Keep the separate pre-bind and watch-only losses from
`9afcfb8263` as evidence. Neither becomes a passing or ignored regression.
Do not claim first observation universally proves baseline capture.

### 032-362. Ordinary stop and first edit

Use /researcher. Follow `research/README.md`, R6 first edit after ordinary stop. Resolve the difference between the warm 352 stop control and the cold 356 control against the tagged implementation and contract. No repair here.

### 032-356. Check authority at the effect, not after it

Parent review of `fa9e502aae`, not a verdict. The absence check precedes
Preflight. A normal Register with equal settings can win before the intent
calls Register, which then returns the winner's id. A later stop check that
fails can retire that winner. A post-check also cannot prevent a start
under a stop, or undo it reliably on timeout. Hold integration. Allow a
narrow intent-only reservation in `service/registry.rs` and its `history.rs`.
Compare the preflight binding, never reuse or replace another registration,
and check fresh stop, settings and expiry under the reservation before
starting. Do not hold the map lock over I/O. Test the competing registration,
stop and expiry between permission and effect. Check legacy migration.
Bound the entire retained intent payload including the hook, not just paths
and environment. Test a combined payload over the aggregate limit.

### 032-366. Changes while stopped (decision 16784)

Use /worker. Tests only. Read 011 C4/C9, 032 D15/D16 and
[032-362](../research/beta-5-r6-stop.md). Own `squeal-cli/tests/daemon/restart.rs`
and its module declaration. Start with `daemon/mod.rs`'s isolated Repo and
seed. Use the shipping CLI, default lookup-only and a healthy registration.
After an ordinary stop change an input, then use hooks, never a named wait,
retry or explicit run to trigger the result. Prove the affected failure is
stored and delivered once, with zero previous results and with a prior pass.
An unrelated uncached test must stay idle. Keep a first-scan negative,
`stop --until-start` negative and `lookup-then-run-missing` positive control.
Verify actual persisted state, not just a successful hook. No late-Ready
fixture, sleeps in place of readiness, or edits to 356. Show a discriminating
negative control, both Node orders, fmt, Clippy and cleanup. Report a product
mismatch before changing scope. No stable implementation change.

### 366 scope after the held-stop finding

Keep the restart tests. In a separate local commit, preserve failing no-spawn
and status-remedy controls for held and unchanged ordinary stops. Grant
`research/beta-5-r6-stop-launch.md` for reproduction details. No 366 product
change. Hold these failures for the repair, not an ignored test or a waiver.

### 032-367 and 032-368. Routing and lifecycle checks

Use /researcher. Follow `research/README.md` topic R6 routed width (367)
or R6 stopped launch (368). These are separate questions. No repair here.

### 032-369. Stop during first registration (first repair, CLI stop)

Use /worker. Read 011 C9, 032 D15/D16 and the [356 report](../research/beta-5-r6-start-repair.md).
`stop` hit its own `starting` row and returned invalid data without recording
the stop. Own `squeal-cli/src/lifecycle/native.rs`, focused stop tests,
`tests/startup/first_edit.rs` for the concurrent control, and a narrow
shared parser extraction in `squeal-daemon/src/launch/mod.rs` with tests.
Keep non-stop callers strict. Restore the original concurrent test at
`c8e2d409b1` alongside both current stop controls. Add deterministic cuts.
Prove before fixing. Validate the entire inventory, including malformed
and duplicate rows. Distinguish Starting from Absent. Keep original
owner, deadline, exact id, failed fence and no resend after unknown
outcome. Do not stop a sibling or a successor. Check the other order too:
Stats absent, start races mark installation. Report gaps before widening.
No hook, writer, watchdog or validation changes. Boat only, isolate state,
run affected cases with both Node versions, fmt and Clippy. Parent checks
`@hooks`. No weakening the schedule or increasing limits.

### 032-370. Loaded startup

Use /researcher. Follow `research/README.md` topic R6 loaded handoff.
Measure only. No fourth hook watchdog repair is authorized.

### 369 scope after tracing the absent row

Allow tests only in `squeal-daemon/tests/service/intent.rs` at the two
existing cuts. Contrast a stop mark before the last check with one written
after the intent starts following an Absent observation (011 C9, 011-20).
Do not issue a second blind stop: that can retire a successor. No edit to
`stop.rs`. Keep checkout retirement strict.

### 032-373. Stale advice after stop (decision 18549)

Use /worker. Read 011 C9, 032 D15, [368 D4](../research/beta-5-r6-stop-authority.md)
and [366](../research/beta-5-r6-stop-launch.md). Own `squeal-status/src/notice.rs`,
its directory and focused status tests. For the shipping CLI regression own
only a `mod advice;` line in `squeal-cli/tests/daemon/restart.rs` and new
`restart/advice.rs`. Extract the held-status case with live sibling from
`git show 58c2270ad9:rust/crates/squeal-cli/tests/daemon/restart/launch.rs`.
Separate the synthetic session and cwd fields onto different lines. Do not
include the two spawn cases. Confirm red before repair.

Keep the description of changes. For a held stop name only explicit start,
for ordinary stop require a hook observing an edit or explicit start.
Check starting precedence, no mark, legacy and unavailable reads, a live
sibling, custom command, status, code and lint. Do not change JSON, exit
status, hook or launch behavior. Keep the existing read budget and release
the snapshot before Git. Report other necessary ownership or parity gate
conflicts first. Both Nodes, affected Rust tests, fmt and Clippy on Boat.

### 032-374. Stopped process cost

Use /researcher. Follow `research/README.md` topic R6 stopped process cost.
Do not change stop policy or implement a repair.

### 032-369. Deferred work is not an ordinary concurrent hook

After the Starting fix, a held stop still reported success with an active
root once in 48 attempts. An accepted startup intent can outlive its hook.
Cover the gap from the Ready transition through preflight and history drain.
Do not treat a queued intent as a real registration, suppress a concurrent
hook, adopt a successor or send a second stop. Keep the existing owner and
deadline. Before widening Stats, account for strict readers that reject
an own Starting row. Keep the concurrent control and deterministic cuts.

## Early challenge: stop evidence and history-only delivery

Use /reviewer, source only, non-verdict. Own `reviews/beta-5-r6-stop-early.md`.
Read 366, 368, 374, 377 and [379](../research/beta-5-r6-stop-warning.md),
011 C9, 032 D3/D15/D16 and 0.1.357 B1. Can an existing fact end told-start
grace after an active root stopped, without a new heartbeat writer?
Challenge ledger `registered_at`, an intervening stop timestamp, and the
alternative of publishing TS heartbeat fields. Check mixed readers, failed
start, stale stop, replacement, clock ties, history-only and siblings. Name
the smallest distinguishing tests. Do not equate root identity with liveness.

For both cold-owner options in 368 (decision pending), challenge JS history
access without engine registration: explicit settings, generation pins,
acceptance, lost vote, unbind, active client at stop, OpenCode recovery and
owed news after process exit. Distinguish private control vs runner protocol.
Send actionable constraints early. No build, product, test, settings, live
state, provider or CI operations. No verdict or approval. Commit only the
report locally. Final reviewer stays independent.

## Stopped hooks: decision 20370

Option B supersedes the pending choice above. Read 011 C9, 032 D3/D15,
366, 368, 374, 377 and 379. A history-only clone is allowed. Silence is
not a solution. No evidence of validation from ledger identity, a stop
timestamp or history. Keep genuine starting grace. Report gaps separately.
Use committed `plugins/claude-code/dist` and canonical `SQUEAL_NODE` with
matching PATH for 26.13.0 and 22.19.0 on Boat. Show red/green, affected
checks, fmt and strict Clippy with `squeal-daemon/dev-harness` as needed.
Send ownership and interface first. Parent runs paired `@hooks`.

### 032-383. One idle period

Use /worker. Repair daemon `service/supervise.rs` and
`service/registry/history.rs`, focused daemon tests and a dedicated CLI
`tests/daemon/restart/` lifetime module (plus its declaration). See
`58c2270ad9` for the two cold cases, not its obsolete no-process assertion.
369 owns `service/{mod,intake,registry}.rs`. Ask before crossing. Start at
`take_idle` then `candidates`. Count idle time once when the last History
expires, not after startup, a replacement or active retirement. Distinguish
real use from inspection. Keep pending starts, changes, sibling engines,
claims, in-flight votes, drains and failed fences safe.

Prove boundaries with injected clocks, concurrent reuse and multiple roots.
Measure actual release CLI exit without socket polling. Show no validation
for a held stop and an unchanged ordinary stop. Leave news owed, expire,
respawn and accept once. Check unaccepted and accepted writes separately.
No change to the warning projection or JS paths.

### 032-384. Rust binding and private JS history route

Use /worker. Own CLI `hook/{bind,provider}.rs`, the `restart/bind.rs`
controls from `c5b9ff50bb` (plus module declaration), daemon private
`socket/`, `service/{preflight.rs,hooks.rs,hooks/}` and dedicated tests.
Send proposed file list, pins, phase and wire shape for agreement with
385 before product edits. No changes to D3, shell semantics, `Register`
globally, 369 or 383 files, or shims. Use the Ready owner's real stop
and legacy authority with literal settings before an eligible registration.
Do not export the environment in pins or require a synthetic session.
While stopped, supply an exact non-engine binding. Admit JS open, prepare,
vote and cleanup against the right generation, epoch, server and root,
without shell stamps or a vote in bind. No fallback from stale engine pins.

Test held, unchanged, changed and no stop, sibling, stale pins, replacement,
conflict, refused or unknown outcomes, real edits without a later hook,
and no validation resources. Keep 366's discrimination, not a null-only
expectation. Hold integration for 385.

### 032-385. Installed JS clients

Use /worker. Own `rust/shims/{client,pi,opencode}/`, their focused tests,
CLI `src/update/harness.rs` installed resolvers and dedicated installed-entry
tests. Send design and exact files before edits. Agree pins and private
wire with 384 via parent. Begin with recovery tests independent of wire.
Do not edit Rust daemon, bind or bundles. Keep budgets, process identity,
consumer generation, pins and host-acceptance votes. Re-resolve at a safe
boundary, never replay after unknown acceptance. No permanent empty plugin
on a stopped load. No validation launch just to end a session.

Exercise actual installed entries with 384 on both Nodes: held and unchanged
stop, prompt after ordinary edit, explicit start, session already open,
new session, sibling, idle respawn, same-generation recovery, conflicting
generation, lost connection, refused output and end. Check stopped header,
owed failure once after acceptance, durable cleanup, no validation or
stale vote. Arrange joint test base with parent before integration.

### 369 and 383–385 dispositions

- 369: keep the original owner while waiting on Starting or a pending
  intent, not just after Unregister. Never target a replacement clone.
  A panicking intake must also settle the remaining queued ids.
- Apply [the early challenge](../reviews/beta-5-r6-stop-early.md), not a
  verdict. 383: close the last idle history under registry exclusion after
  its fence. Keep in-flight use and pending starts safe. Prior tests which
  rebind after expiry need a live sibling. Preserve their assertions.
- 384/385: phase-aware private bind, Ready preflight and reservation,
  history epoch from the existing authority. No environment export. Use
  a separate JS history prepare and a pinned JS open for either target, no fallback on
  stale engine pins. End by exact generation, no validation launch. Resolve
  again on safe boundaries even if the previous server is alive. Never
  retry a vote or an ambiguously sent request. Verify turn closure and
  owed reports, without speculative long waits keeping history alive.

## 032-393. Stop notice at registration

Use /worker. Repair 379 under 032 D15 decision 22294. Read [387](../research/beta-5-r6-start-evidence.md)
and [the early challenge](../reviews/beta-5-r6-stop-early.md). The human
chose stable registration, **not** first publication. Write one bounded
private `dev.` meta timestamp per worktree inside `Journal::start`'s engine
registration transaction. Sample there, not the earlier caller `at`. Neither
`registered_at` nor the stop mark proves this event. Read with history in
the same snapshot, outside stop-policy comparisons. Use only in
`with_told_start`. No new heartbeat, JSON field, schema or protocol change.

Own daemon `journal/mod.rs`, a ledger helper, `hook_presence/`, the minimal
presence, text and hook header plumbing and focused tests. Add a dedicated
CLI startup test and its module declaration. Leave 383–385, service,
registration, JS and bundles alone. Send design and exact files first.
Prove rollback vs failure after commit before publication, earlier, equal,
malformed and sibling evidence, history-only, genuine live start and unchanged
eligibility. Reproduce 379 on both Nodes: no intervening hook, both stop
kinds, same session inside grace, owed failure, acceptance once. Show red
then green, fmt and strict Clippy. Common R6 rules and parent `@hooks` apply.

## 032-394. Interrupted keyed validation across stop

Use /worker. Repair the lost work in 392 independently of the waiter.
Read 011 C4/C9, 032 D3/D15, [390](../research/beta-5-r6-idle-wake.md)
and decision 16784. At `e02f4f0e07`, `stop --until-start` during a slow
failing edit left `pending=NULL`, the same key and no result. After `start`
the file never ran. Stable kept it queued. First trace `registration/drive/claims.rs`
`clear`, journal and startup inventory. Send design and exact files before
product edits. Own daemon claims, focused results and engine assembly
startup helpers, dedicated tests and a CLI daemon test module. Ask before
crossing. Leave 381 registration wiring, 393 journal registration, 384–385,
waiters, status waits and bundles alone.

Prove red then green without a waiter through the shipping CLI, both Nodes,
ordinary and held stop. Preserve genuinely pending keyed work through stop,
then run once after explicit start under lookup-only. No validation while
stopped or unrelated misses. Distinguish queued, running, completed, blocked,
removed, changed and unkeyed files, foreign or stale claims, sibling worktrees,
late writes and failed fences. No blanket requeue, false freshness or replay.
Show durable rows, outcomes, fmt and strict Clippy. Parent compares `@hooks`
and `@scheduler`.

## 032-395. Early challenge: interrupted work and idle delivery

Use /reviewer, source only. No verdict. Commit only `reviews/beta-5-r6-handover-early.md`.
Challenge 394 and the boundary with 392 against 011 C4/C9, 032 D3/D15,
stable 0.1.812 and [390](../research/beta-5-r6-idle-wake.md). Start with
`claims::clear`, retirement, journal recovery and baseline selection. Find
the smallest lost work or duplicate at cancellation, crash, late publication,
key change, one-shot or mixed TS ownership. Separately test the design for
an armed waiter outliving an engine without keeping a stopped clone alive:
where can its generation, key, deadline or unaccepted vote be lost? Name
owners, controls and parity class. Send actionable cases early. No tests,
product edits or benchmark. A fresh reviewer handles the candidate.

## 032-396. A truly dormant remote fixture

Use /worker. Tests only. Own `squeal-cli/tests/daemon/remote.rs`. Read
026 D14.3–4 and 391. `start()` rewrites tracked runner config after `seed`.
That owes a wake (16/16 on Boat); line 73 races SSH. Commit the fixture's
intended config before starting the dormant case. Preserve the 1,500 ms
Stop bound, successful silent output and no SSH. Prove the clean root
really stays dormant beyond Stop, then wakes after an edit. Add a paired
control for the dirty-at-start wake without prompting. Keep automatic
failure delivery coverage. No product, timeout or policy change. If a
shared fixture helper is needed, request the exact crossing first.

Run the focused CLI remote cases on both Nodes, repeat the dormant case,
report times and controls, fmt and strict Clippy. For the parent's 383
integration check also run `daemon::restart::lifetime` on both Nodes in
the same disposable Linux sandbox. Report failures, don't edit that test.
No benchmark for test-only changes. Parent still owns integrated `@hooks`.

### Handover dispositions (392, 394, 395)

- 394 also owns `journal/mod.rs` startup snapshot, restore and retirement
  only, and `inventory/capture.rs`. Preserve pending continuously across
  inventory publication. No requeue of an accepted result awaiting ack.
  Keep cleanup and fences on failure. Do not lose work through a dormant or
  tentative baseline. Prove a miss at a changed key independently of the
  old waiter, which must trim. Do not charge all inherited work as edits.
- 397 follows 394 on the same files. Eager queue persistence through kill,
  mid-life cancellation and recovery of dead claims belong to 397.
  Priority and promotion inheritance follow in 417, not waived. Compare 011 C4, 011-491 and TS `scheduler/handover.ts`.
- W1–W3 in [395](../reviews/beta-5-r6-handover-early.md) apply to 398 and
  the subsequent JS work. The original host waiter may outlive a stopped
  daemon within its original budget. Waiting is not a reason to run one.
  Bind votes and outputs to their original owner and exact turn. No retry
  on ambiguous acceptance. Polling a History slot to stay alive is not idle.

## 032-398. Claude waiter continuation

Use /worker. Repair the shipping idle waiter, **not** `status_wait` or
hook watchdogs. Read 390, 392, 395, 032 D15, decision 20370 and daemon
`service/hooks/drive/idle/NOTES.md`. Begin with a red CLI regression for
the waiter exiting when the engine stops, independent of 394's missing
result. Own dedicated waiter tests, daemon `invocation/native/` wait
routing and CLI `hook/provider.rs` Wait branch only. Send design and exact
files before product edits. Wait for agreement on safe reselection and any
new seam. Do not touch bind, JS, registration, store or private wire yet.

Keep the original waiter lock and news deadline. No repeated Prepare,
Poll or vote on loss. Distinguish confirmed quiet observations from
uncertainty. Keep generation and policy checks. Prove no stranded waiter
on a new prompt and no old-turn delivery. Test cancellation, timeout,
no start, real 60 s history expiry, sibling and replacement. Coordinate
joined proof with 394 and 393 for both stop kinds and both orders around
EndTurn, rekey, lost and rejected output and exactly one wake without a
prompt. Both Nodes, fmt, strict Clippy, parent `@hooks`. No JS parity claim.

### Withdrawal before Inventory (394, 398, 401)

A revision can clear the stored key even before Inventory starts. Do not
narrow that withdrawal without proof. For 394, a positively owed interrupted
file may retain queue intent at NULL, never a current key, a running claim
or an inherited promotion. Recheck eligibility and trusted hits at the new
key. Preserve a genuine miss through publication. This does not by itself
save the idle waiter or survive every crash. See 401 before joining.

### 398 continuation constraints

At a confirmed Pending boundary, check the route before sending another
Poll. Proven retirement before sending is not a lost reply. EOF after a
send followed by replacement does not prove a Trim or Seen did not commit.
No retry on ambiguous loss. Keep the same generation and deadline when a
new prompt overtakes the old waiter. Release any still-live checkout with
an exact cancellation before a new admission. Preserve the final 2 s for
Seen. Quiet hints alone must never launch a process. A real decision needs
guarded admission. Do not wait for all files to have a key: one permanently
unkeyed file could hide unrelated news. See 401. The new CLI and native
Wait modules may use an additive Wait-only seam in `invocation/exchange.rs`.

## 032-404. Keep validation intent through withdrawal

Use /worker. Repair only `squeal-daemon/src/results/inventory.rs` and
focused tests. Read [401](../research/beta-5-r6-withdrawal.md) F1–3, F7,
[395](../reviews/beta-5-r6-handover-early.md), 011-491 and 032 D3/D15.
Prove lost queued and running intent first. In `KEYS`, withdraw the key,
retain the predecessor revision and convert real demand to queued as in
stable. Never create demand from an idle or malformed row. A repeated
withdrawal of `(NULL,queued)` alone must not count as a change or trigger
peer work. Keep indexed scopes. No changes to 394's handover, Inventory
capture, journal, hook reads, markers or schema.

Test full, narrow and peer withdrawals, a repeat and rollback, sibling
isolation, unchanged history, unknown/stale classifications, late results,
no claim, sharing, promotion or currency at NULL. Check one-shot and stable
readers. Report any conflict before widening. Verify on Boat with both
Nodes, fmt and strict Clippy. Parent owns `@hooks` and `@scheduler` and
joined controls across restart. This is not a waiter fix.

## 032-405. Challenge idle scope at withdrawal

Use /reviewer. Early source challenge only, not a verdict. Commit only
`reviews/beta-5-r6-withdrawal-early.md`. Read 395, 401, 394/398/404 above,
032 D3/D15, 011 C9 and stable turn and handover code. Trace the actual
live `hook_read` guard and history-only and absent paths. Can a transient
NULL cause a committed trim or lost EndTurn? Distinguish late results,
landed untold news, one-shot, peer, tentative and partial Inventory.
Challenge 401 A/B with a mixed-version takeover at the same revision:
TS does not clear private markers. Can a single guarded observation defer
a trim without a new marker? Find the smallest safe alternative and its
limits. Never let a withdrawn K authorize work or wake, or revive K after
witnessed K2. Give discriminating tests, a D3 classification and exact
ownership seams. Send actionable findings early. No tests, installs,
product edits or live access.

### 398 r1 and 408 disposition

Do not infer departure from a startup intent masking a live engine or
from a missing socket during a transition. A busy Stats preflight did not
send a Poll. Keep the token, cancellation and original deadline on that
path. Prove retirement, generation, policy and the timeout touch. Require
B2's first notice and a truly silent loser. Separate Cancel and Poll in
the race diagnostics. No lock retry. Keep 398 out of integration for now.

[408](../research/beta-5-r6-poll-refusal.md) identifies 15 sites, not a
runtime diagnosis. Refusal codes, unchanged rows and later owner death are
not proof of no effect. Do not retry on ambiguous loss or extend the
meaning of Cancel yet. No waiver for lost idle delivery after a stop.

## 032-411. Challenge a quiet wait across retirement

Use /reviewer. Early source challenge only. Read 398 at `bb3bf9c8e7`, 408,
395 W1–3, 032 D3/D15 and 011 C9. Compare the released-id set in 408 with
two narrower alternatives: (a) no live admission while a durable read
proves there is no idle scope and timeout is not due, (b) an opt-in private
single observation with explicit **released, no effect** before an effect
can start, or a confirmed quiet result after a guarded Trim. No token
parked on a delay. Keep exact authority for a Wake, vote and timeout.

Find the smallest counterexample at prompt advance, stop during projection,
retirement before admission, or a late writer ticket. Check same-process
replacement, admission and Poll, cancellation, lost reply, policy, budget,
old clients, JS and owner-side exclusion. Which can cover 398's three races
without relaxing the refusal rule? Give seams and discriminating tests.
Commit only `reviews/beta-5-r6-wait-proof-early.md`. Send actionable cases
early. No experiments, installs, product edits, live access or verdict.

## 032-413. Challenge the durable plan boundary

Use /reviewer. Early source challenge only. Read [407](../research/beta-5-r6-unplanned.md),
395, 401, 404, 394 worker `077334821d` and 011 C4, 032 D3/D15. Stable
commits queue intent with each edit. Rust can lose a recorded edit before
planning, even after 404. Challenge 407's proposed private planned-through
revision plus atomic inventory and queue writes. Start with Rust, then TS
without pending work, then Rust again. Can a stale marker cause unrelated
work or suppress a real edit? Compare a root-scoped outstanding edit record
written only by Rust and consumed with the plan. Check same revision, peer,
pruning, changed-back paths, dormant or tentative publish, no first baseline,
late ack, catch-up priority and newly discovered reach. Keep the Fresh
revision guard. Identify smallest safe ownership boundaries for 397 and
pre-planning recovery, test cuts and decisions still needed. Commit only
`reviews/beta-5-r6-planned-early.md`. No experiments, product edits, installs,
live access or verdict. Send actionable cases early.

### 411 disposition

Do not extend Cancel: retirement destroys its target before drain even
with a sibling. Use A to avoid needless admissions in 398's client follow-up
and B for scoped observations. [411](../reviews/beta-5-r6-wait-proof-early.md)
sets the negative controls. A guarded Trim confirmed complete is an effect,
not an inferred release. Do not recover after an ambiguous send, missing
reply, ticket loss or generic refusal. No change to old clients or JS.

## 032-414. One registered Claude idle observation

Use /worker. Own the opt-in owner and private codec for 411 B, not the
398 client. Read 395 W1–3, 408, 411 and the idle driver NOTES. Start in
`squeal-daemon/src/service/hooks/native.rs`, `socket/native/` and a dedicated
idle helper. Send design and exact files before product edits. No public
surface, store, runner protocol, registry lifecycle, JS or existing control
changes. Ask for each crossing. Do not solve 406 here.

Require exact route, original generation, turn, settings, policy and budget.
Maintain live exclusion, no token on a delay. Prove a pre-effect release
before any reservation or writer acceptance. Confirm quiet after a guarded
Trim only on known settlement. Wake stays owner-bound through the vote;
timeout has one Seen, never late news. Leave ambiguous outcomes terminal.
Test deterministic retirement, projection movement, late effects, competing
waits, generation and policy, malformed and legacy frames and cancellation.
Both Nodes, focused daemon and codec checks, fmt, strict Clippy. Parent
owns client join and `@hooks`. No activation from the CLI in this row.

### 406 and 413: two distinct losses

- 415: [406](../research/beta-5-r6-idle-cut.md) demonstrated loss of an
  owed wake with a valid configuration. Do not waive this as next-prompt
  delivery. The immediate re-arm is a probe, not the installed OpenCode
  client's 1 s re-arm. F2 explicitly identifies both base Node pairings
  and Node 26 primary for the 404 overlay. History rows were injected.
  Preserve controls for keys that actually move and for untold news with
  no pending mark. No change to eligibility, status, claims or freshness.
- 416: [407](../research/beta-5-r6-unplanned.md) proved a stop after a
  Revision commit loses the edit. Do not infer demand from a private
  scalar watermark. [413](../reviews/beta-5-r6-planned-early.md) shows
  why TS registration and refinement alone do not prove execution. No
  replay of TS-only changes. Keep `test_file_keys.revision` at the
  published inventory revision. Do not relax Fresh. Queue persistence
  comes first: an Inventory captured before planning cannot alone prove
  the plan durable. No new private encoding approved yet.

### 414 design constraints

Use one opt-in live Claude observation. Pin policy from the **first**
request, using the existing slow digest bytes. Match the exact engine and
turn. Distinguish a proven same-generation turn advance before effects from
a changed generation or policy. Do not retry on a generic Conflict, Busy
or disconnect. The distinction must survive retirement before entry, but
never convert a failed check after a write or offer into a release. Cover
the cut between parking and checking out a token and a held report. Leave
no successor on delay. The later client join skips needless admissions
while no scope exists before timeout. No History or JS changes here.

## 032-415. Keep a notification for matching inputs

Use /worker. Repair 406 under decision 26902, 011 C5 and 032 D3/D15.
Read [405](../reviews/beta-5-r6-withdrawal-early.md), 406 and its probe.
Start at `results/inventory.rs` withdrawal and trace publication through
`hook_read` and `stop_facts/files.rs`. Send the evidence lifetime, exact
files and split before product edits. Own a dedicated withdrawal helper,
focused tests and agreed call sites only. No schema, key format, TS, JS,
wire, receipt or waiter changes. Coordinate journal changes with 397 and
leave 414's single observation alone. Ask before crossing.

Prove the live wait and both turn ends red then green. Include untold
news without pending work. Do not mistake every missing key for temporary
withdrawal. Test full, narrow and peer invalidation, mixed files, genuine
unkeyable and removed files, key change then return, late results, stops,
crash, history, takeover and one-shot writes. Require a guarded observation,
not just a timestamp. No early wake, stale claim, wildcard, retry after
uncertain effects or deadline change. Use deterministic cuts, both Nodes,
fmt and strict Clippy. Parent compares `@hooks` and `@scheduler`.

### 415 evidence and hold (2026-12-21)

`1422226416` and `61701ad2c1` on `a168dab6ca` are separate from the
integration branch. Five live cases failed without the hook change. The
metadata-only conflict test also failed without revalidation. Both Node
orders passed all 12 live idle tests on disposable Boat. Hooks passed 132,
focused daemon tests 116 with 28 ignored. Rustfmt and strict Clippy passed.

Do not treat this as proof of the 397 join. Two cases set `pending` to
`queued` by hand. Replace those writes with assertions on real durable
work, including an old result during withdrawal. The test hold also
pauses polls that could produce Results. Exercise a narrow withdrawal
beside another current file, History after stop and crash, and stable
registration changes and one-shot writes. Store and hook tests alone do
not prove these live paths. A prior key can retain scope, never wake.

At 20,000 files on Linux Boat the median full withdrawal rose from 75 to
183 ms. Clearing added 15 ms. Reading the evidence took 21 ms twice per
observation in the gap and about 0.2 ms outside it. The records used
2.39 MB. Check end-to-end costs and a harmless publication during a
pending observation before accepting the guard. No activation or release.

## 032-416. Recover only recorded unfinished edits (after 397)

Use /worker. Repair [407](../research/beta-5-r6-unplanned.md) under
26902 and 16784. Read [413](../reviews/beta-5-r6-planned-early.md), 011 C4
and 032 D3/D15. Start at `ledger/revision.rs`, the journal snapshot and
397's durable plan. Send lifetime, exact files and tests first. No scalar
watermark, TS changes, schema changes or independent second planner.

Tie unfinished work to the specific Rust edits and root lifetime. Preserve
revision boundaries and priority. Consume it only with a proven disposition.
Cover death on either side of each commit, repeated restart, new affected
tests, dormant publication, rollback, removal and recreation. With an
intervening stable run, recheck an affected miss even if that might repeat
work. Prove trusted hits, ordinary pending work, stable-only edits and
unrelated misses stay distinct. Keep stop eligibility and Fresh unchanged.
Both Nodes, focused daemon and engine checks, fmt and strict Clippy.
Parent compares `@hooks` and `@scheduler`.

## 032-397. Persist planned work before execution

Use /worker. Read 394's [evidence](../research/beta-5-validation.md),
395 R1–4, 413 F4–5, 011 C4 and 032 D3/D15. Own the planned side, not 416's
record of an unplanned edit. Start at `journal/batch.rs` Inventory,
`inventory/capture.rs`, `assembly/{owed,plan,writer}.rs` and claims.
Send the commit boundary, file ownership and proposed splits before
product edits. Leave 415's withdrawal and membership, launch, waiters,
receipts and hooks alone. No second planner or change to Fresh.

Prove a rejected peer candidate cannot erase inherited work. Test death
between commit and acknowledgement, before claim or send, repeated
restart, mid-life cancellation, surviving running rows and late results.
Distinguish accepted Unknown from cancelled work, lost acknowledgements,
sibling and one-shot results. Preserve eligibility and existing ordering.
Do not infer promotion expiry from the wait deadline (417). Include tentative or dormant starts and trusted-hit controls.
Agree the handoff to 416 before both touch a file. Show red then green
at deterministic boundaries, real executions and durable rows, both Nodes,
fmt and strict Clippy. Parent compares `@scheduler` and `@hooks`.

### 397 and 415 implementation boundaries

- 397 owns `inventory/capture.rs`, `journal/{batch,owed}.rs` and the engine
  plan. At Inventory commit keep inherited demand until a positive hit,
  not just an offered peer result. Prepare one plan for the durable rows
  and the later enqueue. Reject stale decisions. At Results commit share
  one pure `squeal-scheduler/src/runs.rs` requeue decision with finish.
  Recover running rows only after fencing. Keep the 416 handoff in this
  same Inventory transaction, after proof, never on a tentative plan.
- 415 owns `results/inventory.rs` and `inventory/mod.rs` membership.
  Save a private per-file prior key on actual withdrawal. Bind it to the
  Rust ledger stamp and validated stable registration. `Cursor::advance`
  may carry forward only a matching binding. Clear superseded evidence at
  publication. Defend against an intervening writer at identical revision
  and time. Guard metadata-only changes through submission. A real reason
  to owe news is still required, including at the first turn end. Use the
  prior key for scope only, never for a wake or as a current key. Prove
  both queued and unmarked cases. Measure contention and read costs.

## 032-417. Restore the order of inherited work

Use /worker. After 397 and 416, compare 011 C4 step 4, C15 Lifetime,
`src/core/scheduler/{handover,promotions-row}.ts`, 395 and 413. Start at
`assembly/{plan,owed}.rs` and the journal startup snapshot. Send the exact
ownership and persistence proposal first. No new eligibility, independent
planner, change to Fresh, TS, schema, wire or waiter changes.

Classify each open revision separately. Test nine versus ten keyed paths,
small over broad, failing, edited, direct, transitive and unrelated backlog,
including a dormant restart. Restore only batches of requeued files at
unchanged keys, in original order before new waits. No age cutoff on an
existing member. Distinguish later additions after deadline, empty batch,
key change and a scheduler requeue. Test with stable in both directions,
rollback and repeated restart. Show red then green on both Nodes, focused
engine, scheduler and daemon checks, fmt and strict Clippy. Parent compares
`@scheduler` and `@hooks`.

## 032-418. Challenge the queue and notification join

Use /reviewer, early challenge only, no verdict. Own only
`reviews/beta-5-r6-queue-idle-early.md`. Read the 397 and 415 boundaries
above, 405 F4, 406, 413 and 011 C4/C5. Challenge the proposed designs on
the integrated 394 and 404 tree. Trace which exact writer can invalidate
or revive evidence without changing the row revision or a states marker.
Check stable registration lifetime, one-shot, peer, tentative or no-op
publication, root recreation and the prior betas. Try a rejected peer hit,
a requeue at a withdrawn key and stop after commit before acknowledgement.
Can a valid hook decision erase debt or wake early? Find the smallest
counterexample and discriminating control. Distinguish actual source from
proposals, classify under 032, send actionable cases early. Source only,
no experiments or edits elsewhere. Final review remains independent.

### 397 source checkpoint (2026-12-21)

`checkpoint/032-397-s5` (`7b91d43258`, base `e69d74f455`) is held separately
from beta.7's remote recovery work. S1 and S2 preserve missed peer hits and
dead claims. S3 prepares the plan at submission, S4 writes the finish decision
at the claimed key and S5 kills the live daemon in CLI tests. There is no
change to the stable source or release branch. The queue change is not a
repair for a listing that never published.

Worker evidence on disposable Boat, both Node pairings: journal handover
23/23, CLI restart 26/26, scheduler, fmt and strict Clippy passed. Without
the product changes two kill cases lost the edit. The named-wait control
also passed on base. The broader store/engine test binary had 23 failures
and the status-wait set passed 30/33; the same cases failed on base. Not
a clean wide run. The journal fixture covers death between commit and ack;
the live kill checks do not precisely hit that instant. The withdrawal
control injects the NULL row. Demand added only by a request is durable
from claim, not request. Require joined tests, review and measurements
before integration; 416 and 417 remain separate.
