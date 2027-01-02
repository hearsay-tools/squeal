# Full review of beta.262: the combined code

Source `4eccfab74afef09f0bbd77156d1f6df4139128c4`, base `e6b193722ba68d9a1725c12d48eca93bfcf4ff0f` (the source of
beta.261). Reviewer: Claude Opus, the same model family as the authors, because the first reviewer was stopped by its
provider's content filter.

Verdict: **PASS** `4eccfab74afef09f0bbd77156d1f6df4139128c4`. No blocker, three findings to fix after the beta, two
notes. No wrong pass that beta.261 does not have, and no lost failure, in any run on the reviewed source.

## Findings

**F1. Proven, should fix before stable, new here: after a wait while the machine is lost, no later wait asks again.**
Rule 4 of `tasks/032-1263.md` says that a named `squeal status --wait` asks the machine at once. That holds only for
the first wait. Pool with `whenLost: "local"` (the default), a test that reads `.git/config`:

1. The connection is lost, an edit follows. The test runs here, and nothing is saved. Right.
2. `squeal status --wait 8000 <file>` while the machine is lost: exit 3 after 1.1 s. Right.
3. The machine is back. Each further `squeal status --wait 20000 <file>` ends after 0.03 s with exit 3,
   `not-current`, without a connection. The same 35 s later. An edit inside the pause after the last failed try
   changes nothing either.

Shown twice (runs 52960914150 `back asked candidate`, 52961470144 `back retry candidate`) and once in 52960004510
`machine lost`. Without step 2 the first wait gets the verdict of the machine in 0.65 s (`back plain candidate`), which
is the case that the row's review had. Cause: `squeal-cli/src/status_wait/one_run.rs:199-203` bars a second request at
a key whose last request stored no result, and a run with `Decision::Seen` never stores one. So `Engine::request` with
its `reach_now` is not reached; the engine test calls that directly (`git_places.rs`, "As a named `status --wait` or
`run` asks"). Fix: a request that ended with `Seen` bars nobody, or a barred wait still calls `reach_now`; the test goes
through the command.

Why it does not block: the answer is exit 3 and never a pass, the text names `squeal retry <file>`, and that gave the
verdict (exit 0). It needs a lost machine, a test that reads the Git settings, and a wait in that time. beta.261 saves
the result of the run here when both sides have the same settings; when they differ, such a test has no verdict there
at all, also with a healthy machine and with the same early end of the second wait.

**F2. Proven, should fix, cost: in a project with more than 200 test files a new test file still writes every row.**
See step 6. `Registration::whole_listing` is 200 (`squeal-engine/src/assembly/mod.rs:179`). Above it a new source file
that may be a test gets a first part of the listing (`first/needed.rs:16-26`), and `Inventory::replace_tracked` writes the
withdrawal into all rows for a first part (`squeal-daemon/src/inventory/mod.rs:82-84`). The row was asked for large
projects, so its gain is missing there for new tests. Not higher than on beta.261. Correct the notes of the beta if
they promise it for every new file.

**F3. Proven, wording:** the JSON word for the file in F1 is `not-current`, "its saved result is of other inputs". It
does not say that a run here was not saved because the machine has the last word. The row's review has the same note.

**N1. Not new, by design (spec 026 D13.1): a changed `remote.setup` script counts from the next connection.** While the
machine is connected, a test that the new script would break keeps its pass, and an edit runs it there on the old
setup. The same on beta.261 (run 52961665582). This source is better: after a restart it told the failure, beta.261
still showed the pass. With a sleeping machine the change ends the pass at once. "What stays" in `032-1263.md` names
only a change by hand; add the script.

**N2. Not new:** see the killed older daemon under 5b.

## Invariants, read from the code first

1. While `dev.withdrawn.<worktree>` stands, no reader sees a key or a `current` state of that worktree. Every reader
   goes through the two views; the bare table names are views, `main.` names the rows. The row ends only with a whole
   listing of that worktree, or with `settle`, which puts the withdrawal into the rows first.
2. A regular look is left out only when nothing waits, the watcher tells of everything, and the index, `HEAD`,
   `info/exclude`, `config`, the listed ignored folders, the packages and the environment are as before the last look.
   Every look that somebody asks for, that finds something or that fails sets the pause back to 30 s (`observe_files`).
3. `look_failed` is set by each comparison that fails, and ends only with one that finds nothing or whose news is taken
   in. After a failure the engine tries again after 1 s, growing to 30 s, not after the long pause.
4. A named status beside a run that has ended uses what is published only after it is compared with the disk
   (`try_confirm`), and the files of that run count as running (`counts.ended`).
5. The key of a test that reads `.git/config` has the settings of the side where it runs. A run on the other side is
   told and never saved (`runs_there_only`, `Decision::Seen`).

## Runs

### 1. Random test, raw logs read

| Run | Source | Seeds | Steps | Results compared | Found |
| --- | --- | --- | --- | --- | --- |
| 52954393613, stock, all kinds of steps | `76511b176f`, with the part that is now out | 16 | 576 | 30,019 | 0 |
| 52954552025, orders and catch-up, a session of the other worktree with prompt and Stop before each step | the same | 16 | 352 | 13,851 | 0 |
| 52956435344, 4 seeds orders and 4 catch-up | the reviewed source | 8 | 128 | 5,887 | 0 |
| 52957572828, 4 seeds orders, 8 catch-up, 4 of those on the stand-in machine | the reviewed source | 12 | 240 | 10,460 | 0 |

So the reviewed source itself has 20 seeds: 8 of orders and 12 of catch-up. In the last run: 38 new or deleted files,
22 commits, 20 branch switches, 31 restarts, 14 imports, 18 catch-ups, 240 sessions of the other worktree.

Those two sources differ from the reviewed one in 26 files below `rust/`, all of the part of 1264 that was taken out.

### 2. Build and source checks, run 52957046770

Release build of the bundle from the reviewed source, `pnpm run lint`, `typecheck` and `build`: passed, and the tree
was clean after them.

### 2. A worktree at rest, two worktrees of one clone (run 52960004510, `rest *`)

Rest of 110 s first, 100 s between the steps. The regular looks came after 30 s and then 60 s, the next one was due
after 120 s.

| What happens at rest, without a request | Noticed after |
| --- | --- |
| ordinary edit | 0.3 s |
| new failing test file | 0.3 s |
| edit and commit in the other worktree | 0.4 s there; the first worktree kept its results, also by name |
| the first worktree moves to that commit | 0.4 s |
| `.git/config` changed so that its reader fails | 20 s; asked by name at once: `pending`, exit 3; `--wait`: fail after 0.45 s |
| Git begins to fail | about 9 s; tries again after 1, 2, 4, 8, 16 s |
| Git works again after 70 s | next look after 1.4 s, status and named files right again without a request |
| Git fails together with an edit, for 40 s | plain status, two named files, `failures`, `checks`, `code`: exit 3 each. After it works again the edit was noticed after 28.5 s, the failing test told |

The mark "failed" went away by itself in both cases. One line of `rest gitfail-edit` is a mistake of the probe: it
asked `squeal why a`, which names no test.

### 3. A new file, the withdrawal by one row, and `waitsFor` (run 52959121140, `mark machine` and `mark local`: clean)

15 test files, one of which lists a folder. A new file in that folder makes that test fail. Four cases, each there and
back: nothing in between; a CI import with 28 results of the old state while the mark stands; SIGKILL and restart; both.
On the machine arm the stand-in machine sleeps first and needs 4 s to answer.

- Asked by name without a pause, before and after the import, without a daemon and after the restart: never the old
  pass. The store under the mark says nothing either.
- `unsynced` always came with `waitsFor.what` = `listing`. It ended with the listing in every case. `--wait` had the
  right verdict after 3.2 to 6.6 s with the machine asleep.
- The import put 0 results behind the mark.
- Only the new file and the folder test ran. After SIGKILL and import the old results were found again by key.
- An older run (52957917426) ended early here with a mistake of the probe; its first two cases say the same.

### 4. The Git settings of each side with a machine that sleeps or is lost

The stand-in machine has the branch and commit of the worktree in a repository of its own, and its setup script writes
a setting. Three tests: one reads `.git/config` there, one reads it here (`alwaysLocal`), one looks at nothing.

Asleep, each question by name first without and then with `--wait` (run 52960004510, `machine asleep`):

| Change while it sleeps | Without `--wait` | `--wait` | Ran |
| --- | --- | --- | --- |
| none | pass | pass | nothing |
| our `.git/config` | 3, waits for the listing | right after 4.4 s | only the test here; undone: nothing |
| setup script | 3 | right after 4.5 s | only the test there |
| lockfile | 3 | right after 4.8 s | nothing |
| new test file | 3 | right after 2.8 s | only the new file |
| source file | 3 | right after 2.9 s | only the two that import it |

Two lines marked FAULT there are N1. A failing test runs twice for its confirmation; nothing else ran twice.

Lost (`machine lost`, `back *`): after an edit the test there is `stale`, exit 3, in 337 questions by name and in the
store; the others run here and are saved. With `whenLost: "not-run"` nothing runs, and after the pause of 30 s both ran
on the machine by themselves and were right. F1 is the exception. Earlier runs of these two jobs (52957917426,
52959121140) had no repository, or another branch, on the machine. Squeal refused rightly there; they prove nothing else.

### 5a. A store of beta.261, taken over and given back (run 52959121140, `takeover previous`: clean)

203 test files: 200 ordinary, one that reads `.git/config`, one that reads `.git/HEAD`, one stored failure.

| Step | Test files that ran | Result |
| --- | --- | --- |
| beta.261 at rest, stopped, this source started | 0 | all 203 current, the stored failure told with exit 1 |
| edit of one source | the 10 that import it | right |
| stopped 0.3 s after an edit, beta.261 started | the 10 of the edit | right, three asked by name are right |
| beta.261 stopped 0.3 s after two edits and a new failing file, this source started | 11 (one edit went back to known results) | right, no old pass in 36 questions by name |
| beta.261 killed 0.4 s after two edits, this source started | 10 | right, no old pass |
| this source stopped while the mark stands, beta.261 started | 1, the new file | the stop leaves no mark, all right |

A failing test runs twice, because a failure is confirmed. Both versions do that.

### 5b. A store of stable 0.1.812 (same run, `takestable candidate` and `takestable previous`: clean)

Both versions do the same. At rest all 203 files are `stale` after the takeover, nothing runs, and the stored failure
stands under "Earlier failures" as stale, asked by name exit 3. `squeal run --all` runs the 203 once. Back in stable
nothing ran again. The second takeover, 0.3 s after an edit and a new failing file: 11 files ran. No current state and no
word by name was wrong in any step.

The older daemon killed 0 to 0.8 s after an edit, ten times for each pair (run 52961129686): from beta.261 to this
source the four tests of the edit always had their result within 0.9 s. From stable, killed 0.2 to 0.3 s after the edit
while its run went on, they stay `stale` and wait for the next edit or request, 3 of 10 times on this source and 3 of 10
on beta.261. Never a wrong word.

### 6. Cost, rows written by the daemon, 200 ordinary test files (runs 52960004510 and 52961470144)

| Step | This source | beta.261 | Test file runs |
| --- | --- | --- | --- |
| first full run | 12,413 | 12,410 | 200 / 200 |
| ten edits, ten tests each | 3,313 | 3,313 | 100 / 100 |
| three new test files | 41, 3,251, 3,257 | 3,239, 3,249, 3,255 | 3 / 3 |
| two more | 3,263, 3,269 | 3,261, 3,267 | 2 / 2 |
| three new files that are no tests | 30, 14, 14 | 3,246, 3,230, 3,230 | 0 / 0 |

The second run gave the same numbers for the same steps. The change at the second new file is the limit of F2.

## What fits, so the next review need not look again

- The whole product difference was read against the five invariants; no way past the views found on Linux.
- The row reviews of 1256, 1264, 1267, 1220 and 1263 were read last. Nothing here speaks against them except F1.

## Not tested

- macOS, the Node floor, a real machine or a real SSH, pools with two machines, `idleSleepMinutes`.
- node:test, pytest and Jest beside these changes; the lint repair of row 1225 only by reading.
- Real hooks of an agent in the random test (prompt and Stop were sent by the test).
- `squeal why <file>` while Git fails; the other commands were asked.
- A pause of the full 5 minutes; the longest measured one was due after 120 s.
- The three cases for which the notes allow 5 minutes (written memory map, global ignore list, link to nowhere).
- An older command line of beta.261 used beside the new daemon while a withdrawal stands.
- CI of the source, fresh clone, used store and installer: not part of this review.

PASS `4eccfab74afef09f0bbd77156d1f6df4139128c4`
