FAIL `8183f319444ce43cdc55e3e6b3793d6aed528e8d`: 1 proven blocker, 0 should-fix, 0 nits.

First-round verdict: FAIL `98a1d750804d48e71b7cc905c3ff6c7210b4e94e`: 1 proven blocker, 0 should-fix, 0 nits.

Independent review of row 032-1110 part 3 against base
`acb98be80cde3c0bfd7cff693e629c79e04c4b87`.

## What is not tested

The independent real-run probe drives the public `WorktreeEngine` with real
Vitest 5.0.3. It does not exercise CLI transport, daemon persistence, hook
delivery, a remote provider or an installed package. The randomized model is
an abstraction of the queue, not the Rust engine or a timing proof. It cannot
establish fairness or correct key construction. Multi-project, multi-group,
Jest, node:test and pytest experiments have not been run by this reviewer.
The large-file probe does not establish that the same cut flight stayed
active for more than two seconds. Its `late_cut` flag means any execution
was observed after 2.5 seconds; it does not identify a flight. Its per-edit
clocks are not revision-fenced, and a zero second-edit time can read the
previous revision. These values are diagnostics, not latency evidence.
The branch-switch scenario changes a branch name at the same commit, so it
does not cover a content-changing checkout. Exclusion, changed group
ownership, a hung cut, commit fairness, `run --all` and remote wake remain
experimental gaps. B1 uses a separate held-cut probe with explicit preconditions.

No host Squeal command was issued: the brief forbids using its real store.
No local full suite, macOS or boat.dev run was requested.

## Inputs and verification

- `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD`: at entry,
  `98a1d750804d48e71b7cc905c3ff6c7210b4e94e`, matching the candidate.
- `GIT_NO_REPLACE_OBJECTS=1 git fetch origin cez/60735288-edit-one`: success.
- `GIT_NO_REPLACE_OBJECTS=1 git diff --check <base>..<head>`: exit 0.
- Dependencies were installed by the cockpit with
  `pnpm install --frozen-lockfile`; not repeated on this host.
- Exact-head available CI: Private material `52417995413`, success. No
  exact-head full-suite CI result was available in this branch's run list.
- Initial independent Linux run `52424139559`, probe commit `b141f2e7a4` on
  `cez/60735288-rev-one-probes`. Each experiment uses either the candidate's
  production code or base `first.rs`. Review-only tests and workflow are
  separate from the candidate. A dedicated job checks out the exact candidate
  for lint, typecheck and build. All passed; `git status --porcelain`
  printed nothing after build. Lint: "Checked 5668 files in 11s. No fixes
  applied." Typecheck and build exited 0.
- Superseded dispatches `52423374675` and `52423723243` never created jobs.
  Normal cancellation said completed despite queued status; force-cancel
  returned HTTP 409, "Cannot cancel a workflow run that has not been queued
  yet." No result is claimed from those runs.

## B1: a retained pick holds up an intervening named request

**Proven, blocking.** `rust/crates/squeal-engine/src/assembly/first.rs:207`
through the fallback at line 218, with the explicit request entry points in
`assembly/groups.rs` (`request_local`, line 157). This is new in the range.

The brief's invariant 2 says the pick is dropped when `squeal run` intervenes.
The existing named-demand contract is stronger about the observed request:
011 C4 says, "A test file a named wait promoted goes before every other class
of the first group while the promotion lasts"; C15 says the daemon runs the
files the agent waits for sooner.

Use the branch-only `discovery::review_manual::named_wait_during_late_cut`
probe, whose production inputs are exactly base or candidate `first.rs`.
It runs real Vitest on Node 22.19.0, with three test files. In an isolated
`/data/review/repo`, `leaf.test.mjs` (A) imports `leaf.mjs`; its edited run
waits on `/data/review/edit-gate`. `other.test.mjs` (B) is fast and unchanged.
The background run remains unsaved while its completion frame is held.

1. Start a background run of all three files. While it runs, publish a
   listing caused by an unrelated note.
2. Edit `leaf.mjs` from 1 to 2. Keep the old completion held beyond the
   two-second limit. Assert a whole publication is ready and still executing,
   and B has no current result.
3. Request B with `e.request([B], now + 30000)`, the normal promoted named
   request. Then release the old completion.
4. Keep edited A blocked for four seconds. Observe B, partial inventory and
   A's entry time. Release A, drain, and check both files are current.

Raw values, read from run `52424512767` before assigning the verdict:

```text
REVIEW_MANUAL side=base b_before_release=true b_ms=Some(75) a_ms=Some(262) partial=false elapsed_ms=4000
REVIEW_MANUAL_END side=base b_current=true a_current=true elapsed_ms=4061
REVIEW_MANUAL side=head b_before_release=false b_ms=None a_ms=Some(158) partial=true elapsed_ms=4001
REVIEW_MANUAL_END side=head b_current=true a_current=true elapsed_ms=4127
```

B is settled in 75 ms on base. On head it remains non-current through the
whole four-second hold. The result is not lost, and no wrong pass was
observed, but the new fallback makes the normal named request depend on an
unrelated slow edited test. A deadline under four seconds can now miss where
base already has B's result.

Cause: the request does not clear `after_cut`. `edit_is_due` also admits
named work, so it does not prove that the saved pick may still outrank the
request. The resumed first part contains A alone. Publishing it uses
`Scheduler::set_aside` for B; the old cut result cannot settle B until the
whole inventory is restored after A ends.

**Bounded fix:** invalidate the retained pick on intervening explicit/named
demand, or otherwise prevent its replay from putting newly requested work
aside. Preserve the existing fresh-list/key requirements. Keep this probe as
a regression: B must become current while edited A stays blocked. Cover the
actual `run` entry points as well as `request`, including all/group/forced
requests. Re-review the resulting SHA against this finding and its delta.

## Mutation C

Run `52424512767`, Node 26.13.0. Every mutation script asserts that the source
replacement changed the text. A nonzero compile exit is rejected as a kill;
the job requires an actual `test result: FAILED` line. Raw test results:

| Mutation | Named red test | Actual result |
| --- | --- | --- |
| Keep pick over new edit | `review_pending_pick_dropped_on_edit` | 1 passed, 1 failed; exit 101 |
| Keep pick over `again` | `review_pending_pick_dropped_on_again` | 1 passed, 1 failed; exit 101 |
| Remove fallback eligibility checks | `a_stop_drains_the_cut_and_a_restart_has_no_pick` | 0 passed, 1 failed; exit 101; `!e.partial_inventory()` |
| Never take saved pick | `a_late_cut_still_gives_the_edit_its_first_part` | 0 passed, 1 failed; exit 101; "the cut was saved before the edit" |
| Unmutated lifecycle control | both `review_pending_pick_dropped_*` | 2 passed, 0 failed; exit 0 |

The exact candidate's seven `discovery::cut_wait::late::` tests also passed
on Node 22.19.0 in the focused job: `7 passed; 0 failed`, 56.68 s. They cover
a second save, a different edit, gone/renamed files, branch switches, a wide
edit, and stop/restart. They do not cover B1's intervening named request.
The first two mutation tests inspect the private lifecycle state directly;
they establish clearing, not end-to-end scheduler liveness.

The earlier integration-probe build in `52424139559` failed because the
probe read `e.status()` after consuming `e.shutdown()`. Its piped command
masked that compile failure. No integration result or engine-mutant kill is
claimed from that attempt. The corrected probe snapshots before shutdown,
uses `pipefail`, and requires named failed tests for the mutations.

## Real Vitest A: final-result comparison, with timing limits

Two independent comparisons ran on GitHub Ubuntu 24.04 with Node 26.13.0,
real Vitest 5.0.3, 60 files, `isolate: false` and two Vitest workers. A plain
Vitest process then ran each round's final tree and the probe compared every
reported file's outcome with the engine's stored outcome. The engine wait
also required every listed file to be current and the whole inventory ready.
Deletion has 59 files; the other final trees have 60.

`cargo test --locked -j 4 -p squeal-engine --test assembly
 discovery::review_one::review_a_sixty_files -- --ignored --nocapture
 --test-threads=1` was run with each side and shard. The base side replaces
only production `first.rs` from the exact base SHA; head uses the candidate's
production sources. No product implementation was changed by the reviewer.

The first comparison, `52424512767` at `a69f13e120`, completed 60/60 rounds
per side, with 0 unfinished and 0 final mismatches. Whole-drain medians were
21835 ms base and 21818.5 ms head. Its warmed rerun used
`request_live_forced`, so it did not establish a cuttable background run.
It is final-result evidence only.

The corrected comparison, `52425979871` at `1846b7dfd5`, begins a single
unforced backlog run. It asserts execution and a `Backlog` tier before the
edit. The slow file's real `afterAll` waits 5.5 to 7.5 seconds when armed.
It completed 60/60 rounds per side, with **0 unfinished and 0 final
mismatches**. Every row below had `ended=true`, `late_cut=true`,
`partial=true` and `mismatches=[]`. Whole-drain median/range:

| Side | Median ms | Minimum ms | Maximum ms |
| --- | ---: | ---: | ---: |
| Base | 21815 | 20255 | 24374 |
| Head | 21807.5 | 20246 | 24362 |

These are final-drain observations, not proof of an improvement or regression.
First-current values below two seconds and the unfenced second-edit clock
mean A still does not establish the requested delayed-cut per-edit timing.
The ordinary first-part path can also make `partial=true` on base. Only the
separate held-completion probe establishes B1's fallback conditions.

Modes: 0 one edit; 1/2 same/different second file at 0.5 seconds; 3/4 at
1.5 seconds; 5/6 at 2.5 seconds; 7/8 at 4 seconds; 9 delete at 2.5 seconds;
10 rename at 2.5 seconds; 11 same-commit branch switch at 2.5 seconds.
Each mode has five rounds per side. Raw diagnostic values follow. `first`
and `second` are the probe's raw clocks, with the limits above; `plain` is
plain Vitest's exit code (1 is an expected failing final tree).

```text
side shard mode drain_ms first second plain files
base     0    0    21320  1405   1405     1    60
base     0    1    20255 20255  19755     0    60
base     0    2    21348  1414    914     1    60
base     0    3    21786  1405      0     0    60
base     0    4    21787  1413      0     1    60
base     0    5    22805  1414      0     0    60
base     1    6    22852  1481      0     1    60
base     1    7    24344  1496      0     0    60
base     1    8    24343  1482      0     1    60
base     1    9    21358  1462      0     0    59
base     1   10    22871  1472    526     1    60
base     1   11    21396  1473      0     1    60
base     2    0    21421  1461   1461     1    60
base     2    1    20278 20278  19778     0    60
base     2    2    21355  1430    927     1    60
base     2    3    21812  1431      0     0    60
base     2    4    21819  1421      0     1    60
base     2    5    22783  1421      0     0    60
base     3    6    22865  1502      0     1    60
base     3    7    24374  1505      0     0    60
base     3    8    24350  1499      0     1    60
base     3    9    21408  1494      0     0    59
base     3   10    22917  1499    559     1    60
base     3   11    21393  1500      0     1    60
base     4    0    21410  1506   1506     1    60
base     4    1    20321 20321  19820     0    60
base     4    2    21417  1557   1056     1    60
base     4    3    21760  1505      0     0    60
base     4    4    21875  1493      0     1    60
base     4    5    22860  1498      0     0    60
base     5    6    22858  1543      0     1    60
base     5    7    24339  1499      0     0    60
base     5    8    24361  1495      0     1    60
base     5    9    21413  1503      0     0    59
base     5   10    22914  1491    558     1    60
base     5   11    21409  1494      0     1    60
base     6    0    21338  1442   1442     1    60
base     6    1    20267 20267  19764     0    60
base     6    2    21360  1452    950     1    60
base     6    3    21825  1439      0     0    60
base     6    4    21818  1440      0     1    60
base     6    5    22822  1433      0     0    60
base     7    6    22838  1464      0     1    60
base     7    7    24344  1466      0     0    60
base     7    8    24325  1455      0     1    60
base     7    9    21391  1454      0     0    59
base     7   10    22896  1460    514     1    60
base     7   11    21388  1463      0     1    60
base     8    0    21373  1451   1451     1    60
base     8    1    20281 20281  19781     0    60
base     8    2    21370  1463    961     1    60
base     8    3    21800  1454      0     0    60
base     8    4    21824  1436      0     1    60
base     8    5    22828  1442      0     0    60
base     9    6    22810  1409      0     1    60
base     9    7    24309  1403      0     0    60
base     9    8    24308  1399      0     1    60
base     9    9    21347  1406      0     0    59
base     9   10    22847  1395    445     1    60
base     9   11    21322  1402      0     1    60
head     0    0    21416  1544   1544     1    60
head     0    1    20327 20326  19825     0    60
head     0    2    21419  1545   1043     1    60
head     0    3    21773  1507      0     0    60
head     0    4    21765  1878    365     1    60
head     0    5    22865  1500      0     0    60
head     1    6    22794  1397      0     1    60
head     1    7    24299  1403      0     0    60
head     1    8    24295  1400      0     1    60
head     1    9    21312  1400      0     0    59
head     1   10    22841  1393    443     1    60
head     1   11    21362  1416      0     1    60
head     2    0    21377  1456   1456     1    60
head     2    1    20285 20285  19784     0    60
head     2    2    21391  1486    985     1    60
head     2    3    21831  1488      0     0    60
head     2    4    21840  1484      0     1    60
head     2    5    22824  1473      0     0    60
head     3    6    22806  1409      0     1    60
head     3    7    24312  1399      0     0    60
head     3    8    24283  1403      0     1    60
head     3    9    21338  1400      0     0    59
head     3   10    22836  1401    433     1    60
head     3   11    21338  1394      0     1    60
head     4    0    21332  1437   1437     1    60
head     4    1    20268 20267  19764     0    60
head     4    2    21364  1448    947     1    60
head     4    3    21821  1436      0     0    60
head     4    4    21815  1435      0     1    60
head     4    5    22821  1433      0     0    60
head     5    6    22826  1466      0     1    60
head     5    7    24320  1430      0     0    60
head     5    8    24324  1438      0     1    60
head     5    9    21366  1451      0     0    59
head     5   10    22873  1437    489     1    60
head     5   11    21365  1444      0     1    60
head     6    0    21343  1394   1394     1    60
head     6    1    20246 20246  19746     0    60
head     6    2    21340  1429    927     1    60
head     6    3    21795  1388      0     0    60
head     6    4    21795  1393      0     1    60
head     6    5    22796  1400      0     0    60
head     7    6    22829  1499      0     1    60
head     7    7    24338  1491      0     0    60
head     7    8    24362  1492      0     1    60
head     7    9    21385  1489      0     0    59
head     7   10    22916  1491    539     1    60
head     7   11    21418  1500      0     1    60
head     8    0    21343  1413   1413     1    60
head     8    1    20249 20248  19745     0    60
head     8    2    21348  1417    916     1    60
head     8    3    21807  1409      0     0    60
head     8    4    21808  1411      0     1    60
head     8    5    22807  1413      0     0    60
head     9    6    22783  1403      0     1    60
head     9    7    24281  1404      0     0    60
head     9    8    24310  1408      0     1    60
head     9    9    21347  1409      0     0    59
head     9   10    22846  1411    452     1    60
head     9   11    21347  1403      0     1    60
```

## Model B

`python3 scripts/review-one-model.py` on GitHub Linux replayed seeds 0 through
19999 on each side, 96 events per sequence. Events include edit, cut end,
publication, restart, named request, scan and completion. Publication clears
names while queued work remains; a pick reorders execution. Both sides
finished with every file observed at its final version. Raw output:

```json
{"model":"queue-preservation abstraction","side":"base","seed_first":0,"seed_last":19999,"sequences":20000,"events_per_sequence":96,"drained_final_versions":true,"executions":508017}
{"model":"queue-preservation abstraction","side":"head","seed_first":0,"seed_last":19999,"sequences":20000,"events_per_sequence":96,"drained_final_versions":true,"executions":508575}
```

This supports only the abstract queue invariant. It does not prove that the
engine implements the model's queue transitions or that an edit runs sooner.

## Source audit

The saved pick carries names and prior reader references, not keys or
results. `Pick::of` filters against each fresh list; reader references must be
present in that list. `Pick::covers` filters freshly walked closures. This
keeps fresh listings and keys authoritative for removal, exclusion, rename
and changed ownership. Work omitted by a partial inventory waits in the
existing `Aside` machinery and returns for a whole listing.

`note_edit` and `again` clear the saved pick. `begin_first` takes it before
eligibility checks. Initial, partial and lookup-only-baseline inventories,
stop, missing flights and no eligible work discard the fallback. Repeated
active cuts can retain the pick but add no loop driver; each ordinary scan
still completes. These source observations do not replace the required
runner experiments.

A named request does not clear the saved pick. The experiment below proves
that this can delay unrelated requested work.

## What fits and next-wave inputs

Fresh listings and freshly keyed results stay authoritative. New revisions,
host restarts and stop are covered by focused tests and discriminating
mutations. No wrong result or permanently unrun test was observed in the
completed probes. The blocker concerns the new scheduling dependency only.

Fix B1 without changing the contract of a pick into cached validation.
Retain the late-cut/stop/second-edit tests, add the intervening-demand case,
and measure B while A remains blocked. Do not treat A's unfenced per-edit
clocks or the queue model as a substitute for that test. Multi-runner and
other unverified cases above remain for the next wave. The benchmark inputs
for this review are the exact base/head SHAs, 60-file final-drain comparison,
and three-file named-demand case; no full benchmark result is claimed.

## Second round

FAIL `8183f319444ce43cdc55e3e6b3793d6aed528e8d`: 1 proven blocker, 0 should-fix, 0 nits.

### Limits first

These probes exercise isolated `WorktreeEngine` instances with real local
runner processes on GitHub Ubuntu 24.04. They do not exercise CLI transport,
a persisted daemon store, hooks, remote wake/placement, installed-package
behaviour, exclusion or changed group ownership. The stop/restart case stops
and drains the engine, then starts a fresh engine with `Seed::default()`;
it does not prove a persisted daemon restart. No full performance benchmark
or independent exact-head full-suite run is claimed. No host Squeal command,
local Rust build/test, macOS or boat.dev run was issued.

The supplemental single-group request fixture failed its held-completion
precondition identically on base, first head and new head, before emitting
any measurement row. It is unverified, not a product finding. The mixed-runner
natural edit does not cut the other explicit group under existing lane
policy; supplemental rows explicitly cancel that flight. Both are labelled
below. Neither establishes natural cross-group fallback replay.

The multi-project/group probe requests remaining lookup-only baseline misses
before final drain. Its plain comparisons prove the observed final results,
not autonomous liveness for those otherwise unrequested baseline files.

### Verification and reproducible inputs

The production comparison pins base `acb98be80cde3c0bfd7cff693e629c79e04c4b87`,
first head `98a1d750804d48e71b7cc905c3ff6c7210b4e94e`, and new head
`8183f319444ce43cdc55e3e6b3793d6aed528e8d`. The new delta is test
`5f618d7b7f` followed by fix `8183f31944`. Git inspection used
`GIT_NO_REPLACE_OBJECTS=1`; `git diff --check acb98be80c..8183f31944` exited 0.
The local findings branch retains the first review; the exact candidate was
checked remotely, not inferred from that branch's HEAD.

- Probe branch `cez/60735288-rev-one-r2-probes`: initial request matrix and
  late-cut smoke at `3e4a2cb6f7`, run
  [52428024935](https://github.com/hearsay-tools/squeal/actions/runs/52428024935).
  Read 180 request rows, 180 matching all-current end rows, and one supplemental
  late-cut smoke row.
- Remaining requests, required late-cut and topology matrices at `0a0376e40d`,
  run [52428424272](https://github.com/hearsay-tools/squeal/actions/runs/52428424272).
  Its failed checks job never checked out the candidate because an abbreviated
  SHA was treated as a branch. No checks are claimed from that job. Its three
  single-group fixture failures are the common precondition failure above.
  Final job count: 53 succeeded, four failed; all required measurement rows
  were read despite that aggregate workflow failure.
- Corrected exact-candidate checks at probe commit `335274086f`, run
  [52428755081](https://github.com/hearsay-tools/squeal/actions/runs/52428755081),
  Node 22.19.0. `cargo fmt --check` exited 0.
  `cargo test --locked -j 4 -p squeal-engine --test assembly
  discovery::cut_wait::late:: -- --ignored --nocapture --test-threads=1`:
  **11 passed; 0 failed**, 75.99 s.
  `cargo test --locked -j 4 -p squeal-scheduler --test aside
  --test requested_group --test requested_choice --test promoted`:
  **8 + 8 + 5 + 7 passed; 0 failed**.
  `pnpm run lint`: "Checked 5668 files in 9s. No fixes applied."
  `pnpm run typecheck`, `pnpm run build`, and
  `test -z "$(git status --porcelain)"` all exited 0.
- Available candidate check-runs API showed Private material success,
  run `52426593147`; no candidate full-suite result was available there.
  The author's separate measurement is not used as reviewer evidence.

The branch-only tests are `review_b1_two.rs`, `review_late_two.rs` and
`review_multi_two.rs` under `rust/crates/squeal-engine/tests/assembly/discovery/`.
Every measurement uses Node 26.13.0 and Vitest 5.0.3. The workflow replaces
only the three production files changed across these candidates:
`assembly/first.rs`, `assembly/groups.rs`, and scheduler `asked.rs`.
All other engine/runner sources are common to these inputs.
Commands use `cargo test --locked -j 4 -p squeal-engine --test assembly
<filter> -- --ignored --nocapture --test-threads=1`, with filters:

- `discovery::review_b1_two::requests_beside_one_delayed_cut`, `SIDE` and `CASE`,
  ten rounds internally;
- `discovery::review_late_two::identified_late_cut`, `SIDE`, numeric `CASE`,
  `ROUND=0..9`;
- `discovery::review_multi_two::two_projects_and_two_runner_groups`, `SIDE`,
  `SHARD=0..9`, twelve topology/demand/cut/hold cells per invocation.

### B1 remains: explicit demand joins before the saved pick exists

**Proven, blocking.** `assembly/groups.rs:141-157`,
`assembly/first.rs:216-224`, scheduler `asked.rs:81-90`, at the new head.
The first-round invariant remains broken: a requested file waits for a test
nobody asked for, where base already saves its result. The brief specifically
requires outstanding requests from before the edit to survive this guard.

The original promoted-request scenario is repaired. A non-forced explicit
re-run joining a background flight before the edit still fails:

1. Start four files as ordinary backlog; B is an unchanged fast file in the
   open flight, A imports the source that will change.
2. Publish the unrelated whole listing, then call
   `request_again([B], false)` while B is Running, before editing A's source.
3. Edit A. Hold the exact original completion frame and assert its flight ID
   is still active and executing at 2.1 s. The resulting whole listing is
   ready; B has no current result.
4. Release the old completion, but keep the edited A test gated for another
   1000 ms. Observe whether B becomes current during that interval.

`request_joined` filters B out of `requested` because it is already Running.
It neither marks the scheduler row nor otherwise retains this new ask.
`first.joined()` clears `after_cut` before there is a pick to clear. The
later edit creates that pick. `has_request` intentionally excludes unpromoted
Running backlog rows, so it cannot rediscover the missing explicit demand.
Fallback replays A alone and sets B aside. This is the same B1 scheduling
failure through a before-edit entry path. The daemon's real callers are
`registration/drive.rs:577` (`Explicit::Again`) and checkpoint
`registration/drive/checkpoint.rs:141`, not only the test API.

All ten rounds on each input had an original-flight cut age of at least
2100 ms. Base B was current in **65–70 ms** after completion release; both
first head and new head left B non-current throughout the entire A gate in
**10/10 rounds**. New head entered A at 196–205 ms and published partial
inventory in every round. All eventually drained with every file current;
this is a delay regression, not evidence of lost or incorrect final results.

Raw new-head B observations by round 0..9:
`None, None, None, None, None, None, None, None, None, None`.
Base: `66, 69, 70, 69, 65, 68, 70, 65, 65, 70` ms.
The head test job is `162180294270`; base is `162180294663` in run
`52428024935`. These tests intentionally print the discriminating observations
instead of asserting identical side behaviour; their green jobs do not negate
this regression.

**Bounded fix for a future attempt:** retain the identity of outstanding
joined explicit demand until that flight's result has been judged/saved, so
an edit cannot create a replay that hides it. Clear that fact when answered
or cancelled. Do not equate every Running backlog row with explicit demand,
or permanently disable the optimization after a completed ask. Add this
before-edit joined-demand case alongside the four new waiter tests. No
implementation fix is included in this findings commit.

### Required run 1: requests and background control

There are **360 measured request rows and 360 matching all-current end rows**:
12 successful cases × 10 rounds × 3 inputs. The three attempted `group` cells
produced zero rows, failing with "no completion frame was held" on all inputs.
B/C latency starts when the held old completion is released. `>1000` means
still non-current through A's gate, not a timeout or missing final result.
For `two`, both B and C must answer. Ranges follow.

| Case | Base B ms | First head B ms | New head B ms |
| --- | ---: | ---: | ---: |
| Named after whole publication | 61–66 | >1000 | 61–67 |
| Named queued before edit | 554–594 | >1000 | 395–454 |
| Forced after publication | 58–65 | >1000 | 64–72 |
| Forced all after publication | 68–75 | >1000 | 58–64 |
| Two named requests | 60–69 | >1000 | 58–67 |
| Again after publication | 65–78 | >1000 | 61–66 |
| Again joins before edit | 65–70 | >1000 | >1000 |
| Awaited without promotion | 60–66 | >1000 | 63–69 |
| Ordinary existing backlog | 66–72 | >1000 | >1000 |
| Backlog join before edit | 66–74 | >1000 | >1000 |
| New backlog ask after publication | 68–75 | >1000 | 61–66 |
| Already answered before edit | preanswered | preanswered | preanswered |

The two-request C ranges match B in these runs. The new head suppresses
partial replay in the repaired demand cases; ordinary existing backlog and
backlog joined before the edit retain partial replay in 10/10 rounds each.
A new `request_backlog` call after publication also clears the pick; that
entry point is a new broad ask, unlike existing background lane work.

The already-answered case has `b_ms=0` because B was current before the
completion release. That is not new validation or a zero-latency result.
First/new head can later hide B in a partial inventory while A is gated;
there was no outstanding unanswered B ask at that point. Their partial replay
in 10/10 rounds shows answered demand did not permanently disable this gain.
No lasting `has_request` suppression was demonstrated. Settled/Unknown phases
exclude old flags; outstanding queued demand conservatively suppresses replay,
including demand belonging to another project or group. Joined demand before
a pick is the demonstrated missing fact.

### Required run 2: identified late cut, sixty files

Counted **140/140 rows**, seven cases × ten rounds × base/new head. Each case
and side has five 3000 ms holds and five 6000 ms holds. All 140 rows assert the
same original flight ID is active and executing at two seconds, with a held
completion marker. All drain, with every listed file current and
`mismatches=[]` against a new plain Vitest JSON run. Deletion leaves 59 files;
all other final trees contain 60. The earlier smoke row is supplemental and
is not counted in these 140.

`first` is elapsed from the initial edit to a current Fail result for A, with
revision fencing. `second` starts at the mutation at 2500 ms and requires a
newer revision and the relevant current file (or disappearance for deletion).
The first edit is overwritten, deleted, renamed or undone by the checkout
before its result in cases 1, 3, 4 and 5, so its clock is absent. The branch
case checks out a commit that changes test contents and restores the source;
it is not a same-commit branch rename. Times below are medians, milliseconds;
five observations per hold/side cell.

| Case | Hold ms | Base first | New first | Base second | New second |
| --- | ---: | ---: | ---: | ---: | ---: |
| One edit | 3000 | 3265 | 3343 | n/a | n/a |
| One edit | 6000 | 6265 | 6346 | n/a | n/a |
| Same file second save | 3000 | n/a | n/a | 814 | 826 |
| Same file second save | 6000 | n/a | n/a | 3818 | 3826 |
| Other file second save | 3000 | 3467 | 3429 | 966 | 760 |
| Other file second save | 6000 | 6470 | 6436 | 3967 | 3762 |
| Delete | 3000 | n/a | n/a | 196 | 197 |
| Delete | 6000 | n/a | n/a | 197 | 199 |
| Rename | 3000 | n/a | n/a | 807 | 780 |
| Rename | 6000 | n/a | n/a | 3798 | 3766 |
| Content-changing checkout | 3000 | n/a | n/a | 880 | 844 |
| Content-changing checkout | 6000 | n/a | n/a | 3876 | 3848 |
| Stop and fresh start | 3000 | 8695 | 6938 | n/a | n/a |
| Stop and fresh start | 6000 | 11530 | 9867 | n/a | n/a |

Deletion's second clock measures the inventory removing the file, not a test
result. No second clock is zero; an old current result cannot supply these
revision-fenced clocks. In the one-edit cell, new head is slightly slower
than base on this fixture; this review does not establish a speed win.
Partial replay occurs in every new-head row for cases 0, 1, 2, 4 and 5,
and in none for deletion or stop/restart. Base has no partial replay here.

Whole-drain medians combine both hold durations and include intentionally
unrequested background work. They must not be presented as edited-file
latency. The new candidate can postpone that background work until the
existing catch-up delay ends.

| Case | Base whole drain ms | New whole drain ms |
| --- | ---: | ---: |
| One edit | 4767 | 22337 |
| Same file second save | 4820.5 | 22849.5 |
| Other file second save | 4974.5 | 4933.5 |
| Delete | 22276 | 22279.5 |
| Rename | 4804.5 | 22846.5 |
| Content-changing checkout | 4884.5 | 22849 |
| Stop and fresh start | 10110.5 | 8441.5 |

### Required run 3: two projects and two runner groups

Counted **240/240 rows**, 120 per side, ten rounds per topology/demand/cut/hold
cell. Every row asserts the exact old flight active at two seconds, drains
all 12 files, and reports zero final mismatches. Plain Vitest runs return
expected exit 1 for the edited failing A; mixed-runner rows also run all six
node:test files plainly with exit 0 and compare stored node outcomes.

Two Vitest projects use natural edit-driven cuts. Ordinary work retains the
new-head partial replay; named B requests from the other project prevent it.
B answers while A remains gated in every named row on both sides. For mixed
Vitest/node:test explicit groups, natural edits leave the other lane running.
Supplemental `forced_cut=true` rows successfully call
`cancel_tier(old, CancelCause::Backlog)` after the edit. These still use whole
inventory under the explicit-group fast-lane policy on both inputs. No
cross-group gain or regression is claimed from those rows.

B times start at held-completion release; A times start at the edit and are
revision-fenced. A has no result during the named row's deliberate gate.
Medians below have ten observations each. `>1000` is intentionally deferred
ordinary B work in the new partial inventory, not named-demand failure.

| Topology | Demand | Cut | Hold ms | Base B | New B | Base A | New A |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| Two Vitest projects | Ordinary | Natural | 3000 | 246.5 | >1000 | 3249.5 | 3260 |
| Two Vitest projects | Ordinary | Natural | 6000 | 253.5 | >1000 | 6255.5 | 6262.5 |
| Two Vitest projects | Named | Natural | 3000 | 473 | 441 | n/a | n/a |
| Two Vitest projects | Named | Natural | 6000 | 462.5 | 441 | n/a | n/a |
| Vitest + node:test | Ordinary | Natural | 3000 | 184 | 167.5 | 3727.5 | 3688 |
| Vitest + node:test | Ordinary | Natural | 6000 | 191 | 176.5 | 6743.5 | 6712.5 |
| Vitest + node:test | Ordinary | Explicit | 3000 | 180.5 | 172 | 3732.5 | 3704 |
| Vitest + node:test | Ordinary | Explicit | 6000 | 183 | 179.5 | 6731 | 6721.5 |
| Vitest + node:test | Named | Natural | 3000 | 187.5 | 176.5 | n/a | n/a |
| Vitest + node:test | Named | Natural | 6000 | 206.5 | 178.5 | n/a | n/a |
| Vitest + node:test | Named | Explicit | 3000 | 198.5 | 174.5 | n/a | n/a |
| Vitest + node:test | Named | Explicit | 6000 | 183 | 173 | n/a | n/a |

### Guard mutation and source audit

The full matrix run removes only `|| self.scheduler.has_request()` after
asserting that the unique text replacement happened. The author regression
`discovery::cut_wait::late::waiter::named_and_queued_before_the_edit` then
fails with **"a named wait was set aside"**, **0 passed; 1 failed**, exit 101.
The workflow requires the named `test result: FAILED` output, not merely a
compile error. This kills the guard mutation, but that regression does not
exercise a request joining before the edit.

All three `joined()` call sites clear an existing pick: joined explicit
requests, `request_local` on a Running row, and `request_groups` on a Running
row. None records demand for a pick created later. The global scheduler guard
checks active phases and batch/commit/forced/queued-requested demand; it
intentionally leaves Running requested-only backlog admissible. Awaited-key
and owed-remote guards cover separate outstanding demand, not the unrecorded
join in B1. The source audit found no other proven blocker in this delta.
The tests neither cover remote timing nor prove fairness against a permanently
blocked outstanding request.

### What fits and future inputs

The repair handles named demand after publication, queued promoted demand
before an edit, forced/all/two requests, and awaited keys. Existing ordinary
backlog still permits replay. The identified late-cut runs close the first
round's flight-identity, second-edit-clock and content-changing-checkout gaps.
Across the 140 late-cut and 240 topology rows there are no observed lost final
results or results contradicting the plain runners. These are bounded
observations, not a full-suite or benchmark claim.

B1 still requires a durable joined-demand fact with a completion lifecycle.
The parent has decided part 3 leaves the next beta; this review makes no code
change and dispatches no further round. Preserve the before-edit joined ask
as a future regression, alongside ordinary-background and already-answered
controls so a repair neither loses this request nor disables the gain forever.

Raw measurement rows, matching all-current end rows, named test results and
fixture/mutation assertions are preserved in
[the second-round raw results](/p/squeal/tasks/c6daa08e-866d-4602-b521-332fec125c3b/files?artifact=a0170166-b5ab-465b-b669-59d0ffeba362).
