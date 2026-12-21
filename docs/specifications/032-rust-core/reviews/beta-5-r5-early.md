# Beta.5 R5 early challenge, 2026-12-21

Analysis only. No candidate verdict, product edits or new measurements.

## Evidence and limits

Inspected HEAD `150d0d479c4d48e32d23b3bb70377b90cb6d4d54` with
`GIT_NO_REPLACE_OBJECTS=1` on every shell command. Initial
`git status --short` returned no entries.
`git diff --stat 6f326fb8652b HEAD -- rust/` returned no entries: the Rust
source inspected here is the recorded R4 source, not a proposed repair.

Read `tasks/beta-5-r5.md`, 032 D15, 011 C6/C15 and the amendment log.
Read the research through
`git show e30f755967:docs/specifications/032-rust-core/research/beta-5-r4-stress.md`.
Read both committed scorecards and the wt4 stress session in the folders starting
`2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC`.
Both scorecards say correctness failed. The first schedule did not reach a
usable Rust stress comparison. The `-2` Rust stress log for wt4 records:

- Step 18: revision 15, 25 current files, fail, settled, `waitedMs: 3879`.
- Step 19: revision 16, 25 current files, pass, settled, `waitedMs: 4058`,
  `pushOk: false`. Its `verdictMs: 64993.622879` includes the push window.
- Step 20: the post-edit hook delivered nothing; the named wait settled pass.
- Stop: 102 recoveries at revision 19, still failing 0, all 500 files current.

These are existing observations, not a new experiment. The research's
0/133 post-edit deliveries and CPU attribution do not identify a refusal
branch. Its CPU split assumes even CPU use over process lifetimes. Neither
the logs nor this challenge prove a loaded readiness latency distribution.
Overflow text is the fixed TypeScript contract and outside this proposal.

No install, build, lint, typecheck, Rust tests, provider runs, CI or benchmark
was run: the brief requests a plan challenge without measurements. The test
cases below are proposed acceptance evidence, not claimed passes. This work
cannot supply the independent final candidate review.

## Assessment

**Inferred feasibility:** both repairs can fit their assigned owners and
the approved contracts. Wait pacing can bound repeated work in `execute`.
A hook can spend part of its existing deadline acquiring readiness before
the single news projection, without accepting a historical verdict. This
does not establish that readiness will arrive within two seconds under load,
or that these repairs alone will make the stress schedule pass.

### H1. Acquire readiness without keeping a news reservation

**Proven source fact; plausible unsafe implementation.**
`rust/crates/squeal-daemon/src/service/hooks/drive/boundary/ordinary.rs:128`
reserves before `ctx.project` obtains Fresh. A sleeping retry wrapped around
that call would keep a Preparing lease, contrary to the repair brief.
`registration/drive.rs:247` can refuse an overlapping refresh;
`registration/drive/refresh.rs:39` can refuse an unready comparison.
`registration/handle.rs:291` also maps a full mailbox to `WouldBlock`.
That error alone does not establish which readiness branch caused R4.

The bounded repair should separate retryable readiness acquisition from
news preparation. Keep the original engine handle, server, registration,
consumer generation, receipt turn, harness and absolute deadline. Release
every transaction, writer ticket and reservation before any delay. Recheck
the original pins after waiting. Only a fresh cut followed by the existing
projection and confirmation can authorize delivery. Inspection or `last()`
can guide a wait; neither is evidence for news. Do not retry a whole event,
prompt reset, registration renewal, offer, vote or ambiguous writer result.

**Smallest discriminating test:** accept one failure report, recover and
settle it without delivering the recovery, then make a real unrelated edit.
Hold that edit's inventory/publication acknowledgement until the ordinary
post-edit hook reaches the identified refusal. Release it with enough of the
original two-second budget left for projection and output. Require the same
hook to offer the recovery, once, from a confirmed fresh cut. A fixture that
only toggles `ready`, or a later no-edit poll, does not prove this repair.
Pair the owed-failure case to verify the same acquisition path.

**Bounded owner action:** diagnose the refusal first in the hook tests, then
add the readiness stage in the native hook read/drive owner. A helper may
change a private call boundary; it must retain reservation-before-news-read
and confirmation-after-projection. Do not bypass these to reuse a preflight
sample. No engine readiness, scheduler or wire change is needed by this plan.

### H2. Readiness is publication readiness, not test completion

**Proven source fact; plausible race and budget regression.**
`rust/crates/squeal-engine/src/assembly/status.rs:97` makes `ready` depend
on reconciliation, publication and host health. It is not equivalent to
no queued or running tests. Fresh can compare a running flight.
Waiting for all test results would turn an ordinary hook into a test wait
and can exhaust its cap even when earlier recovery news is already owed.

Keep the complete proof, including policy, disk/peer input comparison,
withdrawals, durable state, presence and original consumer/turn checks.
The existing narrowly guarded edit-launch equivalence in
`registration/evidence.rs:230` is not permission to ignore arbitrary phase,
key or revision movement. A successful readiness hint cannot waive a later
refusal from `view.recheck()` or `guard.revalidate`.

**Smallest counterexamples/tests:**

- Keep an unrelated test running after a ready publication. Owed recovery
  should still be eligible without waiting for that test to finish.
- Make another real edit after Fresh and before final confirmation. Refuse
  the moved cut; never relabel old results current. After readiness, a
  separately prepared fresh attempt may deliver the still-owed news.
- Replace the registration or consumer turn while readiness waits. The old
  invocation must refuse without adopting the successor or paying its debt.
- Publish only after the original deadline, and separately make publication
  flap until expiry. No fresh budget per attempt, no fallback output and no
  debt consumed. Use bounded delays so refusal is not a busy loop.

**Bounded owner action:** keep waiting strictly before news planning and
reserve time for the complete read/confirm/output path. Late readiness may
still produce silence. The outer CLI budget in `squeal-cli/src/hook/mod.rs:45`
includes setup and output; two seconds cannot be granted again inside the
daemon. Cooperative deadlines do not interrupt a stalled filesystem syscall.

### H3. A delayed vote still pays only the offered bundle

**Proven existing receipt contract; plausible retry regression.**
`rust/crates/squeal-daemon/src/service/hooks/drive/effects.rs:232` offers the
prepared bundle; the silent path instead supplies the current guard to its
writer. Readiness must not merge these two settlement rules. At a held vote,
do not rerun Fresh or compute the bundle from today's results.

**Smallest test:** offer a failure, publish its recovery before acceptance,
then accept the failure report. Its exact old marks are paid; the recovery
remains owed and is offered once on a later hook. Reject and expire separate
reports and verify their news remains owed. A duplicate accepted vote must
not consume newer news or a renewed consumer's debt.

Extend the real-boundary fixture in `tests/service/boundary/live.rs:194`
with the next real edit. Keep the settlement invariant covered by
`tests/settlement/delivery.rs:41`. Readiness can cause another acquisition,
never another acceptance of one report.

### W1. Pace the whole expensive pass, including refused cuts

**Proven source fact; plausible incomplete fix.**
`rust/crates/squeal-cli/src/status_wait/mod.rs:134` through `:223` performs
status, source-reader selection, stored states, optional phase pages, two
checkpoints and a full status snapshot. `selection.rs:158` reads worktree
states independently of `snapshot::read`. Limiting only the full snapshot,
one broad path or only successful synchronized passes leaves repeated work.

011 C6, amendment 011-42, explicitly says an agent-requested wait
"polls once a second" and reads what decides the wait. The research's
suggestion that the interval is not a contract should not be read as approval
for arbitrary longer backoff. The one-second ordinary cadence is already
authorized. Preserve immediate initial reads and the bounded startup,
wake and one-shot post-promotion rereads.

**Smallest test:** retain one genuinely pending selection across several
poll opportunities. Count complete pass work, including reader queries,
phase pages and snapshots; verify the wait neither settles early nor loses
the eventual result. Repeat with marker/page movement that prevents `synced`
on every pass. Failed proof must remain paced rather than spinning. The
worker's Boat evidence must show reduced work for a long pending selection;
existing R4 CPU observations alone do not prove the changed implementation.

**Bounded owner action:** one pacing owner in `execute`, covering ordinary
retry paths as well as successful pending cuts. Retain every conjunct of
the current `synced` proof. No verdict or selected-key cache across edits.

### W2. A larger poll period must not enlarge the blind deadline tail

**Proven control flow; plausible regression from a simple interval edit.**
`rust/crates/squeal-cli/src/status_wait/mod.rs:288` treats
`remaining <= poll` as the last poll and sleeps until the deadline, then
prints the retained cut. Replacing the 60 ms period with one second without
changing this branch would enlarge that blind interval.

**Smallest counterexample:** a confirmed pending cut with 900 ms left; its
result publishes 100 ms later. A one-second last-poll branch sleeps past the
result and prints the earlier pending timeout. This conflicts with the brief's
"Avoid a longer blind interval at the deadline" and C15's final-read rule.

**Bounded owner action/test:** plan a final observation with positive RPC
budget under the original end, not a zero-budget call or renewed deadline.
Test a result in the new cadence's tail, a result just after expiry, and a
wait shorter than one ordinary interval. A late/unconfirmed cut cannot
become settled. Preserve the final status/selection provenance and truthful
timeout information if confirmation cannot finish.

### W3. Keep the prior queue/manual repairs intact

**Proven source contracts; unverified repair compatibility.**
`rust/crates/squeal-cli/src/status_wait/phases.rs:1` distinguishes queued
work from `Awaits`, and `ask.rs:73` makes the initial request decision once.
Stored stale rows alone cannot decide whether a wait still holds. A cheaper
poll must retain live phases at the same project/path/key/revision and refuse
page withdrawal/count movement. A result can publish without a new revision.

Use the existing 9-reader, 62-reader and mixed-manual tests in
`tests/status_wait/readers.rs`, the multi-page/moving-cut tests in
`src/status_wait/phases.rs`, and startup/250 ms/dormancy cases in
`tests/status_wait/remote.rs`. Add a result publication and a rekey between
paced polls. Require the former to finish the wait and the latter to withdraw
the old proof. The mixed-manual case must leave its marker absent, manual
file not current, no pass exit and no wait for the unopened group's moment.
Do not trade the earlier live-phase or MoveUp repairs for pacing.

## Approval boundaries and handoff

No new human decision is needed for a bounded readiness acquisition and
one-second whole-pass pacing that satisfy the above constraints. Feasibility
is conditional on the worker's reproduction and targeted evidence.

Stop and ask the parent to obtain a human decision before changing freshness
semantics, serving history after Fresh refusal, extending the hook/wait
deadline, changing policy or scheduling, adding a public wait/protocol
contract, or editing the benchmark/comparator/text to obtain a pass. These
are outside the brief and D15. The broad wait is repair 3 including prior
queue fixes: a fourth repair of that mechanism requires the process.md
repair-budget decision. A scope expansion cannot be hidden in this repair.

Sent the lease/readiness test and deadline-tail counterexample to the parent
before filing. Parent owns `@hooks`, provider runs, CI and integration. The
independent final reviewer must assess the actual repaired commit; this
challenge supplies neither approval to land nor a stress-performance claim.

Document verification: `git diff --cached --check` exited 0 with no output.
