# beta.264 measured against beta.263 and stable 0.1.812

Follow-up of row 032-1285, measured on 2026-12-31. Not reviewed.

For the same test runs beta.264 executes 10 to 15 % fewer instructions than beta.263, in all three rounds. Against stable the result is not settled: 17 % and 12 % more in two rounds, 5 % fewer in the third, and stable did less test work. Where the rest of the daemon's time goes is in [busy-against-stable.md](busy-against-stable.md).

## How it was measured

- Private computers with 8 cores. Three rounds, numbered 8 to 10, each on one computer with the three versions one after the other. The order changed: 264/263/stable, 263/stable/264, stable/264/263. Rounds 9 and 10 ran on the same computer.
- 4 worktrees of this repository. In each, the same 17 test files are edited, and 18 test files run: these and `test/version-sensitive.test.ts`, which was not edited. `observe.test.ts` is one of them.
- An arm lasts at least 7 minutes, until all 72 test files (18 in each of the 4 worktrees) ran and nothing ended for a minute. That was 7 to 9 minutes.
- beta.263 is the published package, stable is the content of its tag. beta.264 is a build of the merged commit 2c255d6a72 with the release settings, not the published package.
- Before each arm `git status` ran once in every worktree. Without it Git reads a random share of the files again at every look: up to 40 seconds in one arm, by chance.
- Processor instructions are counted for the daemon's threads, each Git call and each hook. No arm was profiled.
- Simulated: the remote machine that runs the tests is the same computer. Its processor time has a column of its own and is in no total.

## Instructions, three rounds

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

- beta.264 against beta.263: 11 %, 10 % and 15 % fewer.
- The saving is in the daemon's kernel part (36 %, 27 %, 27 %) and in Git (21 %, 23 %, 25 %). The daemon's user part is the same in rounds 8 and 9 and 8 % lower in round 10.
- beta.264 against stable: 17 % more, 12 % more, 5 % fewer.
- Stable's higher Git part in round 10 is one call. A few of its `git check-ignore` calls cost 63 billion instructions each. It made four in round 9 and five in round 10.

## Processor seconds, quiet arms only

**These seconds are too low for the betas; do not use them against stable.** They sum the living threads every 2 s and miss threads that end in between. Estimated: 6 to 22 % of the daemon for both betas, for stable probably nothing. A round with the time of the whole process follows. The instructions above are complete: ended threads are in them.

Processor time taken by other customers of the same machine (steal) makes seconds useless above a few percent: stable needed 223 seconds in round 8 and 81 in round 9 for the same instructions. So only arms of rounds 9 and 10 with steal below 3 % are here.

| Round | Version | Daemon | Children | Hooks | All | Remote machine | Steal |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 9 | beta.264 | 77.0 | 21.2 | 1.3 | 99.5 | 904 | 1.1 % |
| 9 | beta.263 | 101.2 | 28.9 | 1.4 | 131.5 | 837 | 1.3 % |
| 9 | stable | 40.2 | 25.5 | 14.8 | 80.5 | 648 | 0.3 % |
| 10 | beta.264 | 81.8 | 23.4 | 1.6 | 106.8 | 1049 | 2.7 % |
| 10 | beta.263 | 99.8 | 30.0 | 1.0 | 130.8 | 866 | 0.8 % |

- beta.264 against beta.263, two rounds: 24 % and 18 % less.
- beta.264 against stable, **one round only**: 24 % more. The separate measurement in [busy-against-stable.md](busy-against-stable.md) has 25 % and 35 % more, on GitHub runners without steal.
- The remote machine's time is the test runners and Squeal's helper there. It moves with steal and with the speed of the computer, so it shows no difference between the two betas.

## Work done in each arm

| Count | beta.264 | beta.263 | stable |
| --- | --- | --- | --- |
| Test runs | 16 | 16 | 8 |
| Finished test files | 96 | 96 | 76 |
| Different test files | 72 | 72 | 72 |
| Whole looks at the tree, rounds 8, 9, 10 | 103, 94, 93 | 103, 96, 95 | not comparable |
| `git ls-files` for untracked files, rounds 8, 9, 10 | 90, 88, 83 | 160, 160, 160 | not comparable |

The counts of runs and files are the same in all three rounds.

## Limits

- The comparison with stable is for the same edits, not for the same test work: the betas finished 96 files, stable 76.
- That seconds fall more than instructions fits fewer short wake-ups in beta.264. This was not tested.
- Row 1285 and the other changes of beta.264 were measured together. Pairs of builds with and without row 1285 alone exist, but they were made without the `git status` step.
- One project, one kind of edit, one evening. macOS was not measured.
- Rounds 1, 2, 5 and 6 are not used: too much steal, unequal work or Git's chance. Round 4 was broken off for a fault in the hook counter, rounds 3 and 7 were never started.
