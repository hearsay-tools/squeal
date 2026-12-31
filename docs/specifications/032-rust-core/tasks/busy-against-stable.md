# Busy worktrees: beta.264 against stable 0.1.812

Row 032-1220, measured on 2026-12-31. The commit of beta.264 is 2c255d6a72.

Per finished test file the beta uses about as much processor time on the user's machine as stable. Its Git questions and hooks cost far less. Its daemon costs about 50 CPU-seconds more in seven minutes. The largest piece of that is the planning of the keys of all test files at each change.

## How it was measured

- GitHub runners with 4 cores, steal time 0.0 everywhere. Runs 53019766884 and 53019793902.
- 4 worktrees of this repository with 2,966 test files each. The same 18 test files edited in each, about 426 seconds. `observe.test.ts` is one of them.
- A simulated remote machine ran the tests. It is the same runner, so its processor time is in the sample too, on a line of its own.
- `perf` sampled the whole machine 99 times a second. A process belongs to a part by its command and its parents.
- In run 2 a third version ran before these two.

## Processor time by part

CPU-seconds, run 1 / run 2.

| Part | beta.264 | stable |
| --- | --- | --- |
| Here, all | 98.1 / 107.6 | 78.4 / 79.7 |
| Here: daemon | 78.6 / 86.6 | 29.8 / 30.2 |
| Here: Git | 18.8 / 20.2 | 33.7 / 34.2 |
| Here: hooks | 0.7 / 0.8 | 14.1 / 14.1 |
| Here: other children | under 0.1 | 0.8 / 1.2 |
| Other machine, mostly the tests | 1000 / 995 | 749 / 741 |
| Here, per finished file | 1.02 / 1.12 | 1.03 / 1.05 |

Inside the beta's daemon:

| Part | CPU-seconds | Code |
| --- | --- | --- |
| Engines, all | 61.7 / 68.7 | |
| - planning keys | 20.6 / 25.4 | `keying/mod.rs`, `refresh_for` |
| -- the plan | 12.3 / 15.2 | `Plan::new` |
| -- the read lists | 7.0 / 8.6 | `reads::build` |
| - looks at the tree | 12.1 / 12.8 | `WorktreeEngine::look` |
| - the closing look after a run | 2.4 / 2.4 | `full_pass` |
| - a new watch for a run | 4.8 / 5.0 | `Watch::update` |
| - journal, polling and sync | 5.8 / 6.5 | `Journal::poll_attributed`, `Journal::sync` |
| - what stands at the listed names | 0.3 / 0.3 | `WorktreeEngine::seen`, `Listing::there` |
| Writer | 7.5 / 8.1 | `journal::batch::Commit` |
| Native runner | 3.4 / 3.7 | |
| Calls for the copy that a run uses (`clone-call`) | 2.2 / 2.1 | |
| Code checks (`code.sqlite`) | 1.0 / 1.6 | |
| Remote host | 0.8 / 0.8 | |

The engine lines are the large ones and do not add up to the total.

Inside stable's daemon: main thread 18.6 / 19.1, garbage collection and compiler threads 9.6 / 9.5, file threads 1.2 / 1.2. This stable run gives no names of JavaScript functions. What stable does instead is read from its source below.

## Counts

| Count | beta.264 | stable |
| --- | --- | --- |
| Test runs | 16 | 8 |
| Finished test files | 96 | 76 |
| Results | 560 | 596 |
| System calls of the daemon (earlier run) | 27.1 million | 2.8 million |
| Rows written (earlier run) | 22,854 | 33,563 |
| SQLite steps (earlier run) | 1,235,000 | 32,000 |
| Whole looks (earlier run) | 94 | not counted |

The samples show at least 26 and 28 separate blocks of key planning, about 0.8 to 0.9 seconds each, and at least 55 and 56 of `Plan::new`. A sample can join two calls into one block, so these are lower limits.

Not counted: keys planned, files hashed, processes started by side.

## The five largest differences

1. **More runs.** 20 more finished files: `observe.test.ts` runs four times per worktree instead of once (12 more), `handover.test.ts` and `died.test.ts` twice instead of once (8 more). That is about 250 CPU-seconds on the other machine, and each extra run brings one more round of the points 2, 3 and 4. The engine refuses a run whose test found names that it cannot explain, or read a tree that the stored list does not mark as such (`listing/scratch.rs`, `outcomes/selection.rs`). Stable takes the first result. Rows 1308 and 1309.
2. **Planning keys, 21 to 25 CPU-seconds.** Each change builds the plan and the read lists for all test files, and twice when the first plan names new files. Stable keeps an index from a path to its test files and computes only the keys that hold a changed path (`src/core/keys/key-index.ts`, `rekey`). Row 1313.
3. **Looks, about 15 CPU-seconds.** Each look opens every folder and stats every file (`listing/inspect.rs`, `listing/again.rs`). All of stable's main thread is 19. Row 1306, and the second part of row 1220 for the closing look.
4. **The writer, about 8 CPU-seconds.** `same_walk` in `inventory/walks.rs` unpacks each stored walk to compare it: 3.0 / 3.4. The bytes differ when another version packed the row, and a row that is equal after unpacking keeps its bytes, so the next commit pays again. The rest is `evidence::Inventory::capture`, 3.0 / 3.1, and `shared::Delta::merge_projects`, 2.5 / 2.5, both partly on the engine threads. Row 1307.
5. **A new watch for each run, about 5 CPU-seconds.** When the reads of a run name one more path, the engine subscribes to the whole tree again beside the old watch, at least 23 times and about 0.2 seconds each (`Listing::watch_extras`, `Watch::update`, `Native::add_tree`). No such rebuild was found in stable, but only its list of files was read. Row 1312.

## Limits

- Two runs, one project, one kind of runner. A difference of a few CPU-seconds between two parts is not proven.
- `observe.test.ts` was the version before its repair on the beta line, so point 1 is smaller on a newer project.
- A part below 1 CPU-second rests on fewer than 100 samples.
- macOS was not measured.
