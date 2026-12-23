# Wave 161 round 3: rebase onto beta.8 (#382)

Reviewed on 2026-12-23 at `85854b0fda240cf4f9ad09650a26a6d9f619052b`, based on published beta.8, `9ef5d169c70ce739158d7f0c029dcad18fa7e02e`. `GIT_NO_REPLACE_OBJECTS=1`; `git rev-parse HEAD` matched the candidate. The initial worktree was clean. Only this review file is changed.

| Row | Exact reviewed commit | Verdict | Blocking | Should-fix | Nits |
| --- | --- | --- | --- | --- | --- |
| 032-526 | `6a508f89d531dd25a7771db2fd655d9122f70a64` | **PASS** | 0 | 0 | 0 |
| 011-500, on top of 032-526 | `85854b0fda240cf4f9ad09650a26a6d9f619052b` | **PASS** | 0 | 0 | 0 |

Scope: the rebase delta and beta.8's Rust changes where they meet it. Prior PASS: `19df317e0b`, recorded in `87737fdaae:docs/specifications/011-core/reviews/wave-161-r2.md`. Compared with:

```sh
git range-diff bcbec8b419..efb7461016 9ef5d169c7..85854b0fda
git diff bcbec8b419 9ef5d169c7 -- rust
```

The range-diff marks `efb7461016 = 85854b0fda`: 011-500's patch is unchanged. For 032-526, the substantive adaptations are recursive coverage through beta.8's `covers_tree`, removal of Outcomes' independent refusal counter, the scheduler's `last_try` interface and shared `Entry::spent` predicate, and the corresponding tests. The four named conflicts preserve both features. No other behavioral change was found in the row's range-diff.

## Verification

Commands ran from `rust/` with `--locked -j 8`, standard `rust/target`, two test threads, `SQUEAL_NODE` set to Node 26.13.0 and `SQUEAL_PEER_NODE` to Node 24.22.1. Before building, `cargo clean -p squeal-daemon -p squeal-wire -p squeal-cli` exited 0, removing zero files from this fresh target. The successful live-run tests therefore do not rely on old beta.7 executables. Fixture daemons used temporary HOME directories and repositories and were stopped.

| Command | Actual result |
| --- | --- |
| `timeout 240 cargo test --locked -j 8 -p squeal-scheduler --test runs -- --test-threads=2` | 13 passed; exit 0 |
| `timeout 600 cargo test --locked -j 8 -p squeal-engine --test assembly scratch:: -- --ignored --test-threads=2` | 13 passed; exit 0 |
| `timeout 240 cargo test --locked -j 8 -p squeal-engine --test assembly listings:: -- --ignored --test-threads=2` | 12 passed; exit 0 |
| `timeout 240 cargo test --locked -j 8 -p squeal-engine --test keying trees:: -- --test-threads=2` | 10 passed, 1 ignored; exit 0 |
| `timeout 240 cargo test --locked -j 8 -p squeal-engine --test outcomes reports:: -- --test-threads=2` | 7 passed; exit 0 |
| `timeout 240 cargo test --locked -j 8 -p squeal-daemon --features daemon-allocator --lib checkpoint::tests -- --ignored --test-threads=2` | 3 passed; exit 0 |
| `timeout 600 cargo test --locked -j 8 -p squeal-cli --test cli run:: -- --test-threads=2` | 60 passed; exit 0 |
| `timeout 120 cargo test --locked -j 8 -p squeal-engine --test outcomes one_stat_per_shared_input_and_no_advance_on_read_or_write_failure -- --test-threads=2` | 1 passed; exit 0 |
| `timeout 60 cargo fmt --check -p squeal-engine -p squeal-scheduler -p squeal-cli -p squeal-daemon` | No output; exit 0 |
| `timeout 300 cargo clippy --locked -j 8 -p squeal-engine -p squeal-scheduler -p squeal-cli -p squeal-daemon --all-targets -- -D warnings` | Finished successfully; exit 0 |

**119 focused tests passed.** The ignored tree cost test was not run. No full suite, artificial load, benchmark, repository-wide TypeScript checks or Node-floor comparison ran. These local candidate commits have no CI evidence supplied or verified here. A paired benchmark for base `9ef5d169c7` and candidate `85854b0fda` was not supplied; no benchmark job or measurements are claimed.

`<session squeal> checks` lists JavaScript checks, not Rust tests. A path-specific `status --wait 60000` for `outcomes/selection.rs`, `assembly/run.rs` and `squeal-scheduler/src/runs.rs` exited 3: no test file's closure holds those files. Its unrelated worktree snapshot had two JavaScript files not current. Rust evidence above comes from Cargo. Checkout also reported two complexity findings in `bench/beta-check/scenario.py`, outside this review's Rust scope; no repair or clean complexity claim is made.

The packaged probes used `fix5`. Its manifest names the exact candidate and beta.8; executable SHA-256 matches `a961e7397b8c25490fe77d3b4179bf9e1fb864546d6923952fec8b0f29a759c7`.

[Published range-diff, probe sources and actual output](/p/squeal/tasks/9592a2c7-ae95-449f-84aa-2ad5fe096a71/files?artifact=6f268af1-ed33-4e8f-83cf-fb7322527524). Wrapper exit 0 is not a claim that every child command succeeded. Refused requests and direct failing tests below are expected evidence.

## Recursive listing evidence and scratch

**Read in source and verified by focused tests/probes.** The merged `Evidence::covered` arm is `own(dir) || tree(dir)`. A scratch recursive root still needs the launch-absence and final-removal proof passed by round 2. A non-scratch root uses beta.8's `covers_tree`: the root must be listed at both ends, both indexes must certify the complete recursive root, and the entire listing vectors must match. Scratch classification does not remove a changed non-scratch parent from that comparison.

Beta.8 follows empty directories and directories holding only ignored files on disk. Their directory listings enter the file's key. An incomplete tree is marked partial and omitted from the certified tree roots. A pre-existing root cannot be classified as scratch to bypass incomplete-tree evidence. This keeps the old conservative refusal while allowing a newly created, removed scratch subtree to avoid becoming a permanent input.

The modified child-process fixture creates an ignored scratch root in the test, creates both a file and directory in the child, then reads that directory recursively and removes the root. The scratch assembly tests pass. Other focused tests cover the original scratch cases, retained files/directories, two files claiming one name, flat/recursive local reads and routed reads, links, and empty or ignored descendants changed during a quiet run.

The supplied `recursive.py` was copied outside the repository. Its outside-writer variant uses `Atomics.wait` instead of a busy loop, preserving the gate without adding host load. Actual results:

| Probe | First request | Next request | Direct Vitest |
| --- | --- | --- | --- |
| External process adds `tree/empty/new` after the recursive read | No verdict, exit 3 | Records the real failure, exit 1 | Fails, exit 1 |
| Test leaves the new directory behind | No verdict, exit 3 | Records the real failure, exit 1 | Fails, exit 1 |
| Test creates and removes the directory | No verdict, exit 3 | Runs again and accepts, exit 0 | Passes, exit 0 |

All three reached three test executions by the second request. No stale first snapshot was saved as PASS. The two original blockers were also rerun: the pre-existing empty-directory probe records a failure, exits 1 on both requests and agrees with direct Vitest; deleting the owed checkpoint's only test while stopped leaves it abandoned at requested revision 0, with no current full-suite claim.

The round-2 concurrent-writer exception remains accepted and unchanged. These results do not turn launch evidence into an atomic snapshot or prove which process supplied scratch bytes.

## Final-refusal prediction and consumption

**Read in source, with focused scheduler/outcome tests.** `Scheduler::last_try` checks the same owning `Phase::Running(run)` that `finish` checks. It evaluates `Entry::spent(1)`; an actual unstable finish increments both counters and evaluates `spent(0)`. Thus the threshold rule has one owner and one predicate. The new scheduler test exercises all four combinations of moving-key and same-key refusals, reaching either the three-at-one-key or four-at-one-revision bound. The outcome test proves that only a supplied last-attempt flag materializes the refusal reason and unknown states, and that accepted results remain accepted.

The flag is taken per file and flight immediately before Outcomes judges the report. It is not frozen when a tier launches. A sibling flight cannot lend its file's budget to this one; superseded scheduler rows and superseded outcome ownership are both excluded. A new request joins running work, and named/forced requests are fenced by `control().ready` while a result write is pending. The drive loop drains notifications but does not publish another pass or schedule a successor against that pending write. These gates preserve the prediction until the exact acknowledgment consumes the result.

Cancelled and timed-out tiers are not automatically unstable refusals. Complete files are judged normally; incomplete files retain the existing cancel/timeout/split behavior. `NotStarted` does not spend the refusal budget. The focused runs suite exercises these existing branches alongside the new threshold test.

On an observation error, `finish_checked` returns before removing the active outcome flight or materializing a reason. A retry replaces `flight.last` from the scheduler's current state and owns no separate counter to increment twice. The injected read-error/retry test passed. There was no live fault injection across an engine write acknowledgment; that part is source-traced.

A run whose key changes no longer owns the replacement scheduler entry and does not publish an old-key refusal reason. This exception is explicit in Outcomes' notes. A separate live probe that leaves a fresh directory in a recursively read tree on every execution stopped after four runs, with no queued file and no saved PASS. Its final input key is unknown. The resulting baseline-only explanation is unchanged beta.8 behavior in `enqueue`, outside this patch delta; this review does not claim that every moving-key stop now has a refusal summary.

## 011-500 and beta.8's followed directories

**Verified by isolated full-checkpoint probes.** A first version of the extra probe had not fully primed the recursive listing. It was corrected before drawing a conclusion. The retained evidence shows the corrected setup reaching an exit-0 current result before starting each forced checkpoint.

For both an untracked empty descendant and an ignored descendant, an external process then adds a directory after the covered test has read the recursive tree. The forced `run --all --wait 20000` exits 3. The checkpoint row ends `(revision 0, abandoned)` while the maximum recorded revision remains 0. `status --json` reports `fullSuite.atCurrentRevision: false` and no completed full-suite revision. A followed listing movement therefore still ends a checkpoint through its changed input key even when it creates no numbered revision.

The supplied `edit2.sh` also confirms an ordinary covered source edit occurs while the other test is running: `run --all` exits 3, the row is abandoned, and text names newer revision 1. The 60 CLI run tests cover the unchanged selection, forced-run, restart, text/JSON and completion guards. No regression in either row was found at this seam.

## Inputs for integration

No fix wave is requested. Preserve complete-tree certification for every non-scratch recursive read, the single scheduler refusal predicate, fresh prediction before judgment, and the pending-write request gates. Preserve the accepted round-2 limits and the documented moving-key exception.

Both exact row commits pass this bounded re-review. Candidate CI, paired performance evidence and any later landing/version delta still need their own evidence. This review makes no release approval claim.
