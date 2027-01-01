# beta.264 measured against beta.263 and stable 0.1.812

Follow-up of row 032-1285, measured on 2026-12-31. Not reviewed.

For the same test runs beta.264 executes 10 to 15 % fewer instructions than beta.263, in all three rounds with both. Against stable it executes 12 to 17 % more in three rounds and 5 % fewer in one, and stable did less test work. In processor seconds it takes about 40 to 50 % more than stable, from one corrected and one measured round. Where the rest of the daemon's time goes is in [busy-against-stable.md](busy-against-stable.md).

These edits include `observe.test.ts`, whose old version caused two of the beta's four runs in each worktree. Without it beta.264 is 11 % below stable in processor seconds: [beta-265-measured.md](beta-265-measured.md).

## How it was measured

- Private computers with 8 cores. Four rounds, numbered 8 to 11, each on one computer with the three versions one after the other. The order changed: 264/263/stable, 263/stable/264, stable/264/263, 264/stable/263. Rounds 9 and 10 ran on the same computer.
- Round 11 was added to repair the processor seconds. Its beta.263 arm lost 12 % of the time to other customers, and it finished 87 files instead of 96, so it is used only for the correction of the seconds. Squeal itself dropped one of its test runs, because a `git status` of its own took longer than 5 seconds (row 032-1321).
- 4 worktrees of this repository. In each, the same 17 test files are edited, and 18 test files run: these and `test/version-sensitive.test.ts`, which was not edited. `observe.test.ts` is one of them.
- An arm lasts at least 7 minutes, until all 72 test files (18 in each of the 4 worktrees) ran and nothing ended for a minute. That was 7 to 9 minutes.
- beta.263 is the published package, stable is the content of its tag. beta.264 is a build of the merged commit 2c255d6a72 with the release settings, not the published package.
- Before each arm `git status` ran once in every worktree. Without it Git reads a random share of the files again at every look: up to 40 seconds in one arm, by chance.
- Processor instructions are counted for the daemon's threads, each Git call and each hook. No arm was profiled.
- Simulated: the remote machine that runs the tests is the same computer. Its processor time is given separately and is in no total. When a beta closes a connection to it, the kernel books that machine's work to the daemon's children in one step of 240 to 590 s. These steps are left out of Children. Stable had no such step. Its steps of 3 to 16 s at the end of the large runs are its own Git calls, each timed by itself: in round 8 also `git status` and `git check-attr`, otherwise `git check-ignore`.

## Instructions, all rounds

In billions.

| Round | Version | Daemon (user + kernel) | Git | Hooks | All |
| --- | --- | --- | --- | --- | --- |
| 8 | beta.264 | 515 (418 + 97) | 111 | 3.4 | 630 |
| 8 | beta.263 | 564 (413 + 151) | 140 | 3.8 | 709 |
| 8 | stable | 162 (138 + 24) | 306 | 70.7 | 539 |
| 9 | beta.264 | 491 (402 + 88) | 104 | 2.8 | 597 |
| 9 | beta.263 | 526 (405 + 121) | 135 | 2.8 | 664 |
| 9 | stable | 157 (134 + 23) | 306 | 69.9 | 533 |
| 10 | beta.264 | 467 (379 + 88) | 101 | 2.8 | 571 |
| 10 | beta.263 | 532 (411 + 121) | 135 | 2.8 | 669 |
| 10 | stable | 160 (136 + 24) | 371 | 71.7 | 603 |
| 11 | beta.264 | 503 (406 + 97) | 107 | 3.1 | 612 |
| 11 | stable | 157 (134 + 23) | 306 | 71.6 | 534 |

- These counts are complete. A new thread inherits the counter, and the count of an ended thread stays. A program with 400 short threads gave exactly the expected number.
- The user part hardly depends on steal, but the kernel part rises with it. The beta.263 arm of round 8 had 5.2 % steal, so its 151 is too high and the saving in round 8 looks larger than it is. Rounds 9 and 10 were quiet.
- beta.264 against beta.263: 11 %, 10 % and 15 % fewer.
- The saving is in the daemon's kernel part (36 %, 27 %, 27 %) and in Git (21 %, 23 %, 25 %). The daemon's user part is the same in rounds 8 and 9 and 8 % lower in round 10.
- beta.264 against stable: 17 % more, 12 % more, 5 % fewer, 15 % more.
- Stable's higher Git part in round 10 is one call. A few of its `git check-ignore` calls cost 63 billion instructions each. It made four in rounds 9 and 11 and five in round 10.

## Processor seconds

Processor time taken by other customers of the same machine (steal) makes seconds useless above a few percent: stable needed 223 seconds in round 8 and 81 in round 9 for the same instructions.

**Correction.** Rounds 8 to 10 summed the daemon's living threads every 2 seconds. A thread that began and ended in between was missing. Round 11 reads the time of the whole process from the kernel, with the old sum beside it:

| Round 11 | Whole process | Old sum | Missing in the old sum | Steal |
| --- | --- | --- | --- | --- |
| beta.264 | 122.1 | 102.8 | 16 % | 3.4 % |
| stable | 55.6 | 55.7 | nothing | 0.9 % |
| beta.263 | 336.5 | 305.6 | 9 % | 12.1 % |

The share of beta.263 comes from a disturbed arm, so its share on a quiet computer is not known. The table below gives it as a range, from this 9 % to the 16 % of beta.264.

Seconds in rounds 9 and 10 with the daemon corrected by these shares, and round 11 as measured:

| Round | Version | Daemon | Children | Hooks | All | Steal | Daemon's time |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 9 | beta.264 | 91 | 21.2 | 1.3 | 114 | 1.1 % | corrected by 16 % |
| 9 | beta.263 | 111 to 120 | 28.9 | 1.4 | 142 to 151 | 1.3 % | corrected by 9 to 16 % |
| 9 | stable | 40.2 | 25.5 | 14.8 | 80.5 | 0.3 % | complete |
| 10 | beta.264 | 97 | 23.4 | 1.6 | 122 | 2.7 % | corrected by 16 % |
| 10 | beta.263 | 110 to 119 | 30.0 | 1.0 | 141 to 150 | 0.8 % | corrected by 9 to 16 % |
| 11 | beta.264 | 122.1 | 27.1 | 1.9 | 151.1 | 3.4 % | measured |
| 11 | stable | 55.6 | 25.8 | 19.5 | 100.9 | 0.9 % | measured |

- beta.264 against stable: about 42 % more in round 9 (corrected), 50 % more in round 11 (measured, but with more steal in the beta's arm, which makes it look worse).
- Per finished test file that is about 12 % more in round 9 and 19 % more in round 11, since the beta finished 96 files and stable 76.
- beta.264 against beta.263: 20 to 24 % less in round 9 and 13 to 18 % less in round 10. Both are corrected, none is measured directly.
- [busy-against-stable.md](busy-against-stable.md) has 25 % and 35 % more than stable, on GitHub runners without steal and with another method.
- The simulated remote machine used 840 to 1,090 seconds beside the betas in these arms and 650 to 830 beside stable. It moves with steal and with the speed of the computer, so it shows no difference between the two betas.

## Work done in each arm

| Count | beta.264 | beta.263 | stable |
| --- | --- | --- | --- |
| Test runs | 16 | 16 | 8 |
| Finished test files | 96 | 96 | 76 |
| Different test files | 72 | 72 | 72 |
| Whole looks at the tree, rounds 8, 9, 10, 11 | 103, 94, 93, 99 | 103, 96, 95, - | not comparable |
| `git ls-files` for untracked files, rounds 8, 9, 10, 11 | 90, 88, 83, 86 | 160, 160, 160, - | not comparable |

The counts of runs and files are the same in every arm that is compared.

## Limits

- The comparison with stable is for the same edits, not for the same test work: the betas finished 96 files, stable 76.
- That seconds fall more than instructions fits fewer short wake-ups in beta.264. This was not tested.
- Row 1285 and the other changes of beta.264 were measured together. Pairs of builds with and without row 1285 alone exist, but they were made without the `git status` step.
- One project, one kind of edit, one evening. macOS was not measured.
- Rounds 1, 2, 5 and 6 are not used: too much steal, unequal work or Git's chance. Round 4 was broken off for a fault in the hook counter, rounds 3 and 7 were never started.
