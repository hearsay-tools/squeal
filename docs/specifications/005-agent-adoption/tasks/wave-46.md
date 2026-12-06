# Wave 46: news header names the edit span when its own count covers earlier revisions (row 005-162)

Coordinator 7cc8bd0f, 2026-12-06. Use /worker.

**Outcome.** When `newsLine`'s own count (`ownCountText`) spans more than the latest revision (`edits.since < revision` with edits before the latest revision), the noun phrase says so (`your edits since this session began affect` when `since === 0`, or `your edits since revision <since> affect` when `since > 0`), so a line like `Revision 70 (changed foo.test.ts): 1135 of the 1454 test files your edits since this session began affect have not run` never reads as if revision 70's single test file invalidated 1,454 files. Single-revision counts keep the shorter `your edits affect` wording unchanged.

**Read.** `docs/specifications/011-core/research/high-fanout-unrun-and-remote-refusal.md` (Section 3, Option W1), `docs/specifications/005-agent-adoption/research/hook-messages-2026-11-16.md` (rows 005-93, 005-97, 005-141, 011-262).

**Shape.** Slice, test first.

**Seam.** `src/core/types/delivery.ts` (`OwnEdits`), `src/core/delivery/own-count.ts` (`readOwn` / `ownCount`), `src/core/delivery/header.ts` (`affected`, `notRunText`, `ownCountText`), `src/core/delivery/late-format.ts` (check whether `notRunText` / caught-up / late lines share `affected` or stay consistent), and `evals/lib/squeal-text.mjs` (`OWN`, `CAUGHT_LINE`, `LATE_LINE` regexes). First edit offered as a lead:
1. Carry an optional `since?: RevisionNumber` on `OwnEdits` (set in `ownCount(own)` only when the counted files span earlier revisions than `own.revision`, i.e., `first < own.revision` or earliest re-key `< own.revision`—check how `readOwn` knows whether an earlier edit than `own.revision` contributed to `rekeyed`).
2. Format `affected(files, since)` as `the N test files your edits affect` when `since === undefined`, `the N test files your edits since this session began affect` when `since === 0`, and `the N test files your edits since revision ${since} affect` when `since > 0`.
3. Update `evals/lib/squeal-text.mjs` regexes so the optional `since (?:this session began|revision \d+)` phrase parses cleanly alongside the existing wording. Keep why-files-wait out of the hook header (stays in `squeal status`).

**Owns.** `src/core/types/delivery.ts`, `src/core/delivery/{own-count,header,late-format}.ts`, `evals/lib/squeal-text.mjs`, and tests under `test/delivery/` and `test/evals/`. **Leave alone:** `src/core/runner-host/remote/*` (row `026-111`), `src/core/scheduler/quiet.ts`, `docs/board/**`, `docs/specifications/**`.

**Done when.**
- Tests in `test/delivery/news-header.test.ts` (and related delivery/eval parser tests under `test/delivery/` and `test/evals/`) pin: (a) single-revision edit keeps `the N test files your edits affect`; (b) multi-revision span from `since === 0` says `your edits since this session began affect`; (c) multi-revision span after `since` advanced to `K > 0` says `your edits since revision K affect`; (d) `evals/lib/squeal-text.mjs` parses all three forms (header, late, caught-up).
- All touched delivery & eval tests, `test/keys/key-format.test.ts`, lint, and typecheck pass (use `squeal status --wait 60000 <changed paths>` or explicit `pnpm exec vitest run <paths>` if Squeal is dormant/unavailable). No `pnpm run build` in the worker tree.
- Final message: decisions the spec did not settle, any type change, and verification output.
