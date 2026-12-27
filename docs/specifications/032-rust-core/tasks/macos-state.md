# The Rust Squeal on macOS, 2026-12-26

Usable: beta.232 ran a whole user scenario twice on Apple silicon, with Vitest and with node:test, and told no wrong result.
Not installable: no published beta checked holds the Mac files, so the installer ends with a 404 and changes nothing.
Broken: at least five faults in the product, three of them (a deleted temporary folder is not noticed, a hook that gave up keeps its place in the queue, an old daemon does not see that its version was deselected) in this list, two more in the correction below, and one missing part (an idle daemon never sleeps, about 1.4% of one CPU).
It takes: uploading four files that CI already builds (list below), then about three small repairs, none of which blocks a beta.
The Rust tests: of those that ran, 5,185 pass, 49 fail and 4 hang on macOS; 38 of the 49 stay after a second run with fresh bundles. About 130 engine tests did not run in that count (see below). Most failures are faults of the tests or slow timers of the runner.

All runs were on GitHub's `macos-26` runners (macOS 26.7.3, Apple silicon). Not tested: an Intel Mac, a real desktop Mac, Codex, pytest and Jest in real use, a large repository.

## What a beta needs to carry the Mac packages

The build is done already. "Rust release bundles" (`rust-release.yml`) builds, signs and smoke-tests four packages for each `cand/**` push that touches Rust. Run 52015204804 for beta.232 took about 6 minutes for each Mac package.

1. Wait for all four `Bundle (...)` jobs of the run for the exact release commit, not only the Linux ones.
2. Download two more artifacts from that run: `squeal-darwin-arm64` and `squeal-darwin-x64`. Each holds `squeal-<platform>.tar.gz` (about 17 to 18 MB) and `squeal-<platform>.sha256.json`.
3. Check each one as for Linux: `pnpm exec tsx scripts/package-rust-bundle.ts --verify --archive <tar.gz> --descriptor <sha256.json>`. The descriptor must name the release's version and commit. A package from another commit is refused by `install.sh`.
4. Add these four files to the `gh release create` or `gh release upload` command, under the same names, before the release is public. A release then has eight files: `squeal-{linux-x64,linux-arm64,darwin-arm64,darwin-x64}.{tar.gz,sha256.json}`.
5. After publishing, run the installer once on a `macos-26` runner: `sh install.sh --prerelease --version <beta> --yes`.

`install.sh` and `squeal update` need no change: both know the two Mac platforms, look for exactly these names, and installed the package of beta.232 here from a local folder (`SQUEAL_RELEASE_SOURCE`).

Signature: outside `main` the package has only an ad-hoc signature. That is enough for an install with `curl`, which was tested on the runner. A package that somebody downloads with a browser may be stopped by macOS; that was not tested.

Intel: the `darwin-x64` package is built on Apple silicon and its smoke test runs through Rosetta if the runner has it. Nothing else of it was tested.

## Real use

Stable 0.1.812 installed as a user does, then beta.232 over it, back to stable, and the beta again. Real hook commands, 100 test files, two worktrees. "Told" is the time from the edit to the message.

| Step on macOS | node:test, stable | node:test, beta | Vitest, stable | Vitest, beta |
|---|---|---|---|---|
| Install or switch | 6.9 s | 1.1 s | 6.5 s | 0.8 s |
| Broken edit told, median / slowest of 20 | 1.21 / 2.68 s | 0.65 / 1.24 s | 0.91 / 2.15 s | 0.84 / 1.60 s |
| Repair told, median / slowest of 20 | 0.78 / 1.41 s | 0.61 / 0.91 s | 0.57 / 0.82 s | 0.72 / 0.95 s |
| Edits not told, of 40 | 0 | 0 | 0 | 0 |
| All 100 current after a branch switch | not in 45 s | 9.5 s | not in 45 s | 6.5 s |
| Wrong results against the plain runner | 1 | 0 | 2 | 0 |
| Memory at rest, two worktrees | incomplete | 217 MB | incomplete | 318 MB |
| Processes left after `squeal stop` | 1 | 0 | 1 | 0 |
| Rollback to stable, then beta again | works | works | works | works |

The wrong results of stable in the Vitest column are one in its first phase and one after the rollback.

| The same on Linux | node:test, stable | node:test, beta | Vitest, stable | Vitest, beta |
|---|---|---|---|---|
| Broken edit told, median / slowest | 0.44 / 0.48 s | 0.41 / 0.64 s | 0.41 / 0.43 s | 0.55 / 1.50 s |
| Repair told, median / slowest | 0.25 / 0.26 s | 0.27 / 0.45 s | 0.24 / 0.24 s | 0.53 / 0.56 s |
| Memory at rest | 577 MB | 202 MB | 542 MB | 338 MB |

The node:test columns for Linux are from the first run (52018809162), all others from the second (52024165671). In the first run on macOS the beta had a median of 0.76 s and 0.56 s, stable 1.20 s and 0.79 s, with the same pattern of results.

| Hook time on macOS, node:test, median / slowest | Stable | Beta |
|---|---|---|
| Session start | 116 ms | 249 ms |
| Before a tool | 93 / 173 ms | 31 / 68 ms |
| After a tool | 112 / 520 ms | 36 / 397 ms |
| Stop | 143 ms | 440 ms |

First pass of the beta with an empty store (100 files, node:test): 19.0 s on macOS, 6.3 s on Linux. The second worktree was current after 0.5 s and 0.3 s.

CPU at rest on macOS, two worktrees: 0.85 s in 60 s. On Linux it was below the 1 s that `ps` shows.

Not a macOS finding, or not measured well:

- After `squeal stop` in a worktree, a new session start does not start the daemon there; the next edit does. The message says so. Both platforms do it.
- The Stop hook with a test that just broke: the check of the script saw no message within 20 s in the long phases, for both versions on both platforms. In some short phases the Stop told it. The script may read it wrongly, so nothing is concluded.

### `squeal update --prerelease` today

| From | macOS | Linux |
|---|---|---|
| Stable 0.1.812, `squeal update --prerelease` | "usage: squeal update", exit 2 | the same |
| `install.sh --prerelease`, published beta.225 | `curl: (56) ... 404`, exit 1, nothing changed | installs |
| beta.232, `squeal update --prerelease` | names its own version as the target and asks; without a terminal it needs `--yes` | the same |

The 404 is a poor message: it does not say that the release has no Mac package.

### Why stable did badly on the Mac

Its log says it: the daemon ends with "@parcel/watcher, the macOS watcher backend, could not be loaded". The plugin does not carry this package; it uses the one of the project, if the project has it. This project has none, so the daemon starts at a hook, runs a little and ends. After the rollback stable settled every step, also in a project without the package; why was not examined. The two passes that stable told for a broken `t50` fit an ended daemon; the old failure of `t4` after the rollback was not examined.

## The Rust tests

Runs 52018620013 (all parts), 52024432577 (the failures again, macOS and Linux) and 52025238187 (the remote part of the engine, whose first run stopped at a hang).

| Part | Pass | Fail | Hang |
|---|---|---|---|
| CLI | 688 | 8 | 0 |
| All other crates | 3,422 | 10 | 0 |
| Daemon with Node: boundary, state, rest | 686 | 20 | 0 |
| Engine with Node, without the remote part (not complete) | 212 | 10 | 0 |
| Engine, remote part | 160 | 1 | 4 |
| CLI waits and kit | 17 | 0 | 0 |
| All | 5,185 | 49 | 4 |

Correction, 27 December: the part "Engine with Node, without the remote part" was not complete. Its program ended itself (SIGABRT) in `missed_names::a_link_that_cannot_be_followed_hides_no_name` after about 206 of 336 tests, and the script did not say so. Run 52027796007, at 0481f01799 with the first repairs, ran that program to its end: 379 pass, 9 fail. It found more:

- Product: a new file in a nested Git repository that a test lists is not told on macOS (`nested_repository::vitest_has_the_same_answer`). The old result stays current until the next full pass, up to 30 s.
- Product: a test that lists the root of the worktree is refused if an ignored entry comes or goes there meanwhile (3 `root_names` tests). It runs up to three times and can stay without a result. No wrong pass.
- Tests: `nice` (3), `scratch::what_git_does_not_name...`, `keying odd_reads::a_module_behind_a_link...`, `connect::transport::loss::stdout_eof...`.

Of the four that hang, three read `/proc` (below). `...ends::a_backlog_cut_reaches_routed_vitest_as_a_stop` hung once in the whole part and passed three times alone. A hang ended that part again, so some of the `remote::routing` tests after it have not run. The one failure there, `walks_again::an_edit_beside_an_open_run...`, passed three times alone.

The first run used the bundles committed at 238a33921c, which are older than its source. Six failures came from that alone and pass on macOS after `pnpm run build`: both `missed_imports` tests, `memory::a_node_test_file_that_is_ended...` and three of `ci::record`. The other failures were run again on macOS and on Linux with fresh bundles: every one of them passes on Linux.

### Faults of the product

| Tests | What happens | What a user sees | Repair |
|---|---|---|---|
| `lost_temp::a_node_run...`, `lost_temp::a_vitest_run...` | A deleted folder is found by its link count, which must be 0. Measured: macOS says 2 (`assembly/drive.rs:83`, `assembly/logs.rs:64`, `registration/temp.rs:61`) | If something deletes Squeal's temporary folder during a run, a test can be told as failed for that alone | Compare the folder at the path with the open one, small |
| `socket::places::a_hook_that_gave_up_takes_no_place` | The daemon asks `poll` for hang-ups with no events named. Measured: macOS then says nothing (`socket/desk.rs:199`) | Only with more hooks at once than places: calls of ended hooks still take a place | Ask for input too, or another check of the peer, small |
| 8 of `registration::handle::rests`, `registration::drive::quiet::an_edit_states...` | The macOS watcher has nothing that can end a sleep, so an idle owner never sleeps (`fsevents.rs`, `input()` is `None`, on purpose) | About 1.4% of one CPU at rest for two worktrees | A pipe that the watcher's callback writes to, medium |
| `ps::native::a_daemon_started_by_the_link...` (new) | The daemon runs as `native/current/bin/squeal`; on Linux it is `versions/<version>/bin/squeal`. `launch::selected` checks only the second form | After a switch that left it alive, an old daemon does not see that it is no longer selected. Shown by a test (run 52027801459); every switch in the real use stopped it | Resolve the path of the program, small |
| `confirmation_consumes_only_pre_pass_hints`, `registration::live::linked_backlogs_race...` | macOS reports a change later, also one that Squeal has already read. The second test shows a test file that ran twice | Probably a needless second look or run, no wrong result. The cause is from reading, not proven | Open |

### Faults of the tests

| Tests | Why they fail on macOS |
|---|---|
| `known_reads` (2), `lanes` (2), `discovery::busy::edit_lists...`, `discovery::busy_controls::a_reload...`, `...ends::a_shutdown_leaves_nothing_of_a_jest_run_there`, `session_use::a_session_of_a_dead_agent...`, `journal::cost::publications` | They read `/proc`. Three of them then hang the whole test program |
| `lifecycle::store::everyone_who_waits...` | The temporary folder is reached through a link (`/var`), which SQLite refuses here |
| `scratch::live::a_runtime_folder...` | The temporary path is too long for a socket, so the folder is rightly not used |
| `hold_exec::...a_pool_folder_that_only_we_could_write...` | A new folder has a shared group on macOS, so the refusal is right |
| `user::refusal_tests::a_socket_is...` | It expects the Linux error for opening a socket |
| `registration::commit::a_paused_rebase...` | `sed -i` needs another form on macOS |
| `lifecycle::stable_alive::a_hook_that_dies...` | On macOS an accepted socket keeps the non-blocking mode of its listener |
| `ps::native` (2) | The binary is started through a link that looks like an installation which is not selected. So the same cause as the unseen version switch above. Run 52027801459 shows that one: a daemon started by the link still ran 30 s after the link had moved |
| `pytest::interpreter::a_shim...` | Python from Homebrew names itself, not the shim |

### Timing on a slow runner

The runner delays timers to save power (timer coalescing). With `sudo sysctl -w kern.timer.coalescing_enabled=0` a sleep of 25 ms takes 25.1 ms. As it is, a sleep of 5 ms takes 20 ms and one of 25 ms takes 60 to 73 ms; `/bin/sh` starts in 6.6 ms. On the Linux runner: 5.1 ms, 25.1 ms and 0.6 ms.

| Tests | Seen |
|---|---|
| `bounds::owners_polling_every_25_ms...` | 21 turns where more than 50 are expected |
| `status_wait::boundary::a_slow_plain_status...`, `status_wait::movement::an_expensive_first_refresh...` | The result is stored 0.1 s too late, or a call runs out of time |
| `fast::live::moved` (2) | No answer within the 1.8 s of a Stop |
| `boundary::live::reread::a_tool_hook_compares_once...`, `...quiet::a_result_that_lands...` | One comparison less, one reading more than counted. Timing is likely, not proven |
| `run::repairs::departed_claim...`, `registration::faults::moves` (2), `before::races::a_withdrawn_key...` | Failed in the first run, passed in the second |

### Not explained

- `lane::close::eof_without_exit_is_not_enough`: the end of a remote peer that closed its output is taken as a clean end. It failed at beta.140 too.
- `container::bytecode::an_edit_within_a_second...`: no bytecode is kept. The results in the test were right.

### Against beta.140

Of its 11 failures 8 are here again. `update::removed::a_removed_linked_worktree...`, `status_wait::pace::a_result_in_the_last_second...` and `store::a_store_locked_past_the_budget_is_busy` pass now.

The `hook_process` program has no test on macOS at all: all of them are built for Linux only.

The old rows: 477, 484, 488, 505 and 506 are the short `status_wait` limits; two of those tests still fail, and the slow timers of the runner explain a part. 478 and 485 (update and rollback) hold: the rollback works in the real use. 499 (one test at a time) is still needed.

## clippy

At 238a33921c it stops at `Repo::stable` in `tests/update/live.rs:63`, before any test. It stops at the first crate with an error, so more can follow. The next large candidate has that repair. Its CI run 52024407719 at 20530550a8 still failed in the clippy step, on Linux too.

## To get a useful Mac job

1. Make clippy not stop the tests: a job of its own, or tests first.
2. Build the bundles before the ignored tests.
3. Replace the `/proc` checks in the tests, first `discovery::busy::alive`, which hangs the program.
4. Split the tests as this branch does: eight jobs, 10 to 60 minutes each, all at once.
