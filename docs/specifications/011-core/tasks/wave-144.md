# 011 wave 144: observed runtime inputs drop tool-cache and virtualenv artifacts (row 011-484)

Approved by the human, 2026-12-01 (task `0a5a977f`). Observed in a mixed TypeScript/Python repository: Vitest tests that walk/copy Python subtrees recorded over 21,000 pre-existing git-ignored `.venv/`, `.ruff_cache/`, and `__pycache__/` files and directory listings into `observed.*` and `extraFiles` (because `scratchOf` only drops directories the run itself wrote and `isProjectFile` excludes only `node_modules`), causing 12 spurious revisions in one session whenever `uv`, `ruff`, or `pytest` ran. Coordinator: `0a5a977f`.

## Row 011-484: observed runtime inputs drop tool-cache and virtualenv artifacts

Use `/worker`. Shape: slice.

**Outcome:** One pure predicate `isObservedToolArtifact(path)` drops Python virtualenv and tool-cache artifacts (files and directory listings) from observed runtime inputs on both write (`inputsOfReads`) and read (`effectiveObserved`, `transfer-rekey`), so they never enter closures or `extraFiles` and existing bloated stores shed them on next startup.

**Read first:** `src/core/keys/observed.ts`, `src/core/keys/closure.ts` (`isNodeModules`, `isClosurePath`), `src/core/scheduler/observed.ts` (`inputsOfReads`, `scratchOf`, `observedGrowth`), `src/core/scheduler/keying.ts` (`effectiveObserved`, `#release`), `src/core/scheduler/proven-observed.ts`, `src/core/store/transfer-rekey.ts`, `src/core/keys/key-format.ts`, `test/keys/key-format.test.ts`, `test/keys/validity/cases/listing/recursive.ts`, `test/keys/validity/cases/index.ts`, `test/scheduler/observed-inputs.test.ts`.

**Contract:**

1. **Single predicate (`src/core/keys/observed.ts`):**
   - Export `isObservedToolArtifact(path: RelativePath): boolean`.
   - Normalize a listing path first (`const target = listedDirectory(path) ?? path`). If `target === ""`, return `false`.
   - Split `target` on `/`. Return `true` when:
     - any segment is one of: `__pycache__`, `.pytest_cache`, `.ruff_cache`, `.mypy_cache`, `.tox`, `.nox`, `.hypothesis`, `__pypackages__`, OR starts with `.venv` (matching `.venv`, `.venv312`, `.venv-dev`, as `src/runners/pytest/graph/resolver.ts:94` does); OR
     - the last segment ends with `.pyc` or `.pyo`.
   - Leave normal files (e.g. `.env`, `ignored/build.txt`, `.ai/qa/test-env.json`, `venv_helper.py`, `src/venv/config.ts` — note bare `venv` is NOT matched to avoid false positives on source directories) unaffected.
2. **Write side (`src/core/scheduler/observed.ts`):**
   - In `inputsOfReads`, filter out `isObservedToolArtifact(path)` alongside `scratch(target)` so tool-cache and virtualenv files and directory listings are never returned as observed inputs, never hashed by `keys.track`, and never written to `observed.*`.
   - Also filter `observed.direct` / `observed.modules`? They are already filtered to `kept = new Set([...closure, ...add])`, so dropping from `inputsOfReads` covers them automatically.
3. **Read side (`src/core/scheduler/keying.ts` and `src/core/store/transfer-rekey.ts`):**
   - In `WorktreeKeys.effectiveObserved`, filter out `!isObservedToolArtifact(path)` alongside `isClosurePath` (so existing stores with bloated `observed.*` rows immediately shed those paths from closures, `provenObserved`, and via `#release()` from `file_hashes` and `extraFiles`).
   - In `src/core/store/transfer-rekey.ts`, filter `(observed.observed ?? []).filter((p) => isClosurePath(p) && !isObservedToolArtifact(p))` so CI transfer rekeying agrees.
   - Note: pytest's `environment.files` (`.venv/pyvenv.cfg`, etc.) does NOT pass through `observed.*` or `effectiveObserved` and must stay untouched.
4. **Key-format alarm (`test/keys/key-format.test.ts` and `src/core/keys/key-format.ts`):**
   - Add a `kind: "assemble"` validity case in `test/keys/validity/cases/listing/tool-artifacts.ts` and export/register it in `test/keys/validity/cases/index.ts`:
     - Fresh observed reads containing `.venv/bin/python`, `pkg/__pycache__/mod.cpython-314.pyc`, `pkg/.ruff_cache/`, `pkg/.ruff_cache/CACHEDIR.TAG`, `.pytest_cache/v/cache/nodeids`, `pkg/a.pyc`, AND a real git-ignored input `ignored/data.txt` (plus a stored `elsewhere` observed set containing `.venv/...` and `.ruff_cache/...` read back).
     - Verify every new line in `observed.ts`, `scheduler/observed.ts`, `keying.ts`, and `transfer-rekey.ts` is covered by the validity cases.
   - Run `timeout 600 pnpm exec vitest run test/keys/key-format.test.ts`. Because the new case's outputs differ from the last release (`KEY_FORMAT_VERSION = 21` kept those paths in closures, while the candidate drops them), bump `KEY_FORMAT_VERSION` in `src/core/keys/key-format.ts` to `22` (if the alarm requires the raise) and confirm `test/keys/key-format.test.ts` passes cleanly! Also check if any other test pins `KEY_FORMAT_VERSION = 21` and update only if needed.
5. **Tests first, then implementation:**
   - Add `test/scheduler/observed-tool-artifacts.test.ts` testing:
     - `isObservedToolArtifact` across all covered segments, `.venv*`, `.pyc`/`.pyo`, directory listings (`pkg/.ruff_cache/`), and negative cases (`.env`, `ignored/build.txt`, `src/venv/a.py`, `src/mypy_helper.py`, `./`);
     - `inputsOfReads` drops pre-existing git-ignored `.venv`, `__pycache__`, `.ruff_cache`, `.pytest_cache`, `.mypy_cache`, `.pyc` files and directory listings even when not under `written`, while keeping `ignored/build.txt` and `.env`;
     - `WorktreeKeys`: an existing store whose `observed.*` already contains `.venv/...` and `.ruff_cache/...` drops them from `effectiveObserved`, closures, `extraFiles`, and `file_hashes` on bootstrap/release.

**Owns:** `src/core/keys/observed.ts`, `src/core/scheduler/observed.ts`, `src/core/scheduler/keying.ts`, `src/core/store/transfer-rekey.ts`, `src/core/keys/key-format.ts` (if bumped), `test/scheduler/observed-tool-artifacts.test.ts`, `test/keys/validity/cases/listing/tool-artifacts.ts`, `test/keys/validity/cases/index.ts`, `docs/specifications/011-core/tasks/011-484/notes.md`.
**Leave alone:** `src/core/delivery/`, `src/runners/pytest/environment/`, `docs/board/`, `plugins/*/dist/`.

**Rules:** Run `pnpm install --frozen-lockfile` first. No `pnpm run build`. No full suite. Run `timeout 600 pnpm exec vitest run test/scheduler/observed-tool-artifacts.test.ts test/scheduler/observed-inputs.test.ts test/keys/observed.test.ts test/keys/closure.test.ts test/keys/key-format.test.ts`, plus `pnpm run lint` and `pnpm run typecheck`. Never write private repository names or absolute home paths. Commit clean steps.

**Done when:** All contract points and tests (including `test/keys/key-format.test.ts`) pass; `pnpm run lint` and `pnpm run typecheck` clean; `tasks/011-484/notes.md` records commands, results, and whether `KEY_FORMAT_VERSION` moved.

---

## Review brief (011-484)

Use `/reviewer`. Review the `011-484` commits on the candidate. Verify:
1. One pure predicate `isObservedToolArtifact` covers both write (`inputsOfReads`) and read (`effectiveObserved`, `transfer-rekey`), including trailing-slash directory listings.
2. Pre-existing `.venv*`, `__pypackages__`, `__pycache__`, `.pytest_cache`, `.ruff_cache`, `.mypy_cache`, `.tox`, `.nox`, `.hypothesis`, `*.pyc`, `*.pyo` are dropped while normal git-ignored inputs (`.env`, `ignored/build.txt`) and pytest's `environment.files` stay intact.
3. Existing stores holding bloated `observed.*` entries shed them from closures and `extraFiles` on next bootstrap/release.
4. `test/keys/key-format.test.ts` passes with the new validity case covering every changed validity-path line and `KEY_FORMAT_VERSION` moved iff outputs differ.
