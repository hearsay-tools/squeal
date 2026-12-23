# 032-517: a silent Main write and 500 writing refusals

**Hold R9. Investigate receipt liveness separately from SessionStart.**
The diagnostic missed all eight pushes on wt3, which got its header. wt5
missed its header but got all eight pushes. A correct pull does not replace
an absent push. Nothing here waives [435's seven misses on wt5](beta-7-stress-recovery.md).

| Question | Finding | Evidence at `1efeab216047` |
|---|---|---|
| Did one broken registration explain both? | No. The two failures separated on different roots. | verified by experiment |
| Did wt3 offer ordinary news? | No. Two projections started, neither succeeded. The only offer was registration. | verified by experiment |
| Was there a writer problem? | One ambiguous silent Main result, 500 receipt refusals at `writing`, including 484 Preflights. No writer-reported failure. | verified by experiment |
| Which call lost completion? | Not determined. An Edit peek fits. No successful ordinary batch projection reached silent submission. | inferred |

## Run and controls (verified by experiment, 2026-12-22)

[Dispatch](../tasks/beta-7.md#517-dispatch), decisions 70562 and 70707.
Worker @1825.201 for @1825, job `517-pair`. One default `--no-env` Boat,
4 vCPUs, AMD EPYC, Node 26.13.0, Vitest 5.0.3. TS R9 and one disposable
Rust child of R9, both beta.7. [Inputs and artifact hashes][meta],
[29 unchanged harness files][harness], [failed scorecard][score].

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref 590d00a501afe8b07e31dfb26066639193de36ab --rust 1efeab21604714beb31d79eabeea3a43fc509785 --profile default --cells load-50,stress --steps 24 --repeat 1
```

Only 11 daemon Rust files changed on the temporary ref. Full-index diff
SHA256 `005ddcf2daafc12f778a9b1683e9a61187d086dd3058118df182a414e5cc8de7`.
No hook I/O, text, policy, budget, workload or scoring change. The locked
release build succeeded in the driver. This is not a shipping binary.

1. Load-50: TS then Rust, exits 0/0, scores 66/75. Matching edits and keys.
   Both registered, pushed 8/8 and settled all 19 edits including 500 broad
   passes. Rust had no writing Busy or ambiguous receipt. PostToolBatch p95
   330/1,291 ms. One pair, no claim of speedup.
2. Rust stress failed, exit 1. **TS stress skipped** by normal fail-fast.
   No stress comparison or score, no retries. All 114 edit hashes and all
   six baseline and final key digests match the Rust stress leg archived at
   `28e233f52c`. Different schedules and builds, not a replay.
3. Rechecked `bench/paired-sessions.mjs` `checkSession` and serialized edit
   hashes against all eight JSONL files. Same 0/0/22 diagnostics: five
   broad misses, one header and eight missing pushes counted twice (text
   and timing). The driver's three cells closed, final process samples
   empty, no killed stops. Boat absent from the all-state list after cleanup.
   Only a trailing blank line of `run.log` was removed for Git.

## Push versus pull (verified by experiment, diagnostic stress)

[Cell][cell]. All 760 hooks exited 0 with empty stderr. One recorded session
per root. All 108 non-broad edits settled correctly. All 40 observed break
and fix pushes named the edited source and matched the verdict revision.
All named test paths in those batches were in the selection. Some recoveries
summarized counts. First push is step 3 in ms. Later columns count steps
8/13/18 and 4/9/14/19. Projects are successful/attempted ordinary news reads.
Offers are all reports, not pushes. Each had a positive vote and returned
settlement. No negative vote. Busy counts only `writing` refusals.

| wt | Start text | First | Later fail | Fix | Projects | Offers | Busy | Broad current / 500, exit |
|---|---|---:|---:|---:|---:|---:|---:|---|
| 0 | yes | 2,271 | 3 | 4 | 8/29 | 12 | 0 | 404, 3 unsynced |
| 1 | yes | 3,202 | 3 | 4 | 9/30 | 12 | 0 | 404, 3 unsynced |
| 2 | yes | 3,042 | 3 | 4 | 9/31 | 10 | 0 | 204, 3 pending |
| 3 | yes | absent | 0 | 0 | 0/2 | 1 | 500 | 500, 0 pass |
| 4 | yes | 2,442 | 3 | 4 | 8/29 | 12 | 0 | 204, 3 pending |
| 5 | no | 2,638 | 3 | 4 | 8/29 | 9 | 0 | 404, 3 pending |

[wt3][wt3] L1: registered at revision 0. The remaining 505 hooks had null
text, including Stop. All eight push windows lasted at least 60 s. Only
then did named waits report fail/exit 1 and pass/exit 0:

| Steps | Source | JSONL verdict lines | Revisions | Files each | Silent batches |
|---|---|---|---|---:|---|
| 3/4 | m74 | 69/130 | 3/4 | 1 | 58/59 |
| 8/9 | m427 | 197/258 | 7/8 | 9 | 58/59 |
| 13/14 | m243 | 327/389 | 11/12 | 1 | 60/60 |
| 18/19 | m87 | 458/520 | 15/16 | 1 | 60/60 |

wt3 had one enrollment, one Start collection and offer, one paid registration,
144 committed transitions and no ordinary text prepared. Three silent writes
started, two settled, one returned ambiguous. Main reported three applied
(including registration) and one ambiguous. Three finishes cleared `writing`. No other slot Busy,
rejected enqueue, known rollback, guard miss, side or turn write on wt3.
Live driver refusals: 500 Busy, three Unavailable. Preflight: three OK,
484 writing Busy. Other roots had no ambiguous receipts. wt0 had one driver
Busy **without** writing Busy. Startup Stats Busy was 0/1/0/1/1/1, all
settled. That is a different counter again.

[wt5][wt5] L1: no recognized text (680 ms). The Start Open request succeeded
and collection began but no Start offer succeeded. Two enrollments, one
repeat open, one batch collection and offer, one paid registration. L4
showed registration on the first batch. L12 and L16 showed 18 failures
then 18 recoveries for the m135 edit pair, at +2,638 and +3,311 ms.
Neither the successful Open nor the later header passes the Start gate.
The counters do not isolate the failed collection stage.

The five broad timeouts gave no verdict at 300 s. wt1 had 96 stale passes,
not current. wt3 started its broad edit about 348 s after the last peer's
and waited 87,185 ms. The later live check succeeded without a new request.
Closed copies proved 3,000 current files, 21,000 passing checks, zero
inherited at revision 19. All stores passed integrity, impact covered 500,
and owner and cleanup failures were zero. None proves timeliness.

## What the counts distinguish (read in source code, R9 and diagnostic)

Paths below are under `rust/crates/squeal-daemon/src/`. `receipts/mod.rs`
`with_slot` checks `writing` before calling the operation. `quiescent`
has a no-op body. Its Busy in `service/hooks/prelude.rs` therefore proves
writing, not an outstanding report. `receipts/submission.rs` sets the bit.
In `settlement/mod.rs:138–160` (R9), an ambiguous Main ticket returns
before `finish`. A confirmed miss or rollback follows a different path.
`writer/mod.rs:202–224` permits a timeout or disconnected receiver even
when writer statistics show zero failures and ambiguities. `writer/queue.rs:162–173`
counts the worker's result, not a caller's lost reply. Final SQL effect
and the exact reason for ambiguity are unknown.

All live callers of `Lease::silent` under `service/hooks/drive/`:

- `boundary/ordinary.rs:127–189`: requires successful projection. wt3 had
  zero, and `news_silent` was zero. Do not call this a silent PostToolBatch write.
- `before/peek.rs:48–86`: a PreToolUse Edit peek can submit silently.
- `fast/decide.rs:19–68`: Fast Stop can submit a quiet delta, but the only
  Stop came last. It cannot explain the earlier missing pushes.
- `slow/report.rs:67–123`: optional news on a Slow hold. Not invoked by
  `bench/session.mjs:135–198,455–461` (`squeal-hooks/src/shell/entry.rs:26–27,85–89`).

**Inference, diagnostic only.** A silent Edit peek leaving the receipt busy
best fits wt3. L10, the third PreToolUse, took 1,883.84 ms against the
1,800 ms native budget. Duration includes launch and teardown. No sample
identifies that call, orders the writes and refusals, proves one continuous
pin, or timestamps publication. Do not infer the cause on R9 or clear or
replay a write whose effect is unknown. The independent Start miss warrants
separate attention.

## Reading `counts517` (read in source code, `1efeab216047`)

Join `baseline[i].id` to `roots[].worktree`, not array position. `counts517`
is cumulative per receipt book, reset on replacement, not per session.
History and private books are not in the live rows. These are relaxed u32
increments, not an atomic snapshot. `joinStats` and `before` were all zero.
`postStop[0].stats` and `preStop` agreed for each root, with the same sampled
server and registrations throughout. No mid-session sample. Largest saved
compact stress Stats payload 9,780 bytes, below 2 MiB. Overhead can still
affect timing. See `service/registry.rs`, `rust/shims/client/socket.mjs:103–119`,
`bench/bridge.mjs:46–69` and `bench/paired-cell.mjs:223`.

Zero-based order from `receipts/counts.rs`:

```text
 0 start_open_ok start_open_refused enrolled in_turn_open repeat_open
 5 start_collect start_offer batch_collect batch_offer
 9 preflight_ok preflight_writing writing_busy other_slot_busy
13 driver_busy driver_conflict driver_unavailable driver_other
17 news_project news_project_ok news_text news_offer news_silent
22 offered negative positive vote_settled vote_ambiguous
27 silent_writing silent_settled silent_ambiguous enqueue_rejected finished
32 registration_paid delivered_contact
34 main_applied main_guard_miss main_ambiguous main_rollback main_no_ticket
39 side_applied side_miss side_ambiguous side_rollback side_no_ticket
44 turn_applied turn_miss turn_ambiguous turn_rollback turn_no_ticket
```

Start/batch header counts are Claude only. `start_open_ok` counts successful
live Start requests, not new bindings. `enrolled` counts actual new receipt
slots across the book, not unique sessions. `repeat_open` counts successful
reopens with registration still owed. Driver errors exclude earlier routing
and later fence checks. `no_ticket` includes pre-submit errors.
A settled vote may carry a side result. `delivered_contact` counts an
applied Main contact mark. Neither it, a prepared text, an offer nor a vote
proves receipt by a user. JSONL records what the harness recognized.

[meta]: ../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-1efeab216047-default-AMD-EPYC/meta.json
[harness]: ../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-1efeab216047-default-AMD-EPYC/harness.sha256
[score]: ../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-1efeab216047-default-AMD-EPYC/scorecard.md
[cell]: ../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-1efeab216047-default-AMD-EPYC/cells/stress@rust-1efeab216047/cell.json
[wt3]: ../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-1efeab216047-default-AMD-EPYC/cells/stress@rust-1efeab216047/session-wt3.jsonl
[wt5]: ../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-1efeab216047-default-AMD-EPYC/cells/stress@rust-1efeab216047/session-wt5.jsonl
