# 005 wave 38: own-count excludes held non-edit groups and ignored-only revisions (row 005-143)

Approved by the human, 2026-12-01 (task `0a5a977f`). Observed in a mixed TypeScript/Python repository with an `at: "commit"` check group beside normal edit-triggered tests: (1) Squeal repeatedly fired `SQUEAL · results for your edits are late` for the `at: "commit"` test file beside `publish: 1 test file; 1 pending, waiting for a commit`; (2) git-ignored setup churn (`.venv/pyvenv.cfg`) before the agent's first edit triggered `SQUEAL · your edit queued 105 test files`. Coordinator: `0a5a977f`.

## Row 005-143: own-count excludes held non-edit groups and ignored-only revisions

Use `/worker`. Shape: slice.

**Outcome:** `readOwn` (`src/core/delivery/own-count.ts`) excludes unrun test files held for non-edit triggers (`commit`, `manual`, unasked `stop`) when the repository runs tests at `edit`, and ignores revisions whose changed paths are all `change.ignored === true`, using the earliest non-ignored non-start revision after `since` as its cutoff.

**Read first:** `src/core/delivery/own-count.ts`, `src/core/delivery/edits.ts`, `src/core/delivery/late.ts`, `src/core/delivery/registered.ts` (`changedAfter`), `src/core/state/groups.ts` (`onRequestFiles`, `testsAtEdit`, `groupTextsShown`), `src/core/daemon/check-groups.ts` (`heldUntilAsked`), `src/cli/status-wait-settled.ts` (`onRequestGroupsOf`), `test/delivery/edits-no-edit-group.test.ts`, `test/delivery/late.test.ts`, `test/delivery/trace-boundary-edits.test.ts`.

**Contract:**

1. **Ignored-only revisions (`src/core/delivery/own-count.ts`):**
   - Replace `changedAfter(store, worktreeId, { since, gaps }, revision)` inside `readOwn` with a local helper reading the same single `store.revisions.range(worktreeId, Math.max(since - 1, 0), revision)` query (zero extra store reads).
   - Skip revisions inside `gaps`, `trigger === "start"`, and `number <= since`. Find `firstEdit`: the earliest remaining revision that has at least one change with `change.ignored !== true`.
   - If `firstEdit === null`, return `null` (an ignored-only sequence never triggers `sawEdit`, `ownEdits`, or `editsLate`; `PASS -> FAIL` transitions and `(changed git-ignored ...)` headers stay unchanged because `delta.ts` and `liveness.ts` are untouched).
   - Filter `readRekeyed(store, worktreeId)` by `entry.last < firstEdit` (instead of `entry.last <= since`) and stamp owed files with `from: Math.max(entry.open, firstEdit)`. Earlier ignored-only revisions' re-keys do not bleed into a later real edit's count.
2. **Held non-edit groups (`src/core/delivery/own-count.ts`):**
   - Only when at least one `readRekeyed` entry has `entry.open !== null` (so zero extra reads when nothing is owed): read `root = store.worktrees.get(worktreeId)?.root`, then `policy = root === undefined ? null : readPolicy(root)`.
   - When `policy !== null && groupTextsShown(policy) && testsAtEdit(policy, keyRows)`:
     - Use `groupView(policy)` and `onRequestFiles(store, worktreeId, keyRows, policy, reads)` (sharing one `laneReads(store, worktreeId)` if `stop` groups are present).
     - An unrun (`entry.open !== null`) file `row` is held for a later moment when its group has `group.index !== null` and either:
       - `heldUntilAsked(group.at)` (`commit` or `manual`) and (`onRequest.has(id)` or `row.pending === null`); or
       - `group.at === "stop"` and `row.pending !== "running"` and not covered by an open `run-all` checkpoint, whole-group request (`reads.requests().requested.has(group.name)`), or narrow ask at `row.key` (`reads.requests().narrow.get(id) === row.key`).
     - Exclude held unrun files from **both** `rekeyed` and `owed` (never leave a held unrun file in `rekeyed` with `owed: 0`, which would falsely claim `"has run"`).
     - When `policy.checks.length === 0` or `!testsAtEdit(policy, keyRows)`, exclude nothing: default policies pay zero extra meta reads beyond the one `worktrees.get`, and 019-49 (`edits-no-edit-group.test.ts`) stays unchanged.
3. **Tests first, then implementation:**
   - Add `test/delivery/own-count-held.test.ts` covering:
     - mixed `edit` + `at: "commit"` repo: edit affecting both counts only the `edit` file, never fires `editsLate` for the held commit file, and advances `edits.since` when the `edit` file finishes;
     - edit affecting *only* an `at: "commit"` / `manual` / `stop` file: `readOwn` returns `files: 0, owed: 0` (no `sawEdit`, no `editsLate`, no false `has run`);
     - once a commit ask, narrow ask, whole-group request, or `run-all` checkpoint covers the held file (or it is running), it is no longer excluded;
     - `noTestsAtEdit` repo still counts affected files (019-49 preserved);
     - ignored-only revision (`change.ignored: true`) returns `readOwn === null` (no `sawEdit`, no `editsLate`), and a subsequent real edit excludes the earlier ignored revision's re-keyed files while counting its own.
   - Check `test/delivery/trace-*.test.ts` and `test/delivery/session-rows*.test.ts`: update only any exact `worktrees.get` line added where `owed.length > 0` in `readOwn`, and list every adjusted trace line in `notes.md`.

**Owns:** `src/core/delivery/own-count.ts`, `test/delivery/own-count-held.test.ts`, any affected `test/delivery/trace-*.test.ts` (strictly for the `worktrees.get` in `readOwn` when `owed.length > 0`), `docs/specifications/005-agent-adoption/tasks/005-143/notes.md`.
**Leave alone:** `src/core/delivery/{delivery,edits,late,header,content-title,format,registered}.ts`, `src/core/delivery/session-rows/`, `src/core/state/groups.ts`, `docs/board/`, `plugins/*/dist/`.

**Rules:** Run `pnpm install --frozen-lockfile` first. No `pnpm run build`. No full suite. Run `timeout 600 pnpm exec vitest run test/delivery/own-count-held.test.ts test/delivery/late*.test.ts test/delivery/edits*.test.ts test/delivery/ignored*.test.ts test/delivery/trace-*.test.ts` (in small batches if needed), plus `pnpm run lint` and `pnpm run typecheck`. Never write private repository names or absolute home paths. Commit clean steps.

**Done when:** All contract points and tests pass; `pnpm run lint` and `pnpm run typecheck` clean; `tasks/005-143/notes.md` records commands, results, and any adjusted trace lines.

---

## Review brief (005-143)

Use `/reviewer`. Review the `005-143` commits on the candidate. Verify:
1. Held `commit`, `manual`, and unasked `stop` files do not enter `rekeyed` or `owed` when `testsAtEdit` is true, and never trigger `editsLate` or a false `has run` claim.
2. Active requests (`narrow`, `commit`, `requested`, `run-all`, or `pending === "running"`) un-hold the file.
3. `noTestsAtEdit` (019-49) and default policies (`checks: []`) keep existing behaviour with minimal store reads.
4. Ignored-only revisions return `null` from `readOwn` and do not bleed into a subsequent real edit's count, while transition delivery and `(changed git-ignored ...)` headers stay intact.
