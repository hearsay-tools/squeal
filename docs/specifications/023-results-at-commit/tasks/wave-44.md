# Wave 44 (rows 023-95, 023-96): card 3, the pins and the commit side module. Use /worker.

The human, 2026-11-30 (task 8e9f68fe: implement all Strong cards; coordinator ff9429e9). Two rows, side by side, no shared file. Design: `research/commit-side.md`; read it first, all of it. Terms: `GLOSSARY.md`, "Results at a commit".

Both rows: nothing a user sees changes. No text, exit code, JSON shape, deadline or key moves. Do not edit `docs/`, `package.json`, `plugins/*/dist`, `src/cli/remote-outage-text.ts`, `src/cli/code-gate*.ts`, `src/core/proof/`, `src/core/daemon/`. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`, and say why. Finish with `pnpm run lint` and `pnpm run typecheck`.

## 023-95: pins of both commands' commit-side words

Shape: slice, tests only. No file under `src/` changes; if a pin seems to need one, stop and ask.

Outcome: every wording pair W1 to W24 of the design ("The wording pairs") is held by a test with today's text as a literal, so a later row that changes a word fails.

Read: the design's pairs table; `test/cli/status-at-kit.ts` (`run`, `standIn`, `withStore`), `test/cli/status-at-real-daemon.ts`, `test/cli/proof-kit.ts` (`prove`), and as patterns `test/cli/status-at-commit-refused.test.ts`, `test/cli/status-at-unlisted.test.ts`, `test/cli/proof-green-foreign.test.ts`, `test/cli/proof-green-daemon.test.ts`.

First edit: create `test/cli/commit-side-pins-status.test.ts` with one case for W1's status half: a stand-in commit daemon (`standIn`) whose row for a named file has `key: null`; `status --at <commit> --run <path> --json` reads `not determined` with the reason `its commit daemon could not key it`.

Owns: new files `test/cli/commit-side-pins-status.test.ts`, `test/cli/commit-side-pins-proof.test.ts` (split further when one passes 300 lines), and a kit file `test/cli/commit-side-pins-kit.ts` if needed. Change no existing test or kit file.

Done when:
- Each pair W1 to W24, for each command that has the state, has a named case (`W7 status: no daemon reached`) asserting the exact text or JSON fields, or your notes cite the existing test file and line that already asserts that exact text.
- These texts, which no test asserts today, are asserted: "its commit daemon could not key it" (status), "its commit daemon lists no such test file at", "no commit daemon serves", "its commit daemon no longer lists it", "its commit daemon kept no result for it", "took no run", "kept no ask".
- A pair no command-level fixture can reach is pinned at the lowest exported function that builds it today (as `proof-green-foreign.test.ts` calls `readGreen`), named in the notes with why.
- Both files pass with no change under `src/`, three times in a row, and each takes under 60 s.

Final message: a table W1 to W24 with the test name or the cited line per command; every pair you could not pin and why; the commands you ran with their output.

## 023-96: the commit side module, with no reader on it yet

Shape: slice. Harder row.

Outcome: `src/core/commit-side/` holds the closed state set, the facts and one pure `decide(side, file)`; each command has one words file that maps every state to today's `SideState` or `SideFile`; a table test pins the rules and both commands' words.

Read: the design's "Decisions", "The module", "Interface", "The wording pairs"; then the four readers it names: `src/cli/status-at-commit.ts`, `status-at-commit-rows.ts`, `status-at-after.ts`, `status-at-report.ts:1-160`, `status-at-unlisted.ts`, `proof-side.ts`, `proof-green.ts`, `proof-green-rows.ts`, `proof-green-run.ts`; `src/core/proof/verdict.ts:1-30` (`SideEnd`).

First edit: create `src/core/commit-side/side.ts` with the `CommitSideState`, `NotComparable` and `NotDetermined` types of the design and a `decide` that handles only the setup rule; create `test/commit-side/decide.test.ts` with W5's row (a daemon tree that changed: not comparable for every file; status words `not comparable` with `changedText`; proof words unknown with `changedText`). Then add the rules in the design's written order, one table row first each time.

Owns: new `src/core/commit-side/side.ts` (and `facts.ts` or `rules.ts` beside it if `side.ts` would pass 300 lines), `src/core/commit-side/needs.ts`, `src/cli/status-at-side-words.ts`, `src/cli/proof-side-words.ts`, `test/commit-side/decide.test.ts`; the move of `needsOf` out of `src/cli/status-at-run-select.ts` (its three importers change one import line each: `proof-side.ts`, `proof-green.ts`, `status-at-run-select.ts`'s own `refuse`); `test/commit/held.test.ts`'s import; the deletion of `selector` (`status-at-run-select.ts`) and `commitAfter` (`status-at-after.ts`), which have no caller. Nothing else in the readers changes in this row: they keep their own rules until rows 023-97 to 023-100.

Done when:
- `side.ts` exports the state set, `SideFacts`, `FileFacts` and `decide`; `decide` is synchronous, total and builds no text.
- `statusWords(state, context)` returns today's `SideState` and `proofWords(state, context)` returns today's `SideFile` (unknown reasons included, with `sideOutageText` where `proof-side.ts:209` applies it today); each is one exhaustive switch ending in a `never` check, so a new state or reason does not compile until both map it. The table has `@ts-expect-error` proof of that.
- `test/commit-side/decide.test.ts` has at least one row per pair W1 to W24 and per rule of the written order: the facts, the expected state, the expected status words and the expected proof words, each text a literal with a comment citing today's file and line. Where the two commands differ by behaviour (W10, W17, W11's two sources) the rows differ by a side fact, not by a command name.
- `needsOf` is exported from `src/core/commit-side/needs.ts` only; `grep -rn "src/cli" test/commit/held.test.ts` finds nothing; `grep -rn "from \"../../cli\|from \"../cli" src/core/commit-side` finds nothing.
- `selector` and `commitAfter` are gone, with nothing else of their files.
- Every existing test passes unchanged: read `squeal status --wait 60000` on each changed path.

Ask before deciding: any state or reason the design's types lack; any pair whose two commands cannot be told apart by the facts the design lists. Send the question with your proposed field and go on with your default.

Final message: every exported name and type; the list of facts fields with the reader line each comes from; the rows of the table by pair; what rows 023-97 to 023-100 must know (a fact that is costly to gather, a reader line the table could not express).
