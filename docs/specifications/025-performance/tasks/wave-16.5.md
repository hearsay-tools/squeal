# Wave 16.5: repairs from review 0.1.788 (rows 025-54 to 025-57)

Review `reviews/0.1.788.md` (FAIL at `9fa4d05f97`: B1, B2, B3 proven; S1 plausible, S2 proven). Read the finding you own in full, with its reproduction. Each repair goes back to the row's own worker, in its own worktree, as new commits on its branch; the coordinator cherry-picks them onto the candidate. The rules of `wave-16.md` ("For every worker row") still hold. Add the review's reproduction as a test where it can run in Vitest.

## 025-54: B1 and the relay half of B2

- B1: no window in which `--expose-gc` is on while any project code (a runner, a lint or code pass, a Vitest `globalSetup` and its workers) may have run in this process. Two accepted designs; pick one and say why. (a) The relay takes `gc` once at a barrier before any project code can run in this daemon process (a process flag set before the first tier, lint pass or code pass starts), and a relay started after that barrier gets no `gc`, logged once, and relies on V8's reducer. Prove every daemon start path creates the relay before that barrier, or accept that it does not. (b) No `gc` in the thread at all: at the idle release, an idle relay is replaced by a fresh thread, the new one leasing before the old one leaves, with no batch in flight.
- B2, relay part: the relay's direct-write fallback connection (`relay-thread.ts`, about line 218) is shrunk on the same between-batch chain as the collect, skipping an open transaction.
- Done when (tests): the review's existing-worker reproduction finds no `gc` (on the design you pick); ordering, once-only and close tests still pass; the fallback connection is shrunk.

## 025-56: B2 (oxlint backing) and S2

- B2: the real oxlint provider's default cache backing (`lint/provider/oxlint/cache.ts` `storeBacking`, opened from `provider.ts`) shares the daemon's lint connection or is registered in `HeldConnections`, with safe close and retire. Test with the real `defaultCache`, not `fakeOxlint`. You now own those two oxlint files for this repair.
- S2: `test/daemon/static-imports.test.ts` fails on the new static imports in `daemon.ts` (`lint/pass/shared-store`, `store/held`, `store/store`). Measure what each pulls in; defer the import where the existing deferred boundary fits, or add a module to the pinned light list with a reason.

## 025-57: B3

- The ASCII pass must not be an esbuild plugin in the shared `bundleOptions`: `buildSync` callers (`test/e2e/spec-026-build.ts:50`) reject any plugin. Apply `asciiOnly` after the build, in one exported step that both the async plugin builds and the synchronous e2e build call, so a fixture bundle equals a shipped one byte for byte. You now own `test/e2e/spec-026-build.ts` for this repair.
- Done when: the review's `buildSync` check builds; `test/harness/ascii-bundles.test.ts` passes; one e2e caller that uses `buildPluginDist` passes when run directly (`squeal checks` leaves `test/e2e/**` out).

## 025-55: S1

- `SharedPaths.refresh` keeps the marker it took before the read but stores it only after the read and merge succeed; a refresh inside a write transaction does not trust or store the marker (`total_changes()` does not move on rollback). Add the review's two sequences (a failed read then a retry; a rolled-back change) as tests.

Use /worker.
