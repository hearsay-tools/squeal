# 032-736, step 1: what a stored key says about the Python environment

2026-12-25. Base `b963ea3522`. Compared: stable (TypeScript 0.1.812), the base, and a copy of the base with only the guard opened (`Host::takes_stored_results` true for pytest and containers). Real release builds on a boat.dev sandbox, two worktrees of one clone at one commit, daemon settings of the benchmark (`lookup-only`).

## Method

One probe for each part. Both worktrees get their own environment. The test asserts what the first worktree has, so it passes there. Only that part differs in the second. The table gives the keys in the store, whether the second worktree has the first one's pass without a run, and what pytest itself says there (local cases only). A "wrong pass" is a pass that was taken over where pytest fails.

The interpreter is a shell wrapper in the case of its bytes. The virtual environments come from `uv venv`, which writes no path into `pyvenv.cfg`. The container cases use real Docker and `python -m venv`, without the `command =` line except in the case that is about it.

## pytest in the worktree

| Part that differs | In stable's key | In Rust's key | Stable takes it over | The open copy takes it over | pytest in the second |
|---|---|---|---|---|---|
| nothing | | | yes | yes | pass |
| interpreter: path, version, implementation, cache tag | yes | yes | no | no | fail |
| interpreter: bytes, at the same path and version | no | no | **yes, wrong** | **yes, wrong** | fail |
| a package or module more in site-packages | yes, by name | yes, by name | no | no | fail |
| version of a distribution | yes, by folder name | yes | no | no | fail |
| content of an installed package at the same version | no | no | **yes, wrong** | **yes, wrong** | fail |
| entry points in `.dist-info` | **no** | yes | **yes, wrong** | no | fail |
| entry points in `.egg-info` | no | no | **yes, wrong** | **yes, wrong** | fail |
| text of a `.pth` file | yes | yes | no | no | fail |
| module that a `.pth` file imports (a finder) | no | no | **yes, wrong** | **yes, wrong** | fail |
| editable mapping, to another folder of the worktree | yes, by the files it reaches | same | no | no | fail |
| source in an editable target of the worktree | yes, as a file | yes, as a file | no | no | fail |
| module outside the worktree that a `.pth` path reaches | no | no | **yes, wrong** | **yes, wrong** | fail |
| `pyvenv.cfg` | yes | yes | no | no | fail |
| `PYTEST_ADDOPTS` and the six other listed variables | yes | yes | no | no | fail |
| a variable outside `env.allowlist` | no | no | **yes, wrong** | **yes, wrong** | fail |
| pytest configuration (`pytest.ini`) | yes | yes | no | no | not telling |
| only the worktree's path in the `command =` line of `pyvenv.cfg` | yes | yes | no | no | pass |

Rust's hash has every input of stable's and the entry points of `.dist-info` as well (`squeal-hosts/src/pytest/environment/hash.rs`, `src/runners/pytest/environment/hash.ts`). So for pytest in the worktree the open copy takes over no pass that stable refuses, and refuses one wrong pass that stable takes.

## pytest in a container

The containers' digest (`container/probe.py`) replaces the path of the worktree and holds the code that `.pth` files import. The image is in the descriptor.

| Part that differs | In stable's key | In Rust's key | Stable takes it over | The open copy takes it over |
|---|---|---|---|---|
| nothing | | | yes | yes |
| interpreter bytes in a mounted environment | no | no | yes, wrong | yes, wrong |
| content of a package at the same version | no | no | yes, wrong | yes, wrong |
| entry points in `.dist-info` | no | yes | yes, wrong | no |
| entry points in `.egg-info` | no | no | yes, wrong | yes, wrong |
| module that a `.pth` file imports | no | yes | yes, wrong | no |
| `.pth` text, a package more | yes | yes | no | no |
| editable mapping | yes | yes | no | no |
| image, `keyMode: image-id` | yes | yes | no | no |
| image variables | yes | yes | no | no |
| image layers outside the digest, `keyMode: build-content` | no | no | yes, by configuration | yes, by configuration |
| only the worktree's path in the `command =` line of `pyvenv.cfg` | yes | no | **no** | **yes, and right** |
| path outside the mount | the first worktree has a failure, which runs again in the second | | | |

The last but one row is the only pass that the open copy takes over and stable refuses. Python 3.11 and later write that line with the full path of the environment, so stable never takes over the result of a `python -m venv` environment in a mounted worktree. That is an accident: its hash writes the path as `<worktree>` (`hash.ts`), but the raw file is also among the hashed files of the environment (`adapter-environment.ts`), which undoes it. Spec 007 asks for equal keys in every worktree. The environments are equal, and the pass is right, so the coordinator decided on 2026-12-25 that Rust takes it over. For pytest in the worktree both keys hold the text of `pyvenv.cfg`, so there such an environment is never equal in two worktrees, on either side. That stays a limit: with Python 3.11 or later, environments from `python -m venv` take nothing over for pytest in the worktree, those from `uv venv` do.

Mounts are bind mounts of the worktree at its own path and are in the configuration of the target, which is a tracked file.

## The other runners

20 files, from `two.mjs` of the cause study with a JavaScript form of its two changes. "Taken / run" is what `run --all` in the second worktree finds.

| Runner | Second worktree | stable | base | open copy |
|---|---|---|---|---|
| node:test in a container | equal | 20 / 0 | 0 / 20 | 20 / 0 |
| | one source file differs | 19 / 1 | 0 / 20 | 19 / 1 |
| node:test here | equal | 20 / 0 | 20 / 0 | 20 / 0 |
| | one source file differs | 19 / 1 | 19 / 1 | 19 / 1 |
| Jest here | equal | 20 / 0 | 20 / 0 | 20 / 0 |
| | one source file differs | 19 / 1 | 19 / 1 | 19 / 1 |
| pytest here | equal | 20 / 0 | 0 / 20 | store 20, engine 0 / 20 |
| | one source file differs | 19 / 1 | 0 / 20 | store 19, engine 0 / 20 |
| | one package more | 0 / 20 | 0 / 20 | 0 / 20 |
| pytest in a container | equal | 20 / 0 | 0 / 20 | 20 / 0 |
| | one source file differs | 19 / 1 | 0 / 20 | 19 / 1 |

An npm package at another version (with npm's `node_modules/.package-lock.json`) gives another key everywhere: 0 / 20 for node:test and Jest, here and in a container. Without that file the key does not show the version, on either side, and the wrong pass is taken over on stable and on the base alike.

Opening the guard alone is not enough for pytest here: the store then says current, and the engine still runs all of them, because it has no evidence of the install for a stored result. That is the "store says current" of the cause study.

## The two wrong passes of wave 8b

- B2a, an entry point renamed while the daemon runs. In `.dist-info` the key holds it, so another worktree with the other registration has another key. In `.egg-info` it does not, on either side.
- B2b, a finder module changed at the same key. Between two worktrees it is a wrong pass on stable and on the open copy, for pytest here. In a container Rust's key holds it.

Both stay refused within the life of one engine, where the change was seen.

## Undo, branch switch, restart (one worktree, six pytest files)

| Case | stable | base | open copy |
|---|---|---|---|
| undo of an edit | no run | one run | no run |
| branch switch, there and back | no run | one run each way | no run |
| daemon restart: `status` | 6 current | 6 current | 6 current |
| daemon restart: next `run --all` | 6 current, 0 run | 0 current, 6 run | 0 current, 6 run |

The restart is a difference from stable that the guard does not cause: the seed carries no evidence of the install (`seed_without_local_selection_cannot_settle_pytest`). It stays, and is row 032-741.

# Step 2: the repair

- `Host::takes_stored_results` is true for pytest here and for every runner in a container. It stays false for another machine that has not shown an equal install, for pytest on another machine, and for commands.
- A result that is taken over gets the install that the engine reads now as its evidence, at the moment it is published (`Inventory::record_taken`). So the engine counts it as current, and a later change of the install withdraws it as it does an own result.
- `Installs` remembers which install each environment hash was seen with. Once an engine has seen two at one hash, a stored result at it is refused, since nothing says which of the two it is of. A restart forgets this.
- node:test in a container follows the rule of node:test here: no take-over for a file with an import that the listing cannot name.

Measured on a release build of the repair, with the same probes: every row of the runner table has the numbers of stable, for `run --all` too (pytest here: 20 / 0 where equal, 19 / 1 with one source changed, 0 / 20 with one package more). The rows of the two pytest tables are those of the open copy, and the engine now trusts them. Undo and branch switch need no run. A restart is unchanged.

A test of wave 8b changed: in `registration_rename_cannot_spend_denial` the entry point comes back, and the hook may now answer with the first pass, which is of that very install. With a finder changed at the same key it still stays silent.

A copy without each refusal, one at a time, is red in at least one test:

| Removed | Red |
|---|---|
| a key seen with two installs | `undo_after_an_install_change_at_the_same_key_needs_a_run` |
| node:test in a container, import without a name | `a_computed_import_runs_here` |
| a computed import of pytest (`scan.incomplete`) | `a_computed_import_runs_here` |
| `index.is_current` | `key_without_an_input_that_a_run_makes_is_not_looked_up` (the daemon refuses it once more) |
| pytest on another machine | `pytest_on_another_machine_takes_no_stored_result` |
| the install as evidence of a taken result | three tests of `proof/stored.rs` |
| that evidence compared with the present install | four, both held tests or their twins among them |
| another worktree's failure | `a_failure_of_another_worktree_runs_here_first` |

Another package, version, entry point, `.pth` file or source has another key: `a_result_of_another_install_or_source_is_not_taken_over`.

## What Rust now takes over wrongly, as stable does

For the release notes:

> A new worktree now takes over the pytest results of another worktree of the same clone, and the results of tests that run in a container, instead of running all of them again. The same goes for undo, merge and branch switch. A result is taken over only when the test, what it imports, the Python version, the installed packages and their versions are the same. As in the stable version, some differences between two worktrees do not show, and a pass can then be taken over that a run would not give:
>
> - an installed package whose code was edited in place, at the same version
> - entry points of a package installed in the old `.egg-info` form
> - code of a module in site-packages that a `.pth` file imports, for example the finder of an editable install (pytest outside a container)
> - a module outside the worktree that a `.pth` file points to
> - an environment variable that is not in `env.allowlist`
> - another build of Python at the same path and with the same version
>
> `squeal run --all` does not run such tests again, since they count as current. Set the variable in `env.allowlist`, or change the test or the package's version. An environment made with `python -m venv` on Python 3.11 or later has its own path in it, so for pytest outside a container nothing is taken over between two such worktrees. One made with `uv venv` has not.
