PASS 9b9781addf650a11b38bb20abe888a4cda3d1b1d

0 blockers. 3 nonblocking notes. Exact-head CI is red; this review does not clear the CI gate.

## Verification

Independent, bounded Rust review of `7892e016a4a35e70ce6dfe68a1e2f33c671504ef..9b9781addf650a11b38bb20abe888a4cda3d1b1d`, commits `c81fd1f9ea` and the version stamp. Inspected with `GIT_NO_REPLACE_OBJECTS=1`. Local HEAD matched the requested commit. Governing row text: `1ba155a525:docs/specifications/032-rust-core/tasks/beta-7.md`, sections 556, 560 and 574, and its board rows. The candidate's older documentation was not treated as the latest instruction.

All builds and execution used this review's isolated boat.dev sandbox. No live checkout, installation, store or remote pool was used. The copied tracked tree was verified as `a23de92bf0a04e05c5790a587bbe8af2a035b8cc`, with the exact candidate commit restored as HEAD. Node 26.13.0 was primary and Node 22.19.0 the peer for the first checks; Rust was the pinned 1.100.1. The setup command initially failed during rustup self-update after installing the toolchain. Subsequent toolchain verification and builds succeeded.

Commands from the repository root, actual output:

```text
git rev-parse HEAD
9b9781addf650a11b38bb20abe888a4cda3d1b1d
pnpm install --frozen-lockfile           exit 0
pnpm run lint                          exit 0; 3 warnings, 2 infos
pnpm run typecheck                     exit 0
pnpm run build                         exit 0
git status --short                     empty
```

Commands below ran from `rust/`. Each test command used `cargo test --locked`; the table gives the remaining arguments and actual result.

| Arguments | Result |
| --- | --- |
| `-p squeal-engine --test assembly first_part -- --include-ignored --test-threads=1` | 17 passed, 0 failed; 42.30 s |
| `-p squeal-engine --test assembly edit_first -- --include-ignored --test-threads=1` | 6 passed, 0 failed; 41.68 s |
| `-p squeal-engine --test assembly remote::routing -- --include-ignored --test-threads=1` | 103 passed, 0 failed; 310.48 s |
| `-p squeal-daemon --features dev-harness --lib inventory::tests` | 36 passed, 0 failed; 7.69 s |
| `-p squeal-daemon --features dev-harness --lib ledger::refined` | 1 passed, 0 failed |
| `-p squeal-daemon --features dev-harness --lib first_part -- --include-ignored --test-threads=1` | 4 passed, 0 failed; 5.02 s |
| `-p squeal-cli --test cli checks:: -- --include-ignored --test-threads=1` | 15 passed, 0 failed; 51.73 s |

`cargo fmt --check` exited 0. Final `git status --short` was empty. These were pristine candidate checks. With Node 22.19.0 primary and Node 26.13.0 peer, the new returning-runner test passed eight separate invocations using `--include-ignored --nocapture --test-threads=1`, in 2.29 to 3.04 s. The `first_part` filter then passed all 17 tests with `--include-ignored --test-threads=2`, in 21.37 s, still on the pristine tree.

Squeal affected-test results are unavailable: no isolated validating daemon was provided, and this review was forbidden to use live stores or installations. Explicit focused Rust tests supplied the relevant execution evidence. No full suite or benchmark was run by this reviewer. The author's reported red-before checks were not independently repeated by removing product changes.

Exact-head GitHub evidence, read with `gh run list --branch cand/0.2.0-beta.38-first` and `gh run view <id> --log-failed`:

| Run | Final state |
| --- | --- |
| CI `51522459629` | success |
| Private material `51522459558` | success |
| Rust release bundles `51522459468` | success |
| Rust parity `51522459546` | failure; CLI parity and engine job, new returning-runner test; 339 passed, 1 failed, 55 filtered |
| Rust `51522459548` | failure; Linux x64 and arm jobs succeeded; macOS 26 CLI tests: 397 passed, 3 failed, 3 ignored |

The macOS failures are `status_wait::boundary::a_slow_plain_status_still_settles_a_result_in_the_last_second`, `status_wait::movement::an_expensive_first_refresh_that_moves_still_leaves_a_whole_plain_pass`, and `status_wait::pace::a_result_in_the_last_second_settles_the_wait`. These existing tests failed with deadline/unsynced results. This review has not established their cause or reproduced them on macOS. No run remained pending at the final observation.

## Blockers

None proven in the reviewed Rust change. No wrong result, false complete verdict, destructive publication, lost normal-use alert, machine/file damage or broken rollback was demonstrated.

## Notes

### N1. Localize the returning-runner CI failure before treating recovery as settled

**Unverified cause; proven CI failure.** `rust/crates/squeal-engine/tests/assembly/first_part.rs:469` failed in parity CI at the generic 12-second `until` assertion in `tests/assembly.rs:132`. The historical log contains no backtrace or phase label. It cannot establish whether the timeout was in `begun`, the wait for `tmp/started` at line 480, or the final ready/no-failed-runners predicate at line 490. The 150 steps of 4 ms and `release` do not call `until` themselves and cannot emit that assertion. Eight successful repeats do not explain this failure.

`Log::step` fixes engine time at zero. A throwaway test-only probe deliberately left Vitest broken for the first retry after releasing the partial test, then repaired its ignored installation. With time still zero it observed `ready=true`, `retrying=false`, one failed runner, and no next retry. Advancing engine time recovered all seven files; the probe passed in 3.53 s. This proves that a failed retry can strand the test's final predicate with a frozen clock. It does **not** prove that this caused the historical failure, which repaired Vitest earlier.

For the cold-start scenario in this test, no retry is polled before the first part. `gap.rs:395` excludes both starting and polling attempts while the published inventory is partial; discovery also excludes gap polling. An attempt that finishes externally during that interval cannot trigger `poll_gaps` reconciliation then. After the whole listing, attempts are polled again. No permanent unready engine was reproduced; the recovery probe above was ready with a failed runner before clock advancement. Recovery with an already-running attempt at a different startup boundary remains source-reviewed, not separately fault-injected.

Bounded follow-up: give each wait its phase and engine/failed-runner state on timeout, and drive this recovery test with advancing engine time, as `failed_runner::drive` already does. Preserve the actual CI failure until a diagnostic run resolves it. The macOS failures above also remain unresolved CI evidence, not dismissed as noise.

### N2. Yes, the hook-cache reset needs a focused regression test

**Plausible regression risk, no demonstrated alert defect.** `rust/crates/squeal-daemon/src/journal/batch.rs:135` chooses `Effect::Verified` for a first part. `test_news/cache.rs:139` then drops the warmed decoded inventory rather than incrementally carrying a previous complete listing into this publication. This is a correctness guard at the seam between a durable partial marker and a cached hook view. The new SQL membership and run-count tests do not exercise that cache seam or actual fail/fix delivery across full-list arrival.

Add one test through the hook/journal boundary: warm a complete hook view; begin a new revision with a held second part; read during the partial publication; deliver its failure once; let the whole listing arrive and read twice without another failure; fix it and deliver one recovery, with no duplicate after the following whole listing. Assert incomplete status throughout the partial interval and preservation of an omitted previously told failure. The test should fail if the partial `Effect::Verified` branch is removed. This is the highest-priority test among the author's five uncovered guards.

An edit beside a partial inventory also deserves a store assertion for `assembly/writer.rs:69`: every old key must be withdrawn, including a test absent from the partial index. The partial index cannot prove that absent test unaffected. The guard is present and conservative; no missed withdrawal was demonstrated. Carry-over in `first.rs`, gap retry suppression and the lane's second affected query were traced and have surrounding scheduling/routing coverage, but removal sensitivity was not established here. They are not additional blockers.

### N3. The performance claim is supplied evidence, not an independent benchmark

**Unverified independently.** Governing row 560 reports five paired starts of author commit `02f1e3848b` against beta.36, 2,471 test files, dormant remote pool, edit 12 s after start: edited result median 5.5 versus 68.7 s, rest listed 67.2 versus 62.2 s. The implementation is integrated here as `c81fd1f9ea`. This reviewer did not repeat those timings or a stable-version comparison. The brief explicitly excludes a benchmark; no benchmark job was started or claimed pending. These timings do not by themselves establish the row's stable-comparison done-when on the exact candidate.

## What fits and what remains bounded

- **Keys and saved results:** the partial path selects closures and uses the existing keying, environment and result-admission machinery. It does not invent a reduced key. A corrected throwaway Vitest probe compared the accepted partial key with its later whole-list key and a fresh whole-list-only engine on the same files: equal. It included static imports, declared `data/**/*.txt` inputs, transitive `import.meta.glob`, and setup imports in the project environment. Changing the setup import changed the key. An initial probe incorrectly expected setup paths in the per-test closure; that assertion failed, was corrected to inspect the project environment, and is not a product finding. The corrected probe passed in 1.73 s.
- **Edits between parts:** `First` retains affected IDs, changed paths and invalidations; `restore_first` returns them for the whole scan. Interrupted walks are invalidated against the edits, config/add/delete changes clear reusable caches, and replacement sessions discard glob walks. The passing tests cover an edit during the partial run, deletion, a new test, earlier startup changes, a no-namesake declared input, and prior walks. Rename follows the add/delete path by source inspection. Not every config/rename/session-loss interleaving was separately injected.
- **Honest state:** internal `published()` permits per-file result settlement; external `control.ready` excludes a partial inventory. Standing is `No`, refining stays true, and omitted is unknown. Journal publication writes `refined < revision` in the same transaction as the inventory and exact ledger. Rust and stable TypeScript consumers already understand this marker. Status/wait, hook evidence, Stop's incomplete state, and checkpoint admission/completion were traced through their existing listing/readiness gates. A partial passing file can be current without becoming an all-current verdict. CLI checks explicitly prints that listing is incomplete. No partial full-suite checkpoint path was found.
- **Store and restart:** partial membership does not delist absent rows, apply failed-runner withdrawal, remove omitted environments, or sweep shared history. Own-walk deletion is restricted to named files. Engine publication retains omitted results and inherited debt until the full listing. Synthetic multi-worktree store tests and registration tests passed; the registration test repeats after an earlier full publication. A daemon ending between parts leaves the durable incomplete marker for readers and a subsequent startup to refine. This last abrupt-exit case was source-reviewed rather than tested by killing a daemon. No schema or key-format migration was added, so no new rollback encoding was found.
- **Alerts:** omitted outcome history is retained; the whole inventory is still a startup baseline and does not manufacture another observation for a known partial result. Source review found no new failure/fix loss. Actual warmed-cache exactly-once delivery remains the missing focused test in N2.
- **Order and pool:** `edit_first` tests preserve beta.34's distinction between the latest edit and earlier catch-up work. The 103 remote-routing tests include first-part wake/list behavior and shared-pool routing; they used isolated fixtures. A separate throwaway combined probe restarted with 12 changed background sources and queued manual tests, then edited a test during startup. The first-part tier completed, the second-part `Backlog` tier completed all 12 files with accepted decisions, and the manual tests remained queued without known results. No cancellation loop occurred. The candidate already contains row 574's `f42784157e`; scheduler `due()` still filters `group.is_none()` at `squeal-scheduler/src/lib.rs:346`.
- **Bounds:** production `whole_listing` defaults to 200; `Pick::leaves_out` uses strict greater-than. Selection above total `tierSize` closes the first-part attempt and lists whole. Native runners are not subset-listed. Remote loss, restart and retry remain fenced by the existing discovery/result-admission paths; not every machine-loss timing was reproduced.

The three throwaway probes changed test files only in the isolated sandbox. Those runs were on a dirty test tree and are supplementary experiments, not pristine candidate-suite proof. Product sources were unchanged, and the test edits were restored; final tracked status was empty.

## Inputs for the next integration

Keep the incomplete marker atomic with partial publication, preserve omitted membership/results/debt, and retain the distinction between internal per-file settlement and external complete-inventory readiness. Keep row 574's manual-group exclusion when rebasing the second-part scheduling path. The rebase review can compare the new range and these boundaries. Resolve exact-head red CI through diagnosis or repair and fresh CI; this PASS supplies no exception to `docs/process.md`'s CI/release requirements. No product, board or release change was made by this review.
