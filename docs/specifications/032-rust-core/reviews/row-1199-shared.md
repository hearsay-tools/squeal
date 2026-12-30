# Review: row 032-1199 part 2, shared CI results

**PASS** `5fa11d2c646b4a17f09f652083907dc775b71feb`, against `d7d1f7a3e02e1bff71454b59ae15c955233e5c57`.
Blockers 0, should-fix 0, notes 6. 2026-12-30.

## Not tested

- My own probes ran on Linux only. macOS ran the existing groups.
- Stable's client wrote through its real `import` beside real daemons, not inside the random steps.
  There the foreign writer is a plain write from another connection.
- No large used store, and no `bench/` run (process step 6c): the row's owner still owes that pair.
- No local lint, typecheck, build or tests, by the brief. No CI result was read as proof.
- The conditions `changed`, `restore` and `lost` beside `candidate`: my random steps do not need them. A
  build without them fails only the seed that the head fails. The author's own test covers `changed`.

## What ran (GitHub only)

Existing groups, run 52734085684 (Linux, both Nodes) and 52734090013 (macOS): engine lib, state, registration,
rest, plain, cli. All green but `a_failure_whose_key_comes_back_during_the_stop_is_told`, which took 1.875 s on
a slow runner. Again 20 times on each Node: head 40/40 (52737989673), base 40/40 (52737993203).

### 1. Wrong pass or stale result: none

Real `Work::take`, stopped after each write, four worktrees, 14 test files, 5 rounds a seed: edit, commit,
checkout, undo, new and deleted file, foreign write, restart, cut-off and overlapping imports. After each group
the kept rows are compared with a full reclassification, after settling with the disk and a cold engine.

- Head 180 seeds, base 168 (runs 52740270207 and 52742334204). No result that contradicts the disk and no
  row that is current but should not be, on either.
- After a group, 49 % of the worktrees were still verified at head, 3 % at base (first 42 seeds).
- Control (verified kept on an undeclared write of a key): caught, at least 84 wrong rows. Head with that write: none.

### 2. Lost hit or lost message: none that the base takes in the same order

Real daemons, head and base side by side, about 440 pairs (52737833980, 52739050601, 52740214487), three
worktrees. The import is plain, teaches a list that changes 5 keys, or comes after a fallback to the parent. A
test is new here, a peer fails before or during the import, a peer runs at the same moment, a session waits in
`status --wait`, `squeal import` runs by this and by stable's client. node:test, and Vitest for seven of them.

- Head never missed a result. Medians are within 0.35 s of the base, mostly within 0.05 s, but for the series
  named next. Both end in the same set of final states.
- Stable's client: 12 pairs looked slower at head (10 over 0.8 s, base 5). In 123 more: 103 to 101, median 1.26 s both.
- Control (guard always skips): caught by both probes, 6 of 6 seeds and every daemon case it ran in.
- Seed 2 of the random steps leaves three import results untaken at head and not at base. See note 1.

### 3. Gain: real, modest here

800 Vitest files, 20 tests each, one import, one equal, one half equal and one divergent worktree, 75 s window,
three runs on one machine each (52737941357). Steal 0 in all.

| | base | head | stable 0.1.812 |
|---|---|---|---|
| rows | 137,746 / 136,144 / 136,144 | 126,532 / 126,532 / 128,132 | 132,026 / 132,028 / 132,023 |
| MB written by the processes | 121.5 / 120.6 / 119.9 | 118.6 / 116.7 / 118.8 | 65.6 / 64.2 / 65.2 |
| `git check-ignore` children | 33 / 31 / 31 | 19 / 19 / 19 | 6 / 6 / 6 |
| CPU seconds | 6.73 / 6.78 / 4.09 | 4.93 / 5.41 / 3.28 | 8.39 / 8.85 / 5.14 |

## Notes (none blocks)

1. **Older, proven.** A file with a forced run in the queue is not looked up (`complete.rs`, `may_lookup`). If
   the import ends before the checkout is listed, nothing looks again and the queued run gives the result. A test
   of both orders, with and without a forced run, gives the same at head and base, three times each (52745549791);
   the run came within 0.5 s. In seed 2 the queue held second looks at failures, not an explicit request. The
   base escaped only because its look at the *start* of the import had begun a listing. Cost: a test run, no wrong state.
2. **Older, proven.** Seed 9 leaves two results of a peer's run untaken: one run of three at base, one of four at head.
   The harness does not post peer results as the daemon does.
3. **Older, proven, cause unknown.** A file without a result shows another key than a cold engine: seeds 105, 221 and
   437, at head and base.
4. **Older, proven.** A row can read `stale` where a full pass gives `queued` (base seed 225, head seed 415). Never a pass.
5. **Older, cause unknown.** A journal write fails with "query returned no rows": base seeds 138 and 240, head seed 114.
6. An import still writes 1.8 times the bytes of stable and three times its `check-ignore` children.

## What fits

- An upload writes maps, `checks`, `results`, `environments` and `imports`; never `test_file_keys`, `known_states`
  or `runs`. Keeping `verified` over it is sound, and it is only kept, never granted.
- `candidate` answers yes when the engine is not ready, has an edit, runs, or has an unconfirmed file, and is read
  in the same snapshot as the import mark. Lists learned from an import bypass it.

Probes: `probe/review-1199s-tests`, `-steps` and `-real`. Next: the 6c pair, then note 6 if bytes matter for stable.
