# Runner wake: one module that opens a deferred or dormant runner

Design for card 5 of the architecture review of 2026-11-30 (`architecture-review-2026-11-30.md`), lane A, coordinator b5be8b17. Recounted on main at `b0a27b3a6b` on 2026-11-30 by one read-only explorer; three read-only designers then drew the interface three ways and the coordinator picked. Nothing was run. Terms: `GLOSSARY.md` (Runner wake; Request, Request intake, Wake, Start facts, Admission), module, interface, seam, depth and locality as in the `codebase-design` skill. Rows 011-459 to 011-461; proposed rows 011-462 to 011-467.

The human, 2026-11-30 (task 8e9f68fe): implement all Strong cards. The choices below are the coordinator's, each with its reason.

## Problem

Some runners get no keying call in the background: a runner whose groups run only on request (spec 026 D1, deferred keying) and every runner of a dormant remote (D14). Such a runner must be opened before certain askers can be served, and the work it missed is owed until then. Which asker opens which runners in which state, what stays owed and where, and what is answered at once, is decided entry point by entry point in `TierScheduler` (`src/core/scheduler/scheduler.ts`).

### Recount at `b0a27b3a6b`

| Count | Review of 2026-11-30 (at `0a6ea3b7bc`) | Now |
|---|---|---|
| Lines of `scheduler.ts` | about 1,700 implied by its line ranges | 2,307 |
| Wake state in `TierScheduler` | 4 fields | 5 fields (`#baselineOwed`, `#wakeAtStart`, `#dormantListing`, `#listedUnproven`, `#leaseOwed`), plus `#waitChanges` shared with the install wait, plus its uses of `RunnerGate` and `RunnerWork` |
| References to that state | 74 | 85 to the state, 95 calls of the wake methods |
| Private wake methods | `#afterWake`, `#wakeKeying`, `#notTaken`, `#leaseOwed` named | 20, lines 572 to 1101: `#listDormant`, `#listingDropped`, `#start`, three predicates, `#dormantWakes`, `#hasClosureIndex`, `#wakeHint`, `#owedAtStart`, `#wakeDormant`, `#wokeWaiting`, `#remoteBound`, `#owesKeying`, `#wakeKeying`, `#catchUp`, `#owesFor`, `#afterWake`, `#notTaken`, `#wakeLater`, `#namedWake` |
| Lines that are wake logic | about 350 | about 470: 342 in the methods, 15 in fields and ports, about 113 in the preambles of entry points |
| Entry points that decide a wake themselves | not counted | 17: seven request methods through `#afterWake`, `start`, the install end, the edit pass (three places), the commit ask, `nudge`, `readers`, `openRunners`, `requestImports`, `requestImportRetries`, the lease bind |
| Commits to `scheduler.ts` since 2026-11-18 | 33, 14 on wake | 40, 19 on wake |
| Commits to `scheduler.ts` and the wake helpers since 2026-11-23 | 26, 16 fixes | 32, 19 fixes |
| A table test of asker and state | none | none. `RunnerWork` has no direct test; `RunnerGate` has one (`test/daemon/composite-jest-gate.test.ts`). Twelve files in `test/scheduler/` cover single axes |

One claim of the review no longer holds: `refreshObserved`, `requestImports` and `requeueUnknown` do go through the request intake (since `765f2abeca`). What they skip is the wake check, on purpose (spec 026 D1.2, D14.5). All ten request methods reach the intake today; seven of them wrap that call in `#afterWake(runners, take, owe)`.

One claim holds and is the card's named defect: `#wakeKeying` takes the scheduler's lock and calls `#pump` itself (`scheduler.ts:987,993`), and starts work a third time through `RunnerWork.afterTier` (`runner-work.ts:419`). Row 011-322 ruled that out for a request: the intake ends by starting work.

### The rules as they are, and where they disagree

The explorer wrote today's table of asker by state from the code and from spec 026 (D1, D14, D21.3, D21.4, D24, D28, D29). It found these, each read in source code:

| # | What | Where |
|---|---|---|
| K1 | A request's wake starts work itself, up to three times | `scheduler.ts:993`, `runner-work.ts:419`, then the intake |
| K2 | Three wake paths run the catch-up differently: `#wakeKeying` (owing runners, a recheck, a wait for the applied work), the HEAD-move branch of the edit pass (the owed baseline only, inline), the commit ask (`#owesFor`, later) | `:978-1002`, `:691-703`, `:516-518` |
| K3 | Stop never wakes a dormant remote; spec D14.5 lists "Stop's required-group request when something is owed" as a wake; `test/scheduler/dormant-remote.test.ts:181` asserts it stays dormant | `:1421-1422` |
| K4 | `gate.wakeRemote()` is called twice for one wake of a remote that does not wait for a lease | `:914`, `:928` |
| K5 | A request owed during a lease wait is replayed with every runner and no key, so if the stack is unbound again it is refused into a background error and lost | `:949-958` |
| K6 | Three predicates under near names: deferred or dormant; dormant and not deferred by policy; baseline owed and dormant (the admission fact) | `:818-835`, `:1191` |
| K7 | A narrow run's owed key holds its path list, so "the latest of each kind" (D21.4) is the latest per path list | `:1359` |
| K8 | A request for a lint group names no runner and still runs the owed baseline, opening every runner | `#owesFor([])` |
| K9 | `openRunners` writes `#baselineOwed` outside the lock; the owed requests are not cleared at close | `:1279`, `#close` |
| K10 | The install that ends a wait starts as `start` does and never launches the dormant listing | `:662-665` |

## Three designs

Each designer got the same brief and one constraint.

| | A: one `ask` | B: the decision as data | C: the request declares its wake |
|---|---|---|---|
| Interface | One `ask` over 13 asker kinds with four return shapes, `facts()`, `close()` | `start`, two `ask` forms over 13 kinds, three queries; inside, a pure `decideRunnerWake(asker, facts)` called again at four moments, and a carrier | `take(request)`, `ask(asker)` outside a lock turn, `inTurn(asker, turn)` inside one, `facts()`, `listingSettled()`, `close()`; a request declares `runnerWake` |
| A request's wake | the caller passes `opens`, `owe` and a `take` closure | the caller passes a `go` closure | one declared member on the request; leaving it out does not compile |
| Lock turn | "outside a turn" is a convention; a wrong call waits on itself | the same | the turn is an argument of `inTurn`, so the type says it |
| Owed request at a lease bind | a kept closure | a kept closure with its asker | the kept declaration, replayed as it was declared |
| No `#pump` from a wake | its catch-up is a request of the module's own, taken by the intake | a new member `behind` on `Request`, which the intake waits on before its first rule | a request of the module's own, taken by the intake |
| Change to the intake | none | its core path | none: one declared member it never reads |
| Table test | real store, ledger and gate, recorded runner work | no fakes: values in, values out | pure rules as data plus a short test of the order of effects |
| Riskiest part | every caller goes through one method with four shapes | the loop over four moments; a fact read at the wrong moment is a lease-wait race | the catch-up request's timing |

**Picked: C, with two things from A and one from B.**

- C puts the rule where the request intake already puts every other rule of a request: in its declaration, with a named reason to skip (`request-intake.md`, decision 3). A wrong runner set or a wrong owed key is then one visible line, and K5 is fixed by deleting an override, since the owed thing is the declaration.
- C's three entries are the three situations that really differ: a request, an asker outside a lock turn, an asker inside one. A hides that difference behind one name and B behind a convention; both designers named it as their weak point.
- From A: the table's row shape (a greppable rule name per row, the states by name), and the rules written as one value, `RULES satisfies Record<AskerKind, Rule>`, so a new asker does not compile without a rule and a later fix is one flag.
- From B: the invariant "no decision crosses a wait" (the facts are read again after each wait), and the test that no request's wake starts work itself, over every state.
- Rejected in B: the decision called again at four moments. It makes the table free of fakes, at the price of a carrier whose order of waits is still code and of a reader who must learn four moments. And `behind` edits the intake's path, which the card leaves alone.

## The module

One module, **the runner wake**, on the scheduler's side. Files under `src/core/scheduler/`, no barrel; `scheduler.ts` imports only the first:

- `runner-wake.ts`: the class and its interface.
- `runner-wake-rules.ts`: the rules as data and the pure first decision.
- `runner-wake-open.ts`: the one wake procedure, the hold, the owed requests.
- `runner-wake-listing.ts`: the dormant listing's launch, drop and apply.
- `wake-hint.ts`, `owed-at-start.ts`, `dormant-listing.ts`, `remote-unbound.ts`: unchanged, now imported only by the module.

### The interface

```ts
// request-intake-types.ts: one declared member; the intake never reads it
/** The runners an asker names, resolved against the policy in force when applied. */
export type Opens = "all" | { readonly group: string } | { readonly files: readonly TestFileRef[] };

/** Before the intake, not one of its rules: the runner wake a request needs. */
export type RunnerWakeRule<A> =
  | {
      readonly open: Opens;
      /** D21.4: unbound under a lease wait, the request is kept under `owed` (the latest per key) and taken at the bind. */
      readonly leaseWait: { readonly owed: string } | Skip;
      /** A request taken after the wake and before this one (the retry's outage recovery); `null`: none. */
      readonly first?: (context: SchedulerContext, ledger: Ledger) => Request<unknown> | null;
      /** Row 026-61: while runner work is deferred, taken only if `onlyIf`; else it answers `else` and opens nothing. */
      readonly whileDeferred?: { readonly onlyIf: (context: SchedulerContext, ledger: Ledger) => boolean; readonly else: A };
    }
  | Skip;
// Request<A, P>:  readonly runnerWake: RunnerWakeRule<A>;
// NowRequest<A>:  readonly runnerWake: Skip;

// runner-wake.ts
/** Askers inside the caller's lock turn. */
export type TurnAsker =
  | { readonly kind: "start" }          // the start's keying; also the install that ends a wait
  | { readonly kind: "retry-taken" }    // the start or an interval pass took a stored retry
  | { readonly kind: "head-move" }      // a pass, before it reconciles
  | { readonly kind: "revision"; readonly changes: readonly FileChange[] }
  | { readonly kind: "commit-ask"; readonly group: string };
/** Askers outside any lock turn. */
export type Asker =
  | { readonly kind: "started" }        // the start's turn ended
  | { readonly kind: "stop" }
  | { readonly kind: "named-wait"; readonly paths: readonly RelativePath[]; readonly read: SyncRead }
  | { readonly kind: "commit-wake" };

export class RunnerWake {
  constructor(host: RunnerWakeHost);
  /** A request: its declared wake, then the intake. Synchronous for a `NowRequest`. */
  take<A>(request: NowRequest<A>): A;
  take<A, P>(request: Request<A, P>): Promise<A>;
  /** Outside any lock turn. `null`: nothing opens, the asker goes on in this turn; else it resolves once open and caught up. */
  ask(asker: Asker): Promise<void> | null;
  /**
   * Inside the caller's lock turn: what must run in the turn runs now, the rest after it, tracked.
   * As built (review `reviews/0.1.692.md` S2): an asker whose part in the turn awaits nothing answers
   * synchronously, as the code before the move did. `start` gives a promise, `head-move` a promise or
   * `null` (no commit group owes a baseline), `retry-taken`, `revision` and `commit-ask` nothing.
   */
  inTurn(asker: TurnAsker, turn: { readonly context: SchedulerContext; readonly ledger: Ledger }): Promise<void> | null | void;
  /** `deferred`: background runner work is owed, not queued (D14.2). `holdsTiers`: the admission fact `remoteDormant` (D28.5). */
  facts(): { readonly deferred: boolean; readonly holdsTiers: boolean };
  /** D29.1: the dormant listing was applied, dropped or never started. */
  listingSettled(): Promise<void>;
  close(): void;
}
```

Six methods, nine asker kinds, one declared member and one error (`RemoteUnbound`). They replace 5 fields, 20 private methods and 17 deciding entry points.

Rules of the interface:

1. **Same turn.** `take` is not `async`. With a skip, or with nothing owed and the remote not dormant, the intake is called in the caller's turn, so a request still joins the pass queued before it (row 011-198).
2. **One refusal.** A request the wake leaves bound to no pool throws `RemoteUnbound` before the intake sees it, with today's text, which says whether it is owed.
3. **Owed requests.** One request per `owed` key, the latest. What is kept is the declaration.
4. **Before the start, after close.** Nothing opens. `take` passes to the intake, whose first rule answers. A wake asked in the start's turn runs at `ask({ kind: "started" })`.
5. **Any wake ends the dormant listing** (D28.3).
6. **No decision crosses a wait.** After the remote's walk, after the lock is taken and after the remote settles, the module reads its state again before it acts.
7. **Background wakes never reject.** Their errors go to the scheduler's background error with today's three subjects.
8. **The lease bind and the listing's apply are not entry points.** The module registers `gate.onRemoteBound` and owns the listing task.

`TierScheduler` no longer holds the request intake; the runner wake does. So a request reaches the intake only through `take`, all ten of them, and the public methods of `Scheduler` keep their signatures and what `daemon.ts` passes them (promised to lane B, 2026-11-30).

### How the entry points read after the change

```ts
// start, inside its lock turn
await this.#runnerWake.inTurn({ kind: "start" }, turn);
if (missing === null && this.#takeRetries(context, ledger)) {
  ledger.commit();
  await this.#runnerWake.inTurn({ kind: "retry-taken" }, turn);
}
// after the turn
this.#runnerWake.ask({ kind: "started" });
this.#pump();

// requestFullSuite; its declaration: runnerWake: { open: "all", leaseWait: { owed: "run-all" } }
return this.#runnerWake.take(fullSuiteRequest(request, { quiet: this.#quiet, warmUp: this.#warmUp }));

// promote; its declaration, with files: { open: { files }, leaseWait: { skip: "D21.4: refused, never owed" } }
return this.#runnerWake.take(promoteRequest(testFiles, withinMs, wakeCatchUp));

// requestImports; its declaration: runnerWake: { skip: "D1.2: an import is background work; its refresh is owed" }
return this.#runnerWake.take(importRequest(projects, imports, queue, !this.#runnerWake.facts().deferred));

// readers (a named wait)
const opening = this.#runnerWake.ask({ kind: "named-wait", paths, read });
if (opening !== null) await opening;

// nudge (Stop)
const opening = this.#runnerWake.ask({ kind: "stop" });
if (opening === null) return this.#groups.nudge(ledger);
```

### What it hides

State: baseline owed, the wake asked during the start, listed and unproven, the owed requests, the listing task. `RunnerGate` keeps its holds and dormancy and `RunnerWork` its owed work; the module is their only caller in `src/core/scheduler/` for `hold`, `owing`, `keyed`, `wakeRemote`, `remoteUnbound`, `remoteSettled`, `waitsForLease`, `owes`, `catchUp`, `forgetOwed` and `queueWake`. `#waitChanges` stays in the scheduler as the install wait's, and reaches the baseline through a port.

Rules: the three predicates of K6, each named once; which runners an asker names; the wake hint and the closure-index rule; what is owed at start; a named wait's resolution; the listing's ten launch conditions and six drop reasons; the hold's lifetime; which catch-up runs (the owed baseline, the owed work, a recheck); the refusal's text; the replay at the bind.

### What stays outside

- `step.ts`, `admission.ts` (it reads `facts().holdsTiers` as it reads `remoteDormant` today), `refined.ts`, `wakes.ts`, `clock.ts`, `calendar-steps.ts`, `decide-yields.ts`, `tier-plan.ts`.
- `request-intake.ts`: no line changes. `request-intake-types.ts` gains the declared member.
- `runner-gate.ts` and `runner-work.ts`: the module calls them. Lane B's card 10 replaces the runner-name maps of `runner-gate.ts` with its runner-kind table; this card does not touch them.
- The runner wake as a scheduler event. The step decides inside one lock turn and has no way to answer a caller; a wake must answer its asker, often before any lock, and waits on the remote's walk between decisions. A later card may post "open" as an event.

## Decisions (coordinator b5be8b17, 2026-11-30)

1. **Design C** (above).
2. **The whole move is one row.** A part of the wake state left in the scheduler would need a temporary way to read the rest, which widens the interface the row is meant to shrink. Row 011-459 moves all of it as it is, the three wake paths and the `pump` port included, and pins it.
3. **Nothing is fixed silently.** K1 to K10 are rows of the table, each with its rule name. K1 is the card's named defect and row 011-461 removes it. The rest are kept as flags of the rules, and each fix is a proposed row for the human (below), except two that nothing can observe, which row 011-460 makes: one `gate.wakeRemote()` per wake where the gate's own contract makes the second call a no-op (K4; the worker shows it or keeps the flag), and the owed requests cleared at close (K9, second half).
4. **The module's own lock turns go through the intake** (row 011-461). After the wake's lock turn, the module takes one request of its own, the catch-up's, which waits behind the queued runner work by the intake's third rule and starts work by its last. The outage recovery is already such a request (`outage-recovery.ts`). The glossary's Request entry gets a sentence. The timing difference is named in the row's notes: a tier the baseline queued no longer starts before the request is taken.
5. **`first` and `whileDeferred` stay narrow.** Each serves one request (the retry's recovery; a CI import's retries). They are declared, so they are greppable, and cheaper than a second way in.
6. **The host is wide and that is accepted.** About 16 ports: the lock, the gate, five members of `RunnerWork`, the intake's `take`, the started and closed reads, the policy, the baseline, the recovery, tracking, the background error, the listing, the install stamp, the log, a dirty-paths read (so the module makes no git call itself) and, in row 011-459 only, `pump`. The ports are what the module needs from the scheduler; the interface callers learn is the six methods.
7. **Lines.** The module's files come to about 700 lines for about 470 moved, because each rule is written once as data and once as its doc. The count that matters is the interface: 6 methods against 20, and 0 entry points that decide.

## Tests

Replace, don't layer.

- **New, row 011-459:** `test/scheduler/runner-wake.test.ts`, one table. Row shape:

```ts
type Row = {
  rule: string;                 // greppable; K1 to K10 carry theirs
  asker: AskerName;             // the ten requests (with group-lint, promote with no file, import-retry),
                                // the five turn askers (revision as a code path and as a doc path),
                                // the four outside askers (named wait: resolved, unresolved, snapshot),
                                // lease-bind, listing-applied
  state: "eager" | "deferred" | "deferred, baseline owed" | "deferred, work owed" | "deferred, runner stale"
       | "dormant" | "dormant, deferred by policy" | "dormant, listed" | "lease wait" | "unbound, not-run"
       | "install awaited" | "before start" | "closed";
  opens: readonly GatedRunner[];
  remoteWakes: number;
  catchUp: "baseline" | "owed work" | "recheck" | null;
  when: "this turn" | "awaited" | "after the turn";
  owed: readonly string[];      // after: "baseline", "runner work", "request:run-all"
  answer: "taken" | "taken after" | "at once" | `refused: ${string}`;
};
```

  A `Record<AskerName, ...>` over the asker union makes a new asker fail typecheck without rows. The fixture: a real store and ledger (`test/scheduler/catch-up-fixture.ts`), the real `RunnerGate` over a scripted `Dormancy`, a recorder for `RunnerWork` and for the intake.
- **A type test:** a request without `runnerWake` does not compile (`@ts-expect-error`).
- **Row 011-461:** over every state and request asker, the fake intake takes the catch-up's request and then the asker's, the hold is released between, and the module starts no work itself.
- **Stay unchanged in all three rows:** the twelve wake files of `test/scheduler/` (`deferred-keying*`, `dormant-*`, `lease-wait*`, `wake-hint`), `test/daemon/` and `test/cli/` wake tests, `test/e2e/spec-026-*`.
- **Deleted in row 011-460:** the single-axis cases the table repeats. The worker names each in its notes; a case that also proves the scheduler's wiring stays.

## Counts that must move

| Count | At `b0a27b3a6b` | After 011-459 | After 011-460 | After 011-461 |
|---|---|---|---|---|
| Lines of `scheduler.ts` | 2,307 | at most 1,950 | at most 1,950 | at most 1,950 |
| Wake fields in `TierScheduler` | 5 | 0 | 0 | 0 |
| Private wake methods in `TierScheduler` | 20 | 0 | 0 | 0 |
| Entry points that decide a wake | 17 | 0 | 0 | 0 |
| `grep -cE '#(baselineOwed\|wakeAtStart\|dormantListing\|listedUnproven\|leaseOwed\|gate\|intake)\b' scheduler.ts` | 49 and more | 0 | 0 | 0 |
| Wake procedures (`gate.hold(` call sites in the module) | 3 paths | 3, moved | 1 | 1 |
| Rules written as code branches per entry point | 17 | in the module | 1 value, `RULES` | 1 |
| `pump` or `Mutex` in `runner-wake*.ts` | n/a | present, moved | present | 0 |
| A table of asker by state | 0 | 1 | 1 | 1 |
| Lines changed in `request-intake.ts` | | 0 | 0 | 0 |
| Public signatures of `Scheduler` changed | | 0 | 0 | 0 |

## Rows (spec 011; approved, the human, 2026-11-30, task 8e9f68fe: implement all Strong cards)

1. **011-459, one runner wake module, behaviour preserved.** After card 2 (rows 026-72 to 026-74) is on main. Done when: the wake state and the 20 wake methods are in the module, moved as they are; the ten request declarations state `runnerWake`, and a request without it fails typecheck; `TierScheduler` holds no intake and no wake state, and the counts of the table above hold; the table test has a row for every asker and state that differ, with K1 to K10 named; the existing wake tests pass unchanged; no line of `request-intake.ts`, `step.ts`, `admission.ts` or `daemon.ts` changes; no public signature of `Scheduler` changes.
2. **011-460, one wake procedure, rules as data.** After 011-459. Done when: the three wake paths are one private procedure; the rules are one value, `RULES satisfies Record<AskerKind, Rule>`, and each of K2, K5, K7, K8, K10 and the first half of K9 is a named flag of it, behaviour unchanged; an owed request is its declaration, replayed as declared except for K5's flag; close clears the owed requests; one `gate.wakeRemote()` per wake if the gate's contract makes the second a no-op, shown in the notes; the table's rows change only where these two fixes say; the cases the table repeats are deleted and named.
3. **011-461, a request's wake starts no work itself.** After 011-460. Done when: `runner-wake*.ts` and `dormant-listing.ts` name no `pump` and no `Mutex`; the module's lock turns are requests the intake takes; the K1 row is gone; the test over every state and request asker passes; the timing difference is named in the notes and in `status.md`; the glossary's Request entry says a module may take a request of its own.

Proposed, separate, awaiting the human (`docs/board/proposed/`), each read in source code and not run:

- **011-462** Stop and a dormant remote: spec 026 D14.5 says Stop's required-group request wakes it when something is owed; the code and `dormant-remote.test.ts:181` keep it dormant (K3).
- **011-463** a commit while a start's baseline is owed catches up without the recheck and the wait a request's wake has (K2).
- **011-464** a request owed during a lease wait is lost if the stack is unbound again at the bind (K5).
- **011-465** a narrow run's owed key holds its path list (K7).
- **011-466** a request for a lint group opens every runner while a baseline is owed (K8).
- **011-467** the install that ends a wait never launches the dormant listing (K10).
- **011-468** a request's wake still starts work itself where no later rule would (K1; what row 011-461 was to remove; see "Row 011-461 dropped").

## Row 011-461 dropped (coordinator b5be8b17, 2026-12-01)

Decision 4 and row 011-461 were written before rows 011-459 and 011-460 landed. Read against the landed code (0.1.695, one read-only design pass, nothing run), the row cannot be met as written without one of two things this card rules out, so it is dropped and K1 stays a named row of the table, as K2 to K10 do.

What the code says:

- The request intake has one place for asynchronous work under the lock, a request's plan (`runnerWork.always`), and it runs behind the runner work already queued (`RunnerWork.afterTier`). Its `apply` and `stage` are synchronous, and a stage runs inside the store's transaction. The owed baseline is asynchronous. So the catch-up as a request is a plan that does all the work with a stage that can never run, three times over (the catch-up, the wait for the opened runners, the listing's apply turn).
- That mapping removes the names `pump` and `Mutex` from the module and not the defect: the pump is called up to five times per request wake where it is called three times today, and the catch-up's lock turn moves behind queued runner work, so a request or a batch that asks for the lock in that window now runs before the catch-up. Review 0.1.695 failed a candidate for one such reordering.
- It also adds a refusal a caller can see: closed after the request was taken, the queue rejects it (`squeal scheduler: closed`) where the guarded lock turn returns quietly today.
- The timing difference decision 4 names ("a tier the baseline queued no longer starts before the request is taken") does not follow from it, since the catch-up request's own last rule starts the work.
- Who would start the work if the module stopped: with runners held, `afterTier`'s own pump, in the same synchronous run; with nothing held, a request asker's own last rule, except when the wake ends unbound or the request throws before that rule; for every other asker (Stop, a named wait, a commit wake, the start, a retry taken, a revision, a commit ask, the lease bind, the listing applied) nobody.

A clean form needs a new intake shape: asynchronous work under the lock with no store write. That changes `request-intake.ts` and the `Request` type, which the card leaves alone, and it moves when a catch-up runs against other requests, which is a behaviour decision. Both are the human's: proposed row 011-468, which also carries the two pump calls that are redundant today (`runner-wake-open.ts`, the in-turn catch-up's and the one just before `afterTier`) and the re-review's note N1.

Card 5's stated result does not depend on this row: the request methods ask the runner wake and then the intake, all ten of them, and `scheduler.ts` holds no wake state. The count "`pump` or `Mutex` in `runner-wake*.ts`: 0" of the table above is not reached.

## Process

Product code in `src/`. One worker per row, in order. One candidate per row: row 011-459 is a move of about 420 lines and gets a review that can read it as a move; rows 011-460 and 011-461 each change one thing. Each candidate gets the benchmark comparison of `docs/process.md` step 6c: `@scheduler` against the release it starts from.

Order with the other lanes: this card edits `scheduler.ts` and the wake helpers, which no other lane owns. Lane B's card 10 (row 011-448) edits the name maps of `runner-gate.ts` and lands first; its card 6 edits `daemon.ts` and the bridge and calls the scheduler's public methods, which do not change. Card 1 of this lane starts from the code as it is after row 011-461.
