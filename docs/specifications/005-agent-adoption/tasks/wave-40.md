# Wave 40: greenfield `/squeal:setup` trial gaps

Follow-up wave from isolated greenfield `/squeal:setup` trials on history-free snapshots of `squeal` and `squawk` (`/home/agent/projects/cezar`) with `squeal.config.json` removed (the human, 2026-12-04, task `3ea875a0`: "Yes, fix those gaps and run another test").

Two parallel workers with disjoint file ownership. Neither worker edits `package.json`, `install.sh`, `dist/`, `plugins/*/dist/`, `plugins/codex/seed/**`, `plugins/codex/skills/setup/SKILL.md`, or `docs/board/**`.

---

## Row 005-150: CLI setup plan/format/candidates accuracy for agent-authored setup

**Owns:**
- `src/cli/setup/plan.ts`
- `src/cli/setup/runners.ts`
- `src/cli/setup/format.ts`
- `src/cli/setup/candidates.ts`
- `test/cli/setup/plan.test.ts`
- `test/cli/setup/plan-runners.test.ts`
- `test/cli/setup/candidates.test.ts`

**Changes:**
1. **`nodeTest` `argv` and `exclude` in `--plan --json` (`plan.ts`, `runners.ts`):**
   - `PlanNodeTestProject` currently picks `"name" | "cwd" | "include" | "exclude"`, dropping `argv`, and `readRunners` drops both `argv` and `exclude` when mapping `Runners["nodeTest"]`.
   - Extend `PlanNodeTestProject` to include `"argv"` (`Pick<NodeTestProject, "name" | "cwd" | "include" | "exclude" | "argv">`) and extend `Runners["nodeTest"][number]` in `plan.ts` with optional `readonly argv?: readonly string[]` and `readonly exclude?: readonly string[]`.
   - In `readRunners`, include `argv: p.argv` when `p.argv.length > 0`, and `exclude: p.exclude` when `p.exclude !== undefined && p.exclude.length > 0`. Leave them omitted when empty so existing plan JSON expectations with empty `argv`/`exclude` remain unchanged.
   - Verify seeded `nodeTest` entries (from `seedNodeTest`) and configured `nodeTest` entries (from `policy.nodeTest`) both preserve their `argv` and `exclude` in `squeal setup --plan --json`.
2. **Surface `(no config)` for installed linters without config files (`format.ts`):**
   - In `lintLines(lint)` (`src/cli/setup/format.ts`): when `d.installed` is `true` and `d.configFiles.length === 0`, format the tool as `` `${d.tool} installed (no config)` `` instead of `` `${d.tool} installed` ``. Keep `${d.tool} not installed` when not installed with no configs, and keep `${d.tool} installed, config ...` / `${d.tool} not installed, config ...` when `configFiles.length > 0`.
3. **Skip fixture and documentation manifests in `unresolvedScripts` (`candidates.ts`):**
   - In `slowCandidates` (`src/cli/setup/candidates.ts`), skip manifests in `facts.manifests` whose `manifest.dir` contains a fixture or docs path segment (`fixture`, `fixtures`, `__fixtures__`, `docs` — same directory-segment rule used in `lint.ts`, `pytest-seed.ts`, and `jest-seed.ts`). Check segments of `manifest.dir.split("/")` so `""` (root) and ordinary workspace directories like `packages/web` are never skipped, while `docs/specifications/.../fixture` and `test/fixtures/...` are skipped.

**Tests & verification:**
- Add failing-first tests covering:
  - Seeded and configured `nodeTest` entries carrying non-empty `argv` (e.g. `["--import", "tsx"]`) and `exclude` in `plan.runners.nodeTest` (while empty `argv`/`exclude` stay omitted).
  - `formatPlan` printing `eslint installed (no config)` when `installed: true` and `configFiles: []`, while keeping `oxlint installed, config .oxlintrc.json` and `eslint not installed` unchanged.
  - `slowCandidates` omitting `docs/.../fixture/package.json` and `test/fixtures/.../package.json` `test:package` scripts from `unresolvedScripts`, while keeping real root/workspace unresolved scripts like `.:test:e2e = sh .ai/scripts/e2e.sh`.
- Run `pnpm run typecheck`, `pnpm run lint`, Squeal wait on changed paths, and explicit `vitest run` on the touched `test/cli/setup/` files on both Node 26 and Node 22.19 floor.

---

## Row 005-151: Complete `policy.md` config reference & fix greenfield `SKILL.md` setup friction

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
- `plugins/codex/skills/setup/SKILL.md` (fixed Codex plugin bridge; keep the exact `description:` frontmatter in `setup/SKILL.md` unchanged so `test/harness/codex/packaging/skill-description.test.ts` passes!)

**Changes:**
1. **Complete `policy.md` against `src/core/types/policy.ts` (`DEFAULT_POLICY`) and keep all 4 runtime mirrors byte-identical:**
   - Read `src/core/types/policy.ts`, `src/core/types/policy-jest.ts`, `src/core/types/policy-containers.ts`, and `src/core/types/check-groups.ts` so every key, type, and default is 100% accurate from source.
   - Add concise, accurate rows/sections in `policy.md` for every missing config key:
     - **`lint`** (`lint.enabled` default `false`, `lint.tools` default `["eslint", "oxlint"]`, `lint.include` default `["**"]`, `lint.exclude` default `[]`, `lint.blocking` default `false`).
     - **`shared`** (`shared.ref` default `null`, `shared.lookAgain.everySeconds` default `30`, `shared.lookAgain.forSeconds` default `600`).
     - **`jest`** (`jest` default `[]`: `name`, `config`, `project`, `cwd`, `include`, `exclude`, `args`, `env`, `slow`, `batchSize`, `warmMemoryLimitMb`, `container`).
     - **`containers`** (`containers` default `{}`: `image`, `network`, `workdir`, `keyMode`, `dockerfileInputs`, `dependencyServices`, `env`) plus brief mention of `container` on `nodeTest`/`pytest` entries and `pytest[].slots` (`toxParallelEnv`, `max`).
     - Small missing rows in the Policy keys table: `testCommand.denyWhenCurrent` (`false`), `slow.rank` (`"tokens"`), `daemon.unusedExitMinutes` (`30`), `node` (`"project"`).
   - Keep `plugins/{claude-code,antigravity,codex-runtime,pi}/skills/squeal/references/policy.md` byte-identical (verified by `test/harness/skill-pools.test.ts`).
2. **Fix greenfield friction in `setup/SKILL.md` and keep all 3 runtime mirrors (`claude-code`, `antigravity`, `codex-runtime`) byte-identical:**
   - Keep the exact frontmatter `description:` unchanged (must match `plugins/codex/skills/setup/SKILL.md`).
   - Keep `SKILL.md` concise and well under 5,000 characters.
   - **Step 1 (Inspect):** alongside repo configs, helpers, and CI workflows, mention checking remote/CI clues (`remote.setup`, `requires.commands`, `shared.ref`).
   - **Step 2 (Ask):** replace the text-only `not run:` / `run twice:` wording with clear guidance that names the `--plan --json` gap fields (`runners.vitestBelowRoot`, `runners.nodeTestLeftOut`, `runners.pytestOverlaps`, `runners.jestNotes`) or text `--plan`'s `not run:` / `run twice:` lines, each with its fix.
   - **Step 3 (Apply):** say *"creating or replacing `squeal.config.json`"* (since `--harness none --block none --slow none` writes no file).
   - **Step 4 (Verify):**
     - Note explicitly that on a brand-new untracked `squeal.config.json` (when you do not commit or stage), `squeal setup --check` exits `1` solely for `squeal.config.json is not tracked by git` — verify `config.problems` is empty and no other `Outdated:` item remains.
     - Note that without a daemon/store, `--check` and `squeal checks` do not check target glob counts for `inputs` or `coverage.exclude`, so verify any authored globs match tracked files.
     - Ask to show `git status --short` alongside `git diff --stat` and each edited instruction file's diff (since `git diff --stat` is empty when only an untracked `squeal.config.json` is added).
3. **Update `test/harness/setup-skill.test.ts`:**
   - Pin the key new invariants (e.g., `policy.md` documents `lint.enabled`, `lint.tools`, `lint.include`, `shared.ref`, `jest`, `containers`; `setup/SKILL.md` mirrors match, stay under 5,000 chars, mention `git status --short`, and explain greenfield untracked `--check` behavior).

**Tests & verification:**
- Run `pnpm run typecheck`, `pnpm run lint`, and `pnpm exec vitest run test/harness/setup-skill.test.ts test/harness/skill-pools.test.ts test/harness/codex/packaging/skill-description.test.ts test/harness/antigravity/plugin-schema.test.ts`.
