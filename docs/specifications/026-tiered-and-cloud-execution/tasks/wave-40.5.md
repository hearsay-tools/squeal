# Wave 40.5: repair of row 026-108 after review 0.1.761 (B1, B2)

Review `reviews/0.1.761-026-108.md` (FAIL on candidate `dcaa4d19ff`) proved two blockers in wave 40. One worker repairs both, B1 first, on the candidate branch. Coordinator `7e70c1ae`.

Read: the review file whole (its B1 and B2 sections give the reproductions step by step, and "Inputs for the repair wave"), `tasks/wave-40.md` (rules for every worker still apply), `tasks/wave-40-notes.md` S3 and S4.

## R1. Unlocked recovery never binds a pre-edit walk to a post-edit key (B1)

- **Shape:** repair, test first.
- **Seam:** `src/core/scheduler/request-intake.ts` (`#unlocked`, about line 239), `src/core/scheduler/outage-recovery.ts` (94 to 109), `storeRunnerRetry` in `src/core/scheduler/revision.ts` (305 to 314). The freshness rule to reuse is `src/core/scheduler/fresh-walks.ts` (line 35), as `applyRunnerPart` uses it. Do not write a second rule.
- **Fix:** record the revision and paths the recovery read against; after taking the lock, drop the walks changed underneath (or refetch them) and never store them at the new key. A file whose walk was dropped stays queued for the edit's own refinement. Keep the runner calls outside the lock and the one aggregate bound.
- **Test:** the review's captured-answer reproduction (`recovery-held.test.ts` setup, `s.edit` during a held answer, refinement held at `invalidate`), asserting the stored closure and `readImportGraph(...).walk(A)` at the current key hold no pre-edit walk. Fails on `dcaa4d19ff`.

## R2. A wait ends early only when nothing is working on its request (B2)

- **Shape:** repair, test first, after R1 is committed.
- **Seam:** `src/cli/status-wait-ask.ts` (`quiet()`, 280 to 289), `src/cli/status-wait-ask-lines.ts`, and where the daemon knows the request is taken: `outage-recovery.ts` / the request intake. Today `markOutageTried` is written only at a recovery's end.
- **Fix:** the daemon records that a request is accepted, queued behind work, connecting or in recovery, where that fact is known, and the wait reads it. The 5 s window may bound an acknowledgement; it must not by itself declare live work absent. A refusal after a real attempt still ends UNKNOWN with `squeal retry <file>`.
- **Tests:** the review's live-recovery reproduction with the production 5,000 ms window (wait must still be open at 5.5 s while planning is held); guards for a busy scheduler, a long tier, and a connecting lane beside an unreachable sibling; the four `remote-lost-idle-wait.test.ts` cases still pass.

## Both

- Preserve S1's `(provider, id)` cleanup, S2's healing-reason filter and exit-aware retry, S5's advisory text.
- One commit per repair: `fix(026-108 R1): ...`, `fix(026-108 R2): ...`; append an R1/R2 section to `tasks/wave-40-notes.md`.
- Expected and left alone: the four "bundles exactly as build produces them" tests once you change `src/` (the coordinator rebuilds). `test/runner-host/host-nice.test.ts:683` on a remote is unattributed and not yours.
- Checks: touched tests on Node 26 and 22.19 with `timeout 900`, lint, typecheck, `squeal status --wait 60000 <changed paths>`. Leave no vitest process.
- Use /worker.

## R3. The in-flight record names its daemon (review 0.1.762 B2-R2; the human chose this repair, 2026-12-06)

- **Shape:** repair, test first. The last round: the human approved one narrow repair, no more.
- **Read:** `reviews/0.1.762-026-108.md` whole (B2-R2 gives the reproduction step by step). The reviewer's probe sources are extracted at `~/projects/squeal/.ai/squawk/t/7e70c1ae/r3-probe/` (`handover.test.ts`, `predecessor.mjs`, `README.md`, the Node 26 and 22.19 logs); port the case into the repository's own test layout, do not run that directory's config as is.
- **Seam:** `src/core/retry/outage-work.ts` (`OutageWorkRecord`, `outageWorkInFlight`), its writer in `src/core/scheduler/scheduler.ts` (about line 267), its reader in `src/cli/status-wait-ask.ts` (about line 293). The daemon's identity already exists: `DaemonRecord.startedAt` and `squealVersion` (`src/core/daemon/client.ts` line 59 to 67 compares them).
- **Fix:** the record carries the identity of the daemon that wrote it. A wait counts it as in flight only while that daemon is the one serving the worktree now; a record from any other daemon counts as not in flight. Keep the count of overlapping retries and recoveries. No short expiry as the fix: a live recovery may rightly run past 5 s. A scheduler with no daemon (tests, commit daemons) must still behave as R2.
- **Tests:** the already-open wait across a killed predecessor and a live idle successor (environment answers, listing and closure refuse) now ends `settled` with the file UNKNOWN and the retry command, well before its deadline; the fresh-wait control still settles; `recovery-wait.test.ts` (held live recovery still open at 5.5 s) and `remote-lost-idle-wait.test.ts` still pass.
- Commit `fix(026-108 R3): ...`; append an R3 section to `tasks/wave-40-notes.md`. Same rules as R1 and R2.
