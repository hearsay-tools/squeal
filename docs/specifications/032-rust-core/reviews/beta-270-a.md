# Combined review of beta.270, part a

**PASS `729cc79e51b7cea784c986216f68b5ac790f1ea0`. No blocker, six notes.**

By Claude Opus 5.6 on Claude code, so the same model family as the authors. Head
`729cc79e51b7cea784c986216f68b5ac790f1ea0`, range from
`1b24ba4f09f25216b9cbd382683503026ec7760a`. My half: the import-list marks of 1413 off, 1440, 1356
with 1443, the unheard start of 1232, and the joins of 1356 with 1394 and 1440. The runs on `1b24ba4f09`
are in `beta-269-a.md`. Base of the scenes: `1d12f53e0c`, the source of beta.268; the stamp
`4dda60178d` changes versions only.

## Runs

Release builds of both sources (53277739200 and 53291783367, Linux and macOS). Real commands in a private home
with a real `pnpm install`, Vitest 5.0.3, Node 26.13, both builds by turns on one machine, then Vitest by
hand as the judge. Scenes on `probe/review-269-a-s6` to `-s9`.

### 1. Edits that keep coming right after a start (1356 with 1394, 1440 and 1425)

311 test files. From the start of the daemon on, an edit every 5 s, by turns of a source and of its own test;
after each edit three or four waits by name, 4.6 s at most. Variants: a resolver that takes 2.5 s and leads an
import to a failing file; a program that writes 8 times a second in an ignored folder that a test lists; the same and
Git replaces `HEAD` all the time. Afterwards named waits, `run --all`, status and the messages.

53292925934, 53294970816, 53296096744 and 53296943961; 4 to 8 edits in each scene. "Answers" are verdicts before
the next edit.

| | Scenes | Base: answers, wrong | Head: answers, wrong |
| --- | ---: | --- | --- |
| Linux, plain | 1 | 25 of 27, 0 | 26 of 27, 0 |
| Linux, slow resolver | 2 | 60 of 64, **6 wrong passes** | 50 of 64, 0 |
| Linux, busy folder | 4 | 83 of 95, 0 | 78 of 95, 0 |
| Linux, busy folder and `HEAD` | 7 | 150 of 176, 0 | 153 of 176, 0 |
| macOS, plain | 2 | 49 of 54, 0 | 46 of 54, 0 |
| macOS, busy folder | 2 | 40 of 54, 0 | 42 of 54, 0 |
| macOS, busy folder and `HEAD` | 5 | 86 of 128, 0 | 78 of 128, 0 |

- The end of each scene agreed with Vitest by hand in status, `run --all` and the named waits, but for the test that lists the busy
  folder (note 2).
- Messages, read in the 16 pairs of the last three runs: on the head the last word to each session was the true state, and no test's failure was
  told more often than an edit broke it. A recovery of many tests comes as one line ("8 checks recovered"). A recovery that the next edit
  overtakes is sometimes not told at all, on both builds. No hook of the head took longer than 619 ms.
- Every wait ended by its limit.
- Processor time of the daemon and its children on Linux during the edits: in six repeated pairs 67 and 69, 29 and 26, 28 and 24, 31
  and 35, 30 and 29, 69 and 71 s (head and base). In the first run the head had 59 and 42, 99 and 84 s with both disturbances; that did
  not come back.
- At rest beside the writer 0.25 to 0.47 s in 15 s, base 0.27 to 1.04. After the writer ended: 0.66 and 0.68 s in three minutes,
  base 0.64 and 0.66.

### 2. Restarts, updates, a second worktree, remote, arriving CI results (1413 off)

53292925934. Changes while no daemon runs, then six waits at once.

| | Scenes | Base right | Head right | Wrong on the head |
| --- | ---: | ---: | ---: | --- |
| Linux | 42 | 35 | 40 | 0 wrong passes, 2 without an answer |
| macOS | 12 | 8 | 10 | 0 wrong passes, 2 without an answer |

- All four without an answer are the slow resolver after an update. The base gives a wrong verdict there.
- Time without the slow resolver: 255 waits in 43 pairs, median difference 3 ms; the last answer of a pair at most
  325 ms later.
- **Saved lists after the update: still made anew.** From the source of 268 to this head, 600 files: 0 taken over, 603
  made here. The slowest turn end took 1,627, 1,587 and 1,621 ms, without an update 869 ms. So the one slow turn end
  stays. Its cause is not the marks but what 1413 added to what a list is compared by
  (`src/runners/vitest/shared-walk.ts`), which is still in.

### 3. What a session hears once, and HEAD while Git replaces it (1232, 1440)

53292925934 and 53294970816. The reader of the hook's output is gone before the hook writes.

| | Base | Head |
| --- | --- | --- |
| Another version serves the clone (Linux 2, macOS 1) | never told | told once, by the next hook |
| The daemon hangs (Linux 2) | never told | told once, and once that it answers again |
| A test fails (Linux 2, macOS 1) | told once | told once |
| `HEAD` replaced without a pause: 2 x 136 calls on Linux, 68 on macOS | 4 calls refused | none refused |

The refused ones are `unsafe clone layout: .git/HEAD`: two named waits with exit 3, one `start` with exit 1, one hook.

Also: back to stable 0.1.812 and to this beta again, two scenes on Linux: every verdict right (note 4).

## Notes, none blocks

1. **The first turn end after the update is slow once**, 1.6 s at 600 files, and at its 1.8 s limit in a much larger
   project. Proven, see run 2. The hook is then silent and a later one tells the failure. The base needs as long when it has to
   make the lists anew. It belongs in the release notes.
2. **A wait for a test whose folder somebody writes in now lasts to its own limit**, 20.0 s in the scene, and ends with exit 3. The base
   ends with exit 3 after 1.0 to 6.1 s, in one of 18 scenes with the verdict. It names the folder's test as pending. That is what 1394
   decided, but a caller without a short limit will notice it.
3. **While edits keep coming, a named wait can be held again for lists to be confirmed.** Proven. After the quick first parts
   the whole listing takes the saved lists over again, and 1425 holds the waits until the runner has made them: 0.1 to 0.2 s for most, but
   3.7 to 18.0 s for about 300 lists on a busy macOS machine. On macOS the head had 166 of 236 answers before the next edit, the base 175.
   Exit 3 at the limit, never a wrong verdict.
4. **A way back to stable 0.1.812 needs the beta's daemon stopped first** (`squeal stop` in each worktree). Else stable cannot start and
   says exit 3. On macOS stable had no daemon a moment after its start, also after a stop. Seen on `1b24ba4f09` and on the base alike
   (53289304999), cause unknown, honest exit 3.
5. With the slow resolver the turn-end hook reaches its limit, as in `beta-269-a.md`. So does the base.
6. After an update a wait for a source or a folder can end with exit 3 where nothing may run unasked (run 2). Honest, and the base is
   wrong there.

## Code read

The whole difference in `assembly`, `keying`, `listing`, the scheduler, `scratch`, `hook` and `waiter_lock`. 1356 remembers tests
for an order only; each list is asked for again. With `BELIEVED` off no mark is made, and 1425 treats each list
as not confirmed. 1440 looks again only at a file without a link, and every rule judges the last look. Nothing found.

## Not tested

- Hooks of stable 0.1.812 after the way back; the installer; the published files of beta.268.
- macOS with a hanging daemon. A remote over real SSH.
- Codex, Pi and Antigravity hooks; pytest, Jest and node:test; Vitest 4 and Node 22.19 on this head (both were right on
  `1b24ba4f09`); Vitest 3.2.4 runs on neither build.
- Two worktrees with steady edits at once. A large real project.
- 1424, 1429 and the other half of this range.
- Lint, typecheck, the Rust tests, the full CI of this head and the benchmark: not run by me.
