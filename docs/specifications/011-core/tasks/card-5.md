# Spec 011, card 5: runner wake as one module (rows `011-459` to `011-461`)

Card 5 of the architecture review of 2026-11-30 (`research/architecture-review-2026-11-30.md`). Approved: the human, 2026-11-30, task 8e9f68fe (implement all Strong cards). The contract is `research/runner-wake.md`: read it whole before any edit. Coordinator b5be8b17. The rows run one after the other, one worker each, each from the row before it on main. One candidate per row.

Rules for every worker:

- You are new to this repository. Read `CLAUDE.md`, `docs/styleguide.md`, `GLOSSARY.md` ("Runner wake", "Request", "Request intake", "Wake") and the design file first; then `research/request-intake.md`, whose pattern this card follows. Then read the files your row names before you edit them. Line numbers below are from `ae9a132c9d` and are approximate: find each symbol by name.
- Behaviour is preserved unless your row says otherwise. If a rule of the design cannot hold without a change in what a request answers, what runs, or when, stop and ask the coordinator before you change it.
- No public signature of `Scheduler` (`src/core/types/scheduler.ts`) changes, and `src/core/daemon/daemon.ts` is not edited: another coordinator's rows build on both.
- Leave alone: `request-intake.ts` (no line), `step.ts` and the `step-*.ts` files, `admission.ts`, `refined.ts`, `wakes.ts`, `clock.ts`, `calendar-steps.ts`, `decide-yields.ts`, `tier-plan.ts`, `runner-gate.ts`, `runner-work.ts`, `deferred-keying.ts`, `wake-hint.ts`, `owed-at-start.ts`. The module imports the last five; it does not edit them.
- Test first: the failing test your row names comes before its code.
- Do not edit `docs/`. Do not run `pnpm run build` and do not commit `plugins/*/dist`. No key-format change: `test/keys/key-format.test.ts` stays green without a raise.
- Tests: Squeal runs the affected tests in the background as you edit. Before you finish, read `squeal status --wait 60000 <changed paths>` once and report what is still pending as pending. Never run the full suite. A direct run gets explicit paths and a timeout: `timeout 900 pnpm exec vitest run <paths>`. `test/scheduler` (about 370 files) takes about four minutes; run it once near the end, not after every edit.
- Finish with `pnpm run lint` and `pnpm run typecheck`, both clean, and commit on your branch. Your last message lists: the commits, the commands you ran with their results, the counts of the design's table for your row with the `grep` you used, each decision the design did not settle, each type you changed.

## W1: row `011-459`. Shape: **slice** (a move). Use /worker. Harder row.

**Outcome.** One module, the runner wake, holds the wake state and decides every wake; `TierScheduler` asks it. Nothing a request answers, nothing that runs and no timing changes.

**Read.** `research/runner-wake.md`: "The rules as they are", "The module" (all of it), decisions 2, 3 and 6, "Tests". In `src/core/scheduler/scheduler.ts`: the fields `#baselineOwed`, `#wakeAtStart`, `#dormantListing`, `#listedUnproven`, `#leaseOwed` (about 265 to 310), the methods from `#listDormant` (about 580) to `#namedWake` (about 1076), and every caller of them (`grep -n '#afterWake(\|#wakeKeying(\|#wakeDormant(\|#wakeLater(\|#wokeWaiting(\|#namedWake(\|#listDormant(' src/core/scheduler/scheduler.ts`).

**Seam.** New files under `src/core/scheduler/`: `runner-wake.ts` (the class `RunnerWake`, its host interface `RunnerWakeHost`, the asker types), `runner-wake-rules.ts`, `runner-wake-open.ts`, `runner-wake-listing.ts`. First edit: `test/scheduler/runner-wake.test.ts` with two failing rows, `run --all` while eager (taken in this turn, nothing opened) and `run --all` while the remote is dormant (the remote woken, the owed baseline run, the request taken after), over `test/scheduler/catch-up-fixture.ts`, the real `RunnerGate` with a scripted `Dormancy` (as `test/scheduler/lease-wait.test.ts` builds one) and recorders for `RunnerWork` and the intake. Then, in this order:

1. `request-intake-types.ts`: the types `Opens` and `RunnerWakeRule<A>` and the member `runnerWake` on `Request` and `NowRequest`, as the design gives them. Each request declaration states it (`checkpoint-requests.ts`, `narrow-run.ts`, `retries.ts`, `request-intake-requests.ts`, `imports-waiting.ts`, `outage-recovery.ts`): the runners and the owed key that its scheduler method passes to `#afterWake` today, or a named skip. The intake never reads the member.
2. `RunnerWake`: the five fields and the twenty methods move as they are. What they need from the scheduler becomes a port on `RunnerWakeHost` (the lock, the gate, the five `RunnerWork` members, the intake's `take`, started and closed, the policy, the baseline, the recovery, tracking, the background error, the listing, the install stamp, the log, the dirty-paths read, `pump`).
3. The entry points: each of the 17 places becomes one call of `take`, `ask` or `inTurn` (the design's "How the entry points read"). `TierScheduler` loses its `#intake` field: the runner wake holds the intake.
4. The table: one row for each asker and state that differ, each with a `rule` name; K1 to K10 of the design carry theirs and keep today's behaviour.

**Rules.** Move, do not improve: the three wake paths, the two `gate.wakeRemote()` calls, the `pump` port and the unlocked write stay as they are, each named in the table. `first` and `whileDeferred` exist only for `requestRetries` and `requestImportRetries`. `take` is not `async`: with a skip, or with nothing owed and the remote not dormant, the intake is called in the caller's turn (row 011-198). `#waitChanges` stays in the scheduler.

**Owns:** `scheduler.ts`, the four new files, the one member in `request-intake-types.ts`, the one member in each declaration file, `test/scheduler/runner-wake.test.ts` and a fixture file beside it. Leave every existing test file unchanged.

**Done when** `wc -l src/core/scheduler/scheduler.ts` is at most 1,950; `grep -cE '#(baselineOwed|wakeAtStart|dormantListing|listedUnproven|leaseOwed|gate|intake)\b' src/core/scheduler/scheduler.ts` gives 0; `grep -cE '#(remoteDormant|runnerDeferred|keyingDeferred|owesFor|owesKeying|wakeDormant|wakeLater|wakeKeying|afterWake|notTaken|wokeWaiting|namedWake|dormantWakes|catchUp|remoteBound|listDormant|listingDropped|wakeHint|hasClosureIndex|owedAtStart)\b' src/core/scheduler/scheduler.ts` gives 0; a request without `runnerWake` fails typecheck (a `@ts-expect-error` test); the table passes with a row per asker of the design's list and K1 to K10 named; `git diff --stat` shows no line of `request-intake.ts`, `step.ts`, `admission.ts`, `daemon.ts` or `src/core/types/scheduler.ts`; these pass with no test file edited: `timeout 900 pnpm exec vitest run test/scheduler`, then `timeout 900 pnpm exec vitest run test/daemon/deferred-keying.test.ts test/daemon/commit-wake.test.ts test/daemon/composite-jest-gate.test.ts test/daemon/dormant-listing*.test.ts test/runner-host/remote/pool-router*.test.ts test/runner-host/remote/daemon-lane-dormant*.test.ts`; lint and typecheck are clean.

## W2: row `011-460`. Shape: **slice**. Use /worker.

**Outcome.** One wake procedure and the rules as one value; behaviour unchanged except two things nothing can observe.

**Read.** `research/runner-wake.md`: decisions 3 and 5, the K table, "Tests"; the module as W1 left it.

**Seam.** `runner-wake-open.ts`: the three paths W1 moved (a request's, the HEAD move's, the commit ask's) become one private procedure whose differences are flags. `runner-wake-rules.ts`: `const RULES = { ... } satisfies Record<AskerKind, Rule>`, one entry per asker, with K2, K5, K7, K8, K10 and K9's unlocked write as named flags that keep today's behaviour. First edit: a failing type test that an asker kind with no entry in `RULES` does not compile. An owed request is kept as its declaration and replayed through `take`; K5's flag keeps today's replay (every runner, no key).

**As W1 landed (0.1.692).** `inTurn` is overloaded: a promise for `start`, a promise or `null` for `head-move`, nothing for `retry-taken`, `revision` and `commit-ask`; keep those return shapes, since the scheduler awaits only where the code before the move awaited. The baseline port takes a `ran` callback for the wake's part of a baseline. The table has 63 tests over a fixture whose `track` starts its callback synchronously and whose in-turn rows hold a real `Mutex`. Two notes of `reviews/0.1.692-r2.md` are yours: S2, the active HEAD-move path has one promise hop more than before the move (`headMoveInTurn` returns the promise of a second async function): when the three paths become one procedure, the HEAD move awaits `context.head()` with no extra hop, and a table row pins the order of a competing request at that boundary; S3, the row `wake-hold-stays-open-until-after-tier-catch-up-applies` does not fail when the hold is released before `afterTier`, because its assertion throws inside the `afterTier` callback and `wakeKeying` swallows that error: record what the hold was when `afterTier` ran and assert it after the wake resolves, and show that releasing the hold early fails the row.

**Rules.** Two fixes only. `close()` clears the owed requests. One `gate.wakeRemote()` per wake, if `RunnerGate.wakeRemote` and the `Dormancy` behind it make a second call while the first is in flight a no-op: show it from `runner-gate.ts` and `src/core/runner-host/remote/dormant.ts` in your notes, with a test; if you cannot show it, keep both calls and the flag.

**Owns:** `runner-wake*.ts`, `test/scheduler/runner-wake.test.ts`, and the single-axis cases of `test/scheduler/dormant-wake-added.test.ts`, `dormant-listing-wake.test.ts`, `dormant-listing-drop.test.ts` and `lease-wait-listed.test.ts` that the table repeats: delete only a case whose asker, state and expectation are a row of the table, and name each in your notes. A case that also proves the scheduler's wiring to the daemon or the pool router stays.

**Done when** `grep -c 'gate.hold(' src/core/scheduler/runner-wake*.ts` gives 1; `RULES` is the only place an asker's rule is written; the table's rows changed only for the two fixes (show the diff of the table in your notes); `timeout 900 pnpm exec vitest run test/scheduler` and W1's second command pass; lint and typecheck are clean.

## W3: row `011-461`. Shape: **slice**. Use /worker. Harder row.

**Dropped 2026-12-01, not dispatched** (coordinator b5be8b17): `research/runner-wake.md`, "Row 011-461 dropped". The section below is the brief as written before rows 011-459 and 011-460 landed; its seam does not fit the landed code. What remains is proposed row 011-468.

**Outcome.** A request's wake starts no work itself: the module's lock turns are requests the intake takes, and the module names no `pump` and no `Mutex`.

**Read.** `research/runner-wake.md`: decision 4 and row 011-461; `research/request-intake.md`, "Decisions" 3 and "The pump is opaque to the intake"; `request-intake.ts` whole (read only); `outage-recovery.ts` `outageRecoveryRequest` as the pattern of a request a module takes for itself.

**Seam.** `runner-wake-open.ts`: after the wake's walk and hold, the catch-up runs as a request of the module's own, taken through the host's `take`: its stage is the catch-up (the owed baseline, the owed work, or a recheck), its runner-work rule waits behind the work it queued, and the intake's last rule starts work. The hold is released once that request has answered; then the asker's request is taken. `runner-wake-listing.ts` and `dormant-listing.ts`: the listing's apply turn becomes such a request too. First edit: a failing test, over every state and request asker of the table, that a recording intake takes the catch-up's request and then the asker's, with the hold released between, and that the host's `pump` is never called.

**Rules.** No member is added to `Request` and `request-intake.ts` does not change. In-turn askers (`inTurn`) keep running their catch-up in the caller's turn; their caller starts work as today. Name the timing difference in your notes: a tier the baseline queued no longer starts before the request is taken.

**Owns:** `runner-wake*.ts`, `dormant-listing.ts`, the `pump` and lock ports of `RunnerWakeHost` and their wiring in `scheduler.ts`, `test/scheduler/runner-wake*.test.ts`.

**Done when** `grep -cE 'pump|Mutex' src/core/scheduler/runner-wake*.ts src/core/scheduler/dormant-listing.ts` gives 0; the K1 row is gone from the table and no other row changed; the new test passes; `timeout 900 pnpm exec vitest run test/scheduler` and W1's second command pass with no existing test edited, or each edited case is named with the timing it pinned; lint and typecheck are clean.

## Candidates and review

One candidate per row. Reviewer: `--backend codex --model gpt-6.1-sol --effort high`, pinned to the candidate's SHA, told to check the counts of the design's table, that the interface callers learn got smaller (six methods; no entry point of `TierScheduler` decides a wake), that no rule is left behind in a caller, and for W1 that the move changed no behaviour (K1 to K10 kept). Benchmark (`docs/process.md` step 6c): `@scheduler`, the release the candidate starts from paired with the candidate, on boat.dev.
