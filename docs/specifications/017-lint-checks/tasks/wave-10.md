# Spec 017 Wave 10: Clean lint summaries, lint ack timeout, and restart closure (rows 017-39 and 017-31, gh-284)

Approved by the human on 2026-12-03 (task `dcd92520`: "Delivery + 017-31 + ack (Recommended)", "Build now (Recommended)").
Context: GitHub issue #284, `docs/specifications/011-core/research/issue-284.md`, `docs/specifications/017-lint-checks/tasks/017-29/notes.md` (Option P), `docs/specifications/017-lint-checks/reviews/0.1.410.md` ("Inputs").
Spec sections: `docs/specifications/017-lint-checks/spec.md` D5 and D8; `docs/specifications/011-core/spec.md` C5 and C8.

Both rows run in parallel on disjoint seams. Neither row changes key bytes, `LINT_KEY`, `PROVIDER_VERSION`, `OXLINT_PROVIDER_VERSION`, or `KEY_FORMAT_VERSION`. Neither row runs `pnpm run build` in its worktree (the coordinator builds once after integration). No benchmark cells apply (`bench/` leaves `lint.enabled` off).

---

## W1 - Row 017-39: Clean lint summaries silent on 0->0, defer N->0 at Stop, and harden lint ack timeout

- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** Eliminate clean `0 -> 0` lint summary noise on every hook, prevent clean `N -> 0` summaries from forcing an extra Stop turn, and ensure `acknowledgeLint` does not inherit Stop's clamped busy timeout.
- **Spec & research to read:** `docs/specifications/017-lint-checks/spec.md` D8 ("A config or ESLint change", "At Stop", "Blocking"); `docs/specifications/011-core/research/issue-284.md`; `docs/specifications/011-core/spec.md` C5 and C8.
- **Starting seam:**
  1. `src/core/lint/surface/deliver.ts` (`lintStep`, `readLintNews`): accept optional `{ stop?: boolean; ride?: boolean }`. When `due !== null` (`summaryOf` returned a completed `first` or `config` summary) and `due.summary.failing === 0 && due.summary.stale === 0`:
     - If `view.size === 0` (`0 -> 0` clean): omit `summary` from `newsOf`, while STILL keeping `due` in `next.keying`, `deferred: []`, `reseed: true`, and `ack` so the consumer's mark advances silently on every hook. Post-keying `plan.entries` and D9 `reasons` (`failed`, `off`) stay untouched and still deliver.
     - If `view.size > 0` (`N -> 0` clean recovery) and `stop === true` and `ride !== true` and `plan.entries.length === 0` and `Object.keys(reasons).length === 0`: defer `due` (treat `due` as `null` for both `news` and `ack` so `mark.keying` does not advance and `view` is not cleared yet). Stop returns silent; the next non-blocking boundary tells the `N -> 0` summary once and clears the view. When `stop === true` and (`ride === true` or `plan.entries.length > 0` or `Object.keys(reasons).length > 0`), include `due.summary` and advance `mark.keying` / reseed normally.
     - Keep `failing > 0 || stale > 0` summaries unchanged (delivered once at any boundary, including Stop).
  2. `src/core/delivery/delivery.ts`: compute `news = lit === null ? NO_NEWS : readNews(lit)` before `readLintNews` (verify `readNews` has no dependency on `lint` or `code`), and pass `{ stop, ride: tests || news.any }` to `readLintNews`.
  3. `src/core/lint/surface/source.ts` and `src/harness/shared/context.ts` (and `deliver.ts` if needed): keep `busyTimeoutMs` for reads, while ensuring `acknowledgeLint` opens `lint.sqlite` with at least `STATUS_BUSY_TIMEOUT_MS` (e.g. an `ackBusyTimeoutMs` or `openForAck` on `LintStoreSource`, or `Math.max(busyTimeoutMs, STATUS_BUSY_TIMEOUT_MS)` on ack) so Stop's clamped `stopBusyTimeoutMs` (as low as 150 ms) does not silently drop `lint-told` writes.
- **Ownership:**
  - Own: `src/core/lint/surface/deliver.ts`, `src/core/lint/surface/source.ts`, `src/core/delivery/delivery.ts`, `src/harness/shared/context.ts`, `test/lint/surface/clean-summary.test.ts` (new), `test/lint/wiring/stop.test.ts` (or new `test/lint/wiring/clean-summary-stop.test.ts`), `docs/specifications/017-lint-checks/tasks/017-39/`.
  - Leave alone (sibling-owned): `src/core/lint/pass/*`, `test/lint/pass/*`, `docs/board*`, `docs/specifications/017-lint-checks/spec.md`, `docs/specifications/017-lint-checks/status.md`, `package.json`, `plugins/*`.
- **Done when:**
  - Failing tests first, then passing tests prove:
    1. `0 -> 0` (`first` and `config` keyings): silent at `UserPromptSubmit`, `PostToolBatch`, `PreInvocation`, and `Stop` across Claude Code, Codex, Antigravity, OpenCode, and Pi; `mark.keying` advances so subsequent hooks stay silent; post-keying edits still produce `FAIL lint` / `PASS lint`; D9 `failed`/`off` notices still deliver; `squeal status` and `squeal lint` still report `unknown` and current counts with revision provenance.
    2. `N -> 0` (findings cleared to 0 by a config keying): silent at `Stop` alone (turn ends cleanly with `readTurn(...).turn === "idle"`, `mark.keying` stays unadvanced, repeated Stop stays silent), then delivered once at the next non-blocking boundary (`UserPromptSubmit` / `PostToolBatch`) which clears the view and advances `mark.keying`; rides along at `Stop` when Stop already speaks for a test change or lint transition and does not repeat.
    3. `0 -> N`, `N -> M`, `stale > 0`: still deliver summary once (including at Stop); `lint.blocking` and `stopRequired` gates still hold as before.
    4. `acknowledgeLint` uses at least `STATUS_BUSY_TIMEOUT_MS` even when the hook context's read `busyTimeoutMs` is clamped (e.g. 150 ms in Stop).
  - Existing `test/lint/surface/` and `test/lint/wiring/` tests pass. `pnpm run lint`, `pnpm run typecheck`, and `squeal status --wait 60000 <changed-path>...` pass. No `pnpm run build`, no local full suite. Commit cleanly and write brief notes under `docs/specifications/017-lint-checks/tasks/017-39/notes.md`.

---

## W2 - Row 017-31: Restarted daemon retains cursor closure on unchanged inputs

- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** Prevent a restarted daemon at an unchanged revision from shrinking its lint closure and triggering a spurious `mode: "config"` keying and `Lint config changed` summary, while preserving all held-byte checks and invalidation guarantees.
- **Spec & research to read:** `docs/specifications/017-lint-checks/spec.md` D5 ("The bytes ESLint used"); `docs/specifications/017-lint-checks/tasks/017-29/notes.md` (Option P); `docs/specifications/017-lint-checks/reviews/0.1.410.md` ("Inputs for the next wave").
- **Starting seam:**
  1. `src/core/lint/pass/run.ts`: read the cursor (`readCursor(store.meta, scope)`) and its recorded inputs (`readInputs(store.meta, scope)`), and pass the cursor's recorded inputs (when `inputs !== null && cursor !== null && inputs.environment === cursor.environment`) into `session.ready(...)`.
  2. `src/core/lint/pass/session.ts`: when `#open` runs (initial provider open after a daemon restart), check whether any path in `changed(since)` is a config or install path (`isConfigOf(this.tool)(p) || isInstall(p)`) or whether any `[path, blob]` in `recorded.files` differs from its current blob (`listing.blobOf(path) ?? unlisted.blobOf(path)` after reading unlisted paths on disk).
     - When none changed and every recorded input's blob matches disk: join the recorded closure paths (paths in `recorded.files` not in `snapshot.declaration.configFiles`) into `snapshot.closure` (sorted, deduplicated), WITHOUT adding them to `#readByLint` (so inputs first read by lint stay distinct from refresh/seeded inputs per `reviews/0.1.410.md`).
     - When a config/install path changed or any recorded input's blob moved on disk (or on a later `refresh("thread")`): do NOT seed stale recorded closure paths; let the fresh thread discover its own closure and run a normal `config` keying.
     - Keep all held-byte checks (`disagreement` in `#look`, `spoiled` in `lint-part.ts`) unchanged before lookup and storage.
- **Ownership:**
  - Own: `src/core/lint/pass/session.ts`, `src/core/lint/pass/run.ts`, `test/lint/pass/grown.test.ts`, `test/lint/pass/restart-closure.test.ts` (optional new test file), `docs/specifications/017-lint-checks/tasks/017-31/`.
  - Leave alone (sibling-owned): `src/core/lint/surface/*`, `src/core/delivery/*`, `src/harness/*`, `test/lint/surface/*`, `test/lint/wiring/*`, `docs/board*`, `docs/specifications/017-lint-checks/spec.md`, `docs/specifications/017-lint-checks/status.md`, `package.json`, `plugins/*`.
- **Done when:**
  - Failing tests first, then passing tests prove:
    1. Restart at an unchanged revision after lazy lint reads runs 0 full keyings (`full(next.reports)` is `[]`), makes 0 lint calls, writes no `config` keying (`readKeying` `seq` unchanged), and keeps every stored outcome valid.
    2. Restart after an edit to a non-config linted source file (while daemon was stopped) keys as `edit` (re-linting only the edited file, no `config` keying).
    3. Restart after an offline edit to a recorded lazy-read input (or a config file) DOES NOT seed stale closure blindly: it re-keys as `config` and updates affected files' outcomes accurately.
    4. Online edit after an unchanged restart to a recorded lazy-read input (`rules/two.json`, then `rules/one.json` in `grown.test.ts`) still triggers `thread` refresh + `config` keying and re-lints every check whose key holds that input.
    5. Held-byte checks before lookup/storage and `readByLint` provenance (`grownByLint` rejects refresh-loaded paths) remain intact.
  - Existing `test/lint/pass/` and `test/keys/key-format.test.ts` pass. `pnpm run lint`, `pnpm run typecheck`, and `squeal status --wait 60000 <changed-path>...` pass. No `pnpm run build`, no local full suite. Commit cleanly and write brief notes under `docs/specifications/017-lint-checks/tasks/017-31/notes.md`.
