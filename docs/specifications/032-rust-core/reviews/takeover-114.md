PASS c6aa7710afe4b3c8c7832fe55576a39994a0b567

This verdict is for the whole chain, `2de515c3ef..c6aa7710af`; its grounds are in the third and the fourth part. **One condition before the next stable release:** see "A cut export" in the fourth part. The first part judges 27ffc9d2c0: FAIL, sets that are not whole. The second part judges 3b48db7107: that is repaired, FAIL on row 764 alone. The third part judges c9e1dd0650: PASS, row 764 is repaired too. The fourth part judges c6aa7710af: PASS, imports (row 719) and the second clean-up.

# Review: results that are taken over (032-649, 655, 657, 663, 651)

Range `2de515c3ef..27ffc9d2c0`, 25 commits, Rust only. One blocker, two should-fix, six notes.

**Blocker:** a stored set that lost a row at its end or in its middle counts as whole. A failing test then disappears and its file shows as passed. Stable's own clean-up makes such sets. The build before the chain ran these files; stable 0.1.812 has the same fault.

## Blocker 1 (proven): a cut set counts as whole

`rust/crates/squeal-daemon/src/results/stored.rs:96`, `Stored::set`. A set counts when its first row is the file's row and it has more than one row. That proves only that nothing was cut from the front. Stable's clean-up keeps the newest result of the main worktree **per check**, not per set (`src/core/store/prune-rules.ts`, `UNPROTECTED`), so it can take any row out of a set. The file's row says `pass` even when a test of the file failed, so what is left reads as a pass.

Steps, the same with Vitest and node:test:

1. In the main worktree a file has state K1 (`one` passes, `two` fails), then K2 (`one`, `two`, both pass), then K3 (`one` only), then K1 again.
2. Stable's clean-up runs 8 days later, retention 7 days. K1 is the present state and stays whole. Of K2 only `two` stays: it is the newest result of `two`.
3. A second worktree at K3 runs `squeal run --all --force`. The set at K3 is now the second worktree's.
4. The main worktree goes to K3 and the clean-up runs again. K1 keeps the file's row and `one`. It loses `two`.
5. The main worktree goes back to K1. Nothing runs. Status: "Known failures: 0". A direct run: `two` fails.

| build | rounds | files whose set was cut | shown as passed, a direct run fails | ran again |
|---|---|---|---|---|
| this commit | 7 | 14 | 14 | 0 |
| before the chain, 2de515c3ef | 4 | 8 | 0 | 8 |
| stable 0.1.812 | 3 | 6 | 6 | 0 |

The clean-up is the code of stable (`src/core/store` is the same at the tag of 0.1.812 and here), with its clock set 8 days on. Everything else is the product. How often this happens to users is not measured.

The same hole with one row removed by hand. Each cell is files, taken over / ran:

| removed | own set, this commit | other worktree's pass, this commit | own set, stable |
|---|---|---|---|
| nothing | 2 / 0 | 6 / 0 | 2 / 0 |
| the file's row | 0 / 2 | 0 / 6 | 2 / 0 |
| first test | 2 / 0, wrong | 6 / 0, wrong | 2 / 0, wrong |
| middle test (it fails in the own set) | 2 / 0, wrong: the failure is lost | 6 / 0, wrong | 2 / 0, wrong |
| last test | 2 / 0, wrong | 6 / 0, wrong | 2 / 0, wrong |

`a_cut_set_of_another_worktree_does_not_hide_its_failure` does not see this: it cuts from the front.

**Fix, one worker:** write with each set a record of what it holds (a count or a digest of its rows), in a place that stable's clean-up leaves alone. Compare it on reading. No record or another content: the file runs. Cases for its tests: each row removed in turn, own and other; stable writes a set at a key that has a record already; a later run replaces the set at the same key.

**To judge the repair:** `research/probes/stored-set/clean.py` (these five steps) and `cut.py` (the table above). The numbers of the last rounds come from these files as committed.

## Should-fix

1. **Proven, but only by hand.** `rust/crates/squeal-daemon/src/results/history.rs:224`. If the run of an own stored set is not on record, going back to that state stops the engine: "Squeal's engine stopped with an error: Query returned no rows". The worktree then gets no result at all. A daemon restart, a new state of the file and an edit of another file did not help (one round). The build before the chain is right in the same steps. I removed the row of the run by hand: stable's clean-up keeps every run that a result names, so I know no normal way there. `Stored::pass` already asks for the run; `Stored::read` for the own set should too, and then let the file run.
2. **Proven, a wrong comment.** `stored.rs:12`: "TypeScript and the betas up to 81 have that row last". The build just before this chain has it last too. So no set of a beta before this one counts after an upgrade. That is safe, the files run once more, but the comment and `NOTES.md` should say so.

## Notes

Differences from a direct run that are not faults of this chain, or follow a ruling:

1. **A pass heals another worktree's failure (001-170, spec 001 D6).** A test that depends on something outside the key fails in one worktree and passes in the other. When the failing worktree leaves the state and comes back, it takes the pass. Fixed order, 4 rounds: this commit 8 wrong files, stable 16, before the chain 0. Both runs ending at the same moment: this commit 6 wrong files in 12 rounds, the other two builds 0 in 10 rounds each.
2. **Another install with the same lockfile and version.** Package bytes are not in the key, so a pass from the other install is taken over. This commit 54 wrong in 10 rounds; stable 24 in 4, at the same places; before the chain 12 in 4, and only after an install was changed in place. Known limit of stable, now also in the beta between worktrees.
3. **A declared input that git ignores is missed when nothing else changes. Older than the chain; row 717.** Steps: `"inputs": ["local/**"]` in `squeal.config.json`, `local/` in `.gitignore`, and a test that reads `local/x.txt` through a child process. Change only `local/x.txt` so that the test fails. This commit and stable 0.1.812 show the same, one round each:

   | only change | Vitest | Jest | node:test | pytest |
   |---|---|---|---|---|
   | content of an ignored file that was there at the start | right | right | wrong pass | wrong pass |
   | a new file in the ignored folder | wrong pass | wrong pass | wrong pass | wrong pass |

   `squeal run --all` runs nothing and keeps the wrong pass ("11 already current, 0 run now"); with `--force` all four are right. A later edit of a source does not help. After a daemon restart node:test is still wrong; pytest is right on this commit and wrong on stable. If a declared input that git does not ignore changes at the same moment, all four are right, so the fault is not simply that the file is missing from the key. Cause not traced. The build before the chain: only the first line, only Vitest and node:test, the same result.
4. A node:test file that reads JSON with `readFileSync` does not run when the JSON changes: the known limit for files a test only opens. The same in all three builds.
5. If the other worktree and its runs are gone from the store while a state still points to them, that state stays "stale" and nothing runs it again. Status says so. Seen in 1 of 16 rounds, after I had removed the runs by hand. The build before the chain also left files stale after a clean-up.
6. The remote test `a_result_of_another_environment_is_not_taken_over` needs two different Node versions in its two variables, else it fails.

## The three required runs

Vitest and node:test in one project, two worktrees and more of one clone, every result of a worktree compared with direct runs.

**1. Random steps: 226 on this commit, 0 wrong.** Own script: edit, undo, stash, commit, merge, switch, copy, new worktree, deleted test, change of data, daemon restart, both worktrees at once.

| Node | steps | comparisons | files with a new state | own result taken (failures) | other's taken (failures) | wrong |
|---|---|---|---|---|---|---|
| 26.13 | 176 | 7,481 | 341 | 78 (22) | 135 (0) | 0 |
| 22.19 | 50 | 1,832 | 85 | 13 (1) | 50 (0) | 0 |

Failures and fixes in the hook text: 0 missing, 0 twice, 0 wrong. All hooks of a session came from one living process. Controls: before the chain 25 steps, 0 wrong; stable 25 steps, 0 wrong. A further 37 steps had the file of note 4: every difference was that file, and 12 of these steps gave the same 2 differences in all three builds.

**2. Another worktree's failure runs here first.** Local, 10 rounds: first start 40 of 40 files ran, after a switch 24 of 24, after an edit 16 of 16; 620 comparisons, 0 wrong. With a remote runner, 5 rounds: 10 of 10, 6 of 6 and 4 of 4; 858 comparisons, 0 wrong; the results carried the remote environment's key.

`peer_results` changed to accept failures: 6 tests go red.
- `crossings::a_checkout_of_a_state_that_another_worktree_passed_runs_only_its_failure`
- `crossings::a_result_saved_without_a_listing_is_right_in_the_other_worktree`
- `taken_over::a_cut_set_of_another_worktree_does_not_hide_its_failure`
- `taken_over::a_failure_of_another_worktree_runs_here_before_it_is_news`
- `warm::changed_key_runs_only_the_edited_file_before_and_after_join`
- `warm::unchanged_sibling_inherits_a_pass_and_runs_a_failure`

Without the change these are green. Two others were red once in that control run and green alone afterwards: the test of note 6 with two Node versions, and `stalled_initial_and_obsolete_update_keep_observation_order` (2 of 2 alone, cause not looked for).

**3. A set that is not whole: FAIL,** blocker 1.

## Forced cases

| case | rounds | wrong | remarks |
|---|---|---|---|
| two worktrees end a run for one key at the same moment, one passes, one fails | 12 | 6 | note 1; 0 in 10 rounds each before the chain and on stable |
| the other worktree is removed while its result is taken over | 16 | 0 wrong passes | note 5 |
| a run ends in the other worktree while this one looks up | 24 | 0 | 1,128 comparisons; 16 failures ran here |
| daemon restart between switch and take-over, half of them killed | 20 | 0 | 800 comparisons |
| another install | 10 | 54 | note 2 |
| declared input differs | 12 | 18 | note 3; every one is node:test with a git-ignored input |
| beta.115's commit, this commit, stable, this commit, beta.115's commit on one store | 10 | 0 | 352 states, 5,976 comparisons; every failure and fix told once; store integrity "ok" |

## Builds

Built from the commits on my own sandbox, 8 vCPU. sha256 of `/proc/<pid>/exe` read at the start and end of each run, the same both times.

| build | sha256 |
|---|---|
| 27ffc9d2c0 | `1ba20125592ef0ef9a212fbd13edba93b6cd08bc8273f4b7d709bfd72d70739f` |
| 2de515c3ef | `b1063eee3ea8f40eb4997402d3f9c59840d148377c5f3d9a789547761cfc522a` |
| 4604581812 (beta.115) | `61ef382314c8b6d10e864adcb9eafda783cd5fdf9dd6ed97e229f7f4fc4a681e` |
| stable 0.1.812 | its script `squeal.mjs`, `a5922d525ecf968e...` |

To run beside each other this commit was stamped beta.120 and 2de515c3ef beta.119. Only the version differs.

The daemon's `registration::` tests on this commit, Node 26: 87 of 89, and the other two green alone (above). `cargo fmt --check`: clean. `cargo clippy` of the engine, daemon and remote crates, all targets and features, warnings denied: clean.

CI: no run exists for this commit.

## What fits

- Another worktree's failure never counted here before the file had run: 0 in every run.
- Own failures come back with their text and are told once.
- The way back to stable works on the same store, and forward again.
- A set without the file's row, and another worktree's pass without its run on record, never counted.

## Not tested

- macOS, containers, Jest (beside note 3), and pytest (beside note 3; it takes nothing over here by design).
- A separate remote machine: the runner was a second user on the same machine over a real ssh connection.
- The released beta.115 package: I built its commit.
- A store that a stable had used for weeks, and a real clean-up after 8 real days.
- The size cap of stable's clean-up as the cause of a cut.
- `onStart` in its default, lookup only: all runs used lookup and then the missing ones.
- The forced cases on Node 22.19, and a real agent session.
- The author's speed numbers, the benchmark, and any full suite. `pnpm` lint, typecheck and build: the range changes no TypeScript.

---

# Second part: the repair of blocker 1

FAIL 3b48db71076d59292b7e4435ad06602d4e680dbd

Range `27ffc9d2c0..3b48db7107`, six commits; the repair is `c6174a3d19`.

- **The repair itself is right.** Blocker 1 and both should-fix points are closed. No cut set counted in any run, and whole sets are still taken over.
- **The FAIL stands on row 764 alone.** The coordinator let that row pass unless it shows a wrong pass or loses a failure. It loses failures: the hooks of such a worktree tell nothing until the daemon restarts. The repair did not bring this in; the build before the chain and the commit of beta.115 do the same, stable does not. If the coordinator decides that row 764 does not hold up this landing, I have no other finding against this commit.

## Blocker 2 (proven, older than the chain): a worktree without its runs tells no failure (row 764)

Stable's clean-up drops the runs that no result names. When main has run the same state again by force, the results are main's, and the older runs of the other worktree go.

Steps, the same with Vitest and node:test:

1. The second worktree and main have the same state. The second one has runs of its own there.
2. Main: `squeal run --all --force`.
3. Stable's clean-up, 8 days on. The runs of the second worktree go, its results stay (they are main's now).
4. In the second worktree edit any file. All files turn stale and nothing is queued. A failure that was known is no longer counted: "Known failures: 0 ... Earlier failures: 2 stale".
5. Break a source there. The two affected files run and fail, and `squeal status` says "Known failures: 2". The tool hook and the turn end say nothing. The fix is not told either. A new session is as silent as the old one.
6. Restart the daemon. The next failure and the next fix are told.

| build | runs of these steps | new failures told before a restart |
|---|---|---|
| this commit | 6 | 0 |
| 2de515c3ef, before the chain | 4 | 0 |
| 27ffc9d2c0 | 1 | 0 |
| beta.115's commit | 1 | 0 |
| stable 0.1.812 | 2 | 2 |
| the TypeScript daemon of this commit | 2 | 2 |

Control: the same clean-up without step 2, so that this worktree keeps runs. This commit then tells the failure and its fix (2 of 2, an old and a new session). So neither the moved clock nor a lost session is the cause. Before the chain, one of two such controls was silent too: there the clean-up had dropped 4 of the 5 runs, so step 2 is not the only way in. I did not trace the cause.

It needs a stable daemon on the same store and runs older than 7 days. How often users get there is not measured.

**To judge a repair:** `research/probes/stored-set/silent.py`; it exits 1 while a step is silent.

## 1. Sets that lost rows

Stable's own clean-up (`clean.py`), 3 rounds of 2 files for each line. In every line all 6 sets were cut as said, all 6 files ran again, 0 wrong. Before the cut, all 6 were still taken over.

| what the clean-up took | set of the same worktree | set of another worktree |
|---|---|---|
| one test, failing | 6 ran, 0 wrong | 6 ran, 0 wrong |
| two tests, both failing | 6 ran, 0 wrong | 6 ran, 0 wrong |
| all rows | 6 ran, 0 wrong | 6 ran, 0 wrong |

Control on 27ffc9d2c0, one round each: the same steps give 4 wrong tests (two tests, own set), 2 (one test, other worktree) and 4 (two tests, other worktree), and nothing ran.

By hand (`cut.py`), 2 rounds of 2 files, own set and another worktree's pass: nothing removed, 4 of 4 taken over. Removed the file's row, the first test, the middle test (failing in the own set), the last test, two tests, all tests, all rows, or the row of the run: each time 4 of 4 ran, 0 wrong.

Should-fix 1 is closed: without the row of the run the state runs again and the engine goes on; also after a restart and after later edits.

## 2. Stable on a store with these records

**Released stable 0.1.812 cannot write at a key of this beta.** The adapter versions are part of the key and differ (Vitest `4+observe.8` against `3+observe.7`, node:test `13` against `12`). In 2 rounds no key was the same and nothing was wrong.

So I forced the case with the TypeScript daemon of this same commit, which has the same keys. 6 rounds of 2 files: the beta stores a set, the TypeScript daemon takes it, then replaces it by a forced run with the other outcome (a test that depends on a file outside the project), then the beta comes back at that key. 12 of 12 keys the same, 12 of 12 sets replaced, 12 of 12 ran again in the beta, 0 wrong, in the same and in the other worktree. The beta's older set at another key was still taken over, 12 of 12.

**The way back.** Stable 0.1.812 on runs with the longer `test_files`:
- `why` (also `--json`), `ps --json`, `status`, `status --full`, `status --at`, `reach`, `impact` and `checks` answer with the same exit and the same number of lines as on its own runs. `why` names the run's log.
- Its clean-up works on such a store: it removed results, runs and a checkpoint, left no result without its run, and `integrity_check` says "ok".
- "Its report" in the request: 0.1.812 has no such command, so `why` and `status` stand for it.

**Versions changed on one store,** 4 rounds each, a failure and its fix told once in every second round:
- this commit, stable, this commit, 27ffc9d2c0, this commit: 142 states, 2,406 comparisons, 0 wrong.
- this commit, beta.115's commit, this commit, stable, this commit: 142 states, 2,406 comparisons, 0 wrong.

## 3. Sessions with branch switches

Random steps as in the first part, Vitest and node:test, two worktrees, hooks in one living process per session.

| session | steps | comparisons | own taken (failures) | other's taken (failures) | ran | wrong |
|---|---|---|---|---|---|---|
| seed 21, Node 26.13 | 25 | 865 | 25 (6) | 25 (0) | 30 | 0 |
| seed 31, Node 26.13 | 30 | 1,046 | 15 (6) | 25 (0) | 51 | 0 |
| seed 41, Node 26.13 | 30 | 1,016 | 17 (4) | 17 (0) | 9 | 0 |
| seed 34, Node 22.19 | 25 | 898 | 13 (1) | 19 (0) | 19 | 0 |

News: 0 missing, 0 twice, 0 wrong. The feature is still on: 27ffc9d2c0 with seed 21 took over 25 and 26, with seed 31 15 and 25, with seed 41 17 and 17.

Shapes of test files, 13 each for Vitest and node:test (one test, the same title twice, nested, skipped, all skipped, todo, Unicode, a lone surrogate, 300 tests, a failing test, a file that fails at load): on the way back 24 of 26 files are taken over, from another worktree 20 of 26. The same numbers and the same files as 27ffc9d2c0. The files that run are those that fail at load, and another worktree's failures.

The forced cases of the first part again on this commit:

| case | rounds | wrong | remarks |
|---|---|---|---|
| another worktree's failure | 5 | 0 | 40 of 40 files ran here first |
| daemon restart between switch and take-over | 10 | 0 | |
| a run ends in the other worktree while this one looks up | 10 | 0 | 8 failures ran here |
| both end a run at the same moment, one passes, one fails | 10 | 2 | note 1 of the first part (a pass heals) |
| the other worktree is removed during the take-over | 12 | 0 wrong passes | 1 round left files stale, after I had removed runs by hand |

## Build and checks

Built from the commit on the same sandbox. All 2,860 files under `rust/` had the blob ids of the commit. sha256 of `/proc/<pid>/exe`, the same at the start and end of each run: `044301ea98e356accaf722a70988e0168f90746095ac71a03a9ed30e18ab04b6`. Stamped beta.121 to run beside the others.

The daemon's tests on this commit, Node 26 with 22.19 as the other Node: `registration::` 92 of 92, `results::` 26 of 26. `cargo fmt --check` is clean, and `cargo clippy` of the daemon and CLI crates, all targets and features, warnings denied, too. An earlier test run of mine failed 91 of 118 because my copy had a version stamp that the test build did not have; it says nothing about the commit.

## Not tested in this part

- macOS, containers, Jest, pytest; a remote runner with this commit.
- The benchmark. The records make each run's row longer and are decoded on a look-up; I did not measure the cost for hundreds of files.
- Released 0.1.812 at the same key: not possible, see above. A later stable with these adapter versions: only as the TypeScript daemon of this commit.
- A store used for weeks and 8 real days; lookup-only `onStart`; full suites. No CI run was read.

# Third part: the repair of row 764

PASS c9e1dd0650a0f26aa3e3ec8f6b0647abe64ad080

Range `3b48db7107..c9e1dd0650`, three commits; the repair is `c9e1dd0650`. No blocker, one should-fix.

- **Row 764 is closed.** A worktree whose runs the clean-up took runs those files again, once, and tells every new failure and every fix once.
- **No wrong result** in any run of this part.
- **One should-fix:** a second clean-up at the same state is not repaired. The files stay stale. It is shown as stale, and new failures are still told.

## Should-fix (proven): the second clean-up at one state leaves the files stale

Steps, with one other worktree and with two (`twice.py`):

1. The other worktree and main have the same state, each with runs of its own.
2. Main: `squeal run --all --force`, then stable's clean-up. The other worktree loses its runs, runs all 5 files again and is current. Right.
3. Change nothing. Repeat step 2.
4. The other worktree has no runs again, and now nothing runs. `squeal status` says "Known failures: 0; not current: 5 of 5 test files (5 stale)" and stays so.

| what I did then | does it help? |
|---|---|
| waited 30 s with status and hooks, or 20 s with nothing | no |
| `squeal status --wait` | no, it returns at once with exit 0 |
| a new session | no; it says "0 of 5 test files are current" and shows both failures as stale |
| `squeal run --all` | no: exit 3, "has no verdict: 5 test files without a current result" |
| an edit of one source file | only for the files that this edit affects |
| a restart of the daemon | yes, all files are current again |
| an edit between the two clean-ups | then it does not happen |

**No failure is lost there.** In that state I broke two sources and repaired them, once with an old session and once with a new one, with one other worktree and with two: 16 of 16 failures and fixes told once.

Cause, from the code and the last line of the table: `lost_runs` (`squeal-engine/src/assembly/learn.rs:164`) calls `owe`, and that keeps an entry that exists (`assembly/owed.rs:86`, `or_insert`). The first loss left `Debt::Queued` at this key. Only the publication of a new inventory removes it (`settle_owed`, `plan.rs:348`), and without an edit there is none. So the second loss is not owed.

Fix: `lost_runs` replaces the entry with `Debt::Inherited`. As a red test: a second clean-up in `a_result_whose_run_the_clean_up_took_runs_again`. I did not build this fix.

Why it does not block: no result is wrong, no stale file is shown as passed, and no news is lost. With the default `store.retentionDays` of 7 both losses need runs older than 7 days, in a worktree that did not change in between and whose daemon lives on. A size limit (`store.maxSizeMb`, off by default) can make it more frequent; not measured.

`3b48db7107`, the TypeScript daemon of that commit and stable 0.1.812 keep saying "current" in these steps, with no run left for that worktree.

## Row 764

`silent.py`, 24 changes of a source, each a failure or a fix, Vitest and node:test, an old and a new session:

| build | the runs were taken | the runs stayed |
|---|---|---|
| this commit | 24 of 24 told once, no stale file | 24 of 24 |
| 3b48db7107 | 8 of 24, 16 silent, 5 steps with stale files | 24 of 24 |
| stable 0.1.812 | 24 of 24 | not run |

## The clean-up in other moments

`gone.py`: three worktrees, a green, a red and a slow file for each runner.

| case | rounds | runs taken | result |
|---|---|---|---|
| two worktrees lose their runs in one clean-up | 3 | 90 | 54 files ran again, none more than once; 132 comparisons, 0 wrong, 0 stale |
| the clean-up at a random moment of a run, twice per round, while the files change | 8 | 187 | 297 comparisons, 0 wrong; every fix told once; 1 stale worktree at the end |

The stale worktree in the second line is the one that did not change in all 8 rounds: the should-fix above. `integrity_check` says "ok" in both.

**Nothing runs without end.** After each case I asked all three worktrees for 12 s with status and hooks: 0 new runs. In the worktree that lost its runs three times, each loss gave at most one run per file.

## The earlier repairs still hold

- Sets that lost rows: stable's clean-up took one failing test (4 of 4 ran again) or two in another worktree's set (2 of 2). By hand, each of the 8 cuts in the own set: 2 of 2 ran again; whole sets were taken over. 0 wrong.
- Sessions with branch switches, the seeds of the second part:

| session | steps | comparisons | own taken (failures) | other's taken (failures) | ran | wrong |
|---|---|---|---|---|---|---|
| seed 21, Node 26.13 | 25 | 865 | 21 (6) | 29 (0) | 30 | 0 |
| seed 31, Node 26.13 | 30 | 1,046 | 15 (6) | 25 (0) | 53 | 0 |
| seed 41, Node 26.13 | 30 | 1,016 | 21 (6) | 17 (0) | 5 | 0 |
| seed 34, Node 22.19 | 25 | 898 | 11 (1) | 26 (0) | 19 | 0 |

News: 0 missing, 0 twice, 0 wrong.

## The test that fails now and then

`a_stop_does_not_end_on_a_refusal`, the two commits in turn, in the debug test build, on 8 vCPU:

| at once | 3b48db7107 | c9e1dd0650 | time of one run |
|---|---|---|---|
| 4 | 0 of 40 failed | 0 of 40 | 7.1 to 9.4 s |
| 8 | 0 of 40 | 0 of 40 | 6.4 to 7.9 s |
| 6, beside a clean build of the CLI and daemon tests | 0 of 40 | 0 of 40 | 7.0 to 12.9 s |

I could not reproduce the failure: 0 of 120 on each commit, so with 95% certainty at most about 3 in 100 in this setup. The author's 1 of 36 and 4 of 36, under more load, are too few to tell the commits apart (Fisher, two-sided: p = 0.36). So nothing shows that this commit makes it worse, and nothing rules it out for a heavily loaded machine.

## Build and checks

Built from the commit on the same sandbox. All 2,861 files under `rust/` had the blob ids of the commit. sha256 of `/proc/<pid>/exe`, the same at the start and end of each run: `57a040893739723de36be93426a5c7ecb5820ab5adb8f8ba74d1e1706657b0bc`. Stamped beta.122 to run beside the others.

On this commit, Node 26 with 22.19 as the other Node: `registration::` 93 of 93 (with the new test), `results::` 26 of 26. `cargo fmt --check` is clean. `cargo clippy` of the engine, daemon and remote crates, all targets and features, warnings denied, is clean too. The two new tests in `squeal-cli` (`status_wait::pruned`) pass. They first failed here with "no worktree Node executable": with a build folder outside the checkout the daemon does not find the JavaScript bundle. That is my setup, not the commit.

## Not tested in this part

- CI: no run exists for this commit. The full suite must pass on the exact commit that lands.
- The cost of the new question to the store (which runs are gone) for hundreds of files. It is asked at each forced refresh; the list is kept until a result changes.
- A real 7 days: the clean-up's clock was moved 8 days on.
- `onStart: lookup-only` in my own runs; the author's test covers it for node:test.
- macOS, containers, Jest, pytest, a remote runner, the benchmark.

# Fourth part: imports (row 719) and the second clean-up (row 764)

PASS c6aa7710afe4b3c8c7832fe55576a39994a0b567

Range `c9e1dd0650..c6aa7710af`. Asked for blockers only: a result that is wrong for the worktree, a lost or doubled message, runs without end. No blocker, one should-fix with a date: before a stable with the adapter versions of this line is released.

## The second clean-up (`0cb9137ff4`, `c6aa7710af`)

The should-fix of the third part is closed.

- `twice.py`, with one and with two other worktrees: three clean-ups at one state, each took all runs of these worktrees, and after each every file was current again. On c9e1dd0650 the second one left them stale.
- `gone.py again`: 6 clean-ups at one state, 108 files ran again, at most once per loss. Then 12 s of status and hooks: 0 new runs. 231 comparisons, 0 wrong.
- `gone.py during`, 4 rounds, and `together`, 2 rounds: 264 comparisons, 0 wrong, 0 stale, every fix told once.
- `silent.py`: 24 of 24 failures and fixes told once.

## Imported results (row 719)

**Sessions (`imports.py`).** Another clone runs 10 states and exports each. Here two worktrees go through these and other states, Vitest and node:test. An export comes in before a change, up to 1.5 s after it, or later; between them forced runs, stable's clean-up and restarts.

| sessions | steps | comparisons | imports | files current by an import | clean-ups | restarts | wrong | news missing, twice or wrong | runs in 12 s at the end |
|---|---|---|---|---|---|---|---|---|---|
| 6 on Node 26.13, 2 on 22.19 | 188 | 4,888 | 140 | 82 | 29 | 17 | 0 | 0 | 0 |

**What a failed run leaves of an import (`leftover.py`).** A file outside the project makes the test fail at a key that the import calls a pass, and the test then has other names. 7 rounds, 63 looks, Node 26.13 and 22.19:

- An import is taken over without a run (28 of 28 files), in both worktrees.
- After a failing run at that key no remainder of the import counted as a pass: not after a change of state, not after a clean-up, not after a restart.
- 6 times a file did show the import's pass while the outside file was there. The clean-up had then taken every row at that key, the export came in a second time and wrote its whole set, and the worktree took that whole. Nothing in the key names the outside file, so this is what an import means, not a fault.
- Control: the TypeScript daemon of 3b48db7107 shows passes of the import beside the failed run, already right after that run. This commit is stricter.

## A cut export (proven, new with row 719; a should-fix, needed before the next stable)

**Question: an export that stable writes from a store that lost a failure row says pass. Can it bring a wrong pass into a beta?** Yes, but no released build can write one that this beta takes. It is new with 719.

Steps (`cutexport.py`): a file with `one` and a failing `two`; stable's own clean-up takes the row of `two`, as in blocker 1; the exporter comes back to that state and exports; another clone at the same commit imports.

| exporter | the export has the cut file | c6aa7710af | c9e1dd0650 |
|---|---|---|---|
| released stable 0.1.812, cut by the clean-up | yes, 2 files | runs them, right | not run |
| the same, cut by hand, import before a start | yes, 2 files | runs them, right | runs them, right |
| the same, cut by hand, import beside a daemon | yes, 2 files | runs them, right | not run |
| beta.115's commit, 2de515c3ef, cut by the clean-up | no, they ran again first | right | not run |
| this commit, cut by hand | no, left out | right | not run |
| the TypeScript daemon of this line, cut by the clean-up | yes, 1 file | **1 wrong pass, the file did not run** | runs it, right |
| the same, cut by hand, before a start and beside a daemon | yes, 2 files | **2 wrong passes each** | runs them, right (before a start) |
| c9e1dd0650, cut by hand | yes, 2 files | **2 wrong passes** | not run |

Why released stable does no harm: the adapter version is part of the key, and the import says so: "adapter version 3+observe.7 in the export, 4+observe.8 here". Re-keying asks for equal adapter versions too. This protection ends with the first stable that has the adapter versions of this line; its TypeScript already has them. c9e1dd0650 was never released.

This repository's CI is not affected, by its workflow file: it exports with `squeal ci export --parts`, from the recorded parts of the run, not from a store that a clean-up can touch. I did not run that path.

0.1.812 has the same fault between two of its own clones: 2 wrong passes with a set cut by hand.

Fix, one of the two, before that stable:
- `squeal export` in TypeScript leaves out a set that is not whole. Its runs record no digest, so it needs a record first; or
- the import counts without a run only if the export says that its sets were checked: a field in the header, written by the Rust export and asked for in `imported.rs`, `gave`. This is small, and it also refuses exports of older builds. The price: results from a TypeScript exporter run again, as before 719.

Why it does not block this commit: no pair of released builds gives the wrong pass. If the coordinator counts builds from source as users, it is a blocker, and the second fix closes it.

## Why the test of a failed run over an import stays green without the look-up's condition

From the code, not from a run: a second guard holds. `peer_results` in `squeal-engine/src/assembly/complete.rs` drops each result that has no row for the file itself (`s.check == Check::File`). What a failed run leaves of an import never has that row, because each run replaces it. If the run's rows are still there, the set has two runs, and `Stored::set` refuses it. So the condition in `dormant.rs` is not the only guard, and the test cannot show that it is needed. `leftover.py` above agrees: no remainder counted.

## Build and checks

Built from the commit; all 2,864 files under `rust/` had its blob ids. sha256 of `/proc/<pid>/exe`, the same at the start and end of each run: `216f24e3494ebc051e8d0bdcee9b3bdc59740f5f106256244e02efec94de841d`. Stamped beta.123. A first package had a program that still named beta.122; I threw its two runs away and built again.

On this commit, Node 26 with 22.19 as the other Node: `results::` 26 of 26, `registration::` 93 of 93, the CLI's `status_wait::` with the new tests of both rows (83 passed, 0 failed), `squeal-ci` 70 of 70. `cargo fmt --check` and `cargo clippy` of the engine, daemon, CI, store and CLI crates, all targets and features, warnings denied, are clean.

`squeal-engine`: 124 passed, 1 failed, 447 not run (they need options I did not give). The failed one, `a_file_that_runs_again_after_a_time_limit_is_not_unknown`, needs pytest, which my sandbox did not have. So it is not tested here.

## Not tested in this part

- An export of a real CI run. The author's test covers one that a TypeScript daemon of this commit fetched.
- An import into another installation (other package bytes, same lockfile) or from another machine.
- The cost of the second look at the store after an import, for thousands of files without a result.
- CI, macOS, containers, Jest, pytest, a remote runner, the benchmark.
