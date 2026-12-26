# Row 890: what the daemon holds with many worktrees

Measured on 2026-12-26 on a boat.dev sandbox (8 vCPU, 16 GB), with copies of
this repository, 2,924 test files each, and an allocator that writes a heap
profile. "Before" is f90f3bee80: rows 784-b and 891 without this row.

## Live memory of one daemon, in MB

"In use": one worktree started after the other, read 75 s after the last one.
"At rest": four started at once, then five minutes without work. One of them
rests fully by then, three still have waiting tests.

| | 1 in use | 4 in use | 6 in use | 4 at rest |
|---|---:|---:|---:|---:|
| Before | 942 | 3,303 | 5,709 | 3,570 |
| Cut 1: test files share the runner's import lists | 399 | 1,131 | 1,835 | 1,422 |
| Cut 2: the keys share the row of each module | 353 | 907 | 1,501 | 1,140 |

The highest resident memory and swap in the same runs: 6.0 GB before, 2.7 GB
with cut 1 and 2.4 GB with cut 2 for six worktrees; 3.9, 1.6 and 1.3 GB for four
started at once.

By the code that made it, with six worktrees:

| | Before | Cut 1 | Cut 2 |
|---|---:|---:|---:|
| Import lists from the runner | 3,364 | 152 | 161 |
| Import lists in the keys | 583 | 414 | 53 |
| Lists packed for the store | 516 | 415 | 417 |
| Paths and hashes that each test read, in the keys | 486 | 407 | 405 |
| Code analysis | 195 | 142 | 148 |
| File lists, runs, scheduler | 149 | 141 | 144 |
| Keys, other | 131 | 109 | 114 |
| Test history and news | 284 | 53 | 57 |

A row that no cut touches moves with the moment of the profile.

## Time

Median in seconds until the first result (all rounds in brackets), the same
machine, versions in turn:

| | Before | Cut 1 | Cut 1 and 2 |
|---|---|---|---|
| Edit of one source file | 2.6 (1.9 to 3.5) | 2.1 (1.9 to 2.5) | 2.1 (1.9 to 2.7) |
| Edit of a widely imported file | 2.6 (1.5 to 2.7) | 1.8 (1.5 to 2.6) | 1.8 (1.7 to 2.3) |
| First edit after a start | 18.7 (16.7 to 22.6) | 17.6 (15.5 to 19.7) | 17.3 (15.0 to 21.1) |
| New worktree, until every file has its key | 91 (76 to 97) | | 61 (60 to 94) |
| First edit after a rest, one source file | 27.8 (25.7 to 37.0) | | 29.1 (22.4 to 35.9) |
| First edit after a rest, widely imported file | 69 (58 to 74) | | 53 (52 to 69) |

Four or five rounds for the first three lines and three for the others, but nine
for the narrow edit after a rest: its mean is 29.2 before and 28.0 after, with
the same CPU time, so there is no difference. In an
earlier trial of cut 1, one of three edits gave every file a new key and took
12.8 s. The reason is not known. The code before had one narrow edit of 8 s,
and neither came back in later rounds.

A rest costs much with either version: 2 s become 25 to 70 s. That is row
032-957.

No key changes: the keys come from the same names, in the same order, and the
packed lists for the store have the same bytes.

## What is left, not built

- The lists packed for the store, 70 to 80 MB for each worktree, also at rest.
  The daemon could drop them once the store has them and keep the hash, or share
  equal ones between worktrees. Risk: middle. The store writer must be able to
  make them again after a failed write.
- What each test read, about 70 MB for each worktree, also at rest. 30 MB of it
  are pointers to the hash of each path in the key memo (`keying/reads/memo.rs`,
  `Saved.hashes`), 16 bytes each. A number from a table of hashes takes 4.
  Risk: low.
- Not measured: the Node processes of the runners. They are outside the daemon.
