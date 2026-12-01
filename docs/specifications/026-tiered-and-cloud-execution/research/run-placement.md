# Run placement: one module decides where a background run goes

Design for card 1 of the architecture review of 2026-11-30 (`specifications/011-core/research/architecture-review-2026-11-30.md`), lane A, coordinator b5be8b17. Recounted on main at `a9d8389ee2` (0.1.699) on 2026-12-01 by one read-only explorer, after cards 2 and 5 landed; three read-only designers then drew the module three ways and the coordinator picked. Nothing was run. Terms: `GLOSSARY.md` (Run placement, Run host, Run grant; Not-run reason, Admission), module, interface, seam, adapter, depth and locality as in the `codebase-design` skill. Rows 026-79 to 026-87; proposed rows 026-88 to 026-94.

The human, 2026-11-30 (task 8e9f68fe): implement all Strong cards. The choices below are the coordinator's, each with its reason. The card is a restructuring: what a user or an agent reads does not change. The one defect the card names (a run that comes back to this machine waits for CPU without the wait row status reads) needs new words in status and is proposed row 026-94 (slice 5, as cut down on 2026-12-01).

## Problem

A tier the scheduler admitted goes to `runner.run`. When a remote is configured, that call reaches the remote lane (`src/core/runner-host/remote/lane.ts`), a runner adapter that decides alone, inside `run()`, where the tier runs and what happens when the first choice fails. The scheduler sees only the report.

Recount at `a9d8389ee2` (file:line as read there):

| Fact | Count |
|---|---|
| `lane.ts` lines; `RemoteLaneOptions` members | 1,463; 36 |
| `daemon-lane.ts`, `pool-router.ts`, `admission.ts` lines | 791, 697, 318 |
| Modules one background run passes, scheduler to machine | 24 |
| Rules that run a tier again (proof retry `:692-702`, late grant `LATE_RUNS` `:303`, reconnect once `:1145-1159`, backoff `:459-474`, the remote admission poll `admission.ts:219-240`) | 5, plus the compare resend and the install, each once |
| `whenLost` compared | 10 times in `lane.ts`, 12 on the path |
| Sites that run files here instead (`instead` `:1075`, `kept` `:1205-1212`, `lostTier` `:1168`, planning) | 4 |
| Waits for permits (the scheduler's look `capacity.ts:101`, `TierPermits.back` `local-permits.ts:58-70`, `remoteAdmission` `admission.ts:219-240`) | 3; only the first writes the wait row status reads |
| Places that build a "not run" report or error on the path | 12 call sites of four helpers, and `kept` joins the sentence by hand (`lane.ts:1217-1225`) |
| Readers that decide from the remote's summary line or a lane note's text | 9 (`cli/remote-outage-text.ts` `SUMMARY_STATE`, `PLANNING_REMOTE`, `laneNoteOutage`, `nextCheckOf` in `summary.ts`, three regexes and two prefix reads in `status/remote-status.ts`) |
| `new Proxy(` on the path; `close` overwritten | 2 (`pool-router.ts:473-483` with a hand-kept list of 11 member names, `daemon-lane.ts:555-565`); 2 |
| Commits to the four files in the week of 2026-11-23; fixes | 47; 27 |
| Test files that run the real lane; tests | 44; about 286 |

What the card's text gets wrong today: its line numbers moved by a few lines; `whenLost` is compared 10 times in `lane.ts` (11 with planning); the retry rules are five, not four; the ran-here `Proxy` is not on the remote path; the chain is 24 modules by this count, not 16; since card 2 the report carries a typed `notRun`, so "the scheduler sees only the report" is less blind than it was. The remote's state still reaches status only as text.

## Three designs

- **A, the smallest interface.** `createRunPlacement(options).run(files, run)` is `RunnerAdapter["run"]`; a `RunHost` port with a local and a remote adapter returns one of six outcomes; the retry loops stay where they are in the remote adapter and ask placement's table through a callback (`again(cause, done)`), so no promise hop moves; `openGrant` gives one grant that moves between pools with one wait. `withRemoteLane` stays as the composition 44 test files enter through.
- **B, decisions as data.** A pure `decidePlacement(state, outcome, facts)` over about 32 named rules, driven by one loop (`place.ts`) that performs each step; the retry loops leave the lane and become rows, with an opaque `Resume` value carrying a run's inputs between attempts. Most testable; it moves every attempt behind a driver loop, so every hop between an outcome and its next step changes.
- **C, the smallest safe steps.** Fallback is regrouped in `lane.ts` and then moved verbatim behind six ports; the summary reaches status as stored facts that carry the line they are of; retries, the grant and the wait loops stay as they are. Every step is a move a reviewer can read; it does not reach "one grant" or "binding as a value", and the lane stays the placer's host.

## Decisions (coordinator b5be8b17, 2026-12-01)

1. **A's interface is the target.** It is the one that hides the policy behind three entry points and leaves the 44 real-lane test files as the behaviour pin, unchanged.
2. **Retries stay in place and read one table.** B's driver loop is rejected for this card: card 5's row 011-460 failed a review because a unified procedure had two fewer promise hops than the paths it replaced, and B changes hops on every attempt. The limits (`differs: 2`, `late: 3`, `dropped: 1`) become one table in placement, read through `again`; the loops do not move.
3. **C's stepping for the fallback.** First a regroup inside `lane.ts` that changes no hop (row 026-83), then the move behind the seam (row 026-84). A reviewer reads the second as a move.
4. **B's rule names are the table test.** Each fallback case is a named row of the test over two fake hosts (`lost-local`, `lost-not-run`, `reconnect-once`, `kept-rerun`, ...), and the two rules nobody wrote down on purpose get names and proposed rows: K11 (a run lost under `local` asks the pool, and a full pool then leaves it not run) and K12 (a third late grant also gets the one reconnect).
5. **The remote's standing is read from its summary line by one function, beside the code that writes the line** (amended 2026-12-01 after `reviews/0.1.702.md`). `summaryFacts(line)` in `summary.ts` holds every pattern that reads a summary line; the status readers and the CLI's outage text take a `RemoteFacts` value from it. Nothing is stored beside the line. The first candidate stored the facts as the writer knows them, in a row of their own that named its line (design C). The review proved that such a value reads differently from the line wherever today's patterns misread it: a reason holding `);` is cut there, a reason that spans lines gives no state at all, and a reason holding `; planning remote;` flips the planning bit; a lane note's value kept colour codes the note's text had lost. Storing the writer's facts therefore changes what a user reads, which is the human's to decide (proposed row 026-93); and a stored value made equal to the line's reading buys nothing over reading the line in one place, at the cost of a store row and one more read per reader. The lane notes keep their one pattern in the CLI (`laneNoteOutage`).
6. **Proof is called by the remote adapter.** The card says "called by placement"; that would put the reply, the proof inputs and a resend on the port. `lane-proof.ts` does not change.
7. **Placement lives in `src/core/scheduler/placement/`, its types in `src/core/types/placement.ts`**, and imports nothing from `runner-host/`. The remote adapter implements the port.
8. **Nothing in the card's leave-alone list changes, and nothing spec 029 edits** (`provider.ts`, `machine-share.ts`, `share-lease.ts`, `settings.ts`, `pools.ts`, `providers/**`).
9. **What this card does not reach, said now:** the number of modules a run passes does not fall (it is 24 or 25 after); `lane.ts` shrinks by what moves out and is split in the last row, the total does not shrink; the four daemon wrappers above the pool router (`track`, `afterEachRun`, `withRunGroups`, `withSlowInstance`) are outside the card's files; the remote machine's own permit wait writes no wait row (it needs a change on the remote side, proposed row 026-91).

## The interface

```ts
// src/core/scheduler/placement/placement.ts
export function createRunPlacement(options: PlacementOptions): RunPlacement;
export interface RunPlacement {
  /** `RunnerAdapter["run"]`: routed, sent, tried again, brought back or left not run. */
  run(files: readonly TestFileRef[], run: RunOptions): Promise<RunReport>;
  state(): { readonly whenLost: WhenLost; readonly notRun: number };
}
export interface PlacementOptions {
  readonly remote: string;
  readonly here: RunHost;
  readonly there: RunHost;
  readonly route: (files, run) => Promise<{ here: readonly TestFileRef[]; there: readonly TestFileRef[] }>;
  readonly guard: (report: RunReport) => readonly TestFileRef[];
  readonly pool: PoolBinding;          // whenLost(), full(): read at each use (D20.8)
  readonly ending: () => boolean;
  readonly changed: () => void;
  readonly log: (text: string) => void;
}

// src/core/types/placement.ts: the seam
export interface RunHost {
  readonly name: string;
  run(files: readonly TestFileRef[], run: HostRun): Promise<HostOutcome>;
  standing(): HostStanding;
}
export interface HostRun extends RunOptions {
  readonly wait: boolean;
  /** The retry table: may this cause run again after `done` tries? */
  readonly again: (cause: "differs" | "late" | "dropped", done: number) => boolean;
}
export type HostOutcome =
  | { kind: "ran"; report: RunReport; kept: (dropped: readonly TestFileRef[]) => void }
  | { kind: "part"; report: RunReport; kept: (dropped: readonly TestFileRef[]) => void; left: readonly TestFileRef[]; why: string }
  | { kind: "refused"; why: string }
  | { kind: "unavailable" }
  | { kind: "lost"; why: string; files: number; end?: "timed-out"; durationMs?: number; named?: RunReport }
  | { kind: "cancelled" };

// src/core/scheduler/placement/grant.ts
export function openGrant(capacity, tier, facts: { gives: boolean; least: number }): RunGrant;
export interface RunGrant {
  /** The run's workers at `where`: what it holds elsewhere goes back first, then the one wait. `null`: cancelled. */
  hold(where: "here" | RemotePermits, ask?: AdmitAsk, cancel?: AbortSignal): Promise<{ workers?: number } | null>;
  shrinkTo(left: number): void;
  end(): void;
}
```

The signatures are the designers'; a worker adjusts a member where the code demands it and says so in its notes.

**It hides** the policy (when a tier runs here instead, when it is left not run and with which reason), the retry limits, the count of files not run, the order of a mixed tier's parts, the one "not run" builder, and the grant's moves between the local pool and the remote's.

**It leaves outside** connect, sync, compare, backoff and sleep (how one host works: the remote adapter), routing (one function handed in), planning and invalidation (not runs), and the pool walk and slots (`pool-router.ts`).

## Issue 339

A lane that is busy when its machine lease is lost keeps its cached host and goes on sending runs to a machine another worktree now leases; results can be stored as current (`research/issue-339.md`; `share-lease.ts:161-164`, `machine-share.ts:297-307`, `lane.ts:597-614`). No repair is in `src`. This card does not fix it: the fix needs the lease's state exposed by `machine-share.ts`, which the card leaves alone and spec 029 is editing, and it decides what a user sees when a lease is lost, which is the human's (proposed row gh-339).

What the card gives the fix: after row 026-84 a run reaches the remote through one call (`RunHost.run`) and a remote result is kept through one call (`outcome.kept`), both made from one function. An ownership check there is one more `HostStanding` state and reuses the `lost` path. Sync and planning go through `reach` in the remote adapter and need the check there too; invalidations are queued beside it (`lane.ts:1293-1311`). The proposed row gets this pointer.

## Slices and rows (spec 026; approved, the human, 2026-11-30, task 8e9f68fe: implement all Strong cards)

One candidate per slice. A slice's candidate is cut only after the slice before it has landed; its workers may start from the earlier slice's candidate while that one is in review (amended 2026-12-01: the slices share few lines, and a repair of the earlier one is rebased under the later).

**Slice 1: a "not run" report is built in one place.**

- **026-79** (card 2's follow-up, on the board): a stored record says "no not-run reason" explicitly.
- **026-80, one builder on the run path.** `src/core/not-run.ts` gains `withNotRun(report, reason)` (the sentence joined to a failure with `"; "`, the value merged by `mergedNotRun`); the lane's `lostReport`, `kept`, the full-pool and unreachable reports, `admission.ts` `notStarted`, the pool router's unbound report and error, and planning's three use one module, `src/core/scheduler/placement/not-placed.ts`. Done when: `grep -cE 'notRunReport\(|new NotRunError\(|notRunText\(|mergedNotRun\(' src/core/runner-host/remote/*.ts` gives 0 for every file (12 call sites today); a test has one case per cause with today's report written out; no existing test changes.

**Slice 2: the remote's standing is a value.**

- **026-81, one reader of the summary line, used by the core's status.** `summary.ts` gains `RemoteFacts` and `summaryFacts(line)`; `status/remote-status.ts` reads the summary row once and takes the facts from it; its five readers take facts. Done when: the patterns that read a summary line are in `summaryFacts` only; a table pins its answer for every line shape the writers produce, the known misreadings included; no reader makes a store read the base does not make; every output is byte-equal.
- **026-82, the CLI's outage text takes the facts.** `cli/remote-outage-text.ts` loses its copies of the state and planning patterns. Done when: `SUMMARY_STATE`, `PLANNING_REMOTE` and `NEXT_CHECK` are in `summary.ts` only; the 14 tests of `test/cli/remote-outage-diagnostics.test.ts` pass unchanged; every output is byte-equal. The lane notes' value is not part of the row (proposed row 026-93).

**Slice 3: fallback in one place.**

- **026-83, regrouped in the lane.** `instead`, `lostTier`, `kept`, the tail of `remoteTier` and the body of `run` read the lane's state only through three literals (`here`, `there`, `policy`). No hop changes; no test changes. Done when: those five name none of `state`, `why`, `failures`, `notRun`, `remoteRuns`, `opened`, `options.`.
- **026-84, moved behind the seam.** `createRunPlacement`, the `RunHost` port, the local adapter; the five functions move as they are. Done when: `whenLost ===` in `lane.ts` is at most 1 (the wording of its state line); `test/scheduler/placement/placement.test.ts` has a named row per rule of decision 4 over two fake hosts, and each row fails when its rule is changed; the 44 real-lane test files pass unchanged, none edited or deleted.

**Slice 4: retry limits in one table.**

- **026-85.** The three limits are one value in placement, read through `HostRun.again`; the loops stay in the remote adapter, hop for hop. Done when: `LATE_RUNS` and the literal limits are gone from `lane.ts`; setting each limit to 0 fails a named existing test.

**Slice 5: one sizing formula (cut down 2026-12-01).**

- **026-86.** `admitRun` sizes a tier for the remote with the scheduler's own formula (`tier-width.ts`), where it repeats it today. It rides in slice 6's candidate. Done when: one definition of the formula in `src`; `test/runner-host/remote/admission.test.ts` unchanged.

What the slice was to be, and why it is not (one read-only planning pass over the code with slices 1 to 4 on it; nothing run):

- **One grant object.** The local grant (`TierPermits`) is given back inside the remote admission, after the compare, and taken again inside the lane's local run; the remote grant is held and released by the remote host. Placement cannot hold either without moving the give-back ahead of the compare, which changes when a tier holds permits. What can move without that is a rename of the class, which buys a name and edits two test files and a file allowlist. Not done.
- **One wait loop.** The local look is synchronous and answers at once when the pool has room (`test/scheduler/local-permits.test.ts` pins it); one loop for both would put an await before every local look. The remote loop's race with the daemon's exit and its give-back of a late grant have no local counterpart. Not done.
- **The card's named defect, the returning run's wait in status.** Writing the wait row is not enough: status attaches a pool wait only to a queued file with no run open, and a returning run's files read `running`. Under the lane's key the scheduler's own grant would also end the returning run's wait. The fix is a wait keyed by the run and new words in the status line of a running tier, which the human decides: proposed row 026-94.

**Slice 6: the pool router's member list is checked by the compiler (cut down 2026-12-01).**

- **026-87.** The pool router decides per member of a runner whether a call waits for the pool walk, from a hand-kept list of the eleven members that answer a promise (`ASYNC`, `pool-router.ts:140-152`). The list becomes an object the compiler checks against `RunnerAdapter`: a member that answers a promise and has no entry, or an entry that is no such member, does not compile. The `Proxy` stays. Done when: `ASYNC` is derived from an object that `satisfies` a record over the promise-answering members of `RunnerAdapter`; a negative type test shows a missing entry fails; `test/runner-host/remote/pool-router*.test.ts` pass unchanged.

What the slice was to be, and why it is not (read in the code with slices 1 to 4 on it):

- **No `Proxy`.** The proxy forwards every member of whatever runner it wraps, properties included, and reads each one live: from the local runner before the bind, from the bound pool's after it (D20.7). An explicit object would have to re-list the members of every runner type that passes through and turn each property into a getter, and it would change what spreading the runner or asking `in` gives. The four daemon wrappers above it already re-list members by hand and already disagree (`afterEachRun` leaves out `globalSetups`). The hazard that is real, a new async member missing from the list, is closed by the compiler check at no risk.
- **Composed `close` in place of the two overwrites.** The overwrite mutates the adapter the daemon already holds; a composed copy would lose the prototype and any getter. Not done.
- **The policy getter and `poolFull` as one `PoolBinding` value.** `whenLost` and `poolFull` are named in about 65 test files that build a lane; changing the option's shape edits them all for a rename. Not done.
- **`lane.ts` split in three.** Its functions are closures over one set of mutable state (the connection's state, the counters, the reason); a split needs that state passed around, which is not a move. It is 145 lines shorter after slice 3 and that is all.


Order: slices 1 and 2 share only `pool-router.ts` (different functions) and `status/remote-status.ts`; they run one after the other. Slices 3 to 6 each start from the one before.

Stopping points: after any slice the code is no worse than before it. Slice 3's first row alone is neutral (three named literals in one file); it is not landed without the second.

## Counts that must move

| Count | Now | After |
|---|---|---|
| "Not run" builder call sites under `remote/` | 12, and one by hand | 0 (026-80) |
| Places that hold a pattern reading the summary line | 3 files (`remote-status.ts`, `cli/remote-outage-text.ts`, `summary.ts`), 9 readers | 1 function, `summaryFacts` (026-81, 026-82); the lane note's pattern stays in the CLI |
| `whenLost ===` in `lane.ts` | 10 | 6, each the remote side's own (026-84) |
| Sites that run files here instead, in `lane.ts` | 3 | 0 (026-84) |
| Retry limits on the run path | 3 literals in 3 places | 1 table (026-85) |
| Tier sizing formulas | 2 | 1 (026-86) |
| Permit sleep loops; waits that write the wait row | 2; 1 of 3 | unchanged (slice 5 as cut down; proposed row 026-94) |
| The pool router's list of async members | hand-kept, 11 names, unchecked | checked by the compiler (026-87) |
| `new Proxy(` under `remote/`; `close` overwrites | 2; 2 | unchanged (slice 6 as cut down) |
| A table of outcome by policy at the placement's own interface | 0 | 1 (026-84) |
| Members the fallback decisions are handed | all 36 lane options and the lane's whole state | 10 ports (`PlacementPorts`: two sides, a route, a policy, a log, a coverage hand-on, three helpers, the target's name) |
| Lines changed in the leave-alone modules and in spec 029's files | | 0 |

## Proposed, separate, awaiting the human (`docs/board/proposed/`)

Each read in source code and not run.

- **026-88** planning reads the fallback policy once, when the lane is built (`lane.ts:1316`), where D20.8 says each use: a full pool's `whenFull` may not govern planning calls.
- **026-89** (K11) a run lost under `whenLost: "local"` asks the pool, and a full pool whose `whenFull` is not `local` then leaves its files not run.
- **026-90** (K12) a grant that went back three times counts as a loss and then also gets the one reconnect.
- **026-91** the remote machine's own permit wait is not in status: it logs only (`admission.ts:238`); showing it needs the gate's numbers in the remote's answer.
- **026-92** a refused remote's outage text can print the `since` of an older note (`cli/remote-outage-text.ts:136`).
- **026-93** the remote's facts as the writer knows them, stored beside the summary line (and a lane note's beside its text), so no reader takes them from text: it corrects four misreadings and so changes output (decision 5).
- **026-94** a run that came back from the remote and waits for CPU says so in status (the card's named defect; slice 5).
- **gh-339** (already proposed): the pointer above.

Noted, not filed (no effect on a user shown): the degraded disk is parsed from a note's text (`daemon-lane.ts:466`; its writer is `machine-share.ts`, spec 029's); `sameRemote` matches by suffix; `afterEachRun` re-lists runner members without `globalSetups` (`escaped.ts:458-470`); `withDaemonRemoteLane` has no production caller (row 026-q2 covers it).

## Process

Product code in `src/`. Workers: Neon, high effort, one per row. Reviewer per candidate: Sol, high effort, pinned to the candidate's SHA, told to check the counts above, that no existing real-lane test changed, and the hop order where a row says none moves. Benchmark per candidate (`docs/process.md` step 6c): `@scheduler` and the remote cells, the release the candidate starts from against the candidate, on boat.dev. A second failing review on one slice ends that slice; the orchestrator is told what remains.

Lessons applied from card 5 (`specifications/011-core/research/runner-wake.md`, "Row 011-461 dropped"): no row needs a new shape in a module the card leaves alone; no row prunes an existing test; a row that says no hop moves keeps the awaits one for one; the cost in lines is stated before the work.
