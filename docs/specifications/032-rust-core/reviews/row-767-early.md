PASS 88c5346e50c04e645b7b1b66095e4f269ab2892e

# Review: row 767 with 785 moved forward, directly on part 127 (beta.128)

Base 6fa86ac846. The same eight commits passed as 34840adf4c (`row-767-r3.md`). The added and removed lines are equal in both places, also in `squeal-daemon/src/results/mod.rs`.

**Short:** the repair works without the parts that lay below it before. News of the other tests is told after a stop and a kill in the run of a test that imports from a nested repository, and beside a runtime file that is only on the other machine. Upgrades from the stable and from the published beta.124 beside a real submodule, rollback and a second upgrade are right. No wrong pass and no missed news.

## Blockers

None.

## Known and still open

- `squeal warmup` beside a nested repository waits and ends with "no verdict" (row 874). Its repair is part 2 of this review.

## What ran

Linux x64, 8 CPUs, Node 26.13.0, static release builds. Binary sha256, read from `/proc/<daemon pid>/exe`:

| build | sha256 | used for |
|---|---|---|
| 88c5346e50, exact tree 62c04bea18 | `7986c1e94506…` | runs 1 and 2 |
| the same tree with the version number 0.2.0-beta.128 | `5a180b089c28…` | run 3 |
| published beta.124 | `3ef30a5e1a0a…` | run 3 |

### 1. Stop and kill

- `squeal stop` and `kill -9` in the 4 s run of such a test, and a stop with such tests queued: a new session after the restart, after a second restart, after an edit of the test and after `squeal retry` was told each failure and each fix of the four other tests. No row stayed `queued`.
- The same in a second worktree, after an undo, cut runs, `run --all` and a restart, for old and new sessions. Pytest with a nested folder too.

### 2. Random steps

The judge is a direct run of plain Vitest and `node --test` on the same content. For the remote case it runs in a copy, so that the judge does not make the file here.

| beside | steps | wrong passes | missed news or lost results |
|---|---|---|---|
| nested repositories (tracked, ignored, submodule, linked worktree, setup file) | 84 | 0 | 0 lost results |
| a `createdByRun` file that is only on the other machine | 62 | 0 | 0 missed news |

The remote result is current and its key is in the store. News was also told with other files changed in its run, with the other machine's processes killed in its run, and with two worktrees asking at once.

### 3. The path of a user

A project with a `git submodule` and four tests that import from it. The stable 0.1.812 fills the store, then `install.sh`. Four rounds: from the stable, and from the stable over the published beta.124 (downloaded by its own `install.sh`), each with and without work under way at the rollback.

- After the upgrade the first session start registers (all session starts under this build: 50 to 527 ms), results are right, and each failure and fix is told once. The four tests of the submodule have no current result, also not the passes that the stable had stored, and `status` says why.
- A second worktree with its own submodule checkout: the same, and the first worktree beside it.
- `--rollback` ended with exit 0 at the first try each time. The stable was right and told its news. The second upgrade was right in both worktrees.
- 40 of 40 changes under this build were told once. The stores are sound.

## Not tested

- A real second machine, containers, macOS, Node 22, large repositories.
- What the later parts repair (take-over of stored results, the stable's clean-up of old results) is not in this build and was not run.
- The full suites; CI runs them.
