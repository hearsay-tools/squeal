# Wave 30 (row 020-73): card 4, one sequence and a narrower collector. Use /worker.

The human, 2026-11-30 (task 8e9f68fe: implement all Strong cards; coordinator ff9429e9). One row, one worker, four commits in the order below. Design: `research/gate-session.md`; read "Decisions" 3 and 4, "The module", "Where each rule lives", "Counts that must move". On your base: `src/core/code/gate/session.ts` (types, `gateAtBase`, `gateFilesAt`), `session-base.ts` (`runBaseSession`), `session-files.ts` (`runFilesSession`), and the pins of rows 020-69, 020-71 and 020-72.

Shape: slice. Harder row.

Nothing a user sees changes. No stderr or stdout line or its order, exit code, JSON field, budget or timing rule, kept result or key. Every moment today's code reads a store, the clock or the environment, or prints, stays where it is relative to the others. The rule that failed four of this lane's five first reviews: **an absent callback today is work not done**. `selected` absent means the selection summary is not computed (it reads closures inside the budget); `overran` absent means `FileProgress` sets no timer (`progress.ts:74`); `teardown` absent is not given to the runners; `ran` absent means `keeping` is false. After your change every one of those branches takes the same side for both entry points as it does today. If a pin or an existing test seems to need a changed expectation, stop and ask.

Outcome: `CollectOptions` is no longer a kit of callbacks: its eight progress callbacks are one `tell`, its three store members are one `sources`; both entry points run one `runSession`; the stream's order is checked in one place.

## Commit 1: one `tell`

Read: `src/core/code/gate/collect.ts` (all), `steps.ts`, `lanes.ts:255-285`, `progress.ts:40-95`, `runners.ts:40-135`, `with-stores.ts`, `stored.ts:95-150`.

First edit: create `src/core/code/gate/events.ts` and move `GateEvent` and `KeepDecided` there from `session.ts` (every importer imports them from `events.ts`; no re-export). Add to it:

```ts
/** The kinds one run's listener owns, and the listener. The collector does no work for a kind outside `kinds`. */
export interface GateTell {
  readonly kinds: ReadonlySet<GateEvent["kind"]>;
  readonly to: (event: GateEvent) => void;
}
/** The callback for one kind, or undefined when this run's listener does not own it. */
export function hears<K extends GateEvent["kind"]>(
  tell: GateTell | undefined,
  kind: K,
): ((event: Extract<GateEvent, { kind: K }>) => void) | undefined;
```

Then in `CollectOptions` replace `note`, `output`, `selected`, `estimated`, `ended`, `decided`, `overran` and `teardown` with `readonly tell?: GateTell`. At each place one of the eight is read today, read `hears(options.tell, "<kind>")` and adapt its arguments to the event (`selected` carries `summary` and `changed`, which the collector already holds; `estimated` carries `estimates`, `leftSeconds`, `budget` and `wholeProjects`, taken from the selection summary inside the collector, so `let whole` in `session-base.ts` goes; when `selected` is not owned, `wholeProjects` is `[]`, as today). Keep each `=== undefined` branch as it is. Types that are not `CollectOptions` and take a `note` or a `decided` of their own (`KeepOptions`, the store opener, `parts.ts`, `run-log.ts`) keep them: `collectWithStores` gives them `hears(tell, "note")`. The two sessions build the value: the base entry's kinds are those of `BaseEvent` minus `policy-problem`; the files entry's are `note`, `prepare-output`, `run-ended`, `keep-decided`.

Tests that build a `CollectOptions` with callbacks (`test/code/gate/collect*.test.ts`, `collect-fixture.ts`, `lanes-kit.ts`, `lanes-stored-rerun.test.ts`) change mechanically: add one helper to `test/code/gate/collect-fixture.ts`, `tellOf(callbacks)`, that takes today's callback names and returns a `GateTell` whose `kinds` are exactly the callbacks given. Their expectations do not change.

## Commit 2: one `sources`

In `collect.ts`:

```ts
export interface GateSources {
  /** The evidence known without a run: the parts, then the stores. */
  readonly stored: StoredEvidence;
  /** Present only when the stores opened: their left-out lookup and their keep queue (rule 3). */
  readonly stores?: { readonly leftOut: StoredEvidence; readonly ran: (run: GateRun) => Promise<void> };
}
```

`CollectOptions` loses `stored`, `leftOutStored` and `ran` and gains `readonly sources?: GateSources`. `keeping` is `options.sources?.stores !== undefined`. Only `collectWithStores` builds the value in `src/` (from `fromParts` and the store opener, in today's order: `with-stores.ts:116-125`); tests build it through a `sourcesOf` helper in `collect-fixture.ts`.

## Commit 3: one `runSession`, and `orderedStream`

Create `src/core/code/gate/session-run.ts`. `orderedStream(listen)` returns a listener that passes every event on and throws `Error("gate session: <kind> after <kind>")` the first time a ranked kind arrives after a higher one; ranks: `selected` 1, `estimated` 2, `prepare-output` 3; every other kind is unranked. Both entry points wrap their listener with it. Then move what `runBaseSession` and `runFiles` share into one `runSession(plan)`: the base policy with its problems told, the scope, the durations store, the collector's options, the collect (with the stores, or without when the files entry's `store` is off), and the close of the durations store. Each difference between the two is a named member of the plan, not a test of which entry called: the changed set, the kinds, whether the stores open, the parts, and **when the durations store closes** (base: after the collector and before `report`; files: after the keep). `session-base.ts` and `session-files.ts` keep only what is theirs (the refusals and `report` then `keep`; the environment hold and the keep before resolving).

## Commit 4: the leftovers

Delete `preRunOptions` and `estimateOptions` from `src/cli/code-gate-prerun.ts` (no caller is left; `rerunCommand` in the ask is built where it is today) and the cases of `test/cli/code-gate-prerun-text.test.ts` that call `preRunOptions`, naming each deleted case and the session test that covers it in your final message.

## Limits

Owns: `src/core/code/gate/collect.ts`, `steps.ts`, `lanes.ts`, `with-stores.ts`, `session*.ts`, `events.ts`, `src/cli/code-gate-prerun.ts`, `src/cli/code-gate-told.ts` and `code-gate-files.ts` (import lines only), the tests named above, and new cases in `test/code/gate/session-events.test.ts` (or a new file beside it) for `orderedStream`. Do not edit `docs/`, `package.json`, `plugins/`, `keep*.ts`, `evaluate.ts`, `report.ts`, `stored.ts` beyond a type's name, `src/cli/code-gate-relaunch.ts`, or any test through `codeGateCommand`, `runGateFiles`, `prove()` or the real CLI. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 900 pnpm exec vitest run <explicit paths> --maxWorkers=4`. A test that starts a real runner takes `{ timeout: 120_000 }` and a line in `test/version-sensitive.txt`. Finish with `pnpm run lint` and `pnpm run typecheck`. Files under about 300 lines.

## Done when

- `CollectOptions` has at most 17 members, `tell` and `sources` among them, and at most 6 of them are functions; give the list.
- `grep -rn "CollectOptions" src/cli` prints nothing but comments; `grep -rn "preRunOptions\|estimateOptions" src test` prints nothing; `grep -n "let whole" src/core/code/gate/*.ts` prints nothing.
- `runBaseSession` and `runFilesSession` each call `runSession` once, and neither calls `loadBasePolicy`, `resolveScope`, `storedDurations`, `collectWithStores` or `collectEvidence` itself.
- A test shows `orderedStream` throws on `estimated` then `selected`, and on `prepare-output` then `estimated`, and passes a `note` anywhere.
- Unchanged and passing, once directly with the timeout: `test/cli/code-gate-moments.test.ts`, `code-gate-files-moments.test.ts`, `test/code/gate/session-events.test.ts`, `session-outcomes.test.ts`, `session-files-events.test.ts`, `test/cli/code-gate.test.ts`, `code-gate-prerun.test.ts`, `code-gate-estimate.test.ts`, `code-gate-keep-early.test.ts`, `code-gate-prepare.test.ts`, `code-gate-teardown.test.ts`, `code-gate-stored.test.ts`, `code-gate-parts.test.ts`, `code-gate-files.test.ts`, `code-gate-files-environment.test.ts`, `test/version-sensitive.test.ts`; and every `test/code/gate/collect*.test.ts` and `lanes*.test.ts` with their expectations as they were.

Final message: the member list of `CollectOptions` before and after; for each of the eight callbacks, the line where its absent branch is and which side each entry takes; the plan's members; the deleted test cases and what covers each; the checks with their real output.
