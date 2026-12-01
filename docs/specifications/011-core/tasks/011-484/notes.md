# Row 011-484: observed runtime inputs drop tool-cache and virtualenv artifacts

Worker 69241f9d, wave 144, 2026-12-01. Shape: slice, test first.

## Change

- `isObservedToolArtifact(path)` in `src/core/keys/observed.ts`: a listing
  path is read as its directory; the root (`./`) is kept. True when a segment
  is `__pycache__`, `.pytest_cache`, `.ruff_cache`, `.mypy_cache`, `.tox`,
  `.nox`, `.hypothesis` or `__pypackages__`, or starts with `.venv`, or the
  last segment ends with `.pyc` or `.pyo`. A bare `venv` segment is kept.
- Write side, `inputsOfReads` (`src/core/scheduler/observed.ts`): the
  predicate joins the closure filter before the link read
  (`linkTargets`) and again after links and listings are joined. So an
  artifact is never asked of `git check-ignore`, never stat'ed for a link,
  never hashed by `keys.track`, never written to `observed.*`. This is
  earlier than the brief's "alongside `scratch(target)`": the outputs are the
  same, and a run that read 21,000 artifacts no longer sends them to git.
  `observed.direct` and `observed.modules` are filtered by `kept` in
  `observedGrowth`, so they lose the artifacts with no change.
- Read side, `WorktreeKeys.effectiveObserved` (`src/core/scheduler/keying.ts`):
  `isClosurePath(path) && !isObservedToolArtifact(path)`. Closures, record
  growth, `provenObserved` and `#release` read through it, so a store that
  holds artifacts already drops them from closures, then from extra files
  and `file_hashes` at the next release.
- `rekeyFiles` (`src/core/store/transfer-rekey.ts`): the same filter on the
  stored observed entry, so an import re-keys as a daemon here keys.
- The shared `observed.*` meta keys are not pruned (011 C3, merged and never
  pruned); the artifacts stay stored and every read leaves them out.
- pytest's `environment.files` do not pass through any of these; untouched.

## KEY_FORMAT_VERSION: not moved (stays 21)

The alarm fired for the global component (its entries' emitted code
changed) and ran the corpus. Both new cases gave keys that differ from the
last release's (the closure loses the artifacts), with outputs equal where
keys are equal, nothing raised, nothing reported, and no uncovered changed
line. Per `src/core/keys/key-format.ts`, a change of a key's inputs re-keys
its checks by itself and a raise needs a case whose outputs differ at equal
keys; none does. A probe test (deleted after) printed the verdicts:

```
case 1 (fresh reads):  keysEqual false, outputsEqual true, reported [], raised []
case 2 (read back):    keysEqual false, outputsEqual true, reported [], raised []
comparison: fired true, uncovered [], global 21 -> 21
```

Release closure (case 1): `.pytest_cache/v/cache/nodeids, .venv/bin/python,
ignored/data.txt, pkg/, pkg/.ruff_cache/, pkg/.ruff_cache/CACHEDIR.TAG,
pkg/__pycache__/mod.cpython-314.pyc, pkg/a.pyc, test/a.test.ts`. Candidate:
`ignored/data.txt, pkg/, test/a.test.ts`.

`src/core/store/transfer-rekey.ts` is not among the validity path's entries
(`test/keys/validity/entries/global.ts`), so the alarm holds none of its
lines; `test/scheduler/observed-tool-artifacts.test.ts` covers it instead.

## Validity harness note

In an `assemble` case, `runtime` and `elsewhere` do not combine: the harness
(`test/keys/validity/harness/assemble.ts`) returns after the runtime branch,
so `elsewhere` is never read. The brief asked for one case with both; it is
two cases in `test/keys/validity/cases/listing/tool-artifacts.ts`.

## Tests (each checked to fail without its fix)

`test/scheduler/observed-tool-artifacts.test.ts`, 31 tests:

- the predicate over 17 artifact paths and 11 kept paths;
- `inputsOfReads` drops artifact files and listings the run did not write,
  keeps `.env`, `ignored/build.txt`, `pkg/`, `pkg/mod.py`;
- `WorktreeKeys`: a store whose observed set and `file_hashes` hold
  `.venv/bin/python` and `pkg/.ruff_cache/...` from an earlier daemon. The
  next start keys the closure as `ignored/build.txt, test/a.test.ts`, extra
  files as `ignored/build.txt`, and drops the artifacts from `file_hashes`.
  Fails with the `effectiveObserved` filter removed (checked);
- an import re-keys to the local key without the stored artifacts. Fails
  with the `transfer-rekey.ts` filter removed (checked).

## Commands and results

```
pnpm install --frozen-lockfile                      -> Done in 474ms
pnpm exec vitest run test/scheduler/observed-tool-artifacts.test.ts   (before the fix)
                                                    -> 30 failed (30)
timeout 600 pnpm exec vitest run test/scheduler/observed-tool-artifacts.test.ts \
  test/scheduler/observed-inputs.test.ts test/keys/observed.test.ts \
  test/keys/closure.test.ts test/keys/key-format.test.ts
                                                    -> Test Files 5 passed (5), Tests 84 passed (84)
pnpm run lint                                       -> exit 0; 3 warnings, 2 infos, all in files
                                                       this row does not touch
pnpm run typecheck                                  -> exit 0
PATH=~/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run \
  test/scheduler/observed-tool-artifacts.test.ts    -> Tests 31 passed (31)
timeout 900 pnpm exec vitest run --maxWorkers=4 test/ci/inputs-here.test.ts \
  test/ci/inputs.test.ts test/cli/code-gate-parts-link.test.ts \
  test/runners/observe/rewritten.test.ts test/scheduler/observed-direct.test.ts \
  test/scheduler/observed-growth.test.ts test/scheduler/observed-inputs.test.ts \
  test/scheduler/observed-malformed.test.ts test/scheduler/observed-regrow.test.ts \
  test/scheduler/observed-tool-artifacts.test.ts test/scheduler/proven-observed.test.ts \
  test/status/import-observed.test.ts test/store/transfer-import-sliced.test.ts \
  test/store/transfer-rekey.test.ts test/store/transfer.test.ts
                                                    -> Test Files 15 passed (15), Tests 127 passed (127)
```

No `pnpm run build`, no full suite. Squeal's affected verdict: see the final
report; the change selects about 1806 test files.

## Open

- `__pypackages__` (PEP 582) is dropped as the brief says. Squeal's pytest
  environment refuses PEP 582 projects already
  (`src/runners/pytest/environment/states.ts`), so no supported project keyed
  installed packages from it.
- The row changes what the store keys, so `docs/process.md` step 6c asks
  for the benchmark's paired run; this worker did not run it (the brief does
  not ask for it, and it runs only on boat.dev). The coordinator decides.

## Review 0.1.722 B1 repair (coordinator 0a5a977f)

Review `005-agent-adoption/reviews/0.1.722.md` proved B1: on startup,
`bootstrap.ts` restores previously assembled `test_files.closure.paths` via
`keys.setClosure(..., true)`, and `rekeyFiles` (`src/core/store/transfer-rekey.ts`)
reads `store.testFiles.get(file)?.closure.paths` directly, so artifacts already
persisted in `test_files` bypassed `effectiveObserved` and survived in
`closure`, `extraFiles` and `file_hashes`.

Repair:
- `src/core/scheduler/keying.ts` (`setClosure`): when `saved === true`, filter
  `runner.paths` through `!isObservedToolArtifact(path)` before keeping,
  glob lookup and closure assembly so `#release()` drops their `extraFiles`
  and `file_hashes` while keeping pytest `environment.files` intact.
- `src/core/store/transfer-rekey.ts` (`rekeyFiles`): filter `stored` through
  `!isObservedToolArtifact(p)` before `assembleClosure`.
- `test/scheduler/observed-tool-artifacts.test.ts`: added both B1 regressions
  (persisted `test_files` row restored via `setClosure(..., true)` with pytest
  `environment.files: [".venv/pyvenv.cfg"]`, and import rekeying over a
  contaminated local `test_files` row). Both failed before the fix and pass
  after on Node 26 and Node 22.19.
- `test/keys/validity/cases/listing/tool-artifacts.ts`: added an assemble case
  using `runtime.restored` (`setClosure(..., true)`). `test/keys/key-format.test.ts`
  passes (12/12) with `KEY_FORMAT_VERSION` unchanged at 21.
