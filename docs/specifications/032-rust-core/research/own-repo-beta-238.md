# Beta.238 against stable 0.1.812 in Squeal's own repository

Measured on 2026-12-28. The question: is the first full run within 1.1 times
stable's time, and is any result wrong or missing?

**Answer.** Yes, the first full run is within the limit: on four machines the beta
took 0.89 to 0.99 times stable's time. I saw no wrong pass, but the beta leaves two
or three files without a result (stable leaves one), and after an edit its message
comes later than stable's: about 15 to 25 s against 5 to 7 s when tests are still
running in the background.

## How it was measured

- GitHub machines `ubuntu-24.04`, 4 processors. Each of the four machines ran both
  versions in turn, never at the same time. Pairs 1 and 3 ran the beta first.
- Published packages, installed through their `install.sh`. Commit `c829e59066` of
  `main`, a fresh clone and an empty store for each side, Node 26.13.0.
- Coverage off on both sides. `baseline.onStart` is `lookup-then-run-missing`; with
  the repository's own `lookup-only` neither version runs a test in a fresh clone.
- `daemon.idleExitMinutes` is 600 on both sides (see "The first round").
- OpenCode, Codex and Pi were missing on both sides.

| pair | processor | first |
|---|---|---|
| 1 | Intel Xeon 6973P-C | beta |
| 2 | AMD EPYC 9V45 | stable |
| 3 | Intel Xeon 6975P-C | beta |
| 4 | Intel Xeon Platinum 8370C | stable |

## Full first run

| | pair 1 beta / stable | pair 2 | pair 3 | pair 4 |
|---|---|---|---|---|
| seconds from `squeal start` to the end of the last run | 4,042 / 4,203 | 4,347 / 4,376 | 3,870 / 4,325 | 5,034 / 5,128 |
| factor | 0.96 | 0.99 | 0.89 | 0.98 |
| processor seconds, whole machine | 10,520 / 10,905 | 11,847 / 11,758 | 10,073 / 12,265 | 14,693 / 14,572 |
| highest memory, whole machine, MB | 8,075 / 8,700 | 8,288 / 8,834 | 8,222 / 8,289 | 8,411 / 9,853 |
| runs | 23 / 21 | 23 / 23 | 25 / 21 | 26 / 23 |
| test files started, of 2,956 | 3,057 / 3,170 | 3,078 / 3,232 | 3,061 / 3,225 | 3,096 / 3,248 |
| files started more than once | 93 / 175 | 115 / 183 | 96 / 175 | 131 / 202 |
| files without a result at the end | 3 / 1 | 3 / 1 | 3 / 1 | 2 / 1 |
| first failure stored, seconds | 704 / 667 | 762 / 727 | 667 / 666 | 882 / 852 |

Where the beta ran first the factor is 0.96 and 0.89, where it ran second 0.99 and
0.98. So the first place may help a little, but the beta is not slower in either
place. In the first round one more pair was complete up to the end of the full run:
3,888 s for the beta, 4,009 s for stable (0.97).

### Why files were started more than once

Counted as extra starts, by how the run before had ended:

| run before | pair 1 beta / stable | pair 2 | pair 3 | pair 4 |
|---|---|---|---|---|
| ended at its time limit | 4 / 68 | 26 / 129 | 4 / 121 | 41 / 140 |
| completed, but no result was kept for the file, or a second look | 97 / 146 | 96 / 147 | 101 / 148 | 99 / 152 |

- The beta has one run of 200 files that ends at its limit after about 610 s.
  Stable has that too, and a second one with its last 115 to 127 files.
- After a completed run, 88 files repeat on the beta on all four machines, 144 on
  stable. 82 of them are the same files. One is `startup-env`, a second look at a
  failure. For the others neither store keeps a reason, so I cannot say it file by
  file. The research on beta.208 found first reads of unknown names there.

### Files without a result

| file | beta | stable | plain Vitest, 3 times |
|---|---|---|---|
| `test/ci-shard.test.ts` | none in all 4 | pass | pass |
| `test/runners/vitest/filters-from.test.ts` | none in all 4 | pass | pass |
| `test/runners/vitest/own-provider-mocks.test.ts` | none in 3 (a result in pair 4) | pass | pass |
| `test/checkout/left-under.test.ts` | pass | none in all 4 | pass |

The beta's reason for its three: "files or folders came or went in the worktree's
root, which this test lists, during 3 runs in a row". A test on another machine
does not confirm it. Alone and at rest, `own-provider-mocks` was refused with these
words while a watcher on the root saw nothing come or go. The other two got a
result when they ran alone. The cause is not known. Row 1077 has it.

I did not look into stable's reason. The research on beta.208 names it for the same
file: a command argument with a random folder name counts as a path.

## Results compared

Every stored result was compared by test name. Each file with a difference or a
failure was run three times in plain Vitest on the same machine. All these plain
runs passed.

- **No test passes on the beta and fails in the plain runs of its file.**
- `test/cli/startup-env.test.ts`: both versions store the same 12 failures on all
  machines. The tests expect folder rights 0700 and find 0775. Plain Vitest passes.
  So these failures are wrong here, on both sides alike. The cause was not looked
  into; it can be my environment.
- `test/harness/pi/latency.test.ts`: failed on stable in pair 3, passed on the beta.
  It has a limit of 80 ms.
- `test/runners/vitest/run.test.ts`: one test skips itself on the beta in pairs 3
  and 4, which it does only when the load is too high for its timing. Stable has a pass.
- One full plain run of all files (24,416 tests) agrees with the stored results of
  both versions, but for the points above and two tests in
  `test/evals/judge-kill.test.ts`. Both versions store a pass there, the full plain
  run fails. Alone in plain Vitest the file passes 3 of 3 times. Its message in the full
  run says that a teardown had begun already, so another test file in the same process
  had probably left that state. The stored passes are right.

## Rest after the full run, 10 minutes without an edit

| | beta | stable |
|---|---|---|
| runs | 0 on all four | 0 on all four |
| processor seconds, whole machine with the measuring script | 25 / 34 / 24 / 29 | 30 / 32 / 43 / 42 |
| of these the daemon | 13 / 24 / 14 / 16 | 2 / 3 / 16 / 2 |

## Edits

Ten edits on each side: five source files, each broken and then repaired. The
number is the seconds from the edit until the hooks gave the agent the right
message. The hooks were called as Claude Code calls them. Median of the four pairs,
and the range:

| edit | test files that import it | beta | stable |
|---|---|---|---|
| few-1, break | 1 | 8.2 (7.5 to 9.2) | 9.8 (9.2 to 12.8) |
| few-1, fix | 1 | 16.6 (14.5 to 18.9) | 6.1 (6.0 to 6.7) |
| few-2, break | 1 | 17.7 (14.8 to 22.8) | 6.2 (5.4 to 6.8) |
| few-2, fix | 1 | 16.1 (14.8 to 18.9) | 5.8 (5.3 to 6.4) |
| some-1, break | 13 | 30.9 (27.7 to 31.8) | 5.3 (4.4 to 6.7) |
| some-1, fix | 13 | 20.2 (15.4 to 26.3) | 4.9 (3.7 to 5.7) |
| some-2, break | 67 | 38.6 (13.2 to 64.9) | 4.8 (4.4 to 6.1) |
| some-2, fix | 67 | 36.7 (12.5 to 67.6) | 5.2 (4.0 to 6.6) |
| many-1, break | 2,508 | 49.3 (36.5 to 136.3) | 31.5 (27.3 to 46.2) |
| many-1, fix | 2,508 | 37.4 (27.6 to 50.2) | 17.1 (15.7 to 23.3) |

All 80 edits were told. The first edit (few-1, break) is the only one where the
beta is faster. It is also the only one that came to a machine at rest on both sides.

### With and without tests in the background

After each edit about 130 waiting files run again, on both sides. That took longer
than the 360 s I waited before the next edit. So most edits met running tests. I
call it "running" when the machine used more than 2 of its 4 processors in the 10 s
before the edit, and "at rest" below 0.7. The run itself was not recorded. Median in
seconds, with the number of edits:

| pair | running, beta | running, stable | at rest, beta | at rest, stable |
|---|---|---|---|---|
| 1 | 20.5 (7) | 6.4 (7) | 7.7 (1) | 9.6 (1) |
| 2 | 19.9 (6) | 5.1 (8) | 8.6 and 40.7 (2) | 10.0 (1) |
| 3 | 14.8 (7) | 5.7 (8) | 7.5 and 12.5 (2) | 9.2 (1) |
| 4 | 21.8 (8) | 6.1 (6) | 9.2 (1) | 12.8 (1) |

- Only the edits that met running tests on BOTH sides: beta 18.1 / 19.9 / 14.8 /
  24.6 s, stable 6.6 / 5.1 / 5.7 / 6.1 s (6, 6, 7 and 6 edits).
- Left out: the fix of many-1, which follows its break within seconds, and 5 edits
  between the two limits (2 on the beta, 3 on stable).
- "At rest" is mostly one edit per side, so it is a hint and not a result. The
  40.7 s are many-1.

### Where the time goes

From the first round, with the load of each second, the daemon logs and the code:

- The beta writes the keys of all 2,956 files before it starts an edit's own tests,
  also when one test file is affected. The test itself is quick after that.
- After the break of many-1 the message took 156 to 181 s there: 127 to 141 s until
  a group of background tests was over, 26 to 36 s for a new listing on about one
  processor, then 1.5 to 5.4 s for the edit's own first run. Stable's load ended
  9 s after the edit. In this round one of four pairs shows the long wait again
  (136.3 s, load until 88 s).
- Why the listing is not done while the group runs is not known. Row 1076 has it.

## The first round

The same four pairs ran once before. Stable ends its daemon after 60 minutes without
an agent session, even while tests run. That cut its full run off in three pairs.
A registered session prevents that. The second round, in the tables above, sets the limit
to 600 minutes on both sides. In the first round I also waited only 120 s between
edits. Catch-up starts after 120 s of quiet, so nearly every edit met a group that
had just begun.

## Not measured

- Coverage on, several worktrees, a used store, Node 22, `lookup-only` in daily work.
- Edits on a machine at rest, but for one per side and a few on the beta.
- The reason for each repeated start.
- More than four machines. Their processors differ, so compare within a pair only.
