# Wave 41: multi-runner & container setup accuracy from blind `saas-boilerplate` trial

Follow-up wave from the two-stage isolated `/squeal:setup` trial and independent live audit on `saas-boilerplate` (`~/projects/saas-boilerplate`, Nx + 15 Jest projects + 2 containerized Django/Celery pytest suites + ESLint 9 + Docker Compose; the human, 2026-12-04, task `3ea875a0`: "GO with the next wave and test on all three projects").

Three parallel workers with strictly disjoint file ownership. No worker edits `package.json`, `install.sh`, `dist/`, `plugins/*/dist/`, `plugins/codex/seed/**`, `plugins/codex/skills/setup/SKILL.md`, or `docs/board/**`.

---

## Row 005-152: Warm-up Jest counts, container readiness in setup plan, pytest/Jest seed cleanup, and scoped `showChanges`

**Owns:**
- `src/cli/pytest-seed.ts`
- `src/cli/jest-seed.ts`
- `src/cli/setup/jest.ts`
- `src/cli/setup/plan.ts`
- `src/cli/setup/runners.ts`
- `src/cli/setup/format.ts`
- `src/cli/setup/flow.ts`
- `test/cli/setup/pytest-seed.test.ts`
- `test/cli/setup/jest.test.ts`
- `test/cli/setup/plan.test.ts`
- `test/cli/setup/plan-runners.test.ts`
- `test/cli/setup/setup-flow.test.ts`

**Changes:**
1. **Deduplicate `exclude` in `src/cli/pytest-seed.ts`:**
   - When `setup.cfg`/`pyproject.toml` lists `__pypackages__` in `norecursedirs`, `defaultDiscoveryExcludes(include)` and `norecursedirs` both add `**/__pypackages__/**`. Deduplicate `exclude` (`[...new Set(...)]`) preserving order.
2. **Surface Jest test-file counts and include Jest in `warmupOf` (`jest-seed.ts`, `jest.ts`, `runners.ts`, `plan.ts`, `format.ts`):**
   - `seedJest` already calls `readJestProject` which returns `read.testPaths`.
   - Preserve `testFiles?: number` (count of `read.testPaths.length` when `read?.ok === true`) on `SeededJest` and `JestRunner` (and for declared `policy.jest` entries in `jestRunners`, read their `testPaths` using the same bounded read or reuse `readConfig` — wait: keep `writeJestSeed` writing ONLY `name`, `config`, `project`, `cwd`, NEVER `testFiles`!).
   - Also keep `testPaths` (or pass Jest file paths/counts into `warmupOf` in `runners.ts` and `testFileUniverse` in `plan.ts` if available; if `jest` has real `testPaths` from `readJestProject`, count them in `warmupOf` when `source !== "store"` so `Warm-up: runs all N test files` counts Vitest + `nodeTest` + `pytest` + `jest`, instead of dropping all Jest files!).
   - In `formatPlan` (`runnerLines`), when a `JestRunner` has `testFiles === 0`, note `(0 test files)` beside its name so both humans and `/squeal:setup` immediately see empty Jest configs like `infra-core` and `infra-shared` without guessing.
3. **Surface declared `containers` readiness in `SetupPlan` and `formatPlan` (`plan.ts`, `format.ts`):**
   - Read container consent from `~/.config/squeal/containers.json` via `src/core/runner-host/container/consent.ts` (`readContainersConsent`, `consentForRepository`, `containersConfigPath`) using `options.env` and `root` (pure file read; do NOT spawn Docker).
   - Add optional `readonly containers?: readonly PlanContainer[]` to `SetupPlan` where `PlanContainer` has `{ name, image, network?: string, consented: boolean }`.
   - In `formatPlan`, when `plan.containers` is non-empty, print a `Containers:` line right after `Lint:` (e.g., `Containers: backend (image saas/backend, not allowed in ~/.config/squeal/containers.json), workers (image saas/workers, allowed)`). Keep it informational (do not make unconsented containers alone fail `squeal setup --check`, because a committed `containers` declaration is opt-in per developer).
4. **Show installed configured lint tools cleanly in `formatPlan` (`format.ts`):**
   - In `lintLines`, when `lint.enabled` is true and at least one configured tool is installed (`installedConfigured.length > 0`), format the enabled state as `on for ${installedConfigured.join(", ")}` (and if some configured tools are not installed, they are already listed as `<tool> not installed` right after the semicolon — do NOT say `on for eslint, oxlint` when `oxlint` is not installed!). When NO configured tool is installed (e.g. unit fixtures without `node_modules`), keep `on for ${lint.configuredTools.join(", ") || "no tool"}`.
5. **Scope `showChanges` (`src/cli/setup/flow.ts`) to setup-managed paths only:**
   - `showChanges` currently runs `git diff --stat` and `git diff --name-only` across the whole repository, which sweeps in unrelated pre-existing dirty files (like `packages/internal/cli/tsconfig.tsbuildinfo` touched by `pnpm install` postinstall) under `Changes:` and `Commit these`.
   - Compute `managed = [...new Set([POLICY_FILE, ".claude/settings.json", ...files, ...plan.gates.map((g) => g.file)])]` and pass `["diff", "--stat", "--", ...managed]` and `["diff", "--name-only", "--", ...managed]` so `showChanges` only reports files setup itself manages.

**Tests & verification:**
- Add failing-first tests for all five changes in the owned `test/cli/setup/*.test.ts` files.
- Keep all existing tests in `test/cli/setup/` passing on Node 26 and Node 22.19 floor; run `pnpm run typecheck`, `pnpm run lint`, and Squeal wait on changed paths.

---

## Row 005-153: Honest lint/container display in `squeal checks` and unlisted-project guard on `unmatchedInputNotes`

**Owns:**
- `src/cli/checks.ts`
- `src/cli/checks-text.ts`
- `src/core/scheduler/notes.ts`
- `src/core/scheduler/bootstrap.ts`
- `src/core/scheduler/revision.ts`
- `test/cli/checks.test.ts`
- `test/scheduler/unmatched-notes.test.ts`

**Changes:**
1. **Honest lint tools & container readiness in `squeal checks` (`src/cli/checks.ts`, `src/cli/checks-text.ts`):**
   - In `checksCommand` (`src/cli/checks.ts`), detect which configured lint tools (`eslint`, `oxlint`) are installed in `root` (reusing `detectLint` from `./setup/lint.js` or a tiny lightweight install check — check `detectLint` does not require git tracked files for install detection, or pass `[]` for tracked when only `installed` is needed; keep `checksCommand` fast and read-only!).
   - Pass an optional `installedLint?: ReadonlySet<string>` (or options object) to `checksText`. When `installedLint` is provided AND at least one of the group's owned tools is installed, filter the displayed `Selects: lint with ...` list to the installed tools (and if any owned tools were omitted because they are not installed, append ` (${missing.join(", ")} not installed)` or show only installed tools — choose the clearest phrasing and document it in tests; when `installedLint` is omitted or empty, keep existing output so every existing test in `test/cli/checks.test.ts` without `node_modules` stays green!).
   - Also in `checksCommand`/`checksText`, when `Object.keys(policy.containers).length > 0`, read consent via `readContainersConsent` / `consentForRepository` (from `src/core/runner-host/container/consent.ts`) using `io.env ?? process.env` and `root`, and include a concise `Containers:` line in `squeal checks` naming any unconsented targets (e.g. `Containers: backend, workers not allowed in ~/.config/squeal/containers.json (run in containers once allowed and local images exist).`) so `squeal checks` never looks silently ready while containerized runners are blocked!
2. **Stop misleading `inputs key ... matches no test file; write "**/<glob>"` notes for unlisted projects (`src/core/scheduler/notes.ts`, `bootstrap.ts`, `revision.ts`):**
   - Today `unmatchedInputNotes(unmatched, testFiles)` skips `testGlobs` only when `testFiles === 0`. In a multi-runner repo (e.g. Jest listed 202 files, while `pytest` project `backend` at `cwd: "packages/backend"` has 0 listed files because its container is unconsented or its venv is missing), `keys.unmatchedInputs(testFiles)` flags `"packages/backend/**"` as matching no test file and tells the user to write `"**/packages/backend/**"`, which is wrong and misleading.
   - Determine which configured non-Vitest projects (`policy.pytest`, `policy.nodeTest`, `policy.jest` with a non-empty `cwd` or config dir) currently have **zero** listed test files in `ledger.files` (comparing `file.ref.runner` + `file.ref.project` or checking if any listed test file lies under that project's `cwd`).
   - Pass the unlisted project cwds (or a predicate/set of unlisted project cwds) to `unmatchedInputNotes` (as an optional 3rd parameter with default `[]` so existing callers/tests stay backward compatible). When an unmatched `testGlob` starts with an unlisted project's `cwd/` (or equals `cwd` / `${cwd}/**`), suppress the misleading `"write **/<glob>"` note! Keep reporting genuinely dead globs (like `math.test.ts` or `packages/nonexistent/**`) as before.

**Tests & verification:**
- Add failing-first tests in `test/cli/checks.test.ts` (partial linter install, container unconsented/consented notice, all existing tests unchanged) and `test/scheduler/unmatched-notes.test.ts` (unlisted project cwd suppresses misleading key note while genuinely dead keys still report).
- Verify `test/keys/key-format.test.ts` stays green (do NOT change key format!), plus `pnpm run typecheck`, `pnpm run lint`, and Node 22.19 floor on the touched tests.

---

## Row 005-154: Document container mounts & runner keying in `policy.md` and upgrade `setup/SKILL.md` for multi-runner/container verification

**Owns:**
- `plugins/claude-code/skills/squeal/references/policy.md`
- `plugins/antigravity/skills/squeal/references/policy.md`
- `plugins/codex-runtime/skills/squeal/references/policy.md`
- `plugins/pi/skills/squeal/references/policy.md`
- `plugins/claude-code/skills/setup/SKILL.md`
- `plugins/antigravity/skills/setup/SKILL.md`
- `plugins/codex-runtime/skills/setup/SKILL.md`
- `test/harness/setup-skill.test.ts`

**Do NOT touch:**
- `plugins/codex/seed/**` (frozen seed)
- `plugins/codex/skills/setup/SKILL.md` (fixed Codex bridge; keep `setup/SKILL.md` frontmatter `description:` byte-identical!)

**Changes:**
1. **`policy.md` (keep all 4 runtime mirrors byte-identical):**
   - Read `src/core/runner-host/container/manager.ts`, `src/core/runner-host/container/runner.ts`, `src/core/runner-host/container/consent.ts`, and `src/cli/checks-text.ts` to verify every claim from source.
   - Under `containers`: document clearly that Squeal bind-mounts the worktree root at **its own host path** (plus the bundle read-only and a cache/log dir); `workdir` sets `docker run --workdir` (typically the image's own `WORKDIR`), while Squeal runs each project's tests in `<worktreeRoot>/<cwd>`. Note that `{composeProject}` is expanded in `network` (not `image`), that Squeal never builds or pulls images, and that targets run only after user opt-in in `~/.config/squeal/containers.json`.
   - Under `observe.runtimeInputs` (and/or `pytest`/`jest`): clarify that runtime observation tracks Node processes (Vitest, node:test, Jest workers) and does not observe Python/pytest processes or Vitest/Jest config-load files; declare pytest config/env files (`setup.cfg`, `.test.env`) and shared Jest presets/Babel configs in `inputs` when edits to them should re-run tests. Also note `nodeTest[].prepare` exists for `nodeTest`, whereas `pytest` and `jest` have no `prepare` hook (DB/build bootstraps stay documented as prerequisites).
   - Under `coverage.enabled`: note that turning `coverage.enabled` (or `complexity.enabled`) off makes `squeal code --base` ignore stored results and re-run every selected test file on the current machine, and clarify that V8 coverage runs on Vitest and `node:test` (not pytest/Jest).
2. **`setup/SKILL.md` (keep all 3 runtime mirrors byte-identical, exact frontmatter `description:`, and total length strictly < 5,000 characters):**
   - **Step 1 (Inspect):** include checking Dockerfiles and Compose files (`docker compose config --images` for exact image names, `WORKDIR`, `COPY` build inputs for `dockerfileInputs`, `depends_on` services for `dependencyServices`, and DB/service bootstrap scripts), plus non-Squeal CI gates (type-check, stylelint, ruff/black, migrations, build).
   - **Step 2 (Ask):** include pytest/Jest/containerized suites (pruning empty 0-file Jest configs, container opt-in in `~/.config/squeal/containers.json` and pre-built images, and noting DB/build bootstraps). When editing `CLAUDE.md`/`AGENTS.md`, explicitly instruct to **preserve every check Squeal does not run** (type-check, stylelint, ruff/black, migrations, build) as manual/CI verification commands and qualify any containerized/unconsented suite honestly.
   - **Step 4 (Verify):**
     - Specify `git ls-files -- ':(glob)<pattern>'` (for `**/` zero-directory semantics) across all authored globs (`inputs`, `coverage.exclude`, `complexity.exclude`, `lint.include`, `checks`, `requires.commands`, `remote.*`).
     - Add a **brief live smoke verification** step: start the daemon (`squeal start`), check `squeal status`, and run 1 representative test file per configured runner/project (plus `squeal lint` or `squeal run <group> --wait 60000` if configured), reporting any unconsented containers, missing images, or pre-existing runner/lint errors honestly instead of claiming clean from static `--check` alone; stop the daemon (`squeal stop`) if you started it only for verification.
3. **Update `test/harness/setup-skill.test.ts`:**
   - Pin the new `policy.md` container-mount / `coverage.enabled` quality-gate / observation facts and the new `setup/SKILL.md` live smoke verification, `:(glob)` check, and non-Squeal gate preservation rules (plus < 5,000 chars and mirror parity).

**Tests & verification:**
- Run `pnpm run typecheck`, `pnpm run lint`, and `pnpm exec vitest run test/harness/setup-skill.test.ts test/harness/skill-pools.test.ts test/harness/codex/packaging/skill-description.test.ts test/harness/antigravity/plugin-schema.test.ts test/version-sensitive.test.ts`.
