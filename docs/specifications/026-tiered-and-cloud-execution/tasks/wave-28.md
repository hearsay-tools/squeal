# Spec 026 Wave 28: card 1, slice 1: a "not run" report is built in one place (rows `026-79`, `026-80`)

Card 1 of the architecture review of 2026-11-30 (`specifications/011-core/research/architecture-review-2026-11-30.md`). Approved: the human, 2026-11-30, task 8e9f68fe (implement all Strong cards). The contract is `research/run-placement.md` (slice 1) with card 2's `research/not-run-reasons.md`: read both whole before any edit. Coordinator b5be8b17. The two rows run at the same time, one worker each, from the same commit; the coordinator joins them into one candidate.

Rules for every worker:

- You are new to this repository. Read `CLAUDE.md`, `docs/styleguide.md`, `GLOSSARY.md` ("Not-run reason", "Run placement") and the two design files first. Then read the files your row names before you edit them.
- This is a restructuring. No sentence a user or an agent reads changes, byte for byte; no exit code, JSON shape or key changes. If your row cannot hold without such a change, stop and ask the coordinator before you change it.
  - One exception, row 026-79's own purpose (amended 2026-12-01 on the reviewer's question; the row's Done-when on the board states it): a record written from now on for a failure that is not a not-run reason, whose sentence quotes a not-run sentence, reads no reason. Status then gives that file the next step of an ordinary runner failure, where the sentence reader gave it an outage's next step (`squeal retry` asking the remote again). Nothing else a reader sees changes, and a record of a release before this row reads as before.
- Test first: the failing test your row names comes before its code.
- Change no existing test assertion and delete no existing test. A new assertion goes beside the old ones.
- Do not edit `docs/`. Do not run `pnpm run build` and do not commit `plugins/*/dist`. No key-format change: `timeout 300 pnpm exec vitest run test/keys/key-format.test.ts` stays green without a raise. If it fails, stop and tell the coordinator which line it names.
- Tests: Squeal runs the affected tests in the background as you edit. Before you finish, read `squeal status --wait 60000 <changed paths>` once and report what is still pending as pending. Never run the full suite (no bare `pnpm test`, no `vitest run` without paths, no `squeal run --all`). A direct run gets explicit paths and a timeout: `timeout 600 pnpm exec vitest run <paths>`.
- Finish with `pnpm run lint` and `pnpm run typecheck`, both clean, and commit on your branch. Your last message lists: the commits, the commands you ran with their results, the counts your row names (give the `grep` you used), each decision the design did not settle, and each type you changed.
- No test reads the real home directory or reaches a real remote machine.

## W1: row `026-79`. Shape: **slice**. Use /worker.

**Outcome.** A record written from now on says "no not-run reason" explicitly, so its reader stops guessing from the sentence of a current record; a record of a release before 0.1.684 reads as it does today.

**Read.** `research/not-run-reasons.md`: decision 7 and "Rules the module keeps". `src/core/not-run.ts` `storedNotRun` and `legacyNotRun` (about lines 180 to 255). The three stored forms and their readers: the unknown-files record (`src/core/scheduler/unknown-files.ts`, read at `:123-126`; written from `src/core/scheduler/ledger.ts:584-616`), the unknown-run record (`src/core/store/repos/unknown-runs.ts:37-45`, type in `src/core/types/store-records.ts:170-184`, read in `src/core/status/unknown-files.ts:130-139`), and a failed listing's note (`notRun` on `DaemonNote`, `src/core/types/scheduler.ts:123`; read by `readStatusDaemonNotes`, `src/core/status/remote-status.ts:181-215`).

**Seam.** `storedNotRun(stored, sentence)`: when the record holds the member with `null`, it answers `undefined` (no reason) and does not read the sentence; when the member is absent (`undefined`), it reads the sentence as today; a value it knows is used as today. The three writers store `notRun: null` where they store nothing today. First edit: cases in `test/not-run/reason.test.ts` for the three inputs (absent, `null`, a value), with a sentence that quotes a not-run sentence, failing on the `null` case.

**Rules.**
- `src/core/notes.ts` (`toNote`, `readDaemonNotes`) is key-relevant: card 2 raised the key-format alarm by changing it. Do not change it. If the note's writer cannot carry `null` without it, leave the note form as it is, do the other two, and say so; the coordinator decides.
- The same holds for any line the key-format test names: stop and report, do not add a validity case yourself.
- `status --json` stays byte-equal: `src/cli/status-json.ts` leaves `notRun` out today, and a `null` must be left out the same way (a test).
- The types say `notRun?: NotRunReason | null` only on the stored forms, not on `RunReport`.

**Owns:** `src/core/not-run.ts` (`storedNotRun` only; another worker adds `withNotRun` to the same file at the same time, so touch nothing else in it), the three writers and readers above, `src/core/types/store-records.ts`, `test/not-run/reason.test.ts`, and a round-trip test per stored form beside its existing tests. Leave `src/core/runner-host/` alone.

**Done when** a current record with `null` whose sentence quotes a not-run sentence reads no reason; a record without the member reads as on 0.1.687 (the existing legacy cases pass unchanged); each stored form round-trips absent, `null` and a value; `status --json` is byte-equal in a test; key-format passes with no raise; `timeout 600 pnpm exec vitest run test/not-run test/status test/scheduler/requeue-unknown.test.ts test/scheduler/remote-lost-request.test.ts test/cli/remote-outage-diagnostics.test.ts test/harness/work-per-call.test.ts` passes; lint and typecheck are clean.

## W2: row `026-80`. Shape: **slice** (a move). Use /worker.

**Outcome.** Every "not run" report or error on a background run's path is built by one module; the remote lane, the remote admission, the pool router and planning call it and build none themselves.

**Read.** `research/run-placement.md`: "Problem", decision 7, slice 1. `src/core/not-run.ts` whole. The twelve call sites: `src/core/runner-host/remote/lane.ts:945, 1002-1009 (lostReport), 1039, 1079-1088, 1104, 1217-1225 (kept)`; `admission.ts:316-318 (notStarted)`; `pool-router.ts:454, 458`; `lane-planning.ts:66, 83, 86`.

**Seam.** (1) `src/core/not-run.ts` gains `withNotRun(report, reason): RunReport`: the report with the reason's sentence joined to its `failure` by `"; "` (the sentence alone when the failure is `null`) and the value merged with the report's own by `mergedNotRun`; it is what `kept` does by hand at `lane.ts:1217-1225`. (2) New `src/core/scheduler/placement/not-placed.ts`: one named function per cause the path has today (a lost remote, a full pool, an unreachable or refused remote, a cancelled run, an unbound run, an unbound plan, a closed lane, a call not planned), each returning what the call site builds today: a `RunReport`, or a `NotRunError` where the site throws or rejects. It imports types and `src/core/not-run.ts` only, nothing from `runner-host/`. First edit: `test/scheduler/placement/not-placed.test.ts`, one case per cause, the expected report or error written out literally from today's code, failing because the module does not exist; and cases for `withNotRun` in `test/not-run/reason.test.ts` (failure `null`, failure set, a reason already on the report).

**Rules.**
- A move: each site keeps its awaits, its log lines and their order. Where a site logs the sentence (`lane.ts:1080`), the log line stays at the site and takes the sentence from the module.
- A site that returns a report synchronously today must not gain an `async` or an `await`; `pool-router.ts:454` keeps `Promise.resolve(...)` and `:458` keeps `Promise.reject(...)`.
- `admission.ts` exports `notStarted` to the lane today: the lane's three uses call the module, and `notStarted` goes if nothing else imports it (search `src` and `test`; a test that imports it keeps it as a re-export, named in your notes).
- Check `test/runners/boundaries.test.ts` and any import-boundary test before you choose the import direction; if `runner-host/` may not import `scheduler/`, put the module at `src/core/placement/not-placed.ts`, say so, and keep everything else.
- Leave `src/core/scheduler/`'s other files, `src/core/status/`, `src/cli/` and `daemon/` alone. Another worker changes `storedNotRun` in `src/core/not-run.ts` at the same time: add `withNotRun` at the end of the file and touch nothing else in it.

**Owns:** `withNotRun` in `src/core/not-run.ts`, the new module and its test, the twelve call sites in the four `remote/` files.

**Done when** `grep -cE 'notRunReport\(|new NotRunError\(|notRunText\(|mergedNotRun\(' src/core/runner-host/remote/*.ts` prints 0 for every file (today `admission.ts` 1, `lane-planning.ts` 3, `lane.ts` 6, `pool-router.ts` 2); the new test passes with a case per cause; no existing test file changed (`git diff --stat` shows no modified file under `test/` except `test/not-run/reason.test.ts`, additions only); `timeout 900 pnpm exec vitest run test/runner-host/remote test/not-run test/scheduler/placement test/scheduler/remote-lost.test.ts test/scheduler/remote-lost-request.test.ts test/scheduler/remote-permits.test.ts` passes; lint and typecheck are clean.

## Candidate and review

One candidate for both rows. Reviewer: `--backend codex --model gpt-6.1-sol --effort high`, pinned to the candidate's SHA, told to check the row counts, that no existing test assertion changed, that no call site gained an await, and for row 026-79 that a record of a release before 0.1.684 reads as before. Benchmark (`docs/process.md` step 6c): `@scheduler`, the release the candidate starts from against the candidate, on boat.dev.
