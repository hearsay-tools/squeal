PASS 956ca9c488945f16962507d60bf343b0b2e37e7c

# Row 032-1013, second attempt: completed evidence review

This replaces the earlier incomplete PASS. The ordinary A/B verdict and the ext4 casefold counterexample are stated separately. A/B are not oracle-clean: several false passes reproduce on both commits. No new ordinary-name false-pass case is proven by A or B. Under the coordinator’s explicit scope ruling, the casefold counterexample below is a note. This verdict does not claim that the shared false passes are safe. At the coordinator’s direction, first/last-millisecond trials and total-process resource counts now run on the shipping port and repair, `d203b167e9` beside `9c9420acff`, and belong to that separate review.

## Invariants

A name that appears during a run cannot support a proof that it never appeared. The proof must cover the first through the last read, survive overlapping runs without dropping their history, and fail closed on missing coverage, lost events, watch limits, folder replacement and unsupported filename equivalences. A nested Git checkout cannot support an absence proof. Watch resources must remain bounded and close when validation stops.

## Inputs and method

Candidate `956ca9c488945f16962507d60bf343b0b2e37e7c`; base `cd0b9e1669fc924cf9da04b892d2e974ebb4816a`. Both release binaries were built from their respective source trees with rebuilt plugins (`pnpm run build`). The runtime came from the checksum-verified nodejs.org Node 26.13.0 Linux x64 archive. The Node 22.19.0 archive was verified in the same way for the package checks.

Each reader/runner/repetition uses a fresh Git repository and store on the real daemon. A gate outside the repository holds the test after its first missing-name read. Another process creates the ignored name, lets the chosen reader see it, removes it, then lets the run end. The same sequence follows an edit of the test. The next steps leave the name present, then remove it. Each step retains public JSON status, the stored test outcome/currentness, run records and actual reader observations. A plain invocation of the same runner on the same files judges the state after each step.

The original six readers are `existsSync`, `realpathSync.native`, `fs.watch`, a child Node killed after writing its observation, `git ls-files`, and a shell existence test. Worker-thread and native C readers extend the same matrix. node:test files are excluded from Vitest collection. The `node_modules` symlink is ignored as a symlink.

A completed 639 of 640 fresh-project trials. All six requested readers have 20 trials for each commit and each runner. The supplemental native-C reader also has 20 per cell; the supplemental Vitest worker-thread head cell has 19 because repetition 14 timed out waiting for its gated edited run. That timeout is unverified and is retained in the raw evidence; it is not counted as either a pass or a failure.

Each table cell is **current PASS / current FAIL / no current result**. “First transient” and “edited transient” end with the name absent. “Stays” leaves it present; “goes” removes it again. The plain runner exits **1, 1, 0, 1**, respectively, in every completed trial (20/20 per requested cell). A current PASS in either transient or “goes” is therefore a false pass. Public JSON status and the independent stored-state snapshot are retained for every step.

### Vitest

| Reader | Commit | First transient | Edited transient | Stays | Goes |
| --- | --- | --- | --- | --- | --- |
| existsSync | head | 0/17/3 | 19/1/0 | 20/0/0 | 19/1/0 |
| existsSync | base | 0/18/2 | 19/1/0 | 20/0/0 | 19/1/0 |
| realpathSync.native | head | 0/18/2 | 20/0/0 | 20/0/0 | 20/0/0 |
| realpathSync.native | base | 0/19/1 | 18/2/0 | 20/0/0 | 18/2/0 |
| fs.watch | head | 0/18/2 | 20/0/0 | 20/0/0 | 20/0/0 |
| fs.watch | base | 0/19/1 | 19/1/0 | 20/0/0 | 19/1/0 |
| killed child Node | head | 0/19/1 | 14/6/0 | 20/0/0 | 14/6/0 |
| killed child Node | base | 0/20/0 | 12/8/0 | 20/0/0 | 12/8/0 |
| git ls-files | head | 0/20/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| git ls-files | base | 0/18/2 | 19/1/0 | 20/0/0 | 19/1/0 |
| shell test | head | 0/18/2 | 20/0/0 | 20/0/0 | 20/0/0 |
| shell test | base | 0/19/1 | 19/1/0 | 20/0/0 | 19/1/0 |
| worker thread (extra) | head | 0/19/0 | 18/1/0 | 19/0/0 | 18/1/0 |
| worker thread (extra) | base | 0/20/0 | 18/2/0 | 20/0/0 | 18/2/0 |
| native C (extra) | head | 0/18/2 | 20/0/0 | 20/0/0 | 20/0/0 |
| native C (extra) | base | 0/20/0 | 20/0/0 | 20/0/0 | 20/0/0 |

### node:test

| Reader | Commit | First transient | Edited transient | Stays | Goes |
| --- | --- | --- | --- | --- | --- |
| existsSync | head | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| existsSync | base | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| realpathSync.native | head | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| realpathSync.native | base | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| fs.watch | head | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| fs.watch | base | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| killed child Node | head | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| killed child Node | base | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| git ls-files | head | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| git ls-files | base | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| shell test | head | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| shell test | base | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| worker thread (extra) | head | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| worker thread (extra) | base | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| native C (extra) | head | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |
| native C (extra) | base | 20/0/0 | 20/0/0 | 20/0/0 | 20/0/0 |

The first-run Vitest cells keep no current false pass on either commit. After editing the test, every reader has false passes on both commits, at differing rates; these are shared notes, not an assertion of identical per-repetition decisions. node:test has the same current false pass in all eight readers from the first run, 20/20 on each commit. All 639 completed present-name plain controls pass, and all 1,917 completed absent-name plain controls fail.

Raw evidence: [matrix, stress, Unicode controls and probe sources](/p/squeal/tasks/cfce65fa-0705-4920-b799-11ac29ee1543/files?artifact=8f452f62-a775-48a9-9765-634495e3b114), 3,085,621 bytes, SHA-256 `df256507a2a1ee0c3162f9a939920f53292e4bc49e8ff2ee6ae75e7690b4c7b3`. The manifest identifies both release binaries and the checksum-verified Node archives.

## Real-daemon B

All five scenarios ran on both commits with both runners. The overflow run stopped only the clone daemon while its gated runner remained alive, generated 17,384 distinct CREATEs in a watched folder against a queue limit of 16,384, then resumed the daemon before ending the test.

| Scenario | Vitest head / base | node:test head / base |
| --- | --- | --- |
| 300 ignored folders, one test reads each | Current FAIL / current FAIL | Current PASS / current PASS; shared false pass |
| Queue overflow | Current FAIL / current FAIL | Stale PASS / stale PASS; neither is current |
| Folder replaced during run | Current FAIL / current FAIL | Current PASS / current PASS; shared false pass |
| Two worktrees, name absent in one and present in the other | PASS and FAIL / PASS and FAIL | PASS and FAIL / PASS and FAIL |
| Two tests share one ignored folder | Each starts once / each starts twice | Each starts once / each starts once |

For the worktree pair, plain exits are 0 in the absent-name worktree and 1 in the present-name worktree. The tests in the shared-folder gain probe require absence, so their plain result is PASS.

## Native inotify accounting

The counts below are native daemon instances/watches, read from `/proc/*/fd` and `fdinfo`.

| Single-worktree case | Before | Head during / idle | Base during / idle | After stop |
| --- | --- | --- | --- | --- |
| Vitest, 300 ignored folders | 0 / 0 | 1 / 259, then 1 / 303 | 1 / 3, then 1 / 303 | 0 / 0 |
| Vitest, overflow | 0 / 0 | 1 / 5, then 1 / 5 | 1 / 4, then 1 / 5 | 0 / 0 |
| Vitest, replacement | 0 / 0 | 1 / 4, then 1 / 4 | 1 / 3, then 1 / 4 | 0 / 0 |
| node:test, 300 folders or replacement | 0 / 0 | 1 / 3, then 1 / 3 | 1 / 3, then 1 / 3 | 0 / 0 |
| node:test, overflow | 0 / 0 | 1 / 4, then 1 / 4 | 1 / 4, then 1 / 4 | 0 / 0 |

The candidate adds at most 256 launch watches in the 300-folder run. An idle validating engine retains input watches; it does not close its entire watch set at test completion. Both sides retain 303 watches after the Vitest 300-input observation. Every observed native inotify instance closes after stopping validation.

## Proven casefold counterexample, classified separately

`rust/crates/squeal-watch/src/came.rs:20` compares event names with `to_lowercase`, while its local-filesystem allowlist accepts ext4. An ext4 directory with `chattr +F` also identifies canonically equivalent Unicode spellings. In a real casefold-enabled ext4 filesystem, the test first misses decomposed `box/cafe\u0301.json`. Another process creates composed `box/caf\u00e9.json`; `realpathSync.native` sees the requested name. The process removes the composed name before the run ends.

Head keeps current PASS in 3/3 trials. Base keeps no current PASS in 3/3 trials: two current FAILs and one without a current test result. Plain Vitest exits 1 in every absent-name control. This is a new cold-run false pass, distinct from the ordinary shared known-name cases.

The coordinator classified this uncommon casefold scenario as a note and requested a repair before integration. The repair must fail closed for non-ASCII event names and questions, and for a non-ASCII name present in the launch listing. Its repair and port have a separate exact-SHA review; this report does not include them.

## Checks and boundaries

The Node 26.13.0 package run was stopped during release compilation at the coordinator’s direction; no exact-pin package pass is claimed here. The same package coverage is supplied by the port’s Rust CI and its 18 green Rust parity jobs. The earlier mixed-target attempt is discarded. First/last-millisecond trials and total-process inotify counts were explicitly moved to the shipping commits; they have not run at this second-attempt SHA. Native resource observations from B above did run here.

Earlier candidate build, lint, typecheck, formatting and focused clippy checks passed as recorded in the previous review commit; they do not substitute for the new runtime evidence above. The initial paired Cargo test attempt reused a base artifact and was discarded; the exact-pin checks use a separate candidate target directory.

macOS/FSEvents, network filesystems and exact candidate CI remain outside this Linux experiment. No full benchmark or release approval is claimed.
