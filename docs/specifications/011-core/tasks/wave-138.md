# Wave 138 (row 011-477): the named wait, the snapshot and the standing read the verdict module. Use /worker.

The human, 2026-12-01 (task 8e9f68fe, architecture recount; coordinator 66d49005, lane V). Design: `research/verdict.md` ("The module", decisions 4 and 6, "State reads, before and after"). After row 011-476 (0.1.711): `src/core/verdict/` exists and `src/cli/verdict.ts` delegates to it. Terms: `GLOSSARY.md`, section "Verdict".

Shape: slice. Harder row. Nothing a user sees changes: no text, exit code or JSON value of a pinned case moves, but for the two cases under "The one allowed change". Do not edit `docs/`, `package.json`, `plugins/*/dist`, `evals/`, `src/cli/wait/decide.ts`, `src/cli/wait/table.ts`, `src/cli/wait/status-table.ts`, `src/core/state/file-class.ts`, `src/core/commit-side/`, `src/cli/checks.ts`, `src/cli/run-group-base-verdicts.ts`, `src/cli/status-at-*.ts`, `src/cli/wait/reads.ts`, `src/cli/run.ts`, `src/cli/run-group-wait.ts` (row 011-478 owns those three). Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`. Finish with `pnpm run lint` and `pnpm run typecheck`. Files stay under about 300 lines.

Outcome: a named wait's last read and a named snapshot's one read each make one call for the files' answers and counts and one for the result, both in `src/core/verdict/`; the wait they return carries the result; the CLI prints it. `heldAsFiles` and `heldAsVerdict` are gone: a file whose asked run the daemon has not taken is the module's rule.

Read: `src/core/verdict/decide.ts`, `reads.ts`, `src/core/types/verdict.ts` (all); `src/cli/wait/named.ts:95-300`; `src/cli/wait/snapshot.ts:105-175`; `src/cli/wait/named-types.ts`; `src/cli/status-wait-paths.ts:58-80`; `src/cli/named-print.ts:248-316`; `src/cli/status-wait-lines.ts` (every `namedResult`, `namedCode`, `verdictCode` use); `src/cli/status-wait-ask.ts:255-290`; `src/core/status/standing.ts:95-200`; `test/verdict/` (all).

## The interface after this row

```ts
// src/core/types/verdict.ts
export interface FileAnswer { ...; readonly asked?: true }  // pending on its own request, not yet taken: no verdict word
/** The files' answers and the set's counts: what a read gives before the wait's end is known. */
export interface Answers { readonly files: readonly FileAnswer[]; readonly counts: FileVerdict; readonly gap: Verdict["gap"] }

// src/core/verdict/decide.ts
/** `untaken`: testFileIds whose asked run the daemon has not taken. Such a file of the reading is `pending` and `asked`, and is counted even when it is left out (the wait holds for it); one that is not among the reading's files is ignored. */
export function answersOf(reading: FullReading, untaken?: ReadonlySet<string>): Answers;
export function verdictOf(reading: FullReading, end?: ReadEnd, untaken?: ReadonlySet<string>): Verdict; // answersOf, then resultOf
```

`readNamedFiles` and the function `standingsOf` returns gain a last optional parameter `answers?: readonly FileAnswer[]`. With it, each file's `state` and `verdict` are taken from the entry with its `testFileId` (the rule is not applied again), and a file whose entry is `asked` returns exactly `{ testFile, state: "pending", standing: { kind: "asked" } }`, which is what `heldAsFiles` builds today. Without it (status's `Outstanding:` groups, existing tests) it calls `fileAnswer` as now.

`NamedWaitEnded` (`src/cli/wait/named-types.ts`) gains `readonly result: SelectionResult`. `namedResult(wait)` returns `wait.result`; `namedCode` its code. Nothing else of the wait's shape changes: `verdict` stays the `FileVerdict` (it is `answers.counts`), `files` stays `NamedFile[]`.

## Each state read is a moment: where each one is after

`test/verdict/read-moments.test.ts` must pass unedited. Add to it, FIRST and before any product edit (step 1), a recorded sequence for the two reads this row touches that it does not hold yet: a named wait that ends at its deadline with one file queued (so `standingAt` is `deadline - 1`), and a named wait with one asked, untaken run (seed as case 15 of `test/verdict/cases-waits.ts`). Record `options.now` calls too, as `"now"` entries in the same array, by wrapping the `now` you pass. Commit that pin green on today's code before step 2.

`src/cli/wait/named.ts`, the last read (today lines 240-300). The order of today, which must hold:

| # | Today | After |
|---|---|---|
| 1 | `const now = options.now()` | unchanged |
| 2 | `buildSnapshotWithReads(store, root, now)` | unchanged |
| 3 | `heldAsVerdict(readVerdict(store, id, held, fixed, reads), untaken)`: no state read; `listingMayChangeClosures` under its condition, over the HELD files' rows | `const answers = answersOf(readingOf(store, id, reads, selection.files, fixed, paused), new Set(untaken.map((e) => testFileId(e.testFile))))`. `paused` is the set of ids left for a pause: `readingOf` gives `listingMayChangeClosures` the rows of the files not left out, as today |
| 4 | `standingAt`, `namedReads` | unchanged |
| 5 | `readNamedFiles(store, id, root, selection.files, result.daemon, standingAt, undefined, namedReads)` then `heldAsFiles(standings, untaken)` | one call: the same arguments plus `answers.files` |
| 6 | `watch.lapse()` | unchanged, after 5 |
| 7 | in the returned literal, in this order: `withUnlisted(withPartial(selection, verdict, current), ...)` (it calls `options.now()`, `store.revisions.get` and `elapsed()`), `leftGroupsOf(root, leftForPause)` (reads the policy), `livenessOf(daemon)`, `lintField(lint, readLint)`, `asks.ends(store, id)` | the same literal in the same order. The result needs the final selection, so hoist ONLY `const selected = withUnlisted(withPartial(selection, answers.counts, current), ...)` to the line directly above the `return`, after `watch.lapse()` and `const outcome`: nothing reads between that line and the literal's first property today. Then `result: resultOf(answers.counts, endOf(...))` is a property of the literal; it is pure |

`endOf` is a small pure CLI helper (put it in `src/cli/status-wait-paths.ts`, beside `namedResult`, which it replaces the body of): it builds the `ReadEnd` from exactly what `namedResult` reads today: the outcome, `passReached(sync, counts.revision, !snapshot)`, `lapsed`, `lapseCovered`, whether a focused check failed (`anyFailed(focus.files)`), `selection.unmatched.length`, and the counts of `selection.paths` of kind `not-run` and `pending-discovery`, read from the FINAL selection (after `withUnlisted`).

`src/cli/wait/snapshot.ts` `readOnce` (today lines 155-171): `buildSnapshotWithReads`, then `snapshotFocus`, then `readVerdict(store, id, held, fixed, reads)`, then the literal, in which `leftGroupsOf` runs BEFORE `readNamedFiles`. After: `answersOf(readingOf(store, id, reads, selection.files, fixed, paused))` where `readVerdict` is; `withUnlisted(withPartial(selection, answers.counts, current, true))` takes no clock here and reads nothing, so it may be a `const` above the literal; `readNamedFiles(..., reads, answers.files)` stays a property of the literal after `leftGroupsOf`; `result` is a property after it.

The poll's reads (`readClasses`, twice when a file is left for a pause; `named.ts:126,155`; `snapshot.ts:118,136`) do not change in this row.

## Steps, each its own commit

1. The two new read-moment pins, green on today's code. Tests only.
2. Module: `FileAnswer.asked`, `Answers`, `answersOf`, `verdictOf`'s third parameter; rows in `test/verdict/decide.test.ts` for an untaken file that is stale, one that is unknown, one that is left out (counted, pending), one that is not in the reading (ignored). Standing: the `answers` parameter, with a test beside the standing tests that an `asked` entry gives the `asked` standing and that a passed entry's class is used as it is.
3. `named.ts`, `snapshot.ts`, `named-types.ts`, `status-wait-paths.ts`, `named-print.ts`, `status-wait-lines.ts` as above. Delete `heldAsFiles` and `heldAsVerdict` from `status-wait-ask.ts` (`heldOutcome` stays: it gates the wait engine). `test/verdict/today.ts` used them: it becomes a thin adapter over `answersOf` and `resultOf` with the same `Expected`, or is deleted with `today.test.ts` if `module.ts` now covers every case; say which.
4. Fixtures: every hand-built `NamedWait` in the tests gains `result`, built with `resultOf` or `verdictOf` from its own counts, not typed as a literal. List each file.

## The one allowed change

The human, 2026-12-01 ("Yes, count each file once"; design decision 6): a file whose asked run the daemon has not taken is classed once, as pending. Today `heldAsVerdict` subtracts the class the file had when the wait asked and adds one to pending, whatever the file is at the read. Two pinned cases change, and only their numbers:

- Case 16 (the untaken file reads `unknown` at the read): `byClass` goes from `{"current":1,"pending":1,"stale":-1,"unknown":1}` to `{"current":1,"pending":1,"stale":0,"unknown":0}`.
- Case 17 (the untaken file is left out of the counted files): today `testFiles` is 1 with `{"current":1,"pending":1,"stale":-1,"unknown":0}`. After: the untaken file is counted, so `testFiles` is 2 with `{"current":1,"pending":1,"stale":0,"unknown":0}`. Its result stays `none: pending`, code 3.

Edit those two expected values in their own commit, each with the comment `// 011-477: an untaken asked file is classed once, pending (design decision 6)`. The result word, the reason and the code of every case stay as pinned. If any other expected value under `test/verdict/` or in an existing test needs an edit, stop and report it: that is a finding, not a fix.

## Owns

`src/core/verdict/decide.ts`, `src/core/types/verdict.ts`, `src/core/status/standing.ts` (the `answers` parameter), `src/cli/wait/named.ts`, `src/cli/wait/snapshot.ts`, `src/cli/wait/named-types.ts`, `src/cli/status-wait-paths.ts`, `src/cli/named-print.ts`, `src/cli/status-wait-lines.ts`, `src/cli/status-wait-ask.ts` (the two deletions), `src/cli/no-verdict-lines.ts` if it calls `namedResult`, tests under `test/verdict/`, and the `result` member of hand-built waits in existing tests.

## Done when

- `timeout 600 pnpm exec vitest run test/verdict` passes; `read-moments.test.ts` unedited but for the two added sequences of step 1, which did not change after step 1; `lines.test.ts` unedited.
- `grep -rn "heldAsFiles\|heldAsVerdict" src` finds nothing; `grep -rn "selectionResult\|readVerdict" src/cli/wait/named.ts src/cli/wait/snapshot.ts src/cli/status-wait-paths.ts` finds nothing.
- `timeout 600 pnpm exec vitest run test/cli/selection-result.test.ts test/cli/named-unlisted-verdict.test.ts test/cli/named-snapshot-reads.test.ts test/cli/named-partial-selection.test.ts test/cli/status-wait-ask.test.ts test/cli/status-wait-ask-race.test.ts test/cli/status-wait-ask-scheduler.test.ts test/cli/status-wait-paths.test.ts test/cli/status-wait-deadline.test.ts test/cli/status-wait-returning-run.test.ts test/cli/wait-again.test.ts test/cli/wait test/status test/presence/reads.test.ts` passes; the only edits to those files are the `result` member of hand-built waits. The same on the floor Node for `test/verdict` (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`).
- `squeal status --wait 60000 src/cli/wait/named.ts src/cli/wait/snapshot.ts src/cli/status-wait-paths.ts src/core/status/standing.ts src/core/verdict/decide.ts` reports no failure; report pending or unknown files as such.
- Lint and typecheck pass.

Final message: for each row of the two moment tables, the line that makes the read now; the two new recorded sequences, and that they are equal before and after; every existing test file you edited and the one kind of edit in it; the expected values you changed under "The one allowed change", before and after; the checks with their real output.
