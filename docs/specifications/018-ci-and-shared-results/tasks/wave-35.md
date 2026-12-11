# Wave 35: fifth slice, Wave C: Vitest filter, PR carry-forward, action and README

Use `/worker`. Shape: **slice**. Three rows in parallel; one candidate for the wave. They build on Waves 33 (D35, D36, D41; released in 0.1.786) and 34 (row 018-91, `squeal ci select` and the `squeal-select/1` manifest types in `src/core/ci/select-types.ts`), both on your baseline. Read `spec.md` "Fifth slice" (Problem, Goals, Non-goals) and the 2026-12-11 `status.md` lines first. Hard rules: no repository path hardcoded in Squeal code or defaults; runner-agnostic wherever the spec says so; additive under `v0` (D20.1); every failure path falls back to the full suite without breaking the CI step (D20.2, D42). No `pnpm run build`; leave `docs/board/*`, `docs/specifications/*`, `package.json`, `plugins/*/dist` alone. Read the manifest only through 018-91's types and reader; do not edit `src/core/ci/select*.ts` (ask the coordinator if the reader lacks something).

## Row `018-92` (D39): `squeal ci record --select <manifest> --shard i/n`, the in-process Vitest filter

**Outcome:** a Vitest shard runs only the specs the manifest does not prove kept (never dropping an unknown spec or a new project), exits 0 on an empty shard, and records Squeal's shard in the part header.

**Read:** D39, D38 (shards), D20; Testing D39; Open question 1 (Vitest 4.1 vs 5.0).

**Starting seam:** the existing `Vitest.prototype.start` wrapper in `src/runners/vitest/ci-runtime/vitest-ci.cjs` (wrap `this.specifications.getRelevantTestSpecifications`, deny-list by `(project.name, normalized moduleId)`, `this.config.passWithNoTests = true` on the main config, fail open on non-empty `start(filters)`, `config.shard`, `config.changed`), then the flags in `src/cli/ci.ts` / the record path (manifest slice handed over as a temporary JSON file named by an internal env var, never argv). Verify the hook on both Vitest 4.1.10 and 5.0.3: install a real 4.1.10 in a scratch fixture; the repo's 4.1 fixture is a stub.

**Owns:** `vitest-ci.cjs`, `src/runners/vitest/ci-record.ts`, `src/runners/vitest/ci-runs.ts`, the `record` part of `src/cli/ci.ts`, the part header's shard field and its check in `src/core/ci/export-check.ts` (`shardRefusal`), tests. Worker effort: high.

**Done when** the spec's Testing D39 list passes on a real Vitest fixture on 5.0.3 and 4.1.10, including `a.test.ts` vs `xa.test.ts`, unknown spec and new project kept, export-less `full: true` hash split, mismatched `--shard` count exit 2, corrupt manifest runs everything with a warning.

## Row `018-93` (D40): opt-in PR carry-forward

**Outcome:** a later push of one PR reuses passes from an earlier push's export, verified by git blob and tree OIDs even after that push's commit is gone, never carrying a failure and never reaching `refs/squeal/*`.

**Read:** D40, D37 item 2 (how `ci select` compares `carryState`; 018-91 implemented the reader side), D2, D9, D14; Testing D40.

**Starting seam:** `src/cli/ci-export.ts` and `src/core/ci/export*.ts` (`--carry`, `--select`, `--with-input-hashes`, `header.carry`, `carryState` from one `git ls-tree -r HEAD`), the zero-part relaxation at `export-check.ts` for the explicit carry-empty case only, then the refusals in `src/cli/import.ts`, `src/cli/ci-publish.ts` and `src/core/ci/proof-git.ts` (D41 already refuses `carry` there; check it). The `carryState` type: add it to `ResultsBundle` in `src/core/store/transfer-bundle.ts` matching what 018-91's reader expects.

**Owns:** those files except `export-check.ts`'s shard rule (018-92's), tests. Worker effort: high.

**Done when** the spec's Testing D40 two-push fixture passes with push 1's commit deleted from git, plus zero-part carry, environment-hash merge, failed files omitted and re-selected on push 3, and refusals in `import`, `ci publish`, `ci proof`; and `squeal ci select` (018-91) reading the produced export keeps exactly the files the fixture expects.

## Row `018-94` (D42): `ci/action.yml`, `ci/lib.sh` fallbacks and README recipes

**Outcome:** when Squeal crashes or cannot run, `ci select` still yields a full plan with every `$GITHUB_OUTPUT` key and a valid `--out` manifest, `ci proof` yields `proven=false`, and `ci record --select` runs the wrapped command unmodified; the README has the three recipes.

**Read:** D42, D38 (`--github-output` keys, empty-matrix guard), D41 (proof outputs), D20; Testing D42.

**Starting seam:** `squeal_ci_pass_through` in `ci/lib.sh` and the runtime failure path in `ci/action.yml`; shell tests next to the existing ones (`test/ci/export-wrapper.test.ts` shows the pattern). Then the README "Results from CI" section: (1) PR selection with `ci select` + `ci record --select` (Vitest) and `xargs -0 -r` (node:test, jest, pytest), `if: needs.plan.outputs.shard_count != '0'` and a required-check aggregator job; (2) opt-in carry-forward via `actions/cache` (fork PRs degrade to main-export selection); (3) skipping duplicate `main` full runs with `ci proof` + `ci.proof.ignore`. Recipes name no Squeal-repository path.

**Owns:** `ci/`, `README.md` (that section), tests for them. Worker effort: medium.

**Done when** the spec's Testing D42 list passes, including a workflow test (`actionlint` or an equivalent parse) of the recipe with the empty-matrix guard and aggregator, and the fallback manifest validates as `squeal-select/1` through 018-91's reader.

## Every row

`pnpm run lint`, `pnpm run typecheck`, the touched tests on Node 26 and 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run <paths>`), each direct vitest run under `timeout 600`; `squeal status --wait 60000 <changed paths>`, reporting pending files as pending. A row whose code reaches the key-format sources runs `test/keys/key-format.test.ts` and adds a validity case for new policy or key lines. Final message: commits, evidence, decisions the spec did not settle, every type change.
