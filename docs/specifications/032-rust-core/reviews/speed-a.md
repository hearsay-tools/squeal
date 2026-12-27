PASS d4c7d4555f61df21b66c654db91b7cff1b4f5cbb

# Speed A: integration review

Zero proven blockers and no new repair finding. Reviewed exactly `c0d058930eb1ea41f5f97de6bc2c68d277ab7ef3..d4c7d4555f61df21b66c654db91b7cff1b4f5cbb`, 14 commits, against rows 559, 560 and 574 in `tasks/beta-7.md` on `origin/main`. The review concentrates on new commits `b79aaf4d19` and `e60357dbd7`, and the composition with betas 35 through 53. It does not repeat the earlier independent reviews of the original mechanisms. B and C were reassigned to another reviewer and have no verdict here.

## Verification

The findings branch was created from `origin/main` as requested. Execution used a separate exact-candidate snapshot, with HEAD equal to the full SHA above and tracked tree `03724d969e9c7b3fd9904821c0a27831e919aee0`. All heavy work ran in an owned secret-free boat.dev sandbox. `GIT_NO_REPLACE_OBJECTS=1` was set. Tests used disposable repositories and stores, four Cargo build jobs and one Rust test thread. No live store, pool, installation or machine setting was modified.

| Command or check | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile`, pnpm 12.15.0, Node 26.13.0 | Pass |
| `pnpm run lint` | Pass; 5,565 files, three warnings and two infos, no fixes |
| `pnpm run typecheck`; `pnpm run build` | Pass each; five plugin builds reproduced |
| `git diff --exit-code` and tracked status after build | Clean |
| In `rust/`: `cargo fmt --check` | Pass |
| `cargo clippy --locked -p squeal-scheduler -p squeal-engine -p squeal-remote -p squeal-daemon -p squeal-cli --all-targets -- -D warnings` | Pass |
| `cargo build --locked -p squeal-cli` | Pass; one unused-mut warning |
| `cargo test --locked -p squeal-scheduler --test older -- --test-threads=1` | 10 passed |
| `cargo test --locked -p squeal-engine --lib keying:: -- --test-threads=1` | 5 passed |
| Engine assembly `first_part::` | 19 passed on each Node, including two routed-lane cases |
| Engine assembly `twice::` | 2 passed on each Node |
| Engine assembly `edit_first::` | 6 passed on each Node |
| Engine assembly `look_again::` | 4 passed on each Node |
| Engine assembly `left_out::` | 5 passed on each Node |
| Daemon library `first_part::` | 5 passed on each Node |
| CLI `checks::store::` | 6 passed on each Node |
| Three independent integration probes | 3 passed on each Node |
| Forced full-key comparison control | Same refusal decisions as the candidate shortcut |
| Remove only the new rest repair | Expected failure, exit 101; restore repair and tracked tree is clean |

Both Nodes means 26.13.0 and the floor 22.19.0, explicitly supplied through `SQUEAL_NODE`; paired daemon cases also received the other executable through `SQUEAL_PEER_NODE`. Assembly commands were `cargo test --locked -p squeal-engine --test assembly <filter> -- --include-ignored --test-threads=1`. The daemon command was `cargo test --locked -p squeal-daemon --features dev-harness,daemon-allocator --lib first_part:: -- --include-ignored --test-threads=1`. CLI command: `cargo test --locked -p squeal-cli --test cli checks::store:: -- --include-ignored --test-threads=1`.

The first verification job stopped because the reviewer named a nonexistent CLI test target. Its earlier checks passed. A daemon integration filter in that job selected zero tests; no pass is attributed to it. The corrected library filter selected the five cases listed above. Remaining checks completed in a second job without repeating completed checks. Independent probe test additions and deliberate source-control changes were removed, and final `git diff --exit-code` and tracked status were clean.

Squeal's default checks reported zero listed files and a dormant remote, not a validating Rust result. The isolated built CLI's `status --wait 60000` on the changed engine paths reported no Squeal store, exit 3. Rust checks therefore ran directly as required by the task. No affected-test pass is inferred from an unknown selection. No full suite was run. Exact-head `gh run list --commit d4c7d4555f61df21b66c654db91b7cff1b4f5cbb` returned `[]`; CI is unavailable, not passed.

## Known exclusions do not weaken the key comparison

**Read in source and verified by experiment.** `assembly/complete.rs:331` now accepts `Host::omitted().is_some()`, including a positive count of files intentionally left out. This is the same completeness condition used by the full `refresh` path at `complete.rs:7`: unexplained omissions return `None` and refuse both paths. A positive count is evidence of known exclusions, not evidence that an unlisted test passed. The focused exclusion tests also cover changing the setting, remote lanes, typecheck-only files and an omission whose reason was removed from the runner reply. The unexplained case still stops with `host omitted test files` and saves no result.

The shortcut still follows `completion_moved` and the settings comparison. It requires settled, non-tentative inventory, no native producer rediscovery, complete remote keys, matching incomplete rows and `Keying::stands`. That comparison retains the raw declared-member listing, index/ledger capability, package/environment replay and other existing fences. This change does not bypass the last disk look or substitute the known exclusion count for a key comparison.

The independent completion-gap probe used a real Vitest fixture with one intentionally excluded fourth test, an imported input, an import glob and the declared-input rule `declared-*`. While the inventory acknowledgement was held after the tests had run, it added `declared-new.txt`. Both Nodes reported:

```text
glob.test.mjs: Stale
import.test.mjs: Stale
full rekeys: 1
```

Disabling only `stands_keyed` to force the old full-key path gave the same two Stale decisions, with two full rekeys. The final rerun outputs were correct in both paths. Thus a new declared member cannot use the known-exclusion shortcut to accept the old run. The shipping acknowledgement-window cases additionally refuse moved test bytes, imports, restored-mtime writes, ignored glob content or membership, and changed installs, with and without known exclusions.

## A listing preserves rest without swallowing the next edit

**Read in source and verified by experiment.** `assembly/plan.rs:276` suppresses the baseline enqueue only when the previous inventory was partial, the file key did not move, and a scheduler entry still holds that same key. `First::told` prevents an already-published edit from being counted again as a fresh code edit. Each newly acknowledged change removes its own path from that set; the complete publication clears the set. Key movement, changed selection, owed work and explicit rescheduling retain their independent enqueue paths. New code/configuration edits therefore keep their immediate wake, while the full listing does not turn a resting file into new work merely by being published.

The shipping tests passed on both Nodes for rest before/after startup and beside another first part, repeated edits during each run, deletion, branch switching, lost or returning runners, owed work, and later worktree-result lookup. The older scheduler test confirms a resting older file holds no turn and returns behind newer edits at its due time. First-part views continue to report refining/not ready, `Standing::No` and unknown omission count; a partial list cannot prove that the whole worktree is current.

The independent 14-file engine probe made a declared-input-writing test rest, then changed that input while no run was open and edited an unrelated source in the same window. It then replaced the writer with a stable failing test and fixed that failure. Both Nodes produced:

```text
rest=3 input-plus-sibling-edit=6 new-failure=7 fixed=8
files=14 current-fix=true
```

The fresh input edit received three new refused attempts and rested again; it was not lost or restarted endlessly by the rest of the listing. The unrelated edited test finished current. The subsequent code edit escaped rest and saved a current failure; its fix saved a current pass with a different run identity. No stale result was called current while the writer rested.

A second independent probe held the first test's run open, changed its source and a second test/source together, then released the held run. Its publications were the first test alone followed by both edited tests. Both finished current, the second test's actual new failure was retained, and the complete inventory contained all 14 files. The focused edit-priority cases separately show that steady fresh edits still give older work its turn and that a fresh edit precedes the older catch-up queue.

For the negative control, reversing only the production changes of `e60357dbd7` made `a_test_that_rests_after_its_first_part_is_not_woken_by_the_rest` fail: four runs were seen where three were required. This is an expected failure of the deliberately unrepaired control, not a failure of A. The exact source and tests were restored afterwards.

## Alert, publication and rollback boundaries

The five daemon cases exercised real registration, store publication and hook delivery with paired Nodes. A first part stays an incomplete listing in the store, preserves its coverage, and invalidates the kept hook projection rather than carrying omitted rows as newly verified. A first-part failure and its later fix were each told once; an edit reverted during the first part left no stale news or work. The CLI cases retain explicit wording for incompletely listed revisions and unknown owners, rather than inventing current counts.

Row 579's four last-look cases passed on this composition: disturbed observations, ongoing writes, comparison during disturbance and the last look before saving results do not drop the run or its runner. A changes neither delivery vote settlement nor row 576's dropped-vote transition logic. It also introduces no new all-passing/fix-proof exception: the partial inventory remains unready and does not attest unlisted sibling failures. The separate early-fix delivery change belongs to C, outside this verdict.

The range changes memory-only scheduling/key reuse and inventory publication, not a stored schema, key format, runner protocol, installer, pool control or rollback operation. No installed rollback exercise was repeated, and no new destructive path was found.

## Limits and handoff

The parent confirmed there is no benchmark for base beta.53 or A and none is planned before this verdict. Older measurements in the named task sections are not evidence at this head. The parent owns the used-store and fresh-clone speed measurements before publishing. This review makes no measured latency, throughput or memory claim. Relevant functional inputs are the full base and A head above; performance evidence is unavailable.

No additional repair is required by this review. A's PASS stands independently of B and C. Rebased product heads still require the coordinator's requested patch-equivalence confirmation and their own exact-head checks. Only this findings file is committed; no push or board edit.
