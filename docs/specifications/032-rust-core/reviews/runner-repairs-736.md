# Review of row 032-736: a second worktree takes over pytest and container results

## Second round

**PASS** for `f3cc406139595380fea474929a7da15d8e4ca19d`. 0 blockers, 0 should-fix, 2 notes. Reviewed `git diff c5e9ae53da..f3cc406139` only, 2026-12-25. The first round, below, stands for the rest.

B1 is repaired, and so is the second gap that the worker found. S1, S2, N1 and N3 are done. After the repair I found no input that stable keeps raw and Rust still replaces.

### Required run 1: the two gaps, real Docker, release builds

"Before" is `c5e9ae53da`. "Taken" means inherited, with no run in the second worktree.

| Second worktree | stable 0.1.812 | before | `f3cc406139` | pytest there |
|---|---|---|---|---|
| `pkg-content` | runs, failure, exit 1 | taken, wrong | runs, failure, exit 1 | fail |
| `egg-entry` | runs, failure, exit 1 | taken, wrong | runs, failure, exit 1 | fail |
| `equal-nocmd` | taken | taken | taken | pass |
| `content-nocmd` | taken, wrong | taken, wrong | taken, wrong | fail |
| `PYTHONPATH=<worktree>/src` in the image, another package layer, `build-content` | runs, failure, exit 1 | **taken, wrong** | runs, failure, exit 1 | fail |
| the same with `PYTHONPATH=/image/src` (control) | taken, wrong | not run | taken, wrong | fail |

The last row is what `build-content` says of itself: the image is not in the key.

### Required run 2: the other runners

`dock.py`, six files each, taken / run in the second worktree. All numbers are those of the first round, and stable's.

| Runner in a container | equal | one source changed |
|---|---|---|
| pytest | 6 / 0 | 5 / 1, failure shown |
| node:test | 6 / 0 | 5 / 1, failure shown |
| Jest | 6 / 0 | 5 / 1, failure shown |

An equal mounted `python -m venv` is now 0 / 1, exit 0, as on stable (1 / 0 before).

### Required run 3: without the new lines

Three clones of the exact commit, one change each in `probe.py`. Engine groups `container`, `proof`, `python`, `pytest` and daemon `registration::other_runners`.

| Change | Failing tests |
|---|---|
| the new lines removed | all four below |
| only `data` removed from `named` | `an_environment_that_names_its_worktree_runs_here`, `a_package_at_the_same_version_runs_where_the_environment_names_its_worktree`, `an_egg_entry_point_runs_where_the_environment_names_its_worktree` |
| only the variables removed from `named` | `a_variable_that_names_its_worktree_tells_two_apart` |

So each half has a test of its own.

### Attempts to break `here in v`

First `probe.py` itself, before and after, in the image: 108 combinations of value, variable and folder name, and five forms of `pyvenv.cfg`. The digest of two worktrees is equal exactly where the raw text is equal, in every combination. Then the ones marked "Docker" on the real build beside stable, each with a package layer that differs.

| Form | Result |
|---|---|
| the worktree's path without a slash at the end, alone or in a list | refused, before too: `<worktree>/` never matched it (Docker) |
| in single or double quotes, after `=`, after a new line or a backslash, twice | refused (quotes: Docker) |
| through a symlink | refused, before too (Docker) |
| each of the seven variables | refused |
| folder with a space or a letter outside ASCII | refused (letter: Docker) |
| folder with a double quote | neither side can mount it, so neither runs or shows a pass (Docker) |
| one folder name the start of the other (`a`, `ab`) | refused |
| `keyMode: image-id` | refused (Docker) |
| no `pyvenv.cfg` | `data` is then the empty text, no error, digest unchanged |
| `pyvenv.cfg` with Windows line ends | refused |
| `pythonpath` in small letters, or any other variable | not one of the seven, so in neither key with `build-content`. Taken by both sides with `MYPATH` (Docker) |
| `workdir: /app`, with `PYTHONPATH=/app/src` or a mounted `python -m venv` | taken by both sides, also the wrong pass, as the research file says (Docker) |

`named` does not say which variable held the text, but the names are in the rest of the digest.

### The comparison table against stable's code

I read `hash.ts`, `adapter-environment.ts` and `container/key.ts` beside `probe.py`, `discover.rs` and the container key. Each row is right. In stable, raw text comes in by four ways: the hashed files (configuration, `pyvenv.cfg`), the configuration text, the project's `python`, `args` and `env`, and the seven variables. Rust has each of them now. Run beside stable, each with the worktree's path and a differing package layer: `pytest.ini`, `args` and `env` of the project, `env` of the target. All refused on both sides, exit 1 with the failure. Where Rust and stable still differ, Rust refuses more.

### Within one worktree

Six pytest files in a container. The numbers are the files run so far.

| Build, environment | first | edit | undo | branch there | and back | restart | `run --all` | edit, undo |
|---|---|---|---|---|---|---|---|---|
| before, `python -m venv` | 6 | 7 | 7 | 8 | 8 | 8 | 8 | 8, 8 |
| repaired, `python -m venv` | 6 | 7 | 7 | 8 | 8 | 8 | 8 | 8, 8 |
| updated at the restart, Python of the image | 6 | 7 | 7 | 8 | 8 | 8 | 8 | 8, 8 |
| updated at the restart, mounted, no `command =` line | 6 | 7 | 7 | 8 | 8 | 8 | 8 | 8, 8 |
| updated at the restart, `python -m venv` | 6 | 7 | 7 | 8 | 8 | 8, all stale | **14** | 15, 15 |
| updated at the restart, `PYTHONPATH=<worktree>/src` | 6 | 7 | 7 | 8 | 8 | 8, all stale | **14** | 15, 15 |
| updated at the restart, `workdir: /app`, `PYTHONPATH=/app/src` | 6 | 7 | 7 | 8 | 8 | 8, all stale | **14** | 15, 15 |

No run more than before, and "keys that change once" is right and complete. In the sweep the digest changed only where a value holds `<worktree>/`.

### The release note

True now. By run: the data file and `inputs` (first round), `python -m venv` in a container, the exception with one `workdir`, `uv venv`, and the sentence on installs (S2, first round).

### Notes

- **N4 (proven).** The release note does not say that some tests run once more after the update. The list is in the research file, under "Keys that change once". One sentence in the note would do: "After the update, pytest in a container runs once more where the environment is a mounted `python -m venv`, or where a variable such as `PYTHONPATH` names a folder of the worktree."
- **N5 (read).** A stored result at an old key is not reached again after the update, so undo to an older state runs once too for these projects. In the table above that is the run at the second edit.

### The worker's open points

- `globs::an_ignored_file_meanwhile`: it uses Vitest walks in the engine and no code of this diff. On the quiet sandbox it passed 6 of 6 times alone, in about 10 s each. Without `SQUEAL_NODE` it fails with "still waiting" after 12 s, the same text as at a time limit: a loop of mine did that. I did not see the failure on a loaded sandbox.
- The node:test container rows of `matrix.sh`: covered by run 2 above.
- `journal_matrix`: this diff changes no journal, store or daemon code, only the text that a container's digest is made of. No need to run it again for this commit (read).

### Test groups

Clean clone, `git rev-parse HEAD` is the exact commit, `git status` empty before and after. Both Node orders, ignored tests included.

| Group | 22.19.0 first | 26.13.0 first |
|---|---|---|
| engine `assembly`: proof, python, container, pytest | 111 passed | 111 passed |
| daemon `registration::other_runners` | 13 passed | 13 passed |
| daemon `native_hosts` (holds `native_proof.rs`) | 15 passed | 15 passed |

`cargo fmt --check` and `cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings`: clean.

The probes of this round are beside those of the first, in `probes-736/`: `sweep.py` (the condition), `dock3.py` and `mkwork.py` (Docker cases), `one.py` (one worktree and the update), `mut2.py` (run 3).

### Not tested in this round

- CI for this commit: I found no run of it.
- The full suites, macOS, Podman, containers other than Docker, the benchmark.
- An update from the last published beta: I updated from `c5e9ae53da`. `probe.py` is the same in its base.
- The rest of the row again, except where a run above covers it.

## First round

**BLOCKED.** 1 blocker, 2 should-fix, 3 notes. Reviewed `c5e9ae53dad230ea3a762bf032def7fdc1391cda` against `b963ea35229b22c0dbe506eafe55d11a8b688700`, 2026-12-25.

The three required runs are done. pytest outside a container, node:test and Jest are right in every case I ran. The blocker is one case of pytest in a container.

The coordinator has already decided the repair (option A below).

## Blocker

### B1 (proven): a container with a `python -m venv` environment shows a pass that stable refuses

**Broken:** required run 1, "no wrong pass that stable refuses", and the stop rule of the row.

**Case.** pytest in a real Docker container (`keyMode: image-id`, Python 3.12). The environment is mounted with the worktree and made by `python -m venv`. Two worktrees at one commit. In the second one an installed package has other code at the same version.

| Difference in the second worktree | Rust: second worktree | Rust: `run --all` | Stable 0.1.812 | pytest there |
|---|---|---|---|---|
| package code, same version | 1 current, 0 failures, inherited | exit 0, no run | not taken over, runs, 1 failure, exit 1 | exit 1 |
| entry point in `.egg-info` | the same | exit 0, no run | the same | exit 1 |
| control: package code, `command =` line removed from both `pyvenv.cfg` | taken over | exit 0 | **taken over too** | exit 1 |
| control: nothing, `command =` line removed | taken over | exit 0 | taken over | exit 0 |

So the `command =` line is the only reason why stable refuses. It holds the full path of the environment, so in stable such an environment never has the same key in two worktrees. Rust writes the worktree's path as `<worktree>` there, and with that the hidden differences become visible as wrong passes.

**Place.** `rust/crates/squeal-engine/src/assembly/host/container/probe.py`, end of `probe()`: the replacement also covers `data`, the text of `pyvenv.cfg`. The range does not change this file. It opens the take-over that now relies on it.

**Why it was missed.** `research/pytest-takeover-736.md` made its container cases without the `command =` line, except the one where only that line differs. Its sentence "the only pass that the open copy takes over and stable refuses ... the pass is right" holds only when the installs are really equal.

**Fix (A, decided).** Keep the text of `pyvenv.cfg` in the digest with its own path, as stable does and as pytest outside a container does. Add the first two rows of the table as a test. I tried this fix in a separate clone (`data` hashed without the replacement): both cases then run in the second worktree and show the failure, and equal containers of pytest (Python of the image, or no `command =` line), node:test and Jest are still taken over. An equal `python -m venv` environment then runs once, as on stable. Correct the research file: its last but one container row, and the limit at the end of the release note, which then holds for containers as well.

## Should-fix

### S1 (proven): the release note leaves out the most common limit

A data file that a test only opens is not in the key. With `data.txt` changed in the second worktree, Rust and stable both show the pass as current, `run --all` exits 0 without a run, and pytest there exits 1. The cause study already has this case (`research/pytest-jest-causes.md`, "another version of a data file that a test only opens").

The note says that a result is taken over "only when the test, what it imports, the Python version, the installed packages and their versions are the same", and lists six exceptions. Data files are not among them. They are more likely to differ between two branches than any of the six.

**Fix:** one more line in the list: "a file that a test only opens, such as a data file, unless `inputs` in the configuration names it". I tested that remedy: with `"inputs": ["data.txt"]` both sides run the file in the second worktree and show the failure.

### S2 (proven): the release note says nothing of the later runs after an install

After an install that changes the environment without changing its key, the engine takes over no stored result at that key until the daemon restarts (`Installs`). A new version of the project's own editable package is such an install, since its version is left out of the key.

| Files run by | first run | install of own 1.1 after 1.0 | edit | undo |
|---|---|---|---|---|
| Rust | 1 | 1 | 1 | **1** |
| stable | 1 | 0 | 1 | 0 |
| Rust, no install (control) | 1 | 0 | 1 | 0 |

It costs a run and never gives a wrong result. A project that takes its version from git (`setuptools_scm`, `hatch-vcs`) meets it after every sync. **Fix:** one sentence in the note. No code change asked.

## Notes

- **N1 (proven in the engine, with the fake machine of the tests).** pytest on another machine asks the store for nothing. The other direction is open: a pass that another machine made is taken over by an engine whose pytest runs here, if the key is equal. My throwaway test got "same key, current, pass" for a test that fails here. The fake machine passes every test, so this does not show a real wrong pass. The run is only sent there if that machine reports the same environment, so the risk is that of two worktrees: what the key does not hold. I did not run stable for this.
- **N2 (proven, as own results and as stable).** Plain `squeal status`, about 10 ms after a change in the ignored environment, still counts the file as current. `status <path>`, `status --wait`, `run --all` and the hook do not.
- **N3 (read).** `registration_rename_cannot_spend_denial` accepts silence or a denial with "no known failures". It could also check that the run is the first one, by its id. Today only the key is compared at the end.

## Required run 1: two worktrees, real release build beside stable 0.1.812

Release build of the exact commit. Each case has its own HOME, clone, second worktree and two environments made by `uv venv` with pytest 8.4.2. "Taken" means: inherited in the store, no run recorded there.

| Difference in the second worktree | Rust status | Rust `run --all` | Stable status | Stable `run --all` | pytest there |
|---|---|---|---|---|---|
| nothing | taken | 0, no run | taken | 0, no run | pass |
| **Not in the key** | | | | | |
| package code, same version | taken, wrong | 0, no run | taken, wrong | 0, no run | fail |
| entry point in `.egg-info` | taken, wrong | 0, no run | taken, wrong | 0, no run | fail |
| module that a `.pth` file imports | taken, wrong | 0, no run | taken, wrong | 0, no run | fail |
| **In the key** | | | | | |
| entry point in `.dist-info` | **not taken** | 1, failure | taken, wrong | 0, no run | fail |
| one package more | not taken | 1, failure | not taken | 1, failure | fail |
| changed helper source | not taken | 1, failure | not taken | 1, failure | fail |
| **My own cases** | | | | | |
| data file that the test opens | taken, wrong | 0, no run | taken, wrong | 0, no run | fail |
| module outside the worktree, by a `.pth` path | taken, wrong | 0, no run | taken, wrong | 0, no run | fail |
| a variable outside `env.allowlist` | taken, wrong | 0, no run | taken, wrong | 0, no run | fail |
| `command =` line (`python -m venv`) | not taken | 0, one run | not taken | 0, one run | pass |

Neither side takes these over, and both then show the failure: a git-ignored `_version.py` that differs, is missing, or is missing behind `try/except ImportError`; a compiled module (`.so`) that differs or is missing; a git-ignored `conftest.py` that differs; a changed module behind a computed import; a changed script that the test starts as a process.

Outside a container Rust takes over no pass that stable refuses, and refuses one wrong pass that stable takes.

### Real Docker

Six files for each runner, node 22.24 and Python 3.12 in the image.

| Runner in a container | Second worktree | Rust: taken / run | Stable: taken / run |
|---|---|---|---|
| Jest | equal | 6 / 0 | 6 / 0 |
| | one source changed | 5 / 1, failure shown | 5 / 1, failure shown |
| | one source changed, computed `require` | 5 / 1, failure shown | 5 / 1, failure shown |
| node:test | equal | 6 / 0 | 6 / 0 |
| | one source changed | 5 / 1, failure shown | 5 / 1, failure shown |
| | one source changed, computed `import` | 0 / 6, failure shown | 5 / 1, failure shown |
| pytest | equal | 6 / 0 | 6 / 0 |
| | one source changed | 5 / 1, failure shown | 5 / 1, failure shown |
| pytest, mounted `python -m venv` | equal | 1 / 0 | 0 / 1 |
| | `.pth` module, or entry point in `.dist-info` | 0 / 1, failure shown | 0 / 1, failure shown |
| | package code, or entry point in `.egg-info` | **1 / 0, wrong (B1)** | 0 / 1, failure shown |

Jest in a container was not tested before. It is right.

node:test and Jest outside a container, the same three cases: the numbers of the table above for each runner, on both sides. Those are also the numbers that the research file has for the base.

## Required run 2: an install that changes around the adoption

**During the lookup.** `install_that_changes_during_the_lookup_needs_a_run` covers the same key and another key, and passes. So does the container form.

**My cases in the engine** (throwaway test, all pass):

- The change comes between the staged inventory and its acknowledgement, or after it, each at the same key and at another key. The next confirmation refuses, the file is not current, and the next result is an own run.
- Nobody asks after the change. The quiet look finds it and the file runs here.
- The finder changes and comes back. The first pass is current again, which is right.

**My case on the real build.** The second worktree has taken the pass over. Then its environment changes, and one question comes at once. "Finder" keeps the key, "entry" changes it. pytest there fails.

| Question | Rust, finder | Rust, entry | Stable, both |
|---|---|---|---|
| `status <path>` | exit 3, running | exit 3, running | exit 0, current |
| `status --wait 30000 <path>` | exit 1, failure | exit 1, failure | exit 0, current |
| `run --all --wait` | exit 1, failure | exit 1, failure | exit 0, current |
| hook before `python -m pytest test_x.py` | silent, so the command runs | silent | denies, "no known failures" |
| the same hook with no change (control) | denies, "2 inherited" | not run | denies, "2 inherited" |
| plain `status` | current for a moment (N2) | current for a moment | current |
| `status --wait <path>` 3 s later | exit 1 | exit 1 | exit 0, current |

An own pass in the first worktree gave the same Rust answers in each row. No stale pass stands as current when the hook or `status --wait` asks.

## Required run 3: a copy without each refusal

One removal at a time, in two clones of the exact commit. After each: `git checkout`, clean tree, `cargo clean -p squeal-engine`.

Engine groups `proof`, `native::container` and `python`, and daemon `registration::other_runners`, Node 26.13.0 first. The unchanged commit passes them all.

| Removed | Failing test |
|---|---|
| a key seen with two installs | `undo_after_an_install_change_at_the_same_key_needs_a_run` |
| node:test in a container, import without a name | `a_computed_import_runs_here` |
| `scan.incomplete` (computed import of pytest) | `a_computed_import_runs_here` |
| `index.is_current` | `key_without_an_input_that_a_run_makes_is_not_looked_up` |
| pytest on another machine | `pytest_on_another_machine_takes_no_stored_result` |
| the install as evidence of a taken result | engine: `stored_pass_is_current_in_the_engine_without_a_run`, `registration_rename_withdraws_a_stored_pass_and_restores_it`, `finder_change_at_the_same_key_withdraws_a_stored_pass`; daemon: `a_second_worktree_takes_over_pytest`, `a_result_that_changes_before_it_is_adopted_stands_as_it_was_found` |
| that evidence compared with the present install | `seed_without_local_selection_cannot_settle_pytest`, `local_selection_change_at_same_key_needs_fresh_settlement`, `finder_change_at_the_same_key_withdraws_a_stored_pass`, `install_that_changes_during_the_lookup_needs_a_run` |
| another worktree's failure | `a_failure_of_another_worktree_runs_here_first` |

Each line of the worker's table is true. `a_computed_import_runs_here` holds two refusals: it stops at the first runner that fails, so a red run does not say which of the two went.

## The other questions

- **Two projects with one environment hash and different installs.** Not reachable as far as I found. The hash holds the project's folder and its `python` setting. Two projects with byte-equal environments in two folders got two hashes. On the real build two such projects, with one shared configuration file or one each, were taken over completely (2 current, 0 runs), as on stable. If two did share a hash, the code refuses for both, which costs a run.
- **Growth of `Installs`.** One entry for each environment hash that a daemon has seen, a hash and a pointer. It grows only when the environment or the pytest configuration changes. No limit needed (read).
- **What a restart forgets.** Finder changed while no daemon ran, then an edit and its undo: Rust and stable both show the old pass, pytest fails. The same with the daemon running: Rust runs it and shows the failure, stable shows the old pass. So Rust is never looser than stable here.
- **`record_taken`.** It uses the same inventory as the lookup. `key()` notes the installs, does the lookup and builds `next` from one scan, and replaces the pending list each time. `publish` is reached only for that `next`. A row that the writer kept instead of the candidate gets no new evidence, so it is not trusted more than before (read).
- **The changed test `registration_rename_cannot_spend_denial`.** Right. The entry point is back, its key names it, and the first pass is of that very install. The test still requires the first silence, the run after the rename and the first key at the end. The finder form still has to stay silent. No guarantee is weakened (see N3 for a stricter form).
- **`seed_without_local_selection_cannot_settle_pytest`** and `local_selection_change_at_same_key_needs_fresh_settlement`: unchanged in the range, both pass.
- **pytest on another machine is always refused.** Stricter than the row asks, costs a run, no wrong result. Fine as a limit.
- **The release note.** True by run: package code, `.egg-info`, `.pth` module, module outside the worktree, variable, `run --all` does not run them, `python -m venv` against `uv venv`. Not run: another build of Python at the same path (the hash has no bytes of it, read). Missing: S1 and S2. "As in the stable version" is not true for the case of B1 until it is repaired.

## Test groups

Clean clone, `git rev-parse HEAD` is the exact commit and `git status` is empty before and after. Both Node orders, ignored tests included.

| Group | 22.19.0 first | 26.13.0 first |
|---|---|---|
| engine `assembly`: proof, python, container, pytest | 110 passed | 110 passed |
| daemon `registration::other_runners` | 10 passed | 10 passed |
| daemon `native_hosts` (holds `native_proof.rs`) | 15 passed | 15 passed |

`cargo fmt --check` and `cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings`: clean.

Note for the next brief: the filter `service::native_proof` matches no test and reports "ok, 0 passed". The tests are at `service::lifecycle::native::native_hosts::proof`.

## Not tested

- Any CI run for this commit. I found no pushed branch that holds it.
- The full suites, macOS, the TypeScript lint, typecheck and build (the range changes no TypeScript).
- `keyMode: build-content`, containers other than Docker, Podman.
- Another build of Python at the same path; Python 3.10 on the real build.
- A real second machine (N1 uses the fake one).
- The benchmark.

## For the second round

Check B1 with `dock2.py` (cases `pkg-content` and `egg-entry` must run in the second worktree; `equal-nocmd` must still be taken over), then pytest, node:test and Jest `equal` and `source` with `dock.py`, since container keys change. The probes are in the task folder of the review, `probes-736/`: `two.py` (run 1), `race.py` (run 2), `mut.py` (run 3), `dock.py` and `dock2.py` (Docker), `mono.py`, `restart.py`, `rev.rs`, `box.rs`. The release binary has to stay inside its clone: a copy without the bundle beside it cannot list JavaScript tests in a container.
