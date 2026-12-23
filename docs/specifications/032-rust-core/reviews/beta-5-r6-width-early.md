# R6 permanent width: early challenge

2026-12-21. **Non-verdict design input.** This is not a candidate review or
permission to land. An independent reviewer must review the integrated SHA.

## Evidence boundary

Source inspected at `1dce3f37be963fa6e690a705b357315833a40aef`, initially clean.
Stable oracle: `squeal--v0.1.812`,
`adaecd755282757f6aac62e8e95f5255b1f1063e`.

Commands: `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD squeal--v0.1.812`
returned those two SHAs; `GIT_NO_REPLACE_OBJECTS=1 git status --short`
returned no entries. Read the brief, 367 research, 365 disposition, 371,
011 C10, 026 D8.3, the archived 026-33 row and its Wave 13 brief, and
032 D3/D15/D16 and status. Source citations below use repository-relative
paths; Rust paths begin at `rust/crates/`. TS citations are from the stable
tag, read with `GIT_NO_REPLACE_OBJECTS=1 git show`.

No experiment, build, install, test, live-state read, CI lookup or push.
No validation pass is claimed. 367's experimental observations are reported
evidence read in that document, not independently reproduced here. The
365/371 contracts and the caller split are proposals, not reviewed code.

## W1. Splitting replaces an approved clamp, not an incidental quirk

**Proven contract/source constraint; proposed implementation unverified.**
026-33 explicitly required `fewest = min(wanted, poolMax, least)` for local
and remote callers, including floors above host or project slots
(`026-tiered-and-cloud-execution/tasks/wave-13.md:33-35`). Stable
`src/core/capacity/pool.ts:337-356` implements it. Its
`test/capacity/least-floor.test.ts:103-138` asserts narrow grants on permanent
limits and continued waiting under temporary contention. The already
anchored Rust host policy does the same (`squeal-scheduler/src/capacity/host/look.rs:80`;
its `NOTES.md:55-57`).

Small distinction: two non-isolated Vitest files, floor 2, permanent capacity
1. Stable admits 1 and submits both; `src/runners/vitest/width.ts:196-203`
raises the configured workers to 2. Research 367 F2 reports two concurrent
file processes. Rejecting that grant and running two one-file tiers avoids
that undercharge, but changes run boundaries, setup/teardown side effects,
order and time to results. It is not a prose-only difference under D15.

**Disposition needed:** retain the low-level pool clamp and explicitly decide
the caller behavior. If splitting is approved, document its runner/kind
scope and the stable difference, including named-batch foreground behavior.
Do not silently rewrite 359's contract or call all minima correctness
requirements: the Vitest configured floor can exceed the processes needed
for a one-file run. A configured worker count is not proof of actual demand.

## W2. Partial completion needs a file-specific retry, not a run-wide end

**Proven source constraint; proposed failure conditional.**
Use three files: A completes with valid remote proof; B and C need local
execution, whose floor 2 exceeds permanent capacity 1. This is possible in
the split/settle structure, including ignored-input placement and proof
refusals (`squeal-remote/src/lane/settle.rs:45-113`). Only B/C should return
to the scheduler, capped to one file each. A's accepted result, coverage and
actual producing environment must survive exactly once.

Two current interfaces cannot express that by changing just an end reason:

- `squeal-engine/src/outcomes/report.rs:85-101` stops indexing ordinary
  `notRun` reports before their completed files. A new unrecognized
  `notRun.kind` can therefore erase A's evidence.
- `squeal-scheduler/src/runs.rs:193-205` checks `End::NotStarted` before
  `Report::Accepted`, requeuing every file. An ordinary completed end instead
  parks missing files as Unknown. Timeout splitting is neither the reason
  nor the desired retry policy here. The engine also maps NotStarted to
  Lost unless `f.not_started` is set (`assembly/run.rs:156-177`).

**Small repair boundary:** represent the exact unstarted subset through
remote outcome, engine acceptance and scheduler finish. Preserve file id,
selected key and dispatch identity; settle valid A and cap/requeue only
capacity-deferred B/C. Missing results alone do not prove a file never
started. Preserve real unknown, instability, startup failure and withheld
semantics. A re-key, removal or stop must win over the old subset. This
requires ownership beyond a width table or `Permits::back` return type.

## W3. Permanent capacity must have its own meaning

**Proven source/contract constraint.** Host/project maximum, free permits,
fair share, CPU gate and C4's wall-budget denominator are different facts.
The host maximum is `min(host_slots, project.slots)`
(`squeal-scheduler/src/capacity/host/pool.rs:97-104`). Stable's budget
denominator uses the background ceiling (`src/core/scheduler/capacity.ts:63-65`).
On 3 slots with floor 2 and a background ceiling of 1, the progress floor
can still admit 2; stable tests explicitly require this even at a zero
background share (`test/capacity/least-floor.test.ts:57-86`). Neither that
denominator nor one free permit proves permanent impossibility.

365 correctly calls for separate answers. Keep pending, contention,
retirement, configuration conflict, stale reply and genuine pool I/O
failure distinct. A return cannot trim the already selected tier in place.
Only a proven permanent mismatch selects the proposed splitting policy;
temporary pressure preserves its minimum and waits. A named batch's real
refusal/narrow offer still follows C10's edit-sized unleased exception.
I/O failure keeps its explicit error signal and C10 fallback, not a fake
permanent answer. No local admission is needed for remote-only work (D16).

## W4. One-file tiers do not settle the group policy

**Proven source counterexample to a universal split remedy.** One group file,
`workers_per_file = 6`, permanent capacity 5. Splitting changes nothing:
`squeal-scheduler/src/groups.rs:239-275` asks least 6 locally and waits
on `Remote(Some(5))`. This path also bypasses `plan::pick`, so copying its
timeout-style entry cap does not repair group selection.

Stable instead asks for `files * perFile` with the default least 1 and keeps
`max(1, floor(grant / perFile))` files
(`src/core/scheduler/slow-tier.ts:702-721`). A group's `maxWorkers` is a
per-file accounting factor (`group-limits.ts:34-36`), not generally the
Vitest project floor or a total-run ceiling. A file can itself start six
workers, so one file does not universally mean one process. Conversely,
367 F2 reports Vitest file concurrency capped by file count. TS node:test
and pytest group execution deliberately does not cap file concurrency by
`workers` (`adapter-project.ts:273-285`, `adapter-run.ts:105-117`). Do not
generalize a Vitest observation to every runner.

There is a second seam: current group selection charges `files * perFile`,
but return entitlement is derived from `Work::width` and capped by file
count (`capacity/handoff.rs:64-78`). A group of two files at perFile 3 asks
6 directly but can ask at most 2 on a remote-first return.

**Disposition needed:** preserve stable per-file semantics or explicitly
choose a replacement for impossible per-file demand. Carry the same group
cost through direct, remote and returned paths. Preserve 371's explicit
group caps; changing their meaning is outside its table-restoration scope.

## W5. Token return is sound plumbing, but retry and cancellation need proof

**Proven source constraint; proposed implementation unverified.**
`squeal-remote/src/admission.rs:211-227,267-278` keeps an unsubmitted Grant
under its original admission closure and token. Dropping it requests zero
workers for that token. Stable `remote/admission.ts:117-121` releases only
that held token; an untokened zero request drops all held tokens. Check a
too-small positive grant before `host.run` and `Grant::submitted`, not after
the run can claim it (`lane/submit.rs:69-108`). Do not retry the same
unchanged multi-file ask inside its existing three-attempt loop.

Drop attempts the return but discards a return error. It does not prove a
release acknowledgement. Stable retains an unclaimed grant for up to 30 s
(`remote/admission.ts:82-114`). Distinguish this bounded cleanup from an
acknowledged release; do not spin, bypass limits or release another token
when a return fails. Do not feed the zero release response into remote
width feedback: `Remote(Some(0))` holds selection (`width.rs:82-84,144-145`).

Repeated route changes retain immutable entitlement and exact generation.
Current `capacity/handoff.rs:265-274` remembers the actual local grant
returned on the second away. Preserve that property, clone accounting,
seniority and charge lifetime through exact ack. A permanent answer is
neither cancellation nor authority to renew a retired flight. Cancellation
after a narrow grant returns the token and starts no retry/fallback;
partial proven completions still pass normal acceptance. Capacity alone
must not turn `whenLost: "not-run"` into local execution.

## W6. Cold fallback remains an accounting exception unless separately repaired

**Proven ordering/default facts; actual process observation from 367.**
026 D8.3 and 371 intentionally keep remote planning lazy. With no local
table, the adapter's default width is the grant
(`squeal-remote/src/lane/mod.rs:105-111`). On a first cold fallback,
`placement.rs:65-85` calls `back` before `Local::run` opens its host
(`squeal-engine/src/assembly/host/routed/local.rs:238-250`). Thus a new
table stored at open cannot retrospectively size that entitlement.

Small case: two isolate-false files, no table, capacity 1. Least was 1;
receiving 1 does not trigger `grant < least`. Opening now reveals floor 2.
The proposed guard alone cannot prevent the undercharge 367 F2 describes.
This is an anchored stable limitation, not a regression established against
371. Destination settings cannot fill in the missing local table.

**Disposition needed:** state the first-cold/default limitation, or scope a
separate reconciliation before local submission, after lazy open. Do not
promise universal per-process charging from the known-table fix. Eager local
startup or using remote values as local values would change another contract.

## W7. A late table update needs a lifetime rule

**Plausible proposed seam, not a proven production race.** The current engine
copies widths into Work (`assembly/plan.rs:170-191`), then stages entitlement
from selected Work (`assembly/run/launch.rs:121-128`). The proposed Adapter
lookup reads the latest table later during destination admission. A table
change from floor 1 to 2 between these points can therefore make those
answers disagree unless the surrounding lifecycle rules invalidate the old
selection. A lower ceiling can invalidate the estimate and offer too.
Cold open and separate pass instances make this worth an explicit test.

Use a controlled Values update between offer, claim and submission. Require
one coherent instance/table generation for selected width, admission and
execution, or withdraw/replan unstarted work when its bounds cease to fit.
Do not mutate claimed permits or preempt a running tier on a new table.
Reset on replacement, keep separate instances separate, and do not wait on
the local client mutex from the owner. Establish whether ordinary production
updates already fence this case before calling it a defect.

## Small acceptance set for the later implementation

These are proposed tests, none run here:

1. Known floor 2, capacity 1: return a narrow grant by exact token before any
   run submission; dispatch each unstarted file once at one-file width if
   that policy is approved. A sibling token survives. A failed release is
   bounded and is not reported as acknowledged.
2. Capacity 3, floor 2, one free permit: wait without splitting; on release
   admit the original tier at 2 or wider. Repeat with background denominator
   1 to prove it is not the permanent maximum.
3. A proven remotely, B/C deferred by permanent local width: retain A's
   result/coverage/provenance once, split only B/C. Include a second remote
   proof attempt and a mixed here/there tier. Startup failure is not retry.
4. Cancel/stop before grant, after grant and before submission; late answer,
   old key and retired generation: exact cleanup, no new run, no fake
   cancellation reason on a capacity-only deferral.
5. Local -> away -> back at a narrower valid grant -> away -> back, both
   before and after turn settlement: ask no more than the grant actually
   returned, preserve minimum, no double charge, keep charge until exact ack.
6. One group file at perFile 6 on capacity 5 and two at perFile 3: explicit
   progress/refusal policy and identical accounting on direct/remote/return;
   no unchanged-width retry loop. Keep the project's own ceiling and group cap.
7. Cold no-table destination and first fallback, then a warm fallback:
   preserve lazy startup and record exactly which accounting promise holds.
8. Values raises floor or lowers ceiling after offer and before launch;
   replacement, two projects and separate pass instances: no stale-table
   execution, no cross-instance pollution, no release of a claimed charge.

371 can restore the table within its present scope. 365 can preserve the
separate permanent outcome and ownership facts. The caller repair crosses
remote submission/outcome, engine report acceptance and scheduler finish;
group policy and cold reconciliation need their own explicit disposition.
Any serialized shape change must also be assessed against 032 D3/D15.
