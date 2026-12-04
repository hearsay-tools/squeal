# Wave 39.5: repair review `reviews/wave-39.md` (B1 to B4)

Spec: `docs/specifications/005-agent-adoption/spec.md` (D3, 2026-12-04 amendment), review `docs/specifications/005-agent-adoption/reviews/wave-39.md`. Never run `pnpm run build` in the worker worktree.

## Row 005-149 — Preserve `(project, path)` facts and repair B1–B4

**Shape:** repair. Use `/worker`.
**Outcome:** Fix all four proven blockers (B1, B2, B3, B4) from `docs/specifications/005-agent-adoption/reviews/wave-39.md` at one clean facts seam so exclusion bounds never swallow `checks`-owned siblings, project-only Vitest `checks` own their project's files, store rows never misclassify `node:test` files as Vitest, and multi-project Vitest listings count every `(project, path)` run accurately.
**Spec & review:** Read `docs/specifications/005-agent-adoption/reviews/wave-39.md` (B1–B4 and "Inputs for the fix wave") and `src/core/daemon/check-groups.ts` (`resolveGroups` / `selects`, lines 153–172).
**Starting seam:**
1. **`src/cli/setup/repo.ts` (B2, B3, B4):**
   - Extend `TestFiles` with `readonly entries?: readonly { readonly project: string; readonly path: string }[]`.
   - For `source: "store"`: preserve each distinct `{ project: row.testFile.project, path: row.testFile.path }` from `store.testFileKeys.list(id)` in `entries` (sorted). Keep `paths`, `current`, `runs` unchanged.
   - For `source: "vitest"`: preserve each distinct included `{ project, path }` from `vitest list --filesOnly --json` (after applying `vitest.excludeProjects` and `vitest.exclude`) in `entries` (sorted), and set `runs: entries.length` (keeping `paths` deduplicated and `current: null` — Vitest CLI listing proves what would run, never that a result is current).
   - Keep missing-binary/failure fallback and 15 s timeout unchanged.
2. **`src/cli/setup/runners.ts` (B4):**
   - In `warmupOf(facts, runners, projects)`: when `testFiles.source === "vitest"`, count `vitestRuns = testFiles.runs ?? testFiles.paths.length` alongside the other projects' `projectFiles` (so two Vitest projects sharing 1 path count `testFiles: 2`, `paths: 1`, `withoutCurrentResult: 2`, and 51 shared paths across 2 projects count 102 runs -> warm-up defaults `no`).
3. **`src/cli/setup/candidates.ts` (B1, B2, B3):**
   - **Runner attribution (B3):** Determine Vitest `(project, path)` entries cleanly:
     - When `facts.testFiles.source === "vitest"` and `entries` exists: all `entries` are proven Vitest entries.
     - When `facts.testFiles.source === "store"` and `entries` exists: exclude entries whose `project` belongs to a configured/seeded non-Vitest project (`nodeTest`, `pytest`, `jest` project names, or runner-prefixed names if any — verify exact project-name convention in `src/runners/node-test/` and `src/core/daemon/runner.ts`!). Only the remaining store entries prove Vitest ownership. A file `isVitest` iff it has at least one Vitest entry (when `entries` is present), or (on `config-text`/`default` fallback) it is in `facts.testFiles.paths` and not in any `nodeTest` project.
   - **Project-only Vitest `checks` (B2):** Use the real group selector (`resolveGroups` / `selects` from `src/core/daemon/check-groups.ts` or equivalent exact check): for each `(runner, project, path)` entry, check if a non-default `policy.checks` test group selects it. A file is `checks`-owned when every runner/project instance of it is owned by a `policy.checks` group (so a Vitest group with `{ runner: "vitest", project: "e2e", at: "manual" }` and no `tests` owns every file listed in Vitest project `"e2e"`, while a group naming another project never claims `"e2e"`'s files).
   - **Full-universe exclusion bound (B1):** Keep `fullUniverse` (all runner files, including `checks`-owned files) and pass `fullUniverse` to `excludeProposal(...)`, while filtering `checks`-owned files ONLY out of slow-candidate `reasons`. When a directory holds both an evidenced file and a `checks`-owned sibling (or descendant), `excludeProposal` proposes ONLY the literal evidenced file, never `<dir>/**`.
**Owns:** `src/cli/setup/repo.ts`, `src/cli/setup/runners.ts`, `src/cli/setup/candidates.ts`, `test/cli/setup/candidates.test.ts`, `test/cli/setup/exclude-proposal.test.ts`, `test/cli/setup/plan-vitest-list.test.ts`, `test/cli/setup/plan-runners.test.ts`, `test/cli/setup/setup-exclude.test.ts`, `test/cli/setup/setup-flow.test.ts`.
**Leave alone:** `plugins/`, `package.json`, `docs/`, `src/cli/init*.ts`, `src/cli/setup/lint.ts`.
**Done when:** Regressions pin B1 (public `setup --yes` preserves checks-owned sibling + protected descendant), B2 (real workspace project-only Vitest check + wrong-project non-claim; replace the old contrary assertion in `candidates.test.ts`), B3 (genuine store with only a `nodeTest` row produces no `vitest.exclude`; dual store row with both Vitest + `nodeTest` rows keeps both), and B4 (two real Vitest projects sharing 1 path give `testFiles: 2, paths: 1`; 51 shared paths = 102 runs default warm-up `no`); lint, typecheck, and touched tests pass on Node 26 and Node 22.19.
