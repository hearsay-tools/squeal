# Wave 45 (rows 023-97, 023-98): card 3, the two adapters with `status --at` on them. Use /worker.

The human, 2026-11-30 (task 8e9f68fe: implement all Strong cards; coordinator ff9429e9). Two rows, side by side, no shared file. Design: `research/commit-side.md`; read "Decisions", "The module", "Interface" (the rule order, with its correction of 2026-11-30) and "The wording pairs". The module of row 023-96 is on your base: `src/core/commit-side/side.ts` (`decide`), `facts.ts` (`SideFacts`, `FileFacts`), `src/cli/status-at-side-words.ts` (`statusWords`), with its table under `test/commit-side/`. The pins of row 023-95 are `test/cli/commit-side-pins-*.test.ts`.

Both rows: nothing a user sees changes. No text, exit code, JSON shape, deadline or key moves. The pins and every existing `status-at-*` test pass unchanged; if one seems to need an edit, stop and ask. Do not edit `docs/`, `package.json`, `plugins/*/dist`, `src/cli/remote-outage-text.ts`, `src/cli/code-gate*.ts`, `src/cli/proof*.ts`, `src/core/proof/`, `src/core/daemon/`. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`, and say why. Finish with `pnpm run lint` and `pnpm run typecheck`. If `decide` or a words file must change (a reader branch the table cannot express), add the table row first, change it, and name it in your final message: the sibling row may need the same change.

## 023-97: the temporary checkout adapter; plain `status --at` reads through it

Shape: slice.

Outcome: plain `squeal status --at <commit>` takes each file's commit side from `decide`, with the facts gathered by one function in the core, and prints exactly what it prints today.

Read: `src/cli/status-at-commit.ts` (all, 126 lines), `src/cli/status-at-report.ts:121-155` (`stateOf`, `commitState`), `src/core/commit/at-keys.ts:30-60` (`KeysAt`), `src/core/commit/at-keys-checkout.ts:28-70` (`KeyAt`, `NotDetermined`), `src/cli/status-at-commit-run.ts`.

First edit: create `src/core/commit-side/checkout.ts` exporting `checkoutFacts(input: { commit: string; at: KeysAt; inCommit: (path: RelativePath) => boolean }): { side: SideFacts; file(ref: TestFileRef): FileFacts }`, and `test/commit-side/checkout.test.ts` with its first case: a `KeysAt` whose `changed` is set and a keyed file gives facts that `decide` reads as not comparable (today `status-at-commit.ts:103-104`). A checkout's records are never the side's own tree's (`byTree: false`).

Then in `status-at-commit.ts` replace the `state` closure (lines 100-110) with `statusWords(decide(facts.side, facts.file(ref)), { commit, own: worktreeId })`. Delete `commitState` from `status-at-report.ts` and move its cases in `test/cli/status-at.test.ts` (lines 109-116) to rows of the table or of `checkout.test.ts`, each named in your notes.

Owns: new `src/core/commit-side/checkout.ts`, `test/commit-side/checkout.test.ts`; `src/cli/status-at-commit.ts`; `commitState` in `src/cli/status-at-report.ts` and its cases in `test/cli/status-at.test.ts`. Leave alone `src/cli/status-at-commit-rows.ts`, `status-at-after.ts` and `src/core/commit-side/daemon.ts` (row 023-98).

Done when:
- `checkoutFacts` gathers from a `KeysAt`: the changed path, the failure, and per file whether the commit's tree holds it, how it is listed (keyed with its key, what the keyer said, unlisted) and the records at its key.
- `grep -c 'state: "' src/cli/status-at-commit.ts` is 0 and `grep -rn "commitState" src test` finds nothing.
- `test/commit-side/checkout.test.ts` covers a failed checkout (an unlisted file the commit holds reads the failure as `<reason>: <detail>`), a changed checkout (keyed: not comparable; unlisted: absent or not determined, pair W21), an absent file, an unlisted file of a completed listing, the keyer's `absent` and `changed` answers, a keyed file with and without records.
- `test/cli/commit-side-pins-status-checkout.test.ts`, `status-at.test.ts`, `status-at-fixture.test.ts`, `status-at-inputs.test.ts`, `status-at-paths.test.ts`, `status-at-selection.test.ts`, `status-at-next.test.ts` pass unchanged (but for the moved `commitState` cases).
- `src/core/commit-side/` imports nothing from `src/cli`.

Final message: the exported names, the fields `checkoutFacts` fills with the reader line each replaces, the moved cases, the checks with their real output, and what row 023-99 (proof's checkout sides on this adapter) must know.

## 023-98: the commit daemon adapter; `status --at --run` and `--wait` read through it

Shape: slice. Harder row.

Outcome: `squeal status --at <commit> --run` and `--wait` take each file's commit side from `decide`, with the facts gathered from the commit daemon's rows, setup and asks by one function in the core, and print exactly what they print today.

Read: `src/cli/status-at-commit-rows.ts` (all, 192 lines), `src/cli/status-at-after.ts:1-70` (`idOf`, `reasonOf`), `src/cli/status-at-unlisted.ts` (all), `src/cli/status-at-commit-ask.ts:29-45` (`CommitAsked`), `src/cli/status-at-queue.ts` (`SideQueue`), `src/core/types/commit-ask.ts`, `src/cli/status-at-call.ts:134-175` (`readAfter`, the caller), and the pins `test/cli/commit-side-pins-status.test.ts`, `commit-side-pins-status-after.test.ts`, `commit-side-pins-order.test.ts`.

First edit: create `src/core/commit-side/daemon.ts` exporting `daemonFacts(main: Store | null, input): { side: SideFacts; file(ref: TestFileRef): FileFacts }`, where `input` is a core type that `CommitAsked` satisfies structurally (the tree and its worktree id, the setup, the asks, the queued files, the pending set, the problems, `openFailed`, `incomplete`, `groupOf`), plus the caller's worktree id, the selection flag and a function that says whether the commit's tree holds a path. Add `test/commit-side/daemon.test.ts` with its first case over a scratch store (`test/cli/status-at-kit.ts` `withStore` shows how tests fill one): a row with `key: null` gives facts `decide` reads as not determined, unkeyed (today `status-at-commit-rows.ts:132-133`).

Then in `status-at-commit-rows.ts` replace `stateAt` (lines 126-147) and `unlisted` (lines 172-192) with `statusWords(decide(facts.side, facts.file(ref)), ...)`. `marked` (Y3's `changedSince`), `differsAt`, the `refs` and `sources` of the answer and `joinSelects` stay in that file: they are the command's, not the reader's.

Two facts need care:
- The listing's reason (`unlistedWhy`, `status-at-unlisted.ts:51-65`) becomes data (`UnlistedWhy` in `facts.ts`). `listingDone`, `readRemoteSummary`, `remoteDormant`, `leaseWaitOf` are in the core. `listingOutage` is in `src/cli/remote-outage-text.ts`, which the core cannot import and this row does not edit: take it as a function in `input` (`outageOf`), given by `status-at-commit-rows.ts`.
- Why the daemon kept no result (`reasonOf`, `status-at-after.ts:28-68`): gather its answers as facts (`pending`, `projectSetup`, `kept`) only for a file an ask queued, as `reasonOf` does (`asked.has`). `reasonOf` itself stays for the working tree's side (`nowAfter`); the commit side stops calling it. Its "stored at another key" answer cannot happen for the commit side (the row's own key is asked): leave it out and say so.

Owns: new `src/core/commit-side/daemon.ts`, `test/commit-side/daemon.test.ts`; `src/cli/status-at-commit-rows.ts`. Leave alone `src/cli/status-at-commit.ts`, `status-at-report.ts` and `src/core/commit-side/checkout.ts` (row 023-97), `status-at-after.ts` (read it, do not edit it), `status-at-unlisted.ts` (its texts stay; the words file already builds them).

Done when:
- `daemonFacts` gathers what `rowsSide` reads today: each row and its key; the setup (`changed` for every file, the other phases as the side's setup); the asks' refusals and folder readers (`ownOnly`); the records at the key, each marked when the commit worktree wrote it; pending from the row and from the queue; whether an ask queued the file; the selection flag (`chose`, line 94); the closure a runner told (`closureOf`); the listing's reason as data; the problem when no daemon was reached.
- `grep -c 'state: "' src/cli/status-at-commit-rows.ts` is 0 and it imports neither `reasonOf` nor `stateOf`.
- `test/commit-side/daemon.test.ts` has a case per fact over a scratch store, and the order cases O1 and O2 (a file with a row keeps its result under a failed, installing or unreached setup; a refusal comes before the row and the key).
- The three status pin files above and every `status-at-*` test that passes `--run` or `--wait` pass unchanged. Read them through `squeal status --wait 60000 src/cli/status-at-commit-rows.ts`; run the three pin files and `test/cli/status-at-call.test.ts`, `status-at-call-after.test.ts`, `status-at-commit-refused.test.ts`, `status-at-unlisted.test.ts`, `status-at-not-selected.test.ts`, `status-at-stored-listing.test.ts` directly once with `timeout 600`.
- `src/core/commit-side/` imports nothing from `src/cli`.

Final message: the exported names and the input type, each fact with the reader line it replaces, the checks with their real output, anything `decide` could not express, and what row 023-100 (proof's green side on this adapter) must know.
