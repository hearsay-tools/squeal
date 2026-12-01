# 005 wave 33: pins before the list of per-session rows (rows 005-131 to 005-133)

The told-facts piece of the architecture recount of 2026-12-01 (`../research/told-facts.md`; the human, 2026-12-01, task 8e9f68fe: "Build as before"). Coordinator: session 8690bf64. Three workers in parallel, each `Use /worker.`, shape: slice. Then one candidate, CI, review, landing.

This wave changes no file under `src/`. It adds tests that hold today's behaviour at the places the next waves move: the tell sequence (`src/core/delivery/delivery.ts` `deliver`), registration (`register.ts`) and the end of a session (`expiry.ts`). Every test of this wave passes on the unchanged source. If you believe a source line is wrong, write it in your notes; do not change it.

Read first, all three: `../research/told-facts.md` (the 21 rows, and the 79 order rules with the test each is pinned by), then the three source files above. Test fixtures to copy from: `test/delivery/counts-owed.test.ts` (a real store, `createDelivery`, a state sink), `test/state/helpers.ts`, `test/delivery/fakes.ts`, `test/harness/helpers.ts` with `test/harness/test-command-deny.test.ts` (hooks run in process), `test/delivery/idle-cost.test.ts` lines 15 to 40 (a `Proxy` that counts store reads).

Rules for all three:

- `pnpm install --frozen-lockfile` first. No `pnpm run build`. No full suite, no `squeal run --all`.
- Run a test file you wrote directly, one file at a time, always with a timeout: `timeout 600 pnpm exec vitest run <file>`. Before you finish, read `squeal status --wait 60000 <your test files>` and quote it; if it stays pending under load for 20 minutes, say so and quote your direct runs.
- `pnpm run lint` and `pnpm run typecheck` clean. Test files stay under about 300 lines: split by scenario group.
- Expected values are written in the test file (`toEqual` with literals or `toMatchInlineSnapshot`), never in a `__snapshots__` file: a reviewer must see a changed trace in the diff.
- No sleeping for a real clock, no real daemon unless the test you copy from starts one. Inject `now`.
- Never run a script under `evals/bin`.
- Final message: the commits, each test file with its case count, the checks you ran with their output, every rule number you could not pin and why.

## Breaking a rule to prove its pin (rows 005-132 and 005-133)

A pin counts only when it fails with the rule broken. Prove it in a scratch copy, never in your worktree (your worktree's Squeal daemon would run hundreds of test files for each edit of `delivery.ts`):

```sh
SCR="$(mktemp -d)/mut"
git worktree add --detach "$SCR" HEAD
ln -s "$PWD/node_modules" "$SCR/node_modules"
# for each rule: copy in your new test files if the pin is new, apply the mutation to "$SCR/src/...", then
(cd "$SCR" && timeout 600 node_modules/.bin/vitest run <test file> -t '<test title>'; echo "exit $?")
git -C "$SCR" checkout -- src          # undo the mutation before the next one
# when all are done
git worktree remove --force "$SCR" && git worktree prune
```

Call `node_modules/.bin/vitest` directly there, never `pnpm exec` (it would reinstall through the link). One mutation at a time. The mutation for each rule is the smallest edit that breaks only that rule and still compiles; the table below names it where it is not obvious. Record every rule in your notes file as one table line: rule number, the mutation as a one-line diff, the test file and title, the result (`fails as expected`, or `still passes`). A pin that still passes is not a pin: write a new test for the rule in this row, and prove that one.

## Row 005-131: the store trace of every delivery kind

Outcome: one helper and a set of tests that record, for each kind of call on `HarnessDelivery`, three things: the ordered list of store and clock reads and writes, the value returned, and the worktree's `meta` rows afterwards. Any later change that moves a read, adds a write or reads the clock a second time fails here.

1. `test/delivery/trace-store.ts`: `traced(store)` returns a `Store` that behaves as the given one and appends one line per call to a list: `<repo>.<method>` for every repo method (`consumers.get`, `views.list`, `knownStates.list`, `revisions.latest`, `worktrees.get`, `testFileKeys.list`, `transitions.history`, ...), `meta.get <row>`, `meta.set <row>`, `meta.delete <row>` with the row's name from `WORKTREE_META_ROWS` (`src/core/types/store.ts`; match the key's prefix, longest first; another key prints as it is), and `begin`, `commit` or `rollback` around `transaction`. Wrap every repo with one generic `Proxy`, so a repo method added later is traced without an edit. `tracedClock(start)` returns a `now` that appends `now` to the same list and advances one millisecond per reading. `metaRows(store, worktreeId)` returns every `meta` row of the worktree as `{ <row name>: <parsed JSON, or the raw string> }`.
2. Scenarios, each its own `it`, in files `test/delivery/trace-register.test.ts`, `trace-boundary.test.ts`, `trace-stop-prompt.test.ts`, `trace-idle.test.ts`, `trace-end.test.ts`:
   - register: a session not registered before, with no daemon and with a live daemon that listed test files; a session still registered (a second `register`); a session that unregistered and registers again (its parked registration is taken up); `inTurn`; `owesText`.
   - tool boundary (`onToolBoundary`): in a turn with nothing new; with a new failure; with only a daemon that went down; with only a hold that started; after the session's own edit (the first-edit line), then late, then caught up (copy the set-up from `test/delivery/late.test.ts` and `late-fixture.ts`); with the owed counts paid (`counts-owed.test.ts`); for a session not registered.
   - Stop (`onToolBoundary` with `stop: true`): nothing new; a new failure; a liveness change with no transition; `atRevision` not the latest. Prompt (`startTurn`): nothing new; after a Stop hold was counted. `peek`: nothing; a `pass-to-fail`. `endTurn`: with and without `handoff`.
   - the waiter (`waitForDelta` with `timeoutMs: 0`, one poll): in a turn; idle and owed nothing; idle, a file owed and no result; idle, a file owed and its failure landed; the same poll twice with nothing changed (the second reads only the change marker).
   - the end: `unregister`; `expireConsumers` for a consumer 12 hours silent; for a waiterless one with `locksDir`; `dropGoneHarnesses`; `dropLeft`. Give the session a value in as many rows as the public interface lets you before the end (a delivered failure, a told hold, an edit, a leaving mark), so the trace shows each clear.
3. Each case asserts all three: the trace, the returned payload, `metaRows` afterwards. Where a value holds a temp path or a host fact, replace it before comparing; do not loosen anything else.

Owns: `test/delivery/trace-store.ts`, `test/delivery/trace-*.test.ts`, `tasks/005-131/notes.md`.

Done when: at least 30 cases over the five files, all passing on the unchanged source, each asserting trace, payload and rows. Prove the helper sees a moved read: in the scratch copy (section above) add a second `now()` in `deliver` and a second `store.views.list(consumer)` after line 307 of `delivery.ts`, one at a time, and quote the failing case for each in your notes.

## Row 005-132: every tell rule has a test that fails when the rule is broken

Outcome: for rules 1 to 49, 78 and 79 of `../research/told-facts.md`, a proven pin, and new tests where the table says none.

1. New tests first, in `test/delivery/order-rules-tell.test.ts` (split into `-stop`, `-waiter`, `-header` files when it passes 300 lines), each through `createDelivery`:
   - 4B: a consumer idle and marked leaving; a boundary whose `atRevision` is not the latest revision leaves it idle and leaves the mark.
   - 7: the waiter's poll for a consumer whose turn started between the read-only precheck and the transaction delivers nothing (make the precheck's last store read start the turn through a `Proxy`).
   - 8, the waiter half: a waiter's trim sees a pending pass of an owed file though the consumer holds a trusted mark.
   - 39: an empty waiter poll moves neither `lastSeenAt` nor `lastDeliveredAt`; a silent boundary moves `lastSeenAt` only; a delivery moves both.
   - 45: two groups, one changes kind: only that group is named in `groupTiersChanged`, and the next delivery names none.
   - 47: a delivery that pays the owed counts does not move the own count's start (`edits.since` stays; the next news says the count).
   - 79: a commit from a second connection during a waiter's empty poll is seen by the next poll; without one the next poll reads only the change marker.
   - One test each at `createDelivery` for the rules the table marks H (pinned only through hooks): 6, 14, 15, 41. Rules 17, 18 and 28 keep their hook pins.
2. Then the proof: break each of the rules 1 to 49, 78 and 79 in the scratch copy and record the result. Mutations where the table is not enough: 2: `const scope = idle && false ? owedScope(store, consumer) : null;`. 5: move the `startTurn` of line 300 to after the `if (!delivered)` block. 9: add `all();` after line 304. 13: `{ stop: false, transitions: ... }` at line 318; 14: `transitions: false` there. 16: drop the two `liveness ?` guards at 320 and 321. 20: `const tests = delta.entries.length > 0;`. 22: acknowledge right after line 330. 23: replace `!stop` at 335 by `true`, then by `false`. 32: remove the `once(` wrapper at 348. 33: call `live();` after line 358. 37: `editTold(notes, delta.entries, liveness)`. 38: `failed: false` at 393. 42: move `tellRevision` above the `if (!delivered)` block. 43, 45: write the told value before the changed check. 46: `const countsOwed = {};`. 48: `"news"` for both arms at 392. 49: `told.parts(notes?.sawEdit)`.
3. Rules 11, 12, 19, 27 and 44 are marked equivalent (no behaviour changes when they are broken today). Check each once with its mutation; if a test does fail, say which. Do not write tests for them.

Owns: `test/delivery/order-rules-tell*.test.ts`, `tasks/005-132/notes.md`.

Done when: the notes table has a line for each of the 51 rules; every rule not marked equivalent has a test that failed with its mutation; the new tests pass on the unchanged source.

## Row 005-133: the life of each row today, and the registration and end rules

Outcome: one table test that states, for each of the 21 per-session rows, what a registration and the end of a session do to it today; the deny across an end pinned as it is today; proven pins for rules 50 to 77.

1. `test/delivery/session-rows-life.test.ts`: a table with one entry per row of the design file's "The rows" table. For each: how the test gives the session a value in that row (through `createDelivery`, the hook functions under `src/harness/shared`, or, only where no public path exists, the row's own exported write function), and the expected state after each of: `unregister`; the 12 hour `expireConsumers`; a registration of a session not registered before (after an `unregister`, so the parked values come back); a registration of a session still registered. States: `cleared`, `kept`, `written` (with the value), `untouched`. The nine rows no end path touches are named in one exported list `LEFT_AT_END` with a comment that row 005-135 empties it. One more case: after an `unregister`, the session's slot name (`<session>\n<agent>`) appears in no `meta` row of the worktree except those in `LEFT_AT_END` and `registeredLeft`.
2. `test/harness/test-command-deny-resume.test.ts`, through the hooks as `test-command-deny.test.ts` does. Today's behaviour, each a case: (a) a session denied once, ended (`session-end`), started again under the same id (`session-start` with `source: "resume"`): its next answered test command runs, no deny. (b) the same, but another session of the worktree is denied between the end and the new start: the first session is denied once more. (c) a session denied once that starts again while still registered (no `session-end`; sources `resume`, `startup`, `clear`): not denied. (d) after `source: "compact"`: not denied. Name each case by what a user sees. Rows 005-135 and 005-136 will change (a) and (c).
3. `test/delivery/commit-told-resume.test.ts`: (a) a session told a commit report, ended and registered again with a `checks` key present is not told the report again. (b) the corner of the design file: it registers again while `squeal.config.json` has no `checks` key, the key is added before its first boundary: the report stays silent today (copy the set-up from `test/delivery/commit-update.test.ts` and `group-told.test.ts`). (c) a resumed session is not sent an unchanged group line again.
4. New tests for the registration and end rules without a pin: 53 (a registration with no `owesText` while an earlier text is still owed clears it), 59 (a registration told a stopped start does not hear it again at the next boundary; `test/harness/starting-second-session.test.ts` has the slow half), 76 (`dropLeft` keeps a consumer whose mark a boundary cleared between its read and its transaction). One test each at `createDelivery` for 54, 55, 68 and 77, which only hook tests pin.
5. Then the proof for rules 50 to 77 in the scratch copy, recorded as the section above says. Rule 56 is marked equivalent: check it once.

Owns: `test/delivery/session-rows-life.test.ts`, `test/harness/test-command-deny-resume.test.ts`, `test/delivery/commit-told-resume.test.ts`, `test/delivery/order-rules-register.test.ts`, `test/delivery/order-rules-end.test.ts`, `tasks/005-133/notes.md`.

Done when: the life table covers 21 rows by 4 moments; cases 2 (a) to (d) and 3 (a) to (c) pass on the unchanged source; the notes table has a line for each of rules 50 to 77, each not marked equivalent with a test that failed under its mutation.

## Review brief: the candidate of rows 005-131 to 005-133

Use /reviewer. Review the range `origin/main..` the SHA your task names. It adds tests and notes only.

1. No file under `src/`, `plugins/` or `evals/` changed.
2. The trace helper records every repo call, every `meta` read and write by row name and every clock reading; pick two scenarios and check the expected trace against the source by reading.
3. Take five rules of your choice from each of rows 005-132 and 005-133 (prefer the new tests), break each in a scratch copy as the wave brief describes, and confirm the named test fails. A pin that passes with its rule broken is a blocker.
4. The life table agrees with the design file's row table; a difference is a finding against whichever is wrong.
5. The deny cases state what the source does today, including (b).
6. No test sleeps on a real clock or depends on host load; say which, if any, look flaky.

Test policy: no full suite; read CI for the candidate. Single test files directly, one at a time, with `timeout 900`. No artificial load.

The candidate carries no version (tests only). Write `docs/specifications/005-agent-adoption/reviews/wave-33.md`: PASS or FAIL first, then blocking findings (B), should-fix (S) and notes (N), each with file and line and a failing scenario.
