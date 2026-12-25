# Execution contract and runner facts

Status: **approved by the human, 2026-12-25**; what binds is [D17](../spec.md#d17-runner-contract-and-declared-facts-2026-12-25) (written by `1d14fa2f`, owned since the same day by coordinator `c15c0ec0`, which corrected contract rules 3 and 6 and one fact's name). An independent reader checked every rule and cell: [runner-contract-challenge.md](runner-contract-challenge.md). Row 032-720.

Read at `afa251cac3` (the candidate of 0.2.0-beta.100, not published on that day); `main` was 488 files behind it. Findings are `read in source code` unless tagged. Paths starting `E/` are under `rust/crates/squeal-engine/src/assembly/`.

## The problem

The Rust engine asks "which runner, which host is this?" at 111 lines outside `E/host/` ([inventory](runner-branches.md)). Half of them (54) only want a property, such as "can this run be told why it was cut?", and work it out from the type. The answer is written nowhere, so:

- **A new runner or host has no checklist.** The compiler points at exhaustive matches. It says nothing about `matches!(h, Host::Js(_))`, which quietly answers "no".
- **The same list is written by hand in several places.** `E/remote/wake.rs:27` and `squeal-cli/src/status_wait/wake.rs:156` both hold `["nodeTest", "pytest"]`, without Jest. Today that is harmless, because Jest's test files match by extension.
- **Some rules hold by coincidence.** See the slot rule below.

TypeScript has the boundary already: `RunnerTraits` with every default and clamp in one function (011 C14), and `RunnerDescription` with one registry (016 D5).

**What this does not do.** It makes no runner faster. The first comparison of other runners (@7127, beta.98 against stable 0.1.812, 100 files, one run, 2026-12-25; `verified by experiment`) shows a large gap in the first full pass: pytest 36.0 s against 5.3, Jest 22.0 against 6.9, node:test in Docker 201.9 against 11.4. Vitest is faster than stable (8.2 against 13.9). That gap needs its own measurements and fixes (row 032-723).

## Three kinds of question

| Kind | Test | Where the answer lives |
| --- | --- | --- |
| **Fact** | The answer is known before anything runs and never changes for that runner or place. | One table entry |
| **Operation** | The code makes the host do something, or reads something the host produced. | A method on `Host` or `Run`; each form implements it its own way |
| **Exception** | One case with its own reason, which no second runner or place shares. | A named function with the reason beside it. It stays |

A fact is named after the **question**, not after the set of types that answer yes today. `confirm.rs` shows why. Line 21 asks for local JS, line 43 for any JS configuration, line 56 for routed JS only. One shared "is JS" fact would change two of the three.

## Runner and place are separate

pytest can run here, in a container or on another machine. So there are two tables, and neither is a product of both.

**Runner facts**, by `squeal_policy::Kind`:

| Fact | Vitest | node:test | Jest | pytest | Asked at |
| --- | --- | --- | --- | --- | --- |
| `id`, `key`, `name` | exist in `squeal-policy/src/runners.rs` | | | | `config.rs` 70, `gap.rs` 85 |
| `native` (no Node host) | no | no | no | yes | `config.rs` 79 |
| `own_node` (a project can pin its Node) | no | yes | no | no | `config.rs` 196, `gap.rs` 303 |
| `slot` (files in one backlog slot) | none | 1 | `batchSize`, 5 | `batchSize`, 5 | `host/mod.rs`, `Spec::lane` |
| `separate_pass` (a second session may run beside the first) | yes | no | no | no | `drive.rs` 194, `run/launch.rs` 75, 98 |
| `startup_reads` | if `observe` | never | if `observe` | always | `run/claims.rs` 64 to 66 |
| `missing_imports_block_reuse` (a file listed without its imports takes no result from another worktree) | no | yes | no | not asked | `complete.rs` 69 |
| `dormant_listing` | yes | yes | no | no | `remote/dormant/mod.rs` 150 |
| `wake_globs` (the project's `include` wakes a sleeping machine) | no | yes | no | yes | `remote/wake.rs` 27 |
| `closure_names_imports` (602) | yes | yes | no | no | the data, `learn.rs`, `walked` |
| `takes_stored_results` | yes | yes | yes | no, until row 736 | `complete.rs` 65 |

**Place facts**, by the form a host has:

| Fact | JS here | JS routed | pytest here | pytest routed | Container | Process |
| --- | --- | --- | --- | --- | --- | --- |
| `cancel` | any cause, with a receipt | stop only; delivery known later (`handoff`) | stop only | stop only; `handoff` | stop only | stop only |
| `producer_proof` | session | lane | per run | lane | per run | none |
| `loss_owner` | engine | lane | engine | lane | engine | engine |
| `keeps_walks`, `partial_listing` | yes | yes | no | no | no | no |
| `exclusive` (nothing beside it) | no | no | no | no | yes | no |
| `needs_node` (the worktree's Node) | yes | yes | no | no | no | no |
| `confirms_refresh` | yes | no | no | no | no | no |
| `evidence` | local | remote, per file | local | remote, per file | local | local |
| `starts_with_machine` (a failed part waits for the next listing while a machine is bound) | yes | yes | no | no | no | no |
| `takes_stored_results` | yes | no | no, until row 736 | no | no, until row 736 | no |

The other six place facts answer one or two lines each and are in the inventory: `routable`, `joins_discovery`, `compares_routed`, `first_look`, `records_empty_crash`, `host_logs`. The inventory's `tentative_keys` is the question `takes_stored_results`. The tables stand in `E/host/facts.rs` and `E/host/facts/place.rs` (row 032-725); if this page and the code differ, the code is right.

`missing_imports_block_reuse` was first named `imports_can_be_missing`. The reader rightly called that wrong for Jest and pytest, which never supply imports. The code asks something else, and only of local JS (`complete.rs` 62 to 74), so the values stand and the name changed.

A place can override a runner fact. `startup_reads` is "always" in a container and "never" for a command, and a command has a `slot` of one file. A container also answers no for `own_node` and `dormant_listing`, and `missing_imports_block_reuse` is not asked of it, because `complete.rs` 65 turns it away first. These answers are written once, in the place table and in `At`, which joins one runner and one place. (The first draft knew only `startup_reads`; corrected by row 032-725.)

`Spec` is what the configuration asks for and `Host` is what runs now: a JS spec can be running here or routed. A fact is asked of the one today's line asks, and changing that is a behaviour change.

`Process` is not reachable by users: only tests fill `Registration.processes`. It keeps its form and gets no `Kind`.

## The contract

Each rule holds today by reading the source. Rows 032-721 and 032-722 prove or disprove it per place.

1. **An interrupted file never counts as a pass**, whatever cut it.
2. **Delivery is stated, never assumed.** A cut ends as delivered, not delivered or unsupported. A routed stop flag is not delivery.
3. **A stop-only host is never sent another cause than `Stop`.** `Run::cancel` answers `Unsupported` for any other cause, and `Flight::request` passes that error up. Outside tests, only the scheduler's own cuts (`quiet.rs`, `yield_tier`) carry another cause. Two different things keep them away from a stop-only host:
   - **Native hosts here** (pytest, container, process) have a slot, and the scheduler never preempts work with a slot (`squeal-scheduler/src/runs.rs`, `preempt`). So here `cancel = stop only` requires `slot`. A container takes node:test, Jest and pytest, never Vitest, so each of them has one.
   - **Routed Vitest has no slot and is preempted.** `yield_tier` turns the cause into `Stop` when the run is routed (`quiet.rs` 222). Without that line the cut returns an error in place of a stop. Slice S4 must keep it: the place decides the cause, the scheduler does not.

   The first draft said that every stop-only runner has a slot. That is wrong for routed Vitest. No test found so far cuts a native host with another cause; row 032-722 looks for one that covers the routed conversion.
4. **Every completed file names where it ran**, also after a fallback.
5. **Losing a host costs only its own runs**, if the engine owns the loss. If the lane owns it, the lane recovers and the engine does not contain it.
6. **A shutdown that ends within its deadline leaves nothing**: no process, container, lease or permit. Past the deadline it returns an error and a background thread finishes the cleanup (`host/worker/retirement.rs`, `drain_workers`). One path breaks this today: the listing for a sleeping remote only prints "dormant listing: shutdown deadline", and shutdown can still answer that all is well (`remote/dormant/mod.rs`, `drain`; row 032-729).

Not unified, on purpose: container consent, the per-run install proof of pytest and containers, remote runs taking no local permit, and the three ways to cancel. The contract says what each must report, not how it works.

## Compatibility rule for the enum

1. `Kind` stays the one runner identity: closed, four variants. No registry, no loading, no trait objects.
2. `HostRunner` stays the wire's type and does not change (D3). The engine converts in one total function. Today it converts by string in places (`host/routed.rs`: find by `id() == as_str()`, then `unwrap`).
3. Ids, configuration keys and names stay byte for byte the same. Facts are never stored, sent, or part of a key. `KEY_FORMAT_VERSION` and adapter versions do not move.
4. The table functions match every variant, with no `_` arm. A fifth variant does not compile until every fact is stated.
5. A branch is replaced only in a commit that also tests the old answer for every form it can meet.

Rejected: a trait per runner now. Half the lines want data, and a trait would hide which facts differ. Look at it again after S5, if the operations still repeat.

## Migration

Each slice keeps behaviour, reverts alone, and moves no key, schema or protocol. `check.mjs` counts the lines left. Fixes found on the way are separate commits.

| Slice | Change | Lines | Files | Starts after |
| --- | --- | --- | --- | --- |
| S1 | Both tables and the conversion. A test compares them with today's branches. No caller changes. | 0 | new `E/host/facts.rs`, one line in `E/host/mod.rs` | the freeze |
| S2 | Runner facts replace branches | 17 | `config`, `complete`, `gap`, `run/claims`, `run/launch`, `remote/{discover,wake,dormant/mod}` | S1, 613, 621, 676 |
| S3 | Place facts, unprotected files | 30 | `complete`, `config`, `first_look`, `gap`, `learn`, `plan`, `run`, `run/*`, `scan*`, `remote/*` | S2, 649, 655, 663, 657, 682 |
| S4 | One cancel outcome: delivered, not delivered, unsupported. The routed conversion to `Stop` moves with it (rule 3) | 3 | `host/mod`, `run/{flight,poll}`, `quiet` | S3; `quiet` released |
| S5 | Other operations become methods on `Host` and `Run`. The 9 lines that build a host stay, in one place | 28 | `run/*`, `scan`, `edit`, `plan`, `rest` | S4 |
| S6 | Facts in the hook path: `confirm`, `drive`, `standing` | 7 | those three | S3; its own `@hooks` pair |

S6 goes alone because it can change hook time. `confirms_refresh` is "no" for anything but local JS, so one pytest project may switch that shortcut off for the whole worktree (`inferred`; row 032-723 measures it).

**Every slice:** the contract tests are unchanged and pass, an independent review passes, and `@quick` on boat.dev shows no correctness failure: the same command once with `--rust <base>` and once with `--rust <head>`, because `boat-run.sh` takes Rust on one side only (found by @3118.14). A slice that leaves the release binary unchanged needs only the head. S6 runs `@hooks`.

**Lines that no test of S1 reaches.** The [review of S1](../reviews/runner-contract-725.md) changed each of the first ten alone, and the tests stayed green. The slice that replaces one adds, in the same commit, a test of its old answer:

| Slice | Lines (at `5873533de8`) |
| --- | --- |
| S2 | `run/launch.rs` 88 (`separate_pass`) |
| S3 | `scan/cache.rs` 47 (`keeps_walks`), `scan.rs` 168 (`partial_listing`), `run/poll.rs` 74 (`loss_owner`), `run/poll.rs` 164 and `complete.rs` 323 (`producer_proof`), `run.rs` 50 and `learn.rs` 188 (`evidence`) |
| S6 | `drive.rs` 220 (`exclusive`), `standing.rs` 26 (`evidence`); not changed there: `drive.rs` 199, `standing.rs` 33 |

`quiet.rs` 276 (S4) has the contract tests of row 032-722.

**Stop and revert** when a slice changes a verdict, key, provenance or message, or needs a wire or schema change.

**The end state:** no fact line outside `E/host/`. A new JS runner is a `Kind`, its column in the runner table and a kit pack; a native one also needs a host module. The other crates are not counted here (row 032-724).

## The freeze

Protected until the hook checkpoint: `squeal-hooks`; the daemon's hook, readiness and delivery paths; `E/{confirm,standing,status,drive,rest,quiet}.rs`; `squeal-store`; `squeal-scheduler`; `squeal-wire`; Cargo profiles and dependencies; the existing benchmark cells.

The checkpoint is **the first published beta that holds rows 634, 640, 625 and 669 part B**. It has no SHA yet (@6524, 2026-12-25), and @6524 sends it when it is published. The slices wait longer: `E/` is taken until the beta with rows 602 and 734 (see the next section). `c55d308df2` is not it. Rows 613, 621 and 682 move the host files most, so the inventory is run again after them.

## What @6524's repairs change in this plan

Read on 2026-12-25 at `cez/60735288-runners-734` (`0acb934f96`, rows 602 and 734), `cez/60735288-checkpoint-735` (`7df5f4016c`) and `cez/60735288-625-on-690` (`771b5e3d74`). Not built or run here.

- **The inventory still holds.** `check.mjs` finds all 366 classified lines on each of the three, none new and none gone. The six slices keep their shape.
- **The base moves.** The repairs change `complete`, `drive`, `earlier`, `edit`, `groups`, `learn`, `plan`, `quiet`, `status`, `writer`, `run/poll`, `scan*` and `host/{attempt,graph,python,worker}`, and about 20 more rows wait behind them. S1 starts on the published beta that holds 602 and 734, not on the hook checkpoint, which comes before it (the human, 2026-12-25: prepare, change no code until then).
- **What the slices take in:**

| Repair | Where it sits | In the plan |
| --- | --- | --- |
| A clean run is saved without a new listing (602) | `learn.rs`, `walked`: only for a walk with `imports` | A runner fact, "its closure names its imports". Jest and pytest have none, so the repair does not reach them. Confirmed for Jest by @6524.35: 4 listings for 8 batches of 40 files, with and without it. The engine keeps no walks for Jest, so accepting a walk without imports is not enough (row 032-738). `check.mjs` cannot see it: the line asks the data, not the runner |
| The place of an ended slot goes to the next file at once (602) | `quiet.rs`, `run/poll.rs`, the scheduler | Shared already, through `slot`. Nothing to do |
| Ten or more changed sources are catch-up, not an edit (734) | `earlier.rs`, `edit.rs`, `plan.rs` | Shared already. Nothing to do |
| A listing without a change is answered again without Python (734) | `host/python.rs`; the container, the process host and routed pytest pass no count | An operation of the host, S5: "list again, nothing changed". The container could use it too, unproven |

- **One shared condition leaves pytest and every container out:** `complete.rs` 65 looks for results of other worktrees only for `Host::Js`. It is the cause of row 032-736 ([pytest-jest-causes.md](pytest-jest-causes.md)). The fact "takes over results of other worktrees" must be answered for each runner and each place; its companion, "missing imports bar the take-over", holds for node:test in a container too.
- **A fact to add, "a computed import bars the result":** yes for pytest today, no for the others. It is the cause of row 032-740.
- **A contract test to add for all runners and places:** "a run that ends early keeps its finished files", ended by a crash, the time limit and a stop. Rows 032-731, 732 and 739 would each fail it; no declared fact would have shown them.

## Decisions of the human, 2026-12-25

1. **Direction:** approved, in the six slices, starting after the freeze.
2. **Speed limits for the other runners:** as fast as stable, with 10% slack, before a stable Rust release (2026-12-25, after row 032-723 had measured them; spec D17). The planning session proposed an edit's result and hook p95 within 1.25 times stable, and catch-up at least 0.8 times stable, for each runner. At beta.98 pytest and Jest would fail it.
3. **Coverage of node:test and Jest** (row 032-726): before a stable Rust release, not now.
