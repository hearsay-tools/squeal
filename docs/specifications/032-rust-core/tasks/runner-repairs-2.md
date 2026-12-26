# 032-741: a restart keeps this worktree's own pytest results

Worker: @3118.11. Base: `a9817378177f14285a06a5dafe17c731256e8754` (part 140 of the beta line; row 736 is part 138). Shape: repair, red test first. A wrong pass is possible here, so it gets its own review.

## The fault

After a daemon restart, and so after every update, `status` calls this worktree's own pytest results current, but the next `run --all` runs all of them again: 6 of 6 and 10 of 10 files ([update-736.md](../research/update-736.md)). Stable runs none. Status and `run --all` must agree.

Cause as far as it is known: a result that a scan of the store brings back has no local selection in `Entry::settled`, so `Inventory::trusted` refuses it (`assembly/plan/evidence.rs`, the comment at its top says so). Since 736, a result of another worktree at the same key is trusted through `record_taken`, with `Installs::one` as the guard. So an own stored result is trusted less than one of another worktree at the same key.

## Direction

An own stored result that the restart brings back at the key of this inventory counts as a taken one does, through the same guard. No new column, no change in `squeal-store`, the wire format or the key.

Check this first and stop with a report if it does not hold:

- What `seed_without_local_selection_cannot_settle_pytest` protects, from its commit and its row. If it protects more than the missing proof, say what.
- That a key which waits for a listing (a tentative or partial inventory) attaches nothing.
- That a routed result (another machine) and the `ran` proof of 733 keep their meaning.

## Acceptance

1. Red first: after a restart with an unchanged environment `run --all` runs no pytest file that status calls current, in one worktree and with a second one.
2. An install that changed while the daemon was down, and that the key shows (one package more, a new version, another Python), makes the files run. So does a changed source file or `conftest.py`.
3. A failure from before the restart is still told as failed, and once; its fix is told.
4. An unknown result, a result without states and a timeout do not count as current.
5. After an install that the key does not show, seen by this daemon, nothing at that key is used again (736's guard); after a restart it can be, as in stable. The release text of 736 already says that.
6. Containers, Vitest, Jest and node:test behave as before the change: name the test that shows each.
7. Each guard you add or widen is taken away once, and a test fails.
8. Release build beside stable 0.1.812 on boat.dev: a pytest project with 10 files, restart, status, `run --all`, for an unchanged and a changed install.

## Rules

Files: `assembly/plan/evidence.rs`, its callers in `assembly/`, and their tests. Protected without a word from @3118: `squeal-hooks`, `squeal-store`, `squeal-scheduler`, `squeal-wire`, Cargo profiles and dependencies, benchmark cells. Rust builds only on boat.dev; delete the sandboxes. Tests on Node 22.19 and 26, clippy, `cargo fmt --check`. No board edit, no push. Report the commits, each acceptance point with its test, and what was not tested.
