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

## Open

Being repeated in 53283129170: the Stop hook at its limit while lists are open, and the folder wait beside
a remote without an answer.
