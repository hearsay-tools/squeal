# Joint landing review: beta.237, A/B/C/E/F

## What was not tested

This verdict covers the assigned A, B, C, E and F cases. Case D remains
with reviewer 2. Rows 1055 and 1057 are absent from this candidate.
No macOS, SSH, container, Node 22.19, large-store benchmark or full-suite run was performed by this reviewer.
The coordinator owns the candidate's Rust, parity and CI runs
52107368853, 52107371585 and 52107374050. Their results are not claimed here.
F is a small Linux edit-to-message comparison, not the repository benchmark.
The test-assertion review below identifies coverage limits, not measured
macOS product failures.

No product tests or build ran on this computer. All builds and experiments
used free GitHub Ubuntu 24.04 runners. Local Squeal reported remote dormant
and no dependencies installed, so it supplies no affected-test pass here.

## Verdict and verification

**PASS e836c846a5efdfb67ac3b3b3e68398bb84b8a6a2**, scoped as above.
Zero proven blockers. Zero head/plain differences in the completed cases.
B has the shared first-Stop gap tracked as row 032-1059, described below.
It is not a regression introduced by this candidate.
Base: `7971740a7bd22e76df11867f5df99eeca3bbdf1f`.
Git inspection used `GIT_NO_REPLACE_OBJECTS=1`; there were no replace refs.
The findings branch starts at the exact candidate and contains no probes.

Exact paired build:
[52109427767](https://github.com/hearsay-tools/squeal/actions/runs/52109427767).
Both artifact commit files match the SHAs above. Both versions ran:

| Command | Actual result on each version |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; pnpm 12.15.0 |
| `pnpm run build` | Exit 0; build-drift file empty |
| `pnpm run lint` | Exit 0; 5,660 files; 7 warnings and 2 infos |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit` |
| `cargo build --release --locked -p squeal-cli` | Exit 0; optimized release, base 4m07s, head 4m04s |

Probes downloaded only `release-base` and `release-head` from that build.
The two-round paired pilot
[52110347380](https://github.com/hearsay-tools/squeal/actions/runs/52110347380)
completed successfully, including its count check. Its raw tables were sent
before full runs. Probe fixes were reviewed by the coordinator before use.
The rejected initial probe draft is not evidence.

Full A/C/E:
[52110837531](https://github.com/hearsay-tools/squeal/actions/runs/52110837531),
probe commit `118d92bbdb` on `cez/60735288-rev-237-probes`.
Its aggregate reports 248 rows, `missing: {}`, `extra: {}`,
`probe_errors: []`. Full F:
[52110601763](https://github.com/hearsay-tools/squeal/actions/runs/52110601763),
probe commit `9f0b9097a4`; four complete paired rows and successful count check.
The aggregate verifies evidence completeness; product comparisons were read
separately. A successful workflow alone is not the verdict.

For the initial findings-only change, `git diff --cached --check` passed.
`squeal checks` listed zero test files. The required
`squeal status --wait 60000 docs/specifications/032-rust-core/reviews/landing-beta-237.md`
returned 3 after 60.1 seconds: `Selection: unknown, not empty: tests not
listed: remote dormant`. No local affected-test result is claimed, and no
extra product run was started to validate prose. A separate raw-row recount
recomputed every stored/plain comparison and the head retry/message checks
successfully: A 7,200 file comparisons, C 240, E 64 and F four final states
plus 160 message observations.

For the B amendment, `squeal checks` again listed zero test files.
The same path-specific `squeal status --wait 60000` returned 3 after
60.0 seconds at revision 36: `Selection: unknown, not empty: tests not
listed: remote dormant`. No dependencies are installed here. This remains
an unverified local affected-test result; the remote experimental evidence
above and below supplies the product comparisons. The amendment's
`git diff --cached --check` passed. Only this findings file changed.

## A: interrupted first pass and resumed failure

Each round used a real git project, 60 files with separate counter files,
and the last ordered file failing. Inputs were read before gates. After
20 to 21 files ended, the daemon was stopped or killed, restarted, observed
immediately and after five seconds, then asked `run tests --wait 60000`.
A source publication beside the failing file's confirmation challenged the
queued-debt seam. Stored state and counters were captured before a plain
run with its own counter directory.

| Runner | Version | Rounds, stop/kill | Compared files | Wrong verdicts | Final queued rounds | Status exits |
| --- | --- | --- | ---: | ---: | ---: | --- |
| node:test | base | 30, 15/15 | 1,800 | 0 | 15 | 15 × 1, 15 × 3 |
| node:test | head | 30, 15/15 | 1,800 | 0 | 0 | 30 × 1 |
| pytest | base | 30, 15/15 | 1,800 | 0 | 15 | 15 × 1, 15 × 3 |
| pytest | head | 30, 15/15 | 1,800 | 0 | 0 | 30 × 1 |

The base leaves only `tests/test_059.test.mjs` or `tests/test_059.py`
queued after every stop round. Its status waits about 60 seconds and exits
3 despite the correctly recorded failure. The base kill rounds drain.
Head drains both interruption modes and exits 1 for the real failure.
Head status calls took 0.114 to 0.237 seconds for node:test and 0.013 to
0.046 seconds for pytest. These are final status costs, not total recovery
times. All starts and restarts succeeded.

The second-attempt confirmation gate was reached in every node:test round
and all 15 head pytest stop rounds. It was reached within the probe's
15-second observation only in 5 of 15 head pytest kill rounds. The other
ten still have all 60 plain comparisons and final queue snapshots; they
do not prove that particular confirmation overlap. The base reproduces
the queued-file window on both runners, so the central discrimination is
present.

## B: messages during a first pass

Each round began with 120 files, each importing its own source module,
30 to 200 ms file delays, no saved results, coverage off and
`baseline.onStart: lookup-then-run-missing`. Two SessionStart hooks
registered A and B. Eight edits broke, repaired and changed failures:
m0 to 0, m0 to 1, m0 to 2, m1+m2 to 0, m1 to 1, m3 to 0,
m0 to 1, m4+m5 to 0. A had a tool hook after each step; B after every
second step. Read-only SQLite snapshots surrounded each hook. No status,
run or retry command advanced the files during the experiment. After the
first Stop, both sessions were polled until all files were current and
none pending, followed by three extra rounds and private-counter plain runs.

The pilot [52113226798](https://github.com/hearsay-tools/squeal/actions/runs/52113226798)
had eight complete rows. Its delivery analysis was corrected before the
full run: `known_states.observed_at` is a revision, not a timestamp.
Delivery timing uses snapshot wall times and records the first subsequent
hook separately. Named failures, grouped failures and unnamed recoveries
are decoded from the actual JSON text; receipts attribute the unnamed
recovery count rather than inventing a message.

Full B [52114325964](https://github.com/hearsay-tools/squeal/actions/runs/52114325964),
probe commit `5a396f7b7e29e667c95ca0acd0a274e792a4e03a`, has 240 rows,
`missing: {}` and `probe_errors: []`. The same exact base/head release
artifacts were used. All 240 rounds settled.

| Runner | Version | Rounds | Hooks | Plain file comparisons | Delivery observations | Stored/plain, last-word, missing-final, duplicate, non-Stop overbudget differences |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| node:test | base | 60 | 9,360 | 7,200 | 602 | 0 / 0 / 0 / 0 / 0 |
| node:test | head | 60 | 3,440 | 7,200 | 704 | 0 / 0 / 0 / 0 / 0 |
| Vitest | base | 60 | 4,594 | 7,200 | 620 | 0 / 0 / 0 / 0 / 0 |
| Vitest | head | 60 | 4,602 | 7,200 | 624 | 0 / 0 / 0 / 0 / 0 |

The first subsequent hook is counted separately from a hook during which
the observer first sees the stored result:

| Runner | Version | Told in observing hook | Told in first subsequent hook | Needed a second subsequent hook | Longest non-Stop hook, seconds |
| --- | --- | ---: | ---: | ---: | ---: |
| node:test | base | 93 | 509 | 0 | 1.314647 |
| node:test | head | 123 | 572 | 9 | 1.208859 |
| Vitest | base | 74 | 546 | 0 | 1.006765 |
| Vitest | head | 74 | 550 | 0 | 1.003744 |

An independent raw-row recount reproduced all 28,800 stored/plain
comparisons. No lasting failure was missing in either session; the final
word matched plain, including aggregate recoveries. No unchanged failure
was told twice. Stop timing is judged separately from the 1.8-second
SessionStart/tool budget because Stop can wait for a pending result.

### Known first-Stop gap: row 032-1059

The original B fixture invoked fast Stop alone. Nine node/head first Stops
were silent for about 1.50 s with an owed current failure. The base had no
such stored-current opportunity at that exact point. Those nine rows alone
did not establish a regression: shipping Claude Code starts `stop`,
`stop-slow` and the async-rewake `waiter` together. A fast timeout can hand
off to another entry. The initial blocker hypothesis was withdrawn pending
an authentic comparison.

The targeted comparison used the same node:test first-pass fixture. After
both registrations, it broke modules 1 and 2, polled read-only SQLite every
50 ms until a current failure was owed to A, edited module 3, waited
300 ms and launched the three Stop processes with the same JSON packet.
Each exit, message, duration and store snapshot is retained, followed by
another Stop and a tool hook. Nested daemon logs were copied too.
Versions rotated on the same runner. The next-238 comparison was built
once at exact commit `98f66c6fd34f9a6386037633b0bb95342e4eee0f`, build
[52116598389](https://github.com/hearsay-tools/squeal/actions/runs/52116598389).
Stable used the published 0.1.812 runtime and its shipped Claude Code bundles
from release commit `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`, without rebuilding.

Pilot [52117484501](https://github.com/hearsay-tools/squeal/actions/runs/52117484501)
had 16 rows. Full comparison
[52118250719](https://github.com/hearsay-tools/squeal/actions/runs/52118250719),
probe commit `b8f141226334dcf85866d2eeef34b90fc723e1b6`, has 160 rows,
`missing: {}` and `probe_errors: []`.

| Version | Trio rounds | Owed current failure immediately before Stop | Trio silent with that debt | Fast-only rounds | Fast-only silent with debt | Missed failure still untold after next Stop/tool | Duplicate failure rows |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| base | 30 | 22 | 19 | 10 | 6 | 0 | 0 |
| head | 30 | 21 | 19 | 10 | 6 | 0 | 0 |
| next-238 comparison | 30 | 20 | 18 | 10 | 5 | 0 | 0 |
| stable 0.1.812 | 30 | 30 | 0 | 10 | 0 | 0 | 0 |

The gate was reached in every round, but the module-3 edit temporarily
made earlier results non-current in some rounds. The conditional trio
silence rates are therefore 19/22 base and 19/21 head; across all rounds
both are 19/30. Fast-only owed opportunities were 7, 7, 6 and 10 respectively.
Every gate failure was told by the end on all versions and both arms.
There was no duplicate named or grouped failure across either Stop and
the final tool hook. The targeted experiment does not add a separate plain
run; the stored/plain conclusion comes from the full B run above.

The async waiter was observed for up to 35 seconds. If still running, it
was explicitly terminated only after observation, recorded as cancellation
with exit -15. That is not counted as a natural exit or proof it can never
speak. Silent rows retain the fast hook's engine-wait timing and empty
slow/waiter outputs. The pilot showed the same gap on base, head and the
next-238 comparison, while stable spoke. The full rates and subsequent
delivery agree with a shared Rust first-Stop gap, not a fault this candidate
introduces. The coordinator tracks it as row 032-1059. No claim is made
that the separate row-1055 repair in the next-238 comparison closes it.
Case B is PASS with that known gap. No further probe is required for 237.

## C: a retry beside forced execution and an edit

Each runner/version has 30 rounds. A forced full run holds file 000 after
reading its old failing input. A durable retry asks for that one file.
Odd rounds repair an outside environment input and edit a sibling's
imported source. Even rounds repair the target's tracked imported source.
The outside repair variant was added after the pilot at the coordinator's
request. End records are joined to their exact `runId`; started times are
compared to the durable request's `askedAt`.

| Runner | Version | Outside-repair rounds | Fresh linked run | Retry outcome equals plain | Tracked-repair lapses | Final wrong file verdicts | Final pending |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| node:test | base | 15 | 0 | 0 | 15/15 | 15 | 0 |
| node:test | head | 15 | 15 | 15 | 15/15 | 0 | 0 |
| Vitest | base | 15 | 0 | 0 | 15/15 | 15 | 0 |
| Vitest | head | 15 | 15 | 15 | 15/15 | 0 | 0 |

Base links the older failed run in every outside-repair round and retains
that failure against a plain pass. Head links a run begun after the ask
and records the repaired pass. Every retry command exits 0. Forced commands
exit 1 in the outside-repair half and 0 in the tracked-repair half.
All final stored results on head match plain.

A tracked target edit changes the retry key. The promised result is a
lapse, not a completion for the new key. In all 15 such rounds per
runner/version, the end is absent, the old key differs from the current
key, and final stored state matches plain. Those lapses are not counted
as unresolved current requests or failed outcome comparisons.

## E: published-version rollback and return

Eight complete histories used one store each: selected version, published
beta.236, published stable 0.1.812, selected version again. There are two
histories per runner/version. Packages came from release assets, not
rebuilds. Beta.236's manifest names commit
`7d76d14be27e45a252ea017d039179f2b89bb057`.

| Runner | Selected version | Histories | Start exits, each history | Status/plain exits by stage | File comparisons | Wrong verdicts | Final pending |
| --- | --- | ---: | --- | --- | ---: | ---: | ---: |
| node:test | base | 2 | 0/0/0/0 | 0/1/0/1 | 16 | 0 | 0 |
| node:test | head | 2 | 0/0/0/0 | 0/1/0/1 | 16 | 0 | 0 |
| Vitest | base | 2 | 0/0/0/0 | 0/1/0/1 | 16 | 0 | 0 |
| Vitest | head | 2 | 0/0/0/0 | 0/1/0/1 | 16 | 0 | 0 |

All 32 starts report daemon spawned with empty stderr. Stable under
lookup-only first reports unknown/stale and status 3, equally after base
and head. This is honest uncertainty, not a false pass. Its explicit
`run tests --wait 60000` exits 0 in all eight histories; subsequent status
and both file verdicts match plain. The pre-demand state is retained in
each row. Returning to the selected binary succeeds and correctly records
the next failure. No broken way back was found.

## F: paired edit-to-message latency

Two projects kept one hook session each; only one daemon ran at a time.
Base/head alternate ten-edit blocks on the same runner, for 40 edits per
version. Real hook JSON is decoded before matching the result lines.
The first hook is retained separately from later polling. Time starts at
the source write and ends at the hook that actually reports the change.

| Runner | Version | Edits | Missing messages | Wrong at message | Median seconds | p95 seconds | Longest hook seconds |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| node:test | base | 40 | 0 | 0 | 0.574071 | 0.980785 | 0.345062 |
| node:test | head | 40 | 0 | 0 | 0.573785 | 0.983539 | 0.345433 |
| Vitest | base | 40 | 0 | 0 | 0.476293 | 0.764716 | 0.253351 |
| Vitest | head | 40 | 0 | 0 | 0.476512 | 0.776981 | 0.259951 |

Final stored state equals plain on all four rows. No clear speed loss
appears in this small comparison. Every measured hook is below 1.8 seconds.

## Seams and widened assertions

Source inspection followed assembly grouping, gather/confirmation,
registration retry/checkpoint slots, CLI selection/follow and writer/journal
effects. No proven integration blocker was found. Exact-key queued-debt
clearing preserves durable confirmation; retry completion preserves linked
run identity; listing movement controls re-admission; writer effects carry
the affected peer file identities. No new store schema or frozen protocol
change was found at these seams.

The requested test changes can hide specific faults and remain coverage
limits:

- `rust/crates/squeal-daemon/tests/service/boundary/reread/quiet.rs:210`
  permits one or two fetches for later looks without proving the second
  fetch belongs to the second result. A redundant reread can pass. Zero
  and three still fail; lines 247 to 251 retain once-only delivery checks.
  Pending polling retains eventual correct delivery and follows the waiter
  protocol, but does not prove a first synchronous answer.
- `rust/crates/squeal-daemon/tests/service/boundary/post_edit.rs:109` and
  `reread/taken.rs:5` use `beside_edit`. On macOS that helper retries Busy
  for up to five seconds (`tests/common/late.rs:45`). It can hide transient
  first-call refusal and latency beyond the shipping 1.8-second hook
  budget (`squeal-cli/src/hook/mod.rs:105`). The direct native/provider
  paths do not universally perform that same helper retry. Eventual
  recovery, no-local-run and once-only assertions remain. These tests do
  not establish first-hook responsiveness on macOS.
- `rust/crates/squeal-cli/tests/status_wait/pace.rs:117` accepts macOS
  `unsynced` as well as `pending`, so a synchronized-observation
  responsiveness regression can pass. Timeout exit 3, at least six
  seconds waited, bounded read count and eventual recovery remain checked.
  This change is in `7182b4b6b1`; `7234069c8a` chunks the eight macOS growth
  scenarios and retains their assertions.

`573920cd36` itself adds registration diagnostics; the widened assertions
above are in the requested surrounding range. None of these observations
proves a candidate product fault. No fix wave is required by this scoped
review. Future macOS hook work should preserve an explicit first-call
budget assertion in addition to eventual recovery assertions.

## Preserved evidence

Raw rows, store snapshots, command texts and private plain-run results are
in the GitHub workflow artifacts. Probe code remains only on
`cez/60735288-rev-237-probes`; this findings commit contains no probes.

- A/C/E: run 52110837531, case artifacts and its comparison artifact.
- F: run 52110601763, paired latency artifacts and its comparison artifact.
- B: run 52114325964, `rev-237-B-full-*` and its comparison artifact.
- Targeted Stop: run 52118250719, `rev-237-Stop-full-trio-0` through `-14`,
  `rev-237-Stop-full-alone-0` through `-4`, and
  `rev-237-Stop-full-comparison`. Rows retain nested daemon log text,
  process outputs and observation/cancellation flags.

The run links above identify the preserved evidence without computer-local
cockpit links. Aggregate success checks row completeness; the conclusions
above also use independent raw-row comparisons.
