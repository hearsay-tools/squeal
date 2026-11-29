# Open rows: Feature 013: Vitest runner

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/013-vitest-runner.md`.

## Feature 013: Vitest runner

Spec: `specifications/013-vitest-runner/spec.md`. Sections referenced as V1 to V10. No row was open at the split; new rows take `013-NN`. Candidates, none authorized: the spec's Known seams.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 013-04 design: a declared source change refreshes browser preparation (gh-60, [#60](https://github.com/hearsay-tools/squeal/issues/60)) | planned (the human, 2026-10-21, triage round 9, group B: last in its group) | `research/issue-60.md`; V1, V3, V5, V6, V8. After a declared source edit a browser project reports a current FAIL against old HTTP assets, since setup runs once. Weigh a refresh's cost against a stale current result. | `tasks/013-04/design.md` with the V sentences and the code row's tests; accepted by the human. |

| Task | Status | Scope | Done when |
|---|---|---|---|
| 013-11 investigate loaded Cezar navigation verdict with coverage | planned (review 0.1.347 N1, plausible risk; no timer increase accepted; coordinator 0bcb0e92, 2026-10-26) | 011 C10 Fidelity, 015 D8; `013-vitest-runner/reviews/0.1.347.md` N1. The same navigation assertion fails in two coverage-on batches and passes in one coverage-off batch; host load differs and the first failure preceded real Vitest 4 collection. Brief `tasks/013-11/brief.md`. | A bounded controlled comparison at one Cezar commit and worker width records route import and thread arrival, provider-load and collection cost. A proven verdict change gets its own repair; otherwise the report names the remaining uncertainty. |
| 013-12 hash resolved tsconfig.json files in Vitest environments | proposed (the human, 2026-11-23, from row 022-11 research; coordinator 6a4fb9f4; not authorized for implementation yet) | 013 V2, V5; `src/runners/vitest/environment.ts` (`environmentFiles`), `src/runners/node-test/graph/tsconfig.ts`; evidence `022-selection-strategy/research/runtime-hashing.md` section 4. Today Vitest environment hashes include no `tsconfig.json` at all (`touched.ts` restarts the instance on a touched tsconfig, while `environmentFiles` hashes none). Vite 8 (`vite:oxc` / rolldown) reads nearest `tsconfig.json`, `extends` chains (string, array, relative, package), and solution-style `references` for emit-affecting compiler options (`emitDecoratorMetadata`, `experimentalDecorators`, `jsx*`, `useDefineForClassFields`, `verbatimModuleSyntax`). Discover and hash those resolved tsconfig files (failing closed on broken JSONC) in Vitest project environments so tsconfig edits re-key affected tests. | Design and key-format impact settled; Vitest environments hash resolved `tsconfig.json` files and their `extends`/`references` chains; fixture tests prove toggling emit-affecting options re-keys tests and broken JSONC fails closed; `test/keys/key-format.test.ts` updated and review PASS. |
