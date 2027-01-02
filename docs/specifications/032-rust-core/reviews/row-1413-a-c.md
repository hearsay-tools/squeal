HELD, no verdict yet: 0d78827f625d2cb920076043c3a134c7d2afd241 (row 032-1413, parts A and C). No wrong pass found that the base does not have; one test is red when it runs alone

Reviewer: Claude Opus 5.6, reading Claude code. Range 4b2e1f1c8e..0d78827f62, base 4b2e1f1c8e. Part B2 is not in it and was not reviewed. No blocker, no should-fix, four notes.

**Why held.** The author found that `the_next_daemon_confirms_no_walk_again` is red 20 of 20 when it runs alone (run 53253273591, not read by me). It waits for "4 of 4 marked as made here" and does not see it in 12 s. The cause is not known yet. See "Marks after the first start".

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

So I have no sign that marks are missing in normal use. It does not explain the red test: I could not run it on this machine, because its daemon finds no Node here ("no worktree Node executable"). My copy of the steps differs from it in how `node_modules` is made (I copy, the test makes hard links) and in the machine.
If marks were missing, a restart would ask the runner again. That costs time and gives no wrong result.

## Random steps, against an engine that knows nothing

| run | seeds and steps | result on 0d78827f62 |
| --- | --- | --- |
| 53251678348 | 20 seeds, 50 steps: edits, files that take an import over, restarts, kills, checkouts, settings | 20 clean |
| 53251675666 | 24 seeds, 55 steps, all kinds | 23 clean, seed 21 "no answer" |

Seed 21 is not this change. `list.test.mjs` failed while a folder that it lists changed, and nothing runs it again: that is row 032-1404. Repeated: head 20 of 20 (53252751594) and base 20 of 20 (53252754048), the same test and the same state. It is a fixed way to show that row: `HUNT_SEED=21 HUNT_STEPS=55 HUNT_LISTS=1 HUNT_SHADOW=1`.

## Gates and tests

- On this machine at this commit: `pnpm run build` (tree stays clean), `typecheck`, `lint`, `cargo fmt --check`, `cargo clippy -D warnings` for engine, daemon and wire: clean. Engine tests of the lists 31 of 31, daemon tests of lists, marks and packs 21 of 21.
- Author's run 53247137273 checked out this commit. I read its log: engine, daemon and command line tests green, Vitest adapter on Node 26.13 and 22.19 green, 14 mutations each turn a test red.
- All Rust tests of exactly this commit, run 53253565059: not ended when this was written (7 of 18 jobs green, 0 red).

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
