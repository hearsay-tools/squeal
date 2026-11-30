# Commit side: one reader, two adapters

Design for card 3 of the architecture review of 2026-11-30 (`specifications/011-core/research/architecture-review-2026-11-30.md`, task 8e9f68fe). Recounted on main at `e853f65bdf` (0.1.680) on 2026-11-30 by coordinator ff9429e9 (lane C). Terms: `GLOSSARY.md` (Commit side, Current side, Commit worktree, Commit daemon, Temporary checkout, Commit ask, Not comparable), and module, interface, seam, adapter, depth, leverage, locality as in the `codebase-design` skill. Rows 023-95 to 023-103; row 023-104 is proposed.

Authority: the human, 2026-11-30, to task 8e9f68fe: "manage / orchestrate implementing all Strong cards ... land things on my behalf until all Strong cases are improved." The card is a restructuring: no text, exit code, JSON shape, timing rule, deadline or key changes. The calls below touch only our own code, tests and helpers; each is recorded with its reason.

## Problem

`squeal status --at <commit>` and `squeal proof` both answer "what is this test file's result at a commit". A test file's commit side comes from a temporary checkout or from the commit daemon, and both commands read both. So four readers apply the same rules, in two vocabularies (read in source code at `e853f65bdf`):

| Reader | Where | Source | Vocabulary |
|---|---|---|---|
| plain `status --at` | `src/cli/status-at-commit.ts` `commitSide`, `status-at-report.ts` `commitState` | temporary checkout (`keysAtCommit`) | `SideState` |
| `status --at --run`, `--wait` | `src/cli/status-at-commit-rows.ts` `rowsSide`, `status-at-after.ts` `reasonOf` | the commit daemon's rows in the shared store, and its asks | `SideState` |
| proof's red side; a green side under a condition or repeated | `src/cli/proof-side.ts` `withSide` | temporary checkout (`sideKeys`) | `SideFile` |
| proof's green side | `src/cli/proof-green.ts` `withGreenDaemon`, `proof-green-rows.ts`, `proof-green-run.ts` | the commit daemon at HEAD | `SideFile` |

The five rules, and where each is written today:

| Rule | Copies |
|---|---|
| 1. A tree the install or git changed is not comparable | `status-at-commit.ts:103`, `status-at-report.ts:146`, `status-at-commit-rows.ts:127`, `core/commit/at-keys-side.ts:110-120`, `proof-side.ts:138-149`, `proof-green.ts:265` |
| 2. A file whose closure needs a path git does not hold at the commit is refused (D4.9) | `status-at-run-select.ts:154-175` (`needsOf`), `proof-side.ts:131-156`, `proof-green.ts:279-293`, the daemon's `core/daemon/commit-start.ts:86-103`, read back at `status-at-commit-rows.ts:98-129` and `proof-green-run.ts:97,143` |
| 3. A file that lists a folder takes only the commit worktree's own result | `status-at-commit-rows.ts:103-112`, `proof-green-run.ts:99,147-150` |
| 4. A missing key is not determined | `status-at-commit-rows.ts:132`, `proof-green-rows.ts:40`, `proof-green-run.ts:145`, `status-at-report.ts:143-147` |
| 5. An unlisted file gets a reason | `status-at-commit.ts:106-109`, `status-at-commit-rows.ts:172-192`, `proof-side.ts:198-210`, `proof-green.ts:177-195` with `blockedTexts`, `status-at-unlisted.ts` |

The commit daemon client (`status-at-daemons.ts`, `status-at-commit-ask.ts`, `status-at-start.ts`) is three `status-at-*` files that proof imports, and it polls in four loops of its own, outside the wait engine: `wakeCommit` (`status-at-commit-ask.ts:178-193`), `readUntilQueued` (`:208-230`), `serveWait` (`status-at-start.ts:75-92`) and proof's `readyTree` (`proof-green.ts:248-269`).

### Recount (2026-11-30, at `e853f65bdf`)

No commit touched `src/cli/status-at-*.ts`, `src/cli/proof*.ts` or `src/core/commit/` since the review's base `0a6ea3b7bc`, so the card's evidence stands. Counted again, by grep:

| Count | Value |
|---|---|
| `status-at-*.ts` files and lines (the review counted `status-at.ts` too: 38 and 6,612) | 37 files, 6,337 lines |
| Readers that apply the five rules | 4 |
| Sites that build one of proof's unknown reasons (`unknown(`) in `proof-side.ts`, `proof-green.ts`, `proof-green-run.ts` | 26 (4, 12, 10) |
| Commit-side `SideState` literals (`absent`, `no result`, `not run`, `not comparable`, `not determined`) in `status-at-commit.ts`, `status-at-commit-rows.ts`, `status-at-after.ts` and `commitState` | 21 in the three files, 4 in `commitState` |
| Places in `src/cli` that map `changedText` | 6, of which 4 are the readers (`status-at-commit.ts:104`, `status-at-commit-rows.ts:127`, `proof-side.ts:142`, `proof-green.ts:265`) |
| Different `status-at-*` files that `proof*.ts` imports | 11 |
| Polling loops with their own `sleep` in the client and proof | 4 |
| Tests that import the readers directly | `commitState`: 1 file; `askGreen`, `readGreen`: 2; `blockedTexts`, `unlistedWhy`: 3; `needsOf`: 1 (`test/commit/held.test.ts`, a core test importing `src/cli`); `commitSide`, `rowsSide`, `withSide`, `withGreenDaemon`: none |
| Dead exports found | `selector` (`status-at-run-select.ts:55`), `commitAfter` (`status-at-after.ts:75`): no caller |
| Reason texts no test asserts | status's "its commit daemon could not key it", "its commit daemon lists no such test file", "no commit daemon serves"; proof's "its commit daemon no longer lists it", "its commit daemon kept no result for it", "took no run", "kept no ask"; the client's "did not answer in 60 s" |
| Tests of the client's four loops by name | none |

The last two lines are why the first rows are pins: 7 texts and 4 loops could change today with every test still passing.

## Decisions (coordinator ff9429e9, 2026-11-30)

Three interfaces were designed in parallel by read-only designers (design-it-twice): the smallest (one entry point over a source seam, the commands' differences as a "reading" kind inside the core), a pure core (one rules function over gathered facts), and one built from the two callers (an open side as a session that picks its adapter). A fourth reader made the test and wait inventory. All three designs agreed on: one closed state set with closed reasons; one words file per command, the only place that builds that command's texts; the client in its own CLI files with the core holding only its port; the four loops as rows of one table in the wait engine; `status --at --run`'s queueing of both sides staying in its command; the current side left on its own `stateOf`.

1. **The core is a pure decision over facts.** One synchronous function, `decide(side, file)`, applies the five rules in one written order and returns a state from a closed set. Each adapter only gathers facts. A table test states a row as "these facts, then this state, these words in `status --at`, these words in proof", with no store, daemon or checkout.
   - Why: three blockers were one copy behind the others (reviews 0.1.597 B1, 0.1.612 B1, 0.1.675 B1). With one function, a new reason is one variant, and the compiler names both words files.
   - Rejected: a "reading" kind (`compare`, `prove`) inside the core. It puts the commands' names in the core, and each new difference widens the interface. The differences that are behaviour, not words, become side facts the command states (decision 3).
2. **A side is opened as a session, the shape proof's `OpenSide` has.** `keyed`, `admit`, `run`, then each file's state. Two adapters: the temporary checkout and the commit daemon. The command picks the adapter: proof's rule "a green side with no condition and no repeat reads the commit daemon" is spec 023 D7.6 and stays in `proof.ts`; `status --at` picks the daemon with `--run` or `--wait`.
   - Rejected: one request type that picks the adapter inside the core (it moves D7.6 into the core as a guess from three fields).
   - Rejected: a session `ask` for `status --at --run`. The working tree's queue runs between the commit daemon's steps (`queueBoth`, R1), so the ask and the wait stay in the command; the daemon adapter has a read half that takes the ask as it was last read.
3. **Behaviour differences are stated by the command as side facts**, in closed sets:
   - a keyed file in a changed tree: `status --at` reads not comparable; an unconditioned proof side runs it, counts it and stores nothing (`proof-run.ts:164`); a conditioned proof side reads not comparable (`proof-side.ts:138-149`);
   - which stored results are read: any (`status --at`, proof's green side on the daemon), only a failure that records where in its test it happened (proof's checkout sides, `reusable`), none (a side under a condition or repeated).
   - which files a setup that is not ready answers (added 2026-11-30, review `reviews/0.1.682.md` B1): only a file with no row (`status --at`, which reads the rows the store still holds), or every file (proof, whose `readyTree` gives the failure to every file before any row is read);
   - a terminal ask (the same review, B2): proof's budget, refused, failed or missing ask answers every file of the ask before its row, key or records are read, also when a result arrives meanwhile. `status --at` has no such file fact: a failed ask is the run's problem and the file keeps its row.
4. **Words stay per command.** `src/cli/status-at-side-words.ts` maps a state to today's `SideState`; `src/cli/proof-side-words.ts` maps it to today's `SideFile`, with `sideOutageText` and the texts of `blockedTexts`. `SideState` and `SideFile` do not change: they are the JSON and the verdict's input.
5. **The client lives in `src/cli/commit-daemon/`; the core holds its port.** `src/core` never imports `src/cli`, and the wait engine is in `src/cli/wait/`. The command builds the real client and gives it to the daemon adapter; tests give a stand-in, as they give `AtDaemons` today. `AtDaemons` keeps its shape and extends the port, so the tests that pass their own keep compiling.
6. **The four loops become rows of one table in the wait engine**, after they are pinned. Order inside the row: first a clock and pause port on the loops as they are (`WaitPorts`), then stepped-clock pins of each loop's reads, pause and end, then the move.
7. **Pins first, through the commands.** Row 023-95 adds tests only, and passes on the unchanged source. It is the proof, for every later row, that nothing a user sees moved.
8. **The run path stays as it is.** A checkout side's run goes through proof's `runFiles` to the gate's child (`status-at-run-child.ts`, `runGateFiles`), which card 4 owns next. The checkout adapter takes the run as a port and is generic over what a run returns.
9. **Order.** The card's brief named the daemon adapter before proof. Kept, with one change: each adapter lands with its `status --at` reader first (the reader with the plainer output and the most command-level tests), then proof moves onto both.

## The module

`src/core/commit-side/`, entry file `side.ts`, no barrel (row 015-110). It never imports `src/cli`.

| File | Holds |
|---|---|
| `side.ts` | the state set, the facts types, `decide`, the session types (`OpenSide`, `SideAnswer`) |
| `needs.ts` | `needsOf` (moved from `status-at-run-select.ts`), and from 023-103 the one "git does not hold it" predicate the daemon shares |
| `checkout.ts` | the temporary checkout adapter: gathers facts from `keysAtCommit` or `sideKeys`; runs through a port |
| `daemon.ts` | the commit daemon adapter: gathers facts from the daemon's rows in the shared store, its setup and its asks; its session asks and waits through the client port |
| `client.ts` | the port `CommitDaemonClient` (types only) |

### Interface

```ts
// The closed state set. Reasons are data; no text is built here.
export type CommitSideState =
  | { state: "result"; key: CheckKey; records: readonly ResultRecord[];
      /** The side's own tree wrote a record at the key. */ byTree: boolean;
      /** This call's ask queued it and the tree wrote it. */ ranHere: boolean }
  | { state: "to run"; key: CheckKey; store: boolean }            // a checkout file with no readable result
  | { state: "pending"; key: CheckKey | ""; phase: "queued" | "running" | "setting up" }
  | { state: "not selected"; key: CheckKey; closure: "complete" | "incomplete" | "unchecked" }
  | { state: "no result"; key: CheckKey }
  | { state: "absent" }
  | { state: "not run"; why: { kind: "setup"; text: string; group?: string } | { kind: "budget" } }
  | { state: "not comparable"; why: NotComparable }
  | { state: "not determined"; why: NotDetermined };

export type NotComparable =
  | { kind: "changed"; changed: Changed; condition: boolean }     // rule 1
  | { kind: "keyer changed"; detail: string }                     // at-keys-side.ts:110-120
  | { kind: "imports"; path: RelativePath; code: string }         // D5.2, proof only
  | { kind: "needs"; path: RelativePath }                         // rule 2, the call's own check
  | { kind: "daemon refused"; text: string }                      // rule 2, the daemon's words
  | { kind: "own only"; text: string };                           // rule 3

export type NotDetermined =
  | { kind: "unreached"; why: Unreached }                         // no daemon, a failed read, the budget
  | { kind: "ask"; why: "refused" | "failed" | "not kept"; text: string | null }
  | { kind: "keyer"; reason: NotDeterminedReason; detail: string }
  | { kind: "checkout failed"; reason: string; detail: string }
  | { kind: "listing incomplete"; why: UnlistedWhy }              // rule 5, the listing never completed
  | { kind: "no runner lists it"; source: "checkout" | "daemon" } // rule 5, a completed listing
  | { kind: "no longer listed" }
  | { kind: "unkeyed"; at: "open" | "read" }                      // rule 4
  | { kind: "closure not stored" }
  | { kind: "kept"; why: KeptWhy };                               // the daemon kept no result, and why

export function decide(side: SideFacts, file: FileFacts): CommitSideState;
```

`SideFacts` is what holds for the whole side: its source, the commit, the setup (ready, installing, failed with its text, changed, unreached), the changed path, the checkout's failure, whether the listing completed and if not why (as data), whether the call knows the change's selection, and the two facts of decision 3. `FileFacts` is what was read for one file: whether the commit's tree holds it; how it is listed (keyed with its key, unkeyed, what the keyer said, unlisted and whether it was listed before); a missing import; what it needs that git does not hold, and who said so; whether it lists a folder, with the daemon's text; the records at its key, each marked when the side's tree wrote it; whether a stored failure lacks its stage; pending; whether an ask queued it; why the daemon kept no result; what its runner told of its closure. The row's worker writes the exact fields; a fact that was not gathered is absent, and a rule whose fact is absent does not fire.

Rule order, written once in `decide`:

1. Setup: a changed daemon tree is not comparable for every file. The other setup phases answer only a file with no row (step 2): a file that has a row reads its key and results whatever the setup says, as `status-at-commit-rows.ts:127,131,172-192` has it; proof's session reads no row until the setup is ready, so every file of it is unlisted then.
1a. The daemon's refusal (rule 2, the daemon's words), before the row and the key, as both daemon readers have it (`status-at-commit-rows.ts:128-131`, `proof-green-run.ts:143-145`).
2. Listing (rule 5): an unlisted file reads the setup first (unreached is not determined; failed is not run (setup); installing is pending (setting up)); else it is absent when the commit's tree lacks it; else the checkout's failure; else the incomplete listing's reason; else no longer listed; else no runner lists it. What the keyer said: absent, changed (not comparable) or its reason.
3. Key (rule 4): unkeyed, then a closure not stored for the key.
4. Changed tree (rule 1), by the side's fact: not comparable, or go on with `store: false`.
5. Closure (rule 2): a missing import, then needs, the call's own check.
6. Folder (rule 3): only another tree's records is not comparable; otherwise only the tree's own records count.
7. Records: a readable result; else the ask's or the budget's answer; else pending; else its project's failed setup; else why the daemon kept none; else not selected; else to run (checkout) or no result. Pending comes before the kept reason, as both readers have it today (`status-at-after.ts:44-66`, `proof-green-run.ts:162-164`): a file queued again reads pending, not a stale summary (corrected 2026-11-30 on the worker's question in row 023-96, which also adds an unreached reason for a failed read of the commit's tree, `proof-green.ts:291`).

Corrected 2026-11-30 after the coordinator read row 023-96's `decide` against the four readers (steps 1, 1a and 2 above; pins O1 and O2 of row 023-95 hold both on the unchanged source). The `absent` state carries the keyer's own detail when the keyer said it, so proof prints the keyer's words and builds none. Corrected again after review `reviews/0.1.682.md` (FAIL, B1 and B2): the order belongs in `decide`, and no adapter drops a fact it has in order to make an order come out. Where the commands differ, the command states a behaviour fact (decision 3): the setup's scope, and a terminal ask, which comes right after the setup checks.

Invariants a caller must know:

- `decide` is total, synchronous and never throws. Trouble with one file is that file's state.
- Facts are gathered while the store is open, and the answer's states are fixed when it returns (today's rule at `status-at-call.ts:155-162`).
- Session order: `keyed`, `admit`, `run`, then the states. On the daemon, `run` with no `admit` before it runs nothing (`proof-green.ts:170`). On a checkout, `admit` does nothing.
- Every wait and request of a daemon side ends by the bounds the command gives (`askBy`, `bound`); proof gives one deadline as both.
- A `CheckoutFailed` is a state. Any other throw rejects, after the checkout is removed (`BeforeRemove`'s contract).

### Usage

```ts
// plain status --at (status-at-commit.ts)
const side = await checkoutSide({ kind: "commit", commit, paths, hooks: { whileOpen: probe.whileOpen } }, { keying });
const state = (ref) => statusWords(side.state(ref), words);            // today's SideState

// status --at --run, --wait (status-at-call.ts readAfter): the command asked and waited already
const side = daemonSideRead(main, { asked: atQueue, root, commit, paths, own, selection });
const state = (ref) => marked(ref, statusWords(side.state(ref), words)); // marked: Y3's changedSince, stays in the command

// proof, a checkout side (proof.ts sideOf, withGreen under a condition or repeat)
const red = await checkoutSide({ kind: "side", side, files, also, removed, hidden, listed }, { keying, run: runFiles },
  (open) => open.run(open.keyed.map((f) => f.ref)));
const file = (ref) => red.ran.get(testFileId(ref)) ?? proofWords(red.state(ref), words); // today's SideFile

// proof, the green side on the commit daemon (proof.ts withGreen)
const green = await daemonSide({ root, head, files, named, by }, { client }, body);
```

### What it hides

The store rows and `KeyAt`; `committedBlobs`; `needsOf`; `liveRows`, `daemonKeyed`, `wokenKeyed`; the setup read; the merge of the asks' `refused` and `ownOnly`; which records the commit worktree wrote; the facts behind `unlistedWhy` and `blockedTexts`. A caller sees the session, the states and its own words file.

### Adapters and the test adapter

- Temporary checkout: wraps `keysAtCommit` (`status --at`: CI's export, `narrowedOrAll`, the hooks) and `sideKeys` (proof). No third keyer.
- Commit daemon: today's `rowsSide`, `withGreenDaemon`, `proof-green-rows.ts` and `proof-green-run.ts` as one gatherer, with the session over the client port.
- Tests: the table gives `decide` facts as literals. The session tests give a stand-in client (the commit members of `test/cli/status-at-kit.ts` `standIn`) and a scratch store. Two real adapters and a table: a real seam.

## The wording pairs (what the pins hold)

Each line is one state the two commands, or two readers, word differently today. Row 023-95 pins each through its command; row 023-96's table holds the same literals at the new interface. "Not asserted" is from the inventory at `e853f65bdf`.

| # | State | `status --at` today | proof today |
|---|---|---|---|
| W1 | the daemon could not key it | `status-at-commit-rows.ts:133` "its commit daemon could not key it" (not asserted) | `proof-green-rows.ts:41` "... (a runner call failed there)" at the listing; `proof-green-run.ts:145` without the suffix after the ask |
| W2 | not listed, the listing complete | daemon: `status-at-commit-rows.ts:191` "its commit daemon lists no such test file at <c>" (not asserted); checkout: `status-at-commit.ts:109` "no runner lists it at <c>" | `proof-green.ts:180`, `proof-side.ts:207` "no runner lists it at <c>" |
| W3 | the listing never completed | `status-at-commit-rows.ts:190` with `RUN_RETRY` | `proof-green.ts:231` with `PROOF_RETRY` |
| W4 | the daemon's setup failed | `status-at-commit-rows.ts:186` `not run`, reason `setup`, with its text | `proof-green.ts:264` "the commit daemon's setup at <c> failed: <text>" |
| W5 | the daemon's tree changed | `status-at-commit-rows.ts:127` not comparable, `changedText` | `proof-green.ts:265` unknown, `changedText` |
| W6 | still setting up | `status-at-commit-rows.ts:187` `no result`, pending `setting up`, an empty key | `proof-green.ts:251,266` "not run (budget)" |
| W7 | no daemon reached, or its read failed | `status-at-commit-rows.ts:184` the problem, or "no commit daemon serves <c>" (not asserted) | `proof-green.ts:255` the problem, or budget when late; `:260` "its commit daemon at <c>: <read>" |
| W8 | the checkout failed | `status-at-commit.ts:94,108`, `status-at-report.ts:147` "<reason>: <detail>" | `proof-side.ts:204` "<detail>", through `sideOutageText` (`:209`) |
| W9 | the version lacks the file | the state `absent` | `proof-side.ts:204` unknown "<path> does not exist at <c>" (`at-keys-checkout.ts:177`) |
| W10 | a keyed file in a changed checkout | `status-at-commit.ts:104` not comparable | runs, counts, stores nothing (`proof-run.ts:164`); under a condition `proof-side.ts:142` "<changedText>; the condition is not known to hold" |
| W11 | needs a path git does not hold | `status-at-commit-rows.ts:129` the daemon's text | `proof-side.ts:156`, `proof-green.ts:147` "needs <path>" from the call's own check; `proof-green-run.ts:143` the daemon's text |
| W12 | a folder reader with only another tree's result | `status-at-commit-rows.ts:135` not comparable | `proof-green-run.ts:149` unknown, the same text |
| W13 | its row is gone after the ask | as W2 | `proof-green-run.ts:144` "its commit daemon no longer lists it" (not asserted) |
| W14 | no result after the wait | `status-at-after.ts:66` "its run kept no result: <summary>", else `no result` | `proof-green-run.ts:164` "its commit daemon kept no result for it" (not asserted) |
| W15 | still queued or running at the end | `status-at-commit-rows.ts:143`, `status-at-after.ts:44` `no result`, pending | `proof-green-run.ts:162-163` "not run (budget)" |
| W16 | its closure is not stored for its key | no such state | `proof-green-rows.ts:43` |
| W17 | a stored failure with no stage | read as stored | checkout: run again (`proof-side.ts:157`); daemon: read as stored (`proof-green.ts:148`) |
| W18 | who wrote the result | `status-at-commit-rows.ts:137` origin `commit` when the commit worktree wrote it | `proof-green-run.ts:153` from `run` when the ask queued it and the commit worktree wrote it, else `store` |
| W19 | a remote outage in the reason | only inside `unlistedWhy` | at 0.1.680: every reason through `sideOutageText` (`proof-side.ts:209`) and `blockedTexts` (`proof-green.ts:230-239`). Since 0.1.687 (lane A's card 2, row 026-74): a checkout failure's detail reads as it is, `sideOutageText` is gone, and the blocked texts take the outage from the stored reason's value |
| W20 | left undecided by the body | no such state | "not run (not needed)" (`proof-side.ts:206`, `proof-green.ts:127`) |
| W21 | an unlisted file in a changed checkout | `absent` or not determined: only a keyed file reads not comparable | no such state |
| W22 | the ask refused, failed or not kept | `status-at-commit-ask.ts:90` the refusal as the problem; `:244` "the ask failed" | `proof-green-run.ts:62` "... took no run: <refusal>", `:66` "... kept no ask", `:68` "the commit daemon's ask failed" (none asserted) |
| W23 | its project's setup failed in the daemon | `status-at-after.ts:60` `not run`, reason `setup`, "<group>: <summary>" | no such state |
| W24 | the change did not select it | `status-at-commit-rows.ts:144-145` `no result`, `notSelected`, with the closure | no such state |

Three of these differ in what happens, not in words (W10, W17, and W11's two sources); they are decision 3's facts and `needs`'s source. `status-at-after.ts:57` ("the daemon stored it at key ...") was taken here as not reachable for the commit side. Wrong (review `reviews/0.1.685.md` B1, 2026-11-30): `rowsSide` reads the daemon's rows at two moments, before its git read for each file's row and key, and after it, inside `reasonOf`, for why a queued file has no result at that key. A row that changes in between reaches that answer, and the same gap decides which key and result the command prints. The daemon adapter keeps both observations as facts: the caller's early rows for the listing and the key, the later rows for pending and the other-key reason, and the early row's own pending mark, read last. Reading the rows once would change what the command prints in that gap, so it is a proposed row (023-105), not part of this card.

## Tests: replace, don't layer

- New: `test/cli/commit-side-pins-status.test.ts` and `commit-side-pins-proof.test.ts` (023-95); `test/commit-side/decide.test.ts`, the table (023-96); `test/commit-side/checkout.test.ts` and `daemon.test.ts`, each adapter's facts over a scratch store (023-97, 023-98); `test/cli/wait/commit-loops.test.ts`, the loops on a stepped clock (023-102).
- Moved to the table or the words tests, each case named in the row's notes: `commitState`'s cases in `test/cli/status-at.test.ts` (023-97); `readGreen` and `askGreen` in `status-at-arrival-late.test.ts` and `proof-green-foreign.test.ts` (023-100: they move to the daemon session or the table's own-only rows); `blockedTexts` and `unlistedWhy` in `commit-force-check.test.ts`, `remote-outage-diagnostics.test.ts` and `status-at-unlisted.test.ts` (023-100: they import the proof words file).
- Moves its import: `test/commit/held.test.ts` reads `needsOf` from the core (023-96).
- Stay, unchanged: every test through `statusAtCommand`, `prove()`, a child process or the real CLI. They prove nothing a user sees changed. A row that must edit one of them reports it before the edit.

## Counts that must move

| Count | Now | Target | Row |
|---|---|---|---|
| Readers that apply the five rules | 4 | 0; one `decide` | 023-100 |
| `unknown(` sites in `proof-side.ts`, `proof-green.ts`, `proof-green-run.ts` | 26 | 0; proof's reasons are built in `proof-side-words.ts` only | 023-100 |
| Commit-side `SideState` literals in `status-at-commit.ts`, `status-at-commit-rows.ts`; `commitState` | 16, and 1 function | 0, gone; built in `status-at-side-words.ts` only | 023-98 |
| Reader sites that map `changedText` | 4 | 0 (the two words files map it) | 023-100 |
| `proof-green-rows.ts`, `proof-green-run.ts` | 288 lines | deleted | 023-100 |
| Different `status-at-*` files `proof*.ts` imports | 11 | at most 4 (`status-at.ts`, `status-at-report.ts`, `status-at-run-child.ts`, `status-at-run-outcome.ts`: the entry's types and the gate child's path) | 023-101, and the cleanup with it: the four listing constants both words files print moved to `src/cli/commit-side-listing-words.ts`, and `status-at-unlisted.ts` went with its two functions, which had lost their callers |
| `status-at-commit-ask.ts`; client code in `status-at-daemons.ts`, `status-at-start.ts` | 3 files | `status-at-commit-ask.ts` deleted; the commit daemon's members in `src/cli/commit-daemon/` | 023-101 |
| Loops with their own `sleep` in the client and `proof-green.ts` | 4 | 0; 4 rows of one table in `src/cli/wait/` | 023-102 |
| Copies of "git does not hold it" | 2 (`needsOf`, `commit-start.ts:86-103`) | 1 predicate, the daemon's folder rule an explicit option | 023-103 |
| `test/commit` files that import `src/cli` for this module | 1 | 0 | 023-96 |
| Dead exports (`selector`, `commitAfter`) | 2 | 0 | 023-96 |
| Reason texts with no assertion | 8 | 0 | 023-95, 023-102 |

The review checks the counts, and that no rule is left in a caller: after 023-100, a grep for `provenance.worktreeId ===`, `row.key === null`, `refused.get(` and `ownOnly` in `src/cli` finds only the words files and the client.

## Not in scope

- The current side. `status --at` keeps its `stateOf` over raw records (`status-at-now.ts`, `status-at-after.ts` `nowAfter`), apart from the core's standing. Moving it onto standing could change what `status --at` prints for the working tree, so it is the human's: proposed row 023-104.
- `status --at --run`'s queueing of both sides, its joins, estimates and report (`status-at-call*.ts`, `status-at-queue.ts`, `status-at-join.ts`, `status-at-estimate*.ts`, `status-at-report*.ts`). They keep `CommitAsked`.
- The run path and the gate child (`proof-run.ts`, `status-at-run-child.ts`, `status-at-run-outcome.ts`, `code-gate-files.ts`): card 4.
- `refuse` and `diffSelected` (`status-at-run-select.ts`): the probe of what `--run` would queue (`status-at-next.ts`), a selection, not a reader.
- `test/daemon/at-asks-running-unknown.test.ts` imports two constants of `status-at-estimate.ts`: the estimate, not the commit side. Left for a quality row.
- `src/core/proof/*`, `core/commit/at-keys-verify.ts`, `held.ts`, `at-keys-ci-proof.ts`, `at-keys-walk.ts`, `core/checkout/*`, `core/daemon/at-asks.ts`: left alone, as the card says.
- Any key, store format, socket type or response field.

## Rows (spec 023; approved: the human, 2026-11-30, task 8e9f68fe: implement all Strong cards)

1. **023-95, pins: both commands' commit-side words.** Tests only; no file under `src/` changes. Done when: each wording pair W1 to W24 has a named case in `test/cli/commit-side-pins-status.test.ts` or `test/cli/commit-side-pins-proof.test.ts` with today's text as a literal, or the notes cite the existing test and line that already asserts it; the 7 unasserted reader texts are asserted; a pair no command-level fixture can reach is pinned at the lowest function that builds it today, and the notes say so; both files pass on `e853f65bdf`'s source.
2. **023-96, the commit side module: the state set, the facts, the rules, the two words files.** No reader calls it yet. Done when: `src/core/commit-side/side.ts` exports the state set, the facts and `decide`; `src/cli/status-at-side-words.ts` and `src/cli/proof-side-words.ts` map every state, and adding a state or a reason does not compile until both map it; `test/commit-side/decide.test.ts` has a row per pair W1 to W24 and per rule, each with the facts, the state and both commands' words as literals citing today's file and line; `needsOf` lives in `src/core/commit-side/needs.ts` and `test/commit/held.test.ts` imports nothing from `src/cli`; `selector` and `commitAfter` are deleted; every existing test passes unchanged; `src/core/commit-side/` imports nothing from `src/cli`.
3. **023-97, the temporary checkout adapter; plain `status --at` reads through it.** After 023-96. Done when: `src/core/commit-side/checkout.ts` gathers the side's and each file's facts from `keysAtCommit`; `status-at-commit.ts` builds no `SideState` literal and takes each state from `decide` through the status words; `commitState` is gone and its cases in `test/cli/status-at.test.ts` are rows of the table, each named; `test/commit-side/checkout.test.ts` covers a failed checkout, a changed checkout, an absent file and an unlisted file; the pins and every plain `status --at` test pass unchanged.
4. **023-98, the commit daemon adapter; `status --at --run` and `--wait` read through it.** After 023-96; beside 023-97 (no shared file). Done when: `src/core/commit-side/daemon.ts` gathers the facts `rowsSide` reads today (the rows, the setup, the asks' refusals and folder readers, the records and their writer, pending, the selection, why the daemon kept no result, the listing's reason as data); `status-at-commit-rows.ts` builds no `SideState` literal; the commit side no longer calls `reasonOf`; `test/commit-side/daemon.test.ts` covers each fact over a scratch store; the pins and every `--run` and `--wait` test pass unchanged.
5. **023-99, proof's checkout sides on the checkout adapter.** After 023-97. Done when: the checkout adapter opens a side of `sideKeys` as a session whose run is a port; `proof-side.ts` holds no `unknown(` and no rule (`changedText`, `missingImport`, `needsOf`, `reusable` are called by the adapter or the words only); the session's facts carry decision 3's two facts and the table has their rows (W10, W17); the pins and every `proof-*` test pass unchanged.
6. **023-100, proof's green side on the daemon adapter.** After 023-98 and 023-99. Done when: the daemon adapter opens the green side as a session (ready, keyed, admit, run) over the client port; `proof-green-rows.ts` and `proof-green-run.ts` are deleted; `proof-green.ts` holds no `unknown(` and no rule; the tests that imported `readGreen`, `askGreen`, `blockedTexts` and `unlistedWhy` test the session, the table or the proof words, each named; the pins and every `proof-*` test pass unchanged; the greps of "Counts that must move" give their targets.
7. **023-101, the commit daemon client out of the `status-at-*` files.** After 023-100. A move: no logic changes. Done when: `src/cli/commit-daemon/` holds the client (the commit members of `AtDaemons` and `realDaemons`, all of `status-at-commit-ask.ts`, the commit daemon's start and serve wait, `commitAllowlist`, `environmentOf`, `greenDaemon`, `keptAlive`, `idOf`); `src/core/commit-side/client.ts` is its port and `AtDaemons` extends it; `status-at-commit-ask.ts` is deleted; `proof*.ts` imports at most 4 different `status-at-*` files; every test passes with only import lines changed.
8. **023-102, the client's waits through the wait engine.** After 023-101. Done when, in this order as commits: the four loops take their clock and pause from `WaitPorts`, logic unchanged; `test/cli/wait/commit-loops.test.ts` pins each loop on a stepped clock (what it reads per turn; its pause, 250 ms or 100 ms, capped at the time left; one read made even when the wait is over; `askBy` against `deadline`; each end and its text, the three serve texts among them); the loops are 4 rows of one table in `src/cli/wait/` with one decision function and one loop, and the same pins pass unchanged; no `sleep` or `node:timers/promises` is left in `src/cli/commit-daemon/` or `proof-green.ts`; `keptAlive` still wraps what it wraps today.
9. **023-103, the daemon and the calls share one "git does not hold it" predicate.** After 023-96; beside 023-99 or 023-100. Done when: `src/core/daemon/commit-start.ts`'s `needs` and `needsOf` call one predicate in `src/core/commit-side/needs.ts`; the daemon's folder rule (a listed folder is held when the tree lists exactly the names the commit tracks, row 023-64) and the caller's generated inputs are named options of it; `test/daemon/at-asks*.test.ts`, `test/commit/held.test.ts` and `status-at-commit-refused.test.ts` pass unchanged; the benchmark's `@quick` group, 0.1.680 paired with the candidate, is in the row's notes (`docs/process.md` step 6c).

Proposed, separate (board row 023-104, not approved; the human decides): `status --at` reads the working tree's side from the core's standing, so one place says what a test file's state is now. It may change a word `status --at` prints for the working tree; the row starts with a count of where the two differ.

## Process

- Workers: `--backend antigravity --model gemini-4-neon --effort high`, `/worker` (board, Standing models, the override of 2026-11-30). Reviewers: `--backend codex --model gpt-6.1-sol --effort high`, pinned to the candidate's SHA, told to check the counts and that no rule stays in a caller.
- Waves and candidates: 023-95 beside 023-96 (candidate 1); 023-97 beside 023-98 (candidate 2); 023-99, then 023-100, with 023-103 beside them (candidate 3); 023-101, then 023-102 (candidate 4). At most three workers at once; no new wave while the one-minute load is above 16.
- Lanes: no other lane works in these files. Lane A's card 2 edits `src/cli/remote-outage-text.ts`; rows 023-99 and 023-100 move its call sites in `proof-side.ts` and `proof-green.ts` into `proof-side-words.ts` and edit no line of that file. The lane's coordinator (b5be8b17) is told before those rows start.
- Card 4 (the gate session, spec 020) starts after candidate 4 lands: it shares `code-gate-files.ts`'s callers with the run path this card leaves alone.
