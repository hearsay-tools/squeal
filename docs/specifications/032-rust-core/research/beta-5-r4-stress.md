# Beta.5 R4 stress failure, 2026-12-21

Research topic "R4 stress failure, 2026-12-21" (`README.md`). Read-only diagnosis of the five gate errors of `stress@rust-6f326fb8652b` in `bench/results/2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC-2/`. No new measurement and no code change. Code read at `6f326fb8652b` (the tree's `rust/` is unchanged at the commit this file is on) and the TS control `5ccbbc7cc169`. Times are seconds from each session's first record unless marked "sample time" (`samples.json`, about 161 s later than the first session's clock).

## Verdict

No settled verdict was wrong. The remaining recoveries appeared at Stop. The counts balance, but the log cannot prove delivery of each individual transition. The three step-23 errors come from throughput under load. The two wt4 errors at step 19 have three causes acting together: a catch-up hold that TS shares, a Rust-only hook miss after edits, and the harness's text match. That hook miss is a proven TS/Rust behaviour difference. Under D15 it changes when news reaches the agent ("ordering where observable"), so it needs a decision, not a waiver.

## Answers

| Question | Answer | Tag |
|---|---|---|
| Throughput under load (step 23, wt1/wt2/wt5) | Yes. About 510 CPU-s of Vitest work. Vitest got about 1.0 core. Six Rust `status --wait` clients burned another 0.96 core. | verified from committed samples; code read |
| Queue starvation | Not shown. The 21-file delay at wt4 step 19 is the catch-up hold, not starvation. All roots made some progress at step 23. The pool has no aging, so starvation is possible, but these data cannot show it. | read in source code; not determined from data |
| Status-only promotion | Yes, and the same as TS. The catch-up files ran only after `status --wait` moved them up, and settled 4 s later. | verified from sessions; read in source code (TS and Rust) |
| Actual delivery loss | No permanent loss established. Recovery was deferred. | verified from sessions |
| Rust hook after an edit | It delivered nothing in 133 of 133 cases. TS delivered owed news on 3 of 19 such hooks. | verified from committed sessions; cause read in code, branch inferred |
| Three step-23 timeouts | Lateness, not wrong verdicts: 0 stale, 0 unknown, 0 unmatched. The counts 404 and 204 fit 4 edit-tier files plus 200-file backlog tiers. | verified from sessions; tier sizes read in code |

## Findings

**1. wt4: the split at revision 15 and the fix at revision 16.** The break edits `src/m300.ts`, a group root that 25 test files read. Only 4 of its importers become edit-tier work (`tierSize` 4, `squeal-policy/src/defaults.rs:33`; `squeal-engine/src/assembly/edit.rs:164-172`). The rest are `EditCatchUp` (`edit.rs:155`), stored as `CatchUp` (`squeal-scheduler/src/queue.rs:202`). They are held for `CATCH_UP_MS = 120_000` (`queue.rs:4`, `:33-34`, `holds` `:43-49`). TS has the same hold: `CATCHUP_QUIET_MS = 120_000`, `src/core/scheduler/quiet.ts:29`.

The PostToolBatch at 177.6 delivered 48 failures. The `status --wait` that followed moved the waiting files up, at most 50 of them (`squeal-cli/src/status_wait/promote.rs:16`; `queue.rs:106`). It returned fail at 181.5, with 25 of 25 files current and 150 failing tests. No hook ran between 181.5 and the fix edit at about 189.

The fix edit's own PostToolBatch at 190.05 delivered nothing, and so did the poll at 191.4. The poll at 192.8 delivered one message of 102 checks:
- 37 visible failures read "PASS -> FAIL, seen by Squeal's run at revision 15, revision 16 pending", plus 41 failures counted in the overflow;
- 24 PASS rows appear only as a count in "Not shown: 65 more changed checks (41 FAIL …; 24 PASS …)".

FAIL rows sort first and the message cap cuts the list. This ordering is the TS `formatDelta` contract the Rust renderer reproduces (`squeal-hooks/src/news/NOTES.md`). The harness looks for `FAIL -> PASS|recovered` (`bench/session.mjs:418`; `bench/paired-sessions.mjs:72-73`), so it saw no recovery.

The 21 catch-up files at revision 16 stayed held through the 60 s push window, which had no edit and no wait. The `status --wait` began at about 249.9, moved them up, and returned pass 4.06 s later. The 65.0 s `verdictMs` is therefore the harness's push window plus 4 s. It is not how long settlement took. The other worktrees' 25-file fixes passed this gate because their first recovery message was not mixed with older failures: wt1 step 9 pushed at 1.9 s, wt1 step 19 at 2.3 s, wt4 step 4 at 3.8 s.

Of the 102 failures at revision 15 that wt4 had not been told, 78 are accounted for as failures in this message. Which 24 tests passed at revision 16 before they were ever told is not determined: the log keeps only the text it shows. The Stop totals are consistent: 48 + 78 told, 24 + 102 recovered, "still failing: 0".

**2. Rust does not speak on a PostToolBatch right after an edit.** In the committed sessions, the first PostToolBatch after each edit's PreToolUse delivered:

| Leg | Delivered on post-edit hooks | Delivered on later polls |
|---|---|---|
| `ref@ts` wt0 | 3 of 19 | 8 of 8 |
| `ref@rust` wt0 | 0 of 19 | 8 of 8 |
| `stress@rust` wt0 to wt5 | 0 of 19 in each | 8 of 8 to 8 of 56 |

TS and Rust ref ran the same seed and the same edits. TS delivered news it still owed at two edit hooks: "42 checks changed at revision 4" at step 5, and "6 checks changed at revision 16" at step 20. Rust gave the same 6 recoveries only at Stop. In stress, wt0, wt1 and wt4 likewise got their step-19 leftover recoveries only at Stop, at revision 19: 6, 102 and 102 checks. For wt4 that was 5 minutes after they settled at 253.9. Its hooks at 260, 277 and 283 each followed an edit and delivered nothing.

What the code says:
- The Rust hook always reads `Mode::Fresh` (`squeal-daemon/src/service/hooks/drive/boundary/ordinary.rs:137`).
- A Fresh read needs a ready engine. `ready` is false while an edit is pending or being reconciled (`squeal-engine/src/assembly/status.rs:97-105`).
- The comment at `registration/drive.rs:258-262` reads: "No ready cut means WouldBlock, never a verdict from the last stored result".
- Other refusals: another refresh in progress (`drive.rs:247`), and not ready during a comparison (`drive/refresh.rs:39-41`, `:158-166`).
- A refusal leaves the shim with no output. The debt stays owed and is recomputed on a later hook.

Post-edit hooks returned in 0.2 to 1.1 s, under the 2 s budget (`squeal-cli/src/hook/mod.rs:45-56`). That points to an early refusal rather than a deadline. Which branch refused is **inferred**: the harness keeps daemon logs only for TS legs (`INCOMPLETE.md`, "Limits").

One possible explanation for the merged message in finding 1: TS might have spoken the 102 owed failures at the 190.05 edit hook, and the revision-16 recoveries would then have gone out on their own. That counterfactual is **inferred** from TS ref behaviour; TS stress did not run.

**3. Step 23: throughput.** Every worktree edits `src/core.ts`, so all 500 files re-run. The edits landed at 178 to 211 s (wt4 at 294) on the first session's clock:
- wt3 settled at 282 s and wt0 at 269 s;
- wt4 settled at 271 s, after the others had stopped waiting;
- wt1 timed out at 404 of 500, wt2 and wt5 at 204.

`ref@rust` spent 86 child CPU-s on one 500-file run, or 0.17 CPU-s per file (TS 69). From sample time 339 to 726, children used 388 CPU-s for about 2300 files, the same 0.17 per file. So the work was CPU-bound, not stalled.

Squeal got about 2 of the 4 vCPUs: 4 busy loops run at nice 0, and test runners at nice 10 (`defaults.rs:37`; TS `src/core/types/policy.ts:595`). Spreading each process's CPU evenly over its lifetime gives, from sample time 380 to 620, children about 0.95 to 1.0 core and foreground about 0.8 to 0.96 core. The six step-23 `status --wait` processes used 41.9 to 48.1 CPU-s each, 274 CPU-s in all. In ref, the Rust broad wait used 12.6 CPU-s in 40 s (31% of a core); the TS one used 0.4 CPU-s (1%).

The Rust wait loop sleeps 60 ms per phase page (`squeal-cli/src/status_wait/mod.rs:287`, `:308`). Each turn of the loop does:
- a live status RPC;
- a store selection read;
- a phase page;
- two checkpoint RPCs;
- a full `snapshot::read` (`mod.rs:123-172`, `:202-206`).

It runs at normal priority. Finishing 3000 files in 300 s needs about 1.7 cores for Vitest.

The 404 and 204 counts fit 4 edit-tier files plus whole 200-file backlog tiers (`backlogTierSize` 200, `defaults.rs:34`). The capacity pool:
- `slots = available_parallelism - 1`, which is 3 here (`squeal-daemon/src/service/mod.rs:34-39`);
- one pool for the whole host;
- FIFO within each priority, urgent work first, with no aging (`squeal-scheduler/src/capacity/mod.rs:71-90`);
- edit tiers run unleased (`squeal-scheduler/src/width.rs:114-116`).

Why roots finished in their order, wt0 ahead of wt1, is **not determined**. The data have no per-root completion series.

The first R4 run's TS stress leg also timed out all six broad steps, at 4 to 81 of 500 files current, on a slower CPU class. That run does not compare with this one, but it shows the cell sits at the edge of capacity for both backends.

**4. What the sample series supports.** `samples.json` gives each process's role, lifetime and total CPU, plus memory per role every 100 ms. That supports splitting CPU by role: Vitest children, foreground clients and the daemon. It cannot attribute Vitest work to a root, give per-file completion times, show queue or grant state, or say why a hook refused. The CPU split assumes even use over a process's lifetime (**inferred**). Short-lived processes may be missed between samples.

## Recommendation for Squeal

1. **Hook miss after an edit (correctness-adjacent, D15).**
   - Smallest distinguishing test: a parity case in the daemon's ordinary-boundary tests (`squeal-daemon/src/service/hooks/drive/boundary/NOTES.md`, `--include-ignored` boundary suite) and its TS twin. Settle a failure at revision N without telling it, make an edit so revision N+1 is pending, then send a PostToolBatch with `edited: true`. TS speaks the failure with "revision N+1 pending"; Rust gives no text. A second case repeats the test with a recovery.
   - Owner: the 032 coordinator, as a hooks row (the 032-118/122 area).
   - Bounded repair: inside the 2 s budget, wait for the edit's reconcile and publication, then read a fresh cut. This keeps the rule that a verdict never comes from the last stored result, so it fits the approved architecture. Serving the last stored result instead would break that rule (`drive.rs:258-262`), and would need a spec decision.
2. **`status --wait` CPU (throughput, not correctness).**
   - Smallest test: one `status --wait 60000 <path>` against held catch-up work for 10 s, comparing client CPU for TS and Rust.
   - Owner: the 032 CLI/status row.
   - Bounded repair: restore [011 C6](../../011-core/spec.md) (011-42). Poll once a second for only what can decide the wait. The initial sync is a separate socket question every 250 ms until its pass is stored. Read immediately when it answers. Leave time to confirm a result near the deadline; do not extend the hook or wait budget.
3. **The stress gate itself.**
   - The wt4 step-19 errors depend on recoveries being hidden in an overflow count. This rests on the TS rendering contract; do not loosen the comparator (D15).
   - The step-23 timeouts need either more CPUs (the @1825.9 comparison) or acceptance that both backends exceed this cell's capacity.

## Open questions

- Which refusal branch fired on the post-edit hooks? It needs Rust daemon logs in the harness or the test above.
- Does a hook-side wait for reconcile fit inside 2 s on loaded hosts? Post-edit polls first spoke 1 to 4 s after an edit.
- Which 24 revision-15 failures might have been superseded before delivery? The session log does not keep them.

## Sources

- `bench/results/2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC-2/`: `INCOMPLETE.md`, `scorecard.md`, `meta.json` (4 vCPU), `cells/stress@rust-6f326fb8652b/{cell.json,samples.json,session-wt0..5.jsonl}`, `cells/ref@{ts,rust}-*/{samples.json,session-wt0.jsonl}`.
- `bench/results/2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC/INCOMPLETE.md` (the TS stress timeouts).
- `bench/session.mjs:174-198`, `:353-435`; `bench/paired-sessions.mjs:58-77`; `bench/run-cell.mjs:343-344` (seed per worktree).
- Rust and TS code at the paths cited above. Two read-only code-tracing subagents located the scheduler and hook paths; the claims used here were re-read at the cited lines.
