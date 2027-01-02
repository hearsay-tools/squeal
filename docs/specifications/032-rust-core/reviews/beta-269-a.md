# Combined review of beta.269, part a: daemon, waits, restarts

**In progress.** No blocker so far. Part a of two, by Claude Opus 5.6 on Claude code.
Source `1b24ba4f09f25216b9cbd382683503026ec7760a`, base `1d12f53e0c415cae38bbedbb648e54ade37375d2`
(source of beta.268). Import lists that lead elsewhere after a restart (1413 A) and left folders
with random names (1424) are in repair from other reviews and are left out here, as agreed.

## Runs so far

Release builds of both sources, stamped 268 and 269, and of the base stamped 267 as the older
program (53277739200, Linux and macOS). Scenes on `probe/review-269-a-s*`, `probe/scene.mjs`,
`hooks.mjs`, `remote.mjs`, `import.mjs`: a private home, a real `pnpm install`, Vitest 5.0.3, real
commands, both programs by turns on one machine. Six waits at once right after `squeal start` (test,
source, folder, two names, the new source, no name), then `run --all`, status and Vitest by hand.

53280435649, Node 26.13. "No answer" is exit 3. Each row is a count of scenes.

| Job | Base right | Head right | Wrong on the head |
| --- | ---: | ---: | --- |
| Restart, update, kill: 6 kinds of change, 45 scenes | 32 | 36 | 0 wrong passes, 9 without an answer |
| Crossed with a second worktree, a setup edit, many waits: 38 | 24 | 32 | 0 wrong passes; 6 scenes of the probe broken |
| Sleeping remote: 48 | 48 | 47 | 1 without an answer |
| Hooks in the first 11 s after a start: 21 | 20 | 18 | 2 Stop hooks at 1,802 and 1,803 ms |
| macOS, a mix: 32 | 26 | 27 | 0 wrong passes, 4 without an answer, 1 Stop hook at 1,806 ms |

- Where something outside the tree leads an import, the base gave a wrong pass in every scene that
  had a failure to find, and the head in none. That is 1425 at work. The price is 2 to 13 s in a project
  whose own resolver takes 2.5 s for an import.
- Time without those scenes: 737 waits in 133 pairs. Median difference 0 ms. The head was more than
  0.5 s later in 23 and earlier in 29. Six waits race for the first answer. The last answer of a pair:
  median -1 ms, at most +862 ms (one macOS scene).

53283129170, the same scenes wider.

| Job | Scenes | Base right | Head right | Wrong on the head |
| --- | ---: | ---: | ---: | --- |
| Remote beside a branch switch (20), hooks with a slow resolver (8), CI results that arrive while lists are open (12) | 40 | 35 | 35 | 5 Stop hooks at 1,803 to 1,804 ms (base 2) |
| Two worktrees after an update, kill within 1.7 s of a start, worktree made again or moved, setup edit | 46 | 46 | 46 | none |
| Vitest 4.1.10 | 54 | 43 | 49 | 0 wrong passes, 5 without an answer |
| Node 22.19.0, Vitest 5.0.3 | 54 | 44 | 49 | 0 wrong passes, 5 without an answer |
| Vitest 3.2.4 | 14 | 0 | 0 | both programs refuse: `vitest.standalone is not a function` |
| macOS | 29 | 26 | 25 | 3 without an answer (base 1), 1 Stop hook at 1,810 ms (base 1 at 1,811) |

- CI results that arrive while lists are open (1427 with 1425): right on the head in all 18 scenes. The
  base gave a wrong pass in every one of those where the import had moved to a failing file.
- The sleeping remote: 32 of 32 right on both programs, so the one scene without an answer in the
  first run did not come back in 12 repeats of its kind.
- Of the 10 scenes without an answer on Vitest 4 and Node 22.19, 6 are the same on the base (a
  changed setup file with two names) and 4 are `route` after an update, where the base gives a
  wrong verdict instead.
- Time without the slow resolver: 1,036 waits in 180 pairs. Median difference 0 ms, head more than
  0.5 s later in 21 and earlier in 71; last answer of a pair: median -1 ms, at most +1,009 ms.

## Open

Being repeated in 53286131947: how often the Stop hook reaches its limit on each program, the same in a
project of 600 test files right after an update, and the macOS waits without an answer in a moved
worktree.
