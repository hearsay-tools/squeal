PASS 6286548b2da92f412b9b34d479044480b18fab19

# Beta.234 together: integration review

Base `fc899cfbc6`. Full comparison head `9c9420acff5296a5327ab3f65009a4b7ca8085a2`; subsequent heads `3dcd50617d74ef2a03bf4cac4cca918720b106e0` and `6286548b2da92f412b9b34d479044480b18fab19`. The parts' individual reviews remain the evidence for their own changes. This review covers their merges, glue `76bf01c692`, and the interactions named in the brief.

## Verification

Fresh release builds on GitHub Ubuntu 24.04 runners, Node 26.13.0. Published beta.233 is commit `50211844ed13eb747d4875be7d0fb1cf0c171521`. Both compared versions use the same fixture program and dependency versions: Vitest 5.0.3, Jest 30.5.2, Python 3.13, pytest 9.2.0, and a real Docker pytest image. Their histories run on separate equivalent GitHub runners; hook times are descriptive, not a controlled performance score.

- `pnpm install --frozen-lockfile`, `pnpm run build`, `git diff --exit-code -- plugins`, `pnpm run lint`, `pnpm run typecheck`, `cargo fmt --check`, and `cargo build --locked --release -j3 -p squeal-cli`: exit 0 for beta.233, `9c9420acff`, and `3dcd50617d`. Build workflow `52047948601`; short-repeat workflow `52050081584`.
- Required full experiment: workflow `52049114487`, both jobs successful. One fixture contains five projects: Vitest, Jest, node:test, pytest, and pytest in Docker. Two actual Git worktrees run at once. Each project in each tree gets 40 edits: break, repair, runner configuration, add/delete a test, and switches to broken/good commits. This is 400 project edits per release. Each result read is checked against an independent plain runner on that tree's bytes; additions and deletions must also match the selected file set.
- Five rests of 126 seconds per release, followed by SessionStart on both trees. Passive observations at every rest show both registrations quiet with zero open hosts. Five `run --all --wait 60000` calls in tree B follow confirmed passes in tree A; instrumentation records zero additional test bodies in B. Five intervening `squeal stop` calls return 0; explicit starts then restore current results.
- `3dcd50617d`: the requested short repeat, eight edits per project per tree, one takeover, one stop, and two 126-second rests, successful. This includes the second macOS part, 1013c and retry repair together.
- `6286548b2d`: frozen install, build, plugin drift check, lint, typecheck, Rust fmt and release build all exit 0 in workflow `52051615720`. Coverage-on repeat `52052344928` reuses that exact saved release: five projects in two trees, break/repair/configuration, node:test and Jest coverage, one takeover, one stop/restart, and two 126-second rests, successful.

| Audit of full histories | `9c9420acff` | beta.233 |
| --- | ---: | ---: |
| Plain-runner judgments | 560 | 560 |
| Test-file rows judged | 660 | 660 |
| Wrong or non-current answers | 0 | 0 |
| Expected transition boundaries, delivered once | 60 | 60 |
| Expected silent boundaries | 32 | 32 |
| Duplicate deliveries on the immediate next hook | 0 | 0 |
| Hooks observed | 338 | 338 |
| Median / maximum hook time | 0.465 / 1.228 s | 0.442 / 0.711 s |
| Hooks exceeding 1.8 s / nonzero exits | 0 / 0 | 0 / 0 |

The audit checks notification contents, not just job exits: every failing file is named once, every recovery is named or counted once, and configuration-only changes, removal of passing tests, and unchanged rests emit no extra transition. The short repeat adds 130 plain-runner judgments over 150 file rows, 12 transition boundaries, and 118 hooks; maximum 0.951 s, no wrong answer, lost/duplicate transition, or hook over 1.8 s.

The latest coverage-on repeat adds 100 plain-runner judgments over 100 file rows and 40 per-file coverage answers. Both native Node coverage and Jest V8 coverage independently distinguish an imported but uncalled function from all its branches being called. All 40 `code --json` answers contain the known function: complexity 4, five measured lines, CRAP 20/fail with zero covered lines when uncalled, and CRAP 4/pass with five covered lines when called. There are no unknown substitutions, pending coverage observations or dropped coverage records at the 20 settled paired observations. All 102 hooks exit 0; maximum 0.424 seconds. Both rests retire every host, and takeover adds no test bodies. Some SessionStart headers in this coverage-on repeat honestly remain recorded/unconfirmed; subsequent bounded status reads confirm all five projects. This repeat does not establish immediate current headers in every case.

## Merges and interactions

**Verified by source:** all ten integration merges have empty `git show --remerge-diff` output. There is no manual resolution dropping or duplicating a part. Empty remerge output is only the textual check; the following reads and experiments check the interactions.

1. **Bell and containers.** `assembly/host/container/place.rs` uses `worker::Answer` for discovery, immediate refusal, completed runs and cleanup failures. `Answer::send` queues the result before ringing. Lost replies still ring; a worker that exits exposes its end descriptor. The wrapper sends once per terminal answer, rather than ringing on each poll. The full and short histories exercise native and container completion together.
2. **Bell, requests and taking stored passes.** Socket requests enter the owner's ringing mailbox. `Explicit::Stored` invokes `take_stored`; it does not manufacture completion of a local flight. Taking over a result removes that flight's authority in `outcomes::take_over`. The five takeovers in each full history remain correct without executing test bodies in the requesting tree.
3. **Rest and kept container sessions.** A post-rest hook confirms the producer and disk before calling results current. Closed hosts do not retain an admission that proves a running producer. A kept container listing also compares change count, image, target, launch identity, program and installed packages; pytest compares its producer/image probe. Changed configuration and new/deleted files in the histories exercise listing invalidation. All five hosts really retire at every observed rest.
4. **Concurrent container runs and takeover.** Each open run retains its own selection and cancellation token. Replacement of its container refuses that selection; it cannot certify a sibling's result. The normal result barrier still checks run identity, key and placement. Removing a local flight's authority during takeover prevents its later answer overwriting the adopted result.
5. **Reused pytest/container lists and restart.** Reuse requires matching withdrawal/change counters and fresh producer/install comparisons. Quiet confirmation is separate from reconstructing runner hosts. A list from before a configuration, file-set or commit change is never used by itself as a current-result certificate in these runs.
6. **1013c and macOS.** The new launch marks and completion pump provide absence evidence only on supported local Linux filesystems with uninterrupted watches. On macOS `local` is false and `since` returns `None`; delayed FSEvents cannot certify that a missing name never appeared. The macOS queue is cleared before queued paths are drained, and new callbacks ring again. This review checks this join in source; it adds no macOS runtime claim to the individual macOS review.
7. **Retry and bell.** `Explicit::Retries` nudges the drain and reconciles a quiet owner through the same mailbox. Matching-key requests remain with their open requesting worktree; a terminal successful/failed retry requires that owner's new current run. Claim/store writes and runner answers retain their existing bell paths. The repair changes retry ownership, not the result barrier.
8. **Coverage join.** `retain_coverage` accepts only supported local `Spec::Js` runners. Container projects remain excluded, including concurrent container runs. Each staged payload is attached to the accepted dispatch, own root and recorded time; joined mapping does not use another worktree's environment. Pending mapping makes `Journal::still` false and prevents host retirement in `Driver::idle`, so mapper completion needs no new bell: the normal owner loop polls it within 25 ms. The record's store write and analysis completion ring afterward. The 1013 absence shortcut neither accepts a coverage wire nor changes its run/key provenance. After rest, coverage analysis retains its shared-record read path separately from runner-host lifetime.

## Findings

No proven integration blocker in the completed checks. No new should-fix or nit from the source joins.

**Baseline difference, proven:** the first text-reading node:test fixture missed a dependency change in both beta.233 and the candidate; the required comparison uses imports, and this pre-existing gap is not attributed to the merges.

**Expected improvement, verified:** after the five rests, all ten candidate SessionStart headers confirm current results; beta.233 gives an honest recorded/unconfirmed header in five of ten. Immediately after an explicit stop, both versions honestly report stopped/recorded state until explicitly restarted.

## CI and limits

No local full suite was run. The required experiment is a correctness history, not the separate performance benchmark. Per-part stress and macOS runtime evidence remain in their individual reviews. A review PASS does not replace exact release-commit CI or authorize a release.

The latest available exact-head CI observation for `6286548b2d` contains passing Private material workflow `52051322636`, but no full Rust or Rust-parity result. The targeted release builds and experiments above are passing evidence for the integration review, not a full-suite substitute. A final refresh returned HTTP 403 (GitHub API rate limit), so newer results are unknown.

On predecessor `3dcd50617d`, Rust parity `52049978839` and Private material `52049963452` pass. Rust workflow `52049978772` had completed failures while other jobs remained in progress at the last successful read. Both Linux architectures fail `daemon::outer_run::a_daemon_that_a_test_started_outlives_the_recorders_of_its_run`: after the test kills retained runner hosts, relisting returns an honest unknown following SIGTERM instead of the expected failed test result. Completed macOS failures include `remote::routing::idle::owed::a_hook_that_fails_does_not_use_up_the_third_wake`, `registration::far_failure::the_old_text_ends_a_far_failure_without_a_run`, and `moving_folder::a_folder_that_moves_all_the_time_costs_no_run_and_no_runner`. The logs establish those failures; this review has not established their cause or a base comparison, and does not label them pre-existing or waived. They remain CI investigation inputs for the landing owner.

The documentation checkout has no validating Squeal daemon or listed tests; its path-scoped `squeal status --wait 60000` exits 3. No affected-test pass is claimed there. The first coverage fixture run failed an oracle assertion that wrongly required plain-runner exit 0 during an intentional failing-test step. The corrected oracle accepts exits 0/1 and retains independent checks of both test verdict and coverage; the replay passes.

Verdict: PASS for the reviewed merges and interactions, with no proven integration blocker in the required comparison or subsequent join repeats. Full exact release-head CI remains a separate, unsatisfied release gate in the available evidence.
