# 032-736, step 1: what a stored key says about the Python environment

2026-12-25. Base `b963ea3522`. Compared: stable (TypeScript 0.1.812), the base, and a copy of the base with only the guard opened (`Host::takes_stored_results` true for pytest and containers). Real release builds on a boat.dev sandbox, two worktrees of one clone at one commit, daemon settings of the benchmark (`lookup-only`).

## Method

One probe for each part. Both worktrees get their own environment. The test asserts what the first worktree has, so it passes there. Only that part differs in the second. The table gives the keys in the store, whether the second worktree has the first one's pass without a run, and what pytest itself says there (local cases only). A "wrong pass" is a pass that was taken over where pytest fails.

The interpreter is a shell wrapper in the case of its bytes. The virtual environments come from `uv venv`, which writes no path into `pyvenv.cfg`. The container cases use real Docker and `python -m venv`, without the `command =` line except in the cases that are about it.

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
| a data file that the test only opens, not named in `inputs` | no | no | **yes, wrong** | **yes, wrong** | fail |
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
| a data file that the test only opens, not named in `inputs` | no | no | yes, wrong | yes, wrong |
| image layers outside the digest, `keyMode: build-content` | no | no | yes, by configuration | yes, by configuration |
| only the worktree's path in the `command =` line of `pyvenv.cfg` | yes | no | no | **yes** (repaired in round 2) |
| the same line, and a package's content at the same version | yes, by that line | no | no | **yes, wrong** (repaired in round 2) |
| the same line, and an entry point in `.egg-info` | yes, by that line | no | no | **yes, wrong** (repaired in round 2) |
| the worktree's path in the image's `PYTHONPATH`, and an image layer outside the digest, `keyMode: build-content` | yes, by the variable | no | no | **yes, wrong** (repaired in round 2) |
| path outside the mount | the first worktree has a failure, which runs again in the second | | | |

The rows without the `command =` line are those of an environment from `uv venv` or one inside the image. Python 3.11 and later write that line with the full path of the environment when `python -m venv` makes it. Stable hashes the raw file (`adapter-environment.ts`), so it never takes over the result of such an environment in a worktree mounted at its own path.

The first round of this row called that an accident and let Rust take the pass over, since the environments are equal when only that line differs. That was wrong. Nothing in either key tells whether they are equal: the content of a package at the same version and the entry points of `.egg-info` are in no key. The line that keeps stable from the harmless take-over also keeps it from the wrong ones. The review of `c5e9ae53da` found this. Since round 2 Rust's digest holds the text too, see "Round 2" below. An equal `python -m venv` environment then runs once in each worktree, as on stable and as for pytest in the worktree on either side.

Mounts are bind mounts of the worktree at its own path, or at the target's `workdir`, and are in the configuration of the target, which is a tracked file. With a `workdir` such as `/app` the environment has the same path in every worktree, so its `pyvenv.cfg` is equal and stable takes its results over, the wrong ones of the table too. Rust does the same.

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
| that evidence compared with the present install | four, both held tests among them |
| another worktree's failure | `a_failure_of_another_worktree_runs_here_first` |

Another package, version, entry point, `.pth` file or source has another key: `a_result_of_another_install_or_source_is_not_taken_over`.

## Round 2: the path of the worktree in the container's digest

`probe()` wrote every path of the worktree as `<worktree>` in the whole digest. Stable does so in some inputs only. The two, input by input:

| Input of the environment | Stable | Rust's container digest | A difference that stable refuses and Rust hid |
|---|---|---|---|
| resolved path of the interpreter | replaced | replaced | no |
| version, implementation, cache tag | raw | raw | no |
| `pyvenv.cfg` | replaced in the hash, but raw as a hashed file | replaced | **yes, repaired** |
| names in site-packages | raw, without the version of the project's own editable packages | raw, with that version | no, Rust is stricter |
| folder of site-packages | not held | replaced | no |
| `.pth` text | replaced | replaced | no |
| code of a module that a `.pth` file imports, with the mapping of an editable install | not held; the files it reaches are | replaced; the files too | no, Rust is stricter |
| `direct_url.json` | replaced | replaced | no |
| entry points in `.dist-info` | not held | replaced | no, Rust is stricter |
| path of the pytest configuration | relative | replaced | no |
| text of the pytest configuration | raw | replaced, but raw as a hashed file | no, probed: refused on both sides |
| the seven variables | raw | replaced | **yes, repaired** |
| `python`, `args`, `env` of the project | raw | raw, in the resolved configuration | no |
| variables of the target; of the image with `image-id` | raw | raw, in the container's descriptor | no |
| variables of the image with `build-content` | not held, except the seven above | the same | the seven: repaired |

Stable also replaces a path at the end of a word (`<root>"`, `<root> `), Rust only `<root>/`. So Rust refuses more there.

**The variables.** Two builds of an image can each have `ENV PYTHONPATH=<their worktree>/src`. With `keyMode: build-content` (the default) the image is not in the key, only its packages. Stable refuses by the raw variable, and Rust took over a pass that fails there. With `image-id`, and for variables of the configuration, the raw value was already in the key.

**Repair.** When `pyvenv.cfg` or one of the seven variables holds the path of the worktree as the container sees it, their raw text joins the digest. Otherwise the digest is byte for byte what it was.

**Keys that change once**, with one run each after the update: pytest in a container, where

- the environment lies in the mounted worktree and its `pyvenv.cfg` names it (`python -m venv` on Python 3.11 or later), or
- one of the seven variables holds a path inside the worktree, for example `PYTHONPATH=/app/src` with `workdir: /app`.

No other key changes: not that of an environment inside the image, from `uv venv` or without such a variable, not that of pytest outside a container, and not that of another runner.

Measured with real Docker and real release builds, Python 3.12, `keyMode: image-id` except where named. "Before" is `c5e9ae53da`. The numbers are those of `run --all` in the second worktree: already current / run, and its exit code.

| Second worktree, each with its own `python -m venv` | stable | before | repaired |
|---|---|---|---|
| only the path differs | 0 / 2, exit 0 | 2 / 0, exit 0 | 0 / 2, exit 0 |
| package content at the same version | 0 / 2, exit 1 | **2 / 0, exit 0** | 0 / 2, exit 1 |
| entry point in `.egg-info` | 0 / 2, exit 1 | **2 / 0, exit 0** | 0 / 2, exit 1 |
| `PYTHONPATH` of the image and an image layer, `build-content` | 0 / 2, exit 1 | **2 / 0, exit 0** | 0 / 2, exit 1 |
| the worktree's path in `pytest.ini` | 0 / 2, exit 0 | 0 / 2, exit 0 | 0 / 2, exit 0 |
| `workdir: /app`, package content at the same version | 2 / 0, exit 0, wrong | not run | 2 / 0, exit 0, wrong |

One worktree with six pytest files in a container and a mounted `python -m venv`: an undo and a branch switch there and back need no run, and after a restart `run --all` finds 6 current and runs 0, before and after the repair alike.

After an update from the build before to the repaired one, `run --all` finds 6 current and runs 0 with an environment inside the image, and with a mounted one that does not name the worktree. With a mounted `python -m venv` it runs all 6 once.

## What Rust now takes over wrongly, as stable does

For the release notes:

> A new worktree now takes over the pytest results of another worktree of the same clone, and the results of tests that run in a container, instead of running all of them again. The same goes for undo, merge and branch switch. A result is taken over only when the test, what it imports, the Python version, the installed packages and their versions are the same. As in the stable version, some differences between two worktrees do not show, and a pass can then be taken over that a run would not give:
>
> - a file that a test only opens, such as a data file, unless `inputs` in the configuration names it
> - an installed package whose code was edited in place, at the same version
> - entry points of a package installed in the old `.egg-info` form
> - code of a module in site-packages that a `.pth` file imports, for example the finder of an editable install (pytest outside a container)
> - a module outside the worktree that a `.pth` file points to
> - an environment variable that is not in `env.allowlist`
> - another build of Python at the same path and with the same version
>
> `squeal run --all` does not run such tests again, since they count as current. Name the data file in `inputs`, set the variable in `env.allowlist`, or change the test or the package's version. An environment made with `python -m venv` on Python 3.11 or later has its own path in it, so nothing is taken over between two worktrees that each have one, in a container too, unless the container mounts them at one `workdir`. One made with `uv venv` has not. After an install that the key does not show, for example a new version of the project's own editable package, the stored results at that key are not used again until the daemon restarts, which costs runs. After the restart an older pass at that key can count again, as in the stable version.
>
> pytest in a container runs all its files once more after the update if the mounted environment names its worktree, as one made with `python -m venv` does, or if a variable that the key holds names it. `squeal import` also counts for pytest and for tests in a container, where the install is equal.

With row 741, which comes in a later beta than 736, also this:

> After a restart of the daemon, `squeal run --all` no longer runs the pytest files again whose results still hold, as in the stable version. Before, it ran all of them. This also means that it no longer repairs a result that an install changed without a trace in the key, for example other code behind an editable install at the same version. A restart is routine: the daemon also ends by itself after 30 to 60 minutes without use. If the daemon is killed after it noticed such a change and before the runs for it have started, the old result stays too. Use `squeal run --all --force` after such an install, or `squeal retry <file> --reason environment` for one file.

## Limits

- A data file that a test only opens is in no key, on either side: the pass is taken over and `run --all` does not run the test. With `inputs` naming the file both sides run it (proven by the review of `c5e9ae53da`).
- A pass made on another machine whose environment was reported equal is taken over by pytest here. The risk is what the key does not hold, as between two worktrees.
