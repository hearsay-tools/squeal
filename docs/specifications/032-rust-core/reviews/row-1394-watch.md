# Review: a fast writer no longer overflows the watch's batch (032-1394, the small part)

**PASS** `8e9bcf1c19d65ed310f2ec36bb24e61fafc62443` against `bc6f11afbd`. 2 January 2027. Reviewer: Claude Opus 5.6, the same model as the author, as the usual reviewer was not available.

## What it claims, and what it does not

The watch keeps at most 4,096 different names for one batch. With more it reported a loss (`Capacity`), and a loss costs a look at everything. Now a batch with more than 3,072 names goes out at once. That holds. **It does not make a late result come sooner**, and nobody should say so in the notes of a beta.

## Can an early batch lose, double or reorder a name?

No fault found.

- A batch is a set of names to look at, without order and without "came" or "went". The engine looks at what is there now. So a rename or a delete and a create that two batches share are two looks at the present state.
- The early batch takes the way that the limit of 500 ms takes already. No new state comes with it.
- `.git` and `.gitignore` ask for a look at everything at the moment they come, before and after the change. A loss in the same read goes out with the same batch.
- One read brings at most 512 events, so 3,072 leaves room.
- My random test: 12 seeds, 60 rounds each, up to 1,500 creates, deletes and renames between two folders per round, `.gitignore` between them, batches taken at random times. Each changed name has to be told after its last change, or a look at everything has to follow. Clean: 151 early batches, 42 looks at everything. Without `hurry`: clean too, but 145 looks at everything.

## Does it end, and what does it cost?

Real daemon, debug build, a program makes 4,000 names a second for 30 s, edits beside it. Two rounds, both versions at the same time on the same machine:

| | base | this |
| --- | --- | --- |
| git lists the names: `Capacity` losses | 1,086 and 1,423 | 0 and 0 |
| early batches | none | 5 and 8 |
| processor seconds of the daemon | 23.5 and 23.6 | 22.8 and 24.9 |
| edits answered within 12 s | 0 of 2, 0 of 2 | 0 of 2, 0 of 2 |
| `run --all` after the end | 1.3 and 1.2 s | 0.8 and 0.8 s |
| git ignores the names, one test lists them: losses | none | none |
| processor seconds | 20.5 and 17.8 | 19.1 and 18.4 |
| edits answered | 5 of 5, 5 of 5 | 5 of 5, 6 of 6 |

One loss of another kind (`Dropped`: the system's own queue was full) came in each round with names that git lists, in both versions. That is known.

## The 2 of 8 against 0 of 8 on the EPYC 7763

The code gives no reason for it. That writer uses about ten different names, and the new lines do nothing before 3,072 wait. Both versions ran the same code there. The same holds for the lower processor time in that run.

## Tests

- `squeal-watch`: all 62 green (25, 5, 9, 21, 2; one of the 25 is mine).
- `names_that_one_batch_cannot_hold_go_out_in_several`: green; red without the call of `hurry` ("at 9 ms", a loss).
- `moving_folder` in `squeal-engine`: both green. My first run was red only because my worktree had no `node_modules`. The change there only makes the test's writer slower (250 instead of 100 microseconds).

## Not tested

macOS; a release build; Node 22 (no JavaScript is touched). CI of this commit: not read.
