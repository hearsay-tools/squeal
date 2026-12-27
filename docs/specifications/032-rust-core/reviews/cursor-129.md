PASS 80bf1111a06158e9da0ab4b72e96e71894abafe2 (rows 638, 642, 742, 743, 694 and 739)
PASS 0aea6339ddce3b4f2fc0f9f8773f3343bbef5bad (row 770)
PASS 322e52bc5a11fde7901cf17709dd85802cb42cbf (row 713, second attempt)

# Review of the line to beta.129: rows 770, 638, 642, 742, 743, 694, 739 and 713

No blocker was found. The most important note: a `squeal stop` shortly after an edit can take 10 s now (row 739).

| part | range | rows | base for comparison |
| --- | --- | --- | --- |
| A | `a704bc2a38..0aea6339dd` | 770 | `a704bc2a38` |
| B | `1b3527a413..80bf1111a0` | 638, 642, 742, 743, 694, 739 | `1b3527a413` |
| C | `37116efc06..322e52bc5a` | 713, second attempt | review `cursor-120.md`, FAIL of `4e8f6f3e69` |

Rows 760, 762 and 666 are in the line, but not in this review. The line was rebased while I tested. All 21 commits of part B are equal in `5c0d5d355c` (`git range-diff`). I did not run that commit.

My release builds. The hash of `/proc/<daemon pid>/exe` was read in each run.

| build | sha256 of the running daemon |
| --- | --- |
| `0aea6339dd` | `aa0bd03e...` |
| `80bf1111a0` | `105b3af6a7c22023...` |
| the same source with the next version number, for the upgrades | `7557171b3fd10a7b...` |
| `1b3527a413` (base of B) | `a2c10608e897d2a3...` |
| `322e52bc5a` | `f406ebf1ecd0f00b...` |

Linux, 8 vCPU, Node 24, real repositories with Vitest 5.0.3 and node:test. Each test writes when it begins and ends to a file outside the repository. So the script knows what ran and what really finished.

## A. Row 770: the stop mark under each umask

The real stable 0.1.812 made each mark. Umasks 022, 002, 027, 077 and 007.

- **The first session registers** in every case, after 69 to 305 ms: just stopped, stopped and then edited, an old mark, no mark, two stops, stops by both builds.
- The mark stays while nothing is edited and goes with the first edit, the same for every umask.
- **Still refused, under all five umasks:** mode 0666, a symlink, a hard link, a file of another owner. The session is silent and the file stays as it was.
- **Control `a704bc2a38`:** silent under 002 and 027 in each case with a mark of the stable, right under 022.
- After a stop by this build (mark 0600) the stable registers.

Note: with umask 000 the mark is 0666 and the session stays silent. That is the rule, not a fault.

## B1. A wait for named files (638, 642)

`status --wait` beside edits, a second edit, a revert, commits, five files at once, three waits at once, an interrupted `run --all`, `squeal stop`, `kill -9`, and a stop with a start.

- 126 waits on this build in 4 beds, 40 on the base. **None hung**, none was more than 1 s over its deadline.
- **The answer was right in every case** where nothing changed after the last edit: 96 verdicts here, 34 on the base.
- A stopped daemon: the wait ends at its deadline with exit 3 and says that there is no verdict. The base does the same.
- **How old can an answer be?** A second edit that breaks the test, at a random moment. The old state was told 4 times here, at most 0.07 s after the edit, and 4 times on the base, at most 0.11 s. The new state came after 1.1 s (median) here and 1.3 s on the base.
- Time per wait: as on the base, within the spread of the few runs.

## B2. Switches without a commit (742)

Switch, detached switch, reset, stash and pop, rebase, back and forth, in two worktrees with three sessions, most with an edit right after. The runner is the judge.

- 118 rounds on this build, 24 on the base. Two of the five beds here had a slow Git (0.1 and 0.4 s per call).
- **No false result as current.** In the last two beds, with a complete judge, 112 lines of confirmed messages were compared with the runner itself: all right. In the first three beds my judge had no answer for most Vitest lines.
- **Nothing lost.** At rest each session knew exactly the failures of the store, 52 of 52 comparisons. The store equalled the runners in 117 of 118 rounds. In the other one my script looked too early: with the slow Git an edit is noticed only after about 1 s, on the base too.
- **The hook after the edit no longer waits:** 12 ms (median) against 132 ms on the base, 13 against 518 ms with the slow Git. Hooks over 450 ms: 3 of 438 here with a normal Git, 2 of 243 on the base.

## B3. A stop in the middle of a run (739)

`squeal stop`, a stop and start by the next version, `kill -9`, TERM, and a stop at the moment a run ends. About a third with an edit just before.

- **All that had finished was saved, failures included.** `run --all` under way, then a stop or an upgrade: 120 of 120 files here, 0 of 51 on the base. Stops during the runs of edits: 61 of 61 here, 20 of 29 on the base.
- **Nothing false was saved.** No file was saved that had not reached its end, and no outcome was other than the text it ran on. What an edit had touched just before was not kept.
- After a new start no saved file ran again in the `run --all` bed. The store equalled the runners each time it was compared.
- `kill -9` and TERM save nothing more: 1 of 61 finished files was in the store, from before the signal. The others ran again after the next start. TERM behaves like that on the base too.

### Note: some stops take 10 s now (proven, not blocking)

- An edit of a node:test source or of a test file, then `squeal stop` within about 0.5 s, while a run is ending. The stop takes 10.1 to 11.1 s, which is the limit of `save_finished`. I saw it 8 times on this build in about 50 stops with an edit of any kind just before, and never on the base (at most 1.6 s). Stops without an edit took at most 1.4 s here.
- The stop ends with 0, the results are right and nothing is lost. It is only slow.
- `runs` has no open row at that moment. By reading: the run has ended and its files wait for the look at the edit. That look needs something that must not start any more, so `has_unsaved_runs` stays true until the limit (plausible, I did not trace it).
- Possible fix: end the loop when no run is active and nothing moved for, say, 1 s.

## B4. The machine that comes back (694) and the runner facts (743)

- 743 by reading: each table gives the same answer as the branch it replaces, for Vitest, Jest, node:test and pytest. `facts::`: 28 passed.
- 694: `capacity`, which holds the pytest machine tests: 24 passed with Python 3.10 and 3.13. I had no real second machine.

## C. Row 713, second attempt

The two faults of the first attempt are gone.

- **A folder that a running test makes again.** The runtime folder, `squeal` in it, the owner's folder, the socket or the temporary folders were deleted, most in the middle of a run, with tests that need their temporary folder. 82 rounds in 7 beds: umask 022, 002 and 077 with `XDG_RUNTIME_DIR`, 022 and 002 below `/tmp`. **Squeal was back in 82 of 82**, after 2 to 13 s. In 16 of them the runner had made the outer folder again with 755 or 775. It was 700 again each time.
- No failure that came only from the deleted folder was told or saved. In the end the store equalled the runners in all 7 beds.
- **A daemon that starts while the runtime folder is missing.** Folder back after 0, 1, 6 and 12 s, with and without an edit: `start` ends with 0 at once, there is one daemon, in the right place, and the next failure is told after about 2 s. 5 of 5.
- **`/tmp/squeal-<uid>`:** 755 and 775 are healed. 777, 757, 1777 and a link are refused and told, and stay as they are.
- `run --wait`, `status --wait` and `stop` beside the deletion, 28 rounds: none hangs. `run` ends with 3 and says that the daemon ended. `stop` took at most 6.1 s. This is where 713 and 739 meet.

Notes:

- A session that starts in the 3 to 6 s before the old daemon ends can be silent at first, 15 times. Each of them registered with a later tool call, 1 to 5 s after. A tool call in that time takes up to 1.8 s.
- `/tmp/squeal-<uid>` with mode 500 is refused, though nobody else could write in it. It is told, with no way out named.

## The writers' tests, on the sources of this review

| source | tests | result |
| --- | --- | --- |
| `0aea6339dd` | `hooks_and_settlement`, `marks` | 20 passed |
| `80bf1111a0` | cli `status_wait` and `run::stopped` | all passed |
| `80bf1111a0` | daemon `registration`, `commit` and `moves::` | 71, 4 and 4 passed |
| `80bf1111a0` | engine `facts::`, `moved`, `capacity` | 28, 9 and 24 passed |
| `322e52bc5a` | cli `lifecycle`, `after_crash` with `capacity::`, engine `lost_temp` | 92, 28 and 2 passed |

My filter also took 14 tests of `update::stopped` along. They need a packaged binary, and my debug build is too large for the packager. They failed there, before they used the product. CI has to answer for them.

## Not tested

- macOS, Jest and pytest in real use, a real remote machine, Node 22 with the beds.
- The full suites. There was no CI run for these three commits when I looked. `cand/0.2.0-beta.124`, which holds part A, still ran.
- Row 713 beside a second clone and beside a living stable. The review of the first attempt did that, and the way it finds its own folders has not changed since.
