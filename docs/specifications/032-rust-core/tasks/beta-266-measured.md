# beta.266 measured against beta.265 and stable 0.1.812

Follow-up of [beta-265-measured.md](beta-265-measured.md), measured on 2027-01-01. Not reviewed.

**One round only.** For the second round no quiet computer was found in two searches.

With four busy worktrees beta.266 takes 42.3 s of processor time, beta.265 43.2 s and stable 78.6 s. All three do the same test work. So beta.266 is 46 % below stable. Against beta.265 it needs 15 % fewer instructions, but the 2 % in seconds is too small to call a gain from one round.

## How it was measured

- As for beta.265: a private computer with 8 cores, the three versions one after the other, `git status` once in every worktree before each arm, no profiling. 4 worktrees of this repository, the same 16 test files edited in each, 17 run, at least 7 minutes. `observe.test.ts` is left out in every arm.
- The round has the number 16. Order: stable, beta.265, beta.266.
- beta.266 is the published package with its checksum verified.
- The other machine that runs the tests is simulated on the same computer. Its processor time is in no total. When a beta closes a connection to it, the kernel books that machine's work to the daemon's children in one step, here 199 to 237 s. These steps are left out.

## Test runs after the edits

The same in all three versions and every worktree: two runs, with 17 files and 1 file. Only `optimizer-off` runs twice. 72 files finish in all.

## Processor seconds

Steal is the processor time taken by neighbours on the same machine. It makes seconds too high.

| Version | Daemon | Git | Other children | Hooks | All | Steal | Worst minute |
| --- | --- | --- | --- | --- | --- | --- | --- |
| beta.266 | 34.2 | 7.3 | 0 | 1.0 | 42.3 | 0.5 % | 1.5 % |
| beta.265 | 34.6 | 7.7 | 0 | 0.9 | 43.2 | 0.1 % | 0.2 % |
| stable | 39.2 | 22.4 | 1.6 | 15.4 | 78.6 | 1.9 % | 5.0 % |

- Here the daemon alone is 13 % below stable's. In rounds 12 and 14 beta.265's daemon was above it, by 46 % and 18 %.
- Four `git check-ignore` calls make up 13.1 s of stable's time. Without them stable takes about 65.5 s, and beta.266 is 35 % below that. Whether calls of this size are usual in other projects is not known.

## Instructions

In billions. In brackets: user + kernel.

| Version | Daemon | Git | Hooks | All |
| --- | --- | --- | --- | --- |
| beta.266 | 143 (110 + 33) | 40 | 2.8 | 186 |
| beta.265 | 170 (129 + 41) | 45 | 2.8 | 217 |
| stable | 155 (132 + 23) | 292 | 70.4 | 517 |

- beta.266 against beta.265: 15 % fewer in all. The daemon's user part is 15 % lower.
- beta.265's daemon needs as many instructions in user code as in rounds 12 to 14 (129 to 130), so the work is the same and the two pages can be compared in instructions.

## Limits

- Seconds cannot be compared with the page of beta.265. For the same work this computer needed 43 to 46 % fewer seconds for beta.265 than in rounds 12 and 14, and 6 to 20 % fewer for stable than in rounds 12 to 14. So the distance to stable also depends on the computer: beta.265 was 9 % and 19 % below stable there and is 45 % below it here.
- All changes of beta.266 were measured together, so the share of one row is not known.
- 16 edits in each worktree, one project, one kind of edit, one night. A catch-up after a restart is another load and was not measured here. macOS was not measured.
