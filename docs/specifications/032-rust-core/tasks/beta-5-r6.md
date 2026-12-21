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
