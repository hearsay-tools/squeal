# Wave 34: hybrid `squeal impact` CLI `v: 3` (facts + multi-path cuts) and `/squeal:impact` skill

Spec: `docs/specifications/015-coverage-complexity/spec.md` (D11 as amended 2026-12-07), `status.md`, `research/impact-skill.md`.
Wave 34a runs `015-134` and `015-137` in parallel on disjoint files (neither breaks existing `v: 2` callers so both typecheck and pass tests cleanly). Wave 34b runs `015-135` and `015-136` in parallel after 34a integrates. Wave 34c runs proof (`015-138`) and review. Never run `pnpm run build` in a worker worktree; the coordinator rebuilds plugin bundles once at integration.

---

## Row 015-134: Stale coverage fallback, fast declared-input index, and multi-path cut engine core (Wave 34a)

**Shape:** slice. Use `/worker`.
**Outcome:** Build the tested `v: 3` core modules (`stale-coverage.ts`, `declared.ts`, `v3-types.ts`, `cuts.ts`) that provide labelled newest-stored coverage fallback, per-rule declared-input indexing, multi-path route sets, exact counterfactual cuts (`--cut`, `--without-input`, `--group`), candidate cut ranking, and non-import group/bucket facts, without breaking existing `v: 2` modules yet.
**Spec:** 015 D11 (2026-12-07 amendment). Read `research/impact-skill.md` and `research/probes/impact-skill/cut.ts` + `prim.mjs` as reference only (do not edit probes).
**Starting seam:**
1. `src/core/reach/stale-coverage.ts`: `readStaleCoverage(store, code, refs)` for `squeal impact` only. For recording runners (Vitest, node:test, Jest; never pytest) lacking a current-key coverage record, read the newest coverage row (`recorded_at DESC` via `coverage_stored` index on `code.sqlite`, never scanning blobs before picking the winner) joined to `results JOIN checks WHERE kind = 'file'` by exact `(project, path)` (`TestFileRef`, never collapsing projects). Return per-test `CoverageView` plus `StaleCoverageSummary` (`{ testFiles, oldestAt, newestAt } | null`). Also export a helper `openExistingCodeStore(commonDir, busyTimeoutMs)` that opens `code.sqlite` read-only with `create: false` when the file exists on disk (even if `complexity.enabled` or `coverage.enabled` is false), returning `null` if absent, never creating it.
2. `src/core/reach/declared.ts`: fast per-rule declared-input matcher `buildDeclaredIndex(inputs, presentPaths, suite)` that compiles each `squeal.config.json` `inputs` rule once against `presentPaths` (not per `(source, test)` pair), yielding per-rule matched test indexes and matched paths plus fast `patternsFor(testIndex, path)` and `withoutPatterns(removedGlobs)` lookup for `--without-input`.
3. `src/core/reach/v3-types.ts`: define `IMPACT_REPORT_VERSION = 3` and all `v: 3` types from D11 (`RouteMechanism`, `CoverageSource`, `StaleFallbackV3`, `GroupFact`, `BucketFact`, `ObserverFact`, `CandidateCut`, `CutSpec`, `SimulationResult`, `FileFact`, `TestFileFact`, `NamedFileFact`, `ImpactReportV3`, and the snapshot input fields `group: { name, at }`, `coverageFresh`, `declaredIndex`, `staleCoverage`). Keep files under ~300 lines (split cleanly if needed).
4. `src/core/reach/cuts.ts` (split helper module e.g. `src/core/reach/multi-path.ts` if over ~300 lines):
   - Build per-test multi-path reach (test walk, environment/setup walk, declared inputs, `observed.` runtime reads, `observedDirect.` child loads, unwalked closure for Jest/pytest/incomplete node:test) keeping the full set of active mechanisms per `(source, test)` pair and `exclusiveSeconds` per mechanism.
   - Implement exact counterfactual simulation `simulateCuts(model, spec)` supporting repeatable `--cut <from>` (node cut), `--cut <from>:<to>` (edge cut), `--without-input <glob>`, and `--group <name>=<moment>` (`edit | pause | stop | commit | manual`) applied together. Report `before`/`after`/`saved` for both `windowSeconds` (`at !== "manual"`) and `editMomentSeconds` (`at === "edit"`), plus coverage breakdown (`called` > `loadedOnly` > `notLoaded` > `outside` > `noRecord` > `unknown`, strongest wins per test per edit).
   - Implement fast candidate cut ranking (`rankCandidateCuts`): evaluate top import edges, import nodes (with `barrel` boolean), and firing declared `inputs` patterns across kept window edits (or top reach files when no edits exist), bounding work so the core engine stays fast (target <= 5 s full read + ranking, <= 500 ms per explicit cut).
   - Compute `groups` and `buckets` (including factual `runtimeRead`/`childProcess` `observed path` vs `broad test reader` at >= 10 outside-walk modules, zero prose advice).
**Owns:** `src/core/reach/stale-coverage.ts`, `src/core/reach/declared.ts`, `src/core/reach/v3-types.ts`, `src/core/reach/cuts.ts`, `src/core/reach/multi-path.ts` (if split), `test/reach/stale-coverage.test.ts`, `test/reach/declared.test.ts`, `test/reach/cuts.test.ts`.
**Leave alone:** existing `src/core/reach/{read,stale,types,report-types,pairs,analyze,gateways,entries,suggest,report,named,names,observers,proposals,window,chains,called,modules}.ts`, `src/cli/**`, `plugins/**`, `src/harness/**`.
**Done when:** Red-first tests pin stale coverage (preserving `(project, path)`, never creating `code.sqlite`, reporting `stale.coverage` and `coverageSource`), per-rule declared indexing, multi-path route sets and exclusive seconds, single and combined `--cut`/`--without-input`/`--group` simulations (verifying alternate paths keep a test selected, `edit` vs `pause`/`stop`/`commit`/`manual` accounting, strongest coverage state on multi-file edits), and candidate cut ranking; existing `test/reach/*`, new tests, lint, and typecheck pass.

---

## Row 015-137: `/squeal:impact` skill and harness packaging (Wave 34a)

**Shape:** slice. Use `/worker`.
**Outcome:** Ship the `/squeal:impact` skill (`SKILL.md`, <= 5,000 bytes) in Claude Code, Codex runtime, and Antigravity, wire its build copies into Codex runtime and Antigravity plugin builds, and pin the contract with tests matching `setup-skill.test.ts`.
**Spec:** 015 D11 (2026-12-07 amendment, "`/squeal:impact` skill"). Read `plugins/claude-code/skills/setup/SKILL.md`, `test/harness/setup-skill.test.ts`, `src/harness/codex/build.ts`, `src/harness/antigravity/build.ts`.
**Starting seam:**
1. Create `plugins/claude-code/skills/impact/SKILL.md` (crisp imperative steps, under 5,000 bytes, matching `setup/SKILL.md` style and frontmatter `name: impact`, `description: Use when ... (/squeal:impact in Claude Code, $squeal:impact in Codex)...`):
   - CLI discovery paragraph identical in pattern to `setup/SKILL.md` (referencing `skills/impact/` for Codex).
   - Step 1 **Inspect data quality**: run `squeal impact --json`, check `history`, `stale` (closures, walks, coverage), `coverage`, `coverageSource`, `window`, `notRecorded`, `unmeasured`, `groups`. If no history, show `proposals` and ask before `squeal start` or `squeal warmup`. If coverage is off (or stale and user wants fresh), state the cost (one full suite run + ~10% CPU per later run) and ask before enabling `coverage.enabled` + `squeal warmup`; otherwise continue labelling `called` as stale or unknown.
   - Step 2 **Diagnose**: read `groups`, `buckets`, `cuts`, `byEdits`, `testFiles` from CLI JSON. Distinguish non-import/structural buckets (broad runtime readers, `package.json`, child processes, `checks` groups) from cuttable import coupling. Never parse TS/JS with ad-hoc scripts or open SQLite directly.
   - Step 3 **Verify cuts and read code**: read the actual importer, barrel, testkit, setup, and `squeal.config.json` files around top candidates to judge feasibility (1-to-1 shims vs fan-out barrels, intentional engine testkits vs accidental imports, dynamic `import()` still walked by Squeal, runtime-rewritten files belonging in `runtimeFiles`). Run `squeal impact --json --cut <from>[:<to>] ... --without-input <glob> ... --group <name>=<moment> ...` to verify exact combined savings (non-additive) and called vs uncalled splits. Read `../squeal/references/policy.md` when considering config levers (`checks`, `inputs`, `runtimeFiles`, `coverage.exclude`).
   - Step 4 **Recommend and ask**: present 2 to 4 ranked options spanning code refactors and `squeal.config.json` levers, each with CLI-verified edit seconds/share saved, called vs uncalled split, feasibility notes, and trade-offs. With `AskUserQuestion`, ask before editing (at most 4 questions, recommendation first); without it (`claude -p`, `codex exec`, Codex), print numbered choices and end without writing.
   - Step 5 **Apply and re-measure** (if chosen): apply agreed edits, run `squeal setup --check` and `squeal checks` for config edits, wait on affected tests (`squeal status --wait 60000 <changed>...`), re-run `squeal impact` to verify the real delta, show `git diff --stat`, and never commit or stage.
2. Copy `plugins/claude-code/skills/impact/SKILL.md` verbatim to `plugins/codex-runtime/skills/impact/SKILL.md` and `plugins/antigravity/skills/impact/SKILL.md`.
3. In `src/harness/codex/build.ts` add `IMPACT_SKILL_SOURCE = "plugins/claude-code/skills/impact"`, `CODEX_IMPACT_SKILL = "skills/impact"`, and `{ from: IMPACT_SKILL_SOURCE, to: CODEX_IMPACT_SKILL }` in `CODEX_RUNTIME.copies`. In `src/harness/antigravity/build.ts` add `IMPACT_SKILL_SOURCE`, `ANTIGRAVITY_IMPACT_SKILL = "skills/impact"`, and `{ from: IMPACT_SKILL_SOURCE, to: ANTIGRAVITY_IMPACT_SKILL }` in `ANTIGRAVITY_PLUGIN.copies`.
4. Add `test/harness/impact-skill.test.ts` (pinning verbatim copies across Claude Code/Codex runtime/Antigravity, frontmatter, CLI discovery, `< 5,000` bytes, all required steps/flags, no SQLite/TS parsing, ask before coverage/warmup, never commit/stage) and update `test/harness/antigravity/plugin-schema.test.ts` and `test/harness/codex/packaging/scratch-runtime.test.ts` for the new copy entry.
**Owns:** `plugins/claude-code/skills/impact/SKILL.md`, `plugins/codex-runtime/skills/impact/SKILL.md`, `plugins/antigravity/skills/impact/SKILL.md`, `src/harness/codex/build.ts`, `src/harness/antigravity/build.ts`, `test/harness/impact-skill.test.ts`, `test/harness/antigravity/plugin-schema.test.ts`, `test/harness/codex/packaging/scratch-runtime.test.ts`.
**Leave alone:** `plugins/*/dist/**`, `plugins/codex/**`, `plugins/*/skills/squeal/**`, `src/core/**`, `src/cli/**`.
**Done when:** `test/harness/impact-skill.test.ts`, `test/harness/antigravity/plugin-schema.test.ts`, `test/harness/codex/packaging/scratch-runtime.test.ts`, lint, and typecheck pass (never run `pnpm run build` in the worker tree).

---

## Row 015-135: Switch `squeal impact` core and CLI to `v: 3` multi-path facts and cuts (Wave 34b)

**Shape:** slice. Use `/worker`.
**Outcome:** Wire `squeal impact` (and hidden alias `squeal reach`) onto the Wave 34a `v: 3` engine (`stale-coverage.ts`, `declared.ts`, `multi-path.ts`, `cuts.ts`, `rank.ts`, `facts.ts`, `v3-types.ts`), add `--cut <from>[:<to>]`, `--without-input <glob>`, and `--group <name>=<moment>` CLI flags, replace single-path/advice modules with lean facts-first text ending in `/squeal:impact`, and update all reach tests plus the five external test callers.
**Spec:** 015 D11 (2026-12-07 amendment). Read Wave 34a's `src/core/reach/{v3-types,declared,stale-coverage,multi-path,cuts,rank,facts}.ts` first.
**Starting seam:**
1. **`src/core/reach/read.ts` & `src/core/reach/stale.ts`:**
   - Return `ImpactSnapshot` (using `groupView(policy)` for `group: { name, at }` and `testGroups`; `buildDeclaredIndex(policy.inputs, presentPaths, testFiles)` for `declaredIndex`; `readStaleCoverage` + `openExistingCodeStore` for `staleCoverage` and per-test `coverage`/`coverageFresh`). Keep manual groups excluded from `stale` fallback unless promoted via an optional `promotedGroups` set from `--group`.
   - Combine `stale` (`closures`, `walks`, `oldestAt`, `newestAt`) with `staleCoverage` into `StaleFallbackV3 | null` (spanning min/max timestamps across closures, walks, and coverage; `coverage` present only when coverage fell back).
2. **`src/core/reach/report.ts`, `named.ts`, `report-types.ts`, `proposals.ts`:**
   - Build `ImpactReportV3<Proposal>` (`v: 3`, `IMPACT_REPORT_VERSION`) using `buildReachModel`, `groupFacts`, `bucketFacts`, `fileFacts`, `testFileFacts`, `rankCandidateCuts`, and (when any cut flag is given) `simulateCuts`. Keep `proposals` (`start`, `warmup`, `seconds`, `coverage`, `records`) working with `v: 3` (`coverage` proposal still fires when `coverage.enabled` is off, noting stale coverage is a proxy when `coverageSource === "stale"`).
   - Rewrite `named.ts` to produce `NamedFileFact[]`: multi-path mechanisms, exclusive seconds, coverage split, top candidate cuts affecting that path, and `--offset`/`--limit`-paged test files with their active mechanisms and coverage.
   - Fold `v3-types.ts` into `report-types.ts` (or re-export `ReachReport = ImpactReportV3<Proposal>` from `report-types.ts` so external imports stay clean).
3. **Delete single-path and canned-advice modules:** delete `src/core/reach/pairs.ts`, `src/core/reach/gateways.ts`, `src/core/reach/entries.ts`, `src/core/reach/suggest.ts`, `src/core/reach/analyze.ts`, and `src/core/reach/observers.ts` (verify zero remaining callers; `facts.ts` already owns factual observer grouping). Trim `src/core/reach/names.ts` to keep only `isModulePath` and `isConfigPath` (drop `isHelperPath`, `areSiblings`, `siblingsAmong`).
4. **CLI (`src/cli/reach.ts`, `src/cli/reach-format.ts`, `src/cli/reach-text.ts`, `src/cli/reach-proposals.ts`, `src/cli/main.ts`):**
   - Update `IMPACT_USAGE` in `src/cli/reach.ts` and `src/cli/main.ts` help to:
     `squeal impact [<path>...] [--cut <from>[:<to>] ...] [--without-input <glob> ...] [--group <name>=<moment> ...] [--limit <n>] [--offset <n>] [--json]`
   - Parse and validate repeatable `--cut`, `--without-input`, `--group` (both space and `=` forms; exit `2` on empty/malformed values, paths outside worktree, unknown or lint group name, or invalid `CheckMoment`). Open `code.sqlite` via `openExistingCodeStore(context.commonDir, CLI_READ_RETRY_MS)` (never creating it, even with `complexity.enabled` off).
   - Rewrite `reach-format.ts` and `reach-text.ts` as lean facts-first text: header (suite, window with `rerunSeconds` and `editMomentSeconds`, staleness for closures/walks/coverage, coverage state/source), groups and non-import buckets, `simulation` block when cut flags are passed else ranked `cuts`, top files (`byEdits` when edits exist else `files`), paged `named` view when `<path>...` given, proposals if any, and closing line `For a code-aware audit and refactoring plan, run /squeal:impact.` Zero canned advice lines (`suggestion:`, `second gateway:`). Keep `squeal reach` hidden deprecated alias (`REACH_DEPRECATED` on stderr for text, quiet on `--json`).
5. **Tests:**
   - Update `test/reach/*` for `v: 3`, cut flags, stale coverage, lean text, and `--offset` pagination; remove obsolete single-path/advice test files (`pairs.test.ts`, `gateways.test.ts`, `repairs.test.ts`, `round2.test.ts`) after preserving any still-valid invariants (absent paths, proposals, no-history, named view, stale walks, pagination) in `report.test.ts`, `command.test.ts`, `offset.test.ts`, `stale.test.ts`, `edit-cost.test.ts`, `read.test.ts`.
   - Update the 5 external test callers to match `v: 3`: `test/runners/node-test/walk-readers.test.ts`, `test/runners/node-test/child-daemon.test.ts`, `test/scheduler/deferred-closure-cache-walks.test.ts`, `test/scheduler/import-rewalk.test.ts`, `test/status/jest-readers.test.ts`.
   - Add a `SETUP_USAGE`-style check in `test/harness/impact-skill.test.ts` verifying every `--flag` the skill runs with `squeal impact` appears in `IMPACT_USAGE`.
**Owns:** `src/core/reach/**`, `src/cli/reach*.ts`, `src/cli/main.ts`, `test/reach/**`, `test/harness/impact-skill.test.ts`, `test/runners/node-test/{walk-readers,child-daemon}.test.ts`, `test/scheduler/{deferred-closure-cache-walks,import-rewalk}.test.ts`, `test/status/jest-readers.test.ts`.
**Leave alone:** `plugins/**`, `src/harness/**`, `docs/**`.
**Done when:** `pnpm run typecheck`, `pnpm run lint`, `pnpm exec vitest run test/reach/ test/harness/impact-skill.test.ts test/runners/node-test/walk-readers.test.ts test/runners/node-test/child-daemon.test.ts test/scheduler/deferred-closure-cache-walks.test.ts test/scheduler/import-rewalk.test.ts test/status/jest-readers.test.ts` all pass (and verify key files on Node 22.19); zero references remain to deleted `pairs.ts`/`gateways.ts`/`entries.ts`/`suggest.ts`; no em-dashes or absolute home paths; never run `pnpm run build`.

---

## Row 015-136: Document `squeal impact` `v: 3`, cut flags, and `/squeal:impact` in `commands.md` (Wave 34b)

**Shape:** slice. Use `/worker`.
**Outcome:** Rewrite the `## squeal impact` section identically across all four plugin `commands.md` mirrors to document `v: 3` multi-path facts, `--cut`, `--without-input`, `--group`, stale coverage fallback, lean terminal text, and `/squeal:impact`.
**Spec:** 015 D11 (2026-12-07 amendment). Read `src/core/reach/v3-types.ts` and `plugins/claude-code/skills/impact/SKILL.md` so every field name, flag, and exit code matches the spec and Wave 34a types exactly.
**Starting seam:**
1. Update `## squeal impact` in `plugins/claude-code/skills/squeal/references/commands.md`:
   - Usage: `squeal impact [<path>...] [--cut <from>[:<to>] ...] [--without-input <glob> ...] [--group <name>=<moment> ...] [--limit <n>] [--offset <n>] [--json]` (and hidden deprecated alias `squeal reach`).
   - Document the multi-path facts (`groups`, `buckets` with `exclusiveEditSeconds` and factual observer groups, `cuts` ranked counterfactual candidates, `byEdits`, `files`, `testFiles`, `named`), exact `--cut`, `--without-input`, and `--group` simulation (`simulation` object with `windowSeconds`, `editMomentSeconds`, `byCoverage`, `topFiles`), stale fallback for closures, walks, and coverage (`stale.coverage`, `coverageSource`), `v: 3` JSON shape, `--offset`/`--limit` pagination, proposals, exit codes (`0`/`1`/`2`), and pointer to `/squeal:impact` (no single-path gateway claims or canned suggestions).
2. Mirror the exact updated `commands.md` to `plugins/codex-runtime/skills/squeal/references/commands.md`, `plugins/antigravity/skills/squeal/references/commands.md`, and `plugins/pi/skills/squeal/references/commands.md`.
**Owns:** `plugins/claude-code/skills/squeal/references/commands.md`, `plugins/codex-runtime/skills/squeal/references/commands.md`, `plugins/antigravity/skills/squeal/references/commands.md`, `plugins/pi/skills/squeal/references/commands.md`.
**Leave alone:** `src/**`, `test/**`, `plugins/*/dist/**`, `plugins/codex/**`, `plugins/*/skills/impact/**`, `docs/**`.
**Done when:** All four `commands.md` files are byte-identical (verify with `diff`/`cmp`), have no em-dashes or absolute home paths, match D11 and `v3-types.ts`, and `pnpm exec vitest run test/harness/setup-skill.test.ts test/harness/impact-skill.test.ts` plus `pnpm run check:private` pass.

---

## Wave 34c (after Wave 34b integrates)

- **Row 015-138:** Read-only proof on copied `squeal` and `cezar` stores (`<= 5 s` read, `<= 500 ms` cut, stale coverage labels, agreement with 015-133 probes -> `lessons.md`), rebuild plugin bundles with version bump, candidate CI, and exact-SHA Codex review.
