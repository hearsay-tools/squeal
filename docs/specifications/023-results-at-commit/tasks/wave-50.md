# Wave 50 (row 023-108, issue #282): proof's green side admits a folder the commit tracks. Use /worker.

Coordinator f1319906, 2026-12-05. One row, approved by the human as gh-282 (2026-12-02).

## 023-108

Shape: repair (failing tests first, then the fix).

Outcome: `squeal proof` on a test that lists a folder git tracks at HEAD asks the commit daemon for green and reads `proven` when red fails on an assertion and green passes, instead of `green: unknown (needs <dir>/)`.

Read: issue #282 (`gh issue view 282 --comments`), `research/issue-282.md` (findings 1 to 3), spec 023 D4.9, D5.1, D5.7, D7.6; `src/core/daemon/commit-listings.ts` (row 023-64's rule), `src/core/commit-side/needs.ts`, the `needs` port and `ownResult` in `src/core/daemon/commit-start.ts`, `ownOnly` in `src/core/daemon/at-asks.ts` and `src/core/commit-side/side.ts`.

Cause (read in source, 0.1.759): `greenNeeds` (`src/cli/proof-green-steps.ts`) calls `needsOf` without the `listed` rule the commit daemon's `needs` port passes (`listingsHeld` over the commit worktree), so a tracked folder read is `needs <dir>/` and the file is never asked.

Step 1, its own commit: tests on the unfixed code, with the existing commit-daemon proof fixtures (`test/cli/proof-green-daemon.test.ts` and kin). Expected to fail: a test reading a tracked folder whose names on the commit worktree's disk equal the commit's reads `proven`. Expected to pass already: the same folder with one extra untracked or ignored name in the commit worktree reads `needs <dir>/`. If the first passes on unfixed code, stop and message the coordinator.

Step 2, the fix. Lead: `needsOf` takes an optional `listed`; `greenNeeds` passes `listingsHeld(s.tree, <blobs at HEAD>)`. Then the trap of finding 3: `daemonOpenFacts` states `stored: "any"`, so an admitted folder reader with a pass another tree wrote at that key would read green. Such a file must go to the ask and count only the commit worktree's own result (023-70 `ownOnly`), as `status --at --run` does.

Owns: `src/core/commit-side/needs.ts`, `src/cli/proof-green-steps.ts`, `src/cli/proof-green.ts`, `src/core/commit-side/daemon-proof.ts`, their tests, new tests under `test/cli/proof-*` and `test/core/commit-side/`. Leave alone: `commit-listings.ts`, `commit-start.ts`, `at-asks.ts` (call them), `proof-side.ts` (the red checkout side; report if it shows the same refusal), keys, `docs/`, the version, `plugins/*/dist`. No `pnpm run build`.

Done when, as tests: the tracked-folder proof reads `proven`; the extra-name folder reads `needs <dir>/`; a foreign stored pass for an admitted folder reader is not read as green and the daemon is asked; a missing closure and a result that arrives after the call's budget read as today; a reader of tracked files only is unchanged; JSON and exit codes unchanged beyond the verdict.

Finish: lint, typecheck, `squeal status --wait 60000 <changed paths>`; a direct `pnpm exec vitest run` only with explicit paths and a timeout, saying why. No full suite. Final message: step 1 output, decisions the spec did not settle, every exported name you added or changed. Benchmark: none (no store, daemon, scheduler or hook change).
