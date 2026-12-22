# 032-435: candidate 8 Rust stress failed the closed check

**Failed, exit 1.** All six broad edits timed out. The 120 s live check
and the closed copy both failed on wt4 `m17`, pending at the cutoff.
Unlike candidates 6 and 7, there is **no proof of 3,000 current passes**.
Decisions 58756 and 62579 require that proof. Clean shutdown and database
integrity do not replace it. No matching TS stress leg ran here. No rerun.

Worker @1825.186 for @1825, Squawk job `r8-hooks`, one fresh four-vCPU
default Boat, default profile. Stamped HEAD and [both inputs](meta.json)
were the same 0.2.0-beta.7 commit. Before launch the checkout was clean
and `git diff --exit-code` for `bench/*.sh`, `bench/*.mjs` and
`rust/shims/client/socket.mjs` against that commit was empty. Verified
all 29 on-disk blobs, including the shim copied as `clone-socket.mjs`.
[SHA-256 manifest](harness.sha256), paths from repository root.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref b20115f15dd4ced4b2f3acc513bb041ed8b76a44 --rust b20115f15dd4ced4b2f3acc513bb041ed8b76a44 --steps 24 --repeat 3 --cells ref,stress
```

Separate machine and build from [the scheduler failure](../2026-12-22-ts-b20115f15dd4-vs-rust-b20115f15dd4-default-AMD-EPYC/INCOMPLETE.md).
Same Rust archive and TS bundle and launcher. Rust binary hashes differ:
`4b43e4ba5301` here, `b91343f38944` there. No pooling across machines.

## Reference

All six legs exited 0 with matching edit, baseline and final key hashes.
`checkSession` on the retained rows found no errors in 144 steps. All 48
break and repair pushes matched. Every broad wait returned 500 current
passes at revision 19. First pair, edit to verdict: TS 48.170 s, Rust
55.553 s. All stops exited 0, stores closed and integrity and offline
impact passed. Rust wt0 `statsBusy` by repetition: **0, 0, 0**. TS has
no such poll.

[Matched means](scorecard.md), TS to Rust: score 87 to 91 (overlapping
ranges), broad verdict 44 to 49 s (overlap), status p95 175 to 52 ms,
PreToolUse p95 89 to 128 ms, PostToolBatch p95 125 to 342 ms. No 15-point
score drop. The better mean score hides slower hooks. No stress score.

## First Rust stress startup

[Cell](cells/stress@rust-b20115f15dd4-r1/cell.json): six `start` exits 0,
wt0 cold checkpoint exit 0 in 93.229 s. Six last settle statuses exited
0, each 500 current at revision 0 with no pending, stale or unknown files.
Every peer inherited 500 and executed none at join. No Busy or second
Busy-triggered read. Seconds from each spawn, not commit timestamps:

| wt | Inventory | First result | Settled | statsBusy |
|---|---|---|---:|---:|
| 0 | 16.877–17.079 | 44.650–44.857 | 94.607 | 0 |
| 1 | 8.670–8.893 | 8.670–8.893 | 10.959 | 0 |
| 2 | 6.880–7.118 | 6.880–7.118 | 8.961 | 0 |
| 3 | 6.103–6.339 | 6.103–6.339 | 8.425 | 0 |
| 4 | 7.616–7.830 | 7.616–7.830 | 9.226 | 0 |
| 5 | 7.790–8.015 | 7.790–8.015 | 9.984 | 0 |

Candidates 4 and 5 settled wt0 in 92.814 and 94.901 s, then failed on
missing or invalid clone Stats at peer 4 before sessions. Neither captured
the reply. Do not classify it as Busy. Candidates 6 and 7 reached sessions
like this run, with zero Busy replies and wt0 settled in 87.140 and 81.356 s.

## Six timeouts, not six failed test verdicts

Six session processes exited 0. `checkSession` on the saved logs returned
only `wrong or late broad 23` per root. All 108 earlier edits had correct
verdicts. All 24 break and 24 repair push checks matched. All 302 hooks
exited 0, maximum 1,780.1 ms. Each step 23 selected `src/core.ts` and
exactly `test/m0.test.ts` through `test/m499.test.ts` at revision 19.
All returned `timeout`, exit 3, result `none`, no failed or unknown files.
Separate cutoffs. `complete` concerns selection, not execution.

| wt | Wait ms | Reason / complete | Current pass | Stale pass | Running | Other pending |
|---|---:|---|---:|---:|---:|---:|
| [0](cells/stress@rust-b20115f15dd4-r1/session-wt0.jsonl) | 300082 | unsynced / no | 404 | 96 | 0 | 0 |
| [1](cells/stress@rust-b20115f15dd4-r1/session-wt1.jsonl) | 300078 | unsynced / no | 404 | 96 | 0 | 0 |
| [2](cells/stress@rust-b20115f15dd4-r1/session-wt2.jsonl) | 300015 | unsynced / no | 204 | 0 | 0 | 296 |
| [3](cells/stress@rust-b20115f15dd4-r1/session-wt3.jsonl) | 300000 | pending / yes | 404 | 0 | 0 | 96 |
| [4](cells/stress@rust-b20115f15dd4-r1/session-wt4.jsonl) | 300000 | pending / yes | 204 | 0 | 0 | 296 |
| [5](cells/stress@rust-b20115f15dd4-r1/session-wt5.jsonl) | 300000 | pending / yes | 204 | 0 | 200 | 96 |

Checked paths, not just totals. For wt0 and wt1, each set of 96 JSON
`stale` entries had a prior `pass` and no retained reason. Each set exactly
matched stderr `Stale`, with zero overlap with `Current`. No stale pass
was presented as current. The suggested retry was not invoked. Those
paths later passed the closed check. They are **not** the wt4 miss.

Step 23 SHA-256, wt0 through wt5:

```text
f860ee688b9dc47a9c492bf34f224fae17eba48c418bdfd2e2bdde4022dfe440
4ca8bdc60d23fdc512ece81285600c822aab2776ed7abd53a579716d016c886a
e452288db50476c754d90122c22fdf4e460c6f58ecefe5b059252b5e6e569dcf
1686d075c602baaf6ca0c3260c4b2feba94410d2b7494ddc3b39c93ee75664ae
d487fd1cce6548b0ea29fad6b499e6c6c8f58777ace5923e83b46fe73928417a
d2f0059538f5f8ea7d69a9df178c38075d39e5aab326acc2b585d2a841ccbd07
```

## Progress during the follow-up check and shutdown

The last session Stop hook was wt4, about 0.33 s after its timeout. No
new test request. The harness read existing evidence for up to 120 s.
The [live check failed](cell-stress@rust-b20115f15dd4-r1.log) on
`60c94b4479ddf6b0/m17 revision 19`. `baseline[4].id` identifies wt4.
`test/m17.test.ts` was `pending`, reason `pending`, in its selection.

Join the two Stats snapshots to those baseline IDs. From `postStop[0]`
to `preStop`, at revision 19, `trace.executedFiles` in wt0–5 order rose
from **404/404/204/404/204/404** to **500/500/500/500/404/500**. In
`registration/trace.rs`, this counts current known entries from this
engine incarnation at an eligible observation. It can lag. It is neither
a cumulative execution counter nor proof of passing results on disk.

For wt4, `observation.atMs` advanced from 737807 to 858601, coverage
commits from 69 to 70. `pending` was false at both samples. `running`
and `executing` went from false to true. Only wt4 was executing before
shutdown, with 3/3 local slots charged across the clone. No owner, cleanup
or writer failures, ambiguous writes or maintenance errors reported.

[Samples](cells/stress@rust-b20115f15dd4-r1/samples.json) relative to
`lastStop`, seconds. The sampler can miss short processes. Each interval
below is first to last sighting, not exact spawn and exit times.

- Under wt4 host PID 129056, 200 children at +27.345 to +58.351, then 39
  at +116.788 to +122.825. These are processes, not test identities.
- `bench/bridge.mjs` runs CLI stops serially. First client seen +121.000.
  The fifth, PID 183109, was visible +122.423 to +123.028. A wt4 child
  was still visible at +122.825 and its host at +122.929. This supports
  work in flight at shutdown, not a continuous stall. It does not show
  which file ran or whether shutdown interrupted a particular result.
- Six exits 0, none killed, durations 310/387/331/347/731/283 ms. Owner
  PID 122899 last seen +123.230, absent +123.333. Final sample empty at
  +123.361. `closed: true`. Store, code and lint integrity OK, zero foreign
  key violations.

## Closed proof failed separately

`offlineImpact` checked private closed copies and again failed on wt4
`m17` at revision 19. No `final` array, final key hashes or impact timing.
The order of `verified` in `bench/paired-start.mjs` and `testProof` in
`bench/evidence.mjs` bounds what both failures establish:

- Both reached wt4, so wt0–3 passed the full checks in order: 2,000
  current files, 14,000 passing checks, witnesses and coverage at revision
  19. This includes all 192 stale path observations in wt0 and wt1.
- The numeric path loop reached `m17`, so wt4 `m0` through `m16` had valid
  current passing rows. Six were pending at cutoff (`m0`, `m1`,
  `m4`, `m11`, `m12`, `m15`). The
  error means `m17` did not qualify, not necessarily that no row existed.
  The loop threw **before** wt4 witness, coverage and code checks.
- No complete proof for wt4 beyond that prefix or for wt5. The error
  identifies the first miss only. Do not infer one missing file, or 96,
  or assume wt5 passed because its trace showed 500. Other misses cannot
  be ruled out. No proof of permanent loss, recovery on restart or exact
  publication times. No extra probes.

## Earlier first stress legs

Compared saved session rows. Every run below used the same six broad
hashes, exact paths, revision and no-verdict timeouts. All 114 edit hashes
matched per run. Different machines and schedules. This compares symptoms,
not speed or cause.

| Run | Current at individual cutoffs, wt0–5 | Later evidence |
|---|---|---|
| TS main `5ccbbc7cc169` | 4/4/4/81/4/4 | two earlier break timeouts, daemon loss during idle |
| TS candidate 1 `f5d84456cfeb` | 4/4/4/105/4/4 | daemon loss during idle, Rust never ran in stress |
| Rust candidate 6 `d4861524bc` | 404/404/404/404/204/204 | live check passed, closed 3,000 current |
| Rust candidate 7 `b71eb077bf` | 399/404/204/404/204/204 | live miss wt5 `m0`, closed 3,000 current |
| Rust candidate 8 | 404/404/204/404/204/204 | live and closed miss wt4 `m17` |

Candidate 6 wt3 had 96 stale passes labeled as such, like wt0 and wt1
here. Its other noncurrent files and all candidate 7 noncurrent files
were pending. Baseline key hashes matched across all three Rust runs.
Unlike candidates 6 and 7, the closed proof here failed. Neither TS
control reached the later result checks. They do not prove a matching TS
closed miss. The R8 `size-l` control is a different workload.

**TS stress wt0: unmeasured.** The [driver](run.log) stopped at Rust r1.
[Five missing legs](PARTIAL): Rust r2/r3 and every TS stress repetition.
No TS startup, progress or result to compare to candidate 2's unwaived
600 s startup failure (exit 3, 200 finished, 200 running, 100 queued).
Decision 45436 concerns only TS broad timeouts and consequent idle exits.
