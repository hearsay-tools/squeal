# Wave 46 (rows 023-99, 023-100, 023-103): card 3, proof on the two adapters; one "git does not hold it". Use /worker.

The human, 2026-11-30 (task 8e9f68fe: implement all Strong cards; coordinator ff9429e9). Design: `research/commit-side.md`; read "Decisions" (decision 3's four behaviour facts), "Interface" (the rule order with its corrections) and "The wording pairs". Reviews to read: `reviews/0.1.682.md` (B1, B2) and `reviews/0.1.682-rereview.md` ("Notes and next wave"). On your base: `src/core/commit-side/side.ts` (`decide`), `facts.ts`, `checkout.ts` (`checkoutFacts`, row 023-97), `daemon.ts` (`daemonFacts`, row 023-98), `src/cli/proof-side-words.ts` (`proofWords`), the table under `test/commit-side/`, the pins `test/cli/commit-side-pins-*.test.ts`.

Order: 023-99 and 023-103 side by side; 023-100 after 023-99 (both edit how proof builds a `SideFile`).

All rows: nothing a user sees changes. No text, exit code, JSON shape, deadline or key moves. The pins and every existing `proof-*` and `status-at-*` test pass unchanged; if one seems to need an edit, stop and ask. The order belongs in `decide`: an adapter gathers every fact the reader has and drops none to make an order come out; where proof differs from `status --at`, proof states a behaviour fact. If `decide`, `facts.ts` or a words file must change, add the table row first and name the change in your final message. Do not edit `docs/`, `package.json`, `plugins/*/dist`, `src/cli/remote-outage-text.ts` (lane A's card 2 edits it; call its exports), `src/cli/code-gate*.ts`, `src/cli/status-at-run-child.ts`, `src/core/proof/`. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`. Finish with `pnpm run lint` and `pnpm run typecheck`. Files stay under about 300 lines, test files too.

## 023-99: proof's checkout sides on the checkout adapter

Shape: slice. Harder row.

Outcome: a proof side in a temporary checkout (the red side, and a green side under a condition or repeated) takes each file's side from `decide` through `proofWords`; `src/cli/proof-side.ts` holds no rule and builds no reason text.

Read: `src/cli/proof-side.ts` (all, 238 lines), `src/cli/proof-run.ts:25-60` (`forcedReason`, `runFiles`), `src/core/commit/at-keys-side.ts:72-129` (`sideKeys`: what it returns per file), `src/core/commit-side/checkout.ts`, the pins `test/cli/commit-side-pins-proof-checkout.test.ts`.

First edit: in `src/core/commit-side/checkout.ts` add `sideFacts(input)`, beside `checkoutFacts`, for a proof side: it takes what `withSide` has inside `beforeRemove` and after `sideKeys` (the keyed files, the change, the side's `KeyAt` per file, and per file the missing import and the needed path as values the caller computed with `missingImport` and `needsOf`) and returns `{ side, file(ref) }`. Add its first case to `test/commit-side/checkout.test.ts`: a conditioned side with a change gives `onChanged: "not comparable (condition)"`, which `decide` reads as not comparable with `condition: true` (today `proof-side.ts:138-149`).

The side's behaviour facts (decision 3): `onChanged` is `"not comparable (condition)"` under a condition, else `"run unstored"`; `stored` is `"none"` when `forcedReason(input) !== null`, else `"reusable"` (with `lacksStage` per file from `lacksStage(endOfRecords(stored))`, today's `reusable`, `proof-side.ts:232-234`). What the keyer said (`notDetermined`) is the listing `{ kind: "keyer", reason, detail }`; a named path no runner listed is `{ kind: "unlisted" }` with `inCommit: true`.

Then `withSide`: for each keyed file take `decide(...)`. `to run` goes to `pending` (as today's `else pending.set`); every other state is the file's side through `proofWords`. After the body, a file still `to run` and not run reads "not run (not needed)" through `proofWords` (W20), and the files the body ran keep the `SideFile` `runFiles` gave them. The run stays a call to `runFiles` (`proof-run.ts`): do not move or change it.

Owns: `src/core/commit-side/checkout.ts`, `test/commit-side/checkout*.test.ts`, `src/cli/proof-side.ts`. Leave alone `src/cli/proof-green*.ts` (row 023-100), `src/cli/proof-run.ts` (read it), `src/core/commit-side/daemon.ts`, `needs.ts` (row 023-103 edits it: import `needsOf` as today).

Done when:
- `grep -c "unknown(" src/cli/proof-side.ts` is 0 and it calls none of `changedText`, `reusable`, `sideOutageText`; `missingImport` and `needsOf` are called only to gather the two facts.
- `test/commit-side/checkout*.test.ts` has a case per fact of `sideFacts`, with W10 (both policies), W17 (a stored failure with no stage is run again), W8, W9 (the keyer's own detail), W2, W19, W20 as named rows.
- `test/cli/commit-side-pins-proof-checkout.test.ts` and `test/cli/proof-conditions.test.ts`, `proof-control.test.ts`, `proof-repeat.test.ts`, `proof-review9.test.ts`, `proof-copy.test.ts`, `proof-removals.test.ts`, `proof-with.test.ts`, `proof-inputs.test.ts`, `proof.test.ts` pass unchanged (run them once directly with `timeout 600`).

Final message: the exported names, each fact with the reader line it replaces, the checks with their real output, anything `decide` could not express, and what row 023-100 must know.

## 023-100: proof's green side on the daemon adapter

Shape: slice. Harder row. After 023-99.

Outcome: proof's green side on the commit daemon takes each file's side from `decide` through `proofWords`, with the facts gathered by `daemonFacts`; `proof-green-rows.ts` and `proof-green-run.ts` are gone and `proof-green.ts` holds the session only (ready, keyed, admit, run) and no rule or reason text.

Read: `src/cli/proof-green.ts`, `proof-green-rows.ts`, `proof-green-run.ts` (all three), `src/core/commit-side/daemon.ts`, the pins `test/cli/commit-side-pins-proof.test.ts`, `commit-side-pins-proof-run.test.ts`, `commit-side-pins-order.test.ts`, `commit-side-pins-order-review.test.ts`, and `test/cli/proof-green-foreign.test.ts`, `status-at-arrival-late.test.ts` (they call `readGreen` and `askGreen`).

First edit: in `test/commit-side/` add the first proof case over a scratch store: `daemonFacts` with `setupCovers: "every file"` and a failed setup beside a keyed row with a stored pass gives facts `decide` reads as not run (setup), which `proofWords` prints as "the commit daemon's setup at <c> failed: <text>" (pin B1).

What proof states and gathers, beyond what `status --at` does (extend `DaemonFactsInput`, never fork the gatherer):
- `setupCovers: "every file"`; `stored: "any"`; no selection.
- The setup as `readyTree` reads it (`proof-green.ts:248-269`): the budget ended, no tree (the problem, `late` when the deadline passed), a failed read ("read failed"), `failed`, `changed`, and still not ready at the deadline (installing, which proof words as budget).
- A terminal ask or budget (`askGreen`, `proof-green-run.ts:57-68`) as `terminalAsk` / `terminalBudget` for every file of the ask, with the row and record facts still gathered.
- The key at the listing against the key after the ask: `unkeyed` `at: "open"` (`proof-green-rows.ts:40-41`) or `at: "read"` (`proof-green-run.ts:145`); a row gone after the ask is `unlisted` with `wasListed: true`.
- `closureNotStored` (`proof-green-rows.ts:43`, `loadsOf`), the call's own `needs` (`greenNeeds`, with "tree read failed" when its git read fails), the daemon's refusal and `ownOnly` from the ask as it stands after the wait, `queued`, `pending`, and `kept` `{ kind: "no result" }` only for a file the body ran and waited for (`proof-green-run.ts:162-164`).
- A file the body left undecided reads "not run (not needed)" (W20).
- `blockedTexts`' outage reading moves behind `proofWords`' context (`outage`, `treeRoot`), computed per file as today (`proof-green.ts:214-241`).

Tests that import what is deleted move, each named in your final message: `readGreen` and `askGreen` cases (`proof-green-foreign.test.ts`, `status-at-arrival-late.test.ts`) test the session or become table rows; `blockedTexts` and `unlistedWhy` cases (`commit-force-check.test.ts`, `remote-outage-diagnostics.test.ts`, `status-at-unlisted.test.ts`) test `proofWords` or the gatherer. The pin files that call `readGreen`, `askGreen`, `withGreenDaemon` at the lowest function move to the session's entry with their literals unchanged: say which.

Owns: `src/cli/proof-green.ts`, `proof-green-rows.ts`, `proof-green-run.ts` (the last two deleted), `src/core/commit-side/daemon.ts` and its tests, the moved tests above. Leave alone `src/cli/proof-side.ts`, `src/cli/status-at-commit-rows.ts` (it must keep passing unchanged), `src/cli/status-at-daemons.ts`, `status-at-commit-ask.ts`, `status-at-start.ts` (row 023-101 moves them; call them as today).

Done when:
- `proof-green-rows.ts` and `proof-green-run.ts` do not exist; `grep -c "unknown(" src/cli/proof-green.ts` is 0; `grep -rn "provenance.worktreeId ===\|row.key === null\|refused.get(\|ownOnly" src/cli` finds only the words files and the client.
- The proof pins above and every `proof-*` test pass unchanged but for the moved import sites (run the four pin files and `test/cli/proof-green-daemon.test.ts`, `proof-green-review.test.ts`, `proof-green-foreign.test.ts`, `proof-rereview.test.ts`, `proof-dormant-wake.test.ts`, `proof-dormant-outage.test.ts`, `proof-mutated.test.ts`, `proof-kept-key.test.ts`, `proof-shared-key.test.ts` once directly with `timeout 600`); the status pins and `test/commit-side` pass unchanged.

Final message: the exported names, each fact with the reader line it replaces, the moved tests, the checks with their real output, anything `decide` could not express.

## 023-103: the daemon and the calls share one "git does not hold it" predicate

Shape: slice. Beside 023-99 (no shared file).

Outcome: whether a path a test file's closure reads is one git does not hold at the commit is decided by one function, used by the calls (`needsOf`) and by the commit daemon (`commit-start.ts`).

Read: `src/core/commit-side/needs.ts` (37 lines), `src/core/daemon/commit-start.ts:60-110` (the `needs` port), `src/core/commit/held.ts` (`heldAt`, read only), `test/commit/held.test.ts`, `test/daemon/at-asks.test.ts:140-180`.

First edit: in `needs.ts` export `notHeld(input): (path: RelativePath) => boolean`, with what both copies check today as named options: the paths held at the commit; `copied` (the paths a proof side wrote on purpose); `listed` (the daemon's rule of row 023-64: a folder is held when the tree lists exactly the names the commit tracks; absent for the calls, so a folder is never held there); the tree to look in; the caller's worktree and what it holds at its HEAD (a generated input counts). Add its table to `test/commit/held.test.ts` or a new `test/commit-side/needs.test.ts`: one row per option, and one row that shows the two callers differ only by `listed` and `copied`.

Then `needsOf` and `commit-start.ts`'s `needs` both call it. This is the one row of the card that edits `src/core/daemon/`: only the body of the `needs` port, lines 86-103.

Owns: `src/core/commit-side/needs.ts`, its tests, the `needs` port in `src/core/daemon/commit-start.ts`. Leave alone everything else under `src/core/daemon/`, `src/core/commit/held.ts`, `src/cli/`.

Done when:
- One function decides it; `grep -n "existsSync" src/core/daemon/commit-start.ts` finds no use inside the `needs` port.
- `test/daemon/at-asks*.test.ts`, `test/commit/held.test.ts`, `test/cli/status-at-commit-refused.test.ts`, `test/cli/proof-green-review.test.ts` pass unchanged (once directly with `timeout 600`).
- Benchmark: the coordinator runs the `@quick` group, 0.1.682 paired with the candidate (`docs/process.md` 6c); you run none.

Final message: the function's signature, the options each caller passes, the checks with their real output.
