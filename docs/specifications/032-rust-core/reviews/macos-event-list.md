PASS 9444859b899131d938a1612dc59b3e7e5b33203d

Row 032-1021. Original range `07755cbf39c8f8811c896975a275228c2e1066b0..7425d35b30847f39bd7018120557123f6b73feb9`; final bounded re-review through `9444859b899131d938a1612dc59b3e7e5b33203d`. The original head failed one proven test-oracle blocker, B1. The final candidate closes it. No introduced shipping-code blocker has been proven. Independent reviewer; no product edits.

Zero open blockers introduced by this range; B1 is closed. The pre-existing normal-use delivery defect and all failed runs remain disclosed below.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`; candidate identity checked. All builds, stress probes, repetitions and injected faults ran on GitHub's free `macos-26` or `ubuntu-24.04` runners. Shell probe steps use `set +e`. Failed observations stay in their planned series. Compile failures and zero-test selections do not count as red proofs.

Exact original-head repository gates in [52065425966](https://github.com/hearsay-tools/squeal/actions/runs/52065425966): `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build`, `git diff --exit-code` all exit 0. No tracked drift. Final exact-head gates: [52073632748](https://github.com/hearsay-tools/squeal/actions/runs/52073632748), the same five commands at `9444859b899131d938a1612dc59b3e7e5b33203d`, all exit 0 with no tracked drift.

Squeal lists zero default test files and no Rust coverage. The requested Rust loops and review probes therefore ran directly on CI. Documentation affected status is unverified: two `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/macos-event-list.md` calls each exit 3 after 60 seconds with `Selection: unknown` and `remote dormant; tests not listed`. No documentation affected-test pass is claimed; the explicit CI evidence above is separate.

Release images use `cargo build --release --locked -j 3 -p squeal-cli --bin squeal`. The product comparison uses the candidate's common test wiring and swaps only `squeal-watch/src/fsevents.rs`; daemon `lib.rs` adds only a `cfg(test)` module and a dev dependency. This is a hybrid control, not an untouched base test tree. The final repairs change three test files only; shipping source is unchanged from the original reviewed head.

| Evidence | Actual result |
| --- | --- |
| Independent native boundaries, [52062182666](https://github.com/hearsay-tools/squeal/actions/runs/52062182666) | Four tests pass: all system-loss flags before noise filtering; overcapacity; chunks, repeated paths and second callback; concurrent 10,000-path accounting. |
| Release bursts, [52071617506](https://github.com/hearsay-tools/squeal/actions/runs/52071617506) | 40 break/repair pairs per version: 30 single and 10 with a second burst 100 ms later. All 160 phase states reach the expected new-key current outcome and equal the plain runner. Delivery remains red: 53/80 missing-news phases per version; 27/80 phases per version include told news, quiet repeat and final named status. |
| Changed-test repetitions, [52062694610](https://github.com/hearsay-tools/squeal/actions/runs/52062694610) and completion [52072823387](https://github.com/hearsay-tools/squeal/actions/runs/52072823387) | 34 selected tests, 30 rounds per watcher version on macOS and 10 on Linux: 2,040 completed macOS invocations (base 988/1,020 pass; head 1,019/1,020), plus Linux 680/680 pass. The base has 30 expected old-watcher busy-folder losses and two other retained failures; head has one retained history count failure. |
| Eight changed-test red proofs, [52062566853](https://github.com/hearsay-tools/squeal/actions/runs/52062566853), [52064612671](https://github.com/hearsay-tools/squeal/actions/runs/52064612671) and native reversion | Eight distinct original assertions reject broken rules; table below. |
| Original first-proof differential, [52065141064](https://github.com/hearsay-tools/squeal/actions/runs/52065141064) | Proves B1 on the original head. |
| Same mutant after repair, [52066936766](https://github.com/hearsay-tools/squeal/actions/runs/52066936766) | Baseline passes; wrong original proof is rejected. |
| Interleaved history, [52068492546](https://github.com/hearsay-tools/squeal/actions/runs/52068492546) | Base 86/100, head 79/100 pass. Every failure is the same run-count race around a pre-restart failure confirmation; no lost result or wrong pass. |

The original full-suite author run [52058712906](https://github.com/hearsay-tools/squeal/actions/runs/52058712906) finished red: Linux `a_daemon_that_a_test_started_outlives_the_recorders_of_its_run` encountered an unknown listing after a Node runner SIGTERM; macOS CLI `rejected_pass_cannot_cross_commits` exited 3 with a missing disposable checkout directory. Other macOS groups and Cargo passed. Their introduction by this range is unverified. A final exact-head full-suite pass is not certified by this review.

The original remote job hit its workflow watchdog after 150 base and 132 head completed passes. The completion run supplies exactly the 18 missing planned head observations; combined remote selection has 30 completed observations of every test per version, 300/300 pass. The watchdog interruption remains an unverified invocation, not a passing verdict or a failed assertion replaced by a retry.

## Release bursts and receipt diagnosis

Release images compare the original base and head shipping watcher implementations. Each version receives 40 break/repair pairs: 30 single bursts and 10 pairs whose second burst begins 100 ms later. There are 80 phases and 100 pulse bursts per version, with 3,000 to 20,000 changes across ordinary writes, package-install noise and deletion/recreation. The tested dependency changes inside each pulse. After a common physical quiet boundary, a read-only SQL observation must see its changed key and expected current outcome before running the plain test command or invoking a hook/status command.

Every phase reaches that new-key current state, and the plain runner agrees. No wrong transition, duplicate transition, wrong named status or daemon exit was observed in the final series. However, 53/80 phases on **each** version fail to tell the expected transition within the 10-second polling window. Only 27/80 phases per version complete all delivery, quiet-repeat and final-status assertions; the failed phases are not green status/delivery observations. This fulfills the planned input counts, not a claim that alerts passed.

| Metric, milliseconds from final tested write | Base | Head |
| --- | --- | --- |
| New-key current, all 80 phases, median | 2241.4 | 2341.4 |
| New-key current, all 80 phases, p95 | 6177.3 | 5452.4 |
| New-key current, all 80 phases, maximum | 7425.4 | 7800.3 |
| Told result, 27 successful samples only, median | 3466.0 | 3480.8 |
| Told result, 27 successful samples only, p95 | 7923.9 | 6429.1 |
| Told result, 27 successful samples only, maximum | 11805.3 | 8102.5 |

The told-time samples are selected by success; the other 53 per version are censored at the polling deadline after readiness and plain verification. They cannot establish an overall delivery speedup. The input distributions and failure counts are equal, but the individual failing phases need not match.

Explicit Write followed by Read packets did not eliminate this shared fault in the large accumulated-history series. `boundary/short.rs::ask` ORs an earlier unanswered engine edit into the current packet's edited flag. Thus a real Read may still require the same failing uncovered-edit input. This source path is shared by base and head. The shorter packet discriminator below establishes that a Read with no such carried edit can recover; it does not guarantee every Read recovers. No event-list-specific worsening or wrong current result was established by the full series.


Earlier corrected-input run [52064828697](https://github.com/hearsay-tools/squeal/actions/runs/52064828697) reached the expected new-key current SQL result and plain-runner outcome in all 80 phases per version. Base had 58 missing-news phases and one additional explicit unsynced status; head had 68 missing-news phases. The unsynced status was exit 3 with no verdict, not a wrong pass. Those failures remain recorded. Source-to-current medians were 2079.4 ms base and 1849.2 ms head; p95 4741.4 and 4745.8 ms, maxima 7232.1 and 6496.9 ms. Successful-only told times were biased by missing messages and are not a passing delivery result.

The silence led to a real, pre-existing cross-platform defect, not an event-list regression. [52070779493](https://github.com/hearsay-tools/squeal/actions/runs/52070779493) reproduces the same silence on Linux and macOS with an abbreviated packet; an explicit Read packet immediately tells the owed transition. Real Bash and custom MCP packets normalize to the same `edited=true` path. `context/warning.rs:28` refuses over 2,048 changed paths since registration before filtering non-code files; an outside-root canonicalized link also refuses. That mandatory uncovered-edit input fails before ordinary test-news projection. The error maps to `Unavailable` and the hook exits 0 silently. An answered engine can therefore have current failure news which an edited-tool boundary does not tell.

Normal-packet release comparison [52071866510](https://github.com/hearsay-tools/squeal/actions/runs/52071866510), five exact versions, 32 phases each: one edit and a 3,000-file burst; Bash and MCP; failure and repair; four boundaries at each cadence 0.5, 1, 3 or 10 seconds, then Stop. All 160 phases agree with SQL and the plain runner, with no setup error or engine-ended error. Stable 0.1.812 tells at the first tool call in every phase. Betas 207, 222, 234 and source `f701cababdbee3788db317af7a03610e6e19b6ed` tell at the first tool after one edit, but stay silent at all four tool calls after a burst (64/64 owed calls per beta), including calls ten seconds apart. Stop tells every owed burst transition. Their own logs say engine answered in 37–73 ms, then `nothing told: Unavailable`; refusal takes 51–89 ms. The earliest measured affected beta is 207, not a claim about the introducing commit.

Beta.234 recovery controls [52072097633](https://github.com/hearsay-tools/squeal/actions/runs/52072097633), all six cases complete: setting `delivery.uncoveredEdits=false` restores the next Bash notification; a new session's registration explicitly names the current failure. A changed tracked folder link outside the project, and a checkout between branches differing in 2,500 files, each reproduce silent Bash. Separate prompt-first and Stop-first controls each tell the owed transition; the following hook is quiet. These results and the normal-use severity were sent immediately for a separate repair.

Reachability was read from the adapters and recorded payload fixtures: Claude main and ordinary subagent Bash/custom batches are edited; Codex `PostToolUse` and Antigravity after-tools `PreInvocation` are always edited; OpenCode `after` and pi `turn_end` mark Bash/custom tools edited. No actual malformed or missing `tool_calls` is required. Claude's known read-only tools bypass this input; internal empty-agent-type forks are separately excluded.

An earlier run, 52061964999, was cancelled and excluded for an invalid no-path JSON parser and package noise outside the watched root. One stable diagnostic used an unsupported hook CLI and is excluded; the corrected comparison uses its installed hook scripts. These are probe corrections, not ignored product failures.

## Watcher invariants and result

Derived from base before reading the candidate or author explanations:

- Names are hints for observing latest bytes, not an obligation to validate every intermediate version. Duplicate names may merge within a pending observation; a later edit after draining still needs another hint or explicit loss.
- Filtering may forget only known irrelevant names. Unknown/outside-root/overlong paths and OS loss cannot become a clean drained result. System loss flags take precedence over Git noise filtering.
- Capacity loss at callback or Feed requires reconciliation. Neither a full queue nor a second producer burst may silently discard possibly relevant names.
- Clearing a wake cannot strand paths produced during draining. Hard-link vnode events and root lifetime remain independent sensors.
- A quiet current result and its transition receipt must agree with the plain runner for the tested source's latest bytes. Errors and loss must remain explicit.

The candidate preserves these boundaries in source and the four independent callback tests. The internally unbounded channel is admitted by a 16,384-path atomic reservation; failed admission/send undoes its reservation and marks loss. Each consumer chunk removes at most 512 actual paths and subtracts exactly that count. A full chunk rearms NOTE_TRIGGER; concurrent reservations conservatively occupy capacity until consumed. Callback completion rings after publishing; the owner also pumps periodically. OS overflow/root/unmount flags still mark loss before path exclusions. Feed's separate 4,096 cap still reconciles on overflow. Hard-link ownership/drop handling is unchanged.

No shipping watcher fault introduced by the reviewed range was proven in this audit. The bounded history investigation below identifies the extra-run mechanism. The full burst result is recorded above.


## Test oracle audit

The ordinary beside-edit helper retries macOS `WouldBlock` only, for nominally five seconds; an individual call can consume its own deadline. A successful answer and callback assertions escape it. A wrong one-off refusal can therefore be hidden on macOS where Linux would expose it. These cases guard eventual after-edit content, not availability of the first call. The bench helper is broader: a fresh nonwaiting status expecting exit 0/1 retries any exit 3 without identifying its cause. Explicit refusal cases, waits and bench-run stay single-shot. These limits are disclosed; no second introduced replacement of a wrong successful answer was found.

The pre-existing `service/boundary/reread/lost.rs::told`, already in beta.234, retries silence for eight seconds on macOS. It can hide wrong first silence or latency. It still checks the first nonempty text and two immediate quiet repeats, and quiet iterations do not spend a news receipt. It is outside this range. Permanent lost news and wrong nonempty answers still fail.

The final status-wait trace permits arbitrary nulls but at most one definitive false before the full look; a second false fails. Held-run full-read and first settled exit/verdict assertions remain. Setup marker waits do not consume result receipts. The CLI revision-stability setup has no outer deadline; the repetition watchdog preserves an unfinished invocation rather than certifying it.

All 30 changed test/support paths were audited, including test-only wiring and dependency changes. No tests were removed or renamed. The following 34 direct tests and representative helper consumers form the required selection; this is not a claim to have repeated every indirect helper consumer in the suite. The table states the concrete broken rule still rejected by its assertion; the next table distinguishes the eight executed fault injections from source-only audit.

| ID and test | Rule guarded after the repairs |
| --- | --- |
| T01 `status_wait::looks::a_wait_makes_no_full_look_while_its_file_runs_and_hears_of_the_end_soon` | Reject a full read during a held run, a wrong final result, or a second definitive false before the full look. |
| T02 `run::newer_revision::a_scratch_file_created_and_removed_keeps_the_verdict` | Credit an obsolete revision or run an irrelevant scratch edit again. |
| T03 `run::newer_revision::a_removed_or_renamed_test_file_leaves_the_checkpoint` | Retain a removed test or omit its renamed failing successor from the checkpoint. |
| T04 `run::newer_revision::an_edited_input_counts_with_its_new_key` | Credit the pre-edit passing bytes for the now-failing y.test.mjs. |
| T05 `run::newer_revision::an_input_changed_and_changed_back_as_two_revisions_runs_again` | Credit the first run after a recorded edit and revert. |
| T06 `hook_read::live_reads::uncovered_edit_is_probed_before_sql_and_checked_again_before_offer` | Offer no uncovered-edit message, or keep the same prepared offer valid after peer.mjs disappears. |
| T07 `hook_read::live_reads::edited_post_confirms_dispatch_but_not_result_or_disk_movement` | Normalize a changed key, revision, ledger stamp or known-state summary in the guard. |
| T08 `hook_read::live_reads::edited_post_never_offers_queued_hold_end_counts_after_dispatch` | Offer queued hold-end wording as current after dispatch. |
| T09 `hook_view::historical_failure_and_the_told_check_retired_by_a_delisting` | Keep a delisted file current or erase its historical failure. |
| T10 `mixed_flight::races::ignored_listing_withdrawal_refuses_even_after_revert` | Allow the old guard after withdrawal/revert, or forget the withdrawal epoch. |
| T11 `registration::analysis::manual_lint_releases_only_the_requested_snapshot` | Auto-release manual lint before request or publish the previous lint snapshot as new. |
| T12 `registration::far_failure::the_old_text_ends_a_far_failure_without_a_run` | Rerun the far test instead of inheriting the exact old input result after revert/restart. |
| T13 `registration::live::linked_backlogs_race_one_slot_then_edits_can_exceed_it` | Launch both linked backlogs through their one shared slot. |
| T14 `registration::faults::moves::a_reset_that_changes_no_file_is_reported_without_a_wait` | Lose the no-file soft reset, or wait for held listing on the reset hook. |
| T15 `registration::faults::moves::the_report_of_a_commit_comes_with_the_same_call` | Report ordinary commits only after the hook returns. |
| T16 `registration::faults::publication::a_listing_joined_after_a_failed_step_is_still_compared_with_disk` | Reject a wrong first proof key/path/input closure; only identical-input replacement after a witnessed withdrawal or pending unchanged publication may recover a refusal. |
| T17 `registration::faults::publication::a_joined_listing_is_still_compared_with_disk` | Reject a wrong first proof key/path/input closure; only identical-input replacement after a witnessed withdrawal or pending unchanged publication may recover a refusal. |
| T18 `service::faults::status_queries::edited_fresh_read_checks_current_states_once_including_alongside` | Duplicate STATUS reads within the successful projection, allocate disjoint status snapshots or omit peer.mjs unknown. |
| T19 `service::faults::hooks_test::driver::fast::live::envelope::first_paid_loss_is_quiet_twice_then_a_new_fingerprint_needs_a_vote` | Spend a new fingerprint before its vote or deliver the same paid failure again. |
| T20 `service::faults::hooks_test::driver::slow::live::group_run_rejected_then_accepted_failure_and_recovery` | Lose a rejected report, duplicate a paid report or fail to settle recovery at the newer key. |
| T21 `service::bench::checkpoint_rekeys_named_wait_recovers_and_peer_inherits` | Return pass for the broken helper, wrong inheritance/executed count, or claim a verdict on a deadline. |
| T22 `service::bench::analysis_waits_for_code_and_oxlint_on_each_revision` | Publish old analysis as the current revision or claim settled lint before writer release. |
| T23 `moving_folder::a_folder_that_moves_all_the_time_costs_no_run_and_no_runner` | Lose the independent edited source failure, kill/restart its runner due to irrelevant folder churn, or return mostly false/timeouts. |
| T24 `remote::routing::discovery::superseded_scan_stops_before_walking_the_remaining_files` | Never supersede the first scan (count==FILES), or exceed the remaining queue budget after the sampled cut. |
| T25 `contract::lost::process_lost_process_costs_only_its_own_run` | Credit a killed unfinished process as pass or cancel the unrelated gate command. |
| T26 `contract::lost::pytest_lost_process_costs_only_its_own_run` | Make a partial pytest file current or discard its already-finished independent file. |
| T27 `contract::lost::container_lost_process_costs_only_its_own_run` | Treat a partial container payload as whole or drop its independent process command. |
| T28 `contract::cut::process_stop_in_the_middle_of_a_file_is_no_pass` | Accept a partial file after an explicit stop. |
| T29 `remote::routing::idle::boot::a_second_edit_survives_a_wake_that_outlasts_its_scan` | Forget a second edit while a wake outlasts the scan, or count that in-progress wake as failed too early. |
| T30 `remote::routing::idle::owed::a_request_when_the_third_wake_fails_wakes_again` | Spend a newer request in the failure of the older third wake. |
| T31 `remote::routing::idle::owed::a_hook_that_fails_does_not_use_up_the_third_wake` | Use up the third wake merely because its hook refused. |
| T32 `hosted::startup::control_an_unhosted_failed_start_clears_a_running_claim` | Leave the failed unhosted registration claim marked running. |
| T33 `a_live_root_holds_its_lock_until_retirement_returns` | Release root ownership lock while its live registration still exists. |
| T34 `a_look_at_the_entries_of_the_root_loses_no_event_of_a_busy_folder` | Silently lose distinct busy-folder hints during root entries look, or substitute loss/reconcile for exact paths. |

## Eight distinct changed-test red proofs

Each injected case executes exactly one unchanged original test, with a passing unmodified baseline, then rejects the broken product rule at its own assertion. The eighth case reverts the watcher product change in the scratch harness. Earlier setup/compile errors are excluded.

| Test | Broken product rule | Original red |
| --- | --- | --- |
| `hook_read::live_reads::uncovered_edit_is_probed_before_sql_and_checked_again_before_offer` | An uncovered path disappearing before offer confirmation invalidates the offer. | hook_read/live.rs:140; run52064612671 |
| `hook_read::live_reads::edited_post_confirms_dispatch_but_not_result_or_disk_movement` | The immediate edited-post guard rejects SQL key, revision, ledger and outcome changes. | hook_read/live.rs:265; run52064612671 |
| `hook_read::live_reads::edited_post_never_offers_queued_hold_end_counts_after_dispatch` | Hold-end counts cannot accept queued-to-running dispatch under their original proof. | hook_read/live.rs:248; run52064612671 |
| `registration::analysis::manual_lint_releases_only_the_requested_snapshot` | An unknown group rejects a whole manual-lint batch before releasing any work. | registration/analysis.rs:112; run52064612671 |
| `registration::faults::publication::a_joined_listing_is_still_compared_with_disk` | A successful joined-listing read reports the revision that includes the intervening edit. | registration/publication.rs:246; run52062566853 |
| `moving_folder::a_folder_that_moves_all_the_time_costs_no_run_and_no_runner` | A folder moving outside observed test inputs leaves confirmation live and mostly affirmative. | assembly/moving_folder.rs:158; run52062566853 |
| `service::faults::hooks_test::driver::slow::live::group_run_rejected_then_accepted_failure_and_recovery` | An explicit group request returns the count of test files it queued or joined. | service/slow/live.rs:152; run52062566853 |
| `a_look_at_the_entries_of_the_root_loses_no_event_of_a_busy_folder` | A busy-folder look yields every one of4,500 distinct changed names without loss. | native busy-folder: loss=Some(Dropped),30/30; run52062694610 |

A separate cache predicate mutant survived the status-query fixture; it did not demonstrate a second query in that fixture and is neither counted nor presented as proof of a lost test guard. M03, M06 and M07 print custom assertion messages; retained logs, source location and exact executed counts establish their reds without rerunning.


## Original blocker B1, closed in the final candidate

**B1 — proven: the failed-step joined-listing test accepts a wrong first successful proof.** `rust/crates/squeal-daemon/tests/registration/publication.rs:6–12,214`.

The row must retain tests that reject their broken product rule. This test protects a reader joining the listing after a failed step: its returned successful fresh proof must include the intervening edit. Base immediately compared that original proof. Candidate `stands` turns false confirmation into WouldBlock and obtains another fresh proof on macOS, so a defective first proof can disappear without inspection beyond fresh/revision.

Differential [52065141064](https://github.com/hearsay-tools/squeal/actions/runs/52065141064) changes only the first successful nonempty `Handle::fresh` result: append a unique suffix to its first file key once. Both unmutated test variants pass. Candidate test passes after printing that it asked again. Restoring only the base direct assertion rejects the same defect at line214 with `Kind(WouldBlock)`. Each mutated process records exactly one injection and executes exactly one test; tracked source is restored. The workflow parser expected a boolean assertion and labelled the original unwrap rejection inconclusive. The retained log establishes the original assertion rejection without a rerun.

This demonstrates lost producer-oracle coverage; it is not a naturally occurring wrong delivered answer. Production comparison correctly rejects the defective proof. The blocker is the explicit review requirement that the changed test still catch the first-proof fault it formerly caught.

Bounded repair: independently assert the first successful proof contains the required edited input/key fields before allowing a new proof after genuine later movement. Preserve refusals caused by legitimate concurrent edits. Inspect other successful-answer replacement sites. T17 uses the same helper, but its replacement pattern already existed at base and is not a second introduced blocker.


## Bounded repairs and remaining verification limits

`0570e1f8e9` compares the original proof first; any replacement must retain every file's path, verified key and closure inputs, with an increased withdrawal counter. `c3dc0f9a71` tightens the status-wait trace. The independent original bad-key mutant at c3dc is rejected; `#[track_caller]` reports its test callsite rather than the helper, so the existing log was classified without rerunning.

The first repair's clean macOS campaign failed three of fifteen joined-filter rounds at `nothing moved`. `dbbeb37493` adds test-only counters for a positively observed unchanged revision publication: `Cut::BeforePoll` must see a pending `Write::Revision` with no changed pass, after the last answered `Cut::Fresh`. Only an error refusal may use that observation; a false comparison still needs an actual withdrawal. Identical proof inputs remain mandatory. This distinguishes a legitimate temporarily unrecorded look from an invented refusal without accepting a wrong first proof.

Author campaign [52069904833](https://github.com/hearsay-tools/squeal/actions/runs/52069904833) was inspected: 179/180 clean macOS rounds passed; one failed at the earlier initial-listing receive timeout, not the proof-confirmation assertion. Movement-only control passed; wrong key, wrong key plus movement, wrong inputs plus movement, false refusal and busy refusal without a witnessed look all failed their intended assertions. Three busy-refusal trials stayed red. An earlier callback mutant did not compile without dev-harness and is not counted; it supplies no proof. The independent eight red proofs above stand separately.

`9444859b89` changes only the engine test scratch destructor: cleanup still runs, and cleanup errors still panic normally; during an existing panic it avoids a second panic aborting the whole test process. The original test remains failed. [52071616187](https://github.com/hearsay-tools/squeal/actions/runs/52071616187) was inspected: root-name tests 40/40 rounds and moving-folder tests 25/25 rounds pass. This does not erase the earlier initial-listing timeout or the known rare `an_unknown_without_a_proof_costs_one_hook` Unavailable reported by the author. No such engine-ended error was observed in this review's own runs.

## History and execution anomalies retained

The required macOS series had candidate history test T12 fail once (round 20, four runs versus three, restart true). Control T13 failed once (round 21, runner-start bytes `b"xx"` rather than `b"x"` at registration/live.rs:55). The preceding notification count was exactly one and passed: this is duplicate execution evidence, not duplicate message delivery. Its original log and run 52062694610 remain retained. Control T20 also had one Busy unwrap; native busy-folder fails all 30 rounds with the old watcher, as expected from the changed rule.

A separate 40-round paired history series, [52066296829](https://github.com/hearsay-tools/squeal/actions/runs/52066296829), failed once on base and five times on head. This did not close the apparent rate difference. The requested interleaved series on one macOS runner used two prebuilt images, common instrumentation, alternating order and 100 rounds per version. Base failed 14/100, head 21/100; paired outcomes were 68 both pass, 18 base-only pass, 11 head-only pass, 3 both fail (exact paired two-sided p=0.265). This does not prove equal rates, but the traced mechanism is shared.

All 35 failures select the fourth run for `far.test.mjs` as Backlog at the same failure key and withdrawal count, before the initial-broken snapshot and before either restoration cycle. The new failure intentionally queues a confirmation (`results/again.rs`, assembly/second.rs); it preserves the existing result while confirming. The run row is saved at retirement, so the later count can be four when the earlier count was three. The same fourth selection occurs in 197/200 traces, including 162 passing cases. Representative base round 7 and head round 21 have the selection before restart and the persisted row after restart; passing head round 7 selects it too but does not persist that row within the sampled window.

Across all 200 traces, stored result witnesses and broken-source keys match before/after restart; no selection or withdrawal occurs between restart and its immediate snapshot; the named far state remains fail/current. No lost result or wrong pass was observed, and no restart-triggered spurious withdrawal explains the fourth run. The precise cancellation/persistence timing distinguishing passing and failing cases remains unmeasured; a completed run row can include a cancelled batch. Instrumentation can affect timing and these rates are diagnostic, not an uninstrumented performance estimate.

## Author reasons, read last

The original commit explanations were read after the independent invariants, shipping-source and test-oracle conclusions had been established. The author attributes the product change to the former 4,096-path batching/admission loss and describes chunked consumption; the implementation remains explicitly bounded at 16,384 admitted paths, with reconciliation on loss. The test reasons cite late macOS setup/edit events, scan work already answered at cancellation, a held wake reading its predetermined refusal before publishing its marker, an eventual reset report, repeated null queries before a full look, and shell parsing before fixture rewrite. Those reasons match the inspected timing seams, but did not excuse B1: its original successful-answer replacement was independently demonstrated and required repair. The final source and injected failures, rather than those explanations, support the verdict.
