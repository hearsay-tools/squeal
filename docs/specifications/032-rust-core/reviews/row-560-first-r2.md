PASS c6ec0c3c2913729ad7a348071a3b300605ce6c4b

0 blockers. 2 nonblocking notes. Exact-head CI is pending; this PASS does not clear the CI gate.

## Blockers

None found in this bounded re-review.

## Scope and verification

Reviewed `9fe323be4b..c6ec0c3c2913729ad7a348071a3b300605ce6c4b`, commits `7090578598`, `5ec5d2c4aa` and `c6ec0c3c29`, against the earlier findings in `6229b8627e:docs/specifications/032-rust-core/reviews/row-560-first.md`. The base is outside this review. Read row 560 and the adjoining 571, 573 and 574 text on `cez/60735288-records`. Inspected commits with `GIT_NO_REPLACE_OBJECTS=1`.

```text
git rev-parse HEAD
c6ec0c3c2913729ad7a348071a3b300605ce6c4b
git range-diff 7892e016a4..9b9781addf 9fe323be4b..c6ec0c3c29
```

The product commit has one adaptation: `Effect::Verified` becomes `Effect::Verified { alone: true }` in `journal/batch.rs`. The other changes add tests and test-clock diagnostics. The previous version stamp is absent.

All execution used a new isolated boat.dev sandbox, with no live installation, store or remote pool. Its copied tree was verified as `f6b8ce64751000f89178000da67f4f77095ff328`, and the exact candidate commit was restored as HEAD before installation. Rust was pinned 1.100.1; Node 26.13.0 was primary and Node 22.19.0 the peer, then those roles were reversed for the floor checks.

Actual output, commands from the repository root:

```text
pnpm install --frozen-lockfile    exit 0; pnpm 12.15.0
pnpm run lint                    exit 0; 3 warnings
pnpm run typecheck               exit 0
pnpm run build                   exit 0
git status --short               empty
```

From `rust/`, each test used `cargo test --locked`. The table gives its remaining arguments and actual result. No full suite was run.

| Arguments | Result |
| --- | --- |
| `-p squeal-engine --test assembly first_part -- --include-ignored --test-threads=1` | 17 passed, 0 failed; 26.66 s |
| `-p squeal-engine --test assembly edit_first -- --include-ignored --test-threads=1` | 6 passed, 0 failed; 24.97 s |
| `-p squeal-engine --test assembly look_again -- --include-ignored --test-threads=1` | 3 passed, 0 failed; 13.10 s |
| `-p squeal-daemon --features dev-harness --lib first_part -- --include-ignored --test-threads=1` | 7 passed, 0 failed; 10.45 s |
| Node 22: `-p squeal-engine --test assembly a_runner_that_comes_back_beside_a_first_part -- --include-ignored --test-threads=1` | 1 passed, 0 failed; 1.77 s |
| Node 22: `-p squeal-daemon --features dev-harness --lib first_part -- --include-ignored --test-threads=1` | 7 passed, 0 failed; 10.71 s |

`cargo fmt --check` exited 0. The final tracked status was empty, including after the supplementary experiments below.

Squeal's `checks` reported zero selected test files and explicitly excluded other suites. Its affected-test evidence does not validate these Rust tests. The review used the isolated focused commands instead of a live validating daemon.

Exact-head CI, read with `gh run list --commit c6ec0c3c2913729ad7a348071a3b300605ce6c4b --json databaseId,name,status,conclusion,headSha,headBranch`: branch `cand/032-stack-2`; Rust `51540090097`, Rust parity `51540090094` and Rust release bundles `51540090292` are **in progress**. Private material `51540090102` succeeded. These are pending results, not passes.

No new benchmark was requested or run. The prior review records the author's five paired dormant-remote starts with 2,471 test files: edited-result median 5.5 versus 68.7 s, rest listed 67.2 versus 62.2 s. Those measurements have not been independently repeated at this rebased SHA. The stable-comparison performance done-when remains outside this re-review's evidence.

## Rebase joins

**Row 571: cache and peer-worktree news.** `journal/batch.rs:136` uses `alone: true` only inside the branch requiring a verified writer epoch, unchanged applied/shared growth stamp, and no retained inherited results. In that branch this inventory did not grow shared inputs or withdraw peer keys. `test_news/cache.rs:172` consequently ends this worktree's decoded image while preserving peer images. If shared growth changes, the existing branch uses `alone: false` and drops the broader cache. The adaptation preserves the old partial-publication invalidation without making an unsupported claim about peers. No new peer-news loss was found. The earlier review's result-sharing boundaries remain applicable; concurrent peer publication was not newly stress-tested here.

**Row 573: a disturbed observation during a first part.** The look retry gates staging and scheduling before another observation, while existing runs continue to be polled. It does not publish an intermediate successful observation or discard `First`'s saved changes, affected files and invalidations. `control.ready` still excludes partial inventories. A supplementary test-only probe held the edited test in a partial run, disturbed observation with a continuously growing file, then let that run end while the file still grew. No result or complete-ready state appeared during the pause. After the writer stopped, the same test settled once, became current and the whole listing completed, with no recorded loss. Command: `cargo test --locked -p squeal-engine --test assembly review_first_part_survives -- --include-ignored --nocapture --test-threads=1`; 1 passed, 0 failed, 2.74 s. This supplements the three pristine `look_again` tests; it does not re-review their base implementation.

**Row 574: second-part catch-up beside manual work.** `first_edit_of` still leaves group files under their own scheduling moments; scheduler `due()` still excludes `group.is_some()`. A supplementary combined probe restarted with 12 changed background sources and two queued manual files, then made a fresh edit during listing. The edited first part completed, followed by one completed `Backlog` tier containing all 12 background files with accepted decisions. Both manual files remained queued without known results. No cancellation loop occurred. Command: `cargo test --locked -p squeal-engine --test assembly review_second_part_catchup -- --include-ignored --nocapture --test-threads=1`; 1 passed, 0 failed, 1.87 s.

Both combined probes changed test files only in the sandbox. They are supplementary evidence on a dirty test tree, not additional pristine candidate tests. All edits were restored.

## N2: the new tests catch the requested guards

**Proven.** The three tests serve different purposes. It is acceptable that the end-to-end delivery test does not itself fail on removal of the cache branch, because the separate cache test does.

- `tests/service/boundary/first_part.rs:280` uses real registration, runs, hooks and delivery votes. It tells a partial failure once, checks that the revision remains incomplete, accepts the whole listing without another failure, tells the fix once, and preserves recovery of an omitted previously told failure. It passed unchanged and with the partial cache branch removed. It proves these observable behaviors in its scenario, not removal sensitivity for that branch.
- `tests/registration/first_part.rs:174` deliberately establishes a verified, warmed cache immediately before publication and compares it with a fresh SQL read. This is a focused cache-boundary regression test, not a demonstration of the frequency of that cache state. In the sandbox I changed only the partial branch to take the existing `Effect::Files` arm. The seven-test filter then gave **6 passed, 1 failed**, exit 101: `what_the_hooks_keep_in_memory_ends_with_a_first_part`, at line 217, failed `read().guard().same_digest(stored.guard())`. The gate's subsequent disconnect was cleanup after that assertion, not a second product failure. The candidate passes this test on both Node versions.
- `tests/service/boundary/first_part.rs:304` plants an omitted key, edits an unrelated source during the partial list, and requires every key to be withdrawn before reverting the edited test. Planting the row is legitimate preparation for a guard whose input is durable state that the partial engine cannot enumerate. It does not independently prove how a sleeping-pool lookup creates that state. Removing only `|| self.inventory.partial` from `assembly/writer.rs` made the test fail with exit 101 at the fixture wait; source inspection identifies its unsatisfied condition as `r.keys() == 0` at line 313. With the guard present it passes and verifies no news, queued work or durable pending marks remain after the revert.

These mutation controls settle the missing removal-sensitive coverage from N2. They were run with candidate tests intact and restored production files afterward.

## Nonblocking notes

### R1. The clock repair holds; the historical timeout's cause remains unverified

**Proven repair; plausible historical attribution.** `tests/assembly/first_part.rs:494` now supplies elapsed monotonic time through the returning-runner wait, fixed 150-step interval and final readiness wait. Deadline-based retries can now run. Timeout diagnostics name the caller and print lists, runs, control and failed runners. The returning-runner test passes here on Node 26 and 22.

The proposed explanation is technically possible. Even the old `9b9781addf` used `retry_at = self.now + 1000` after a failed observation, so its frozen zero clock could strand discovery after a `WouldBlock`. That old head did not yet have row 573's shorter retained-run retry; the rebased head does. Thus the repair addresses both paths, but the new retry implementation cannot itself explain the old CI failure. Run `51522459546` supplied neither a phase-specific timeout nor the disturbed-read error, and the changed test does not inject a Vitest installation write deterministically. Keep the precise cause of that historical failure unconfirmed. No production recovery defect was reproduced in this re-review.

### R2. The new tests cover the guards, with two bounded limits

**Proven test limits, not product failures.** The service test fixes `x` after the whole listing, at line 293. It does not cover a recovery delivered during a second held partial listing followed by another whole-list arrival. The cache and omitted-key tests also construct their difficult preconditions deliberately; neither is an end-to-end sleeping-pool reproduction. Keep their narrower claims when describing N2 as resolved. A later test could fix the first failure while another partial listing is held and assert one recovery before and after release. These limits do not invalidate the guard-removal failures or establish a blocker.

## Integration inputs

Preserve the partial marker and conservative withdrawal, the own-worktree cache reset with its shared-growth fence, and row 574's exclusion of unrequested group work. Keep elapsed time and diagnostic waits in the returning-runner test. The prior review's settled key/result/store questions remain bounded by that review; this pass does not certify the separately reviewed base or pending full-suite CI. Only this findings file was changed for the review. No push or board edit was made.
