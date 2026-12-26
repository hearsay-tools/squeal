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

`probe()` wrote every path of the worktree as `<worktree>` in the whole digest. Stable does so in some inputs only. The two, input by input. This table compares names and paths only. It missed bytes and the state of a file: see "Round 8", which corrects it.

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

**Keys that change once** with this round alone (round 8 changes every key of pytest in a container): pytest in a container, where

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

After an update from the build before to the one of this round, `run --all` finds 6 current and runs 0 with an environment inside the image, and with a mounted one that does not name the worktree. With a mounted `python -m venv` it runs all 6 once.

## Round 8: the bytes, and missing, empty and broken files

A second review of `a08a743a1f` found two wrong passes that stable refuses. The digest held text with one kind of line end (B1), and took an empty `pyvenv.cfg` for a missing one (B2), so the packages of the mounted environment were in no key. The tables above compared which inputs each key names. This one compares what of each input reaches the key. "Rust" is the container's digest at `a08a743a1f`.

| Input | Stable | Rust before | Hid a difference that stable refuses | Now |
|---|---|---|---|---|
| line ends in `pyvenv.cfg`, `.pth`, `direct_url.json` | as they are | CRLF and CR as LF | **yes (B1)** | as they are |
| line ends in the pytest configuration | as they are, and a hashed file | as LF in the digest, as they are as a hashed file | no, the file told them apart | as they are in both |
| line ends in entry points and in code that a `.pth` file imports | not held | as LF | no | as they are |
| bytes that are not UTF-8 | all read as one replacement character | the listing failed, so no file ran | no | each its own text |
| `pyvenv.cfg` missing or empty | two values | one value | **yes** | two values |
| packages of the mounted environment, `pyvenv.cfg` empty | held | not held | **yes (B2)** | held |
| the same, pytest only in that environment | runs | the listing failed | no | runs |
| the same, `pyvenv.cfg` missing | held | not held. A test can still put that folder on its path | not in the probed pairs: the first worktree needed a second run, so its key had gained an input | held |
| packages of the system, `pyvenv.cfg` without `include-system-site-packages` | not held | not held | no | held, since Python uses them |
| packages of the system with that setting, Python 3.14 | not held | not held: under `-S` it names the environment only | no | held |
| `.pth` that is a link to nothing, or empty | one value, **a wrong pass** | the listing failed | no | two values |
| `direct_url.json` missing or empty | two values | two values | no | same |
| code of a plugin of the worktree, by its entry point | each entry point | names in lower case, and the last of equal names | **yes**: the code of the other plugin was in no key | each entry point |
| editable install outside the worktree, in the folder of the environment | nothing runs, except for an empty build stage | runs. Its code is in no key with `build-content` | **yes** | nothing runs, with the same exception. Which folders: "Round 9" |
| the worktree's path in the pytest configuration | as it is | replaced in the digest, as it is as a hashed file | no | as it is in both |
| a variable that is unset or empty | two values | two values | no | same |
| names in site-packages | all but `__pycache__` | the same | no | same |
| interpreter as a link | its target | its target | no | same |

Each row with **yes** was a wrong pass on real Docker before the repair, and is none after it: B1, B2 and three more. Equal on both sides, and in no key: the content of an environment folder behind a link, the content of a package at the same version, `.egg-info`, a literal `<worktree>` in a text.

**pytest outside a container** has neither fault. Its hash (`squeal-hosts/src/pytest/environment/hash.rs`) reads the same inputs as stable and holds the text as read, and a missing `pyvenv.cfg` as another value than an empty one. It finds the packages also with an empty one. The four cases of the review run there in the same tests, on unchanged code. As on stable, all bytes that are not UTF-8 read as one character.

**Old results.** One under the old digest does not say which of two files it is of. The digest now has a fixed mark, so no container's pytest key is as before. Every pytest file in a container runs once after the update. pytest outside a container and the other runners keep their results.

**A project that ran and now does not.** With an editable install outside the worktree in the image, for example `pip install -e .` in `/src` of the image while the worktree is mounted elsewhere, the betas before ran the tests of the image's copy of the code. Now nothing runs, as on stable, and the message names the package and its folder.

Measured with real Docker and real release builds, Python 3.12, `keyMode: image-id` except where named. The test imports a module of the environment that has another value in the second worktree, at the same version except in B2. Each cell: the exit code of `run --all` in the second worktree, and whether it ran the file. A restart after it changed no cell.

| The second worktree differs in | pytest itself | stable | before | repaired |
|---|---|---|---|---|
| nothing | pass | 0, taken over | 0, taken over | 0, taken over |
| nothing, both with an empty `pyvenv.cfg` | pass | 0, taken over | 0, taken over | 0, taken over |
| CRLF in `pyvenv.cfg` | fail | 1, ran | **0, taken over** | 1, ran |
| CRLF in a `.pth` | fail | 1, ran | **0, taken over** | 1, ran |
| CRLF in `direct_url.json` | fail | 1, ran | **0, taken over** | 1, ran |
| a version, both `pyvenv.cfg` empty, pytest in the image | fail | 1, ran | **0, taken over** | 1, ran |
| the same, pytest in the environment only | fail | 1, ran | 3, no listing | 1, ran |
| `pyvenv.cfg` empty, in the first one missing | fail | 1, ran | **0, taken over** | 1, ran |
| a version, both `pyvenv.cfg` missing | fail | 1, ran | 1, ran | 1, ran |
| code of a plugin, `Demo` and `demo` as names | fail | 1, ran | **0, taken over** | 1, ran |
| a `.pth` that links to nothing | fail | **0, taken over** | 3, no listing | 1, ran |
| an image with other editable code outside, `build-content` | fail | 3, refused | **0, taken over** | 3, refused |
| the same with an empty build stage | pass | 0, taken over | 0, taken over | 0, taken over |

With a `.pth` that is not UTF-8, Python 3.12 itself does not start under a UTF-8 locale. Both sides then give no verdict (exit 3), and take nothing over.

An update from the build before to the repaired one, three files: in a container `run --all` runs all 3 once, and the next one runs 0. Outside a container it runs 0.

Each part of the repair was taken away once, and a test of `container/digest.rs` failed each time:

| Removed | Red |
|---|---|
| line ends as they are | `the_digest_tells_line_ends_apart` |
| configuration read as bytes | `the_digest_tells_line_ends_of_the_configuration_apart` |
| an empty `pyvenv.cfg` counts as present; the folder that stable reads; the text of a link to nothing, and reading it; bytes that are not UTF-8 | `the_digest_tells_missing_empty_and_broken_apart` |
| a missing `pyvenv.cfg` differs from an empty one | `a_missing_pyvenv_cfg_is_not_an_empty_one` |
| the system's packages without the setting | `a_pyvenv_cfg_without_the_setting_leaves_the_system_in_reach` |
| each entry point | `each_entry_point_is_a_plugin_of_the_graph` |
| the configuration names its worktree | `a_variable_that_names_its_worktree_tells_two_apart` |
| the mark | `every_digest_changed_once` |
| the refusal of an outside editable; its exception; four of the exception's conditions, one at a time | `folders::an_editable_install_outside_the_worktree_is_refused` |

`an_empty_pyvenv_cfg_is_one_of_a_venv` is red on the base too. The folder of the system on Python 3.14 has no test of its own: the repository's tests take the host's Python. It was read off a real 3.14.11 under `-I -S`.
## Round 9: which folders count

Round 8 read every `lib/*/site-packages` beside the interpreter. The third review found two projects that stable runs and Rust then could not list. In both, `pyvenv.cfg` names Python 3.12, pytest works there, and an older Python left `lib/python3.11/site-packages`: once with an editable install of a folder outside the worktree, once with a hook of a `.pth` file whose `MAPPING` is computed. The same hook also stopped the listing in a folder that is used. Stable takes the plain pairs of such a hook and leaves the rest.

There is now one set of folders, for the digest, the paths, the hooks, the plugins, pytest itself and the refusal: those that Python uses, and the one that stable reads (`sitePackagesDir`: of the version that `pyvenv.cfg` names, else the only `lib/*/site-packages`, else none). Of every other one only the names of its entries count ("Round 10"; in `fa2da906f7` nothing of it counted, which was a wrong pass). Code outside the worktree is refused in those of the set that lie in the interpreter's own prefix.

| Case | Python uses | Stable reads | Stable | Rust now |
|---|---|---|---|---|
| a folder of another Python is left over, the version is named | the named one | the named one | runs | runs. Of the left-over only the names are in the digest |
| several folders, no version in `pyvenv.cfg` | its own | none | runs no test, since it finds no pytest | runs with Python's own. An outside editable in it is refused |
| no `pyvenv.cfg`, one folder | those of the system | the one | holds and checks it | the same, and those of the system |
| no `pyvenv.cfg`, several folders | those of the system | none | runs no test | runs with those of the system. Of the others only the names are held |
| `pyvenv.cfg` is empty, one folder | it, and the system | the one | runs | runs, both held |
| `pyvenv.cfg` names another version than the Python that runs, both folders there | its own | the named one | runs, and does not see what differs in Python's own: a wrong pass with `build-content` | both held, and refused in both. **Stricter than stable** |
| the same, the named folder is missing | its own | the only one | runs | runs |
| PyPy, conda: other names of the folder | its own | the only one | runs | runs. By unit test for the name `pypy3.10`, no real PyPy or conda |
| outside editable in the system folders of the image, the environment is mounted and includes them | both | the mounted one | runs. **Wrong pass** with `build-content` when the image changes, none with `image-id` | the same, as before this row. In the release text |
| outside editable in the image, the image's own Python runs | it | it | runs nothing | the same |
| Debian's Python with `dist-packages` | them | none | runs no test | runs. An outside editable below the prefix is refused. By reading, not run |

The refusal itself, compared with `states.ts`:

| Part | Stable | Rust in round 8 | Now |
|---|---|---|---|
| `direct_url.json` that is empty, broken, not an object, without `dir_info`, or with `editable` other than `true` | not refused | the same | the same |
| `file://` with the name of another machine | not refused | refused | not refused |
| `file:/x`, `file://localhost/x` | refused | refused | refused |
| `file:x`, which is `/x` | refused | read as a path in the worktree, so not refused | refused |
| the folder is gone, or behind a link | refused; the link's target counts | the same | the same |
| an empty build stage: `.git` above, `RECORD`, each `.pth`, code in the folder, at most 10,000 entries | | the same | the same |
| a name in `RECORD` with a backslash | not read | read | not read |

Hooks of a `.pth` file: the listing failed with a computed or broken `MAPPING`, a computed argument of `map_module`, and a line with only `import`. Now each pair of two plain strings counts, and nothing fails. The text of the hook is in the digest as before. A module that only a computed pair reaches is in no listing on either side. The run itself reports it, and both sides then run the test again after its source changes (real Docker, last row below).

Real Docker, release builds, Python 3.12. "Before" is `13f5e4776a`. Each cell: the exit code of `run --all` in the first and in the second worktree, and whether the second one ran the file or took it over. Both key modes gave the same, except where named.

| Case | pytest itself | stable | before | now |
|---|---|---|---|---|
| nothing special | pass, pass | 0, 0 taken over | 0, 0 taken over | 0, 0 taken over |
| left-over 3.11 folder with an outside editable | pass, pass | 0, 0 | **3, 3** | 0, 0 |
| left-over 3.11 folder with a computed hook | pass, pass | 0, 0 taken over | **3, 3** | 0, 0 taken over |
| a computed hook in the folder that is used | pass, pass | 0, 0 taken over | **3, 3** | 0, 0 taken over |
| outside editable in the environment | pass, fail | 3, 3 | 3, 3 | 3, 3 |
| outside editable in the image, its own Python runs | pass, fail | 3, 3 | 3, 3 | 3, 3 |
| empty build stage in the image | pass, pass | 0, 0 | 0, 0 | 0, 0 |
| outside editable in the system, `image-id` | pass, fail | 0, 1 ran | 0, 1 ran | 0, 1 ran |
| the same, `build-content` | pass, fail | **0, 0 taken over** | **0, 0 taken over** | **0, 0 taken over** |
| `pyvenv.cfg` names 3.11, outside editable in the 3.12 that runs, `build-content` | pass, fail | **0, 0 taken over** | 3, 3 | 3, 3 |
| the same, `image-id` | pass, fail | 0, 1 ran | 3, 3 | 3, 3 |
| two folders and no version, outside editable in the one that runs | pass, fail | 3, 3 | 3, 3 | 3, 3 |
| two folders and no `pyvenv.cfg` | pass, pass | 3, 3 | 0, 0 taken over | 0, 0 taken over |
| the source of a module that only a computed hook reaches | pass, fail | 0, 1 ran | **3, 3** | 0, 1 ran |

A build that refused only in stable's folder took the wrong pass in the row with 3.11 and `build-content`. So Rust keeps the refusal in Python's own folder. The price is the row below it: stable runs such a project with `image-id`, and Rust does not.

Where the image was built again between the two worktrees, `image-id` runs the second one and `build-content` takes it over, on both sides. The table of round 8 was measured again with this build: the same codes, line for line, for the pairs that differ in line ends, in an empty or missing `pyvenv.cfg`, in a plugin and in a link to nothing.

Each new part taken away once, and the test in `container/folders.rs` that failed:

| Removed | Red |
|---|---|
| the folder that stable reads | `without_a_pyvenv_cfg_the_only_folder_counts`, `a_pyvenv_cfg_of_another_python_makes_both_folders_count` |
| nothing but names of any other folder | `of_a_folder_that_neither_python_nor_stable_uses_only_the_names_count` |
| the version that `pyvenv.cfg` names | `a_pyvenv_cfg_of_another_python_makes_both_folders_count` |
| the refusal in Python's own folder | the same |
| no refusal in the system folders | `an_editable_install_of_the_system_is_not_refused` |
| the name of another machine; a URL without a slash | `only_a_whole_file_url_of_this_machine_is_refused` |
| a broken hook; a computed mapping; plain strings only; an `import` line with more on it | `a_hook_that_cannot_be_read_keeps_no_test_from_its_run` |

## Round 10: names beside the used folders, and URLs as Node reads them

The next review found three faults in `fa2da906f7`.

1. A line of a `.pth` file, such as `../../python3.11/site-packages`, puts a folder on the path that is outside the set of round 9. It was in no key. Now the names in every `lib/*/site-packages` outside the set are in the digest and in the mount's inputs, whether or not `pyvenv.cfg` names a version. Nothing in such a folder is opened: no `.pth`, no plugin, no search for pytest, no refusal. A changed file under an unchanged name does not show, as with a package in the used folder. The cost: two worktrees with different left-overs do not share, and the test runs again.
2. The host of a `direct_url.json` was compared with lower-case `localhost` only.
3. An encoded slash in the path was taken as a slash. Node's `fileURLToPath` rejects such a URL, and stable then ignores the entry.

For 2 and 3 the probe has a small reader of its own, `file_path`. A path in the table is without a slash at its end. "none" is a URL that Node rejects, so stable does not refuse the package. The same list is in `container/folders.rs`, asked of the probe in one test and of a real Node in another (26.13.0 and 22.19.0).

| URL | Node and the probe |
|---|---|
| `file:///opt/x`, `file:/opt/x`, `file:opt/x`, `file://localhost/opt/x`, `file://LOCALHOST/opt/x`, `file://l%6Fcalhost/opt/x`, one with a full-width `l` in the host | `/opt/x` |
| `file:///opt\x`, `file:\\localhost\opt\x`, `file:///opt/x?q=%2F`, `file:///opt/x#f`, `file:///opt/a/%2e%2e/x`, one with a tab in it and a line end after it | `/opt/x` |
| `file:`, `file://localhost` | `/` |
| `file:///../x/` | `/x` |
| `file:///opt/a//x` | `/opt/a/x` |
| `file:///opt%5Cx` | `/opt\x` |
| `file:///opt/a%20b`, `file:///opt/a b` | `/opt/a b` |
| `file:///opt/%C3%A9`, `file:///opt/é` | `/opt/é` |
| `file:///opt/x%3Fq` | `/opt/x?q` |
| `file://C:/x`, `file:///C\|/x` | `/C:/x` |
| `file:///opt%2Fx`, `file:///opt%2fx` | none |
| `file:///opt/%zz`, `file:///opt/%`, `file:///opt/%ff` | none |
| `file://localhost:80/opt/x`, `file://user@localhost/opt/x`, `file://localhost./opt/x`, `file://elsewhere/opt/x`, `file://127.0.0.1/opt/x` | none |

About 80,000 random `file:` URLs were compared as well. Node reads none that the probe ignores. In the other direction the probe is stricter in one point: a host with a character outside ASCII counts as this machine, since Node folds some of them to `localhost`. A few paths with a drive letter behind several slashes differ in that part only. A URL that starts with a space or with `FILE:` is ignored by stable and by Rust.

Real Docker, release builds, Python 3.12, "before" is `fa2da906f7`. The cells are as in round 9.

| Case | pytest itself | stable | before | now |
|---|---|---|---|---|
| a `.pth` reaches the 3.11 folder, another version there, no version in `pyvenv.cfg` | pass, fail | 3, 3 | **0, 0 taken over** | 0, 1 ran |
| the same, `pyvenv.cfg` names 3.12 | pass, fail | **0, 0 taken over** | **0, 0 taken over** | 0, 1 ran |
| the same, both folders equal, `build-content` | pass, pass | 0, 0 taken over | 0, 0 taken over | 0, 0 taken over |
| outside editable at `file://LOCALHOST/src`, `build-content` | pass, fail | 3, 3 | **0, 0 taken over** | 3, 3 |
| the same, `image-id` | pass, fail | 3, 3 | 0, 1 ran | 3, 3 |
| an entry with `file:///opt%2Fsrc`, no such code in use | pass, pass | 0, 0 taken over | **3, 3** | 0, 0 taken over |
| an entry with `file:///%2Fsrc`, and a `.pth` that does reach `/src` in the image, `build-content` | pass, fail | **0, 0 taken over** | 3, 3 | **0, 0 taken over** |
| outside editable in the environment, `build-content` | pass, fail | 3, 3 | 3, 3 | 3, 3 |
| left-over folder with an outside editable, `build-content` | pass, pass | 0, 0 taken over | 0, 0 taken over | 0, 0 taken over |
| the same, `image-id`, the image was built again | pass, pass | 0, 0 ran | 0, 0 ran | 0, 0 ran |
| left-over folder with a computed hook | pass, pass | 0, 0 taken over | 0, 0 taken over | 0, 0 taken over |
| a computed hook in the used folder, `build-content` | pass, pass | 0, 0 taken over | 0, 0 taken over | 0, 0 taken over |
| empty build stage, `build-content` | pass, pass | 0, 0 taken over | 0, 0 taken over | 0, 0 taken over |
| the same, `image-id`, the image was built again | pass, pass | 0, 0 ran | 0, 0 ran | 0, 0 ran |
| nothing special | pass, pass | 0, 0 taken over | 0, 0 taken over | 0, 0 taken over |

The row with `%2Fsrc` is a known wrong pass that stable has too, accepted for this row. It is the price of doing as stable does with an encoded slash: the entry is ignored, so outside code that a `.pth` reaches is not refused, and `build-content` does not show a change of it. `image-id` does. No install tool known here writes such a URL.

With the version named, stable itself takes the sibling's pass over. Rust does not.

Each part taken away once, and the test in `container/folders.rs` that failed:

| Removed | Red |
|---|---|
| the names of other folders; the same in the mount's inputs only; the same where a version is named | `of_a_folder_that_neither_python_nor_stable_uses_only_the_names_count` |
| the host without regard to case; the name of another machine; a URL without a slash; an encoded slash | `only_a_whole_file_url_of_this_machine_is_refused`, `a_file_url_is_read_as_node_reads_it` |
| `%2f` beside `%2F`; a broken escape; bytes that are not UTF-8; encoded dots; the query; a backslash; white space at the end; a tab; a drive letter; a host outside ASCII | `a_file_url_is_read_as_node_reads_it` |

The parts of round 9 that this change touches were taken away again, with the same tests red.

## Round 11: a left-over folder that cannot be read

A container that runs as root with umask 077 can leave `lib/python3.11/site-packages`, or its parent, closed to the user. pytest and stable go on without it. `a3ab9477c6` stopped the listing with a `PermissionError` (exit 3).

Such a folder now has a value of its own in the digest, "cannot be read", which is neither missing nor empty. Only a refused permission counts, and only for a folder that neither Python nor stable uses. One in use still stops the listing. The probe runs as the user that runs pytest, and Python imports nothing from a folder that it cannot list. So a `.pth` line that names the folder adds no path to the listing either.

**It is not in the mount's inputs.** The container runs with the user and group of the daemon, so the daemon cannot read the folder either. `mounted.rs` reads a directory of `null` as "there is none". A closed folder is there, so that would be a change at every look, and with a closed parent an error. The daemon therefore does not see by itself that the folder was opened. The next listing does, and `run --all` makes one, also under a live daemon (measured below). Each run also compares the digest before pytest starts.

The cost: a worktree with such a folder does not share with one without it. The test runs once more.

Real Docker, release builds, Python 3.12, `pyvenv.cfg` names 3.12, folders made by root, tests as uid 1000. "Before" is `a3ab9477c6`. The cells are as in round 9.

| Case | pytest itself | stable | before | now |
|---|---|---|---|---|
| `site-packages` closed in the second worktree only | pass, pass | 0, 0 taken over | **0, 3** | 0, 0 ran |
| its parent closed in the second worktree only | pass, pass | 0, 0 taken over | **0, 3** | 0, 0 ran |
| closed in both, `build-content` | pass, pass | 0, 0 taken over | **3, 3** | 0, 0 taken over |
| closed in both, and a `.pth` names it | pass, pass | 0, 0 taken over | **3, 3** | 0, 0 taken over |
| the same with the parent closed, `build-content` | pass, pass | 0, 0 taken over | **3, 3** | 0, 0 taken over |
| nothing special, `build-content` | pass, pass | 0, 0 taken over | 0, 0 taken over | 0, 0 taken over |
| left-over folder with an outside editable (R1), `build-content` | pass, pass | 0, 0 taken over | 0, 0 taken over | 0, 0 taken over |
| readable sibling through a `.pth`, another version there, `build-content` | pass, fail | 3, 3 | 0, 1 ran | 0, 1 ran |
| the same, version named, `build-content` | pass, fail | **0, 0 taken over** | 0, 1 ran | 0, 1 ran |

Rows without a key mode gave the same with both.

One worktree, `image-id`, a `.pth` that names the folder, and a module in it that makes the test fail. The same for `site-packages` closed and for its parent closed. After each step `run --all`, then four seconds without a command, in which no further run came:

| Step | pytest itself | before | now | runs so far, now |
|---|---|---|---|---|
| closed | pass | **3** | 0 | 1 |
| asked again | pass | **3** | 0 | 1 |
| opened, the daemon goes on | fail | 1 | 1 | 2 |
| daemon restarted | fail | 1 | 1 | 2 |
| closed again, the daemon goes on | pass | **3** | 0, the first pass again | 2 |
| asked again | pass | **3** | 0 | 2 |
| daemon restarted | pass | **3** | 0 | 2 |

Each part taken away once (`container/closed.rs`). All but the last turn `a_left_over_folder_that_cannot_be_read_keeps_no_test_from_its_run` red, the last one turns `a_folder_in_use_that_cannot_be_read_stops_the_listing` red:

- the value itself; its difference from missing; its difference from empty
- that it is not in the inputs
- that its path is dropped
- the look at the folder before the listing (red on Python 3.14 only, where `is_dir` hides a closed parent)
- the failure of a folder in use

The tests do nothing as root, who reads every folder. A folder in use whose parent is closed reads as missing on Python 3.14, as before this round.

## A test file without any test

Not part of this row. One such file beside one that passes, `run --all` twice:

| Runner | stable | Rust |
|---|---|---|
| pytest here, pytest in a container, node:test | 0 | **3**, each time, and the file runs again each time |
| Jest, Vitest | 1, the runner itself reports it as a failure | 1, the same |

It is decided in `squeal-engine/src/outcomes/report.rs`, `if row.results.is_empty() && row.errors.is_empty() && !row.skipped`: a file that completed without a test, an error or a skip is `Missing`. The rule is the same for every runner. Jest and Vitest report an error for such a file, so they do not reach it. With pytest or node:test `run --all` can never exit 0 while such a file is listed. In a container a batch with such files only fails one step earlier: pytest exits 5, and `container/pytest.rs` accepts 0 and 1.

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
> After the update every pytest file in a container runs once, also where nothing changed: the stored results of earlier betas do not show whether two environments differ in line ends or in an empty `pyvenv.cfg`. An environment with an editable install of a folder outside the worktree is now refused in a container, as in the stable version. One in the system packages of an image, under a mounted environment that includes them, is not refused: with `keyMode: build-content` a change of its code does not show, as in the stable version. The same goes for an install whose recorded URL has an encoded slash (`%2F`).
>
> `squeal run --all` does not run such tests again, since they count as current. Name the data file in `inputs`, set the variable in `env.allowlist`, or change the test or the package's version. An environment made with `python -m venv` on Python 3.11 or later has its own path in it, so nothing is taken over between two worktrees that each have one, in a container too, unless the container mounts them at one `workdir`. One made with `uv venv` has not. After an install that the key does not show, for example a new version of the project's own editable package, the stored results at that key are not used again until the daemon restarts: that costs runs, never a wrong result.

## Limits

- A data file that a test only opens is in no key, on either side: the pass is taken over and `run --all` does not run the test. With `inputs` naming the file both sides run it (proven by the review of `c5e9ae53da`).
- A pass made on another machine whose environment was reported equal is taken over by pytest here. The risk is what the key does not hold, as between two worktrees.
