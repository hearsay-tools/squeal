# Review of row 032-736, third look: pytest and container take-over on the newest code

**PASS** for `a2d0c4fd9ccb11cbd8f1892e94c339a0a481a39a`. 0 blockers, 2 should-fix (both in the release-note text), 6 notes. Reviewed 2026-12-26 on base `162a268a9f807cc1d5d6fa14978181d1d0467ff5`, 14 commits.

The brief named `d51346d56d` on `629df96db5` at first. The parent replaced it before any run started. `git range-diff 629df96db5..d51346d56d 162a268a9f..a2d0c4fd9c`: 13 commits equal, `310f1df2a5` differs in one context line of `tests/status_wait/pruned.rs`.

I found no wrong pass that stable 0.1.812 refuses, and no file that stops running. The first two rounds are in `runner-repairs-736.md` and are not repeated here.

## Checks

All on boat.dev sandboxes, on clean clones of the exact commit. `git rev-parse HEAD` printed the commit and `git status --short` was empty before each group.

| Check | Result |
|---|---|
| Node 22.19.0 first, engine `--test assembly` with `proof container python pytest` | 115 passed |
| the same, daemon `--test store_and_engine` with `registration::other_runners` | 19 passed |
| the same, CLI `--test cli` with `python` | 4 passed |
| daemon `remote::taken` (the tests of 663) | 7 passed |
| `cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --check` | **fails, in the base, not in this row** (note 1) |
| CI | no run found for this commit. **Unverified** |

The TypeScript lint, typecheck and build were not run: the range changes no TypeScript.

## Required run 1: release build beside stable

Real release build, two worktrees, pytest 9.2.0, Python 3.12, real Docker. Commands: `two.py rust,stable` (21 cases), `dock.py`, `dock2.py`, with pytest raised from 8.4.2 to 9.2.0.

pytest in the worktree:

| Second worktree | Rust | stable |
|---|---|---|
| `equal` | all taken, 0 runs, exit 0 | the same |
| `pkg-more`, `source`, `data-file-inputs`, `ignored-module`, `ignored-module-gone`, `ignored-gone-guarded`, `c-ext`, `c-ext-gone`, `conftest-ignored`, `learned-import`, `subprocess-script`, `outside-package-system-site` | runs, failure shown, exit 1 | the same |
| `dist-entry` | runs, failure shown, exit 1 | taken, wrong |
| `python-m-venv` | one run, exit 0 | the same |
| `pkg-content`, `egg-entry`, `pth-module`, `pth-outside`, `data-file`, `env-var` | taken, wrong | taken, wrong |

The last line is the list of known limits. None of these is in either key. The table is that of round 1.

In a container (taken / run):

| Case | Rust | stable |
|---|---|---|
| Jest, node:test, pytest: equal | 6 / 0 each | 6 / 0 each |
| Jest, node:test, pytest: one source changed | 5 / 1 each, failure shown | the same |
| Jest, computed import | 5 / 1 | 5 / 1 |
| node:test, computed import | 0 / 6, failure shown | 5 / 1 |
| pytest, equal `python -m venv` | 0 / 1, exit 0 | the same |
| pytest `pkg-content`, `pth-module`, `dist-entry`, `egg-entry` with a mounted environment | runs, failure, exit 1 | the same |
| `equal-nocmd` | taken | taken |
| `content-nocmd` | taken, wrong | taken, wrong |

## Required run 2: the new crossings

Command: `cross.py`, real daemons, four test files, pytest here and in a container. After each step it runs pytest itself and compares. It counts what the hooks tell in each session. In every line below the file ran where it must, and a failure was told exactly once.

| Crossing | Here | Container | stable |
|---|---|---|---|
| (a) stable's clean-up before the take-over | right | right | right |
| (a) the same, and the cleaned state had a failure | second worktree runs it, told once | the same | right |
| (a) clean-up after the take-over | the 4 files run again, then a failure and its fix told once each, in an old and in a new session | the same | right |
| (b) `squeal import`, equal install | 4 taken, 0 runs, `run --all` exit 0 | the same | right |
| (b) one package more | none taken, 4 run, failure told once, exit 1 | the same | right |
| (b) Python 3.13 against 3.12 | none taken, 4 run, failure told once, exit 1 | the same | right |
| (c) branch switch 0, 0.2, 0.6 and 2.5 s after the start, and with one package more at 0.2 s | right there and back, told once each | the same | right |
| (d) old rows dropped by the daemon's own cleaner (666), 6 keys to 4 | dropped files run | the same | not run |
| (d) the same with a failure in the second worktree | runs, told once | the same | not run |

For (d) `store.retentionDays` was 0.0001, so the cleaner took the rows at about 60 s.

Three extras:

- With `baseline.onStart: lookup-only`, (a) after the take-over and (c) are right. A failure that was cleaned away before the take-over is not told until somebody asks, on Rust and on stable. That is what the setting says.
- Random walks (`walk.py`: edit, undo, switch, package added and removed, clean-up, restart, forced run), each step compared with pytest. Rust here 119 comparisons, Rust in a container 76: 0 differ. Stable: 7 of 77 differ just after an install change, and are right 3 s later.
- A restart after a finder module changed at the same key: see S1.

## Required run 3: one guard away at a time

Command: `mut3.py`. Groups: engine `--lib facts`, engine `--test assembly` with `proof container python pytest`, daemon `registration::other_runners`, CLI `python`. `cargo clean -p squeal-engine` after each restored copy.

| Removed | Tests that fail |
|---|---|
| `!self.installs.one(..)` | `native::proof::stored::undo_after_an_install_change_at_the_same_key_needs_a_run` |
| node:test in a container | `facts::tests::listed::takes_stored_results`, `refused::a_computed_import_runs_here` |
| both lines of `probe.py` | the four of the next two rows |
| only `data` | `refused::an_environment_that_names_its_worktree_runs_here`, `refused::a_package_at_the_same_version_runs_where_the_environment_names_its_worktree`, `refused::an_egg_entry_point_runs_where_the_environment_names_its_worktree` |
| only the variables | `container::digest::a_variable_that_names_its_worktree_tells_two_apart` |
| `record_taken` | 3 in `native::proof::stored`, 3 in `registration::other_runners`, and the two CLI tests of import and of hooks after the clean-up |
| cell: pytest as a runner | `facts::tests::listed::takes_stored_results` |
| cell: pytest here | the same test |
| cell: container | the same test |
| extra: pytest on another machine | `pytest_on_another_machine_takes_no_stored_result` |
| extra: the branch for JS on a machine answers as the cell does | `remote::taken::a_pass_of_another_worktree_on_the_same_kind_of_guest_stands`, `remote::taken::an_own_earlier_remote_result_stands_again` |

Every guard is held by a test. The three cells are held only by the table's own test, because the product does not read them yet.

Two more tests failed in single runs beside heavy load, in copies whose change cannot reach them (note 6).

## By reading

**Paths to a stored result.** `WorktreeEngine::peer_results` in `complete.rs` is the only door. No new path goes round its guards:

- 719's second look only lifts the condition "the key has moved". The guards follow it.
- 764's rerun forgets the known key and owes a run. It does not ask for a look.
- 655's sets are read inside the same look-up.
- 760 and 762: the first part of a new worktree counts as cold and goes through the same block. pytest and containers have no partial listing.
- 713 only stops results from being accepted.
- The look-up for a sleeping machine starts only if all its projects are Vitest or node:test.

**`Host::takes_stored_results` and the cell.** The comment in `place.rs` is true. It is not quite enough: see note 2.

**The container stand-in in `home.rs`.** True. `observations.rs` passes `imports` through when present. node:test's adapter names them only for a complete closure, and Jest's adapter names none.

**The release-note text.** True on this code apart from S1 and S2.

## Should-fix

Both are sentences in "What Rust now takes over wrongly" of `research/pytest-takeover-736.md`. No code changes.

**S1, proven. "that costs runs, never a wrong result" is not true after a restart.** The text says that after an install that the key does not show, the stored results at that key are not used until the daemon restarts, and that this "costs runs, never a wrong result". Case, pytest here (`e-restart-on` in `cross.py`): the tests pass in state A of a source file and in state B. The code of a finder in site-packages changes at the same version, and `test_env.py` now fails. Rust shows that in state B. Restart the daemon, where state B is still right, and put the source back to state A: `status` says 4 current, exit 0, while pytest fails. Without the restart Rust is right. Stable has the same wrong pass, and has it before the restart too, so this is no blocker. In a container Rust is right, since the digest holds the finder's code. Fix: say that until the restart this costs runs, and that after it an older pass at that key can count again, as in the stable version.

**S2, proven in round 2 and still open. The one extra run after the update is not named.** pytest in a container runs all its files once after the update if the mounted environment names its worktree (`python -m venv`), or if one of the variables in the digest does. The research file has the measurement, the text for users does not. Fix: one sentence.

## Notes

1. **`cargo fmt --check` is red in the base.** `rust/crates/squeal-cli/tests/lifecycle/mod.rs:25`: `mod stable_alive;` stands before `mod remade;`. It came with the join of 713 and 769 and is not in `629df96db5`. `.github/workflows/rust.yml` runs this check, so CI will fail until it is formatted.
2. **Nothing at `Host::takes_stored_results` says that the cell differs.** The warning is at the cell only. Task 744 (`tasks/runner-contract-2.md`, line 6 of its table) sends a worker to `complete.rs` to ask the cells there. A blind swap costs runs, gives no wrong pass, and fails two tests of `remote::taken`. One sentence at `Host::takes_stored_results`, or in 744, is enough.
3. **The runner's own `takes_stored_results` decides nothing now.** All four runners say yes. The task file says that 736 or the first row after it removes the field. The comment is honest about it. Leave it to 744.
4. **Imports are not in the release-note text.** With 719, `squeal import` also counts for pytest and containers where the install is equal.
5. **The hook in a container takes 0.6 to 0.75 s once for a fresh result** on an idle sandbox, against about 0.1 s on stable. The base `162a268a9f` has the same times, so it is not from this row.
6. **Tests that fail only beside heavy load.** `container::container_node_test_uses_verified_image_host` failed twice on the unchanged commit at load 26, and passed 5 of 5 alone. `a_second_worktree_takes_over_node_test_in_a_container` and `listings::container_listing_is_saved` failed once each in a guard copy, and passed 5 of 5 alone on the unchanged commit. The second copy changed only a cell that the product does not read, and passed on another sandbox.

## Not tested

- CI, and any full suite.
- macOS and Podman.
- `keyMode: build-content` in this round. Round 2 has it.
- A real second machine. JS on a machine was checked through the tests of 663 only.
- The benchmark, and an update from a published beta on a used store.
- The stable side of (d). Row 666 is Rust's own cleaner, so I ran that case on Rust only.
- The last move of the commits onto the final head. The brief leaves it to range-diff and the tests.
