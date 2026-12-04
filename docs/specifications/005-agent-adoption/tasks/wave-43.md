# Wave 43: Jest skill summary (P1) and coverage writer run-outcome handoff (C1)

Findings from the independent `0.1.749` blind setup audit (`saas-boilerplate`):
- **P1 (`005-159`):** `plugins/claude-code/skills/squeal/SKILL.md:8` enumerates Vitest, `node:test`, and `pytest` but omits configured Jest projects (`jest`); `references/reports.md` similarly omits Jest in its runner listing and `jest[].slow`.
- **C1 (`015-130`):** A fresh passing Jest test file triggered a permanent `coverage: 1 completed test file got no record since this daemon started: 1 no-result (its run's result was not found at its key)` daemon note. Root cause: runners enqueue coverage payloads before `recordTier` decides whether to store the run, and `CoverageWriter` only polls `store.testFileKeys` (current key), causing spurious `no-result` drops on intentionally unstored runs (`first-seen`, `environment`, `unstable`, `withheld`, `requeue`, `superseded`, `no-key`, `gone`, `focused`) and lost coverage records whenever a stored file's key moves before mapping completes.

Both rows have strictly disjoint file ownership and run in parallel on `claude` `opus` `high`.

---

## Row `005-159` — Main Squeal skill names Jest projects (P1)

- **Role:** `/worker` (`claude` `opus` `high`)
- **Spec:** `docs/specifications/005-agent-adoption/spec.md`, `docs/specifications/028-jest-runner/spec.md`
- **File ownership:**
  - `plugins/claude-code/skills/squeal/SKILL.md`
  - `plugins/claude-code/skills/squeal/references/reports.md`
  - Mirrors (update identically while preserving each harness's own `Under <Harness> ...` paragraph after `# Squeal`):
    - `plugins/codex-runtime/skills/squeal/SKILL.md`
    - `plugins/codex-runtime/skills/squeal/references/reports.md`
    - `plugins/antigravity/skills/squeal/SKILL.md`
    - `plugins/antigravity/skills/squeal/references/reports.md`
    - `plugins/pi/skills/squeal/SKILL.md`
    - `plugins/pi/skills/squeal/references/reports.md`
  - `test/harness/skill.test.ts`
  - `test/harness/shared/skill-pytest.test.ts`
  - **Do NOT edit:** `plugins/codex/**` (frozen bridge/seed), `plugins/*/dist/**`, `plugins/codex-runtime/runtime.json`, `src/**`, `docs/**`, `package.json`.

### Requirements

1. In `plugins/claude-code/skills/squeal/SKILL.md` line 8, add Jest right after pytest so existing substring assertions stay intact:
   - From: `the Vitest tests, the node:test tests of the \`nodeTest\` projects, the pytest tests of the \`pytest\` projects, and the slow test files \`slow\` marks;`
   - To: `the Vitest tests, the node:test tests of the \`nodeTest\` projects, the pytest tests of the \`pytest\` projects, the Jest tests of the \`jest\` projects, and the slow test files \`slow\` marks;`
   - Do **not** modify frontmatter `description:` (it is pinned by `test/harness/skill.test.ts` and the frozen Codex plugin bridge).
   - Keep `` `nodeTest` `` occurring once (pinned by `test/harness/skill.test.ts:124`).
2. In `plugins/claude-code/skills/squeal/references/reports.md`:
   - Line 25: change `(Vitest, node:test or pytest, each named)` to `(Vitest, node:test, pytest or Jest, each named)`.
   - Line 28: change ``(`slow.include`, `nodeTest[].slow`, `pytest[].slow`)`` to ``(`slow.include`, `nodeTest[].slow`, `pytest[].slow`, `jest[].slow`)`` (preserving `` `nodeTest[].slow`, `pytest[].slow` ``).
3. Apply the exact same edits to the `codex-runtime`, `antigravity`, and `pi` mirrors of `skills/squeal/SKILL.md` and `skills/squeal/references/reports.md`, preserving each harness's own `Under <Harness> ...` paragraph verbatim.
4. Update tests (`test/harness/skill.test.ts` and `test/harness/shared/skill-pytest.test.ts`) to assert that `SKILL.md` names `the Jest tests of the \`jest\` projects` and `references/reports.md` names `jest[].slow` and `(Vitest, node:test, pytest or Jest, each named)` across `claude-code`, `codex-runtime`, `antigravity`, and `pi`.

### Verification

- Do NOT run `pnpm run build` or a full test suite.
- Run `pnpm run lint`, `pnpm run typecheck`, `pnpm run check:private`.
- Run targeted tests (via Squeal or explicit `pnpm exec vitest run`):
  - `test/harness/skill.test.ts`
  - `test/harness/shared/skill-pytest.test.ts`
  - `test/harness/skill-wait.test.ts`
  - `test/harness/skill-no-edit.test.ts`
  - `test/harness/antigravity/plugin-schema.test.ts`
  - `test/harness/pi/package.test.ts`
  - `test/harness/codex/packaging/skill-description.test.ts`
- Note: `test/harness/codex/packaging/runtime.test.ts` validates `runtime.json` hashes, which the coordinator refreshes via `pnpm run build` at integration.

---

## Row `015-130` — Coverage writer resolves recorded run outcomes (C1)

- **Role:** `/worker` (`claude` `opus` `high`)
- **Spec:** `docs/specifications/015-coverage-complexity/spec.md` (D8, row 015-79), `docs/specifications/028-jest-runner/spec.md` (D5.3)
- **File ownership:**
  - `src/core/code/coverage/types.ts`
  - `src/core/code/coverage/runtime.ts`
  - `src/core/code/coverage/writer.ts`
  - `src/core/scheduler/record-tier.ts`
  - `src/core/scheduler/tiers.ts`
  - `src/core/scheduler/record.ts`
  - `src/core/scheduler/options.ts`
  - `src/core/scheduler/scheduler.ts`
  - `src/core/daemon/daemon.ts`
  - `test/code/coverage/run-recorded.test.ts` (new regression suite; may also add focused cases to existing `test/code/coverage/writer*.test.ts` if appropriate)
  - **Do NOT edit:** `src/core/scheduler/store-decision.ts`, `plugins/**`, `docs/**`, `package.json`.

### Problem to solve

Runners (`vitest`, `node:test`, `jest`, remote hosts) hand coverage payloads to `CoverageWriter` (`collected` / `recordMapped`) before the scheduler records the tier. `CoverageWriter` currently has no visibility into the scheduler's recording decision and only polls `mainStoreResultKey(store, worktreeId)` against `store.testFileKeys` (the file's current key):

1. **Spurious `no-result` drops on intentionally unstored runs:** When `recordTier` intentionally stores no result for a completed test file (`first-seen` observed read -> rerun, `environment` growth -> rerun, `unstable`, `withheld`, `requeue`, `superseded`, `no-key`, `gone`, `storeKey === null`, `storeOtherMachine` with `ownKey === null`) or `recordFocusedTier` runs a focused tier, `CoverageWriter` still maps the payload, waits 36.25 s across `RESULT_WAITS_MS`, and then emits a permanent `coverage: ... no-result (its run's result was not found at its key)` daemon note — even though the rerun succeeded and stored its coverage record (or the run was intentionally discarded).
2. **Lost coverage records when a file re-keys after `storeFile`:** When `storeFile` stores `(runId, testFile)` under `storeKey`, if `store.testFileKeys` already moved (`decision.current === false`) or moves from a subsequent edit before `CoverageWriter` finishes mapping, `mainStoreResultKey` only checks `store.testFileKeys`'s current key and drops a valid coverage record for `storeKey` as `no-result`.
3. **Superseded same-key reruns:** If a later run (e.g. flaky rerun or `--force`) replaces `store.results` at the same `storeKey` before the earlier run's coverage is placed, the earlier run must neither overwrite the newer run's coverage nor emit a spurious `no-result` drop.

### Requirements

1. **Result verification helper (`src/core/code/coverage/runtime.ts`):**
   - Keep `mainStoreResultKey(store, worktreeId)` **unchanged** (preserving `026-19` tests in `test/code/coverage/other-machine-key.test.ts` and `test/runner-host/remote/remote-key.test.ts`).
   - Add `ResultAtKey` / `mainStoreResultAtKey(store: Store, worktreeId: WorktreeId)`: given `(runId, testFile, key)`, reads `store.results.byKey(key, 0)` and returns:
     - `"ours"` if a row matches `r.provenance.worktreeId === worktreeId && ranFile(r, runId, testFile)`
     - `"replaced"` if `rows.length > 0` (another run or worktree now owns `key` in `store.results`)
     - `"missing"` if `rows.length === 0`.
2. **Recorded-run handoff on `CoverageWriter` (`src/core/code/coverage/types.ts`, `src/core/code/coverage/writer.ts`):**
   - Add optional `resultAtKey?: (runId: string, testFile: TestFileRef, key: CheckKey) => "ours" | "replaced" | "missing"` to `CoverageWriterOptions`.
   - Add `runRecorded(runId: string, storedKeys: ReadonlyMap<string, CheckKey | null>): void` (keyed by `testFileId(testFile)`) to `CoverageWriter`.
   - Keep a bounded FIFO map of recent recorded runs (e.g. max 256 `runId`s, evicting oldest entries) so **both orderings** work cleanly: `collected`/`recordMapped` before `runRecorded`, and `runRecorded` before `collected`/`recordMapped` (e.g., async remote arrivals).
   - **When `storedKey === null` (explicitly not stored):**
     - Immediately drop any matching job from `queue` (without mapping it!) and from `held` (cancelling its retry timer), delete its raw payload file and `file.children?.dir` (`rmSync(..., { recursive: true, force: true })`) if present, and settle `idle()` if now quiet.
     - If a matching job is currently mid-map in `step()`, once `mapOf()` resolves, detect it is discarded and exit cleanly without calling `place()` or `drop(..., "no-result")`.
     - If `collected()` or `recordMapped()` arrives later for a `(runId, testFile)` already recorded as `null`, immediately clean up its payload / `children.dir` and skip queueing.
     - Do **not** increment `drops` or emit `coverage:no-record`.
   - **When `storedKey` is a `CheckKey`:**
     - Immediately wake any matching job currently waiting in `held` (cancel its timer, push to `queue`, `start()`) so it places without waiting for `RESULT_WAITS_MS`.
     - In `place(job, record)`: if a `storedKey` is known for `(job.runId, job.testFile)`:
       - If `options.resultAtKey` is provided, call `options.resultAtKey(job.runId, job.testFile, storedKey)`:
         - `"ours"` -> set `job.key = storedKey` and proceed to `batched`/`stall` (works even if `store.testFileKeys` already moved to a newer key!).
         - `"replaced"` -> cleanly discard `job` without overwriting the newer run's coverage and without calling `drop(job, "no-result")`.
         - `"missing"` -> treat as unresolved (`later(job)` -> genuine `no-result` if still missing!).
       - If `options.resultAtKey` is omitted, set `job.key = storedKey` directly.
   - **Fallback unchanged:** When `runRecorded` has not been called for `(job.runId, job.testFile)`, keep existing `options.resultKey(job.runId, job.testFile)` + `RESULT_WAITS_MS` + genuine `"no-result"` drop behavior unchanged.
   - **Temp cleanup hygiene:** When discarding or dropping an unmapped `job.file`, clean up both `job.file.payload` and `job.file.children?.dir` (if present) with `rmSync(..., { recursive: true, force: true })`.
   - Keep cyclomatic complexity of every function `<= 20` (extract small helper functions/state object rather than growing `createCoverageWriter` past the threshold!).
3. **Scheduler and daemon wiring (`src/core/scheduler/*`, `src/core/daemon/daemon.ts`):**
   - In `TierRecord` (`record-tier.ts`): record `storedKeys: Map<string, CheckKey | null>` per `entry.file.id` — `storeFile` records `storeKey`, `storeOtherMachine` records `ownKey` (`CheckKey | null`), and every other `entry` in `tier.files` (`superseded`, `gone`, `withheld`, `requeue`, `not-started`, `unknown`, `split`, `unstable`, `first-seen`, `environment`, `no-key`, `storeKey === null`) records `null`.
   - Add optional `onRunRecorded?: (runId: string, storedKeys: ReadonlyMap<string, CheckKey | null>) => void` to `SchedulerOptions` and `RecordHost`.
   - **Commit-boundary invariant:** Invoke `onRunRecorded` **only after** the store transaction commits (never inside `store.transaction(...)`, never on a rolled-back `SQLITE_BUSY` retry, and at most once per recorded run):
     - In `TierRecords.#write`: call `host.onRunRecorded?.(tier.runId, storedKeys)` right after `context.store.transaction(...)` returns cleanly.
     - In `TierRecords.#focused`: call `host.onRunRecorded?.(tier.runId, new Map(tier.files.map((f) => [f.file.id, null])))` right after `recordFocusedTier` commits cleanly.
   - In `src/core/daemon/daemon.ts`:
     - Pass `resultAtKey: coverage.mainStoreResultAtKey(store, worktreeId)` to `createCoverageWriter(...)`.
     - Pass `onRunRecorded: (runId, storedKeys) => this.#coverage?.runRecorded(runId, storedKeys)` to `createDaemonLoop(...)` (which forwards `...rest` to `createScheduler`).
4. **Tests (`test/code/coverage/run-recorded.test.ts`):**
   - Prove every mechanism deterministically (with short `waitsMs`, no 36 s waits):
     - `runRecorded(null)` cancels queued, held, mid-map, and late-arriving (`collected` & `recordMapped`) payloads, deletes payload and `children.dir`, resolves `idle()`, leaves `dropped()` empty and emits 0 notes.
     - `runRecorded(storeKey)` stores coverage at `storeKey` even after `store.testFileKeys` moved to a newer key (as long as `store.results` still has `runId` at `storeKey`); wakes a `held` job immediately without waiting for a long retry timer.
     - `resultAtKey === "replaced"` discards the superseded run cleanly without overwriting a newer run's coverage record at `storeKey` and without a `no-result` drop/note.
     - `resultAtKey === "missing"` or unnotified runs still produce genuine `"no-result"` drops and notes.
     - Bounded recent-runs eviction (over 256 runs does not grow unboundedly).
     - Scheduler-level integration tests (real `createScheduler` / `TierRecords` + `CoverageWriter` + `mainStoreResultAtKey` + `code.sqlite`):
       - `first-seen` observed input triggers automatic rerun: `run-1` coverage is cancelled cleanly with 0 `no-result` drops/notes, and `run-2` coverage is stored at `run-2`'s key.
       - Focused tier (`--check`): focused run's coverage is cancelled cleanly with 0 `no-result` drops/notes.
       - Rapid edit moving `testFileKeys` after `storeFile` committed: `run-1`'s coverage is still stored at `storeKey` with 0 `no-result` drops.

### Verification

- Do NOT run `pnpm run build` or a full test suite.
- Run `pnpm run lint`, `pnpm run typecheck`, `pnpm run check:private`.
- Run targeted tests on Node 26 and Node 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run ...`):
  - `test/code/coverage/run-recorded.test.ts`
  - `test/code/coverage/writer.test.ts`
  - `test/code/coverage/writer-busy.test.ts`
  - `test/code/coverage/writer-batch.test.ts`
  - `test/code/coverage/other-machine-key.test.ts`
  - `test/runner-host/remote/remote-key.test.ts`
  - `test/code/coverage/children.test.ts`
  - `test/version-sensitive.test.ts`
- Check Squeal complexity on all touched `src/` files (`<= 20` per function).
