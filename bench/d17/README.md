# The D17 table

A published beta beside stable 0.1.812 on one machine, for D17 of spec 032: every runner takes at most 1.1 times stable's time, and at most 1.5 times in a container.

```sh
bench/d17/run.sh squeal--v0.2.0-beta.267                                        # every job; prints the table
bench/d17/run.sh <40-character commit>                                          # a beta that is built but not published
bench/d17/run.sh <beta tag> --lanes jest,pytest --files 60 --pairs 1 --start    # a quick look; only starts it
```

To measure or reproduce one thing of your own, write a scene: [scenes/README.md](scenes/README.md).

It runs on GitHub's machines, at most seven jobs at a time, never on the development host. Both sides are what users get: the plugin at the stable tag (`git archive`) and the beta's release archive.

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
- **Breaks and fixes** are cells of their own, as stable answers a fix three times as fast as a break. So are the ways to wait: for the test, for the source file, without a name, and no wait, where the agent is told by a hook. That agent makes a call every 20 ms: with 250 ms the cell showed the step and not the result (032-1422), so these cells of older tables do not compare.
- **A wait without a name** exits 0 for a known failure too, so its text is read. An answer that still names running tests came before the result: it has no time, its cell is not compared, and a second table says how many answers held the result and when that result was stored.
- **An edit that reaches all tests** makes one test file fail, `probe`, so an old pass cannot look like a result.

## Jobs

| Job | Files | Pairs |
| --- | ---: | ---: |
| Vitest 5 | 2,000 | 3 |
| Vitest 4.1, Jest, node:test, pytest | 100 | 3 |
| `lint`: a lint check and two named check groups beside Vitest | 100 | 3 |
| `beside`: a wait for one test while 200 others run | 220 | 3 |
| `writer`: a program writes 8 times a second in an ignored folder that a test lists | 1,600 | 3 |
| `writes`: tests that write files into the repository | 200 | 3 |
| `used`: a long-used store of Squeal's own repository | 2,950 | 1, so each of its cells says "one run"; `--lanes used --pairs 3` gives three, in about 2.5 hours |
| `docker-jest`, `docker-node-test`, `docker-pytest`: the tests in a container | 100 | 3 |

Squeal is written for Vitest 4.1 and 5, in stable and in the betas. `--lanes vitest-3` tries 3.2.

**The long-used store** begins empty: Squeal lists the test files first, and the CI results of the same commit are imported after that. Before a first start an import cannot fit the results of another environment to the worktree, in stable and in the betas (032-1427). GitHub keeps the results of two commits only, so a run takes the newest (`results.sh`) and the table names it. `--results <commit>` asks for one that is still kept. Then `plant.py` adds the names that test files have read and loaded, as many as were counted in a used store (1 January 2027):

| Row of `meta` in `store.sqlite` | Names |
| --- | ---: |
| `observed.isolated` / `observed.` (read) | 395,000 / 199,000 |
| `observedModules.isolated` / `observedModules.` (loaded) | 127,000 / 677,000 |
| `observedDirect.isolated` / `observedDirect.` (loaded directly) | 123,000 / 95,000 |

Stable and the beta get the same names in the same form. The numbers are real. Which test holds which name is made up, and every name exists in the tree, while a used store also has names that are gone. A row that holds more names already stays as it is: after this import `observedModules.isolated` has 785,000.

No imported result counts in this lane, before and after this change: CI runs the tests on Node 22.19, the lane on the Node of `.node-version`, and the results of today's CI are of another adapter than stable's. They fill the store, and no file is passed because of them.

Tables before 2 January 2027 imported first and took commit `1c4034343`. Their cells of this lane do not compare with later ones, see [the page of 1427](../../docs/specifications/032-rust-core/tasks/032-1427.md).

To make such a store by hand, in a clone of this repository at the commit whose results you take:

```sh
squeal start                               # wait until every test file has its key, then
squeal stop                                # no daemon of the clone may run while the names are planted
squeal import results.json.gz              # the results that CI stored for this very commit
python3 bench/d17/plant.py results.json.gz .git/squeal    # says for each row: names before -> after
```

Take a clone of its own, never a checkout that somebody works in: the names stay in its store.

**Containers** have times only: Docker starts their processes outside of the run's cgroup, so processor time and memory would leave out the tests.

## Not covered

macOS, other real projects, type checks, which process used the processor time (a note names the daemon's share at rest), a remote test machine, an agent in other harnesses than Claude Code.
