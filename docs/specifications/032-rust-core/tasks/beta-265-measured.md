# beta.265 measured against beta.264 and stable 0.1.812

Follow-up of [beta-264-measured.md](beta-264-measured.md), measured on 2027-01-01. Not reviewed.

After the same edits beta.265 makes exactly as many test runs as stable, in all three rounds. beta.264 ran two files a second time. For this equal test work beta.265 takes 9 % and 19 % less processor time than stable in the two rounds that were quiet enough. Its daemon alone still takes more than stable's.

The scene leaves out `observe.test.ts`, and that changes more than beta.265 does: beta.264 is 11 % below stable here, and was 42 to 50 % above it with that file.

## How it was measured

- As for beta.264: private computers with 8 cores, each round on one computer with the three versions one after the other, and `git status` once in every worktree before each arm. No arm was profiled.
- Three rounds, numbered 12 to 14, each on another computer. Order: stable/265/264, 264/265/stable, 265/stable/264. Round 14 was added because neighbours on the same machine disturbed two arms.
- beta.265 and beta.264 are the published packages with their checksums verified. Stable is the content of its tag.
- 4 worktrees of this repository. In each, the same 16 test files are edited and 17 run: these and `test/version-sensitive.test.ts`.
- `observe.test.ts` is left out in every arm. Its old version in the measured project commit sets its temporary folder inside the project, where Vitest makes new random folders in each run. It alone caused two more runs in each worktree. It is repaired since. A project with such a test still gets the repeated runs (row 032-1329).
- An arm lasts at least 7 minutes, until all files ran and nothing ended for a minute.
- The daemon's seconds are those of the whole process, from the kernel, ended threads included. Children are its ended child processes, almost all Git.
- Simulated: the remote machine that runs the tests is the same computer. Its processor time is in no total. When a beta closes a connection to it, the kernel books that machine's work to the daemon's children in one step of 240 to 590 s. These steps are left out of Children. Stable had no such step. Its steps of 3 to 16 s at the end of the large runs are its own `git check-ignore` calls, each timed by itself.

## Test runs after the edits

The same in every round and every worktree.

| | beta.265 | beta.264 | stable |
| --- | --- | --- | --- |
| Runs in each worktree | 2 | 2 | 2 |
| Files in these runs | 17 and 1 | 17 and 3 | 17 and 1 |
| Files that ran twice | `optimizer-off` | `optimizer-off`, `handover`, `died` | `optimizer-off` |
| Finished files, 4 worktrees | 72 | 80 | 72 |

That `handover` and `died` run once is what row 032-1308 was for. Why `optimizer-off` runs twice in all three versions was not looked into.

## Processor seconds

Steal is the processor time taken by neighbours on the same machine. It makes seconds too high.

| Round | Version | Daemon | Children | Hooks | All | Steal | Worst minute |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 12 | beta.265 | 63.1 | 11.2 | 1.5 | 75.8 | 2.8 % | 9.1 % |
| 12 | stable | 43.3 | 24.5 | 15.8 | 83.7 | 0.8 % | 2.9 % |
| 13 | beta.264 | 70.3 | 13.1 | 1.5 | 84.9 | 2.3 % | 5.4 % |
| 13 | stable | 50.2 | 27.9 | 17.2 | 95.4 | 1.8 % | 5.9 % |
| 14 | beta.265 | 65.6 | 12.5 | 1.4 | 79.5 | 4.2 % | 10.3 % |
| 14 | beta.264 | 73.0 | 12.2 | 2.0 | 87.2 | 5.0 % | 9.3 % |
| 14 | stable | 55.5 | 24.6 | 17.8 | 97.9 | 1.5 % | 5.1 % |

Two arms are left out: beta.264 in round 12 (10.4 % steal) and beta.265 in round 13 (15.8 %).

- beta.265 against stable: 9 % less in round 12, 19 % less in round 14. In both rounds the beta's arm had more steal, which counts against it.
- beta.265 against beta.264: 9 % less, **one round only**.
- beta.264 against stable: 11 % less in rounds 13 and 14, although it finished 80 files and stable 72.
- The daemon alone takes 46 % more than stable's in round 12 and 18 % more in round 14. Git and hooks make up for it.

## Instructions

In billions. In brackets: user + kernel.

| Round | Version | Daemon | Git | Hooks | All |
| --- | --- | --- | --- | --- | --- |
| 12 | beta.265 | 174 (130 + 45) | 45 | 2.8 | 222 |
| 12 | beta.264, disturbed | 289 (220 + 69) | 55 | 2.9 | 347 |
| 12 | stable | 160 (137 + 23) | 292 | 69.3 | 521 |
| 13 | beta.265, disturbed | 202 (129 + 73) | 45 | 3.0 | 250 |
| 13 | beta.264 | 277 (226 + 51) | 58 | 2.8 | 337 |
| 13 | stable | 165 (141 + 25) | 292 | 70.0 | 528 |
| 14 | beta.265 | 177 (129 + 47) | 45 | 2.8 | 224 |
| 14 | beta.264 | 280 (223 + 57) | 56 | 2.8 | 339 |
| 14 | stable | 159 (135 + 24) | 292 | 70.7 | 521 |

- beta.265 against beta.264: 34 % fewer in round 14, the only round with both arms usable. The daemon's user part is 42 % lower there.
- beta.265 against stable: 57 % fewer in rounds 12 and 14. This is not saved time: in seconds it is 9 % and 19 %.
- The user part is the same in quiet and disturbed arms. The kernel part is not: 45 and 47 in the quiet arms of beta.265, 73 in the disturbed one. So totals of disturbed arms are too high.

## Limits

- This scene has 16 edits in each worktree. A catch-up after a restart, with five worktrees and 1,000 waiting files, is another load and is measured apart (rows 032-1331, 032-1332 and 032-1268). Nothing here says how beta.265 does there.
- Two usable pairs in seconds against stable, one against beta.264. The rounds differ by 10 points, so the size of the gain is not settled.
- All changes of beta.265 were measured together, so the share of one row is not known.
- One project, one kind of edit, one night. macOS was not measured.
- Another arm of stable, with `observe.test.ts`, was begun and thrown away with its computer (22 % steal).
