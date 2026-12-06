# Wave 43: `runtimeFiles[].createdByRun` for run-created runtime files (row 026-111)

Coordinator a3bdc5e5, 2026-12-06. Use /worker.

**Outcome.** A `runtimeFiles` rule may declare `"createdByRun": true` (optional boolean, default `false`). Missing declared paths apply to the key without entering `missing` or causing tentative/unverified missing conflicts, so a fresh worktree's first run stores in one pass and can adopt stored/CI passes. If any applied `createdByRun` path is still missing or not a regular file when a completed run ends, Squeal stores nothing (in both scheduler and `squeal code`) and marks the file `unknown` naming the path(s) with no re-run. Relevant policy and setup docs are updated across all plugin copies.

**Read.** Spec 026 D28.3 and `status.md` (amendment 2026-12-06), `docs/vision.md`, `docs/styleguide.md`, `src/core/keys/runtime-files.ts`, `src/core/keys/runtime-applied.ts`, `src/core/daemon/policy-runtime.ts`, `src/core/scheduler/{keying,store-decision,record-tier,runtime-moved,tiers}.ts`, `src/core/run-evidence/{run-evidence,sources,reason}.ts`, `src/core/code/gate/keep-expected.ts`, `src/core/status/{runtime-files,import-missing}.ts`, `test/keys/key-format.test.ts`, and `test/harness/setup-skill.test.ts`.

**Shape.** Slice, test first.

**Seam.**
1. **Policy & types:** add `readonly createdByRun?: boolean` to `RuntimeFileRule` (`src/core/types/policy.ts`), validate in `src/core/daemon/policy-runtime.ts` (optional boolean; reject non-boolean; omit when absent/false so normalized rules stay clean), include it in `runtimePolicySignature` (`src/core/keys/runtime-applied.ts`), and carry `createdByRun` (or check helper) in `RuntimeFiles` (`src/core/keys/runtime-files.ts`). Overlap rule: a path is `createdByRun` for `ref` only when every matching rule naming that path declares `createdByRun: true`.
2. **Keying:** in `RuntimeFiles.classify`, when a path is `createdByRun` for `ref` and `entry === "missing"`, apply it (`paths.push(path)`), do NOT add to `missing`, and do NOT treat `missing` as a conflict for `tentative` or `!verified` readers (unverified closure still sets `runner closure is unverified` via line 104 when `!verified`; non-regular entries like directories or symlinks still conflict). Existing steady-state keys must stay byte-identical (`KEY_FORMAT_VERSION` unchanged).
3. **End-of-run soundness check (scheduler + `squeal code`):** add a single owner helper on `RuntimeFiles` / `WorktreeKeys` that inspects applied `createdByRun` paths for `ref` on disk at run end (`lstatSync`, regular file check, same `entryReason` as `classify`). Pass it through `tierEnd` / `TierEnd` (`store-decision.ts`) and `run-evidence` (`sources.ts` `runtimeAtEnd` + `run-evidence.ts` `keepDecisions` / `reason.ts`):
   - In `storeDecision`, if any applied `createdByRun` path is still missing or not a regular file at run end, return a decision that stores nothing and marks the file `unknown` in `record-tier.ts` naming the missing/non-regular path(s), with NO automatic re-run.
   - In `runtimeAtEnd` (`src/core/run-evidence/sources.ts`), also treat a change in `createdByRun` for `ref` (or a `createdByRun` path missing/non-regular at run end) as not keepable so `squeal code` never stores a pass when the flag flipped mid-run or the run failed to create the file.
   - Check `src/core/ci/export-parts.ts` and `src/core/status/{runtime-files,import-missing}.ts` for any assumptions about `missing` / `createdByRun` and update if needed.
4. **Docs & skill references:** update all four identical `policy.md` files (`plugins/{claude-code,antigravity,codex-runtime,pi}/skills/squeal/references/policy.md`) and all three identical `setup/SKILL.md` files (`plugins/{claude-code,antigravity,codex-runtime}/skills/setup/SKILL.md`) to document `createdByRun`.

**Owns.**
- `src/core/types/policy.ts`, `src/core/daemon/policy-runtime.ts`, `src/core/keys/{runtime-files,runtime-applied}.ts`
- `src/core/scheduler/{keying,store-decision,record-tier,runtime-moved,tiers}.ts` (and minimal caller plumbing if `tierEnd` signature gains a parameter)
- `src/core/run-evidence/{run-evidence,sources,reason}.ts`, `src/core/code/gate/{keep-expected,stored}.ts`, `src/core/ci/export-parts.ts`, `src/core/status/{runtime-files,import-missing}.ts` (only as needed)
- `plugins/{claude-code,antigravity,codex-runtime,pi}/skills/squeal/references/policy.md`
- `plugins/{claude-code,antigravity,codex-runtime}/skills/setup/SKILL.md`
- Tests under `test/daemon/`, `test/keys/validity/cases/`, `test/scheduler/`, `test/run-evidence/`, `test/status/`, `test/shared/`, `test/harness/`.

**Leave alone.** `docs/board/**`, `docs/specifications/**`, `package.json`, `plugins/*/dist/**` (do NOT run `pnpm run build` in the worker tree).

**Done when.**
- Every case below has automated tests (TDD, failing before the change):
  1. Policy validation accepts `createdByRun: true|false`, rejects non-booleans, and `runtimePolicySignature` reflects it; overlapping rules require all matching rules naming a path to set `createdByRun: true`.
  2. Declared `createdByRun` file missing at start, created by the run: **one** run stores PASS current at the steady-state key, and a narrow `squeal run <group> <path> --wait` resolves with exit 0 on the first run.
  3. Declared `createdByRun` file still missing (or a directory/symlink) at run end: stores nothing, marks the file `unknown` naming the path(s), and does **not** re-run.
  4. Undeclared (`createdByRun` absent/`false`) file appearing mid-run: `026-110` discard + re-run unchanged; undeclared missing file: `026-106` separate key unchanged.
  5. Declared `createdByRun` file missing at start adopts another worktree's / CI stored pass (including tentative dormant lookup); a directory or symlink in its place still conflicts.
  6. Cache-expiry / rewrite mid-run: recreated stores; deleted and not recreated becomes `unknown`.
  7. Flipping `createdByRun` mid-run (both in daemon policy reload and in `squeal code` `runtimeAtEnd`): result is not stored / kept.
  8. `test/keys/key-format.test.ts` passes with `KEY_FORMAT_VERSION` unchanged (every changed line on the validity path covered by `test/keys/validity/cases/`).
  9. `test/run-evidence/table.test.ts`, `test/run-evidence/keeper.test.ts`, `test/harness/setup-skill.test.ts`, `test/scheduler/runtime-files*.test.ts`, `test/scheduler/woken-runtime-missing.test.ts`, `test/scheduler/dormant-listing-runtime.test.ts`, `test/shared/import-runtime-missing.test.ts`, `test/status/runtime-file-lines.test.ts`, `test/status/import-missing-key.test.ts` all pass.
- Lint (`pnpm run lint`), typecheck (`pnpm run typecheck`), and `squeal status --wait 60000 <changed paths>` pass. No `pnpm run build` in the worker tree.
- Note for benchmark (`docs/process.md` 6c): if scheduler/keying code changed, coordinator will check `@scheduler` bench or document why no cell exercises `createdByRun`.
- Final message lists any decisions the spec did not settle and any type changes.
