# Combined beta.265 review

PASS `d5f31c584628b466e44b1bda07494de41148ab0f`. No proven blocker. Two notes: pre-existing unknown on a directory link, and slightly higher sampled memory.

Against `2c255d6a7254cc0ba9e6357ee2bdde8cd9f8fdc0` (beta.264 before stamping). `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` gave the source, `git status -sb` no changes. Linux runners only. The checkout already had `pnpm install --frozen-lockfile`. `squeal checks` here: default tests, 0 files at registration, no Rust suite. `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/beta-265.md` twice: exit 3 both times after 60 s. Remote dormant, test list not confirmed. No verdict for this document. No local builds, suite or benchmark. The coordinator owns Linux CI, package and used-store checks and the separate processor-time comparison (process 6d).

CI 53046421341 is not green. The coordinator reports one Node 22 shard 5/6 failure at `test/runners/jest/runtime/observe-runtime.test.ts:228`: `squeal ci record` also reads the mkdir option (`evidence-hooks.cjs:133`), three reads instead of two. Green alone on the same commit, red under recording. Test correction assigned to the next line. Not independently rerun here.

## Invariants checked

- A report can only teach reads for its selection. `assembly/learn.rs` filters scratch, merges the rest and invalidates on growth. `keying/mod.rs::foresee` registers exact inputs and eligible directories before the fence. `watch_extras` precedes the requested look. An unseen plan input still forces another look. A reused Git list proves membership only. The closing look must still read the inputs. The result check and a requested comparison must not depend on that shortcut.
- `listing/again.rs::Way` checks the route back out, not just the leaf. An uncertain comparison must not extend a quiet period. A name table or module address must not turn a previous plan into evidence for this one. `keying/reads/memo.rs` compares project, segments, graph, views and runtime facts, and rechecks created inputs on hits.
- The coverage writer signals committed keys, not staged ones. `registration/coverage/saved.rs` falls back to another judgement if the 4,096-entry history lost a relevant interval. `analysis/pace.rs` measures from the first Soon, not the last. The 400 ms cap is on extra rest after an answer, not on finishing an in-flight judgement (up to 5 s before resubmission). Asked or drained work bypasses that rest. `assembly/run/workers.rs` leaves ordinary unleased edits to the runner, not explicit grants or the second fast tier.
- `outcomes/selection.rs::covers_tree` needs the same reads at both ends and a tree at the end. Flat evidence cannot cover a first walk through a link. `listing/scratch.rs` must not discard a real input just because a remote run wrote nearby.

## Runs

- 53046078089, `probe/review-265-hunt`, shared random hunt with the four-order and catch-up extensions. 61 to 76, 24 steps each, four jobs at most. Raw logs: 16 `HUNT CLEAN`, 384 steps (96 per order), 17,885 results compared, 789 cold engines, 139 steps left unsettled, 35 narrow edits, 33 walk and 30 walk-tree steps, 13 catch-ups, 384 peer session cycles. Seeds 65 to 68 and 73 to 76 each logged both reset and refusal, each followed by `settled true`. This uses a loopback stand-in and explicit restart, not real SSH loss.
- 53046278115, `probe/review-265-build`, release binaries, counted and timed-edit variants and source checks. Both `cargo build --release --locked -p squeal-cli` builds succeeded. On the source `pnpm install --frozen-lockfile`, `pnpm run lint` (5,683 files, 16 warnings, no fixes), `pnpm run typecheck`, `pnpm run build`, `git diff --exit-code --stat` exited 0. No tracked drift.

### First read against a concurrent edit (1220 B, 1306, 1313)

- 53047653014, `probe/review-265-phase`, red wrapper: the same test path in the second worktree could already have the first tree's observations. Seventeen arms (nine source, eight base) never reached the injection point. No timestamp, no edit, no assertion about those arms. All 175 edits actually injected produced a failing rerun. In 87 complete pairs the worst source minus base was +108 ms.
- 53048264738, `probe/review-265-phase2`, distinct test paths for the two worktrees in the plan and closing cases: 32 more complete pairs. All 64 edits fired, all 64 reran and failed. Worst delta +112 ms. No pass sampled after a fired edit in either run.
- Each fresh fixture lists an ignored directory, reads a file deep in an excluded tree, checks an absent name or lists below a replaced directory. The test records the old answer outside the checkout and arms one edit. The instrumented binary applies it at report processing (0 or 100 ms delay), after `Plan::new`, or at the fence after observing disk and before accepting that pass. Native watches and `inotify_add_watch` returning ENOSPC, one and two worktrees. Timing is from the write to observing the current failure in SQLite, not a named demand. The 100 ms case pauses report processing. The excluded file is inside the project, not a path outside the repository.

### Two 300-file edits (1305, 1310, 1307, 1204)

53048502826, `probe/review-265-wide`, entire unmodified release pair with matching runner bundles. Each started with two worktrees of 300 passing Vitest files. Edited the module every test imported. On the source, 12 current and 288 stale in each tree at the second edit, to a different module. Each session received exactly one `FAIL complexity: hard` (24 over 20), one `FAIL untested: never` and one `FAIL  test/t0.test.mjs > case0`. No repeat at Stop or the following tool batch. `status` in each tree: 299 pass, one failure, all 300 current. One of the two trees explicitly lacked the result time and load, on both versions. All six measure rows per tree matched a new daemon with a fresh store over the final bytes, including CRAP 24 and 6. This checks eventual delivery, not a 400 ms wall-clock bound.

### Stable listings (1309, 1308, 1313)

53048974801, `probe/review-265-listing`: import (6 results, 3 tests, 3 closure lists and 3 observed entries) and in-place takeover from stable 0.1.812. Both locally and with loopback execution. Stable passed all three. The runner keys differ across stable and Rust, so expect a new execution. On the source, flat and recursive each ran once and passed in all four cases, including creating a fresh ignored folder and reading its output on the test machine. On the base, local counts 1 and 2, both unknown on the test machine after making scratch directories.

**Proven note, pre-existing.** All four jobs red. The third test did `readdirSync('links', {recursive:true})` with `links/alias -> a` and read `links/a/item`. It stayed unknown on both Rust versions (3 to 4 attempts after transfer, including `inputs changed during 4 runs in a row`). No wrong pass. `listing/trees.rs:131-135,159-161` cannot prove a whole tree through a directory link, and `outcomes/selection.rs:72-76` needs that tree. Do not waive that requirement. If supporting this case, bound cycles and key the target listings before treating the walk as covered. The failed startup assertion prevented the later edits in this fixture.

53049608721, `probe/review-265-listing2`, `alias -> a/item` instead. Loopback arms included the fresh scratch folder on the source only. All four combinations passed: on startup, executions by flat / recursive / recursive with a file link were 1 / 1 / 2 on source versus 1 / 2 / 2 on base. The link needs proof of the tree at the start too (`covers_tree`), which stable's separate listings do not provide. After editing each test's comment, 1 / 1 / 1 on each version. Editing the input, adding a file and adding a folder with a child each ran all three again and gave FAIL, PASS, FAIL respectively. Checked the link state in the raw log too, not just the wait on the first two files. Failures get a confirmation run.

### Active stores and rollback

53049825458, `probe/review-265-take`, stable 0.1.812 and base, 200 Vitest files each. On the undisturbed base store `start` said all 200 current. The counts before takeover and 6 s later were identical (1 run, 200 files). No execution on the round trip.

For both writers a marker proved the 1.8 s test was in flight at stop. Three failures in that edit, twenty more inputs touched, a fourth failure while stopped. On open both reported 0 passed and 200 files not current. Source settled with failures 3, 4, 5, 6 in 5.28 s from base and 15.11 s from stable. Fixed 3, broke 7, clean stop and back to base. Failures 4, 5, 6, 7 in both cases (on return from the stable path, 7 was visibly queued first). All four named waits returned 1, complete, settled, four test failures. No wrong current verdict in the sampled store after opening, all stops returned 0.

### Paired cost

53049035265, `probe/review-265-rows`: `cargo rustc --release --locked -p squeal-cli --bin squeal` on both revisions with a link wrapper counting returned `SQLITE_ROW` values from `sqlite3_step`. 53050096963, `probe/review-265-cost`: two worktrees, 200 ordinary passing Vitest files each, complexity and coverage off. After seeding, ten separate one-module edits and three new test files alternating trees, at least 2.4 s apart, then 5 s quiet. Same machine within each pair, source first in pair 2. All six ended at 202 and 201 current passes, 13 runs of one file each (each intended file once), 101 Git calls (43 status, 17 ls-files, 30 check-ignore, 11 rev-parse), 5,238 committed changes from the writer. No saving on this workload.

| Pair, base to source | Rows returned | Processor seconds | Peak RssAnon KiB |
| --- | ---: | ---: | ---: |
| 1 | 34,593 to 34,792 | 0.77 to 0.80 | 19,588 to 19,652 |
| 2 | 34,593 to 34,639 | 0.77 to 0.77 | 19,520 to 19,884 |
| 3 | 34,593 to 34,593 | 0.84 to 0.89 | 19,580 to 19,780 |

**Measured note.** The source peaked 64, 364 and 200 KiB higher (0.3 to 1.9 percent). Below the coordinator's clarified threshold of about 5 percent or 10 MB. No growth study. Daemon `RssAnon` sampled every 10 ms. Processor seconds are the delta of `utime + stime + cutime + cstime` in `/proc/PID/stat` divided by ticks per second. No thread sum. Not CPU still held by live children. Rows are returned rows, not internal scans. These are counted binaries, not the separate uninstrumented comparison.

## What fits and what to preserve

- Outside the known directory-link refusal, the probes showed no lost edit, verdict or message. Keep the order watch, look, accept. `Watch::told_all` checks for remounts. The fence can reuse Git membership, not skip disk reads or extend the pause by doing so. This is the one-plan version of 1220, not the rejected earlier run-looks variant. It can still call Git to check HEAD.
- `Ledger::accept` drops the digest on a changed record. Adding an absent name in `keying/nowhere.rs` first checks there is no record. `ledger/evidence.rs` still seals the exact names separately. Progress omits only passes from counts of failures, unknowns and pending work. Keep `writer/mod.rs` in commit, signal, reply order. Sample saved keys before the next judgement starts.
- `assembly/drive.rs` schedules another turn immediately for a full event step. Keep the open bundle handle for the transfer, not just its path. Nothing in the listing shortcuts supplies missing evidence from the other machine.

Read the individual records on `origin/main` last: 1204, 1220 one-plan and its earlier rejection, 1295, 1297, 1305 to 1310 and 1313. No new interaction shown with the old limits. In particular, keep 1107 (names seen only on a test machine) and 1317 (a tracked source read only via a copy) open. A passing scratch test is not evidence that these work. The directory-link refusal agrees with the 1309 control.

## Not tested

No non-Linux system, physical remote, live mount changes, continuous event flood, shallow-history transfer, long-lived production store, full suite or release benchmark here. No claim for every timing inside the plan, directory-link edits after refusal, or peak memory as files or edits scale. The remote arms used loopback. The release gate and separate processor comparison remain with the coordinator.
