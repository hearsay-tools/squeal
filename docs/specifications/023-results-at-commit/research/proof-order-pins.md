# Proof procedure: pins for two order rules

Design for the "Proof procedure" piece of the architecture recount of 2026-12-01 (`../../011-core/research/architecture-recount-2026-12-01.md`), lane V, coordinator 66d49005. Recounted on main at `b4f1e640a4` by one read-only explorer; nothing was run. Row 023-106.

The human, 2026-12-01 (task 8e9f68fe): tests for the two step-order rules nothing pins; `prove()` stays one CLI function. Tests and docs only.

## Recount

`prove()` is `src/cli/proof.ts:152-246`. Its steps, in the order the code takes them:

| # | What | Where |
|---|---|---|
| 1 | The green side opens: on the commit daemon when the proof has no condition and no repeat (D7.6), else in a temporary checkout | `withGreen`, `:166` |
| 2 | The named files the green side keyed; none ends the proof | `:179-180` |
| 3 | The changed paths and each file's changed imports (D5.2) | `:185-194` |
| 4 | The stop: files D5.2 stops prove nothing; all stopped ends the proof | `:196-198` |
| 5 | The case, given or worked out; a usage error ends the proof | `:200-201` |
| 6 | The admitted files are asked of the commit daemon's green side | `open.admit`, `:203` |
| 7 | The red side: its checkout, its keys, its stored result or its run | `sideOf`, `:204-206` |
| 8 | The files whose red side failed on red evidence (row 023-22) | `:208-211` |
| 9 | The green side decides for those files: it waits for the daemon's result, or runs in the call | `open.run`, `:212` |
| 10 | Under a condition, the control run: the red side once more without the conditions (lessons P9) | `:214-223` |

Read in source code. What each order rule rests on:

| Rule | Source | Held today by |
|---|---|---|
| 6 after 4 and 5: a stopped proof asks the commit daemon for nothing | review `../reviews/0.1.597.md` B2 | `test/cli/proof-green-review.test.ts` ("B2: a proof D5.2 stops asks the commit daemon for no green run"), `proof-dormant-wake.test.ts` |
| 6 before 7: the ask goes out before the red side's checkout is made, so the commit daemon installs and runs while red runs | the same review's repair line, re-review `../reviews/0.1.597-rereview.md` ("Admission still precedes the red run") | a comment (`proof.ts:202`, `proof-green.ts:149-151`). Inferred: `commit-side-pins-proof-moments.test.ts` ("rStored", budget 0.25 s) would fail by timing if the ask came later, which is not a pin |
| 9 after 8: green decides only after red evidence | row 023-22 | `proof-control.test.ts` case 3 (`greenNotRun: "red passed: nothing to prove"`), the green-daemon tests |
| 10 after 9: a short budget cuts the control run, not the verdict | `../tasks/023-20-notes.md:10`; lessons P9 names the control run, not its place | a comment (`proof.ts:213`). Inferred: no test fails when the control run moves before green; the run counts and verdicts of `proof-control.test.ts` do not depend on the order |

None of the four is in `spec.md`.

## Decisions

Each is the coordinator's; they touch tests and docs only.

1. **Observe the order by what the command already takes, with no new seam.** `prove()` has no event log and gets none: a log added for a test is a seam with one adapter. The commit daemon is injectable (`options.daemons`; `mockDaemons` has `onAsk`), and every temporary checkout calls `options.install` before it is keyed or run. A test file can append to a path from its environment (`proof-repeat.test.ts` does, with `PROOF_COUNTER`).
2. **Rule "6 before 7": one real checkout.** `mockDaemons` with `onAsk` pushing `"green ask"`, and an `install` that pushes `"red checkout"` before it links. Green is the stand-in daemon, so the red side's checkout is the only real one. The red side is not seeded, so it does run. Expected log: `["green ask", "red checkout"]`. The install comes before the red side's keys and its run, so the pin is stricter than "before red runs" and equal to today's code.
3. **Rule "10 after 9": the three checkouts a conditioned proof needs, no more.** A proof under a condition reads no side from the store, so green, red and control each make a checkout; that is the floor. The test file appends one line per run to `PROOF_LOG`: which version it is and whether the condition holds. Expected: red's line, green's, then the control's. Whether this extends the `--repeat` case of `proof-control.test.ts` or is a new case is the worker's call, by whether the write changes that case's `stored` assertions.
4. **Each pin is shown to fail on the swap.** The worker moves the line in `prove()`, runs the pin, records the failure, restores the line. The final message carries both outputs. `git diff` on `src/` is empty at the end.
5. **The spec gains the four order rules, the two pinned here and the two already pinned**, as D5.7, with a pointer from D7.6. A rule held by a comment in a 100-line function is found by whoever edits that function and by nobody who reads the spec.

## Not in scope

Moving the procedure into the core (the recount's option c): it needs a fake side session, run, clock and git seam, and the human chose tests only. The per-file side rules are `src/core/commit-side/side.ts` since card 3.

## Row and counts

| Row | What | Done when |
|---|---|---|
| 023-106 | pins for "the green ask before the red checkout" and "the control run after green" | two tests, each failing when its line in `prove()` is swapped; no change under `src/` |

| Count | Before | Target |
|---|---|---|
| Order rules of `prove()` with no test | 2 | 0 |
| Order rules of `prove()` in `spec.md` | 0 of 4 | 4 of 4 |
| Real checkouts the two pins add | | 1 for the first; 3 or 0 for the second |
