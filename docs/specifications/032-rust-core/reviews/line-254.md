# Joined beta.254 review

## Unverified items

- Full-suite CI for final scoped head `073e2d03f219606da75522d0571f18ec0eb26648` is not established by this review. A2 and its two targeted regressions ran there. B and C ran on original joined head `e3073d45ef193b32e155e87f90d40dd494e4b24b`; the coordinator authorized this split after the two later repairs. The updater repair has a separate PASS review.
- Original full Rust workflow 52598969643 ended failure in macOS daemon-registration and daemon-state. The daemon-registration job log API returned 404, so its cause is unavailable here. The daemon-state job failed the fixed-six-second retry-count assertion `refused_runs_with_new_names_wait_in_each_worktree`: `[2,3]` instead of `[3,3]`. The test file is unchanged from base. This does not establish a product fault in this range.
- B3 damages a witnessed active phase, freezes its holders, proves corrupt SQLite input, kills those holders and reopens. It does not demonstrate that every original live connection encountered the damaged page before exiting.
- Stable event attempts used an unsupported CLI hook command and exited 2. Stable watcher, import, sharing and direct-verdict observations are real, but its hook behavior is unverified. The coordinator explicitly accepted this limitation without another stable run. Performance measurements are outside this review and owned separately; A reports test starts only.

## Scope and evidence

Base `b144239dbabde455cccf648231870fe4e91054be`; original candidate `e3073d45ef193b32e155e87f90d40dd494e4b24b`. Reviewed the joins of 1120, 1130, 1152, 1124, plus all of `95899fdd6b`, `8d204224fd`, `c0a76098b6`, `c967e6cf67`, `e3073d45ef`. Invariants and source were reviewed before earlier review files. Final scoped head is `073e2d03f219606da75522d0571f18ec0eb26648`, adding updater repair `18a974964e` (separate review) and retained-witness queue repair `073e2d03f2` (fully reviewed here).

All executable probes ran on GitHub Ubuntu free runners through the independent probe branch. Product binaries were built once remotely and retained beside the runner bundle. The stable comparison uses the actual `squeal--v0.1.812` tag, `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`. The head probe binary is GNU Linux; packaging the probe beside the bundle is not musl shipping validation. No local Rust build or local full suite was run. Installed Squeal provided no Rust affected-test coverage; remote probes supply this evidence.

Exact original candidate checks: `pnpm run lint`, `pnpm run typecheck`, `pnpm run build`, and generated bundle drift check all exit 0 in [independent run 52601500901](https://github.com/hearsay-tools/squeal/actions/runs/52601500901), artifact `line254-verification`. Candidate CI 52598978449, Rust parity 52598973995 and Private material 52598971328 passed at the original SHA.

## A: random worktree series

All 30 control groups passed before random rows were counted. CI-import controls recorded one imported export, current imported states and zero local runs. Sharing controls recorded 46–48 inherited check states. These prove that the fixture exercised import and sharing.

Original [run 52601500901](https://github.com/hearsay-tools/squeal/actions/runs/52601500901), artifacts `A-head-0` through `A-head-14` and `A-stable-0` through `A-stable-14`; each has `controls.json`, `rows.json`, `commands.json`.

| Version | Series | Wrong passes | Other current verdict mismatches | Omitted files | Non-current observations at initial named-wait endpoint | Test starts |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original head |150|0|0|0|94|1078|
| Stable 0.1.812 |150|0|0|0|0|1071|

The 94 observations are not 94 proven permanent failures. 91 were immediate lookup-only unknowns for untouched files in unreadable-ref scenes. Three were queued at the 12-second endpoint (seeds 71, 83, 131). All edited-file current verdicts were checked against fresh direct Node runs.

### Carry-over attribution

[Run 52606292393](https://github.com/hearsay-tools/squeal/actions/runs/52606292393), `attribution-*-2-*`, captures SQL snapshots and passive 0, 1, 3, 10, 30, 60-second status samples without another run request. Smallest disparity seed 254002 edits p/0 and p/1 and removes q; untouched p/2 stays PASS. Stable immediately takes sibling r/2's pass. Base and head initially have the same passing key/result and both take r/2 within 1 second. Base with explicit CI import before start is immediately current with import origin. This is native delayed carry-over, present on beta.253, rather than a missing run for an edited file. The focused case does not by itself prove settlement of all 91 original observations.

### Durable queued state

Seeds 71 and 83 originally remained queued through 60 seconds despite exact-key current imported passes. The matched file/test known states and results existed; status still presented file 0 as queued. 131 did not reproduce on follow-up.

[Run 52608284584](https://github.com/hearsay-tools/squeal/actions/runs/52608284584), `debt-<version>-<seed>`:

| Version and import mechanism |71 after 60s|83 after 60s|
| --- | --- | --- |
| Original joined head, automatic |r/0 queued|all current in repeat|
| Standalone 1120 c0a76098b6, automatic |r/0 queued|r/0 and r/2 queued|
| Base beta.253, manual at publication |all current|all current|
| Standalone 1130 d21b9d7d8c, manual at publication |all current|all current|
| Stable 0.1.812, automatic |all current|all current|

Proven non-blocking under this review's joined-only rule: the defect also exists at standalone 1120. `results/dormant.rs` retains `Own::Stays(kept)` before its queued settlement. The retained hit can clear the engine's debt while durable `pending='queued'` remains. The early return predates this join, and the 1130 settlement is after it. Parent supplied repair 073e2d03f2 above update repair 18a974964e (separately reviewed). The complete 073e2d03f2 diff was reviewed: capture uses the planner's exact trusted whole-hit/background-debt decision; retained writer settlement requires exact key/revision and complete non-tentative evidence. Running, requested, forced, edited and local-selection work remain protected. A2 [run 52613808884](https://github.com/hearsay-tools/squeal/actions/runs/52613808884) builds this exact head once. Each new regression filter runs one test and passes: `relisting_a_queued_hit_pays_only_background_debt` (0.30s) and `a_retained_import_pays_only_the_exact_background_queue` (0.03s). Focused 71/83 have all 9 files current through 60 seconds, with no queued debt.

All 60 A2 controls pass before counting rows: one export imported, 0 local runs, 46–48 inherited sharing states. Each of 150 series per version is observed for a full 60 seconds. Each version compares 1260 files, including 218 expected failures.

| Version | Fully current series | Wrong passes | Other mismatches | Omitted files | Unknown after 60s | Test starts |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
|`073e2d03f2`|143/150|0|0|0|7|1080|
|Stable 0.1.812|150/150|0|0|0|0|1079|

The seven entries are all untouched `0.test.mjs`, lookup-only baseline and unreadable CI ref: seeds 10(p), 14(q), 50(q), 94(p), 98(p), 106(r), 118(p). A sibling has a current pass at the same key; another sibling edited its own copy. Every edited file is current with the correct verdict. These are persistent carry-over misses, not late observations. Each target remains unknown in all 0–60 second samples. [Run 52617857407](https://github.com/hearsay-tools/squeal/actions/runs/52617857407) repeats all seven seeds three times per version. The beta.253 Linux bundle comes from published tag `squeal--v0.2.0-beta.253`, commit `c395aa537def94621e38984bd12ed007815aa861`, downloaded and manifest-verified without a build. The head binary is the exact A2 binary.

| Seed | Published beta.253: unknown after 60s / 3 | Head073: unknown after 60s / 3 |
| --- | ---: | ---: |
| 10 | 2 | 1 |
| 14 | 3 | 3 |
| 50 | 1 | 2 |
| 94 | 3 | 3 |
| 98 | 1 | 1 |
| 106 | 0 | 0 |
| 118 | 3 | 2 |
| Total | 13/21 | 12/21 |

Every unknown focus file remains unknown after a valid native PostToolUse hook and ten additional seconds. Passive status reads also leave it unknown. These are selected reproducer seeds, so the repeat frequencies are not estimates across all workloads. This proves an inherited persistent gap, distinct from the earlier one-second carry delay. It is a known note under the review's base/stable rule, not a joined-only blocker.

Paired seed 94 trial 1 SQL at 60s proves the donor evidence is already committed. In head 073, p=`838fe82e44dd6645` and r=`6620b30240b07fef` have the same file 0 key `5054113261185d15b27c93c85a5bf8dd625344602196dc890914468da9a1ab04`, revision 0, pending NULL. Both file and `real-0` results at that key are PASS from r run `2f6929a78df71cde5b7ba320f8392dc9-1`; r has current own known states, p has neither. Edited q has a different key `b5c737d6aea40b6b3ecc8c85ba70669df89073a37fb29ff29695fef4fc33fff6` and a current test FAIL. Published beta.253 likewise has p=`11b87c2f670878d3` and r=`cfa46497da332cc3` at shared key `49f9e4cd55339364d03d1b90cb81422c56011eafb8388ed000c4e90690412811`, revision 0, pending NULL. Its file and test PASS come from r run `7ba0357b659bca0a42d939d8060df132-1`; p lacks both states. Its edited q has different key `586ce391012ac4caf412762d89bee3d0dd0bcd68362b1f983de2cc178022d25b` with current test FAIL. The unused pass is a sibling's run, not an import or a target run. The untouched target needs carry-over, not a new edit-triggered run. Raw queries, rows and status samples are in `carry-<version>-94-1/follow.json` and `normal.json`.

A source candidate, inferred rather than proved by event ordering: `Later.told.named` keeps one key per file; another sibling's later key can replace the useful key before the map drains. `take_later` drops that other key, unchanged-key listings do not redo lookup without a hint, and passive status can preserve the unknown. These mechanisms predate beta.253. The source paths are `rust/crates/squeal-engine/src/assembly/later.rs` (one key per file and filtering), `rust/crates/squeal-engine/src/assembly/complete.rs` (unchanged-key lookup), and `rust/crates/squeal-cli/src/status_wait/look.rs` (passive status). The actual notification order was not instrumented. The paired SQL and repetitions prove the inherited symptom, not this exact causal sequence.

## B: damage and repair

Original 60 live placements are preserved in run 52601500901, `B-<case>` artifacts. They are not a complete recovery proof: archive matching counted `.check-failed` sidecars; some snapshots preceded reimport; cached SQLite pages could overwrite damage; stable's independently-created schema lacked `import_rekeys`. Those harness outcomes are not product blockers.

B2 run 52609907155 completed: 60 healthy controls passed; 18 damage aggregates passed, 29 failed and 13 no longer proved corruption after the alleged crash. No wrong passes occurred. Its HOME-only holder filter missed native daemons, whose launch clears HOME. Therefore B2 cannot establish crash/reopen recovery or a head-only defect. B3 run 52611510835 repeats the 60 cases with socket-owner credentials, store-inode holders, matching of arguments, home variable and working folder, stopped-holder proof and a post-crash zero-inode-holder check. B3 completed: 60/60 healthy controls passed. All 60 damaged inputs remained CORRUPT after holders were killed and independently checked absent. 48 recovered with exactly one archive, reimported and settled. All 12 test_file_keys page cases were non-current at 60 seconds after two registration rounds separated by only 1 second; 0 wrong passes. The later holder audit finds no owner remains at 60 seconds. These rows do not prove an indefinite lock hold. Stable same-byte controls settled 8 sharing/edit cases and remained unknown in 4 import cases after archiving. Focused comparison run 52613256269 proves the same behavior on standalone 1124: both native versions log a 5-second stop giving back test slots, end with quarantined registration, and have no threads/processes/inode holders at 60 seconds. A later stop/start archives once and yields all 18 current correct file verdicts for cases 4/8 on both native versions. Standalone has no automatic CI reader, so its import-count gate is inapplicable. B5 [run 52614364976](https://github.com/hearsay-tools/squeal/actions/runs/52614364976) tests the next normal PostToolUse hook/start without a prior stop, immediately after endpoint and 40 seconds later. Both native versions rebuild once and settle all 18 files correctly in each case. The second event keeps them current; marks are gone. Stable was already current before its invalid hook attempts.

| Case | Joined: seconds from damage to first correct-current observation | Joined: seconds after first normal event | Standalone 1124: seconds from replayed corrupt input | Standalone 1124: seconds after first normal event | Stable before event |
| --- | ---: | ---: | ---: | ---: | ---: |
|4, sharing|74.207|6.914|82.360|14.892|10.562|
|8, edit|72.864|5.393|73.168|5.576|7.615|

The deliberately passive 60 second endpoint is included in the native totals. These are observation bounds, not intrinsic recovery latency. A first early start says `Unavailable`; starts while the owner ends report clone-lock refusal. The next normal event reports starting/no results, then correct current PASS or FAIL. No result is presented as current during the gap. This is a proven delay note, accepted by the coordinator, rather than a blocker. The other ten cases passed the same normal-session sequence once each on the joined head in [run 52615974551](https://github.com/hearsay-tools/squeal/actions/runs/52615974551), artifacts `B6-<case>`. All rebuild exactly once, clear the mark and finish with 0 missing files, 0 wrong passes and 0 current-verdict mismatches. Observations are 70.400–74.483 seconds from damage and 3.637–6.936 seconds after the first normal event. Import cases each compare 480 file verdicts; sharing/edit cases compare 18.

B total: 60/60 healthy controls pass. 48 damage cases recover in the initial registration sequence; all 12 deeper test_file_keys cases recover after the next normal session event, confirmed by B5/B6. 60/60 eventually settle correctly; no indefinite sibling wait, no wrong pass, exactly one archive per case. The 60 second passive gap and native 5 second owner shutdown remain a note. Stable's four import endpoints remain a note, with no claimed valid stable hook follow-up. Every case has a no-damage control with identical reads. SQLite queries and raw file reads/writes run in separate short-lived processes. Exact private HOME identifies fixture holders, including Node runner descendants. Corruption requires SQLite CORRUPT/NOTADB or explicit integrity diagnostics; BUSY/LOCKED and unrelated oracle errors remain unverified. A failing healthy control makes the damage result unverified. Stable comparisons restore the exact native main/WAL/SHM bytes at the same paths twice, after the oracle and before stable's first product call. Archive matching excludes sidecars and supports both version formats. Settlement, wrong verdict, reimport and archive outcomes are compared separately.

## C: conflict and repair mutations

Run 52601500901, 12 `C-<case>` artifacts with baseline/mutant logs. All 12 baselines pass. 9 mutants fail assertions; 3 survive; 0 compilation failures. Cargo's final `error: test failed` line was corrected from an initial harness misclassification by inspecting actual panic and test-result lines. Raw logs remain unchanged. Baseline and mutant both relocate pre-existing test-only hardcoded temporary roots to the runner-owned TMPDIR; product logic is untouched apart from each mutation.

| Mutation | Test filter | Result |
| --- | --- | --- |
|Remove protected-run admission recheck,95899fdd6b|a_run_committed_between_snapshot_and_import_stays_protected|killed|
|Remove mapping admission recheck,95899fdd6b|a_changed_map_declines_the_whole_plan_before_placing_any_rows|killed|
|Remove gzip bound,8d204224fd|a_shared_bundle_explains_a_limit_across_gzip_members_before_parsing|killed|
|Remove inventory wait,c0a76098b6|a_failure_a_carry_or_the_wrong_commit_never_reach_the_store|survived|
|Erase SQLite error identity,c967e6cf67|a_busy_import_is_still_lock_contention|killed|
|Swallow kept-selection SQLite error,e3073d45ef|a_kept_selection_marks_damage_first_seen_reading_imports|killed|
|Remove exact queue settlement,1130 merge|adoption_pays_the_exact_queue_only|killed|
|Remove result touching,1130 merge|ten_adoptions_touch_each_result_once_after_the_hour_and_only_on_a_hit|killed|
|Give imported hit inherited origin,1130 merge|a_shared_pass_and_an_import_must_still_have_their_evidence|survived|
|Remove persisted claim-wait publication,1130 merge|status_gets_the_wait_only_for_the_queued_key_and_ps_gets_one_count|killed|
|Disable displaced-plan retry,95899fdd6b|looks_again_when_ci_publishes_late|survived|
|Allow tentative hit to settle queue,1130 merge|provisional_or_unconfirmed_answers_leave_the_queue_alone|killed|

Survivors are test-strength notes. The origin test does not assert origin kind. Late-publication alone does not force admission displacement. Removing a test synchronization wait is timing-sensitive and did not go red in this run.

## Source review

- Import admission rechecks protected runs and mappings before writing; a displaced plan schedules a retry. The unpack limit spans gzip members.
- c967e6cf67 preserves SQLite's structured error identity through the importer; e3073d45ef propagates SQLite errors out of kept selections without relabeling non-SQL errors as corruption.
- Merge seams retain both shared reader and slots; both merge-hold and claim-wait resets; import signalling and bounded claims history; exact adoption queue settlement, result touch and imported origin.
- 1152 updater subtree and install script match standalone 4176aa2311. No updater merge conflict was found. Its own repair review is separate.
- The macOS `status_at::live::regressions::simultaneous_zero_wait_runs_join_a_shared_key` fixture configures no shared ref, so 1120's automatic reader is inactive there. The complete `status_at` implementation is unchanged from base. `status_at/checkout.rs` already returns ENOENT on base when prior checkout key rows survive an absent checkout directory. Therefore the source permits the base symptom; the cause of the reported 210 ms disappearance is unverified. Do not attribute it to 1120 from that log alone.

## Verdict

PASS `073e2d03f219606da75522d0571f18ec0eb26648` under the assigned join-review criteria. No demonstrated joined-only blocker, wrong current verdict or fault in the five originally unreviewed commits remains. The inherited persistent carry-over gap is real: A2 has 7 unknown files after 60s, and published beta.253 reproduces 13/21 selected repeats versus head's 12/21. All edited files are correct/current. B has 60/60 eventual correct recoveries with a next-normal-event delay for 12 deeper cases. C kills 9/12 mutations; its 3 survivors are coverage notes. The original range and the full 073e2d03f2 repair were reviewed. This verdict does not certify the unverified items above or claim all files settle.

Raw evidence is grouped by the linked GitHub run IDs and artifact names above. Each A group includes commands, controls and rows; each carry group includes SQL snapshots and hook follow-up; B groups retain holder, corruption, archive, import and verdict observations; C groups retain baseline and mutant logs. Probe scripts are preserved on branch `cez/60735288-rev-254` at `9d2db92c294a3a3df55e5b4dc57cebf5f1155799`.

## Coordinator's note (29 December 2026)

Recounted from the raw rows: A2 150 series and 1,260 files per version, 218 expected failures, 0 wrong passes, 0 mismatches, 7 files not current with the head and 0 with stable; test starts 1,080 and 1,079. B3 60 controls pass, 60 inputs corrupt at the reopen, 48 pass and 12 fail, all in `test_file_keys`; B6 10 of 10 right. Full CI for `073e2d03f2` passed later (runs 52615850417 and 52613240850). The cause of the persistent carry-over gap was then proven in row 032-1159: two siblings report the same file with different keys in one batch and only the last report is kept; an unreadable CI ref is not needed. The unsupported stable hook call means that stable's side of A2 rests on its file watcher.
