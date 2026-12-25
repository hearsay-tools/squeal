# Runner contract, wave 1: write it down, prove it, measure it

Written by `1d14fa2f`; coordinator since 2026-12-25 `c15c0ec0` (@3118), after the human closed the first session. Rows 032-720 to 032-725. @6524 confirmed that 720 to 759 are for this work; @6524 stays at 695 to 719.

**Outcome:** the rules every runner and place must keep are approved, proved by tests and measured per runner, before any product line moves. No product code changes in this wave.

Read first: [the design draft](../research/runner-contract.md), [the inventory](../research/runner-branches.md), `../spec.md` D3, D12 and D15, and 011 C14.

## Rules for every row

- **Do not touch:** `squeal-hooks`; the daemon's hook, readiness and delivery paths; the engine's `assembly/{confirm,standing,status,drive,rest,quiet}.rs`; `squeal-store`; `squeal-scheduler`; `squeal-wire`; Cargo profiles and dependencies; the existing benchmark cells (`CELLS` in `bench/run-all.mjs`, `run-cell.mjs`, `boat-run.sh`, the score).
- **No product change.** A test that finds a fault records today's behaviour and names the fault in the final message. The coordinator opens a row.
- **Base:** the newest published beta's tag, not `main`, which is far behind it in `rust/`. Write the full SHA in the notes. On 2026-12-25 that is `squeal--v0.2.0-beta.99`; the tests' tree has no copy of this brief, so read it with `git show origin/main:<path>`.
- **Landing:** test and bench rows go to one candidate with an independent review. The coordinator agrees its place in the beta order with @6524 before landing. The rows only add test files, so they start without it.
- **Checks:** `squeal status --wait 60000 <changed-path>...`, then the targeted commands of the row. No full suite. Build and run Rust tests on your own boat.dev sandbox (shared note `topics/boat-dev.md`), because this host is loaded; delete it at the end.
- **Models:** the board's standing ones. The effort is on the row.

## What runs when

| Row | Shape | Starts | Crosses |
| --- | --- | --- | --- |
| 032-720 contract | research | now | nothing |
| 032-721 tests, hosts here | slice | now | nothing |
| 032-722 tests, routed hosts | slice | now | nothing |
| 032-723 performance | slice | when `bench/runners/` is on main (@7127) | nothing |
| 032-724 inventory, other crates | survey | now | nothing |
| 032-725 fact tables (S1) | slice | started on beta.113 | the host files of 613, 621, 682 |

## 720. The contract

Use /researcher. Codex `gpt-6-astra`, high. An early challenge by a reader who did not write the draft.

- **Do:** look for the smallest counterexample to each of the six contract rules and to each cell of the two fact tables. Rule 3 was already wrong once (routed Vitest, corrected 2026-12-25): check the correction, and look for the same mistake elsewhere, a rule read from local hosts and stated for all. Then a routed run that falls back in part, a host lost between a cut and its receipt, and a configuration reload during a run.
- **Owns:** new `research/runner-contract-challenge.md`.
- **Done when:** every rule and every table cell is marked confirmed (with `file:line`), wrong, or not decidable from the source. The coordinator then corrects the draft and, after the human's approval, adds it to `spec.md` as D17 with a line in `status.md`.

## 721. Contract tests for hosts here

Use /worker. Claude Opus, high.

- **Outcome:** the contract is tested for local pytest, the container and the process host, with local Vitest as the reference.
- **Owns:** new `rust/crates/squeal-engine/tests/assembly/contract.rs` and `contract/`, and its one `mod` line in `tests/assembly.rs`.
- **Leaves alone:** `tests/assembly/remote/**` (722) and every existing test.
- **First edit:** a pytest case in `contract/` modelled on `held_on` in `tests/assembly/cancel.rs`, cut with `CancelCause::Yield`. That function is private there; write your own, do not change the file. `Run::cancel` in `assembly/host/mod.rs` answers `Unsupported`. No test covers that today.
- **Cases for each place:** a policy cut; a stop in the middle of a file; the host lost after one of two files; shutdown during a run; the place each completed file names. Skip a case that has a test already and name that test.
- **Done when:**
  1. Contract rules 1, 2, 3, 5 and 6 have one named test per place, or a named existing one.
  2. A test fails if a stop-only host **here** (pytest, container, process) has no slot. Not for routed hosts: routed Vitest has none on purpose (contract rule 3).
  3. Each new test has failed once against a deliberately broken copy, with the output in the notes.
  4. The new tests pass on Node 22.19 and 26, and `rust-parity.yml` runs them by name.

## 722. Contract tests for routed hosts

Use /worker. Claude Opus, high.

- **Outcome:** the same contract is tested for runs sent to another machine, including those that come back.
- **Owns:** new `rust/crates/squeal-engine/tests/assembly/remote/routing/contract.rs` and its one `mod` line in `remote/routing.rs`.
- **Leaves alone:** `contract.rs` and `contract/` of 721, `squeal-remote/`, and every existing test.
- **First edit:** a run of two files where the machine is lost after the first and the second runs here; assert the place of each.
- **Cases:** that one for Jest and for pytest; the fallback's Python differing from the machine's; a stop during a fallback; shutdown during a remote run; and a scheduler cut of routed Vitest, which must arrive as a stop, not end in an error, and leave the file without a pass (rule 3, `quiet.rs` 222). The existing `routing/{proof,abort,lanes,passes,pytest}.rs` cover part of it. Name what they cover.
- **Done when:** contract rules 2, 4, 5 and 6 have one named test for routed JS and routed pytest, rule 3 has one for routed Vitest that fails when line 222 is removed, and points 3 and 4 of row 721 hold here too. The peer is the existing fake. No real machine.

## 723. Performance of the other runners

Use /worker. Claude Opus, medium. Builds on @7127's `bench/runners/`, which compares a beta with stable on Vitest, node:test, Jest, pytest, a mixed project and Docker. @7127 agreed to this ownership and does not plan these measurements.

- **Outcome:** two numbers it lacks, for each runner: catch-up speed and hook time.
- **Owns:** `bench/runners/**` and its own section in `bench/README.md`.
- **Keeps working:** every option of `run.sh` and the table of `report.mjs`. The nightly beta check calls them.
- **First edit:** time each call in `hook()` of `side.mjs` and store it in the leg's JSON.
- **Opt-in:** a new `--measure` option of `run.sh`. Without it, the run and its report stay as they are.
- **Measures, for `node-test`, `pytest`, `jest`, `mixed`, and `vitest` as the reference:**
  - catch-up in files a second: the first full pass, and the 30 files of the branch switch;
  - hook p50, p95 and longest call, for `PostToolBatch` and `PreToolUse`, separately while idle and while tests run.
- **Evidence:** boat.dev only, both sides in one sandbox. Three runs of each side, the order alternating. At least 100 hook calls per number. Record both SHAs, the harness SHA, the CPU model, the file count and the raw JSON under `bench/results/`. Give every run, not only a median. The first run is one leg, `pytest`, one repetition, and the rest follow only if its numbers make sense.
- **Done when:** the results answer two questions with numbers. How far is each runner from stable? Does one pytest project in a Vitest repository slow the hooks (`mixed` against `vitest`)? A difference smaller than the spread of its own runs is reported as not shown. Timing gates nothing. A wrong result goes to the human at once.

## 724. Inventory of the other crates

Use /worker. Claude Opus, medium. Shape: survey.

- **Outcome:** the 302 lines of the second tranche are classified as the first was.
- **Owns:** `research/runner-branches.md` and `research/probes/runner-branches/`.
- **First edit:** a second root and pattern in `check.mjs`, with inline unit tests and `failed_runners` left out.
- **Done when:** `check.mjs` exits 0 on the base SHA for both tranches; each hand-written list of runners is named with the runner it leaves out and whether TypeScript leaves it out too; every wrong result found has a proposed row. `squeal-hooks`, `squeal-store` and `squeal-wire` are read, not changed.

## 725. The fact tables

Use /worker. Claude Opus, high. Shape: slice. Started on 2026-12-25, when beta.113 was published. The human approved 720 the same day.

- **Base:** `a25bbd8c8f143b6b88b58a8f3c5304e5d3649e17`, published as 0.2.0-beta.113. It holds rows 602, 734, 634, 640, 625, 740 and the contract tests of 721 and 722. Row 669 part B was dropped (@6524). `check.mjs` finds the 366 classified lines there, none new and none gone.
- **Outcome:** slice S1 of the design. Both tables and the conversion from the wire's runner exist, and no product code calls them yet.
- **Owns:** new `rust/crates/squeal-engine/src/assembly/host/facts.rs`, its tests, and its `mod` line in `host/mod.rs`. Nothing else. If a branch cannot be compared without changing its file, say so and leave it.
- **The tables:** the runner facts and the place facts of [the design](../research/runner-contract.md), with these additions from "What @6524's repairs change in this plan":
  - runner: `closure_names_imports` (602, `learn.rs`, `walked`);
  - runner and place: `takes_stored_results`. On the base only local JS does. The take-over chain and row 736 open it for pytest here and for containers, so the table changes with them;
  - runner: a computed import bars a take-over but not the result (`Gap::Learned`, 740). Say whether this is a fact or already carried by the data; add it only if a branch asks it.
- **Rules:** `Kind` stays closed, four variants, no trait objects, no registry. Every table function matches every variant, with no `_` arm. A fact is named after the question. The process host has no `Kind` and is answered in the place table only. Facts are never stored, sent or part of a key.
- **The test that matters:** for every fact, every runner and every place it can meet, compare the table with **the branch that it will replace, run as it stands**, not with a copy of its text. Where a branch sits inside a larger function, drive that function, or name the contract or assembly test that shows the behaviour. List each cell in one of three groups: compared with the running branch; shown by a named test; only read. The third group should be small, with a reason for each.
- **Say what is wrong:** a cell where the design and the code disagree is a finding, not something to adapt silently. Report it with the lines.
- **Size:** aim at under 300 lines for `facts.rs` without tests. A fact that no line of the inventory asks is left out.
- **Checks:** on your own boat.dev sandbox, deleted at the end. The new tests; the contract groups (`contract`, `remote::routing::contract`); `cargo fmt --check`; clippy with `-D warnings` for all targets, since nothing calls the tables yet: mark that in one place, so that the mark goes with S2. For each table, one wrong cell for each fact makes a test fail: show it with a script that changes one cell at a time. Then one paired `@quick` run, base against your commit, for correctness only.
- **Done when:** all of the above, and the final message has the three groups, the findings, and the order in which S2 should replace branches.

**Review:** a fresh session that wrote none of it (Opus, high, while Codex is out of quota). Three required runs: ten wrong cells of the reviewer's own choice, each caught by a test; the group "compared with the running branch", checked for tests that compare the table with itself; `check.mjs` on base and head, with equal counts outside the new file.

## After this wave

One `/reviewer` (Codex `gpt-6.1-sol`, high) on the candidate of 721, 722 and 723. Its three required runs: each new test against a broken copy; the new tests on the floor Node; `run.sh` without `--measure`, compared with its report before the change. Then slices S2 to S6 get rows, one at a time.
