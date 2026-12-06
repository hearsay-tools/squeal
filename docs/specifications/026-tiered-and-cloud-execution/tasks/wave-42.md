# Wave 42: a run whose runtime files appeared mid-run runs again instead of ending with nothing (row 026-110)

Coordinator bca686cf (parent task db598f09), 2026-12-06. Use /worker.

**Outcome.** A completed run that stored nothing because a file's runtime-file identity moved during the run (`store-decision.ts` `runtimePolicy` branch, `kind: "environment"`) re-queues that file at its new key, and after 3 such runs in a row marks it `unknown` with a reason; it never ends with no result, no queue entry and no state, so `squeal run <group> <path> --wait` waits for the re-run instead of exiting 3.

**Read.** `research/browser-group-zero-results.md` (the causal chain, fix F1), spec 026 D28.3 and row 026-106 in `docs/board/archived/026-tiered-and-cloud-execution.md` (missing runtime files enter the identity), spec 001 D5 and task 003-43 (environment growth re-runs).

**Shape.** Slice, test first.

**Seam.** `src/core/scheduler/record-tier.ts:192-194` pushes the file to `record.grewEnvironment`, which only `settleEnvironment` drains (`:295`, then `rerunGrown`), and that runs only when `environmentGrowth` returned a value; a Vitest run's never does. First edit offered as a lead: give the runtime-identity case its own decision kind in `store-decision.ts` (it is checked before unstable and first-seen at `:169-171`) and drain it in `endRecord` through the ledger's existing re-queue and consecutive-discard counting (`ledger.ts` `MAX_DISCARDS`, as `rerunFirstSeen` does), with a reason naming the runtime files that appeared. Keep the 003-43 environment path as it is.

**Owns.** `src/core/scheduler/{record-tier,store-decision}.ts`, the ledger re-run helper it needs, new tests under `test/scheduler/`. **Leave alone:** `src/core/runner-host/remote/lane*.ts` and `runner.ts` (row 026-109, coordinator d725e02b), `src/core/keys/observed.ts`, `first-observation.test.ts` pins.

**Done when.**
- New `test/scheduler/runtime-files-appear-mid-run.test.ts` (`openHarness` with `runtime-files-fixture.ts`): a runtime file missing at start that the test writes ends the first run with the file queued (not `unknown`, not without state); the second run stores PASS and reads current at the new key; a narrow `squeal run <group> <path> --wait` style request resolves to that PASS.
- Three runs in a row that each move the identity leave the file `unknown` with a reason naming the paths.
- The pins of `runtime-files*.test.ts`, `environment-growth*.test.ts`, `first-observation.test.ts` and `woken-runtime-missing.test.ts` still pass (`squeal status --wait 60000 <changed paths>`).
- Lint, typecheck; `test/harness/work-per-call.test.ts` if a hook path gains store calls. No build in the worker tree.
- Final message: decisions the spec did not settle, any type change.
