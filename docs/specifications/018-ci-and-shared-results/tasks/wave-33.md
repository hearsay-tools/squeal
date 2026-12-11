# Wave 33: fifth slice, Wave A (foundations): negated inputs, test patterns in exports, `ci proof`

Use `/worker`. Shape: **slice**. Three rows in parallel; one candidate for the wave. Read `spec.md` "Fifth slice" (Problem, Goals, Non-goals) before your section. Hard rules for every row: no repository path (such as `docs/**`) hardcoded anywhere in Squeal code or defaults; every rule stays runner-agnostic (Vitest, `node:test`, later exporting runners). No `pnpm run build`; leave `docs/board/*`, `docs/specifications/*`, `package.json`, `plugins/*` and `README.md` alone.

## Shared contract between rows 018-88 and 018-90 (binding names)

Row 018-88 delivers, row 018-90 builds on them (rebase onto the coordinator's branch when told 018-88 landed there):

- `src/core/keys/glob.ts`: `createInputMatcher(globs)` evaluates the list in order with `!` per D35 rules 1-4. Fields other than `inputs` values and `ci.proof.ignore` keep rejecting `!` at policy validation.
- `src/core/keys/closure.ts`: `declaredInputMatcher(inputs: PolicyInputs): (path: RelativePath) => boolean`, the union of per-rule matchers (a path is a declared input iff some rule's ordered list matches it).
- `src/core/daemon/policy.ts`: exported `compilesInputGlobs(globs: readonly string[]): string | null`, the negation-aware validator.

## Row `018-88` (D35): ordered `!` globs in `inputs`, per-rule matching everywhere

**Outcome:** `inputs` accepts ordered negations, and no code path matches a flattened glob list any more.

**Read:** D35; Testing D35.

**Starting seam:** `src/core/keys/glob.ts` (`createInputMatcher`); lead: compile `!` entries and evaluate in order, then replace `inputGlobs()` users (`src/core/scheduler/keying.ts` `#isDeclared` at both sites, `src/core/scheduler/wake-hint.ts`, `src/core/reach/declared.ts`) with `declaredInputMatcher`.

**Owns:** `src/core/keys/glob.ts`, `src/core/keys/closure.ts`, `src/core/keys/index.ts`, `src/core/scheduler/keying.ts`, `src/core/scheduler/wake-hint.ts`, `src/core/scheduler/notes.ts`, `src/core/reach/declared.ts`, the `inputs` leaf in `src/core/daemon/policy.ts`, `src/core/daemon/policy-node-test.ts` (`compiles`) if needed, the key-format validity corpus under `test/keys/validity/`, their tests.

**Done when** the D35 tests in the spec's Testing list pass (ordered include/exclude/re-include, `!`-only list, `!` and `!/x` rejected, map keys and non-`inputs` fields reject `!`, rule A's `!` never cancels rule B's positive glob in `#isDeclared` / `updateDeclaredInputs` / `rekeyListings`, dead negation reported per rule by `unmatchedInputs`), a negated-`inputs` case is in the validity corpus, configs without `!` keep byte-identical keys, and `pnpm exec vitest run test/keys/key-format.test.ts` result is reported (do not bump `KEY_FORMAT_VERSION`; report what the alarm says). Worker effort: high.

## Row `018-89` (D36): project test-file patterns in parts and exports

**Outcome:** every exported project carries the test-file patterns its runner used, so a later stateless `ci select` can detect new test files and new Vitest projects.

**Read:** D36, D2 (relative paths only), D25, D32; Testing D36.

**Starting seam:** `src/runners/vitest/ci-runtime/vitest-ci.cjs` (record each project's `root`/`dir` as repo-relative `cwd`, `include` + `includeSource` + `typecheck.include` when enabled, `exclude`, `dot: false`, and root `projects` globs), then `PartProject` in `src/core/ci/parts.ts` (optional fields, format stays `squeal-ci-part/6`), `ExportedEnvironment.testPatterns` and `ResultsBundle.projectDiscovery` in `src/core/store/transfer-bundle.ts`, and the export builders under `src/core/ci/` (Vitest and `node:test`; `node:test` from its `nodeTest` config entry). Lead for the shared compiler: a new `src/core/keys/test-patterns.ts` that converts supported Vitest extglobs (the default include) exactly, honours `dot: false`, and says `unsupported` otherwise; `src/cli/retry-unlisted.ts` drops its hand rewrite for it.

**Owns:** the files above, `src/runners/vitest/ci-record.ts`, `src/runners/vitest/ci-runs.ts`, `src/core/ci/export*.ts`, `src/cli/retry-unlisted.ts`, new `src/core/keys/test-patterns.ts`, their tests. Do not touch `ExportHeader` (row 018-90 adds `carry`), `src/cli/ci.ts`, or `src/core/daemon/policy.ts`.

**Done when** Vitest and `node:test` record+export fixtures assert `testPatterns` (`cwd`, `include`, `exclude`, `dot: false`) and `projectDiscovery.vitest`, `includeSource` / `typecheck.include` folded in, survive `encodeBundle`/`decodeBundle`, an older part without the fields still exports, the compiler matches Vitest's own default include on a table of paths (dotfiles, `.mts`, `.cjsx` style misses), and an unsupported pattern sets `unsupported: true`. Worker effort: high.

## Row `018-90` (D41): `squeal ci proof` and `ci.proof.ignore`

**Outcome:** CI can ask whether `HEAD`'s test-relevant tree equals a commit that already passed the full suite, with ignore globs from the project's config only.

**Read:** D41, D13/D14 (export loading from a ref), D20.2 (fail open); Testing D41.

**Starting seam:** a new `src/core/ci/proof.ts` (pure: tree diff paths, protected-path matcher, verdict) and `src/cli/ci-proof.ts` (flags, `--json` `squeal-ci-proof/1`, `--github-output`, exit codes), registered in `src/cli/ci.ts`; the `ci: { proof: { ignore } }` entry in `src/core/daemon/policy.ts` validated with `compilesInputGlobs`, its type and default (empty list).

**Owns:** those files, the one optional `readonly carry?: boolean` field on `ExportHeader` in `src/core/store/transfer-bundle.ts` (nothing else there), CLI usage text, tests under `test/ci/` and `test/cli/`.

**Done when** scratch-git-repo tests cover: exact tree match with no ignores, `ci.proof.ignore` + `--ignore` + `--no-config-ignore` with negations, the guard protecting `squeal.config.json`, `inputs` at both commits and an export's closure/observed/startup/descriptor paths and listed directories (`guardCoverage` `inputs+export` vs `inputs-only` with its warning), refusal of a `carry: true` export, an unavailable `--against` skipped, default exit 0 for both verdicts with `--github-output` keys, `--exit-code` exit 1, usage errors exit 2, and the `--json` shape. Worker effort: medium.

## Every row

`pnpm run lint`, `pnpm run typecheck`, the touched tests on Node 26 and on 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run <paths>`), each direct vitest run under `timeout 600`; `squeal status --wait 60000 <changed paths>`. Final message: decisions the spec did not settle, and every type change.
