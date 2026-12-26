# Review of row 032-741: a restart keeps this worktree's own pytest results

**PASS** for `cc4d63a06adb7c768669dd11da735fac46bc4ba5`. 0 blockers, 3 should-fix (the release text, a code comment, one missing test), 5 notes. Reviewed 2026-12-26 on base `a9817378177f14285a06a5dafe17c731256e8754`, 3 commits.

I found no wrong pass that stable 0.1.812 refuses. I found one that the base refuses and stable gives (S1). The release text of 736 names it: "After the restart an older pass at that key can count again, as in the stable version." So it does not block.

## Checks

All Rust ran on boat.dev sandboxes, on clean clones of the exact commit. `git rev-parse HEAD` printed the commit and `git status --short` was empty before each group.

| Check | Result |
|---|---|
| engine `--test assembly`, filter `proof python pytest start_cut edit_first owed native quiet container`, ignored ones too | 163 passed |
| engine `--test assembly`, the other tests | 445 passed |
| CLI `--test cli`, filter `pruned`, ignored ones too (pytest here and in a container, node:test, Vitest, Jest) | 11 passed |
| `cargo fmt --check` | exit 0 |
| `cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings` | exit 0 |
| `registration::warm::a_new_worktree_runs_in_the_order_of_the_other_ones_times` | fails on the commit and on the base with the same extra `sets` field. Not from this row |
| CI | no run looked up for this commit. **Unverified** |

The TypeScript lint, typecheck and build were not run: the range changes no TypeScript.

## Required run 1: release builds, three ways to restart

Real release builds of the commit, the base and stable 0.1.812. pytest 8.4.2, Python 3.12, no container, two worktrees, 8 test files, one of them with a standing failure, default settings. Command: `r1.py`, 72 cases. After the restart it reads `status`, then `run --all --wait`, then `status`, counts the files that ran from the store, and compares with a direct `python -m pytest` in the same tree. The change is made in the first worktree while no daemon runs. "Update" means that the old version stops and a build of the commit with the next version number starts.

Files that ran in the first worktree up to the end of `run --all`:

| Changed while the daemon was down | commit: stop, kill -9, update | base: stop, kill -9 | stable: stop, kill -9 |
|---|---|---|---|
| nothing | **0, 0, 0** | 8, 8 | 0, 0 |
| a source file | 1, 1, 1 | 8, 8 | 2, 2 |
| `conftest.py` | 8, 8, 8 | 8, 8 | 9, 9 |
| one package more | 8, 8, 8 | 8, 8 | 9, 9 |
| a package at another version | 8, 8, 8 | 8, 8 | 9, 9 |
| Python 3.13 in place of 3.12 | 8, 8, 8 | 8, 8 | 9, 9 |
| an editable install, new version | 8, 8, 8 | 8, 8 | 9, 9 |
| an editable install, other code at the same version | **0, 0, 0: wrong pass** | 8, 8 | 0, 0: wrong pass |

- Every answer but the last line is that of pytest, in both worktrees. The unchanged second worktree ran 0 files on the commit and on stable, and 8 on the base.
- An update from the base's build to the commit gives the numbers of the first column. An update from stable runs everything once, because stable's keys differ.
- The last line is a known limit. The finder that a `.pth` file imports is in neither key. See S1.

## Required run 2: order and time

Real daemons, one worktree, 4 or 5 files, `r2.py`, 21 cases for each of stop and `kill -9` on each side. After each step `status` is compared with pytest.

| Case | Commit | Base | Stable |
|---|---|---|---|
| (a) the finder changes at the same key while the daemon runs, stop before, during and after the owed runs | right; the owed files run | right | wrong pass, also without a restart |
| (a) the same, `kill -9` during and after them | right | right | wrong pass |
| (a) the same, `kill -9` before all of them have started | **wrong pass, also after `run --all`** (S1) | `status` wrong, `run --all` right | wrong pass |
| (b) restart 0.3, 1.2 and 2.5 s into a run | right | right | right |
| (b) restart 0, 0.15 and 0.5 s into the first listing | right | right | right |
| (b) two restarts, 0 and 0.4 s apart | right, 0 files run | right, all run | right, 0 run |
| (c) edit and back, edit and undo within 0.15 s, branch switch and back, each 0, 0.2 and 0.7 s after the restart | right | right | right |
| (d) a failure from before the restart | told once in the old session, at most once in a new one; the fix told once in each | the same | the same |

In (c) `status --wait` of the base and of stable sometimes came back while files were still pending or stale, and said so. That is no wrong answer.

Random walks: `walk.py` of the 736 review with restarts seven times as frequent (edit, undo, switch, package added and removed, clean-up of old rows, restart, forced run; two worktrees). 8 seeds, 221 comparisons with pytest, 0 differ.

## Required run 3: one guard away at a time

Each copy ran the 163 engine tests and the 11 CLI tests of the first table. Where nothing failed, it ran the other 445 engine tests too. `cargo clean -p squeal-engine` after each restored copy.

| Removed | Tests that fail |
|---|---|
| the removal of files that the old daemon still owed | `restored::result_that_the_daemon_before_would_not_trust_needs_a_run` |
| `stands_at` in `keep_restored`, all of it | `restored::install_seen_to_change_at_its_key_needs_a_run_after_a_restart`, `restored::install_seen_to_change_at_another_key_needs_a_run_after_a_restart` |
| only `installs.one` | the same two |
| only `takes_stored_results` | **none** of the 608 engine tests and 11 CLI tests (S3) |
| only `is_current` | **none** of the same (note 1) |
| the compare of the known key with the index key | `restored::install_seen_to_change_at_its_key_needs_a_run_after_a_restart` |
| the `retain` line | **none** of the same (note 1) |
| extra: the line in `restore_inherited` (`writer.rs`) | `restored::result_from_before_a_restart_is_current_without_a_run`, CLI `restarted::a_restart_keeps_the_results_of_pytest` |
| extra: the call of `keep_restored` | 5 of `restored`, and the same CLI test |

## By reading

**"A run here that has replaced it since is as good."** True for a run here. The selection that such a run was sent with was published, and `key()` notes every published selection in `Installs` before `keep_restored` runs. If the install moved at that hash, `one` is false and nothing is attached, so the `settled` of the run stays and refuses it. `producer_ready` lets no selection into `complete()` that the published list did not have. So 694 holds.

For a run of a routed machine it holds for another reason: `takes_stored_results` is false for pytest there, so `keep_restored` never touches `ran` (733). See note 2 for the one way round it.

**Can it overwrite a `settled` that says otherwise?** Yes, by design. It writes over whatever is there at every publication, and only the key, `Installs` and the owed files hold it back. Outcomes that say nothing are refused later, in `trusted`.

**`restore_inherited`.** One caller, `Journal::start`, before the first step; a later call is an error. The rows are this worktree's own state rows whose verified producer is another worktree, so results that this worktree had already taken over. Each may stand by the same rule as in 736.

**A tentative or partial list.** Nothing is attached. A dormant list has no local selection, so `retain` drops its files first. A first part holds no pytest file, and files that are not listed stay in `restored` for the whole list.

**The removed and changed tests.** `seed_without_local_selection_cannot_settle_pytest` came with `5cffa394a1` (B2a). Its install does not change; it asserts only that a stored result without a selection is not current, and that a run makes it so. It protects the missing proof and nothing else, as the brief says. The harm behind B2a, a changed entry point, is in the key and is a case of `change_while_the_daemon_was_down_needs_a_run`. `start_cut.rs` moves the body of `Bed::stop` into `stored` without a change. `stored.rs` makes `finder` visible. `pruned/python.rs` makes a parameter of the text of `test_z.py`; its old caller passes the old text.

**Cost.** `keep_restored` goes over all restored files at every publication, and does so again when they are settled: `restored` never shrinks for pytest unless a file was owed. Each file costs two hash look-ups, one epoch compare and one path as text.

Measured with 3,001 pytest files, release builds, `pair.py`: commit and base by turns on the same used project, three times each. Each turn restarts the daemon, then makes 20 edits of one test.

| | Daemon CPU per edit | Median time from edit to answer |
|---|---|---|
| base | 366, 466, 412 ms (mean 415) | 2.02, 2.31, 2.10 s |
| commit | 404, 477, 480 ms (mean 454) | 2.00, 2.24, 2.29 s |

The means differ by about 40 ms of CPU per edit, less than the spread between turns, so it is unconfirmed. The waiting time does not differ. The work grows with the number of files: 10,000 files would then cost about 130 ms, by calculation. I did not run 10,000 files. A cheap way out, if it ever matters, is to skip a file whose `settled` already has the present selection.

## Should-fix

**S1, proven. The release text must say how often "after the restart" happens, and that `run --all` does not repair it.** Two cases, both with an install that the key does not show:

- The code behind an editable install changes at the same version while no daemon runs. `test_ed.py` fails in pytest. `status` says 8 current, `run --all` runs 0 files and does not name it. The base ran 8 and named it. Stable does what the commit does.
- The daemon sees such a change and starts to run the files again. `kill -9` comes when 3 of 5 have a claim in the store. The next daemon runs those 3. The other 2 keep the old pass, one of them wrongly, and `run --all` runs nothing. With `squeal stop` in place of the kill all 5 run. The more files wait, the more keep the old pass, for example when the machine goes down.

A daemon also exits by itself after 30 to 60 minutes without use (`daemon.unusedExitMinutes`, `daemon.idleExitMinutes`), so this restart is routine. Until this row `squeal run --all` after a restart was the way out for pytest here. Now it is `run --all --force`. The same holds for a failure whose cause was such an install: when it is repaired while no daemon runs, the failure stays after `run --all`, on the commit and on stable. `squeal retry <file> --reason environment` clears it on both. Fix: two sentences in "What Rust now takes over wrongly" of `research/pytest-takeover-736.md`.

**S2, proven. A comment says more than the code does.** `plan/evidence.rs`, `keep_restored`: "Never where the daemon before still owed a run". After a kill only files with a claim (`pending = 'running'`) are owed. Files that waited in the queue of the old daemon are written as `queued` only at an orderly stop (`handover`). Fix: say "still owed a run in the store", and name the kill.

**S3, proven. No test holds `takes_stored_results` for a restored result.** Without this condition in `keep_restored` all 608 engine tests and the 11 CLI tests pass. It is what keeps a pytest result of another machine from counting after a restart, since a routed pytest project has a local selection. The code is right today. In `stands_at` itself the condition is held for the look-up in the store, by `pytest_on_another_machine_takes_no_stored_result`, so point 7 of the task is met for the shared function. Whoever later gives `keep_restored` its own rule gets no red test. Fix: a restart in that same test file, `remote/routing/capacity/pytest.rs`: run there, `stored`, start again, and the file must not be current.

## Notes

1. **Two conditions in `keep_restored` are held by no test, and I found no harm without them.** `is_current`: a file with an input that a run still has to make is refused once more by `keyed`, and the index is fresh at that moment. In `stands_at` itself the condition is held, by `key_without_an_input_that_a_run_makes_is_not_looked_up`. `retain`: without it Vitest, Jest, node:test and container files get the empty selection that they have already. It saves work. The comment above it could say that it is there for the cost.
2. **Plausible, not shown: a routed lane that becomes local.** A pytest file of a routed machine falls back to the Python here, whose install has just changed, and the install changes back before the next listing. Its `ran` then refuses it. If the machine is taken out of the configuration while the same daemon runs, `keep_restored` writes over that `ran`. It needs four things in a row, and stable takes such a pass anyway.
3. **`status` was wrong in the same way before this row.** On the base `status` already called these results current after a restart; only `run --all` differed. The row makes the two agree, in the direction of stable.
4. **Two tests failed once each beside other load, and are not from this row.** `moved_keys::an_edit_during_the_run_cancels_it_and_goes_first` failed on the unchanged commit and then passed 5 of 5 alone, on the commit and on the base. `walks_again::an_edit_beside_an_open_run_loses_neither` ran out of time in the copy without `retain` and then passed 5 of 5 alone, with and without the line. It is a node:test case.
5. **An update from stable runs all pytest files once.** Expected, and in `research/update-736.md`.

## Not tested

- CI, and any full suite. The benchmark.
- An update through the real installer. The two versions were stopped and started by hand.
- A real container and a real second machine. Containers were checked by the CLI test with its stand-in for Docker only.
- macOS, other agents than Claude Code, coverage.
- The tests on Node 22.19: the sandboxes ran them on Node 26.13 with 22.19 as the peer.
- The case of note 2.
