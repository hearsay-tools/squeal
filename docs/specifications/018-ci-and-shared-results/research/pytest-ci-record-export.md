# pytest-ci-record-export: recording a CI pytest run and exporting it

Researcher 03978b33 for spec 018, 2026-12-09. Brief: `research/README.md`, topic `pytest-ci-record-export`. Extends `ci-other-runners.md` 3; key portability is the parallel topic `pytest-ci-keys`, not this one. Squeal source read at `cdace24fe0` (0.1.782, `KEY_FORMAT_VERSION` 21, `PYTEST_ADAPTER_VERSION` 4); probes ran the plugin and CLI committed there (`plugins/claude-code/dist/`). Python 3.14.7 and 3.10.20 (uv-managed), pytest 9.1.1, pytest-xdist 3.8.0, pytest-cov 7.1.0 (coverage 7.18.0), pytest-split 0.11.0, pytest-shard 0.1.2, uv 0.12.2. Fixtures: `test/fixtures/pytest/small` (plus one pytester test) and `gen-big.py` (1,000 modules, 200 test files, 600 tests), fresh git clones under `$TMPDIR`. Host load 0.4 to 2.8 on 16 vCPUs; timings are medians of 3 to 5 runs on this host, not CI. Probes: `probes/pytest-ci-record-export/` (throwaway; results in `out/`). Tags: **[exp]** verified by experiment, **[docs]** read in official docs, **[src]** read in source code, **[inf]** inferred.

## Questions answered

| # | Question | Answer |
|---|---|---|
| 1 | Attach | The daemon's attach (`-p squeal_pytest` in `PYTEST_ADDOPTS`, the plugin on `PYTHONPATH`) breaks `python -I -m pytest` and `python -E -m pytest`: exit 0 becomes 1, `ModuleNotFoundError: No module named 'squeal_pytest'`. Asking for the plugin from inside Squeal's `sitecustomize` (in-process `PYTEST_ADDOPTS`, given back once loaded) kept stdout, stderr and exit code equal in 21 of 21 invocations on 3.14 and 8 of 8 on 3.10, and records nothing where `PYTHONPATH` is ignored. Zero-edit attach works; no invocation needs an opt-in **[exp][src]** |
| 2 | Results, observed sets, metadata | One CI invocation and the daemon's batches of 5 gave equal checks, outcomes and observed import closures for 200 of 200 files (and 6 of 6 outcome files: setup and teardown errors, skip, xfail, xpass, strict xpass, module skip, a spawned module). A part must also carry per-file items before and after selection, the config, options, interpreter and variables listed in section 2 **[exp]** |
| 3 | Sharding, xdist, completeness | xdist `load`, `loadfile`, `worksteal` with 4 workers: 200 of 200 equal, once controller and worker events are merged per session. pytest-split and pytest-shard cut files at the item level (pytest-split `least_duration` cut 200 of 200; pytest-shard cuts silently). Merging one file's items across all jobs reproduced 200 of 200 files and closures. A per-file item-completeness rule replaces Vitest's shard-count rule **[exp][src]** |
| 4 | Input evidence | (a) Endpoint hashes alone certify 0 of 3 and 0 of 200 files: 58% of small-fixture inputs and 35% of the big fixture's are absent import candidates, which D33 never certifies. (b) An audit hook on `open`/`listdir` alone: 0 and 0. (b) with a candidate probe on every import statement: 3 of 3 and 0 of 200. (c) Both: 3 of 3 and 39 of 200; with endpoints extended to absent, untouched paths: 3 of 3 and 200 of 200. Cost on an import-heavy fixture: +30% (Squeal's plugin, the daemon pays it too), +83% read hashing, +142% with candidate probes; output unchanged with pytest-cov and xdist **[exp]** |
| 5 | Part format, export, flags, action | Format raise to `squeal-ci-part/7`: today's readers take every part whose runner is not `node-test` as Vitest (`isNodeTest`). `ci export` adds `createPytestAdapter` per `pytest` entry (container entries wrapped as node:test's are), and needs the project's Python environment in the export job. Flags: leave out files not run whole, and parts with the daemon's refused flags or a config other than the entry's. `ci/action.yml` needs no change **[src][exp][inf]** |
| 6 | Recommendation | First slice: the in-process attach, single-process and xdist runs, item-completeness per file, endpoint hashes plus a Python audit hook (reads hashed, writes, withheld children), and absent paths certified at both ends. About 1.5 to 2 times the node:test slice **[inf]** |

## 1. Attaching `ci record` to pytest

**What exists** **[src]**. `ci record` (`src/cli/ci.ts` `startFor`) records only when Vitest resolves or `squeal.config.json` has a `nodeTest` entry; otherwise it runs the command unchanged. The daemon runs `<env>/bin/python -m pytest -c <config> -p squeal_pytest ...` (`run/command.ts`), with `squeal_pytest.py` and `sitecustomize.py` on `PYTHONPATH`. `squeal_pytest` writes every record of a process to the one file `SQUEAL_PYTEST_EVENTS` names, raises `pytest.UsageError` on a refused flag, and records imports only (no `open` reads). `sitecustomize.py` records `spawned` imports of Python processes a test starts and `written` directories, then runs the `sitecustomize` it shadows.

**The daemon's attach, unchanged** **[exp]** (`probes/.../attach/attach.py`, `ATTACH_MODE=addopts`, `out/attach-addopts-py314.json`). Equal output and exit code for `.venv/bin/pytest`, `python -m pytest`, `pytest` on an activated `PATH`, `uv run --no-sync pytest`, `-v`, a project `PYTEST_ADDOPTS` (`-x -p no:cacheprovider`), config `addopts`, `PYTEST_DISABLE_PLUGIN_AUTOLOAD=1`, a project `PYTHONPATH=src`, `--cov`, `-n 2`, a nested pytester run, and failing outcome files. It fails on two:
- `python -I -m pytest` and `python -E -m pytest`: exit 0 becomes 1. `-I`/`-E` drop `PYTHONPATH`, but pytest still reads `PYTEST_ADDOPTS`, so `-p squeal_pytest` names a module it cannot import. CPython: `-E` "Ignore all `PYTHON*` environment variables" **[docs]**; `PYTEST_ADDOPTS` is not one.
- xdist: three processes append to one events file with no pid on most records, and the controller writes every phase again (24 phases recorded 48 times), since `xdist/dsession.py:329` calls `pytest_runtest_logreport` on the controller **[src]**.

**An attach that keeps every command's output** **[exp]** (`probes/.../ciruntime/`, assembled by `setup-runtime.sh`). `ci record` would put only a CI `sitecustomize` on `PYTHONPATH`. In each Python process that loads it, it names a per-process events file and prepends `-p squeal_ci_pytest` to that process's own `PYTEST_ADDOPTS`; the plugin, once loaded, gives the project's value back to `os.environ`, so a child decides for itself. Results: 21 of 21 invocations equal on 3.14 (`out/attach-site-addopts-py314.json`) and 8 of 8 on 3.10 (`out/attach-site-addopts-py310.json`), import edges equal to the daemon-style attach (55 of 55). `-I`, `-E`, `-S` run plain and record nothing. pytest 9.1.1 `Config.parse` reads `PYTEST_ADDOPTS` (line 1695), then `-p` plugins (1762), then entry points (1769), then `PYTEST_PLUGINS` (1772) **[src]**. Asking through `PYTEST_PLUGINS` instead also kept output equal but lost the 4 import edges made while a `pytest11` plugin loads (51 against 55) **[exp]**.

Two traps seen on the way, each a product rule **[exp]**: an exception in the CI `sitecustomize` prints `Error in sitecustomize` to stderr; an exception in a CI hook (`pytest_configure` reading `sys.flags.safe_path` on 3.10) turned every run into exit 3, `INTERNALERROR`. Every CI-mode hook must catch everything, and the CI mode must not raise `UsageError` for refused flags as the daemon's plugin does: it records them (D20.2). A pytester subprocess run loads the hook too (`pytester.py:719` deletes only `PYTEST_ADDOPTS`, and the probe re-adds it): a pytest process whose environment already holds `SQUEAL_PYTEST_FILE` is nested and its results are ignored, as row 018-68 ignores nested node:test runs.

## 2. Results, observed sets, and what a part must carry

**Equality with the daemon** **[exp]** (`probes/.../results/results.py`; `out/results-*.summary.json`). Per file: the checks (node id after `::`), outcomes joined as `report.ts` joins phases, completion, and the observed closure (`observeBatch`'s reachability over import and spawned edges from the file and its conftests):

| Run | Files | Equal to daemon | Not run whole |
|---|---|---|---|
| small, `tests` | 3 | 3 | 0 |
| small, 6 outcome files (fail, phases, module skip, spawned module and script) | 6 | 6 | 0 |
| big, `tests` | 200 | 200 | 0 |
| big, `-n 4` with `load`, `loadfile`, `worksteal` | 200 each | 200 each | 0 |
| big, `--splits 2 --group 1` | 200 | 100 | 100 (all items in group 2) |

Parametrized ids match. Durations are pytest's own phase durations in both. CI writes `__pycache__` beside test files (pytest's assertion rewrite; the daemon redirects it with `PYTHONPYCACHEPREFIX`); `writtenAbove` keeps only directories above a closure path, so these do not enter `written` **[exp][src]**. Without `--continue-on-collection-errors`, which CI commands rarely pass, one collection error interrupts the session (exit 2) and no file completes **[exp]**. Cross-file state: CI runs a whole job in one process where the daemon runs 5 files per process; a pass that depends on another file's side effects differs in both. The daemon already accepts this class for batches **[inf]**.

**A trap in today's report code** **[src][exp]**: `readBatch` (`run/report.ts`) marks a file completed when `own.every(...)` holds, which is true for a file with no items. A file whose items `-k`, `-m`, `--deselect`, `--lf`, pytest-split or pytest-shard removed would read as a pass with zero checks. pytest-shard drops items with `items[:] = ...` and no `pytest_deselected` call (`pytest_shard.py:63`), so the deselection events cannot catch it. The probe plugin records, per file, the items before and after every plugin's selection (a `pytest_collection_modifyitems` wrapper); a file is whole when both counts are equal.

**What a pytest part must carry** so `ci export` can match it to a `pytest` entry and leave out the rest **[src][inf]**, per recorded session (one pytest process, or an xdist controller with its workers):
- `cwd` relative to the root, `inipath` and `rootpath` relative (the entry's config, as the daemon's `-c` resolves it), `importmode`, `override_ini` (`-o`), the `-p` plugins named, `keyword` (`-k`), `markexpr` (`-m`), `deselect`, `ignore`, the daemon's refused flags (`lf`, `failedfirst`, `stepwise`, `usepdb`, `trace`, `looponfail`, `update_snapshots`), `exitfirst`/`maxfail`, xdist's `numprocesses`/`dist`/worker count, pytest-split's `splits`/`group`, pytest-shard's `shard_id`/`num_shards` (all read with `config.getoption` in the probe);
- the interpreter: `sys.prefix` relative to the root (or outside), `sys.version`, implementation, cache tag, and `sys.flags` (`isolated`, `ignore_environment`, `no_site`, `safe_path`);
- the variables as the project's process saw them before Squeal's additions, hashed with `configFieldHash`: the seven `PYTHON*`/`PYTEST_*` variables the pytest environment hash holds, each variable an entry's `env` names, and each `env.allowlist` variable (D25's rule). A templated value (`{slot}`, `{slot0}`, `{worktreeSlot}`, spec 027 D2) is keyed as its template; the export should compare it as `ciContainerTargetEnv` does (template kept, slot variables skipped), never the CI value;
- `nested`: the process started with `SQUEAL_PYTEST_FILE` set;
- per file: items before and after selection, checks, outcome, duration, observed (`paths`, `spawned`, `written`), any collection error.

## 3. Sharding, xdist and completeness

**How Python CI splits pytest** **[exp][src]**. pytest has no `--shard`. pytest-xdist runs workers inside one command (`PYTEST_XDIST_WORKER`, `config.workerinput`); every worker collects every file, the controller collects nothing and re-emits reports. pytest-split (`--splits N --group i`) and pytest-shard (`--shard-id i --num-shards N`) split items across jobs; explicit per-job paths split by file.

**xdist works** **[exp]** once each process writes its own events file and the part builder joins a session: items from a worker's `collected`, phases deduplicated by (node id, phase), import edges as the union over workers. With `load`, one file's items run on several workers; the union still reproduced 200 of 200 closures and outcomes, because each worker imports every test module while collecting. Cost: every worker pays collection and recording (CPU +28% events only, section 4).

**Items cut across jobs** **[exp]** (`probes/.../results/merge.py`). pytest-split's default `duration_based_chunks` cut 0 of 200 files here (1 of 3 in the small fixture: a chunk ends mid-file); `least_duration` cut 200 of 200; pytest-shard hashes items, so it cuts most files. Merging each file's items across all jobs of a split (3 groups, 2 groups, 3 shards): items before selection equal in every job, every item ran exactly once, and the merged closure equalled the unsplit run for 200 of 200 files in each case.

**Completeness rule** **[inf]**. Vitest and node:test refuse an incomplete shard set by index (`shardRefusal`, `export-check.ts`), and `duplicateRefusal` refuses a file two parts hold. pytest parts carry no shard index that every splitter sets, and a file may legitimately sit in several parts. Per file instead: export a pytest file when its items before selection are the same in every part that collected it, and the items that completed across those parts are exactly that set, each once. This needs no shard count, catches a missing job (its items are missing), `-k`, `-m`, `--lf`, pytest-shard's silent drop, and `--dist each` (items twice). Reference set: pytest's own `-k`/`-m`/`--deselect` belong to the project's suite when the entry's config or `args` names them (007 D6), so the part must say whether CI's values equal the entry's; with other values the file is not whole. The observed union of a project (D11: "the union still enters every key") then comes from every part's files, as with Vitest shards.

## 4. Input evidence: endpoints, audit hooks, or both

**What a pytest key holds** **[exp]** (daemon export of the small fixture). Closure inputs per file: 18, 32, 75; absent import candidates among them: 10, 22, 50 (58% of 125). The big fixture: 193,981 inputs over 200 files, 67,836 absent (35%). The environment's `files` hold 19 paths, 14 absent, plus `.venv/pyvenv.cfg`, which `.gitignore` hides; `files` are read in the export checkout, not certified by parts (`RunDescriptor` omits them, `parts.ts`) **[src]**.

**Why Node's evidence does not apply** **[src]**. `evidence.cjs` wraps Node's `fs` and module loads. A pytest-only command has no hooked process, so `finishAll` (`ci.ts`) takes `touched: "all"` and D33 certifies nothing. D33 rule 3 and D30's non-goal leave every absent path uncertified.

**Measured** **[exp]** (`probes/.../evidence/certify.py`, `out/certify-*.txt`). A probe audit hook (`ciruntime/_squeal_evidence.py`, `sys.addaudithook`) writes `evidence.cjs`'s line format: `open` for reading hashed as a git blob, writes and removals as `w`, `shutil.rmtree` as `t`, `os.listdir`/`os.scandir` as names hashes, a `subprocess.Popen` with an `env` lacking Squeal's settings as `t: [""]`. Candidate probes: on every import statement (a wrapped `builtins.__import__`, cached modules too, failed imports too), the content or absence of `<location>/<name>.py` and `<location>/<name>/__init__.py` in each search location. Files with every input certified:

| Rule | small (3) | big (200) |
|---|---|---|
| (a) endpoints alone (D30-D34, nothing changed) | 0 | 0 |
| (b) audit, `open` and `listdir` only | 0 | 0 |
| (b) audit with candidate probes | 3 | 0 |
| (c) endpoints and audit with candidate probes | 3 | 39 |
| (c) with absent untouched paths certified at both ends (not in D33 today) | 3 | 200 |

Without probes, the gaps are candidates of names already in `sys.modules` (`json.py`, `importlib/__init__.py`, `app.py` at the root): Python's finders never look for them again. With probes, the big fixture's gaps are candidates of imports that never run: `m438` is in 161 files' static closures through a function-local import in an uncalled function, so its `m411_fast` candidates have no read at all. Only an endpoint rule covers those. On Python 3.10 the probe certified 3 of 3 as on 3.14.

**Soundness** **[exp]**. A test whose shell appends to `src/app/lazy.py`, imports it and restores it passed on the changed content. The read evidence held `a7e3edc4` where the checkout holds `3e95ee1f`, so (b) and (c) refuse the file; (a) alone would certify it (stable at both ends). Residual of (c) **[inf]**: reads by non-Python programs and by native code that bypasses Python's `open` (D34's class); a Python child started with `-I`, `-E` or `-S` loads no hook and is not detected as withheld (the parent's `subprocess.Popen` audit event sees its argv, so a product can mark it withheld); a valid `.pyc` executed in place of changed source with equal mtime and size. The extension for absent paths must ignore names `.gitignore` hides when comparing listings, or `ci record` must set `PYTHONPYCACHEPREFIX` as the daemon does: pytest's rewrite creates `__pycache__` in every test directory.

**Cost** **[exp]** (`probes/.../evidence/cost.py`, `out/cost-*.txt`; big fixture, import-heavy: 1.07 s for 600 trivial tests; the probe hook is unoptimised, one JSON line per event):

| Command | plain | Squeal's plugin | + read hashing | + candidate probes |
|---|---|---|---|---|
| `tests -q` (wall = CPU) | 1.07 s | +30% | +83% | +142% |
| `--cov=big` | 2.56 s | +15% | +46% | +76% |
| `-n 4` (CPU) | 4.39 s | +28% | +78% | +148% |

About +0.3 s, +0.9 s and +1.5 s for 1,000 imported modules. Output, including pytest-cov's table on coverage 7.18 (`sys.monitoring` on 3.14), stayed equal at every level. A suite whose tests take longer than its imports pays proportionally less **[inf]**.

## 5. Part format, export, flags, CI action

**Format** **[src]**. `PartRunner` is `"vitest" | "node-test"`; `isNodeTest` (`export.ts`) and `recordedRunners` (`cli/ci-export.ts`) treat every other part as Vitest, so a `runner: "pytest"` part at format 6 would be read as Vitest by today's export ("the parts record Vitest, and vitest does not resolve"). Raise to `squeal-ci-part/7`, so readers of 3 to 6 reject the file by format (`readPart`), and make the split `runner === "vitest"`. Readers accept 3 to 7; a format 7 part adds `pytest` header fields (section 2) and per-file items. Like D26, pytest parts never refuse the whole export, only their entry's files. The gate's `--parts` reads Vitest only (`code/gate/parts.ts:90`) and needs no change.

**Export** **[src][inf]**. `daemonRunners` (`cli/ci-export.ts`) gains `createPytestAdapter` per `pytest` entry when pytest parts exist, and `containerKeyOf`, now typed to `NodeTestProject`, takes a `PytestProject` too, so a container entry keys as spec 027 D7.2 says. The adapter's environment needs the entry's interpreter: `interpreter.ts` spawns `<env>/bin/python -I -S`, and `files` read `.venv/pyvenv.cfg`. So the export job must set up the same environment as the test job (`uv sync --locked`, or run inside the project image); without it the entry's files are unkeyed and left out with one line. Whether that environment keys equal to the test job's is `pytest-ci-keys`' question. Per entry, like D26: match `cwd`, config file and the entry's `args`; leave out on another interpreter, on variables that differ, or on a refused flag.

**Flags** **[src][exp][inf]**:

| Flag or case | Rule |
|---|---|
| `-k`, `-m`, `--deselect`, node ids `file.py::test`, pytest-split/shard cuts | Not whole by item counts; mergeable across parts (section 3) when CI's `-k`/`-m` equal the entry's |
| `-x`, `--maxfail` | No refusal: files completed before the stop are whole, the rest incomplete |
| `--lf`, `--ff`, `--sw`, `--sw-skip`, `--pdb`, `--trace`, `--looponfail`, `--snapshot-update` | Leave out the session, naming the flag (the daemon's `REFUSED` list); never `UsageError` in CI |
| `-c`, `--rootdir`, `--confcutdir`, `--import-mode`, `-o`, `-p` beyond the entry's | Leave out unless equal to the entry's resolved config; `-o cache_dir=` and `-p no:cacheprovider` can be allowed |
| `-n`, `--dist load/loadfile/worksteal/loadscope/loadgroup` | Supported by session merge; `--dist each` gives every item twice: not whole |
| `--cov` | Allowed: the daemon passes `--no-cov`, and `environment/hash.ts` holds no coverage field |
| `python -I`, `-E`, `-S`; nested pytester run | Nothing recorded; a nested session's items ignored |

**CI action** **[src][inf]**. The attach needs nothing outside `ci record`: it sets `PYTHONPATH` and its settings variable itself, and the runtime is in the bundle. `ci/action.yml` and `setup.sh` stay as they are; `v0` stays compatible (D20.1). The README gains a pytest step and the export job's Python setup. D20.2 holds: a refused flag or a missing interpreter is a note.

## Recommendation for Squeal

1. **Attach in-process.** CI-mode `sitecustomize` asks for the plugin through its own process's `PYTEST_ADDOPTS` and writes one events file per process. Never put `-p` in the command's environment.
2. **First slice: single-process and xdist runs**, files completed whole, with the per-file item rule of section 3. It already takes cuts across jobs at no extra format cost; pytest-split's default algorithm cuts few files, `least_duration` and pytest-shard cut most.
3. **Evidence (c), with one addition:** a Python audit hook in every hooked Python process (reads hashed, writes, removals, withheld children including `-I`/`-E`/`-S` children), and endpoint hashes certifying an absent, untouched path whose directory listing (ignored names left out) is equal at both ends and to the commit. Endpoint hashes alone, or the hook alone, export none of the big fixture's 200 files; with the addition, 200 of 200 with or without candidate probes (`out/certify-big-audit-open.txt`, column `all`). The read hashing is what refuses a module changed and restored around its import (section 4); a shadow module created mid-run and imported is read through `open`, so its read evidence differs from the checkout's absence and D33 never falls back for it **[inf]**. Candidate probes then add no file on either fixture, so leave them out unless question 1 is refused.
4. **Format 7**, `runner: "pytest"`, readers 3 to 7, the Vitest split by `runner === "vitest"`.
5. **Size** **[inf]**: the runtime exists, and the part builder reuses `report.ts` and `observed.ts`. New: CI mode of the plugin and `sitecustomize`, the audit hook (beside `evidence.cjs`), the session merge, the pytest part builder, entry matching like D26, the item-completeness rule, the export's pytest adapter, and a D33 amendment for absent paths. About 1.5 to 2 times the node:test slice (D22 to D29); the D33 amendment touches core code every runner shares.
6. **Risks**: the recording cost on import-heavy suites (+83% to +142% here before optimisation); the export job needs the project's Python environment; tools a test starts from `PATH` and native reads stay unkeyed, as for every runner.

## Open questions for the human

1. **Evidence rule.** Accept the D33 amendment (absent, untouched paths certified by listings equal at both ends), which also applies to Vitest and node:test parts? Without it, 39 of 200 files of the big fixture export; with it, 200 of 200. Its residual is D34's: a non-Python program creates a candidate module, a test imports it, the program removes it.
2. **Candidate probes, only if question 1 is refused.** They cost about 0.6 ms per imported module here and certify absent candidates of imports that run (small fixture 3 of 3), but not those of imports that never run (big fixture 39 of 200). With the amendment they add nothing measured.
3. **Splits across jobs.** Build the per-file item merge now, or leave out cut files in the first slice?
4. **Export job.** Require the project's Python environment in the export job, or let `ci record` compute the pytest environment in the test job and carry it in the part?
5. **A user.** As `ci-other-runners.md` asked: is there a project whose CI runs pytest, to measure real cost and reuse? `pytest-ci-keys` decides whether its keys can match at all.

## Sources

- Squeal at `cdace24fe0`: `src/cli/{ci.ts,ci-parts.ts,ci-export.ts}`; `src/core/ci/{parts.ts,inputs.ts,reuse.ts,export.ts,export-check.ts,export-node-test.ts}`; `src/runners/pytest/runtime/{squeal_pytest.py,sitecustomize.py}`, `run/{command.ts,report.ts,observed.ts}`, `environment/interpreter.ts`, `adapter.ts`; `src/runners/node-test/ci-record.ts`; `src/runners/ci-runtime/evidence.cjs`; `src/core/runner-host/container/key.ts`; `src/core/code/gate/parts.ts`; `ci/action.yml`, `ci/setup.sh`. Specs 018 (D8 to D34), 007 (D2 to D6), 027 (D1, D2, D7).
- Installed packages read in the probe venv: pytest 9.1.1 `_pytest/config/__init__.py` (`Config.parse`, lines 1695 to 1772), `_pytest/pytester.py:719`; pytest-xdist 3.8.0 `xdist/dsession.py:329`; pytest-shard 0.1.2 `pytest_shard/pytest_shard.py:56-63`; pytest-split 0.11.0 `pytest_split/plugin.py:169`.
- CPython command line (`-E`, `-I`, `-S`): https://docs.python.org/3/using/cmdline.html; audit events: https://docs.python.org/3/library/audit_events.html (as cited in `ci-other-runners.md` for 3.13.14; behaviour here verified by experiment on 3.10.20 and 3.14.7).
- Probes and outputs: `probes/pytest-ci-record-export/` (`attach/`, `ciruntime/`, `results/`, `evidence/`, `out/`).
