PASS adbcb87187

**0 blockers.** The third repair closes the stop race in the reviewed range. No blocker was found in the stop path, the marked-process cleanup, or the runner-loss path.

## Required runs

1. `squeal stop` beside an open run with a marked detached server: the targeted wire regression passed 20/20; one isolated release-build CLI probe also returned success, ended the marked child, preserved an unmarked process, and interrupted the open run.
2. A settings change beside an open run with a marked detached server: not completed as a 20-run sandbox loop before the rented sandbox was paused.
3. `squeal update` beside an open run with a marked detached server: not completed as a 20-run sandbox loop before the rented sandbox was paused.
4. `a_child_of_a_run_whose_runner_died`: passed 40/40 with the ignored targeted regression.

## Verification

The candidate is `adbcb87187`, with the repair in `30bd39043f` and `adbcb87187`. `AFTER_CLOSE` is four seconds. The host is killed first; marked leftovers are ended next; sweeps are joined; only then does the stop inspect remaining processes. `Mark::end_all` handles all open run marks in one hurry pass, and the compile-time assertion covers the combined cleanup budget.

Commands and results:

| Command | Result |
| --- | --- |
| targeted wire regression for the stop race | 20/20 passed |
| `leftovers::a_child_of_a_run_whose_runner_died --ignored` | 40/40 passed |
| `pnpm run build` | exit 0 |
| `cargo build --release -p squeal-cli` | exit 0 |
| isolated release CLI stop probe | exit 0; marked child gone; unmarked process alive; open run interrupted |

The settings and update loops remain unverified because the rented sandbox was paused at the human's request before those runs could start. No blocker was observed in the available evidence. No container cases were exercised in this half.
