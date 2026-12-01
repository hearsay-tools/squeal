# Wave 141 (row 011-478): the run waits and the remaining class sites read the verdict module. Use /worker.

The human, 2026-12-01 (task 8e9f68fe, architecture recount; coordinator 66d49005, lane V). Design: `research/verdict.md` ("The module", "Counts that must move"). After row 011-477: the named wait and the snapshot read `src/core/verdict/`. This row moves the last callers and empties `src/cli/verdict.ts` of everything that decides. Terms: `GLOSSARY.md`, section "Verdict".

Shape: slice. Nothing a user sees changes: no text, exit code or JSON value moves. Do not edit `docs/`, `package.json`, `plugins/*/dist`, `evals/`, `src/cli/wait/decide.ts`, `src/core/state/file-class.ts`, `src/core/commit-side/`, `src/cli/checks.ts`, `src/cli/run-group-base-verdicts.ts`, `src/cli/status-at-*.ts`; in `src/cli/wait/table.ts`, `status-table.ts` and `synced.ts` only an import line. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`. Finish with `pnpm run lint` and `pnpm run typecheck`. Files stay under about 300 lines.

Outcome: no function under `src/cli` computes a file's class, a set's counts, a result word or an exit code for a status wait or a run wait; each calls `src/core/verdict/`. `src/cli/verdict.ts` holds words (`noVerdictText`, `failuresText`, `gapText`), the selection's helpers (`fixedSelection`, `selectionPartial`, `withPartial`, `unsynced`) and `holdOfWait`, and re-exports nothing.

Read: `src/core/verdict/decide.ts`, `reads.ts`, `src/core/types/verdict.ts`; `src/cli/verdict.ts` (all); `src/cli/wait/reads.ts:90-170`; `src/cli/run.ts:210-295`; `src/cli/run-group-wait.ts:80-140`; `src/cli/setup/repo.ts:140-155`; `src/cli/status-wait-ask.ts:120-180`; `src/cli/status-wait-settled.ts:95-117`; `src/core/status/standing.ts` (`pauseOnlyIds`); `test/verdict/` (all).

## Each state read is a moment: none moves

Every replacement below is the same store calls in the same order. Before any product edit (step 1), add to `test/verdict/read-moments.test.ts`, or to a new `test/verdict/read-moments-run.test.ts` if that file would pass 300 lines, the recorded call sequence (the same recorder; `options.now` or `io.now` calls as `"now"`) of: (f) a `squeal run <group> --wait` that ends with its files settled, through its reads (`src/cli/wait/reads.ts`, the `group` case: `classes`, `hold`, `verdict`, `install`, `daemon`); (g) `squeal run --all --wait` at its end (the `checkpoint` case: `end`, `revision`, `hold`, `verdict`). Use the fixtures the existing run-wait tests use (`test/cli/run-all-verdict.test.ts`, `test/cli/run-group-wait*.test.ts`, `test/cli/wait/`): find the smallest one. Commit them green on the code as it is; they may not change afterwards.

| Site today | After | Reads |
|---|---|---|
| `readClasses(store, id, files, fixed)` in `src/cli/wait/named.ts` (two), `wait/snapshot.ts` (two), `wait/reads.ts` (`classes`), `run.ts:289` | `countsOf(readSelected(store, id, files, fixed))` | the same three, same order |
| `readVerdict(store, id, files)` in `wait/reads.ts` (two `verdict` fields), `setup/repo.ts:150` | `verdictOf(readCounted(store, id, files)).counts` | the same three, same order. Never `readingOf` here: these sites have no snapshot rows |
| `verdictCode(v)` in `run.ts`, `run-group-wait.ts` | `codeOf(v)` | none |
| `fileClassOf(row, own)` at `status-wait-ask.ts:137` and `:170`, `status-wait-settled.ts:113`, `standing.ts` `pauseOnlyIds` (`own` is a list of `KnownState`, a global setup's among them when one sits at the file's path) | `classFrom(row, own)`, new in `src/core/verdict/decide.ts`: `fileAnswer(row, tallyOf(own.filter((s) => s.check.kind !== "setup"))).state`. `pauseOnlyIds` reads `own.some((s) => s.pendingPhase === "running")` on the next line: leave that line as it is | none: the states were read before |

`classFrom` is the one rule "a global setup's result is never a test file's" (design decision 3) at the last four sites; it changes nothing unless a global setup's state sits at a listed test file's path. Add its rows to `test/verdict/decide.test.ts`: with and without a setup state among `own`.

## Steps, each its own commit

0. A repair from the coordinator's read of row 011-477: `src/core/verdict/decide.ts` has a local `fileId` that repeats `testFileId`'s encoding (`src/core/keys/reverse-index.ts`), so the rule is written twice. Give `FileRead` (`src/core/types/verdict.ts`) a member `readonly id: string`, "its `testFileId`", set in `buildReading` (`src/core/verdict/reads.ts`, which computes it already); `answersOf` reads `file.id`; delete `fileId` from `decide.ts`. The builder in `test/verdict/decide-fixture.ts` sets `id` with `testFileId`. No expected value changes. `decide.ts` still imports nothing from `node:` and no store.
1. The two run-wait read-moment pins, green on the code as it is. Tests only.
2. `classFrom` with its table rows; the four class sites.
3. The callers of `readClasses`, `readVerdict`, `verdictCode`: the table above.
4. Empty `src/cli/verdict.ts`: delete `readClasses`, `readVerdict`, `selectionResult`, `SelectionRead`, and the re-exports of the types, `verdictCode` and `resultCode`; delete the re-exports of `NamedVerdict` and `WorktreeReads` from `src/core/status/standing.ts`. Every importer under `src/` and `test/` names the core file (`src/core/types/verdict.ts`, `src/core/verdict/decide.ts`, `reads.ts`). In `src/cli/wait/table.ts`, `status-table.ts`, `synced.ts`, `named-types.ts`: the import line only.
5. Tests move: the table of `test/cli/selection-result.test.ts` ("selectionResult (row 011-206)", its `it.each` and the focused case) is deleted there once you have checked, row by row, that `test/verdict/decide-result.test.ts` holds each row with the same expected word; list any row it lacked and add it. The command-level tests of that file stay. `test/cli/verdict-empty.test.ts` becomes `test/verdict/reads.test.ts` over `readSelected`, `readCounted` and `countsOf` with the same expected values (`git mv`, then edit). Other tests that call `readVerdict`, `readClasses` or `verdictCode` change the call only, to the table's right-hand side: list each file.

## Owns

`src/cli/verdict.ts`, `src/cli/wait/reads.ts`, `src/cli/run.ts`, `src/cli/run-group-wait.ts`, `src/cli/setup/repo.ts`, `src/cli/status-wait-ask.ts` (the two class sites), `src/cli/status-wait-settled.ts` (its class site), `src/core/status/standing.ts` (`pauseOnlyIds`' class site and the re-exports), `src/core/verdict/decide.ts` (`classFrom`), the two poll calls in `src/cli/wait/named.ts` and `wait/snapshot.ts`, import lines anywhere under `src/` and `test/`, `test/verdict/**`, `test/cli/selection-result.test.ts`, `test/cli/verdict-empty.test.ts`.

## Done when

- `grep -rn "fileClassOf\|classOf(" src/cli src/core/status/standing.ts` finds only `src/cli/checks.ts` and `src/cli/run-group-base-verdicts.ts`.
- `grep -n "^export" src/cli/verdict.ts` lists only `fixedSelection`, `selectionPartial`, `withPartial`, `unsynced`, `noVerdictText`, `failuresText`, `gapText`, `holdOfWait`; `wc -l src/cli/verdict.ts` is under 180.
- `grep -rn "readVerdict\|readClasses\|verdictCode\|selectionResult" src` finds nothing but comments you have reworded.
- `timeout 600 pnpm exec vitest run test/verdict` passes; the read-moment files are unedited but for step 1's two sequences, which did not change after step 1; `test/verdict/lines.test.ts` and `cases*.ts` are unedited.
- `timeout 600 pnpm exec vitest run test/cli/selection-result.test.ts test/cli/run-all-verdict.test.ts test/cli/run-all-verdict-daemon.test.ts test/cli/remote-unbound-verdict.test.ts test/cli/named-unlisted-verdict.test.ts test/cli/named-snapshot-reads.test.ts test/cli/status-wait-ask.test.ts test/cli/status-wait-paths.test.ts test/cli/wait test/status test/presence/reads.test.ts test/cli/warmup.test.ts test/runners/vitest/setup-failure.test.ts` passes, and every test file whose name holds `run-group-wait` or `setup-repo`. The same on the floor Node for `test/verdict` (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`).
- `squeal status --wait 60000 src/cli/verdict.ts src/cli/wait/reads.ts src/cli/run.ts src/cli/status-wait-ask.ts src/core/verdict/decide.ts` reports no failure; report pending or unknown files as such, and when its remote is unreachable say so: the direct runs are then your evidence.
- Lint and typecheck pass.

Final message: the export list and line count of `src/cli/verdict.ts`; each site of the table with its line now; the two recorded sequences, equal before and after; the rows `decide-result.test.ts` lacked, if any; every test file edited with the one kind of edit in it; the checks with their real output.
