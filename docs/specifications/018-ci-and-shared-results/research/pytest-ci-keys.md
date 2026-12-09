# pytest-ci-keys: can CI pytest results key like a developer's?

Researcher 70899e5f for spec 018, 2026-12-09. Topic `pytest-ci-keys` of `research/README.md`. Extends `research/ci-other-runners.md` section 3 (0.1.577) and does not repeat it. Source read at `cdace24fe0` (0.1.782): `PYTEST_ADAPTER_VERSION` 4, `KEY_FORMAT_VERSION` 21. Probes ran the committed bundle `plugins/claude-code/dist/cli/squeal.mjs` (0.1.782) on Node 26.13.0 and 24.21.0, uv 0.12.2 and 0.11.0, uv's CPython 3.13.14 and 3.12.3, Ubuntu's CPython 3.12.3, pytest 9.1.1, Docker 28.5.1. Host load 2 to 3 on 16 vCPUs; no timing is reported. Probes: `probes/pytest-ci-keys/` (throwaway), outputs in its `out/`. Tags: **[exp]** verified by experiment, **[docs]** read in official docs, **[src]** read in source code, **[inf]** inferred.

## Questions answered

| # | Question | Answer |
|---|---|---|
| 1 | Key and environment inventory | 10 core and runner parts (section 1) plus 14 inputs inside pytest's own `hash`. Path-dependent: the interpreter's real path, `pyvenv.cfg` (`home`, and `executable`/`command` from a stdlib venv), and `.venv/pyvenv.cfg` in `files` as raw bytes. Installer-dependent: `pyvenv.cfg`'s `uv =`, `version_info` and `prompt` lines, `pip`/`_virtualenv` entries, and `direct_url.json` formatting. Build-dependent: `sys.version`. CI-env-dependent: the Node that runs Squeal, the JS install, the allow-listed and `PYTHON*`/`PYTEST_*` variables of the keying process **[src][exp]** |
| 2 | Portability, measured | Keys are equal today only with the same interpreter at the same path, the same uv version and the same uv command. Measured equal: another checkout path, HOME and TMPDIR, `CI=true GITHUB_ACTIONS=true`, and one Docker image at two checkout paths. Measured unequal: a copied interpreter, uv 0.11 vs 0.12, `uv venv` vs `uv sync`, a stdlib venv, pip, another Node under Squeal, and two builds of 3.12.3. Each of these moved every key. A false pass was never seen; only misses **[exp]** |
| 3 | Smallest safe normalization | Make it as D12 did for node:test. Key the interpreter by its build, not its path (`sys.version`, implementation, cache tag, SOABI, platform). Key `pyvenv.cfg` by `include-system-site-packages` alone and take it out of `files`. Compare `direct_url.json` as canonical JSON. That makes 5 of the 7 same-build variants equal. Optional: leave installer-only entries out (7 of 7). Add each distribution's wheel tags and three `PYTHON*` variables to the key. No D10-style tolerance is needed. Every pytest key moves once. No adapter or key-format raise, by D12's precedent **[exp][src][inf]** |
| 4 | Import, D11, first start | For an equal environment, `squeal import` with no daemon, then the first start, made 3 of 3 files current before any run, and they stayed current after a restart. For any environment difference: 0 of 3, both times. Status names the difference correctly, but for pytest only as `config fields hash differ; config and setup files differ: .venv/pyvenv.cfg`, whatever the real cause. Core import code needs no pytest branch. `ci export` builds no pytest adapter **[exp][src]** |
| 5 | Recommendation | Boundary: the same Python build plus the same locked distributions, path-free and free of installer-version noise. Not the same version number. Container parity already holds for pytest's own inputs inside one image. End to end it needs `ci export` to build a pytest adapter wrapped as node:test's is. Six decisions for the human, below **[inf]** |

## 1. Inventory at HEAD

**[src]**: `src/core/keys/environment-hash.ts` (`encode`), `environment-descriptor.ts`, `environment.ts`, `scheduler/keying.ts` and `lockfiles.ts`, `dependencies.ts`, `src/runners/pytest/adapter-environment.ts` (`projectEnvironment`), `environment/{hash,fingerprint,interpreter,site,entry-points,index}.ts`, and `src/core/runner-host/container/key.ts`.

| Part | Where | Class |
|---|---|---|
| `squeal-environment/1`, key format 21 | core | portable |
| `nodeVersion`: `process.version` of the process that keys, whether a daemon or `ci export` | core | CI-env-dependent. **[exp]** With the daemon on Node 24.21.0 instead of 26.13.0, 0 of 3 files matched: "Node v26.13.0 in the export, v24.21.0 here" |
| `platform`, `arch` | core | portable on one OS and arch |
| `installedDependencies`: the JS install found from the pytest `cwd` upward. `"none"` without one. With npm's or pnpm's graph, `hash([SCOPED, [], patches])`, since pytest reports `packages.imports: []`. With any other lockfile, the whole fingerprint | core | CI-env-dependent. It depends on whether the job installed the JS dependencies |
| `env`: values of policy `env.allowlist` | core | CI-env-dependent, as for every runner |
| project, `runnerName` `pytest`, `adapterVersion` 4 | runner | portable |
| `runnerVersion`: pytest's version from its `.dist-info` name | runner | portable under one lock |
| `resolvedConfig`: `cwd` (relative), `python` (the policy text), `include`, `exclude`, `state` | runner | portable |
| `resolvedConfig.hash`: D2's hash, with the inputs below | runner | see below |
| `files`: the config file, the in-worktree closure of the `pytest11` and `-p` plugins, and `<env>/pyvenv.cfg` when the env is inside the worktree, each hashed as raw bytes | runner | `pyvenv.cfg`: path- and installer-dependent; the rest portable |

Inside `hash` (`environmentHash`, worktree root written `<worktree>`):

| Input | Class |
|---|---|
| interpreter real path | path-dependent |
| `sys.version` | build-dependent: build date and compiler |
| `sys.implementation.name` and `cache_tag` | portable within one minor version |
| `pyvenv.cfg` bytes. uv writes `home`, `implementation`, `uv`, `version_info`, `include-system-site-packages` and, on `uv sync`, `prompt`. A stdlib venv writes `home`, `include-system-site-packages`, `version`, `executable` and `command` | `home`, `executable`, `command`: path-dependent. `uv`, `version_info`, `prompt`: installer-dependent. Only `include-system-site-packages` changes what Python loads |
| site-packages entry names, with in-worktree editables unversioned | installer-dependent: `pip` and `pip-*.dist-info` from a stdlib venv; `_virtualenv.pth` and `_virtualenv.py` from uv. Portable otherwise |
| `.pth` bytes | installer-dependent (`_virtualenv.pth`). An outside editable path is constant inside one image (027 D3) |
| `direct_url.json` bytes | installer-dependent formatting: pip writes `{"dir_info": {"editable": true}, "url": …}` with spaces, uv writes compact JSON with `url` first |
| config path and bytes; `project.python`, `args`; `project.env` as unexpanded templates (027 D2.2, `run/run.ts` expands them per slot) | portable |
| the 7 `PYTEST_VARIABLES` of the keying process's environment merged with `project.env` | CI-env-dependent. The export recomputes them from its own job's environment, not from the test step's |

The descriptor stores the whole pytest `hash` as one config field, `hash`. It cannot tell an interpreter difference from a package or variable difference.

**Not keyed, and relevant to CI** **[src][exp]**:
- `CI` and `BUILD_NUMBER`. pytest reads them (`_pytest/compat.py` `running_on_ci`) only to stop truncating output, in `terminal.py`, `assertion/truncate.py` and `_compare_sequence.py`.
- `PYTHONOPTIMIZE`. **[exp]**: with `=1`, an `assert` in a helper module stops failing. pytest still rewrites the asserts in test modules, but `optimize/test_h.py` went from fail to pass.
- `PYTHONWARNINGS=error`. **[exp]**: a passing test that emits a `DeprecationWarning` fails.
- `PYTHONDEVMODE`, `PYTHONHASHSEED`, locale and `TZ`.
- Wheel tags: which wheel build of a version was installed.
- glibc. **[exp]**: 2.39 on the host, 2.36 in Debian bookworm.
- System site-packages when `include-system-site-packages = true`.
- Tools a test starts from `PATH`.

**Containers** (`key.ts`, 027 D7). `resolvedConfig` gains `container`. Under `build-content` that holds the hash of the OS package list, the `dockerfileInputs` hashes, the target's `env` (templates kept, other values as the job sets them), and the services. `core` becomes the container's Node, platform and arch, with `installedDependencies: "container"` and `env: {}`. Slot variables and `HOME`/`PYTHONPYCACHEPREFIX` key nothing. Under `image-id`, CI keys `ci-uninspected`, so it never matches a developer by design.

## 2. Portability, measured

`setup-variants.sh` dumps the hash inputs (`inputs.py`) of a developer clone at a developer path, and of CI-shaped clones under `home/runner/work/small/small`, each with its own HOME and TMPDIR. `run-import.sh` runs real daemons. Fixture: `test/fixtures/pytest/small` with one `pytest` entry; 3 files, 11 checks. Outputs: `out/variants.txt`, `out/import.txt`, `out/normalize.txt`.

| B differs from A in | Daemon keys equal **[exp]** | Inputs that differ **[exp]** |
|---|---|---|
| path, HOME, TMPDIR (same interpreter, `uv sync --locked`) | 3 of 3 | none |
| the same, plus `CI=true GITHUB_ACTIONS=true` | 3 of 3 | none |
| Squeal's Node, 24.21.0 instead of 26.13.0 | 0 of 3 | `nodeVersion` |
| a copy of the interpreter at `opt/hostedtoolcache/Python/3.13.14/x64` | 0 of 3 | real path; `pyvenv.cfg` `home`; `version_info` (`3.13.14` where A has `3.13`) |
| `uv venv` + `uv pip install` of the locked set | 0 of 3 | `pyvenv.cfg` has no `prompt = app` line. That is all |
| stdlib `venv` + `uv pip install` | 0 of 3 | `pyvenv.cfg` format; `pip` and `pip-26.1.2.dist-info` present; `_virtualenv.pth` and `_virtualenv.py` absent |
| stdlib `venv` + `pip install` | not run with daemons | as above, plus `direct_url.json` formatting. Wheel-tag lines are equal once `pip` is left out |
| uv 0.11.0 instead of 0.12.2 | not run with daemons | `pyvenv.cfg`: `uv =`; `home` names the patch directory (`cpython-3.13.14-…`) where 0.12 names the minor link (`cpython-3.13-…`); `version_info` |
| Ubuntu CPython 3.12.3 vs uv's CPython 3.12.3 | not run with daemons | `sys.version` (`[GCC 13.3.0]` built Nov 2026 vs `[Clang 17.0.6]` built Apr 2024), path, `home`. SOABI is equal (`cpython-312-x86_64-linux-gnu`), but expat is 2.6.1 vs 2.5.0 and zlib 1.3 vs 1.2.13 (`out/builds-and-env.txt`) |

The rows marked "not run with daemons" are read from `inputs.py`. The model those dumps encode, N0, agreed with the daemons' keys on the 5 variants whose difference it models: same path and CI variables equal; copy, `uv venv` and stdlib venv with uv pip unequal. It does not model Squeal's Node.

**Container** **[exp]** (`container-parity.sh`, `out/container.txt`). One throwaway image: debian:bookworm-slim, uv's CPython 3.13.14 at `/usr/local/python`, uv. Two containers of it; in one the checkout sits at the host path, as 027 D5's same-path mount puts it; in the other at `/__w/small/small`, as a GitHub `container:` job does. Each built `.venv` offline. Every hash input and `files` were equal. The same build on the host at uv's own path differs from the container in the real path, `home`, `version_info` and `prompt`. So inside one image pytest's own inputs are already portable. I did not run Squeal inside the image: it has no git. The 027 container descriptor is equal by construction for one image and the same `dockerfileInputs` **[src]**. A build-stage venv at `/pkgs/.venv` (027 D3) puts no `pyvenv.cfg` in `files`, and its outside-editable paths are constant in the image **[src][inf]**.

## 3. Smallest safe normalization

**Proposal.** Each line is a D12-style change to `hash.ts`, `interpreter.ts` and `adapter-environment.ts`. Its effect on the measured variants is in `out/normalize.txt` **[exp]** of the inputs; the daemon behaviour after the change is **[inf]**.
1. **Interpreter by build, not path.** Drop the real path. Key `pythonBuild`: `sys.version`, implementation, `cache_tag`, `sysconfig` `SOABI` (it carries the debug and free-threading ABI flags) and `get_platform()`, read in the existing `-I -S` query. Optionally `platform.libc_ver()` (decision 3).
2. **`pyvenv.cfg` by meaning.** Key only `include-system-site-packages`. `home`, `executable` and `command` are paths; the build covers `version`/`version_info` and `implementation`; `uv` and `prompt` change nothing Python loads. Take `<env>/pyvenv.cfg` out of `files`, since raw bytes there undo the change. `environmentFingerprint` already holds its raw bytes and the interpreter's stat, so a recreated venv is still noticed by `recheck`.
3. **`direct_url.json` as canonical JSON** (parsed, keys sorted).
4. **Add each `*.dist-info/WHEEL` `Tag:` line.** Installer-neutral: uv and pip gave equal tag sets once `pip` is left out. Path-free, unlike `RECORD`, which differed even between two clones of one setup **[exp]**. It closes a gap that the path in the key used to hide: two wheel builds of one version.
5. **Add `PYTHONOPTIMIZE`, `PYTHONWARNINGS` and `PYTHONDEVMODE` to `PYTEST_VARIABLES`.** Each can turn a fail into a pass or back **[exp]** for the first two.
6. **Optional (decision 1): leave installer-only entries out**: `pip`, `pip-*.dist-info`, `_virtualenv.pth`, `_virtualenv.py`.

| Level | Equal to the developer (of 9 variants + container) |
|---|---|
| N0, today | same path, CI variables |
| N1 = 1 to 3 | + interpreter copy, uv 0.11, `uv venv`, the container (host vs image path) |
| N2 = N1 + 6 | + stdlib venv with uv pip, stdlib venv with pip |
| N3 = N2, with the version number in place of `sys.version` | + Ubuntu 3.12.3 = uv 3.12.3. Not recommended |

**False-pass risk of each relaxed field.**

| Field | Risk |
|---|---|
| real path | A different stdlib behind the same `sys.version`. Example: a distro split such as Debian's separate `python3-venv`, or a stdlib edited in place. Today the path does not catch this either when two machines share `/usr/bin/python3.12`. Small |
| `pyvenv.cfg` `home`/`version_info`/`uv`/`prompt` | None found. Each is a path, a number the build already covers, or a label |
| `include-system-site-packages` | Kept. Even when `true`, the system site-packages are keyed by no input today: an existing gap. Refusing CI sharing for such venvs is an option |
| `direct_url.json` formatting | None. Equal JSON |
| installer-only entries (N2) | A test that runs `pip` or imports `pip` passes on a side that has it. The `_virtualenv` shim only patches distutils install schemes |
| version number in place of build (N3) | Real. The two 3.12.3 builds bundle different expat and zlib. C-extension ABI is equal by SOABI, but behaviour behind the stdlib's C modules is not |
| glibc, if not keyed | A wheel with a glibc-dependent tag is caught by item 4. Interpreter behaviour across glibc versions is a residual |

**D10-style tolerance: none needed** **[exp][src]**. pytest's key holds no coverage, watch or CI field. With `CI=true GITHUB_ACTIONS=true` the keys were equal 3 of 3. `importDifferences` falls through to `describeDifferences` for pytest, which is right. What a part must still carry (the export recomputes the rest from its own job): the test process's values of `PYTEST_VARIABLES` minus Squeal's own additions (its runtime directory on `PYTHONPATH`, `-p squeal_pytest` in `PYTEST_ADDOPTS`), and the `python`, `env` and template expansions of the entry. The export can then refuse a mismatch. This is the record topic's, named here because it decides keys.

**Versions** **[src][inf]**. By D12's precedent (status 2026-11-09, row 018-19), no `PYTEST_ADAPTER_VERSION` or `KEY_FORMAT_VERSION` raise is needed: every pytest key moves anyway, and "the alarm accepts an adapter raise only at equal keys". `test/keys/validity/cases/adapter/pytest.ts` runs both sides on one shared environment per Python (`compare.ts`: "the pytest cases' environments, one per Python, shared by both sides"). Its decisions should not change; the row runs `test/keys/key-format.test.ts` to confirm. New tests, after D12's:
- one build at two paths keys equal;
- two builds of one version key apart;
- `uv venv` and `uv sync` key equal;
- each new variable re-keys.

Cost: every store re-runs every pytest file once.

## 4. Import, D11 and first start

**[exp]** (`run-import.sh`, `out/import.txt`). B ran `squeal import a.json.gz` before its daemon ever ran. Its daemon then started, was stopped, and started again.
- **Equal environment** (same path; CI variables): the import with no daemon said "none recorded for this worktree yet". At first start, before any run: "Imported: 3 of 3 test files current … (11 current results)". After restart: the same. The exported keys equaled B's own, so adoption needed no re-key.
- **Any difference** (copy, `uv venv`, stdlib venv, Node 24): 0 of 3 at first start and after restart, with one status line. That line was accurate for Node ("Node v26.13.0 in the export, v24.21.0 here"). For every Python cause it was the same opaque text: "config fields hash differ; config and setup files differ: .venv/pyvenv.cfg". It reads alike for a missing `prompt` line and for another interpreter.

D11's re-key, transfer and status code read only `keyParts`, closure lists and `importDifferences` **[src]** (`transfer-rekey.ts`, `scheduler/import-keying.ts`, `status/imports.ts`). A pytest export's files carry closure lists, including absent resolution candidates and observed imports, and `keyParts` as Vitest's do (`a.json.gz`). A re-key over a wider local list is runner-neutral and was not exercised with pytest.

**pytest-specific gaps**:
1. **The descriptor's single `hash` field** hides the cause. Splitting it into `pythonBuild`, `venv`, `sitePackages`, `pth`, `directUrls`, `wheelTags` and `variables` would let D5's line say "Python build differs" or "installed packages differ" **[src][exp]**.
2. **`ci export` builds no pytest adapter.** `daemonRunners` builds Vitest's and node:test's, and `PartRunner` is `"vitest" | "node-test"`. A pytest path would wrap `createPytestAdapter` with `wrapContainerEnvironmentAdapter`, as node:test's is. Its environment would read the export job's `process.env` **[src]**.
3. **An environment that is not `ready`** keys as `unavailable`. A worktree without `.venv` adopts nothing. This is 007 open question 1, decided "not built" **[src]**.
4. **setuptools editables leave `packages/*/src/*.egg-info/` untracked** in the tree, so the developer export's header read `dirty: true` **[exp]**. A `ci record` part's `dirty` flag would read it too.
5. **The Node difference.** In a project without JavaScript, Node only runs Squeal, yet it keys every pytest file. D19 names a mismatch only for `shared.ref` **[exp][src]**.

## Recommendation

- **Boundary: the same Python build plus the same locked distributions.** Key it as items 1 to 5 of section 3 (N1, plus wheel tags and three variables). That matches across checkout paths, interpreter locations, uv versions, `uv venv` vs `uv sync`, and container-vs-host for one build, without a known false pass. Do not widen to the version number (N3). Let CI that provisions Python with uv (`.python-version` with a patch version, `uv sync --locked`) match developers who do the same. Whether `actions/setup-python`'s CPython equals uv's is not determined. They are separate builds, so under N1 they should not match.
- **Containers.** For pytest's own inputs, parity holds today inside one image. End to end it needs gap 2 built, `keyMode: build-content`, and the export job running inside the image. No container-specific key change is needed.
- **Status.** Split the descriptor (gap 1) in the same row as the key change, since both move every pytest key once.

## Open questions for the human

1. **Installer kind.** Should a stdlib `venv` + pip environment match a uv one (N2)? The risk is tests that use `pip`. Or should both sides use uv (N1)?
2. **Node version for pytest keys.** Drop it from pytest keys (every PATH tool is already unkeyed; a test that starts `node` is the risk)? Or keep it and require CI to run Squeal on the developer's Node (D18 pin)?
3. **glibc in the Python build.** Keying it splits a developer on Ubuntu 24.04 (glibc 2.39) from an `ubuntu-22.04` runner (2.35) and from bookworm images (2.36).
4. **New keyed variables.** Keying `PYTHONOPTIMIZE`, `PYTHONWARNINGS` and `PYTHONDEVMODE` also moves the local keys of anyone who sets them.
5. **Venvs with system site-packages.** Should `include-system-site-packages = true` refuse sharing? Today nothing keys the system site-packages.
6. **One re-run.** Accept that every pytest file re-runs once per store when the keys move.

Not determined:
- the `sys.version` of a GitHub runner's setup-python CPython: no runner was available, and the brief allows no web search;
- a run of Squeal itself inside a container: the image had no git.

## Sources

- Squeal at `cdace24fe0`: `src/runners/pytest/{adapter-environment.ts,version.ts}`, `src/runners/pytest/environment/{hash,fingerprint,interpreter,site,entry-points,index,states}.ts`, `src/runners/pytest/run/{run,command,observed}.ts`, `src/core/keys/{environment,environment-hash,environment-descriptor,key-format,dependencies}.ts`, `src/core/scheduler/{keying,lockfiles}.ts`, `src/core/runner-host/container/key.ts`, `src/cli/ci-export.ts`, `src/core/ci/parts.ts`, `src/core/store/transfer-rekey.ts`, `test/keys/validity/{compare.ts,cases/adapter/pytest.ts}`, `test/keys/key-format.test.ts`.
- Specs: 018 D1, D10 to D12, D18, D19, D25 to D27 and `status.md` 2026-11-09 (row 018-19); 007 D2, D4 and open question 1; 027 D2, D3, D5 and D7.
- pytest 9.1.1 source as installed: `_pytest/compat.py` (`running_on_ci`), `_pytest/terminal.py`, `_pytest/assertion/truncate.py`, `_pytest/assertion/_compare_sequence.py`.
- Prior research: `research/ci-other-runners.md` section 3.
- Probes and outputs: `research/probes/pytest-ci-keys/`.
