PASS e41074d218dd4ca4c3c319aa07825c87f99b9a66

# Joint review of beta.114 to beta.117

Range: `a25bbd8c8f` (beta.113) to `e41074d218` (the code of beta.117 without its stamp), all code outside `docs/`. The stamped commit is `08a2b5cdf1`. It differs from `e41074d218` by version strings only (43 files, 69 lines, checked by diff).

Rows: 701, 704, 735, 697, 737, 700, 711 and the test commits. 711 passed at `5ff4a28edf` (`row-711.md`). `5ff4a28edf..2c5f4ebb85` changes ten test files and nothing else.

The review looked for four things: a wrong test result; a failure or a fix that is not told, told twice or told to the wrong session; damage to files, store or computer; an upgrade or rollback that breaks. One blocking fault was found (B1, row 700). It is repaired in the range. None is open.

## For the landing

Land `e41074d218` plus the change of `6464cc9ea9`, as a cherry-pick of that one commit.

- Why: `scripts/check-private.ts` fails on `e41074d218`. `rust/crates/squeal-cli/tests/daemon/after_crash/refused.rs:21` holds the working directory key and the session id key in one line of made-up test data, and the check reads that as a session log. The job `Private material` of beta.117 is red for that reason alone. It would be red on main too.
- `6464cc9ea9` changes that test file only (3 lines in, 2 out). Applied on `e41074d218`, the check passes. Here it ran without the private denylist, which only CI has.
- **Do not land the branch of `6464cc9ea9`.** That commit does not sit on `e41074d218`. 19 other commits lie between, with product code of rows 691, 692, 699 and 702. This review did not read them.

## Blocking, repaired

### B1. A wrong pass of an older beta was told as current after the upgrade (row 700, proven at `2c5f4ebb85`, closed at `e41074d218`)

- Setup: `resolve.extensions` has `.web.mjs` before `.mjs`. One branch has `src/foo.web.mjs`, main has only `src/foo.mjs`.
- On beta.113: start on that branch (the test fails, rightly), switch to main, switch back. The key is the right one again, but the running Vitest still takes `foo.mjs`. It passes, and that pass replaces the failure under the right key.
- After the upgrade the first form of the repair showed that pass as current. It stayed after a restart and after `run --all`, which exited 0. Only `run --all --force` healed it. Deleting the file and putting it back gave the same. 11 of 11 ways on 113 led there.
- Stores of the stable 0.1.812 are not affected: 6 of 6 ways right. It keeps its wrong pass under another key.
- Repair: a Vitest project with an extension of several parts, in its own configuration or in any Vite environment, has a mark in its environment key. CI records carry the same mark.

What I ran on `e41074d218`:

| check | result |
| --- | --- |
| the 11 ways from 113 | right in 11 |
| the 6 ways from the stable | right in 6 |
| new, old, new again, with 113 and with the stable as the old one | right at each look at the new one |
| other projects from 113 | no test runs again, forward, back and forward |
| the marked project from 113 | runs once at each change of version, not at a restart |

From the stable every Vitest test runs again. That is not new: the adapter versions differ (3 and 4), and 113 does the same.

**CI records** (`ci record`, `ci export`, `import`, two projects in one repository):

| recorded by | repository | re-keyed for the daemon of the new build |
| --- | --- | --- |
| new build | with the mark | 10 of 10, environments equal |
| new build | ordinary | 12 of 12, environments equal |
| 113 | with the mark | 3 of 10: only the project without the mark. The other one is refused: `config fields longerExtensions differ` |
| 113 | ordinary | 12 of 12 |
| stable | both | none, the adapter version differs |

The two failing tests of the marked repository are left out by the export, as before. The key of a new record equals the key of the daemon's own run.

## What I ran

On a sandbox of my own (8 vCPU), in real repositories with Vitest 5.0.3, node:test and pytest 8.3.4, on Node 24. The hash of `/proc/<daemon pid>/exe` was compared in the runs.

| build | sha256 of `bin/squeal` |
| --- | --- |
| `e41074d218`, my release build | `6c7c05a3ea1d...` |
| `2c5f4ebb85`, my release build | `a286b86af950...` |
| beta.115, the package from CI | `d04b841723fd...` |
| beta.113, my release build | `2671ab33a254...` |

The product code of `2c5f4ebb85` and `e41074d218` differs only by the mark of row 700.

### Row 700, forced

One bed with two Vitest projects, compared with a plain Vitest run after each step. 44 looks: a new, deleted or renamed file with one or two more parts, an index file, a file beside a folder, an alias, a dynamic import, a branch switch, a change 0.05 to 1 s into a run, a change with no daemon running.

| build | looks with a wrong result |
| --- | --- |
| `2c5f4ebb85` and `e41074d218` | 0 |
| beta.113 | 14 |
| stable 0.1.812 | 15 |

### Row 704, a case of my own

A run ends inside the listing that a change started. It ran in the engine's own test bed, one step at a time: 160 rounds for node:test and 160 for Vitest. The change is a commit, an edited test, a new test or a deleted test. 40 points of the listing for each.

- With the repair in `scan/cache.rs` taken out: the node:test case fails with `duplicate test closure`, 3 of 3 runs. So does the repository's own test, each time.
- With the repair: both pass, and all 80 new test files got a result.
- The Vitest case passes on both. It shows no harm, and it does not show the fault.
- In a real repository with the real daemon, 70 rounds showed no difference between 113 and 117. The window is too short there.

### Row 701

Eleven kinds of change below `node_modules` (install of a new and an old version, a repointed link, a workspace source, a source in `src/node_modules`, a package removed and put back, an edit by hand), with the folder ignored, shown to git and committed. Nowhere worse than the stable. Both miss an edit by hand and a repointed link without an install.

### Rows 735 and 697

`run --all`, a group, named files and `--force`, with edits, new and deleted tests, commits and config changes during the run. About 100 rounds on beta.115 and 44 on `2c5f4ebb85`. No wrong verdict. In one round of beta.115 the driver wrote its edit as the command ended. That is a race of the driver.

Runs without a verdict in the same script: 3 of 44 on `2c5f4ebb85`, 18 of 43 on 113, 10 of 39 on the stable. The three were all `--all --force` with `daemon refused the request (Invalid)`: the tree moved between the read and the request. 113 has the same three.

### Row 737

A runner killed in the middle, for Vitest and for node:test. The file is `UNKNOWN` with a reason, also after a forced run, where 113 said nothing. The reason goes after a good run.

### Random rounds

The script and the comparison of `cursor-113.md`, part A: two worktrees, two sessions, every test compared with its runner after each round, and the last word told compared too.

- Beta.115, the package from CI: 149 rounds, no fault.
- `2c5f4ebb85`: 143 rounds, no fault.
- `e41074d218`: 70 rounds, no fault.

The beds with pytest and the ones without are both in each number.

### Upgrade and rollback

113, 117, stable, 117, with failures on record and rounds after each step. After each step the failures on record equalled the runners, and `PRAGMA integrity_check` said `ok`. With the daemon of 113 still alive, 117 refuses, says so at SessionStart and names the way out.

### Tests

- `test/keys/key-format.test.ts`, `test/keys/validity/adapters.test.ts`, and `structural`, `ci-record` and `longer-extensions` of `test/runners/vitest/`: green at `e41074d218`. The first one was red at `2c5f4ebb85`, because no case ran eight changed lines of `affected.ts`. The new cases close that.
- `longer_extension` in `squeal-engine` (3) and `longer_extensions` in `squeal-ci` (1), with the ignored ones: green.

## CI, by job

**Beta.117, `08a2b5cdf1`:**

- `CI` (51859470077): green in all jobs, Node 22 (1 to 6), Node 24 and Node 26.
- `Rust parity` (51859469979): green in all jobs. In the job `CLI parity and engine` I read by name: all 10 tests of `project_node` (red in the landing of 113), `a_run_ends_in_any_step_of_a_listing` (704), and the three `longer_extension` tests (700).
- `Rust release bundles` (51859470100): green for all four targets.
- `Rust` (51859469950): `Cargo (ubuntu-24.04)` and `Cargo (ubuntu-24.04-arm)` green. `Cargo (macos-26)` still ran when I wrote this.
- `Private material` (51859470075): red, for the reason under "For the landing".

**Before it, by the names of the failed tests:**

| beta | red | cause |
| --- | --- | --- |
| 114 | `Cargo (macos-26)`, 8 tests | the timing tests below |
| 115 | both Linux jobs of `Rust`, 1 test: `native::proof::unresolved::a_file_that_runs_again_after_a_time_limit_is_not_unknown` | the test, not the product; repaired in `dde49f4b9c` |
| 115 | `Cargo (macos-26)`, 9 tests | the timing tests below and the one above |
| 116 | `CI`, `Node 22 (1/6)`: the key-format test | the missing case of row 700; closed in `d050cb4e33` |
| 116 | both Linux jobs of `Rust`, the same 1 test as 115 | the same |
| 116 | `Cargo (macos-26)`, 11 tests | the timing tests below, the one above, and `a_result_in_the_last_second_settles_the_wait` and `a_thread_that_dies_at_every_start_is_tried_less_and_less_often` |

The macOS job is red on each of 114, 115 and 116, and in the landing of 113, mostly with the same tests: `everyone_who_waits_for_a_lock_gets_it_and_a_commit_keeps_it`, `a_slow_plain_status_still_settles_a_result_in_the_last_second`, `an_expensive_first_refresh_that_moves_still_leaves_a_whole_plain_pass`, `a_removed_linked_worktree_is_named_and_retired_with_its_clone`, `busy_renews_one_place_without_claiming_then_a_stage_runs_the_pass`. Not looked into. So CI does not prove macOS.

## By reading only

All product diffs of the range. No fault found beside B1.

## Not tested

- macOS and arm64. A real agent. Other harnesses.
- `install.sh` and its `--rollback`.
- Jest, containers, runs on another machine, the slow tier, very large repositories.
- Resolvers of plugins that add longer names without `resolve.extensions`.
- The full daemon and CLI suites. They are read from CI.

## Notes

- **Imported CI results do not save a run in the Rust daemon** (older than the range, proven on 113 and on `e41074d218`). `squeal import` re-keys them to the daemon's own key, and the daemon runs the tests all the same. With `lookup-only` they stay `unknown`. The stable shows all 12 of the same files as current with no run at all. The result is right, only the work is lost. Row 663 is about the same gap for remote runs. Tried with `squeal import` only, not with results fetched from CI.
- After a change of version, 113 and the new build do not find each other's older results of a marked project in the store. They run those tests once more each time.
