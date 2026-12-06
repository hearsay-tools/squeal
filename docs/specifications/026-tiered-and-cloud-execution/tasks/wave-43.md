# Wave 43: remote tree proof distinguishes mid-run local edits from remote rewrites (row 026-111)

Coordinator 7cc8bd0f, 2026-12-06. Use /worker.

**Outcome.** A remote run whose inputs moved locally during the run is never falsely refused as `"stayed different … after one resend; something on the remote rewrites them"` and never wastes a resend/retry on local edits; instead `attempt()` proves the remote's after-run blobs against the local tree as sent (or as it is now after a mid-run sync), leaving mid-run local edits to the scheduler's existing supersede and D5 stability checks, while a real remote rewrite (unchanged locally, still different after one resend) is still refused with only the persisting paths named.

**Read.** `docs/specifications/011-core/research/high-fanout-unrun-and-remote-refusal.md` (Section 2, Trace and Option O2 + O1), spec 026 D10 / row 026-38 / row 026-40 (`docs/specifications/026-tiered-and-cloud-execution/status.md`), spec 001 D5 (`src/core/scheduler/record.ts`, `store-decision.ts`).

**Shape.** Slice, test first.

**Seam.** `src/core/runner-host/remote/lane.ts` (`attempt` at `:986-1023`, `differing` at `:1031-1043`, `next` at `:829-857`, `settled` at `:867-900`) and `src/core/runner-host/remote/lane-proof.ts`. First edit offered as a lead:
1. In `attempt()`, snapshot `sent = await blobsHere(expected)` right after `sendPending(host)` (before `admittedRun`). In `differing()`, read `after = await blobsHere(Object.keys(reply.proof ?? {}))`; a path whose remote `reply.proof[path]` matches `after[path]` OR (`sent[path] !== undefined && after[path] !== sent[path] && reply.proof[path] === sent[path]`) is a mid-run local edit, not a remote mismatch—let its files return normally so the scheduler's supersede / `unstableInputs` checks handle them.
2. In `attemptTier` / `next`: do not log `"sending again"` when the retry limit is already reached (`!again("differs", counted + 1)`), and record `stayed` only for paths that actually persisted across a resend (if a new path differs on the final attempt—e.g. an edit between `sendPending` and `blobsHere`—defer its files rather than calling them `"stayed different"`).

**Owns.** `src/core/runner-host/remote/lane.ts`, `src/core/runner-host/remote/lane-proof.ts`, and tests under `test/runner-host/remote/`. **Leave alone:** `src/core/delivery/*`, `evals/*` (row `005-162`), `src/core/scheduler/quiet.ts`, `docs/board/**`, `docs/specifications/**`.

**Done when.**
- New test(s) under `test/runner-host/remote/` proving: (a) a local edit during attempt 1 or attempt 2 (matching the two incident shapes in `research/high-fanout-unrun-and-remote-refusal.md`) causes no false `"stayed different"` refusal and no `"sending again"` at the retry limit; (b) a real remote rewrite (local bytes unchanged, differs on both attempts) is still refused after one resend naming only the persisting path(s); (c) a mid-run sync under remote planning where proof equals current local bytes still passes; (d) a path differing only on the final attempt is deferred rather than blamed on the remote.
- Existing `test/runner-host/remote/*` tests pass (`squeal status --wait 60000 <changed paths>` or explicit `pnpm exec vitest run <paths>` if Squeal is dormant/unavailable, also on Node 22.19.0 for runtime/fs behavior).
- Lint and typecheck pass; check whether `bench/` has any remote cell (none today; note in final message). No `pnpm run build` in the worker tree.
- Final message: decisions the spec did not settle, any type change, and verification output.
