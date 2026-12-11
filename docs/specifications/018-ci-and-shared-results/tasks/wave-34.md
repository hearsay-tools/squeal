# Wave 34: fifth slice, Wave B: `squeal ci select` and the shard planner

Use `/worker`. Shape: **slice**. One row; it builds on Wave 33 (rows 018-88 D35, 018-89 D36, 018-90 D41), which is on your baseline. Hard rules: no repository path hardcoded in Squeal code or defaults; the rule is runner-agnostic (every runner the export holds); no `pnpm run build`; leave `docs/board/*`, `docs/specifications/*`, `package.json`, `plugins/*`, `README.md`, `ci/` alone.

## Row `018-91` (D37, D38): stateless export-backed `squeal ci select` with duration-balanced shards

**Outcome:** in a cold CI checkout with Node and git only, `squeal ci select` names the test files a commit must run per project, plans balanced shards per runner, and falls back to a full plan with a reason (exit 0) whenever it cannot prove a file unchanged.

**Read:** D37, D38, D14 (ref integrity), D35 (per-rule inputs), D36 (test patterns), D40 item 1 (`carryState`: compare it when present; row 018-93 writes it later, so test it with hand-built bundles), Testing D37 and D38; the probe `research/probes/ci-select-command/select.mjs` and `shard-model.mjs` (the algorithm prototype; findings in `research/ci-select-command.md` 1 and 3).

**Also read:** `reviews/0.1.786.md`, "Inputs for Wave 34" (six points; binding): use `compileTestPatterns` from `src/core/keys/test-patterns.ts` and treat missing patterns or an `unsupported` result as `missing-test-patterns` on additions; compare each test path's applicable ordered input-rule lists across commits; keep D14's first-parent check for ref exports (do not copy `ci proof`'s looser ref check); `./` is the root listing.

**Starting seam:** a pure core `src/core/ci/select.ts` (inputs: decoded exports, the changed-path sets and trees git gives, both configs; output: the `squeal-select/1` plan) with git reads in a thin `src/core/ci/select-git.ts`, the planner in `src/core/ci/shards.ts`, and the command in `src/cli/ci-select.ts` registered in `src/cli/ci.ts`. Lead: write the `squeal-select/1` type and the keep rule (D37 item 4) first against an in-memory export, then git, then shards and output formats. Use `declaredInputMatcher` / `createInputMatcher` (D35) and the test-pattern compiler (D36); load refs with the existing `src/core/shared/` code where it opens no store.

**Owns:** those new files, the `select` registration and usage text in `src/cli/ci.ts`, tests under `test/ci/` and `test/cli/`. Do not touch `vitest-ci.cjs`, `ci-export`, `ci-proof` or the store.

**Done when** the spec's Testing D37 & D38 list passes in scratch git repos with no `node_modules`, no daemon and no store (assert none is opened), including `full: true` never yielding `shard_count=0`, single-runner enforcement exit 2, `--github-output` keys only (no file lists), `-z --relative-to-cwd`, `--format args` per runner (Vitest refused exit 2), and a memory note: peak RSS of decoding the largest fixture you build, reported against `research/ci-select-command.md` 2. Worker effort: high.

## Every row

`pnpm run lint`, `pnpm run typecheck`, the touched tests on Node 26 and 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run <paths>`), each direct vitest run under `timeout 600`; `squeal status --wait 60000 <changed paths>`. Final message: decisions the spec did not settle, and every type change.
