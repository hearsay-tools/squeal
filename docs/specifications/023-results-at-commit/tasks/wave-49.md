# Wave 49 (row 023-107): a side whose tests were all skipped reads `pass (every test skipped)`. Use /worker.

The human, 2026-12-01 (task 8e9f68fe, "Yes, pass with the note"; coordinator 66d49005, lane V). Spec: D3 as amended 2026-12-01 (its last bullet). Evidence: `../011-core/research/verdict.md`, "What was reproduced" and the human's decision 3: an agent that skips a failing test reads `fail -> pass` today.

Shape: slice, additive only. No existing word, state, exit code or JSON value changes: a side that reads `pass` today still has `state: "pass"`, compares as before, and counts as before. Only a side whose results are all skips gains a note in the text and one member in the JSON. If you find that this cannot be done without changing an existing word or JSON value, stop and say so in your final message; do not choose for the human.

Do not edit `docs/`, `package.json`, `plugins/*/dist`, `evals/`, `src/core/commit-side/side.ts` (the commit side's rules), `src/cli/proof*.ts` (a proof's words are not this row), `src/core/verdict/`. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`. Finish with `pnpm run lint` and `pnpm run typecheck`.

Read: `src/cli/status-at-report.ts` (`SideState`, `stateOf`, `change`, the JSON writer near line 362), `src/cli/status-at-report-files.ts` (`word`, `detail`, `changeText`, the group lines), `src/cli/status-at-side-words.ts` (the commit side reaches `stateOf` with its records: both sides share the one function), `src/cli/status-at-now.ts:120-135` and `:175-185`, `src/cli/status-at-run-outcome.ts:80-90`, `test/verdict/at-current-side.test.ts` (today's reading of a skips-only file, pinned), `test/cli/status-at-report-files.test.ts`, `test/cli/commit-side-pins-status*.test.ts`.

## Steps, each its own commit

1. **Pins first, tests only.** In a new `test/cli/status-at-skipped.test.ts`, on today's code: for a file whose results at its key are (a) one skipped test, (b) two skipped tests, (c) one skipped and one passed, (d) one skipped and one failed, (e) skipped tests beside a passing file-level check record if the store holds such records for a file whose tests ran (look at what a run stores: `test/store/helpers.ts` `result`, and a real run's records in an existing test; say what you found): the `SideState` `stateOf` gives, the line `fileLines` prints for it on the current side and on the commit side (through `statusWords`), and the JSON the report writes for the side. All literals. Commit green.
2. **The rule, in `stateOf`.** A side is "every test skipped" when its records hold at least one test record, every test record's outcome is `skip`, and no record failed. Such a side is `{ state: "pass", key, origin, everySkipped: true }`; `everySkipped` is a new optional member of the `pass` variant of `SideState`, absent otherwise. Nothing else in `stateOf` changes.
3. **The words.** `word(side)` in `status-at-report-files.ts` gives `pass (every test skipped)` for such a side, so a changed file reads `src/a.test.ts: fail -> pass (every test skipped) (at abc1234: ...; now: ...)`; a group line and a named line use the same word. The JSON side gains `"everySkipped": true` and no other difference. An unchanged file (pass on both sides) is counted as before and gets no line of its own; do not add one.
4. Update step 1's pins for cases (a) and (b) only, in their own commit, each changed expectation with the comment `// 023-107: every test skipped`. Cases (c), (d), (e) and every existing test stay as they are.

## Each state read

None is added or moved: `stateOf` gets the records its callers already read. Do not add a store read.

## Owns

`src/cli/status-at-report.ts` (`SideState`, `stateOf`, the JSON side), `src/cli/status-at-report-files.ts` (`word` and what calls it), `test/cli/status-at-skipped.test.ts` (new). If `--run`'s own outcome words (`status-at-run-outcome.ts`) or another caller needs the note to stay consistent, say so and stop before editing it.

## Done when

- `timeout 600 pnpm exec vitest run test/cli/status-at-skipped.test.ts test/verdict/at-current-side.test.ts test/cli/status-at-report-files.test.ts test/cli/status-at-report-named.test.ts test/cli/status-at-report-version.test.ts` passes, and every `test/cli/commit-side-pins-status*.test.ts`, `test/cli/status-at-call.test.ts`, `test/cli/status-at-fixture.test.ts`, with no edit to any existing test file but `test/verdict/at-current-side.test.ts`, where only the skips-only case's expected side may gain `everySkipped: true` (say so). The same on the floor Node for the new file (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`).
- `git diff <base>..HEAD --stat` lists the two source files, the new test and at most that one existing test.
- Lint and typecheck pass.

Final message: the five pinned cases before and after; the exact text line and JSON side for a skips-only file on each side; whether a file-level record exists beside skipped tests and how the rule treats it; anything that would have needed an existing word or value to change; the checks with their real output.
