# Wave 146 (row 011-479): a named wait or snapshot prints a failed global setup's error. Use /worker.

The human, 2026-12-01 (task 8e9f68fe, "Yes, keep and print the error"; coordinator 66d49005, lane V). Design: `research/verdict.md` ("What was reproduced", the human's decision 1). Spec: 005 D2 (the named form names its failures "in full"); 011 C6 (the `selection` payload, additive fields). Terms: `GLOSSARY.md`, section "Verdict".

Today: when a global setup of a selected file's project failed, `squeal status <path>...` exits 1 with `Named test files at revision 4: 1 known failure: 1 global setup; ...` and prints no error; plain `squeal status` prints the block. After this row the named form prints the same block, and `selection` names the setups. Additive only: the exit code, the verdict line, every existing line and every existing JSON value stay byte-equal; `PAYLOAD_SCHEMA_VERSION` stays 1.

Shape: slice. Do not edit `docs/`, `package.json`, `plugins/*/dist`, `evals/`, `src/cli/wait/decide.ts`, `table.ts`, `src/core/state/file-class.ts`, `src/core/commit-side/`, `src/cli/status-at-*.ts`. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`. Finish with `pnpm run lint` and `pnpm run typecheck`. Files stay under about 300 lines.

Read: `src/core/verdict/reads.ts` (`readingOf`: it counts `failedSetups` from `rows.states.notable`), `src/core/verdict/decide.ts` (`answersOf`), `src/core/types/verdict.ts`; `src/cli/status-wait-lines.ts:422-445` (`namedText`: where `namedFailures` prints the selected files' failures) and `src/cli/named-file-lines.ts:235-255` (`namedFailures`: the block's three lines); `src/cli/named-print.ts:248-316` (`printNamed`, `NamedWaitPayload`; with `--json` the same lines go to stderr); `src/cli/wait/named.ts` and `wait/snapshot.ts` (where `answersOf(readingOf(...))` is called and the wait's end is built); `src/core/status/format-status.ts` or wherever plain status words `FAIL  test/global-setup.ts (global setup)` (`formatCheck`); `test/verdict/cases-setups.ts` (cases 8, 9, 10, 11), `test/verdict/lines.test.ts` (case 8's pinned lines and `selection`).

## The rule has one owner

Which failed global setups count for a set is the verdict module's rule already (`readingOf`: a failed setup of a counted file's project, or of any project when the set is the whole worktree). The CLI must not work it out again by filtering `knownFailures` by project. So:

- `FullReading` (`src/core/types/verdict.ts`) gains `readonly failedSetupChecks: readonly CheckId[]`, the checks behind `failedSetups`, in `notable`'s order; `failedSetups` stays and equals its length. `Answers` gains `readonly setups: readonly CheckId[]` (the same list).
- `NamedWaitEnded` (`src/cli/wait/named-types.ts`) gains `readonly setups?: readonly CheckId[]`, absent when empty, set from `answers.setups` in `named.ts` and `snapshot.ts`.
- Text: `namedText` prints, directly after the selected files' own failure blocks, one block per setup of `wait.setups`, taken from `wait.result.knownFailures` by check identity (`checkIdentity`, `src/core/state/derive.ts`) and worded by the function that words the files' blocks, so it reads exactly as plain status reads it:
  ```
    FAIL  test/global-setup.ts (global setup)
          Error: db down
          observed at revision 4, current
  ```
  With `--json` the same lines go to stderr where the files' failure lines go today (check `printNamed`: if it prints no failure blocks to stderr today, it prints none for setups either; say what you found).
- JSON: `NamedWaitPayload` gains `readonly setups?: readonly { readonly project: string; readonly path: string; readonly summary: string; readonly observedAt: number }[]`, absent when none, documented as additive (row 011-479). Its place among the members: after `verdict`. A setup whose failure is not among `knownFailures` (it should not happen: say so if you can reach it) gets an entry with an empty `summary` and prints its `FAIL` line alone.

## Each state read

None is added: `readingOf` already walks `rows.states.notable`, and `wait.result.knownFailures` is the snapshot the wait already built. `test/verdict/read-moments.test.ts` and `read-moments-run.test.ts` pass unedited.

## Steps, each its own commit

1. **Pins first, tests only**, on the code as it is, in a new `test/verdict/setup-lines.test.ts`: for cases 8 (a failed setup of the selected files' project), 9 (another project's), 10 (the whole worktree) and a passing set with no setup failure, through `namedSnapshot` and for case 8 also through `waitForNamed`: the full `namedText` output as a literal string, the `selection` member `printNamed` writes with `--json` as a literal object, the stderr lines of the `--json` form, the exit code, and what `squealEvidence` (`evals/lib/index.mjs`) reads back from the text (its `failures`, `failing`, `selected`). Commit green.
2. The module: `failedSetupChecks`, `Answers.setups`, with rows in `test/verdict/decide.test.ts` (none, one, two in `notable`'s order, a whole-worktree set).
3. The wait's member, the text block, the JSON member.
4. Update step 1's pins, in their own commit: only cases with a counted failed setup change, and only by the added block lines, the added `setups` member and, if the parser counts `FAIL` blocks, the evidence's `failing` list; each changed expectation with the comment `// 011-479: the failed setup's block`. Case 8 in `test/verdict/lines.test.ts` pins the last line and the `selection`: its last line must not change; its `selection` gains `setups` only. If the evals' parser reads the new block in a way that changes `failures` or the verdict it derives, stop and report: `evals/` is not yours to edit.

## Owns

`src/core/types/verdict.ts`, `src/core/verdict/reads.ts`, `decide.ts` (the new members), `src/cli/wait/named-types.ts`, `named.ts`, `snapshot.ts` (the one member), `src/cli/status-wait-lines.ts`, `src/cli/named-file-lines.ts`, `src/cli/named-print.ts`, `test/verdict/setup-lines.test.ts` (new), `test/verdict/decide*.test.ts`, case 8's `selection` in `test/verdict/lines.test.ts`. The skill reference that documents the status JSON (`plugins/claude-code/skills/squeal/references/commands.md`, "Status JSON") is the coordinator's to update: name the member in your final message.

## Done when

- `squeal status <path>` for case 8 prints the block above the verdict line; its last line and exit code are as pinned in step 1; `--json` has `selection.setups` with one entry and every other value as pinned.
- Cases 9 and the no-failure case are byte-equal to step 1.
- `timeout 600 pnpm exec vitest run test/verdict test/cli/selection-result.test.ts test/cli/named-unlisted-verdict.test.ts test/cli/named-snapshot-reads.test.ts test/cli/status-wait-paths.test.ts test/cli/status-paths.test.ts test/cli/selection-paths.test.ts test/runners/vitest/setup-failure.test.ts test/evals` passes with no edit to an existing test but case 8's `selection` in `lines.test.ts`; the same on the floor Node for `test/verdict` (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`).
- Lint and typecheck pass.

Final message: the full text of `squeal status <path>` for case 8 before and after; the `selection.setups` value; the stderr lines of the `--json` form before and after; what the evals' parser reads before and after; every expectation you changed; the checks with their real output.
