# Joint landing review: beta.237, A/C/E/F

## What was not tested

This verdict covers only the assigned A, C, E and F cases. Rows 1055 and
1057 are absent from this candidate. No macOS, SSH, container, Node 22.19,
large-store benchmark or full-suite run was performed by this reviewer.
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

For this findings-only change, `git diff --cached --check` passed.
`squeal checks` listed zero test files. The required
`squeal status --wait 60000 docs/specifications/032-rust-core/reviews/landing-beta-237.md`
returned 3 after 60.1 seconds: `Selection: unknown, not empty: tests not
listed: remote dormant`. No local affected-test result is claimed, and no
extra product run was started to validate prose. A separate raw-row recount
recomputed every stored/plain comparison and the head retry/message checks
successfully: A 7,200 file comparisons, C 240, E 64 and F four final states
plus 160 message observations.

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

Each compressed JSONL snapshot retains the measured commands, start text,
stored states, retry/run identities, traces and private plain-run results.
No raw rows or probe code are part of this findings commit.

- [A raw rows](/p/squeal/tasks/e3e45645-73b4-46d0-b173-21f2eed223bb/files?artifact=5079b61c-5d5c-4901-92c5-d35132e5d9d7)
- [C raw rows](/p/squeal/tasks/e3e45645-73b4-46d0-b173-21f2eed223bb/files?artifact=81b47f02-3f70-479e-956f-2f4fc46fcc98)
- [E raw rows](/p/squeal/tasks/e3e45645-73b4-46d0-b173-21f2eed223bb/files?artifact=f9fe516b-db09-4c22-b9db-75ee18f1a7ed)
- [F raw rows](/p/squeal/tasks/e3e45645-73b4-46d0-b173-21f2eed223bb/files?artifact=05ee874d-d4b3-4006-a9c1-cea37fa08c09)
