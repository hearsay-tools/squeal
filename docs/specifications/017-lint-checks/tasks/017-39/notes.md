# 017-39 notes (gh-284)

Spec 017 D8 as amended 2026-12-03: clean keying summaries never hold Stop.

## What changed

- `src/core/lint/surface/deliver.ts`: `readLintNews(..., boundary?: LintBoundary)` with `{ stop?, ride? }`. `cleanRule` decides which summary the delivery takes (`due`: mark advance and reseed) and which it tells (`summary`):
  - Non-clean (`failing > 0 || stale > 0`): unchanged.
  - Clean `0 -> 0` (no view entry with outcome `fail`): taken, not told. The mark advances and the view reseeds silently on every hook.
  - Clean `N -> 0` (some view entry fails): told, except at Stop when `ride` is false and there are no plan entries and no D9 reasons. Then it is not taken (`due = null`): the mark stays, the view stays, and the next non-Stop boundary tells it.
  - "View had failing files" is read from the view's `fail` entries, not `view.size`: a view can also hold told `pass` entries.
- `src/core/delivery/delivery.ts`: `readNews(lit)` now runs before the lint read; it reads only session rows (commit report), not lint or code. Passes `{ stop, ride: tests || news.any }`. Code news is not part of `ride`: at Stop it is told only beside test or lint news.
- `src/core/lint/surface/source.ts`: `LintStoreSource.openForAck?()`, which opens with `max(busyTimeoutMs, STATUS_BUSY_TIMEOUT_MS)`, and `forAck(source)`. `acknowledgeLint` opens through it. `context.ts` needed no change: its `lintStoreSource(..., { busyTimeoutMs })` gets `openForAck` for free. A source without `openForAck` (test fakes) acknowledges through `open`.

## Tests

- `test/lint/surface/clean-summary.test.ts`: 0 -> 0 after `first` and `config` keyings (silent, mark advances, later edits still told); N -> 0 waits at Stop and is told once at the next boundary; it rides on `ride` and on a post-keying transition; a non-clean summary is still told at Stop; the ack succeeds behind a 400 ms write lock held by another process when reads wait 150 ms (it failed before the fix).
- `test/lint/wiring/stop.test.ts`: Claude Code, Codex, Antigravity, OpenCode and Pi Stop: 0 -> 0 is silent and the turn goes idle; N -> 0 alone is silent; N -> 0 rides once on a test failure. Claude Code: 0 -> 0 is silent at UserPromptSubmit and PostToolBatch; N -> 0 kept at Stop is told once at the next UserPromptSubmit.
- OpenCode and Pi print the `squeal` command by its path, so the summary line is matched by a pattern.

## For the next worker

- `test/harness/codex/packaging/runtime.test.ts` fails until the plugin bundles are rebuilt (`plugins/*` is outside this row's ownership; rebuild at integration).
- `test/lint/wiring/stop.test.ts` is now about 300 lines. A shared harness module for the lint wiring tests would let it split.
- Not added: a status or `squeal lint` test for 0 -> 0. Those reads do not go through `lintStep`, and this row did not change them.
