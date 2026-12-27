# Row 032-981: from an edit to its message, all runners beside stable

Goal (D18): at most 1.1 times the time of stable 0.1.812. What the two repairs rely on is in [edit-speed-981-invariants.md](edit-speed-981-invariants.md).

## Result

Commit 76bf01c692 (both repairs merged), GitHub run 52041186578, outside containers, 30 test files, coverage on. Median ms from the edit to its message, three rounds, 60 edits per cell, beta / stable:

| | 1.5 s between edits | next edit at once |
|---|---|---|
| Vitest | 439 / 417 (1.05) | 498 / 420 (1.19) |
| node:test | 310 / 340 (0.91) | 314 / 349 (0.90) |
| Jest | 392 / 392 (1.00) | 415 / 403 (1.03) |
| pytest | 380 / 351 (1.08) | 381 / 354 (1.08) |

With coverage off: Vitest 0.98 and 1.08, node:test 0.83 and 0.86, Jest 1.06 and 0.86, pytest 1.10 and 1.07.

Each runner has a machine of its own, so compare only within a row. Vitest without a pause was 1.14 in run 52034663019, on another machine.

## Causes and repairs

1. pytest walked all imports again for every listing, and asked Python for its version each time. Now the walk is kept while nothing moved, and the version is asked again only if the program changed.
2. pytest was listed again after every run. Now a listing that still stands is kept.
3. An edit cut Jest's confirmation run, and with it the warm worker. A run that ends within a second may now end.
4. The owner of a worktree looked every 5 ms while a write or an answer was open, about ten times for an edit. Now the end of a write and each answer wake it. This took 15 to 52 ms off each of the eight cells of run 52034663019, with at most 3 percent more or less processor time for 20 edits.

The first three are part one (e2e6ad7fd7), the last is part two (6b18f530ca).

## Known and left

Vitest is at 1.14 to 1.19 when the next edit comes at once after the message (coordinator, 2026-12-27). Seen in a trace of part one: the listing waits until the cut confirmation run has ended, about 31 ms, and its result is saved before the edit's run may start, about 12 ms. Inferred only, not traced: work for coverage is still busy right after a run, as breaks are slower as well with coverage on (488 / 422) and not with it off (402 / 405).

With three worktrees edited together, part two gains nothing for Vitest and Jest. There the beta was between 0.88 and 1.04 times stable.

## Are coverage records saved?

One local look, one cell for each runner and side: 10 test files, four edits, coverage on, then the rows of `coverage` in `code.sqlite`.

| | beta 76bf01c692 | stable |
|---|---|---|
| Vitest | 14 of 14 result keys | 14 of 14 |
| node:test | **0 of 14** | 14 of 14 |
| Jest | **0 of 14** | 14 of 14 |
| pytest | 0 of 14 | 0 of 14, stable takes none either |

So in the beta the checks for complex and for uncovered code stay `unknown` for node:test and Jest, while stable judges them. In stable, 30 uncovered functions fail in the Jest project that the beta does not report. The runs pay for coverage all the same, about 155 ms per Jest edit and 15 ms per node:test edit.

The cause is `retain_coverage` in `squeal-engine/src/assembly/host/events.rs`, which keeps the payloads of Vitest only. Row 726 repairs both runners (2f7390899e, 4f507702b3). It was not in 76bf01c692. Measure again once it is in: saving the records may cost node:test and Jest time after a run, as it seems to for Vitest.

## Not measured

Containers (another worker), large projects, speed on macOS, lanes on another machine.

## Tools

On the branch `cez/60735288-speed-pytest-bench`, in `bench/runners`: `edits.mjs` with `COVERAGE=on|off`, `WAKES=1` and `WT=<worktrees>`; `coverage-rows.mjs` counts the records; `compare.mjs` prints the tables. A push that changes `speed.json` starts the measurement.
