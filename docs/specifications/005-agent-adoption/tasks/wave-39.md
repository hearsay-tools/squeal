# Wave 39: hybrid setup foundation and agent-authored setup skill

Spec: `docs/specifications/005-agent-adoption/spec.md` (D3 as amended 2026-12-04), `status.md`.
Wave 39a runs `005-144`, `005-145`, `005-146` and `005-148` in parallel on disjoint files. Wave 39b runs `005-147` after 39a integrates so it wires directly against the landed `repo.ts`, `lint.ts` and `candidates.ts` types. Never run `pnpm run build` in a worker worktree; coordinator rebuilds plugin bundles once at integration.

---

## Row 005-144 — Minimal `squeal.config.json` on `init` and empty-array `inputs` upgrade

**Shape:** slice. Use `/worker`.
**Outcome:** `squeal init` writes a minimal `squeal.config.json` (only non-default keys: `{}` or `{ "nodeTest": [...] }`), and `squeal setup --input` upgrades an empty array `"inputs": []` to a map instead of refusing.
**Spec:** 005 D3 (2026-12-04 amendment).
**Starting seam:** Add `src/cli/init-config.ts` exporting `minimalInitConfig(projects: readonly SeededProject[]): Record<string, unknown>` (`projects.length === 0 ? {} : { nodeTest: projects }`) and `INIT_CONFIG_WRITTEN = "wrote squeal.config.json"`; call it from `src/cli/init.ts`, `src/cli/codex/init.ts`, and `src/cli/antigravity/init.ts` in place of `{ ...DEFAULT_POLICY, nodeTest: seed.projects }`. In `src/cli/setup/apply.ts` (`checkChoices`, line 233), refuse `Array.isArray(config?.inputs)` only when `config.inputs.length > 0`; in `src/cli/setup/config-edit.ts`, keep treating non-record `config.inputs` (including `[]`) as `{}` so `--input` writes a map cleanly.
**Owns:** `src/cli/init-config.ts`, `src/cli/init.ts`, `src/cli/codex/init.ts`, `src/cli/antigravity/init.ts`, `src/cli/setup/apply.ts`, `src/cli/setup/config-edit.ts`, `test/harness/init.test.ts`, `test/cli/codex.test.ts`, `test/cli/antigravity-init.test.ts`, `test/cli/init-node-test.test.ts`, `test/cli/setup/init-flags.test.ts`, `test/cli/setup/setup-changes.test.ts`.
**Leave alone:** `src/cli/setup/plan.ts`, `src/cli/setup/repo.ts`, `src/cli/setup/format.ts`, `src/cli/setup/questions.ts`, `src/cli/setup/flow.ts`, `src/cli/setup/candidates.ts`, `src/cli/setup/build-outputs.ts`, `plugins/`.
**Done when:** `init` writes `{}` (or `{ "nodeTest": [...] }`), idempotency holds, `--input` works after `init` and on a legacy `"inputs": []` file while still refusing `["a/**"]`, all owned tests plus `test/cli/setup/setup-flow.test.ts` pass, lint and typecheck pass.

---

## Row 005-145 — Ground-truth Vitest discovery and linter detection in `setup --plan`

**Shape:** slice. Use `/worker`.
**Outcome:** `readRepoFacts()` queries Vitest itself (`vitest list --filesOnly --json`) when no store listing exists, surfacing accurate test files and Vitest project names, and a new `src/cli/setup/lint.ts` detects `eslint` and `oxlint` installations and config files.
**Spec:** 005 D3 (2026-12-04 amendment), 017 D1/D11.
**Starting seam:**
1. In `src/cli/setup/repo.ts`: extend `TestFiles` with `source: "store" | "vitest" | "config-text" | "default"` and optional `readonly projects?: readonly string[]`. When the store has no rows and `node_modules/.bin/vitest` exists (resolved up from `root` or `join(root, "node_modules/.bin/vitest")`), run `vitest list --filesOnly --json` (15 s timeout, `cwd: root`, `stdio: ["ignore", "pipe", "pipe"]`, no color) via async `execFile`. Parse the JSON array (`{ file, projectName? }[]`), convert absolute paths to worktree-relative POSIX paths inside `root`, drop projects matched by `policy.vitest.excludeProjects` (reuse matcher logic from `src/runners/vitest/exclude.ts`), drop files matched by `policy.vitest.exclude`, and return `source: "vitest"`, sorted unique `paths`, and sorted unique non-empty `projects`. On missing binary, non-zero exit, timeout, or invalid JSON, fall back cleanly to the existing `config-text`/`default` path. Also note: keep `readRepoFacts` fast in unit tests that have no `node_modules` (instant `existsSync` short-circuit).
2. Add `src/cli/setup/lint.ts` exporting `LintFact` / `DetectedLinter` and `detectLint(root: AbsolutePath, tracked: readonly string[], policy: Policy): LintFact` reporting `{ enabled: policy.lint.enabled, configuredTools: policy.lint.tools, detected: readonly { tool: "eslint" | "oxlint"; installed: boolean; configFiles: readonly string[] }[] }`. Check installed packages (`node_modules/eslint/package.json`, `node_modules/oxlint/package.json` or `discoverOxlint` style lookup) and tracked config files (`eslint.config.{js,mjs,cjs,ts,mts,cts}`, `.eslintrc*`, `.oxlintrc.json`, `oxlint.config.{json,ts,mjs,js}`).
**Owns:** `src/cli/setup/repo.ts`, `src/cli/setup/lint.ts`, `test/cli/setup/plan-vitest-list.test.ts`, `test/cli/setup/lint.test.ts`.
**Leave alone:** `src/cli/setup/plan.ts`, `src/cli/setup/format.ts`, `src/cli/setup/questions.ts`, `src/cli/setup/candidates.ts`, `src/cli/setup/build-outputs.ts`, `src/cli/init.ts`, `plugins/`.
**Done when:** Tests verify real Vitest workspace/project discovery (including `*.e2e.ts` in a sub-project and `exclude: EXCLUDE` constant), graceful fallback without `node_modules`, `vitest.exclude` / `vitest.excludeProjects` filtering, and eslint/oxlint detection; `test/cli/setup/plan.test.ts` and new tests pass, lint and typecheck pass.

---

## Row 005-146 — Fix `pytest`/`jest` seeders, `build-outputs` false positives, and `checks`-aware `candidates`

**Shape:** slice. Use `/worker`.
**Outcome:** `pytest`/`jest` seeders stop picking up `fixture`/`docs` directories and honor explicit empty `[]` opt-outs; `build-outputs` stops matching comments and non-build gitignored dirs; `candidates` never classifies `nodeTest` files as Vitest and skips files already owned by `policy.checks`.
**Spec:** 005 D3 (2026-12-04 amendment), 019 D1.
**Starting seam:**
1. `src/cli/pytest-seed.ts` & `src/cli/jest-seed.ts`: update `SKIPPED` to `/(^|\/)(node_modules|fixture|fixtures|__fixtures__|docs|\.[^/]*)(\/|$)/`.
2. `src/cli/setup/pytest.ts` & `src/cli/setup/jest.ts`: `declaresPytest(raw)` returns `isRecord(raw) && Array.isArray(raw.pytest)` (same for `declaresJest(raw)`), so explicit `"pytest": []` / `"jest": []` opts out without re-seeding or failing `--check`. Check and update existing tests that expected `[]` to be seeded over (now that `005-144` stops `init` from writing `"pytest": []` / `"jest": []`).
3. `src/cli/setup/build-outputs.ts`: strip JS/TS block (`/*...*/`) and line (`//...`) comments before scanning string literals in `stringLiterals()`, so JSDoc backticks like `` `dist/` `` never match. In `testsBuildOutput(c)` / `namedCandidates`: do not treat arbitrary gitignored directories (like `.agents`, `.claude`, `.ai/qa`, `.ai/cezar`) as build outputs—only gitignored directories backed by a manifest field (`bin`/`main`/`module`/`exports`/`files`), a `build-script`, or whose final segment is a recognized build output name (`dist`, `build`, `out`, `.next`, `.nuxt`, `.output`, `lib`).
4. `src/cli/setup/candidates.ts`:
   - `isVitest(file)`: a file matched by any `runners.nodeTest` project is NOT treated as Vitest unless `facts.testFiles.source === "store" || facts.testFiles.source === "vitest"` (actually listed by Vitest), so `excludeInto` stops writing `node:test` files into `vitest.exclude`.
   - Skip test files already covered by any test check group in `policy.checks` (`runner` matches and optional `tests` globs match, or `tests` omitted for that runner) from slow candidate discovery, so `checks`-configured E2E suites are not proposed as `slow.include` or flagged as missing `"slow"`.
**Owns:** `src/cli/pytest-seed.ts`, `src/cli/jest-seed.ts`, `src/cli/setup/pytest.ts`, `src/cli/setup/jest.ts`, `src/cli/setup/build-outputs.ts`, `src/cli/setup/candidates.ts`, `test/cli/pytest-seed.test.ts`, `test/cli/setup/pytest.test.ts`, `test/cli/setup/jest.test.ts`, `test/cli/setup/build-outputs.test.ts`, `test/cli/setup/candidates.test.ts`, `test/cli/setup/exclude-bounded.test.ts`, `test/cli/setup/exclude-proposal.test.ts`.
**Leave alone:** `src/cli/setup/plan.ts`, `src/cli/setup/repo.ts`, `src/cli/setup/format.ts`, `src/cli/setup/questions.ts`, `src/cli/init.ts`, `plugins/`.
**Done when:** Tests pin all four fixes (including JSDoc backtick non-match, `.agents`/`.ai/qa` non-match, `fixture`/`docs` skip, explicit `[]` opt-out, `nodeTest` not written to `vitest.exclude`, and `checks`-owned E2E files skipped); all owned tests, lint, and typecheck pass.

---

## Row 005-148 — Upgrade `/squeal:setup` to an agent-authored config skill and ship it in Antigravity

**Shape:** slice. Use `/worker`.
**Outcome:** `/squeal:setup` becomes an agent-authored config skill backed by `squeal setup --plan --json`, `../squeal/references/policy.md`, and `squeal setup --check` / `squeal checks`, and Antigravity ships `skills/setup` alongside Claude Code and Codex.
**Spec:** 005 D3 ("The skill", 2026-12-04 amendment).
**Starting seam:**
1. Rewrite `plugins/claude-code/skills/setup/SKILL.md` (keep it crisp and under 5,000 bytes, matching `writing-for-agents` style: imperative steps, zero fluff):
   - Keep YAML frontmatter (`name: setup`, `description: Use when ...`) naming `/squeal:setup` and `$squeal:setup`.
   - Find the CLI per harness: Claude Code (`squeal` / `"${CLAUDE_PLUGIN_ROOT}/bin/squeal"`), Codex (`node --disable-warning=ExperimentalWarning "<plugin root>/dist/cli/squeal.mjs"`), and Antigravity (the command SQUEAL messages name or the plugin root bundle).
   - Step 1 (**Inspect**): run `squeal setup --plan --json` for deterministic harness/runner/Vitest-project/lint facts, read `../squeal/references/policy.md` for policy keys, and inspect the repo's real `vitest.config.*` (and workspace configs), `package.json`, linter configs, test/E2E helpers (distinguishing real build-output tests from temp-fixture unit tests), CI workflows, and `AGENTS.md`/`CLAUDE.md`.
   - Step 2 (**Ask**): interview the user on real judgment calls (at most 4 questions per `AskUserQuestion` round; without it, print concise numbered choices and end without writing): harnesses (`claude-code`, `codex`, `antigravity`), how to handle slow/E2E/build-output suites (`checks` with `at: "manual"`/`"stop"` and `limits` vs `slow.include` vs `vitest.exclude`/`vitest.excludeProjects`), lint (`oxlint`/`eslint`) & coverage/complexity preferences, instruction-file integration (updating existing verification instructions cleanly vs writing the managed block), warm-up (noting the session-daemon limit and `squeal warmup`), and terminal launcher (`bin/squeal-launcher`). Show `not run:` and `run twice:` plan notes.
   - Step 3 (**Apply**): wire harnesses and Codex trust/runtime with `squeal setup --yes --no-warmup --block none --slow none --harness <chosen>...` (or `--no-trust` / `--harness none`), write a **minimal** `squeal.config.json` directly (only non-default keys; never dump defaults; never put bootstrap-rewritten files in `inputs`—use `runtimeFiles` instead), and apply any agreed `AGENTS.md`/`CLAUDE.md` edit.
   - Step 4 (**Verify**): run `squeal setup --check` and `squeal checks`, fix any reported config problem or dead glob, show `git diff --stat`, and never commit or stage.
   - Step 5 (**Warm up & launcher**): same clear guidance for `squeal warmup` and copying `bin/squeal-launcher` to `${SQUEAL_BIN_DIR:-$HOME/.local/bin}/squeal`.
2. Mirror the exact file to `plugins/codex-runtime/skills/setup/SKILL.md` and `plugins/antigravity/skills/setup/SKILL.md` (do NOT run `pnpm run build` or touch `dist/`), and add `{ from: SETUP_SKILL_SOURCE, to: ANTIGRAVITY_SETUP_SKILL }` to `ANTIGRAVITY_PLUGIN.copies` in `src/harness/antigravity/build.ts` (keeping `buildAntigravityPlugin` touching only `ANTIGRAVITY_SKILL` with `noteAntigravityCommand`).
3. Update `test/harness/setup-skill.test.ts` to test the new contract (all three plugin copies match: Claude Code, Codex runtime, Antigravity; references `policy.md`, `squeal setup --plan --json`, `squeal setup --check`, `squeal checks`, `runtimeFiles`, `--harness antigravity`, `AskUserQuestion`, launcher, warm-up, < 5,000 chars).
**Owns:** `plugins/claude-code/skills/setup/SKILL.md`, `plugins/codex-runtime/skills/setup/SKILL.md`, `plugins/antigravity/skills/setup/SKILL.md`, `src/harness/antigravity/build.ts`, `test/harness/setup-skill.test.ts`, `test/harness/antigravity/build.test.ts` (if any asserts exact copies).
**Leave alone:** `src/cli/**`, `plugins/*/dist/**`, `plugins/codex/seed/**`.
**Done when:** `test/harness/setup-skill.test.ts` and Antigravity build tests pass, lint and typecheck pass.

---

## Row 005-147 — `checks`- and `lint`-aware `plan`/`format`/`test-globs` and safer interactive defaults (Wave 39b, after 39a integrates)

**Shape:** slice. Use `/worker`.
**Outcome:** `SetupPlan` and `formatPlan` surface `vitestProjects`, `lint` detection, and configured `checks`; `test-globs.ts` validates `checks[].tests` globs; `questions.ts` uses safe defaults (`no block` when `squealMentions` exist, `no` warm-up above 100 uncached files, `keep` on partial build-output excludes); terminal setup prints a one-line pointer to `/squeal:setup`.
**Spec:** 005 D3 (2026-12-04 amendment).
**Starting seam:**
1. `src/cli/setup/plan.ts`: wire `detectLint` into `SetupPlan.lint`, pass `facts.testFiles.projects` into `Runners.vitestProjects`, expose `checks: readonly { name: string; at: string; kind: "tests" | "lint" }[]` on `SetupPlan`. Only include `"vitest.exclude"` in `missingKeys` when a group's *entire* exclude proposal is defaulted to exclude (`kept.length === 0`), matching the safer default in `questions.ts`.
2. `src/cli/setup/test-globs.ts`: in `unselected(policy, files)`, also check each `checks` test group's `tests` globs against `files` so dead globs in `checks` are caught by `setup --check`.
3. `src/cli/setup/format.ts`: print `Vitest` projects (when present), a `Checks:` line when `policy.checks` is non-empty, a `Lint:` line showing enabled/detected tools (`eslint`/`oxlint`), and warm-up wording that mentions `vitest` listing source cleanly (`source === "store" || source === "vitest"` is not "estimated").
4. `src/cli/setup/questions.ts`:
   - Instruction block: default `false` (`no block`) when `plan.squealMentions` already has an entry for `file.path`, and mention that line in the question text; otherwise keep default `true` (`write it`).
   - Partial build-output exclude (`group.exclude.kept.length > 0`): default `false` (`keep`) instead of `true` (`exclude`), while full-group build-output exclude (`kept.length === 0`) keeps default `true` (`exclude`).
   - Warm-up: default `plan.warmup.withoutCurrentResult <= 100` (so suites with >100 uncached test files default `no` instead of `yes`, mentioning `squeal warmup`).
5. `src/cli/setup/flow.ts`: add a concise one-line tip at the end of `runSetup` pointing to `/squeal:setup` for tailored `checks`, `lint`, `inputs`, and `AGENTS.md` setup.
**Owns:** `src/cli/setup/plan.ts`, `src/cli/setup/runners.ts`, `src/cli/setup/format.ts`, `src/cli/setup/questions.ts`, `src/cli/setup/flow.ts`, `src/cli/setup/test-globs.ts`, `test/cli/setup/plan.test.ts`, `test/cli/setup/plan-runners.test.ts`, `test/cli/setup/setup-flow.test.ts`, `test/cli/setup/setup-exclude.test.ts`, `test/cli/setup/excluded.test.ts`.
**Leave alone:** `src/cli/init*.ts`, `src/cli/setup/apply.ts`, `src/cli/setup/config-edit.ts`, `src/cli/setup/repo.ts`, `src/cli/setup/lint.ts`, `src/cli/setup/build-outputs.ts`, `src/cli/setup/candidates.ts`, `plugins/`.
**Done when:** All owned tests pass, `squeal setup --check` exits 0 on both `squeal` and `squawk` (verified at coordinator integration), lint and typecheck pass.
