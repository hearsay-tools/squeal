# The D17 table

A published beta beside stable 0.1.812 on one machine, for D17 of spec 032: every runner takes at most 1.1 times stable's time.

```sh
bench/d17/run.sh squeal--v0.2.0-beta.267                                        # every job; prints the table
bench/d17/run.sh <beta tag> --lanes jest,pytest --files 60 --pairs 1 --start    # a quick look; only starts it
```

It runs on GitHub's machines, at most three jobs at a time, never on the development host. Both sides are what users get: the plugin at the stable tag (`git archive`) and the beta's release archive.

## How it compares

- **Three arms in turn:** stable, the beta, and stable again as `control`. Each run has its own clone, home and store, and each pair begins with another arm.
- **Ratio:** the median of the beta's runs over the median of stable's. A run's number is the median of its samples.
- **Above** means: more than 1.1, and further than stable is from itself in any pair, or every run of the beta is slower than every run of stable and control. Otherwise the cell says that stable differs from itself as much.
- **Wrong results** stand above the table: a break that did not fail, a fix that did not pass, news that never came, files without their result. A cell without all its pairs is named and never counts as met.
- Exit 1: the beta has more wrong results than stable. Exit 2: something is missing. A time changes no exit code.

## What it counts

- **Processor seconds:** each run is in a cgroup of its own, and the kernel counts every process in it, also short ones and ones that have ended. The tests themselves are in it. The harness moves itself into the cgroup only for the moment in which it starts a child.
- **Memory:** the sum of `RssAnon` of all processes in the cgroup, twice a second. A peak between two looks is missed.
- **Hooks:** the time of the whole process, 30 calls of each kind without news and 10 with. `slowest tenth` is the 27th of 30. Stable's second process at `SessionStart` and `UserPromptSubmit`, which waits in the background, is not started.
- **An edit that reaches all tests** makes one test file fail, `probe`, so an old pass cannot look like a result.

## Jobs

| Job | Files | Pairs |
| --- | ---: | ---: |
| Vitest 5 | 2,000 | 2, for the time it takes |
| Vitest 4.1, Jest, node:test, pytest | 100 | 3 |

Squeal is written for Vitest 4.1 and 5, in stable and in the betas. `--lanes vitest-3` tries 3.2.

## Not covered

macOS, real projects, a remote test machine, an agent in other harnesses than Claude Code.
