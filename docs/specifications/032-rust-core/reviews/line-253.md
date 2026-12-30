# Independent review of the beta.253 join

## Unverified items and limits

- The release gate is separate from this review. At the final CI observation,
  `ci.yml` run `52587510250` on stamped commit `c395aa537def94621e38984bd12ed007815aa861`
  still had `Node 22 (1/6)` in progress. The other five Node 22 shards,
  Node 24 lint/typecheck and Node 26 version-sensitive checks had succeeded.
  Do not treat this report as evidence that the whole release suite finished.
- No performance benchmark was requested or run. The start counts below are
  observations of this fixture, not a benchmark score or a latency guarantee.
- These are Linux, Node 26 synthetic node:test projects. They do not prove
  every runner, operating system or interleaving. The merge-preservation scan
  checks incoming added blocks and directly reads the changed contracts. It
  is not an exhaustive independent proof of every deleted line.
- Two mutations survived their selected tests. They are coverage notes below,
  not demonstrated product faults.
- The review worktree's daemon was deliberately stopped. Its affected-test
  status supplies no local Rust validation; the independent runs were on
  GitHub runners. No local full suite or Rust build was run.

## Verdict and scope

**PASS `b144239dbabde455cccf648231870fe4e91054be`.**

Zero proven blockers. Two mutation coverage notes. Required independent A,
B and C runs are complete. No lost repair contribution or wrong current
pass was demonstrated in the reviewed join.

Reviewed range:
`10974f71450c00cd8c71af1d15c39334076e4fdd..b144239dbabde455cccf648231870fe4e91054be`.
Rows 1120, 1124, 1130 and 1152 are intentionally outside it. This reviews
the composition, not the already reviewed repairs individually. Invariants
were written before reading the earlier repair reviews.

A/B used the actual `squeal-linux-x64` artifact from release build run
`52587510170`, stamped commit `c395aa537def94621e38984bd12ed007815aa861`.
The coordinator explicitly selected this package. The stamp changes release
pins, installer/version tests and generated bundles; the reviewed engine,
inventory, scheduler and wait implementation is unchanged. The executable
remained beside its packaged `dist/cli/runner-host.mjs`. No replacement
package was built for the accepted A/B results.

Package tar SHA-256:
`c4d8fb6cb68a546012ded2bb46c848a5b88a81567224e38bae67d7033114c0ee`.
Executable SHA-256:
`55794eb58fddb4b129ab8f7392aa2a489549a9ccfc37460ec148c8031b3f3de0`.
Stable was always the immutable `squeal--v0.1.812` tag's plugin bundle.

## Verification commands and results

All Git inspection used `GIT_NO_REPLACE_OBJECTS=1`. At review completion,
`git rev-parse HEAD` returned the pinned product head above.

Preparation on probe commit `14d3a9cb88dade08519d032e7584e69884005259`,
whose `rust`, `src` and `plugins` matched the candidate, recorded:

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0 |
| `pnpm run lint` | Exit 0; `Checked 5674 files in 8s. No fixes applied.`; 7 warnings, 2 infos |
| `pnpm run typecheck` | Exit 0 |
| `pnpm run build` | Exit 0 |
| `git diff --exit-code -- plugins` | Exit 0; no generated bundle drift |
| `cargo fmt --check` | Exit 0 |
| `cargo build --locked -j 6 -p squeal-cli` | Exit 0; dev profile completed |
| C's focused `cargo test` baselines | All 14 invocations passed; nonzero test counts |

Final local pull:
`node plugins/claude-code/dist/cli/squeal.mjs status --wait 60000 docs/specifications/032-rust-core/reviews/line-253.md`
returned exit 3: no daemon running, tests not listed, remote dormant;
known failures 0. This is no local test verdict, as expected for this stopped
review worktree.

The preparation build was used for focused mutation tests. Its original
black-box package layout was rejected, so none of that run's A/B results
contributes to the accepted totals.

Available stamped-commit CI also showed all listed jobs of Rust parity run
`52587510185` succeeded, including engine host, clone daemon, native hooks
and CLI parity; both macOS jobs in run `52587510343` succeeded. The full
TypeScript suite remains qualified by the unfinished shard above.

## A: randomized verdict comparison

The independent Python fixture creates three linked worktrees and one
shared store, alternating two and three active worktrees per series. Each
worktree has fast, slow, manual, commit and stop test files, a shared imported
dependency, a declared input and an ESLint check. All fixture data, homes
and runtime files stay inside the job's own `TMPDIR`.

Seeds are `253000 + shard`, shards 0 through 7, with 25 series each. Both
versions receive the same generated actions: 166 commits, 123 branch/merge
conflicts and resolutions, 91 ordinary restarts, 173 dependency changes and
122 declared-input changes. Real SessionStart, UserPromptSubmit,
PostToolUse and Stop payloads pass through the shipped hook entry points.
Each worktree has a distinct session ID.

Before wider runs, both packages passed a control with listed tests and
live current `PASS -> FAIL -> PASS` verdicts in two worktrees, six direct
oracle comparisons per package. This is run `52593373118`.

Each random series uses named and pathless waits. It ends the turn with
Stop, explicitly demands slow and held groups, waits for lint, then reads
the complete selection. Every listed test file is independently judged by
a fresh `node --test <file>` at its exact settled bytes. Stable is a
comparison subject, never the truth oracle. Instrumentation counts actual
test-file starts and excludes direct judge processes.

A verdict counts as current only with a current file row, a complete
selection and a live daemon. An old recorded snapshot while stopped does
not count as a current answer. Missing answers are counted independently
from mismatches.

| Observation | Joined head | Stable 0.1.812 |
| --- | ---: | ---: |
| Completed random series | 200 | 200 |
| Settled file judgments | 2,480 | 2,480 |
| Missing current results | 0 | 0 |
| Wrong current passes | 0 | 0 |
| All current verdict mismatches | 0 | 0 |
| Test-file starts during random series | 1,808 | 1,810 |
| Starts including each shard's bootstrap/control | 1,888 | 1,890 |

Accepted head shards 0 through 5 and all stable shards are from run
`52593796199`. Head shards 6 and 7, which also perform B, are from corrected
run `52595572329`. Each contributes 25 series and 310 settled judgments.
The extra B closure work means the two-start difference is not a clean
performance comparison.

## B: closed-store integrity, reopen and stable rollback

Head shards 6 and 7 close all three worktrees after each of their 50 series.
They take a closed-store snapshot, reopen active worktrees, judge all files,
close again and compare the store. Stable then opens the same closed store
and its file verdicts are compared with fresh direct executions. All three
head worktrees are explicitly started before the next series.

Results from run `52595572329`:

- 50 completed closure/reopen cycles; 100 closed-store snapshots.
- Every `pragma integrity_check` returned `ok`.
- Every `pragma foreign_key_check` returned no rows.
- Zero `known_states` or `results` rows without a corresponding check.
- Zero lost result identities/outcomes referenced by current file keys,
  comparing `(check_id, key, outcome)` before and after reopening.
- 620 reopened live current file judgments, zero missing or mismatched.
- 124 stable store answers covering 620 file verdicts, all equal to their
  fresh direct oracle. Stable reads occurred while head was stopped.
- Every recorded stop exited 0. The slowest stop was 287 ms in this run.

The store queries and full before/after rows are retained in the B artifacts.
These observations exercise current-result preservation through ordinary
close/reopen, not arbitrary crash recovery or the entire cleaner age horizon.

## C: parent-side semantic restorations

Run `52588783155` independently executed 14 one-at-a-time restorations of
conflicting semantic contributions on the product head. Every baseline was
green. Twelve mutants reached tests and failed assertions; two survived.
There were zero compilation-only kills.

These restore selected parent-side behavior while retaining joined
signatures. Where an older parent lacked a newer field or argument, an
explicit zero, `None` or false closure maintains the interface. They are
not blind whole-file parent copies. Exact replacement strings, parent side,
merge, command and both logs are in each mutation artifact.

Test identities used below:

- W: `inventory::tests::mirror::writers::a_published_edit_keeps_its_hint_when_the_retained_writer_withdraws`.
- U: `run::unmatched::unmatched_inputs_follow_the_listing_and_each_rules_order`.
- L: `status_wait::lint::a_named_wait_shows_only_the_requested_files_lint`.
- M: `status_wait::merge::one_hold_through_partial_resolution_then_add_alone_wakes_validation`.
- R: `status_wait::moments::a_closed_page_before_the_refresh_head_cannot_settle_a_wait_at_the_same_revision`.
- H: `status_wait::moments::a_manual_file_with_no_run_yet_is_not_a_retry_candidate`.
- A: `status_wait::moments::a_mixed_wait_includes_work_owed_to_the_amendment_just_made`.
- K: `status_wait::moments::a_named_wait_includes_work_owed_to_the_commit_just_made`.

| Mutation | Restored behavior | Green baseline tests | Result / failing tests |
| --- | --- | ---: | --- |
| M01 | No tentative inventory handover | 8 | Assertion failure: W |
| M02 | No attached unmatched input notes | 1 | Assertion failure: U |
| M03 | No `test_seen` replay for cached rules | 1 | Assertion failure: U |
| M04 | No confirmed Refresh withdrawal assignment | 1 | Survived R |
| M05 | No named lint read | 1 | Assertion failure: L |
| M06 | Fixed reason set instead of all reasons | 9 | Survived moment tests |
| M07 | Queued-only awaits classification, no Due | 9 | Assertion failures: H, A, K |
| M08 | No merge-hold decoding | 2 | Assertion failure: M |
| M09 | No withdrawal in daemon output | 1 | Assertion failure: R |
| M10 | Zero withdrawal in observation | 1 | Assertion failure: R |
| M11 | Zero withdrawal in engine Control | 1 | Assertion failure: R |
| M12 | No baseline moment eligibility/projection | 9 | Assertion failures: H, A, K |
| M13 | Context-free bounded projection | 9 | Assertion failures: A, K |
| M14 | No lint passed to named rendering | 1 | Assertion failure: L |

The focused command is
`cargo test --locked -j 6 --features squeal-daemon/dev-harness <package and filter> -- --nocapture --test-threads=1`.
M01 uses `-p squeal-daemon --lib inventory::tests::mirror::writers::`.
Others use `-p squeal-cli --test cli` and the named exact test or family
above. Baseline logs retain the actual nonzero counts.

Coverage notes: M04 needs a discriminating case for the confirmation
assignment itself; the selected stale-page replay test did not require it.
M06 needs a text assertion for several distinct pending reasons; the
selected moment tests did not distinguish its rendering. Neither survivor
demonstrates a fault in the unmutated candidate.

## Repair preservation and cross-repair contracts

For every first-parent merge, compare the actual reviewed second parent's
delta from its merge base with both the merge result and final head. Also
read `git show --remerge-diff` and the altered boundary implementations.
The scan covered 863 incoming added blocks in 11 merges. Seven blocks
changed at their merge; thirteen changed by the final head. All were
accounted for. Six merges have 41 remerge-resolution hunks, including docs
and test/module wiring.

| Merge | Rows | Added blocks | Changed at merge / head | Resolution hunks |
| --- | --- | ---: | ---: | ---: |
| `3971d0ce9e` | 1118 over 1150 | 65 | 1 / 1 | 2 |
| `778abed1e4` | 1127 | 75 | 0 / 0 | 0 |
| `daec7ded24` | 1128+1135 | 199 | 3 / 7 | 5 |
| `4d3199f2c0` | 1123+1125 | 14 | 0 / 1 | 0 |
| `c06c8fe0db` | 1136 A | 45 | 0 / 0 | 1 |
| `225acb01cd` | 1136 B | 74 | 0 / 0 | 0 |
| `95810af312` | 1138 | 39 | 0 / 1 | 2 |
| `ef78ab9fe3` | 1126+1129+1131+1133 | 110 | 1 / 1 | 6 |
| `ff850f680d` | 1139+1141 | 70 | 0 / 0 | 0 |
| `c6404d262d` | 1137 | 12 | 0 / 0 | 0 |
| `b144239dba` | 1140 | 160 | 2 / 2 | 25 |

The changed incoming blocks are accounted for as follows:

1. Inventory's incoming `mod.rs` handover block reuses the already-read
   `old` key. It keeps both tentative handover and `mirror.moved` displaced-key
   accounting. Suppressing an unchanged row happens after membership
   accounting, so 1118's fewer writes do not remove 1150's replaced-key sweep.
   `Rows::ahead` remembers the old walk; point deletion rechecks the exact
   current key inside its transaction. Both writer and sweep tests remain.
2. Three `keying/policy.rs` blocks replace uncached declaration traversal
   with cached applicable indices. The joined code explicitly replays
   `test_seen` on every call, including cache hits, and attaches unmatched
   notes. M02 and M03 distinguish the two contributions.
3. The combined lint/edit block in `status_wait/mod.rs` uses `Answer.edit`
   instead of the former transitions field. It keeps committed asks and the
   lint retry/reproof loop. The later 1140 print call borrows the Answer and
   retains the timely test decision, lint and cwd.
4. The second altered 1140 block is inventory prose superseded by the joined
   1118/1150 rule. Exact list/walk/producer checks and key sweep bookkeeping
   remain in source.
5. Later head-only changes to `retain_previous`, policy background/repair and
   its contract test are the joined 1123 selector fallback. The selectors
   test change is the synthetic hook formatter repair `e789df0660`.
   1138's fixed reason set becomes 1140's all-reason grouping while keeping
   merge hold decoding and next-action instructions.

Other directly checked joins: cleaner age/size eviction protects live keys
and the latest main-worktree result; deletion is by whole key. Run-log
deletion follows committed run-row deletion, while current result run IDs
are retained. Writer COMMIT precedes output-transfer posting; rollback does
not post it. Scheduler completion retains copied tier IDs for edit
settlement and passes the full report to `heard`. Moment phases keep Due
and Awaits distinct. Withdrawal counters propagate through engine Control,
observation, service output and page fencing. Bounded projection supplies
commit selection and pause context; baseline held files are not retries.

The five wait/help cherry-picks compare unchanged by `git range-diff`, apart
from added cherry-pick trailers: `6c72aeca36`, `e84ab5d538`, `86dd8ccddf`,
`c6315171a6`, `6796f59aad` correspond to `7288035a8e`, `2be415d940`,
`9f0249c76a`, `b0b00de3e2`, `71b09b1a20`. No unexplained missing or doubled
product contribution was found at these boundaries.

## Evidence and excluded attempts

Reproducible scripts are `review-probes/253/series.py`, `mutations.py` and
`mutations.data` on probe commit `505f210a5cb6aeafd25070be3acebac8757ab93e`.
Run links and raw artifact names:

| Evidence | Run | Artifacts |
| --- | --- | --- |
| C and preparation | [52588783155](https://github.com/hearsay-tools/squeal/actions/runs/52588783155) | `rows-C-0` through `rows-C-13`: exact edits, baseline/mutant logs and result JSON |
| Real-package controls | [52593373118](https://github.com/hearsay-tools/squeal/actions/runs/52593373118) | `rows-control-head`, `rows-control-stable` |
| A head 0..5, stable 0..7 | [52593796199](https://github.com/hearsay-tools/squeal/actions/runs/52593796199) | `rows-A-head-0` through `5`; `rows-A-stable-0` through `7` |
| A/B head 6..7 | [52595572329](https://github.com/hearsay-tools/squeal/actions/runs/52595572329) | `rows-B-head-6`, `rows-B-head-7` |

JSONL rows contain commands and exits, hook payloads, selected file state,
direct oracle verdicts, start counts, store snapshots and diagnostics.
Artifacts are time-limited; the summary and distinguishing test identities
are preserved here.

Excluded attempts are retained, not counted as product failures:
`52588362858` lacked checkout history; the original A/B portion of
`52588783155` put the executable in a homemade layout and mishandled stopped
snapshots; `52592612025` reused one session ID across distinct roots.
The original B shards in `52593796199` kept the inactive third worktree
stopped when it became active and also hit the probe's arbitrary 25-second
stop timeout. The corrected B run restarts every held worktree and records
elapsed calls with a timeout above the product's lifecycle bounds. It
finished with no missing answers and subsecond stops. None of the rejected
measurements is used in the verdict or counts above.

No product edits are proposed. Future test work can add the two survivor
assertions. Release coordination must still require the completed exact
stamped-commit full-suite result.
