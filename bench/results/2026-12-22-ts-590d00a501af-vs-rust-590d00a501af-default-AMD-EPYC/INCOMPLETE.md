# 032-435: candidate 9 missed SessionStart binding and seven pushes

**Hold.** [Failed scorecard](scorecard.md), exit 1. The first Rust stress
leg reached all six sessions, but wt5 had no SessionStart binding text.
Only its first break was pushed. Three later failures and four recoveries
never appeared in the recorded hooks. All six broad waits also timed out.
The live and closed checks passed later. Those passes do not repair the
missed notifications or establish timely verdicts. None of the beta.7
stress exceptions covers this result.

Worker @1825.191 for @1825, Squawk job `r9-load`. Fresh default four-vCPU
Boat, default profile, separate from `r9-ref` and `r9-wt`. [Both inputs](meta.json)
0.2.0-beta.7, same clean stamped HEAD. Before launch `git diff --exit-code`
against the stamp was empty for `bench/*.sh`, `bench/*.mjs` and
`rust/shims/client/socket.mjs`. Verified all 29 disk blobs including the
shim staged as `clone-socket.mjs`. [SHA-256 manifest](harness.sha256)
relative to repository root. No workload, budget, scoring or harness change.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref 590d00a501afe8b07e31dfb26066639193de36ab --rust 590d00a501afe8b07e31dfb26066639193de36ab --steps 24 --repeat 3 --cells load-50,stress
```

## Load-50: three complete pairs

All six exits 0. Matching edits and baseline/final keys. Rechecked
`checkSession`: no errors in 144 steps, 48/48 pushes, 500 current passes
at each revision 19 broad wait. All six stops exited 0, stores closed,
integrity and impact 500 passed. Rust wt0 `statsBusy` r1/r2/r3: **0/0/0**.
TS has no such poll. Matched means, TS to Rust: score 74 to 90, status
p95 287 to 73 ms, broad verdict 202 to 84 s, but PostToolBatch p95 258
to 657 ms. No 15-point score drop. R6 `20dc2fd4fe` also passed load-50.
R7 and R8 never reached it. No stress score here.

## First Rust stress startup

[Cell](cells/stress@rust-590d00a501af-r1/cell.json): 100% CPU load,
2.56% steal. Six start exits 0. wt0 cold checkpoint exit 0 in 129.012 s.
All six settle statuses 0 with 500 current files each at revision 0.
All five peers inherited 500 each with zero local runs. No Busy observed.
Times in seconds from each spawn. Intervals bound observations, not commits.

| wt | Inventory | First result | Settled | statsBusy |
|---|---|---|---:|---:|
| 0 | 17.658–17.863 | 66.013–66.247 | 130.517 | 0 |
| 1 | 13.702–13.927 | 13.702–13.927 | 17.099 | 0 |
| 2 | 11.986–12.197 | 11.986–12.197 | 14.682 | 0 |
| 3 | 12.441–12.701 | 12.441–12.701 | 15.618 | 0 |
| 4 | 12.452–12.722 | 12.452–12.722 | 15.343 | 0 |
| 5 | 13.491–13.739 | 13.491–13.739 | 16.184 | 0 |

R4 and R5 failed before sessions on missing or invalid clone Stats at
peer 4, not a proven Busy. R6, R7 and R8 reached sessions with zero Busy
counts. A successful settle is not proof of hook registration.

## Delivery: 41 of 48, all seven misses in wt5

All six session processes exited 0. The 701 hooks exited 0 with empty
stderr, maximum 1,859.64 ms. wt0–4 registered at SessionStart in
410/427/598/825/572 ms and matched 40/40 break and recovery checks.
`checkSession` on their logs flagged only the broad waits. On wt5 it also
reported `no SessionStart binding`, seven missing deliveries and the same
seven failed push checks. These are not fourteen separate misses. The
[driver error](cell-stress@rust-590d00a501af-r1.log) and scorecard keep
both diagnoses. The scorecard also rejects the nonzero leg exit. Rechecked
`noticeValues` from `bench/summarize.mjs` directly on the six session logs:
zero false alarms, unnamed, wrong-test or wrong-session failure notices.
That check covers observed notices, not the absent ones. The legacy
`cellValues` reader cannot read paired memory data (`maxDaemonBytes`).

[wt5 lines](cells/stress@rust-590d00a501af-r1/session-wt5.jsonl), one
unchanged recorded session ID. L1 SessionStart exit 0 in 942.169 ms,
`delivered: false`, `text: null`. L4 first PostToolBatch, 4,323 ms after
L1, printed `SQUEAL · registered at revision 0` and `0 of 500 test files
are current`. It does not satisfy the SessionStart gate. L13, +41,119 ms
from L1, reported `18 checks changed (18 tests) at revision 3`. All 18
`PASS -> FAIL` lines named `test/m{135,146,147}.test.ts`, each `mN > case
0` through `case 5`. First: `test/m135.test.ts > m135 > case 0`, expected
527 to be 526. The named source pull confirmed all three current failures.

The repair at L15–70 selected those same three files. All 54 PostToolBatch
calls exited 0 without text. L16 and L17 took 1,834 and 1,841 ms; L69
ended 60,293 ms after L15. Only **after** the push window did the driver
ask `status --wait 60000 src/m135.ts --json`. The CLI took 206.8 ms
(192 ms waited), confirming all three current passes at revision 4.
This does not show when they became current. No repair title arrived.
There was no further hook text at all after L13, including PreToolUse
and Stop L466. No evidence of later recovery or reordered delivery in this
session. No inference about unrecorded offers, votes or internal session keys.

All wt5 hooks (441, including 420 PostToolBatch) retain exit, duration,
stderr and text in the linked rows. Lines below span PreToolUse through
step result. SHA prefixes are edited `src/mN.ts` bytes, **not** per-file
result keys, which the log lacks. Times in ms from edit. Pull start is
estimated as `verdictMs - ms`, not a timestamp from the daemon. Only step
3 pushed, at +5,445 ms. All eight pulls settled at the correct verdict.

| Step | N | Rev | SHA-256 | Lines | Posts | First post ms | Last post after pre ms | Pull start | Verdict | Exit / result | Files |
|---|---:|---:|---|---|---:|---:|---:|---:|---:|---|---:|
| 3 break | 135 | 3 | 2c86546c155e | 10–14 | 3 | 1816.8 | 5449 | 5445.4 | 5730.7 | 1 / fail | 3 |
| 4 fix | 135 | 4 | caeb61a68c6d | 15–70 | 54 | 1834.1 | 60293 | 60292.9 | 60499.8 | 0 / pass | 3 |
| 8 break | 223 | 7 | aa8f284551ee | 78–137 | 58 | 45.9 | 60593 | 60589.8 | 62712.2 | 1 / fail | 1 |
| 9 fix | 223 | 8 | 2d4e74a69002 | 138–197 | 58 | 45.1 | 60434 | 60431.0 | 60763.0 | 0 / pass | 1 |
| 13 break | 73 | 11 | 4181da3a7e16 | 205–265 | 59 | 55.5 | 60968 | 60966.2 | 61196.4 | 1 / fail | 1 |
| 14 fix | 73 | 12 | f9b5a2cc9257 | 266–326 | 59 | 38.5 | 60427 | 60429.6 | 60753.1 | 0 / pass | 1 |
| 18 break | 413 | 15 | f6ae97e78e6a | 334–394 | 59 | 60.0 | 60517 | 60517.0 | 60747.2 | 1 / fail | 1 |
| 19 fix | 413 | 16 | 777b3cd6d416 | 395–455 | 59 | 50.7 | 60372 | 60371.8 | 60507.0 | 0 / pass | 1 |

In saved controls wt5 registered on the first hook and matched all eight
pushes. Step 4 recovery for the same edit hashes: TS main/R1 in 3,976/2,514
ms, Rust R6/R7/R8 in 2,392/3,123/2,160 ms. This run is worse on delivery.
The machines differ. Neither a specific code regression nor a cause follows.

## Six failed broad waits

Each step 23 selected `src/core.ts` and exactly `test/m0.test.ts` to
`test/m499.test.ts` at revision 19. All timed out with exit 3 and result
`none`. No wrong settled verdict in the earlier 108 edits. `complete`
describes selection, not execution. Separate cutoffs: wt5's broad edit
started about 295 s after wt4's, not six simultaneous edits.

| wt | Wait ms | Reason / complete | Current pass | Running | Other pending | Stale pass |
|---|---:|---|---:|---:|---:|---:|
| 0 | 300000 | pending / yes | 204 | 0 | 296 | 0 |
| 1 | 300000 | unsynced / no | 204 | 200 | 96 | 0 |
| 2 | 300000 | pending / yes | 204 | 0 | 296 | 0 |
| 3 | 300000 | pending / yes | 404 | 0 | 96 | 0 |
| 4 | 300002 | pending / yes | 204 | 0 | 296 | 0 |
| 5 | 300191 | unsynced / no | 204 | 200 | 0 | 96 |

wt5's 96 stale passes were **not** proven pending. They exactly match
stderr `Stale` and have no overlap with `Current`. All 114 edit hashes,
including the following six broad hashes in root order, matched TS main
and R1 and Rust R6–R8. Rechecked the actual selections and revisions.

```text
f860ee688b9dc47a9c492bf34f224fae17eba48c418bdfd2e2bdde4022dfe440
4ca8bdc60d23fdc512ece81285600c822aab2776ed7abd53a579716d016c886a
e452288db50476c754d90122c22fdf4e460c6f58ecefe5b059252b5e6e569dcf
1686d075c602baaf6ca0c3260c4b2feba94410d2b7494ddc3b39c93ee75664ae
d487fd1cce6548b0ea29fad6b499e6c6c8f58777ace5923e83b46fe73928417a
d2f0059538f5f8ea7d69a9df178c38075d39e5aab326acc2b585d2a841ccbd07
```

## Later proof and shutdown

No live or closed miss. No further test request. The live proof passed
within the follow-up window. The closed copies then proved all 3,000
files current at revision 19, 21,000 passing checks, none inherited,
including all previously stale paths. Not proof of completion at cutoff.

The same owner and six root registration IDs appear at join, before the
sessions, after the last hook Stop and before CLI stops. No snapshot at
step 4. wt5 host PID 144951. Post-Stop `consumers` 1, `consumer_views`
18 and `transitions` 2,088 are aggregate rows, not receipts. wt5 Stats
`notifications` 72, `latest` [2088,16] at both last observations do not
prove delivery. No Rust daemon log or individual consumer history saved.

At the last hook Stop, wt0–4 `trace.executedFiles` were 500 each, wt5
204 and executing, 3/3 slots charged. At preStop all six showed 500 and
0 slots charged. These are not verdicts. [Samples](cells/stress@rust-590d00a501af-r1/samples.json)
show the last wt5 runner child at +60.121 s, serial stop clients at
+65.795 to +67.431 s. Stops all exit 0, none killed, 205/191/371/206/364/374
ms. Owner PID 137483 absent by +67.431 s. Final sample empty. Zero owner,
cleanup, writer, ambiguous or maintenance failures. Main writer max hold
617,557 µs. Stores closed, all three integrity checks OK, zero foreign key
violations, impact exit 0 covering 500. No evidence of active execution
at CLI stop like R8.

| First stress leg | Current passes at cutoffs | Follow-up |
|---|---|---|
| TS main `5ccbbc7cc169` | 4/4/4/81/4/4 | two earlier break timeouts, daemon loss in idle |
| TS R1 `f5d84456cfeb` | 4/4/4/105/4/4 | daemon loss in idle, no Rust stress |
| Rust R6 `d4861524bc` | 404/404/404/404/204/204 | live and closed pass |
| Rust R7 `b71eb077bf` | 399/404/204/404/204/204 | live wt5 m0 pending miss, closed pass |
| Rust R8 `ecc5038819` | 404/404/204/404/204/204 | both missed pending wt4 m17 during active shutdown |
| Rust R9 | 204/204/204/404/204/204 | live and closed pass, binding and push failures |

Earlier TS controls never reached the later checks. Rust R6–8 all matched
48 pushes. R9 p500 baseline key digest `a41c1bd9` differs from their
`a356a64f` despite matching TS bundle, launcher and recorded dependencies.
No claim of identical keys, speed or cause across schedules. Neither 45436,
58756, 62579 nor 66144 excuses this failure.

**R9 TS stress wt0: unmeasured.** [Fail-fast](PARTIAL) left Rust r2/r3
and all TS stress legs unrun. No TS startup, progress or result to compare
with R2's unwaived 600 s startup timeout (exit 3, 200 finished, 200 running,
100 queued). No retries.
