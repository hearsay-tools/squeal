# 005 wave 37: remove repeated hook messages (rows 005-141, 005-142)

Approved by the human, 2026-12-01 (task `a446ff39`), after seeing a `UserPromptSubmit` (`SQUEAL · commit 1340fef at revision 6` + `Revision 6 (...): the 107 test files your edits affect have all run.`) followed two commands later by a `PostToolBatch` (`SQUEAL · caught up at revision 6` + `Revision 6 (...): the 107 test files your edits affect have all run.` + `All 107 test files your edits affect have run at revision 6, with no new failure.`). Coordinator: `a446ff39`.

Two rows on disjoint seams:

- **005-141** (on `origin/main`): in-message deduplication between `newsLine`, `editLines` (`caughtUpLine`, `lateLine`, `sawEditLine`) and `contentWords`, plus `evals/lib/squeal-text.mjs`. Zero overlap with lane T (`005-134`–`005-140`).
- **005-142** (on lane T's `cand/0.1.715`, `060579a886`, to land after `cand/0.1.715` reaches main): close an open `editsLate` slot and advance `edits.since` when a spoken news-header delivery (`startTurn`, `peek`, `waitForDelta`) has already told the agent all affected files ran.

---

## Row 005-141: stop repeating the own-edit count between the news header and edit lines

Use `/worker`. Shape: slice.

**Outcome:** A `caught up`, `late` (owed), or `sawEdit` message states the own-edit count once per message instead of repeating it on consecutive lines, `sawEdit` with all files already run no longer titles as `queued`, and `evals/lib/squeal-text.mjs` parses both the deduplicated format and older transcripts.

**Read first:** `src/core/delivery/header.ts` (`newsLine`, `fullLine`, `headerParts`, `ownCountText`), `src/core/delivery/format.ts` (`formatDelta`, `editLines`, `sawEditLine`), `src/core/delivery/late-format.ts` (`lateLine`, `caughtUpLine`), `src/core/delivery/content-title.ts` (`contentWords`), `evals/lib/squeal-text.mjs` (`OWN`, `CAUGHT_UNKNOWN`, `headerCounts`), `docs/specifications/005-agent-adoption/tasks/005-93/design.md` section 4.

**Contract:**

1. **`newsLine` (`src/core/delivery/header.ts`):**
   - Widen `told` on `headerParts` and `newsLine` to accept `caughtUp` and `sawEdit` (already on `Delta`, which `formatDelta` passes whole).
   - Leave out `ownCountText(own)` when the edit line immediately below already carries the exact same count:
     - `told.caughtUp !== undefined` (`caughtUpLine` carries `files`, `unknown`, and `revision`);
     - `told.editsLate?.kind === "owed" && (own?.unknown ?? 0) === 0` (`lateLine` carries `owed` and `files`; when `unknown > 0`, keep `ownCountText` so unknown files are never hidden);
     - `told.sawEdit !== undefined && own !== undefined && own.owed === own.files && (own.unknown ?? 0) === 0` (`sawEditLine` carries `queued N test files` or `affects N test files` and none have run; when `0 < own.owed < own.files`, `own.owed === 0`, or `unknown > 0`, keep `ownCountText`).
   - Do **not** change `showsOwnCount`: it still decides whether the delivery showed the consumer's own count (whether via `newsLine` or the edit line that replaced it).
   - When `newsLine` shows no own count (`own === undefined` or suppressed above), build the tail `rest = ${dormantListedText}${delays}${daemonText}`. If `rest !== ""` return `${revision.slice(0, -2)}:${rest}`; otherwise return `changedText(header) === "" ? null : ${revision.slice(0, -2)}.` (matching `fullLine`, so a message with no changed paths and no tail drops the bare `Revision N.` line below a title that already says `at revision N`). Make `newsLine` return `string | null`.
2. **`contentWords` (`src/core/delivery/content-title.ts`):**
   - For `sawEdit !== undefined`: `const did = header.noTestsAtEdit === true || delta.ownEdits?.owed === 0 ? "affects" : "queued";` so when all affected files already ran on the first edit, the title says `your edit affects N test files at revision R` instead of `your edit queued N test files at revision R`.
3. **Evals parser (`evals/lib/squeal-text.mjs`):**
   - Keep `OWN` first in `headerCounts` (so ordinary news headers and pre-`005-141` transcripts parse unchanged).
   - When `OWN` does not match, parse counts from:
     - `caughtUpLine`: `(?:All \d+ test files|The 1 test file) your edits affect (?:have|has) run at revision \d+(?:: \d+ with results, (\d+) with no result \(unknown\))?` -> `{ counts: [0, 0, unknown], news: true }`;
     - `lateLine` (owed): `^(?:(\d+) of )?[Tt]he (\d+) test files? your edits affect (?:has|have) not run,` -> `{ counts: [owed, 0, 0], news: true }`;
     - `sawEditLine`: `^Squeal saw your edit (?:and queued|, which affects) (\d+) test files?;` -> `{ counts: [queued, 0, 0], news: true }`.
   - Keep `squealEvidence` returning `pending: null` for a header with no own count and no edit line (such as a commit-only delivery with no edits).
4. **Tests first, then implementation.** Add assertions that:
   - `caught up` mentions `test files your edits affect` once (not twice), keeps `Revision N (changed ...).` when paths exist and drops bare `Revision N.` when paths and tail are empty;
   - `late` (owed, `unknown === 0`) mentions `test files your edits affect` once, and keeps `ownCountText` when `unknown > 0` or `kind === "unread"`;
   - `sawEdit` with `owed === files` and `unknown === 0` does not repeat `have not run`, while `0 < owed < files`, `owed === 0`, and `unknown > 0` keep `ownCountText`;
   - `sawEdit` with `owed === 0` titles as `your edit affects N test files at revision R`;
   - `test/evals/own-count.test.ts` round-trips real `formatDelta` output for `caughtUp` (`unknown: 0` and `unknown: 1`), `late` (`owed`, `unknown: 0` and `unknown: 1`), `sawEdit` (`owed === files` and `owed === 0`), and no-count commit deliveries.
   - Update existing test expectations in `test/delivery/` that pinned the removed duplicate header count on `sawEdit` / `late` / `caughtUp`.

**Owns:** `src/core/delivery/header.ts`, `src/core/delivery/content-title.ts`, `evals/lib/squeal-text.mjs`, delivery and eval tests touching these formats (`test/delivery/{news-header,late,edits,titles,repeated-facts,late-paths,late-cells,late-hung,late-one-delay,edits-confirmation,edits-no-edit-group}.test.ts`, `test/evals/own-count.test.ts`), `docs/specifications/005-agent-adoption/tasks/005-141/notes.md`.
**Leave alone:** `src/core/delivery/{delivery,edits,late,format}.ts`, `src/core/delivery/session-rows/`, `docs/board/`, `plugins/*/dist/`.

**Rules:** Run `pnpm install --frozen-lockfile` first. No `pnpm run build`. No full suite. Run touched test files directly (`timeout 600 pnpm exec vitest run <paths>`), plus `pnpm run lint` and `pnpm run typecheck`. Pure formatting change (no store, lock, or scheduler path touched; note in `notes.md`). Commit clean steps.

**Done when:** All contract points and tests pass; `pnpm run lint` and `pnpm run typecheck` clean; `tasks/005-141/notes.md` records commands, results, and any adjusted expectations.

---

## Row 005-142: close an open late state when a news header already tells the agent all affected files ran

Use `/worker`. Shape: slice. Baseline: `060579a886` (`origin/cand/0.1.715`, lane T).

**Outcome:** When `editsLate` is open and a spoken non-boundary delivery whose header shows the own count (`startTurn` / `UserPromptSubmit`, `peek`, `waitForDelta`) tells the agent all affected files ran (`own.refined && own.owed.length === 0`, `!failed`, change feed not late), it closes `editsLate` and advances `edits.since`, so the next `PostToolBatch` stays silent instead of repeating `SQUEAL · caught up at revision N`.

**Read first:** `src/core/delivery/delivery.ts` (`deliver`, `tellEdits` call site), `src/core/delivery/edits.ts` (`editNotes`, `recordNotes`, `tellEdits`, `lateOf`), `src/core/delivery/late.ts` (`lateNotes`, `forgetLate`, `endLate`, `editsLateRow`), `src/core/status/feed-late.ts` (`lateOf`), `test/delivery/late-paths.test.ts`, `test/delivery/trace-stop-prompt.test.ts`, `test/delivery/session-rows-bytes*.test.ts`, `docs/specifications/005-agent-adoption/research/told-facts.md` (the two lane T rules: a row stores the value as its writer gave it; a present slot counts as present).

**Contract:**

1. **Zero extra store reads:** `deliver()` already has `header.shown` (from `tellHeader`) when calling `tellEdits`. Pass `feedLate: lateOf(header.shown.daemon) !== undefined` (using `lateOf` from `../status/feed-late.js`) alongside `shown` and `failed` to `tellEdits` -> `recordNotes`.
2. **Close `editsLate` when news already reported completion (`src/core/delivery/edits.ts`):**
   - In `recordNotes`:
     ```ts
     const shownAll = !failed && lateOpen && lateness === null && counted && own.owed.length === 0 && shown && !feedLate;
     if (shownAll) forgetLate(store, consumer);
     const ended = !lateOpen || lateness?.caughtUp !== undefined || shownAll || failed;
     const move = counted && own.owed.length === 0 && shown && ended;
     ```
     (Check whether `forgetLate` writes `CLEAR` to `editsLateRow` cleanly without extra reads — yes, `writeLate(store, consumer, null)` writes `CLEAR` through `writeRow`.)
   - Keep every other path intact:
     - `Stop` (`stop: true`): `shown` is `false` (full header hides `ownEdits`) -> `editsLate` stays open and `edits.since` stays unchanged -> next `PostToolBatch` says `caught up`.
     - `countsOwed` (`first results in this worktree`): `shown` is `false` -> `editsLate` stays open -> next `PostToolBatch` says `caught up`.
     - Change feed late (`feedLate === true`): `editsLate` stays open because unread edits are not queued yet.
     - Owed files still pending (`own.owed.length > 0`): `editsLate` stays open.
     - New failure (`failed === true`): `endLate` still writes `{ ended: latestRevision }`.
     - Silent `startTurn` / `peek` / `waitForDelta` (no other news): returns `null`, never calls `tellEdits`, so `editsLate` stays open and `PostToolBatch` says `caught up` once.
3. **Tests first, then implementation:**
   - Update `test/delivery/late-paths.test.ts`:
     - Add a reproduction of the screenshot sequence: `late` -> affected file finishes + commit report -> `startTurn` delivers commit report with `have all run` -> `lateOpen()` is `false` -> next `boundary()` returns `null`.
     - Update the `startTurn`, `peek`, and `waitForDelta` recovery tests (currently asserting `lateOpen() === true` and `CAUGHT` on next boundary) to assert `lateOpen() === false` and next `boundary()` returns `null` (and `since` advanced).
     - Keep the `Stop` recovery test asserting `lateOpen() === true` and next `boundary()` says `CAUGHT`.
     - Add tests verifying `editsLate` stays open when `startTurn` delivers with `countsOwed` (`shown === false`), with a late change feed (`feedLate === true`), or while another edited file is still owed.
   - Check `test/delivery/trace-*.test.ts` and `test/delivery/session-rows-bytes*.test.ts`: if any case hits the new clear path, update its expected lines deliberately and list every changed trace/byte line in `notes.md`. Do not disturb unrelated trace lines.

**Owns:** `src/core/delivery/delivery.ts`, `src/core/delivery/edits.ts`, `src/core/delivery/late.ts` (only if a helper name/comment needs adjustment), `test/delivery/late-paths.test.ts`, any affected `test/delivery/trace-*.test.ts` and `test/delivery/session-rows-bytes*.test.ts`, `docs/specifications/005-agent-adoption/tasks/005-142/notes.md`.
**Leave alone:** `src/core/delivery/header.ts`, `src/core/delivery/content-title.ts`, `src/core/delivery/format.ts`, `src/core/delivery/late-format.ts`, `src/core/delivery/session-rows/`, `docs/board/`, `plugins/*/dist/`.

**Rules:** Run `pnpm install --frozen-lockfile` first. No `pnpm run build`. No full suite. Run `timeout 600 pnpm exec vitest run test/delivery/late*.test.ts test/delivery/edits*.test.ts test/delivery/trace-*.test.ts test/delivery/session-rows*.test.ts` (one or a few files at a time), plus `pnpm run lint` and `pnpm run typecheck`. Zero extra store reads on any path; one `CLEAR` write only when closing an already-open late state that otherwise triggered a later `caught up` boundary write (note in `notes.md`). Commit clean steps.

**Done when:** All contract points and tests pass; `pnpm run lint` and `pnpm run typecheck` clean; `tasks/005-142/notes.md` records commands, results, and every trace/byte expectation change.

---

## Review briefs

### Review 005-141
Use `/reviewer`. Review `origin/main..HEAD` of the `005-141` candidate.
Verify:
1. `caught up`, `late` (owed, `unknown === 0`), and `sawEdit` (`owed === files`, `unknown === 0`) do not repeat the own-edit count on consecutive lines.
2. `unknown > 0` on `late` (owed) and `sawEdit`, partial progress (`0 < owed < files`) on `sawEdit`, and `late` (`unread`) preserve every needed fact.
3. `sawEdit` with `owed === 0` titles as `affects`, not `queued`.
4. `newsLine` drops bare `Revision N.` only when count, changed paths, dormant, delays and daemon text are all absent; `showsOwnCount` semantics remain intact.
5. `evals/lib/squeal-text.mjs` accurately parses both the new deduplicated outputs (including `unknown > 0` never reading as `pass`, and no-count commit headers reading `pending: null`) and pre-`005-141` transcripts.
6. Bundles built with version bump, lint/typecheck/key-format/version-sensitive clean. Write `docs/specifications/005-agent-adoption/reviews/<version>.md`.

### Review 005-142
Use `/reviewer`. Review `origin/main..HEAD` of the `005-142` candidate (after lane T's `005-135`–`005-137` land on main).
Verify:
1. `startTurn`, `peek`, and `waitForDelta` close `editsLate` and advance `edits.since` (pruning `rekeyed`) when `shown && !failed && counted && owed === 0 && !feedLate`.
2. `Stop`, `countsOwed`, late change feed, still-owed files, and silent non-boundary calls keep `editsLate` open so `PostToolBatch` still delivers `caught up` once.
3. Delivered new failures still write `{ ended: latestRevision }` on every path.
4. Zero extra store reads; trace and byte-pin diffs are strictly limited to the intended clear/advance.
5. Bundles built with version bump, lint/typecheck/key-format/version-sensitive clean. Write `docs/specifications/005-agent-adoption/reviews/<version>.md`.
