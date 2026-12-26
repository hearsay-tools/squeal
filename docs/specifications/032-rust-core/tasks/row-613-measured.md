# Row 613: the last small change, measured by its author, 2026-12-26

The human decides if it goes out. The rule says drop, the measure says publish.

Product head f109ac91e7, branch cez/60735288-linked-613-on-117, on e41074d218.

## The decision first

In the reviewer's cases nothing is wrong with the change that is right without it. But I built one mean case on purpose, and there such a fault remains:

- Two tries in the package of 0.4 s each (another text, then back), in two runs of the same test in a row. Both must fall between two looks, and the second must cover the moment at which the test loads the package.
- With the change wrong in 3 of 10 (node:test; Vitest 0 of 10), without it right in 10 of 10. The answer then stays wrong until the next save.
- The mirror case is a single try of 0.4 s that covers the load. Without the change it was wrong in all 4 that hit the load, with the change right in the same 4.

By the letter of your rule ("if one such case stays, we drop the row") this means drop. By the agreed measure, the 224 minutes, it means publish. My advice: publish. The fault now needs two such hits in a row where today one is enough. I have not repaired anything further.

## The judged minutes

Same steps, same moments, both builds side by side on one machine. I ran 32 sessions of 14 minutes, twice the reviewer's 16, with my choice of seeds, since the review does not name its own.

| | With | Without |
| --- | --- | --- |
| Few tries, node:test and Vitest, 16 sessions | 0 min wrong | 53 of 224 min |
| Many tries, late load, both runners, 16 sessions | 0 min wrong | 77 of 224 min |
| Sessions with a wrong time | 0 of 32 | 25 of 32 |

## The other cases (wrong / all)

| | With | Without | Version of the fourth look |
| --- | --- | --- | --- |
| The reviewer's blocker (first try misses the load) | 0 of 8 | 0 of 8 | 8 of 8 |
| The same, first try hits the load | 0 of 4 | 4 of 4 | 4 of 4 |
| Bursts of 1 to 3 tries | 0 of 88 | 21 of 88 | 3 in the 20 it ran with two tries (seeds 4, 7, 12 as in the review) |
| Tries in runs in a row, then one more | 0 of 8 | 4 of 8 | 6 of 8 |
| git stash and pop | 0 of 32 | 12 of 30 | |
| Change and undo as the run ends | 0 of 8 | 8 of 8 | |
| Vitest configuration imports the package | 0 of 5 | 3 of 3 | |
| Undo in one run, node:test | 0 of 4 | 4 of 4 | |
| The same, Vitest | 0 of 4 | 0 of 4 | |

A single edit in the package alone: tested in 40 of 40. The run began after 1 to 29 s in 39, once after 30.7 s.
Projects without such a link: 0 of 220 keys move, npm and pnpm, nothing runs again.

## What changed

An open run looks at its linked folders once a second. If one holds something else than before the run, the run is refused and does not count as a try. A run that changes nothing in the folder empties the list of files that the test is believed to write itself. This differs a little from the order (a file that a run leaves alone): file by file, a package that writes one of its files at random would lose its list in every run. 47 lines of code. The whole row is now about 1,120 added lines by my count (all code lines in src, no comments and tests), far over the 498 once set for it.

## The price

- A test whose run rebuilds the linked folder for a second or more, with the same text in the end, now gets its first result after 6 runs, about 105 s, instead of 2 runs. Until then it says unknown. Again after each daemon start. (Engine test with a scripted clock.)
- Packages that write the same text quickly keep 2 runs and 4 to 6 s. Packages that write a new text each time: about 130 s, as in the fourth look.
- The look itself costs little: one test 0.11 to 0.13 s of daemon CPU (0.10 to 0.11 before it). The row as a whole is dear with many files and many runs: 200 tests with 30,000 files in the package, first pass 41 s against 7.4 s, a later edit for all 200 18 s against 8 s. With 5,000 files 15 against 7.4 and 11.5 against 7. The fourth look's version is the same there.

## Tests

- Three new engine tests, red without the change, green with it.
- fmt, clippy, typecheck, lint: clean. All programs of engine, keys, scheduler, ci and daemon on Node 26.13 and 22.19, ignored tests too: 6,254 pass, 2 fail. The two are hook tests, one on each Node (large::every_hook_answers_with_many_checks on 26, history::waiting::private_lost_output on 22), failed once while both suites ran at once. Alone: 5 of 5 on both Nodes. I did not run them on the base.
- test/keys and test/runners/vitest on both Nodes: pass (six files needed the Git history and ran in a second go: 58 of 58 on each).
- The suites ran on the engine commit 269c86965c. After it came only a line in the adapters' self-test, which the move onto 117 needed, and the built bundles (0 drift).
- Squeal here: all 848 files that my edits affect have run, no new failure.

Not checked: beta.118 as base (the branch merges with 39de67a7df without a conflict, nothing was built there), Jest, yarn and bun, macOS, the benchmark, a used store.

## Release text

"A package that is a link to a folder outside your worktree (npm `file:../folder`, `npm link`, pnpm `link:`) is now part of a test's inputs. When you change a file there, the tests that import it run again, normally within 30 seconds. Until now they kept their old result until the next change in the worktree. After the update the tests of such a project run once more. Good to know: if your tests build into that folder in each run, the first result can take about two minutes, and `squeal status` says unknown until then. Files named `*.log` there are not followed, and neither is a link to a folder that holds the worktree or to your home folder. With tens of thousands of files in the folder, Squeal needs more CPU for each run."

## If it is dropped, for the notes

"Known limit: Squeal does not see a change in a package that is a link to a folder outside the worktree. The tests keep their old result, also a wrong one. After an edit there, save any file of the app that the tests import, or run `squeal run --all --force`. `squeal run tests <file>` does not help, it says the result is current. A workspace inside the repository (npm or pnpm workspaces) does not have this limit."

All four sandboxes are deleted. The raw outputs and scripts are in the notes folder of worker @6524.27, `613x`.
