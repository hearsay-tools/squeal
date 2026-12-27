PASS b31777a526e0fb18fdde96a81407a381942c1396

PASS ecf16449e2a199d865369a3551b942ad6ed484f2

FAIL f5e50a24e8dd02e7902c9b8066ea3aa5613d9b68

The first line is for part 135 (763 and 776), the second for part 136 on top of it (777, parts 1 and 2). The FAIL is for part 135 as it was first given to me, with 784 and 787. It also covers the first part 136, `1a0baedc3ecd62cf1aeb078fffa75fbb6e0a5603`, which contains it. Both changes are out of the two parts that pass.

One new test of 777 must be corrected before the landing, or CI stays red: see "Rust tests".

# Review of parts 135 and 136

A Claude Opus reviewer wrote this, who wrote none of the code. Codex was not usable.

Range: `65fe84be4163d5112d4d11fe4dd6aff87707d094..ecf16449e2a199d865369a3551b942ad6ed484f2`, eight commits. `git patch-id` gives the same patches for all eight as in the first range, so a run on `f5e50a24e8` or `1a0baedc3e` counts for 763, 776 and 777. The product code of the base is equal to `8684fa843ad823df4afc5c1cf3c42d730a21178d`, which I ran as the base.

- 763: a key step finds the folders below a folder once. A folder where a test looked for a file costs no second key step.
- 776: a cut run gets 10 s to end, not 2 s, so its Vitest host stays. A stop keeps 2 s.
- 777: a new worktree orders its background by the times of the clone, and a cut run lists only its own files again.

Each build ran on up to three machines, which built it themselves. The hash is the start of the sha256 of `/proc/<daemon pid>/exe`.

| build | hashes |
| --- | --- |
| `8684fa843a`, the base | `fa4ce4490e795f8d`, `16cdcb7a3261afec` |
| `f5e50a24e8`, the first part 135 | `636017217d0bfb6f`, `79fb873823f59f8d` |
| `1a0baedc3e`, the first part 136 | `9eb8634c9ffccd80`, `ac234ebcc63113db` |
| `b31777a526`, part 135 | `1fd0c1b34080defb` |
| `ecf16449e2`, part 136 | `815c340009758e97`, `5e285bd535cabb13` |

The stable is 0.1.812.

## The two blockers of the first group

Both give a pass that plain Vitest and node:test do not give, where the base has no result.

| change | the test | what the user does | first group | base | stable |
| --- | --- | --- | --- | --- | --- |
| 787 | reads the text or size of `.git`, or `.git/HEAD` | changes that file | **old pass stays** (over 30 s) | no result | old pass stays |
| 787 | looks for `.git` upwards from `a/b` | `git init a/b`, `git clone . a/b`, `mkdir a/b/.git` | **old pass stays** | no result | old pass stays |
| 784 | `existsSync('tmp')`, then `existsSync('tmp/bad')` or `readFileSync('tmp/conf.json')`; `tmp` is ignored by git and stood before | the file appears | **old pass stays**, also after a stop and start | no result | old pass stays |

On `ecf16449e2` all these cases have no result again, as on the base. For the look upwards an outdated failure can stay after the folder is removed, the same as on the base.

When 784 comes back it should also cover three cases that were new with it: an old open folder that a test removes and makes again, `cpSync` into a folder after `mkdir -p`, and a `chmod` of the folder.

## 1. Passes and tests that read the same folders (763)

- 300 to 400 Vitest and node:test files read six folders in six ways: names, stats, files that are not there, deep walks, imports. Files and folders were added, removed and renamed, also deep, by a branch switch and while the daemon was stopped. Two series, 22 states, about 2,400 expected failures: every answer was equal to the runners, and every affected test ran again.
- Daemon CPU for the same series: 42.1 s with 763, 42.6 s on the base.
- Fixed cases, all right: a name that appears later, below an ignored folder, as a folder, below a file, by a branch switch, as an import. A file behind a link has no result, as on the base.
- Random edits on 32 tests, compared with a direct run after each round: no wrong and no old answer in four series on `ecf16449e2`. In some rounds no file had a result at rest. The base does the same with the same edits: see the first note.

## 2. Cut runs (776 and 777)

- 125 files wait in a new worktree, among them tests that end late, hang, block their process, ignore the signal or start a child. Edits, second edits, stops and a time limit of 15 s cut the run. Three series on the first part 136, four on `ecf16449e2`, one on `b31777a526`, one on the base: no lost result, all answers equal to the runners.
- An imported file that changes during the cut is told. A shared module that got a new import during the cut, whose file then fails for all 120 tests, was told for all of them.
- After `squeal stop` no process of Squeal, Vitest or node:test stays. A child that a Vitest test starts itself (`sleep 300`, or one that ignores the signal) stays, the same on the base.

**Time from the edit to its failure, sent one second after a long test began in the background run:**

| the long tests, 9 of 125 | base | `b31777a526` | `ecf16449e2` |
| --- | --- | --- | --- |
| wait 20 s, also in the clone | 1.8, 2.2, 2.5 s | not run | 2.3, 2.5, 2.5 s |
| block the process for 25 s | 2.9, 3.0, 2.8 s | 4.2, 3.9, 4.2 s | 4.2, 4.0, 4.3 s |

A blocked process costs about 1.3 s more, because the run now has the time to end. The host stays for it.

**A test that is long only in the new worktree can hold an edit.** The clone knows it as quick. Then it can get into the edit's own run of four, and the failure is told only when that run ends.

- With a wait of 20 s the edit was told after 20.9 to 22.2 s on `ecf16449e2`, after 21.1 to 22.0 s on the base and after 20.6 s on the stable. With a test that never ends it was not told within 90 s on any of them.
- Since 777 this comes more often, because the clone's times say "quick" for such a file, where the base knows no time. With an edit 2 to 4 s after the start and one hanging test it took about 16 s in most rounds (the time limit was 15 s), against 1 to 3 s on the base. In one earlier round the base had 30.9 s as well.
- I do not count it as a blocker: the stable chooses the same way, the answer comes, and with right times the edit is told in 2.5 s.

## 3. A new worktree in a clone with odd times (777)

Times changed in a copy of a used store: right, zero, below zero, 1000 times wrong, 1e300, infinite, mixed, without results, with deleted files. A text cannot be stored in that column.

- Vitest and node:test, 150 files: every file got its result in all cases, and an edit was told after 0.4 to 2.3 s.
- 500 files with an edit 6 s after the start: 1.9 s, 2.5 s on the base.
- Huge times make many small runs: 61 to 90 s for all files, against 26 to 38 s. Only a damaged store has such times.

## Rollback

The stable and `ecf16449e2` in turn on one store, six steps, with stops and kills while 15 results waited to be saved, two series: every answer equal to the runners, and the store is intact.

## Rust tests at `ecf16449e2`, Node 26.13.0 and 22.19.0

- Scheduler, the engine's library, listing and keying tests: all pass. The engine's tests for moved keys, scratch, kept walks, cancel, times, edit first and reverted inputs: 76 pass. Two for pytest could not run, because pytest was not installed.
- **One new test fails every time, on both Nodes:** `registration::warm::a_new_worktree_runs_in_the_order_of_the_other_ones_times` (`tests/registration/warm.rs:204`). The order is right (y, w, x). But the test compares the whole text of `runs.test_files`, and a stored run now also has `sets`. This is a fault of the test alone. It should compare only the paths. It needs `--ignored`, `--features dev-harness` and `SQUEAL_PEER_NODE`. The other five `warm` tests of that module pass.

## Notes

These are older than this range, on the base and mostly on the stable. Each could be a row of its own.

- **An empty `.git` folder below a tracked folder stops all results of the worktree** in the Rust betas. After `mkdir a/.git` an edit in another folder was not told within 25 s, and in a random series nothing came for 14 minutes. When the folder is removed, all is right after 0.4 s. The same on the base and on `ecf16449e2`. The stable goes on with all other files, and only the tests below `a/` keep their old pass. A real repository made with `git init` or `git clone` does not do this.
- A fixture folder copied with `fs.cpSync`: a new file in the source folder is not noticed.
- A file that appears in an ignored folder made with `mkdir -p`, when the test does not ask for the folder itself: the old pass stays.
- A test that asks only for `a/b/.git` keeps its pass when that folder appears.
- A test that depends on the size of `.git` by a stat alone is accepted as a known limit, equal to the stable.

## Not tested

- Jest, pytest, other systems than Linux, coverage together with cut runs.
- No full suite, and I read no CI result.
- The time to the failure with 20 s waits was not measured on `b31777a526` with right times. Its cut is the same code as in `ecf16449e2`.
