# Wave 42: blocked container file visibility & deeper container/lint setup discovery

Source: blind two-stage `/squeal:setup` audit on `~/projects/saas-boilerplate` (`0.1.747`, task `3ea875a0`, independent verifier `61ebb08f` `report.md`, approved by the human 2026-12-04: "Release this and then work on the two remaining items").

Two disjoint rows (`005-156`, `005-157`). Workers edit only their owned files and never edit `package.json`, `install.sh`, `plugins/*/dist`, or `docs/board/*`.

## Row 005-156: account for blocked container test files in warm-up, `checks`, `status <path>`, `retry <path>`, and `run <group> <path>`

### Problem (live-proved in `report.md` finding 6)
Spec 027 D4.2 intentionally keeps unconsented container targets from starting Docker or listing files inside `createContainerGuardRunner` (`testFiles: async () => []`). Keep that Spec 027 D4.2 invariant strictly intact: never spawn Docker or run container processes without consent.

However, when a worktree has configured container-backed `pytest` or `nodeTest` projects whose container target is blocked (unconsented or not yet listed):
1. `squeal status <path>` / `squeal status --wait <ms> <path>` on one of those files (e.g. `packages/workers/content/tests/test_sync.py`) reports `"Squeal does not run <path>, which is not a test file any runner here lists"` — hiding that a configured container project matches it.
2. `squeal retry <path>` says `"is not a test file Squeal has keyed in this worktree"`.
3. `squeal run <group> <path> --wait 60000` exits 3 with only `"select no test file of any group"`.
4. Once a daemon runs (`facts.testFiles.source === "store"`), `squeal setup --plan` / `--check` warm-up reports only the daemon's listed files (e.g. 203 JS files) and silently drops the 56 configured containerized pytest files from its warm-up summary.
5. `squeal checks` prints `Test files now: 203` for the `tests` check without noting that unlisted container projects are excluded from that count.

### Required changes
1. **Shared read-only helper** (`src/cli/container-blocked.ts`):
   - File reads only (reads policy + `containers.json` via `consentFor` / `containerConsentPath`, never starts Docker).
   - `blockedContainerForPath(root, rel, policy, env)`: checks configured `pytest` and `nodeTest` projects that declare `container`. When `rel` matches a project's `include` minus `exclude` relative to its `cwd` (using the exact same `posix.relative` + `createInputMatcher` rules as `retry-unlisted.ts`):
     - Reads `consentFor(root, project.container, env)` and `containerConsentPath(env)` (shortening `$HOME/` to `~/` as setup does, or keeping the path cleanly).
     - Returns `{ runner: "pytest" | "node-test", project: string, target: string, allowed: boolean, settingsPath: string }`.
   - `blockedContainerNote(info, command = "squeal")`:
     - When `!info.allowed`: `belongs to ${runnerName} project "${info.project}" in container target "${info.target}" (not allowed in ${info.settingsPath}); its files stay unknown until \`${command} setup\` allows it and its image exists locally`
     - When `info.allowed`: `belongs to ${runnerName} project "${info.project}" in container target "${info.target}", whose test files are not listed yet (check \`${command} status\` or \`${command} checks\`)`
2. **Named status & JSON (`src/cli/named-selection.ts`, `src/cli/named-path-lines.ts`, `src/cli/wait/snapshot.ts`, `src/cli/wait/named.ts`):**
   - Add optional additive `readonly container?: BlockedContainer` on `NamedPath` (absent for every non-container path, so existing JSON and text outputs are unchanged).
   - Thread optional `env: NodeJS.ProcessEnv = process.env` into `selectNamedFiles` (from `snapshot.ts` and `named.ts` where `io.env` is available).
   - When `kind === "not-run"` and `rel !== null`, attach `container` from `blockedContainerForPath(root, rel, policy, env)` if present.
   - In `namedPathLines` and `pathsText` (`src/cli/named-path-lines.ts`), when `p.container !== undefined`, print `Squeal does not run ${p.path}: ${blockedContainerNote(p.container, command)}` (and in `namedPathLines` when it also has readers: `Not run by Squeal: ${p.path} ${blockedContainerNote(p.container, command)}; ${readers}, whose verdict is not its own`) instead of the generic `"not a test file any runner here lists"` wording. Pass `command` into `pathsText` where available (default `"squeal"`).
3. **Retry (`src/cli/retry-unlisted.ts`, `src/cli/retry.ts`):**
   - Thread optional `env` on `NotKeyedPath` (from `retry.ts`'s `io.env`).
   - In `notKeyed`, when `why?.kind === "other"` and `rel !== null` matches `blockedContainerForPath`, return `Not retried: ${shown} ${blockedContainerNote(info)}.` instead of `"is not a test file Squeal has keyed in this worktree."`.
4. **Narrow run (`src/cli/run-group-narrow.ts`):**
   - When `narrow.unmatched.length > 0`, inspect `readPolicy(root)` (using `io.env ?? process.env`, file reads only) for any unmatched path that matches `blockedContainerForPath`.
   - Keep `narrowText` clean: for genuinely unmatched paths keep the existing `"selects no test file of any group."` line, and for blocked container paths emit a clear line naming each path's container project, target, and consent/listing reason (never falsely saying it matches no runner/group when a configured container project matches it).
5. **Setup plan warm-up (`src/cli/setup/plan.ts`, `src/cli/setup/runners.ts`, `src/cli/setup/format.ts`):**
   - In `warmupOf` when `facts.testFiles.source === "store"`, check configured `projects` (`nodeTest` and `pytest`) that declare `container`. Count distinct tracked files matched by those projects that are NOT in `facts.testFiles.paths` (preserving `testFiles` as the daemon's listed run count), and collect their sorted container target names.
   - Add optional additive fields on `Warmup` (omitted when 0): `readonly unlistedContainerFiles?: number` and `readonly unlistedContainers?: readonly string[]`.
   - In `format.ts` `warmupLine`, when `warmup.unlistedContainerFiles` > 0, append `; plus ${plural(warmup.unlistedContainerFiles, "test file")} in unlisted container ${targets.length === 1 ? "target" : "targets"} (${targets.join(", ")})`.
6. **`squeal checks` (`src/cli/checks.ts`, `src/cli/checks-text.ts`):**
   - Keep `checks.ts` synchronous (no `git ls-files` subprocess).
   - Add `readonly unlistedProjects?: readonly string[]` (project names whose `container` is in `notAllowed`, or when store is present, projects with `container` that have 0 listed files in the store's `testFileKeys`) to `ContainerReadiness` / `MachineFacts`.
   - On any test group block that would own those unlisted container projects (e.g. `tests`, or a group explicitly selecting that runner/project) when `store !== null`, annotate `Test files now: <N> (excluding unlisted container projects: <names>)` when non-empty, while keeping `Test files now: <N>` unchanged whenever no container project is unlisted.

### Owned files (`005-156`)
- `src/cli/container-blocked.ts` (new)
- `src/cli/named-selection.ts`
- `src/cli/named-path-lines.ts`
- `src/cli/wait/snapshot.ts`
- `src/cli/wait/named.ts`
- `src/cli/retry-unlisted.ts`
- `src/cli/retry.ts`
- `src/cli/run-group-narrow.ts`
- `src/cli/checks.ts`
- `src/cli/checks-text.ts`
- `src/cli/setup/plan.ts`
- `src/cli/setup/runners.ts`
- `src/cli/setup/format.ts`
- `test/cli/checks.test.ts`
- `test/cli/setup/plan.test.ts`
- `test/cli/container-blocked.test.ts` (new; do not trigger `test/version-sensitive.test.ts` — avoid raw `node --test` / `process.version` patterns or verify `test/version-sensitive.test.ts` passes!)

### Done when (`005-156`)
- All existing CLI/setup/checks tests stay green.
- New discriminating tests cover:
  - `selectNamedFiles` + `namedPathLines` + `pathsText` for unconsented and consented-but-unlisted container pytest & nodeTest files (and non-container files still get the original `"not a test file any runner here lists"` wording).
  - `notKeyed` for blocked container file vs ordinary non-test file.
  - `narrowText` / `narrowAnswer` for blocked container paths vs ordinary unmatched paths.
  - `warmupOf` + `formatPlan` with `source: "store"` when container projects have unlisted tracked files (`unlistedContainerFiles` + `unlistedContainers` populated and printed, omitted when 0).
  - `squeal checks` annotating `Test files now:` when unlisted container projects exist, and unchanged otherwise.
- `pnpm run typecheck`, `pnpm run lint`, `test/version-sensitive.test.ts`, `test/keys/key-format.test.ts`, and all touched tests pass on both Node 26 and Node 22.19 floor.

---

## Row 005-157: deepen container, service, build, and lint-boundary discovery in `setup/SKILL.md`

### Problem (live-proved in `report.md` findings 1–5)
In the blind `saas-boilerplate` trial on `0.1.747`, the setup agent produced a schema-valid config and caught most pieces, but missed 5 deep repository prerequisites:
1. `packages/workers/scripts/runtime/run_tests.sh` runs `python setup.py create_db` before pytest (one-time DB bootstrap omitted from instructions).
2. `docker-compose.yml` lists `stripemock` alongside `db` and `redis` (`depends_on`), and `packages/backend/project.json` runs `build-email-renderer` before `docker compose build backend`. Squeal uses `docker run`, so Compose's `depends_on` does not auto-start mock/service containers.
3. Bare `docker compose config --images` failed when `.env` was absent and `.env.test` provided `PROJECT_NAME` (`docker compose --env-file .env.test config --images`).
4. `dockerfileInputs` listed only `Dockerfile` + Python lockfiles even though the Dockerfiles `COPY` broader build context / workspace sources; broad `COPY`s should either list affected build inputs or use `keyMode: "image-id"`.
5. `packages/webapp/package.json` `lint` runs both JS lint and `lint:css` (Stylelint), so Squeal's ESLint does not replace the full Nx/CI lint target.

### Required changes
1. Update `plugins/claude-code/skills/setup/SKILL.md` (and mirror byte-identically to `plugins/antigravity/skills/setup/SKILL.md` and `plugins/codex-runtime/skills/setup/SKILL.md`):
   - **Keep exact frontmatter `name:` and `description:` UNCHANGED** (Codex bridge packaging test pins it).
   - **Stay strictly under 5,000 characters** (`body.length < 5_000`; tighten wording cleanly where needed without dropping any existing pinned requirement in `test/harness/setup-skill.test.ts`).
   - In Step 1 (`Inspect.`), instruct the agent to also inspect:
     - `project.json` / test wrapper scripts (e.g. `run_tests.sh`) for pre-test DB bootstraps and pre-build image prerequisites;
     - `.env*` / CI setup for Compose env files (`docker compose --env-file … config --images`) and ALL `depends_on` services (including mocks like Stripe mock, not just DB/Redis — Squeal uses `docker run`, so Compose does not auto-start them);
     - broad `COPY` inputs in Dockerfiles (list them in `dockerfileInputs` or use `keyMode: "image-id"` when `COPY` pulls the whole build context);
     - lint scripts alongside linter configs (check whether package/CI lint runs extra tools like `lint:css`/Stylelint beyond `eslint`/`oxlint`, and never claim Squeal's lint replaces them).
   - In Step 2 (`Ask` / instruction files), make sure container setup instructions name any required env-file, all `depends_on` services (including mocks), pre-build steps, and one-time DB bootstraps.
2. Update `test/harness/setup-skill.test.ts` to pin the new Wave 42 guidance (`--env-file`, `image-id`, mocks / `depends_on`, test wrapper scripts / `project.json`, extra lint tools / `lint:css`) while keeping all existing assertions and `< 5_000` char budget passing.
3. Never edit frozen `plugins/codex/seed/**` or fixed `plugins/codex/skills/setup/SKILL.md`.

### Owned files (`005-157`)
- `plugins/claude-code/skills/setup/SKILL.md`
- `plugins/antigravity/skills/setup/SKILL.md`
- `plugins/codex-runtime/skills/setup/SKILL.md`
- `test/harness/setup-skill.test.ts`

### Done when (`005-157`)
- All 3 `setup/SKILL.md` mirrors are byte-identical, keep the exact frontmatter `description:`, and are `< 5,000` characters.
- `pnpm run typecheck`, `pnpm run lint`, and `test/harness/setup-skill.test.ts`, `test/harness/codex/packaging/skill-description.test.ts`, `test/harness/antigravity/plugin-schema.test.ts` pass on Node 26 and Node 22.19 floor.
