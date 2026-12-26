PASS b6fe990c0ec9e2af2260b265ac052f4dc7a6e6db

# Review of part 140

A Claude Opus reviewer wrote this, who wrote none of the code. Codex was not usable.

Range: `ff9fbd62d6440d7cafa42265d3782fc2701bf086..b6fe990c0ec9e2af2260b265ac052f4dc7a6e6db`, three commits.

- `e76f7ab0d2` (777): a run gives its permits back as its files end. Before, it kept all of them until its last file ended.
- `7016ca589c` (777): beside a run that hangs for 60 s, the background goes on in full batches with permits. Before, it went on in runs of four files without permits.
- `b6fe990c0e`: a repair of the remote lane-drift test, no product code.

Each build ran on two or three machines, which built it themselves. The hash is the start of the sha256 of `/proc/<daemon pid>/exe`.

| build | hashes |
| --- | --- |
| `ff9fbd62d6`, the base | `ec3021ae83c31f7c`, `6ce9409dfa09d0e2` |
| `b6fe990c0e`, part 140 | `c673eb54d5f71abd`, `1f17f62f64d2de67` |

The stable is 0.1.812. No blocker was found.

## 1. More work than the limit

I counted the tests that ran at the same time (each test file writes its start and end), the permits held, and the busy cores. "Free again" means that a last large run reached the full limit after 30 disturbances: edits, runs replaced by newer ones, stops, time limits, and kills of a worker, of the runner's host and of the daemon. The files included long ones, ones that keep a core busy and ones that start a child process.

| case on `b6fe990c0e` | limit | most tests at once / most permits | free again |
| --- | --- | --- | --- |
| Vitest, 1 worktree | 4 | 4 / 4 | not run |
| Vitest, 3 worktrees | 4 | 4 / 4 | yes, 4 / 4 |
| Vitest, 1 worktree, `maxWorkers` 2 | 2 | 2 / 2 | yes, 2 / 2 |
| Vitest, 3 worktrees, `maxWorkers` 6 | 4 | 4 / 4 | not run |
| Vitest and node:test, 3 worktrees, four series | 5 | 5 / 5 | yes, 5 / 5 |
| node:test, 3 worktrees | 4 | 4 / 4 | yes, 4 / 4 |
| node:test, 3 worktrees, default limit on 8 cores | 6 | 6 / 6 | not run |
| Vitest, 3 worktrees, Node 22.19.0 | 4 | 4 / 4 | yes, 4 / 4 |
| Vitest, one file that hangs, 420 files | 4 | 4 / 4 | not run |
| **Vitest, a file that hangs in each of 3 worktrees, 330 files** | 6 | **14 / 6**, base 15 / 6 | not run |

- No permit was left when all was at rest, and no process after `squeal stop`.
- In a few samples one test more ran than permits were held, but not more than the limit. The two counts are not taken at the same moment.
- **Beside a hang the limit now holds in one worktree, but not always in three.** In one worktree the base ran five tests with a limit of 4, because its runs of four files take no permits. Part 140 ran four. With a hang in each of three worktrees and a limit of 6, part 140 still ran up to 14 tests at once, the base 15. The code keeps the old way as a fallback: when the pool has no permit free, a run of up to four files starts without one. So each worktree with a hang can add up to four tests. The stable has the same runs of four. It is not new and not worse than before, so I do not count it as a blocker. But "the machine's limit holds" is not true in this case.

**Busy cores**, tests that keep a core busy, default limits on 8 cores, one run each:

| worktrees | `maxWorkers` | part 140: mean, most, all told | base: mean, most, all told |
| --- | --- | --- | --- |
| 1 | not set | 3.6, 6.5, 24.1 s | 3.9, 7.0, 19.4 s |
| 3 | not set | 4.8, 6.5, 49.1 s | 5.1, 6.4, 47.6 s |
| 3 | 6 | 5.5, 6.5, 44.2 s | 5.1, 7.3, 46.8 s |

From this I see no gain and no clear loss in time. The code gives a permit back once: `Admission::tail` only lowers the charge of a run, never below one before the end, and a run that has a charge is not charged again.

## 2. A test that hangs beside a large background

300 to 500 files, one or two of them hang, an edit makes one test fail and then repairs it. The hang ends by the time limit.

| hung | edit at | limit | edit told at: part 140, base | all others told at: part 140, base |
| --- | --- | --- | --- | --- |
| 1 of 300 | 72 s | 100 s | 174.8, 175.3 s | 178, 179 s |
| 1 of 500 | 100 s | 130 s | 236, 236 s | **241**, 382 s |
| 1 of 500 | 150 s | 200 s | **155.6**, 354.3 s | 372, 357 s |
| 2 of 500 | 142 s | 110 s | 252.6, 257.3 s | 381, 260 s |
| 2 of 500, again | 142 s | 110 s | 252.6, **146.7** s | 255, 208 s |
| 2 of 500 | 150 s | 200 s | 355.2 s, not run | 416 s, not run |

- In all these cases every other file got its result. The failure and the repair of the edit were told once each. The hung file was reported as "no result: timed out after 200 s", never as a pass. After the hang was repaired, all passed in 0.7 to 1.2 s.
- With `maxWorkers` 1 and one hung file of 500, one file still had no result after about 11 minutes, with a limit of 110 s, on both builds. Squeal halves the group around the hung file, and each half waits for the time limit. This is not new, but with the default limit of 10 minutes it is more than an hour.

## 3. Random edits with cut, killed and replaced runs

60 Vitest and node:test files, ten rounds a series (eight on Node 22.19.0), compared with a direct run of both runners after every second round, 230 to 300 answers a series.

- Node 26.13.0: seven series, with the default limit and with 2, 3 and 4 slots. No old result was called current and none was missing. After a kill of a Vitest worker its files are "unknown" until `squeal retry`, as on the base.
- Node 22.19.0: three series, with 2 and 4 slots and the default limit, the same result.
- The store was intact in all series.

## The remote side

A run on a remote machine holds no local permits, so the new code changes nothing for it. When its files come back to this computer, the run is charged for them and then gives permits back like any other. I read this in the code.

Rust tests at `b6fe990c0e` on Node 26.13.0 and 22.19.0: the engine's `remote::` tests, 141 of 141, and the daemon's `host_agent`, `host_pool`, `host_runtime` and `registration_hosted`, all pass (79 on each Node).

## Rollback

The stable and `b6fe990c0e` in turn on one store, six steps, with stops and kills while 15 results waited to be saved, two series: every answer equal to the runners, every change told to the session, and the store is intact.

## Rust and other tests at `b6fe990c0e`, Node 26.13.0 and 22.19.0

- Scheduler: all pass, with the new `a_runs_tail_returns_its_permits_once` and all 21 `capacity_host` tests.
- Engine, tests for beside, cancel, times, edit first, quiet and hung: 90 pass. The pytest ones among them pass too, after Python 3.13 was installed.
- Daemon, `registration_hosted`: 16 pass, with the new `the_permits_of_ended_files_are_free_while_the_last_one_runs`.
- `test/runner-host/remote/lane-drift.test.ts`: 4 of 4, twice on each Node.

## Notes

- **Two hung files and an edit.** The edit stops both runs that hang, and the rest of the background waits for another 60 s before it may go beside them again. In my two runs the other results came 121 s and 47 s later than on the base. The edit itself was told 106 s later in one of them: part 140 reaches the second hung file sooner, because it goes on in large batches, and the edit then took that file into its own run. On the base the second hung file had probably not started yet; I did not check that. This is the next note again, met more often. With one hung file part 140 is the quicker one.
- **More tests than the limit** with hangs in several worktrees, see part 1. This could be a row of its own.
- **An edit within the first minute of a hang** is told only when the hung test reaches its time limit, 10 minutes by default. Squeal does not yet know that the file hangs, and takes it into the edit's own run of four. The base does the same. The stable shares it when the hung file is already running. This could be a row of its own.

## Not tested

- Jest and pytest in the three runs, other systems than Linux, coverage.
- A real remote machine: only the Rust tests and the code.
- With hangs in several worktrees: other limits than 6, and more than three worktrees.
- The runs with a hang on Node 22.19.0.
- No full suite, and I read no CI result.
- The time gain of the early permits on a real project.
- Why the fallback without permits is kept, and what it would cost to drop it.
