# Architecture review, 2026-11-30: the seven Strong cards

Third architecture review (task 8e9f68fe), after 2026-11-04 (task 4fac6c7f) and 2026-11-12 (task af6c0b3f). Read at `0a6ea3b7bc` (0.1.677). Six read-only explorers, one per area, read the code and the review files; nothing was run. This file is the evidence the cards' design briefs start from. It is not a design: each card gets its own design file before any row is dispatched.

The human, 2026-11-30 (task 8e9f68fe): "manage / orchestrate implementing all Strong cards ... Workers should use Neon on High effort. Coordinators should be Fable / Opus. Pick the right order and land things on my behalf until all Strong cases are improved."

Terms: module, interface, depth, seam, adapter, leverage, locality as in the `codebase-design` skill; domain terms as in `GLOSSARY.md`.

## How the numbers were counted

- Commit counts: `git log` by commit date. "Fixes" are subjects that start with `fix`.
- Review counts: findings (`B1`, `S1` ...) in review files added since 2026-11-15 that cite the files. One reader per count. Where a count is per file and not per finding it is an upper bound.
- Checked a second time by hand: the lane's size and options, the gate collector's options, the pending maps and guard copies, the delivery lists, the three readers that omit Jest, the weekly commit counts.
- Not run: the Jest lane mismatch (card 10) is read from the source.
- Each coordinator recounts at its own base before it designs (the human, 2026-10-24: measure first).

## What held from 2026-11-12

Ten of that review's fourteen cards were built. Held: scheduler step (`step.ts`, 1 commit since 2026-11-18), admission (0), progress record (0), the wait engine (its 10 fixes landed inside `src/cli/wait/`), store decision and keep, keying as the daemon would (`status --at` reuses it), the CI part reuse rule, runner traits inside the scheduler. Partly: request intake (6 of 10 request methods use it), tier plan (its live asks write; review 0.1.584 B2). The built modules went quiet; the fixes moved to code written since.

## Pattern

353 of 1,445 source files have exactly one importer, in their own folder (`src/cli` 37%). One command has 38 `src/cli/status-at-*.ts` files (6,612 lines). `lane.ts` has 1,460 lines after three `lane-*.ts` files were split off it. The styleguide's 300-line signal is met by cutting a module into files, which keeps its interface as wide as before. A card's rows are done when the interface is smaller, not when the files are shorter.

## The cards

Order and lanes are at the end. Each card states the friction, the counted evidence, the before and after as modules, what must not change, and the modules to leave alone.

### Card 2. A closed set of reasons for "not run" (in-process)

- Files: writers `src/core/runner-host/remote/lane.ts:478-484, 995-1007, 1063-1092`, `remote/pool-router.ts:571-581`; readers `src/core/scheduler/outage-recovery.ts:31` (`isRemoteOutageReason`, a regex over the failure text), `remote/summary.ts:217` (`isLeaseWaitReason`, a substring), `src/cli/remote-outage-text.ts:394-450` (4 patterns, used by 10 CLI files).
- Friction: the scheduler and the CLI recognise an outage or a lease wait by matching sentences the lane writes. A full pool under `whenFull: "wait"` is worded `remote <target> unreachable: <pool full text>; not run here` (`lane.ts:1078`), so the outage regex matches it.
- Evidence: 5 blockers (026 reviews 0.1.637 B1 and B3, 0.1.674 B1 and B2, 0.1.676 B3); 11 places write the text; 3 modules parse it; 6 places build their own "not run" report (`lane.ts:291,995`, `admission.ts:315`, `pool-router.ts:572`, `container/runner.ts:431`, `container-guard.ts:220`); 12 commits, 7 fixes, all in the week of 2026-11-23.
- Before: lane writes failure text; `outage-recovery`, `summary`, `remote-outage-text` each parse it.
- After: the run report carries the reason as one value from a closed set; the scheduler and the CLI read the value; every text is rendered from it.
- Must not change: the text users and agents read, except where the text was wrong because of the mix-up the card names.
- First slice of card 1; does not depend on card 1's design.

### Card 5. Runner wake as one module (in-process)

- Files: `src/core/scheduler/scheduler.ts:497-505, 538-548, 607-621, 645-650, 712-979, 1153-1165, 1299-1317, 1347-1350, 1636-1640`; `scheduler/runner-gate.ts`, `runner-work.ts`, `deferred-keying.ts`, `wake-hint.ts`, `owed-at-start.ts`, `remote-unbound.ts`.
- Friction: whether a request, an edit, a start or a Stop must first open a deferred or dormant runner, and what work is owed meanwhile, is decided method by method in `scheduler.ts` (`#afterWake`, `#wakeKeying`, `#notTaken`, `#leaseOwed`, lines 849-953), beside the request intake. `refreshObserved`, `requestImports` and `requeueUnknown` skip the intake. `#wakeKeying` calls `#pump` itself (`:880`), which row 011-322 ruled out for request methods.
- Evidence: 14 of the 33 commits to `scheduler.ts` since 2026-11-18 are runner wake (spec 026 deferred keying, dormant remote, lease wait); 74 references to the wake state in `scheduler.ts`; the state is in 4 scheduler fields plus `RunnerGate` and `RunnerWork`; `scheduler.ts` and its wake helpers took 26 commits, 16 fixes, in the week of 2026-11-23; no table test at its own interface.
- Before: `TierScheduler` holds the request methods and the wake state and calls `RunnerGate`, `RunnerWork` and `RequestIntake`.
- After: the request methods ask one runner wake module, which owns the state and calls `RunnerGate` and `RunnerWork`; then they call the request intake, all ten of them.
- Glossary: "runner wake" is not a term yet.
- Leave alone: `step.ts`, `admission.ts`, the core of `request-intake.ts`, `refined.ts`, `wakes.ts`, `clock.ts`, `calendar-steps.ts`, `decide-yields.ts`, `tier-plan.ts`.

### Card 1. Run placement on the scheduler's side (ports and adapters; card 10 of 2026-11-12, grown)

- Files: `src/core/runner-host/remote/lane.ts:916-1223, 1379-1407`, `remote/admission.ts:255-280`, `remote/pool-router.ts:251-297`, `remote/daemon-lane.ts:250-347, 547-557, 575-697`, `src/core/scheduler/local-permits.ts`, `scheduler/tiers.ts:300-361`, `scheduler/record-tier.ts`.
- Friction: the remote lane is a runner adapter. A tier the scheduler admitted is admitted again and resized (`admitRun`, `tierWidth`), retried by four rules (proof retry `lane.ts:695`, `LATE_RUNS` `:304`, `reconnectOnce` `:1148`, the backoff), sent back to run locally (`whenLost` compared 11 times), and its permits are taken again (`TierPermits.back`), all inside `run()`, where the scheduler sees only the report. Permits are waited for in three loops (`pool-wait.ts`, `TierPermits.back`, the remote admission); only the first writes the wait row that status reads. A call passes up to four runner proxies (`pool-router`'s `Proxy` with a hand-kept list of runner members, the ran-here `Proxy`, two overwrites of `close`).
- Evidence: `lane.ts` 310 lines on 2026-11-12, 1,460 now; `RemoteLaneOptions` 14 members then, 35 now; `daemon-lane.ts` 103 to 775; 12 review findings cite `lane.ts` (11 blockers), 5 more its `lane-*.ts` files, 7 `daemon-lane.ts`; 54 commits, 30 fixes, in the week of 2026-11-23; about 16 modules between the scheduler's decision and the machine.
- Before: scheduler, `executeTier`, composite runner, pool-router proxy, remote lane (route, admit, retry, fallback, proof), remote host; the lane calls back into `TierPermits` and `TierCapacity`.
- After: one run placement module on the scheduler's side places each background run and holds its grant from start to end (route, remote grant, fallback, retry); local host and remote host are two plain adapters at one seam; proof stays its own module, called by placement; the pool router keeps the pool walk and the slots and hands placement a binding as a value.
- Leave alone: `capacity/pool.ts` (`PermitPool`), `proxy.ts` `startHostProxy` with `host.ts` `serveRunnerHost`, `provider.ts` with `providers/*`, `admission.ts` `createHostAdmission` (the remote side), `blob-cache.ts`, `lane-proof.ts`, `tree-host.ts`, `machine-share.ts`.
- Largest card. Spec 026 owns this code; its design goes last in its lane, after cards 2 and 5 have landed.

### Card 10. One runner-kind table (in-process)

- Files: `src/core/runner-host/runners.ts:28-120` (switch), `runner-host/proxy.ts:364-384` (switch), `runner-host/process-host.ts:45,85,121`, `src/core/daemon/{jest,pytest,node-test}-runners.ts` (161, 161 and 206 lines), `daemon/daemon.ts:1968-1970`, `scheduler/runner-gate.ts:34-46`, `remote/dormant.ts:55-58`, `remote/daemon-lane.ts:353-357`, and three readers of the policy: `src/core/status/standing.ts:423-427` (`runnerLaneOf`), `scheduler/slow.ts:56-60` (`runnerOf`), `src/cli/status-wait-focus.ts:90`.
- Friction: which runner owns a project, and how that kind is built, is answered in about 11 places by name. The three policy readers name node:test and pytest and fall back to Vitest, so a Jest project reads as Vitest's lane in status and gets no "runs whole files only" reason. Read in the source, not run: the first row reproduces it.
- Evidence: runner-name literals in 57 `src/core` files and 10 `src/cli` files; `jest-runners.ts` is a near copy of `pytest-runners.ts` (102 differing lines of 322); Jest's commits touched 28 files outside `src/runners/jest/`; 39 commits, 19 fixes, in the week of 2026-11-23.
- Before: each caller holds its own switch or name map.
- After: one table states each kind's adapter factory, traits factory, policy key and lane name; the daemon, the runner host, the proxy, the runner gate, the remote and the status readers ask it.
- Must not change: a test file's key (runner traits are never part of it), and `test/runners/boundaries.test.ts` (no runner folder imports another).
- Board row 011-240 (one process pool for runners that start a process per file; open since 2026-10-26; Jest added a third copy in `src/runners/jest/run/run.ts:166-304`; the kill grace is defined 3 times) rides with this card.
- Leave alone: `src/core/types/runner-traits.ts` (`declareTraits`), `src/runners/js-graph/`, `src/runners/observe/`, `src/runners/process/group.ts`, `test/kit/`.

### Card 6. One request table for the daemon's bridge (ports and adapters; open since 2026-11-04)

- Files: `src/core/types/daemon.ts`, `daemon/protocol.ts`, `daemon/handlers.ts`, `daemon/front-desk.ts:24-270`, `daemon/desk-messages.ts`, `daemon/desk.ts:300-420`, `daemon/daemon.ts:1485-1717`. The board holds the proposed row `request-bridge` (`docs/board/active/011-core.md`, under "Request intake"); decision 1 of `request-intake.md` was "bridge later".
- Friction: a request type is restated in 7 to 9 files with hand-copied answer handling and guards.
- Evidence: 9 pending maps in `front-desk.ts` (6 on 2026-11-12); the resolve/reject post written 7 times in `desk.ts`, one drifted (`String(error)` at `:328` against `.message`); `this.#loop === null || this.#phase === "stopping"` written 10 times in `daemon.ts` (9 before); 60 `case` arms across `desk.ts`, `front-desk.ts` and `handlers.ts`; the two newest request types (commit-wake 27d59ba3f1, remote-sleep ebb62b8c53) touched 7 bridge files each. No blocker cites it: the cost is editing, and review 021 0.1.450 B1 and B2 earlier.
- Before: CLI, protocol, handlers, front desk (9 maps), desk messages, desk (7 shapes), daemon request methods (10 guards), scheduler.
- After: a request type is one entry in one table on each side of the socket; the answer handling and the stopping guard are written once; the two transports (in-thread, in-worker) stay the seam's two adapters.

### Card 3. Commit side: one reader, two adapters (ports and adapters; new)

- Files: `src/cli/status-at-commit.ts:49-120`, `status-at-commit-rows.ts:64-192`, `status-at-report.ts:49-180` (`SideState`, `stateOf`), `proof-side.ts:115-238`, `proof-green.ts:116-307`, `proof-green-rows.ts:27-66`, `proof-green-run.ts:137-169`, `src/core/commit/at-keys-side.ts:108-120`; the "needs a path git does not hold" rule in `src/cli/status-at-run-select.ts:154-172` and `src/core/daemon/commit-start.ts:86-103`.
- Friction: each test file's commit side comes from a temporary checkout or from the commit daemon, and both commands read both. The rules are applied again in each CLI reader, in two vocabularies (`SideState`, `SideFile`): a changed checkout is not comparable; a file that needs a path git does not hold is refused; a folder-reading file takes only the commit worktree's own result; a missing key is not determined; an unlisted file gets a reason. `status --at` also works out the current side with its own `stateOf` over raw result records, apart from core standing, and polls daemons outside the wait engine (`status-at-commit-ask.ts:186-192`, `status-at-start.ts:81`, `proof-green.ts:258`).
- Evidence: 29 of 31 first-round reviews of spec 023 failed; three blockers were one copy behind the others (0.1.597 B1, 0.1.612 B1, 0.1.675 B1); 8 commits edited both readers; `changedText` is mapped in 6 CLI places; `proof.ts` imports 11 `status-at-*` files; 135 commits, 81 fixes, in the two weeks from 2026-11-16; `test/commit/held.test.ts` and `test/daemon/at-asks-running-unknown.test.ts` import `src/cli`.
- Before: `status-at` and `proof` each call their own checkout reader and daemon reader, each with its own rules.
- After: one core commit side module answers each test file's commit side with the rules once and one set of states; its seam has the two adapters proof's `OpenSide` already has (`withSide` for the checkout, `withGreenDaemon` for the daemon); each command maps the states to its own words. The commit daemon client (`status-at-daemons.ts`, `status-at-commit-ask.ts`, `status-at-start.ts`) moves out of the `status-at` CLI files with it, and its waits go through the wait engine.
- Not a third copy: keying at a commit already reuses `openDaemonKeying` (`at-keys-walk.ts` `withKeyer`, `gate/stored.ts` `openKeyer`).
- Glossary gaps: commit side, current side, commit worktree, commit daemon, temporary checkout, commit ask, not comparable.
- Leave alone: `src/core/proof/*`, `src/core/commit/at-keys-verify.ts`, `held.ts`, `at-keys-ci-proof.ts`, `at-keys-walk.ts`, `src/core/checkout/*`, `src/core/daemon/at-asks.ts`.

### Card 4. Gate session in the core (local-substitutable; open since 2026-11-12, grown)

- Files: `src/cli/code-gate.ts:173-264`, `src/cli/code-gate-files.ts:183-236`, `src/cli/code-gate-stored.ts:70-219`, `src/cli/code-gate-durations.ts:38-66`, `src/core/code/gate/collect.ts:53-179, 235-325`, `src/core/code/gate/stored.ts:124-200`.
- Friction: two CLI drivers (`squeal code --base`, and `runGateFiles` for `status --at --run` and proof) each assemble a gate run by hand: base commit, base policy, scope, stored durations, about 20 collector options, `collectWithStores`, keep, close. The order the pieces must run in is written only in comments.
- Evidence: `CollectOptions` has 26 members, 14 of them functions (14 members on 2026-11-12); 8 ordering rules in comments in 7 files (4 before): stores before the selection print (`collect.ts:287`, review 0.1.432 B2), fit before the print (`:295`, 0.1.483 B1), `stored()` calls `keeper.expect` before `ran()` (`collect.ts:199`, `stored.ts:181`), `selected` before `estimated` (`code-gate-prerun.ts:131-139`), `prepare` after the print (`steps.ts:56`), keep after the report (`code-gate.ts:142,250`), adapters open before the stores key (`code-gate-stored.ts:99-107`), `process.env` swapped before every step (`code-gate-files.ts:179`); 3 core tests import the CLI (1 before); at least 5 first-round blockers since 2026-11-15 (023 wave-1 B2, wave-11 B1, wave-13 B2, 0.1.598 B1, 026 0.1.625 B1); the main store is opened 3 times per run.
- Before: both drivers call `loadBasePolicy`, `resolveScope`, `storedDurations`, then `collectWithStores` with 20 or more callbacks.
- After: both drivers call one core gate session that owns both policies, the store reads, parts and stores, the collector and the keeper, and reports through one ordered progress stream.
- Leave alone: the keep cluster behind `Keeper` (it takes its store decisions from `run-evidence`), `ci/reuse.ts` `FileReuse`, `scheduler/daemon-keying.ts`, `ci/parts.ts`, `gate/evaluate.ts`, `gate/report.ts`.
- Cold now (5 commits in the week of 2026-11-23); it shares `code-gate-files.ts` with card 3, so it follows card 3 in one lane.

## Order and lanes

Three coordinators, one lane each, cards in sequence inside a lane:

| Lane | Cards, in order | Spec | Why this order |
|---|---|---|---|
| A, scheduler and remote | 2, then 5, then 1 | 026, 011 | 2 is small and removes a cause of blockers; 5 gives the scheduler side one place for wake before placement moves there; 1 is the largest and builds on both |
| B, runners and the daemon's bridge | 10 (with row 011-240), then 6 | 011, 028 | 10 is cheap and fixes a defect users see; 6 is editing cost only |
| C, commands over commits and the gate | 3, then 4 | 023, 020 | 3 has the largest past cost; 4 shares `code-gate-files.ts` with it |

Files two lanes share: `remote/daemon-lane.ts` and `remote/dormant.ts` (cards 10 and 1), `scheduler/runner-gate.ts` (cards 10 and 5), `daemon/daemon.ts` (cards 10 and 6, same lane). Lane B's card 10 edits those name maps first; lane A reads them after.

## Outcome, 2026-12-01

All seven cards are landed and released (0.1.681 to 0.1.704), built by three lane coordinators between 2026-11-30 17:57Z and 2026-12-01 03:22Z. Workers ran on Neon at high effort; no worker failed a row twice. Seventeen candidates were reviewed: eleven failed their first review, each on a moment that moved where no test held it; sixteen passed after at most one repair, one (card 4, 0.1.696) after two. Each card's design, with what it left out and why, is in the file named below. Counts are recounted on main at `181fcce74a` unless marked as the coordinator's.

| Card | Released in | Design | Before to after | Not reached |
|---|---|---|---|---|
| 10 runner kinds, with row 011-240 | 0.1.683 | `research/runner-kinds.md` | readers answering Vitest for a Jest project 3 to 0; kind switches in `runners.ts` and `proxy.ts` 2 to 0; `daemon/*-runners.ts` 528 to 293 lines; kill grace defined 3 times to once | six lists still leave Jest out (proposed 011-452) |
| 2 not-run reasons | 0.1.689 | 026 `research/not-run-reasons.md` | predicates over a reason sentence in the scheduler 2 to 0; `reasonOutage` calls in the CLI 10 to 0; one module `src/core/not-run.ts` | the pool-full wording was intended behaviour, not a defect (proposed 026-77); the reason is not in `status --json` (026-75) |
| 6 request table | 0.1.690 | `research/request-bridge.md` | stopping guard copies in request methods 10 to 1; pending maps 9 to 1; case arms in three bridge files 60 to 11 | three bridge edges kept as they were (proposed 011-458) |
| 3 commit side | 0.1.693 | 023 `research/commit-side.md` | CLI readers applying the five rules 4 to 0; `status-at` files proof imports 11 to 4; polling loops with their own sleep 4 to 0 | `status --at` keeps its own rule for the current side (proposed 023-104) |
| 5 runner wake | 0.1.697 | `research/runner-wake.md` | `scheduler.ts` 2,174 to 1,902 lines; private wake methods there 4 to 0; rules as one table read by one pure function; all ten request methods through the intake | the wake still starts work itself (row 011-461 dropped, proposed 011-468); the new module is 1,392 lines, so the total did not shrink |
| 4 gate session | 0.1.700 | 020 `research/gate-session.md` | collector options 26 to 17; ordering rules held only by a comment 8 to 0; drivers that assemble a gate run 2 to 0; core gate tests importing the CLI 3 to 0 | the main store is still opened 3 times per run (row 020-74 proposed with options: one open changes a run that starts while a daemon locks the store) |
| 1 run placement | 0.1.704 | 026 `research/run-placement.md` | the four decisions about a tier the remote cannot take, loses, refuses or keeps moved into `src/core/scheduler/placement/` (250 lines, table test); fallback-policy comparisons in `lane.ts` 11 to 6; retry limits 3 literals to 1 table | partly built. `lane.ts` 1,460 to 1,364 lines; its options 35 to 36; the lane is still a runner adapter; one grant and one permit wait not done (moving the grant changes when a tier holds permits); the proxies stay; a run back from the remote that waits for CPU read as running (fixed after the card by row 026-94, 0.1.706); the remote facts as a value changes output in four cases (proposed 026-93) |

Three changes to what a user reads, each inside its card: a Jest project reads as Jest in status (card 10); one `Remote:` line of a merged report no longer runs a refusal reason into the next sentence (card 2); a failed `squeal run --all` reads one text on both daemon transports (card 6).

The pattern did not move: 369 of 1,503 source files have exactly one importer in their own folder (353 of 1,445 before), 37% of `src/cli` as before. `Daemon.#run` is 575 lines (559). The cards moved decisions to one place each; they did not reduce the number of files.

One measurement was checked beside the work: the hook after each batch of tool calls read 22% slower in one benchmark cell between 0.1.683 and 0.1.689. A four-version run did not confirm it and no landing stands out (`research/hook-after-batch-2026-11-30.md`).

The human, 2026-12-01, on the rest of card 1: "Fix the CPU-wait line only". The restructuring of card 1 stops where it is, and its other leftovers stay proposed rows. Row 026-94 is released in 0.1.706 (`e59c19ab6d`; design 026 `research/returning-run-wait.md`; reproduced first by `test/scheduler/returning-run-wait.test.ts` on 0.1.704): a running tier that came back from the remote and waits for local CPU gains the clause `; back from the remote, waiting for CPU since <time>: <the queued line's reason>; the daemon asks again every 2 s`, and in `status --json` such a file gains the `pool` field a queued file has.

For the next review: card 1 is the one to re-read first. The six others are candidates for the "did it hold" check.

## Not in scope here

Worth exploring: one list of told facts (delivery), runner-set assembly out of `Daemon.#run`, one SQLite opener, the verdict beside standing, the proof procedure as one module, one sequence per hook moment. Speculative or cold: the busy-store retry rule, an import's outcome recorded once, one start check for a queued file, the run estimate, a fake runner adapter builder. Each stays a candidate for a later review.
