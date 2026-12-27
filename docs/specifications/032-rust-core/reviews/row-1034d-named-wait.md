PASS 5346e718efe7bd0d9c4ece549719b66daad1bddf

# Second look: row 032-1034, the repair of the named wait

Commit `5346e718ef` on `d84bf9714d`, which failed with B1 (`row-1034.md`). Blockers only. **B1 is gone, and no new blocker was found.** The reviewer is the same model family as the author.

All runs on GitHub's free runners, real daemon, release builds, the same seeds on every tree: base `9c9420acff`, `d84bf9714d` and the repair (run 52074084911). One runner per project, coverage off except where it is said.

## 1. The probe that failed, unchanged, on three trees

One `squeal status --wait 120000 <file>` after another during a first pass. "Answered" means while the pass still ran; "longest" is the time from the end of the named file's own last run to the answer.

| Files, passes | | Base | `d84bf9714d` | Repair |
|---|---|---|---|---|
| node:test 200, 2 | answered / longest | 18 of 20 / 3.1 s | 8 of 10 / 6.1 s | 22 of 24 / 0.6 s |
| node:test 800, 3 | answered / longest | 47 of 49 / 25.0 s | 6 of 9 / 60.0 s | 87 of 88 / 2.2 s |
| node:test 1600, 2 | answered / longest | 11 of 11 / 61.8 s | 3 of 5 / 115.4 s | 56 of 57 / 3.5 s |
| Jest 800, 2 | answered / longest | 6 of 8 / 32.6 s | 5 of 7 / 29.5 s | 40 of 42 / 1.0 s |
| Jest 1600, 1 | answered / longest | 5 of 5 / 44.5 s | 11 of 12 / 39.6 s | 30 of 30 / 3.6 s |

- No wait of the repair ended without a verdict; `d84bf9714d` had one.
- The whole pass of 800 node:test files with these waits: base 131 to 169 s, `d84bf9714d` 58 to 76 s, repair 64 to 83 s.
- `squeal run tests <file> --wait`: 30 of 30 in both, longest 1.1 s in the repair and 2.8 s in the base.

## 2. No, one or three waits at once during a first pass

Two passes per cell; seconds of the whole pass, and the longest wait from the command to its answer.

| | Base | `d84bf9714d` | Repair |
|---|---|---|---|
| node:test 800, no wait | 111, 181 | 65, 68 | 66, 72 |
| one at a time | 96, 184 / 43.7 | 65, 71 / 35.8 | 74, 83 / 9.2 |
| three at a time | 107, 129 / 34.2 | 69, 78 / 48.4 | 82, 96 / 17.3 |
| three, each for 40 files | 85, 84 / 16.5 | 81, 91 / 17.2 | 69, 78 / 17.5 |
| Jest 400, no wait | 20, 25 | 17, 20 | 17, 19 |
| one at a time | 19, 30 / 11.6 | 17, 21 / 15.7 | 17, 23 / 6.2 |
| three at a time | 20, 33 / 30.9 | 17, 21 / 22.7 | 19, 25 / 12.1 |
| three, each for 40 files | 56, 58 / 21.9 | 57, 71 / 24.3 | 18, 30 / 18.8 |

Every verdict was right. The author's longest answer, 3.8 s, is not what I measured: a file far back in the queue can wait 10 to 22 s for its own run to start. The base has the same, up to 33 s. Waits cost some of the gain of the first pass (three at a time: 82 and 96 s, not 69 and 78 s), but the pass stays faster than the base.

## 3. An edit beside waits for all files

400 files. During the pass one good file at a time is broken; the time from the edit until its failure is stored as current. No wait, one or three for every file, and three that are killed again and again. Up to 20 edits a cell for node:test and 10 for Jest.

| Longest | Base | `d84bf9714d` | Repair |
|---|---|---|---|
| Same worktree, node:test | 34.3 s | 1.7 s | 1.4 s |
| Same worktree, Jest | 66.8 s | 50.6 s | 1.7 s |
| Second worktree, node:test | 1.0 s | 0.9 s | 1.0 s |
| Second worktree, Jest | 1.1 s | 1.1 s | 1.1 s |

- An edit does not starve behind a broad wait. The four edits of the base that took 33 to 67 s and the one of `d84bf9714d` are gone. Apart from those, all three are alike: the middle is 0.4 to 1.2 s.
- After waits that ended or were killed, an edit in the quiet project took 0.9 s at most. No slot or hold stayed behind.
- The waits themselves ended at most 1.3 s after the pass, with exit 1, as the pass had failures.

## 4. The relaxed guard: no wrong answer

Every single answer against the state of its own moment, with node:test, Jest, pytest and Vitest: waits, looks and `run tests` for files whose run has just ended green or red, that were broken while held, broken and repaired again, or still queued; waits killed after 0.02 to 0.6 s; a stop and start in the pass; the project's counts and the hooks meanwhile; then the same keys with other results (`run --all --force`).

| | Base | Repair |
|---|---|---|
| Passes that ended | 18 | 17 |
| Questions for one file, killed waits among them | 2585 / 326 | 3362 / 426 |
| Reads of the project's counts and messages in hooks | 17676 | 13465 |
| Answers that were wrong | 0 | 0 |

Two more passes of the base and three of the repair did not come to rest; see section 5.

- Edits through whole passes (6 per version, coverage off), `squeal stop` (4), branch switch there and back (4) and `kill -9` (2): no result that differs from the plain runner in either version, no process and no temporary file left.
- A failure in a hook, node:test, 18 per version: middle 0.8 s in both, longest 1.7 s in the base and 1.1 s in the repair.
- In the code: a run that failed, crashed, was cut or has begun its judgement keeps the guard (`judges`, `all_wait`); only passes are held, and their files stay "running" in every view.

## 5. A file that stays "queued" for good is row 032-1041, not this change

One node:test pass of the repair, with a stop and start in it, kept a file queued with its failure stored. So I counted it, with a stop and start in every pass (runs 52078964789 and 52079028726).

| Passes with such a file | Base | `d84bf9714d` | Repair | Repair with `72a727f32c` (032-1041) |
|---|---|---|---|---|
| node:test | 8 of 64 | 4 of 32 | 7 of 32 | 0 of 32 |
| pytest | 4 of 20 | not run | 5 of 20 | 0 of 20 |
| Jest | 0 of 8 | 0 of 8 | 0 of 8 | not run |

The repair has it about as often as the base (12 of 52 against 12 of 84, p about 0.25), and its cause, a debt of the engine before the stop, lies outside this change. With both repairs together it did not appear, and 11,320 questions had no wrong answer. **That is the tree to release: `5346e718ef` without `72a727f32c` leaves such a file about as often as today.**

## The new tests

Each part was taken out of a copy, and the new tests ran twice (run 52075803468). All pass on the repair.

| Taken out | Red |
|---|---|
| The count of only the runs that are judged (the fault B1) | `a_file_whose_run_is_held_has_no_result_not_even_the_one_of_before` 2 of 2, `a_wait_for_one_file_answers_while_the_others_still_run` 1 of 2 |
| The guard as a whole | `what_is_published_stands_beside_runs_that_wait` 2 of 2 |
| The last file of a wait ends the hold | `nothing_that_somebody_waits_for_waits_for_other_runs` 2 of 2, `a_file_whose_run_is_held…` 2 of 2 |
| No more ended runs than slots while somebody asks | `while_somebody_asks_the_runs_that_ended_go_before_new_ones` 2 of 2 |
| The slots for a broad wait | `many_named_files_go_first_and_in_the_slots`, `few_named_files_run_like_an_edit` 2 of 2 |

So there is a test that shows a wrong version of the scheduler's part. The author's full Rust checks on this commit are green (run 52072235398).

## Not tested

Several runners in one project (row 032-1038), remote and container runs, macOS, Node 22 in my probes, a real project, more than 1,600 files, and the used store of an older version.
