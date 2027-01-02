PASS edd89b8010dedd3991aa0eaca818f48f308c4ae7 (row 032-1413, parts A and C): no wrong pass that the base does not have

Reviewer: Claude Opus 5.6, reading Claude code. Range 4b2e1f1c8e..edd89b8010, base 4b2e1f1c8e. Part B2 is not in it and was not reviewed. No blocker, no should-fix, four notes.

**Which commit ran what.** The scenes, the random steps and the gates ran on 0d78827f62. Against it, edd89b8010 changes one test file (`squeal-cli/tests/run/shared_walks.rs`, 9 lines in, 3 out) and the task page, no product code. So they count for it too. 8d75ffe18c, named below, has the same code as edd89b8010; only the task page differs.

The faults of the two earlier reviews are repaired: the plugin that wraps a resolver (FAIL of d2db69ada8), and the ignored file and the extended tsconfig that nobody tells the session about (B1 and B2 of `row-1413.md`, FAIL of 66e9ca1062).

## Scenes (run 53251676522)

Real Vitest 5.0.3 and 4.1.10. After each scene the answers of `status --wait` and `run --all --wait` are compared with a `vitest run` by hand. "Old" is 64b0ac0021, A and C before the repair; it shows that the scenes find the faults.

| scene | head, wrong | base, wrong | old, wrong |
| --- | --- | --- | --- |
| 12 ways to change where an import leads, daemon stopped | 0 of 48 | 0 of 48 | not run |
| the same 12, daemon running, then restarted | 0 of 48 | 0 of 48 | 10 of 24 |
| the same 12, daemon killed | 1 of 48 | 1 of 48 | not run |
| `built.js` beside `built.ts`, ignored by Git (two scenes) | 0 of 12 | 0 of 12 | 12 of 12 |
| extended tsconfig written by a tool | 0 of 6 | 0 of 6 | 6 of 6 |
| plugin that wraps a resolver | 0 of 12 | 0 of 12 | not run |
| worktree moved, made again, two places | 0 of 18 | 0 of 18 | not run |
| marks fall while `run --all`, a `run` of one file and two waits are open | 0 of 24 | 0 of 24 | not run |

The one wrong answer on each side is the early answer of row 032-1425: a named `status --wait` right after the start says "no known failures" before the list is confirmed. `run --all` after it is right. On the head the log shows that the list had no mark, so the marks are not the cause.

**Marks that fall again.** 25 files with marks, one list is another. All marks fall once, `run --all` and the runs that are open end with the right exit code, also with an edit in the middle and with a daemon killed in the middle. Afterwards the files are marked again. The open wait for the file with the wrong list answered too early in 5 of 16 on the head and 6 of 16 on the base (row 032-1425 again).

## Marks after the first start

Are marks missing when a project is started for the first time? In my scenes never:

- The same steps as in the red test, with the command line program of this commit: four test files, a fresh copy of `node_modules`, `run --all --wait` at once, then a second worktree, stop both, start both. 12 of 12 (6 with Vitest 4.1.10, 6 with 5.0.3): "4 of 4 marked" once for each worktree, there as soon as `run` has answered, and never twice. The next daemon says for all lists that they were made here before.
- Run 53251676522: 204 scenes keep a log. In each of them the first listing in the log is followed by a line that marks all of its lists, before the next listing.

**The test that was red alone** (`the_next_daemon_confirms_no_walk_again`, on 0d78827f62). It started a test runner in the second worktree right after its installation had written. A list gets no mark if something that led it changed less than 50 ms before the runner started, so there were none. Measured on 8d75ffe18c (author's run 53256885811, I read its log and its script):

| the scene | result | the runner started after the last change |
| --- | --- | --- |
| as it is now, waits 200 ms, alone | green 20 of 20 | |
| the same, with the other five of its file (run 53257186718) | green 20 of 20 | |
| with the wait, by turns | green 8 of 8 | 238 to 265 ms |
| without the wait, by turns | red 8 of 8 | 36 to 40 ms |
| no list gets a mark | red 3 of 3 | |

So the product does what its rule says, and the scene still finds missing marks. What a user can lose: who runs tests within 50 ms after an installation has no marks for these lists, and the next start asks Vitest again. That costs time and gives no wrong result.

## Random steps, against an engine that knows nothing

| run | seeds and steps | result on 0d78827f62 |
| --- | --- | --- |
| 53251678348 | 20 seeds, 50 steps: edits, files that take an import over, restarts, kills, checkouts, settings | 20 clean |
| 53251675666 | 24 seeds, 55 steps, all kinds | 23 clean, seed 21 "no answer" |

Seed 21 is not this change. `list.test.mjs` failed while a folder that it lists changed, and nothing runs it again: that is row 032-1404. Repeated: head 20 of 20 (53252751594) and base 20 of 20 (53252754048), the same test and the same state. It is a fixed way to show that row: `HUNT_SEED=21 HUNT_STEPS=55 HUNT_LISTS=1 HUNT_SHADOW=1`.

## Gates and tests

- On this machine at 0d78827f62: `pnpm run build` (tree stays clean), `typecheck`, `lint`, `cargo fmt --check`, `cargo clippy -D warnings` for engine, daemon and wire: clean. Engine tests of the lists 31 of 31, daemon tests of lists, marks and packs 21 of 21.
- Author's run 53247137273 checked out 0d78827f62. I read its log: engine, daemon and command line tests green, Vitest adapter on Node 26.13 and 22.19 green, 14 mutations each turn a test red.
- All Rust tests of 0d78827f62 (run 53253565059): 17 of 18 jobs green. In the red one a single test is red, the one above, and the targets after it did not run.
- All Rust tests of 8d75ffe18c (run 53257146678): 17 of 18 jobs green. The job that stopped early above is green, and so is the scene, in both orders of Node. One other test is red: `cancel::terminal::split_local_stop_during_pass_teardown`, `terminal.rs:278`, in "Engine host tests (floor-first, rest)".
  - The same job was green on the same product code in run 53253565059.
  - Not this change: the test starts an engine without a store for lists, so nothing of the marks runs in it.
  - Alone and by turns it is green 160 of 160 on edd89b8010 and 160 of 160 on the base (run 53261162858), so I could not make it red again. It gives Vitest 25 ms to go from the last result to its teardown. The same line was red once before, in `wave-11a-3.md`. I take it for a test that is too strict on a busy machine; that is not proved.

## What was read

- **The repaired marks (d159d3c27a).** The order of the two conditions in `confirm.rs` is right: the note "all are confirmed" is no longer used up while a listing for a judged run is there. A mark still needs all three: nothing that led the list is newer than the start of the runner, the settings are the first that were read since that start, no plugin in doubt.
- **A mark that falls while a run is open.** The daemon counts what is unconfirmed at the end of each pass and `run` reads it each time, so a run that is open sees the fall. Results of files that fell are held until they are confirmed.
- **The merge with 1401.** Conflicts only in imports and in the workflow. A right list still replaces an older wrong one, as the whole list is compared and not only its print. 1366 changes the watcher and does not touch marks.
- **Part C.** The pack is found by a hash of the whole text. Two worktrees at once: the first one stays. Nobody holds it: its bytes go.

## Notes, not blocking

1. Marks that fall are not removed from the disk. If the daemon is killed after the first other list is stored and before the rest is confirmed, the next one believes the old marks again. This needs a second wrong list that has a mark, and no scene gave one.
2. Paths in a list are sorted now, so marks that an earlier build of this row wrote count as not there, once. Only test builds have such marks.
3. Each list that an edit reaches loses its mark until the next start has asked once. That costs time, never a result.
4. One thing is weaker than on the base, and the task page says so: if somebody changes the code of a known plugin by hand in `node_modules` and leaves its manifest, a restart no longer finds it. The base finds it at the next start. Neither finds it while the daemon runs, and stable does not find it at all. I judge this as outside normal use and did not run it. The coordinator agreed to it on 2 January; it goes into the notes of beta.269 as a known limit.

## Not tested

- Costs and memory. I measured neither, so the author's numbers are not confirmed here.
- macOS, and a large project: my scenes at this commit are small, the largest counts in tens of test files.
- Results that come from CI, together with marks.
- Vitest 3: it does not start under Squeal, on the base either.
