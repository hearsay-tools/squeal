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

## Wave 34b (briefed in detail after Wave 34a integrates)

- **Row 015-135:** Wire `src/core/reach/{read,report,named,observers,proposals,types,report-types,names}.ts`, `src/cli/reach*.ts`, and `src/cli/main.ts` to the `v: 3` engine and cut flags, delete `pairs.ts`/`gateways.ts`/`entries.ts`/`suggest.ts`, lean terminal text with `/squeal:impact` pointer, update `test/reach/*`.
- **Row 015-136:** Update `plugins/{claude-code,codex-runtime,antigravity,pi}/skills/squeal/references/commands.md` for `squeal impact` `v: 3`, its cut flags, stale coverage fallback, and `/squeal:impact`.

## Wave 34c (after Wave 34b integrates)

- **Row 015-138:** Read-only proof on copied `squeal` and `cezar` stores (`<= 5 s` read, `<= 500 ms` cut, stale coverage labels, agreement with 015-133 probes -> `lessons.md`), rebuild plugin bundles with version bump, candidate CI, and exact-SHA Codex review.
