# Wave 29 (rows 020-71, 020-72): card 4, both gate drivers onto the session's entry points. Use /worker.

The human, 2026-11-30 (task 8e9f68fe: implement all Strong cards; coordinator ff9429e9). Two rows, side by side. Design: `research/gate-session.md`; read "Decisions", "The module" (the types are the contract: copy them), "The drivers after", "The moments". On your base: the pins of row 020-69 (`test/cli/code-gate-moments.test.ts`, `code-gate-files-moments.test.ts`, `test/code/gate/collect-prerun.test.ts`) and the moved pieces of row 020-70 (`src/core/code/gate/with-stores.ts`, `durations.ts`, `session-env.ts`, `run-log.ts`, `run-times.ts`; `src/cli/code-gate-runners.ts`).

Both rows: nothing a user sees changes. No stderr or stdout line or its order, exit code, JSON field, budget or timing rule, kept result or key. The pins and every existing gate and proof test pass unchanged; if an expectation seems to need an edit, stop and ask. Every moment today's driver reads a store, the clock or the environment, or prints, stays where it is relative to the others: before you move a line, find it in the design's "The moments" list and keep its place. This lane's last card had three candidates fail a first review on exactly that (an order, a second store read, a second clock read).

Shared file: `src/core/code/gate/session.ts` holds the types and both entry points' signatures. Row 020-71 creates it with every type of the design's "The module" block and exports `gateAtBase`; row 020-72 adds `gateFilesAt` to it. To let both run side by side: each row puts its entry point's BODY in its own file (`session-base.ts`, `session-files.ts`) and row 020-72 writes the files-only types it needs (`FilesAsk`, `FilesEvent`, `FilesRun`, and `GateEvent` if 020-71 has not landed it) in `session-files.ts`, exactly as the design gives them; the coordinator merges the two into `session.ts` at integration. Neither row edits the other's driver or body file.

Do not edit `docs/`, `package.json`, `plugins/`, `src/core/code/gate/collect.ts`, `stored.ts`, `keep*.ts`, `evaluate.ts`, `report.ts`, `src/cli/code-gate-relaunch.ts`, `src/cli/code-gate-prerun.ts` (its `preRunOptions` and `estimateOptions` go in row 020-73, not now: call them from where the session needs today's callbacks). Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`. Finish with `pnpm run lint` and `pnpm run typecheck`. Files under about 300 lines.

## 020-71: `squeal code --base` on `gateAtBase`

Shape: slice. Harder row.

Outcome: `gate()` in `src/cli/code-gate.ts` states its ask, gives a listener and a report function, and makes one call; the base policy, the scope, the durations, the stores, the collector and the keep are the session's.

Read: `src/cli/code-gate.ts` (all), `src/cli/code-gate-prerun.ts:110-145` and `:265-285` (`preRunOptions`, `estimateOptions`: how the selection, the whole projects and the estimate are told today), `src/core/code/gate/with-stores.ts` (`collectWithStores`), `src/cli/code-gate-relaunch.ts:170-187` (`runAsChild`: read only), `test/cli/code-gate-keep-early.test.ts` (the pin of "keep after the report").

First edit: create `src/core/code/gate/session.ts` with the design's types (`GateRunners`, `BaseAsk`, `GateEvent`, `BaseEvent`, `BaseRun`, `BaseOutcome`) and the signature `gateAtBase<R>(ask, listen, report)`, and `src/core/code/gate/session-base.ts` with its body: the lines of `gate()` from `inventoryOf` (the merge base, the base policy, the changed set) through `collectWithStores(...)` and its error handling, moved as they are, with each callback the driver passes today turned into one `listen` call with the matching event (`note`, `policy-problem`, `selected`, `estimated` carrying the whole projects, `prepare-output`, `overran`, `teardown`). Typecheck, commit. Then make `gate()` call it.

What must hold, each a line of the design:
- `gateAtBase` resolves `{ refused, usage }` with today's exact text for a base ref that does not resolve, a scope error, a collector usage error and any other collector setup error; the driver prints it through its `fail`. Other errors reject, as today.
- The session calls `report(run)` itself, after the runs and with `changed`, `policy`, `evidence`, `runMs` (today's `durationsMs`) and `logRetention`; only after `report` returned does it resolve `{ reported, keep }`. The driver does `afterReport.push(outcome.keep)` and returns `outcome.reported`, so the keep still runs where it runs today (after the `--json` child has sent its report). When `report` throws, the session runs the keep and rethrows.
- The durations store closes where it closes today: after the collector, before `report` is called.
- The words stay in the CLI: a new `src/cli/code-gate-told.ts` holds `baseWords(stderr, teardowns)`, one exhaustive switch from a `BaseEvent` to today's text, calling the existing text functions (`preRunText`, `wholeProjectText`, `estimateText`, `overrunText`); `rerunCommand` is a function in the ask because its words reach the JSON report.
- `src/core/code/gate/session*.ts` imports nothing from `src/cli` and no runner's folder.

Owns: `src/core/code/gate/session.ts`, `session-base.ts`, `src/cli/code-gate.ts`, `src/cli/code-gate-told.ts`, `test/code/gate/session-events.test.ts` (the base entry's cases). Leave alone `src/cli/code-gate-files.ts` and `session-files.ts` (row 020-72).

Done when:
- `grep -cE "collectWithStores|loadBasePolicy|resolveScope|storedDurations" src/cli/code-gate.ts` is 0.
- `test/code/gate/session-events.test.ts` pins, with fake adapters and a scratch repository, the kinds and order of the base entry's events for a plain run, a run with a `prepare`, an overrun and a refusal, and that `keep` is obtainable only after `report` ran (a call log: `report`, then `keep`).
- `test/cli/code-gate-moments.test.ts` passes unchanged, and so do `test/cli/code-gate.test.ts`, `code-gate-prerun.test.ts`, `code-gate-estimate.test.ts`, `code-gate-setup.test.ts`, `code-gate-keep.test.ts`, `code-gate-keep-early.test.ts`, `code-gate-stored.test.ts`, `code-gate-parts.test.ts`, `code-gate-prepare.test.ts`, `code-gate-teardown.test.ts`, `code-gate-log.test.ts`, `code-gate-relaunch.test.ts`, `code-gate-json-stdout.test.ts`, `code-gate-scope.test.ts`, `code-gate-exceptions.test.ts` (once directly with `timeout 600`).

Final message: the exported names, where each of today's callbacks became an event, the moments you had to place with care and how you checked each, the checks with their real output.

## 020-72: the files-only gate run on `gateFilesAt`

Shape: slice.

Outcome: `runGateFiles` in `src/cli/code-gate-files.ts` states its ask, gives a listener, and makes one call; the environment hold, the base policy, the scope, the durations, the stores, the collector and the keep are the session's.

Read: `src/cli/code-gate-files.ts` (all), `src/core/code/gate/session-env.ts`, `with-stores.ts`, `src/cli/status-at-run-child.ts:80-130` (the one caller: read only), `test/cli/code-gate-files-moments.test.ts`.

First edit: create `src/core/code/gate/session-files.ts` with the files-only types of the design and `gateFilesAt(ask, listen)`, its body the lines of `runGateFiles` and `gateFiles` from the environment check through the keep and the close, moved as they are, with `note` and `output` and today's `progressHooks` callbacks turned into `listen` calls (`policy-problem`, `note`, `prepare-output`, `run-ended`, `keep-decided`). Typecheck, commit. Then make `runGateFiles` call it and map the result to today's `GateFilesResult`.

What must hold:
- The environment hold wraps everything from before the base policy is read until after the keep, and the two rejections keep their texts with the `runGateFiles:` prefix.
- With `store: false` nothing opens the stores and nothing is kept; the answer has no `kept` or `notKept`.
- The keep runs before the call resolves; the durations store closes after the keep (this differs from the base run, on purpose: it is today's order).
- A files-only run registers no `selected`, `estimated`, `overran` or `teardown`: it must not compute the selection summary. The listener's type, `FilesEvent`, has no such kind.
- The completion record (`progressHooks` today) is built by the driver from `run-ended` and `keep-decided` events; `fileRun` and the answer's shape stay in the driver.

Owns: `src/core/code/gate/session-files.ts`, `src/cli/code-gate-files.ts`, the files entry's cases in a new `test/code/gate/session-files-events.test.ts`. Leave alone `src/cli/code-gate.ts`, `session.ts`, `session-base.ts` (row 020-71).

Done when:
- `grep -cE "collectWithStores|loadBasePolicy|resolveScope|storedDurations|withEnvironment" src/cli/code-gate-files.ts` is 0.
- `test/code/gate/session-files-events.test.ts` pins the kinds and order of the files entry's events with `store` on and off, that `process.env` holds the ask's environment at each adapter call and is restored after, and that a `selected` event does not exist for this entry (`@ts-expect-error`).
- `test/cli/code-gate-files-moments.test.ts` passes unchanged, and so do `test/cli/code-gate-files.test.ts`, `code-gate-files-environment.test.ts`, `code-gate-files-env.test.ts`, `proof-green-review.test.ts`, `proof-load-retry.test.ts`, `proof-rereview.test.ts`, `proof-review.test.ts`, `proof.test.ts` (once directly with `timeout 600`).

Final message: the exported names, where each callback became an event, the moments you placed with care, the checks with their real output.
