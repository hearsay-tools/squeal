# Recount of the "Worth exploring" pieces, 2026-12-01

Follows `architecture-review-2026-11-30.md` (its section "Not in scope here" names the six pieces). Read at `2d58d0738c` (0.1.706) by three read-only explorers, one reader per count; nothing was run. Every "inferred" below must be reproduced by a test before a design rests on it. This file is evidence and the human's decisions; each piece gets its own design file from its coordinator.

## The human's decisions (task 8e9f68fe, 2026-12-01)

1. The recount decides scope: design only the pieces where today's code still shows the cost ("Q1 Scope: Yes").
2. "Q2 Outcome: Build as before": the coordinators approve rows in the human's name and build once a design is settled; coordinators on Fable or Opus, workers `--backend antigravity --model gemini-4-neon --effort high` (board, Standing models).
3. Each change a user or agent would see is brought to the human before it is built, not filed as a proposed row afterwards ("Q3 Visible: Yes").
4. Sizes ("Q4 Sizes: Larger for told facts and hooks"):

| Piece | Built as | Left as it is |
|---|---|---|
| Runner-set assembly | one module for the runner assembly inside `Daemon.#run` (about lines 970 to 1271) | the loop, the code and lint passes; the dormant listing's own adapters |
| Verdict | one answer to "does this file pass now" for the named wait and the snapshot, one rule for global setups; `status --at` then reads it (row 023-104) | `squeal checks` and group-run verdicts; the wait engine's tables; `classOf` |
| Told facts | larger: one list of kinds that tell, register and forget all walk | the meta keys (no store migration); ADR 0003 |
| Hook sequences | larger: a traits value per harness in place of name checks, one shared before-tool step, Pi's registration merged into the shared one | Claude Code's and Codex's thin handlers; no general per-moment engine |
| SQLite openers | no shared opener: the two drifts closed in place, a lock around deleting a corrupt cache | three openers; the busy retry loops; the lazily created tables |
| Proof procedure | tests for the two step-order rules nothing pins | `prove()` stays one CLI function |

5. "Q5 Deny: Yes, denied once more": with `testCommand.denyWhenCurrent`, a session that ended and was resumed is denied its test command once more. Ending a session clears everything it was told.
6. Row `gate-run-place` (the gate runs files here that the daemon runs in a container or on the remote) came out of this recount and is approved separately (`docs/board/approved/gate-run-place.md`).

Still to come to the human, after a reproduction: whether a failed global setup shows on each file's line and in the header counts; which answer is right for a file queued while results at its key already exist (`status --at` says pass, standing says pending).

## Outcome

One line per landed piece, added by the orchestrator after its own check on main (the commits, the passing review, the release, CI, a recount). Each piece's design file names what it left out.

| Piece | Released in | Design | Before to after | Not reached |
|---|---|---|---|---|
| Container projects under the gate (row 020-75, from `gate-run-place`) | 0.1.709 | 020 `research/gate-run-place.md` | a node:test project that names a container: its test files ran on the host under `squeal code --base` and `squeal proof`, now 0 run there; a changed function those files load reads incomplete, exit 3 (the human: "A. Always incomplete") | the gate running such a project in its container (a change to spec 027); `squeal proof` and `status --at` still look for its stored results where a host project has them |
| SQLite openers (rows 021-42 to 021-45) | 0.1.710 | 021 `research/opener-drifts.md` | writable openers without the journal size limit 2 to 0; without the connection settings 1 to 0; deletes of a corrupt cache with no lock 2 to 0 (the race was reproduced for both caches first) | the store process's open connection still writes into a deleted file until it notices (named for 021 D22.6) |
| Proof order rules (row 023-106) | 0.1.711 | 023 spec D5.7 | order rules of `prove()` with no test 2 to 0; the four order rules of a proof are in the spec; one real checkout added to the suite | the procedure stays one CLI function (the human's size) |
| The gate says when stored results were not read (row 020-76) | 0.1.713 | 020 `research/gate-run-place.md` | with coverage or complexity off, `squeal code --base` ran every selected file in silence; now one line says so | the line was moved out of the gate's output in 0.1.725 (row 020-78): `squeal checks` states the fact when the setting is off, because an agent running the gate cannot act on it (the human, 2026-12-01). `squeal proof` gets no line: it reads stored results whatever the coverage setting |
| Hook sequences (rows 011-469 to 011-474) | 0.1.714 | `research/harness-traits.md` | harness names as behaviour switches in `src/harness/shared` and `src/core` 3 to 0 (guard test `names-no-harness.test.ts`); OpenCode passing Pi's name 1 to 0; copies of the before-tool chain 5 to 1 (`shared/before-tool.ts`, called by all five adapters); registrations at start 2 to 1; OpenCode store opens per prompt 2 to 1 | Pi and OpenCode still differ in what an end of run waits for after Squeal's own continuation; making them alike changes when an agent is woken (the human's call) |
| The verdict (rows 011-475 to 011-479, 023-107; row 023-104 closed as decided) | 0.1.711 and 0.1.724 | `research/verdict.md` | CLI functions that compute a class, a count, a result word or an exit code for a status wait 9 to 0; places outside the module that class a file for a status wait 7 to 0; `src/cli/verdict.ts` 419 to 134 lines; the module is `src/core/verdict/` (415 lines) with a table test that needs no store. Visible, each chosen by the human: a failed global setup's error block in the named form; `pass (every test skipped)` in `status --at`; `byClass` counts each file once | `squeal checks` and a group run's verdicts still class files themselves (outside the size set); three core readers of a file's every state remain for the header's group counts and status's lists; a file with one failing test skipped beside passing ones still reads pass |
| The runner assembly (rows 011-480 to 011-483) | 0.1.731 | `research/runner-assembly.md` | what the daemon builds at its start to run tests is one module, `src/core/daemon/runner-assembly/` (7 files, 872 lines) behind `assembleRunners`; `Daemon.#run` 575 to 255 lines; `daemon.ts` 2,104 to 1,538; `import(` calls in `#run` 31 to 15; fields the assembly writes 5 to 1; order rules held by a test or a type 2 of 6 to 6 of 6; builds of a Vitest runner 3 to 1; a user sees no change | the later imports are still awaited one after another inside the module; the dormant listing keeps its own adapters and options. Benchmark, three-worktree cell: daemon peak memory and `squeal start` read higher in both pairs (384 against 413 MiB, 497 against 582 ms at five runs, ranges overlapping), unconfirmed, no mechanism found: for the next weekly run. A start that fails after its remote machine was acquired does not release the machine (pinned as it is, `test/daemon/runner-assembly/order.test.ts`); a release there is a visible choice and goes to the human |
| Told facts (rows 005-131 to 005-140) | 0.1.728 and 0.1.729 (shipped in 0.1.731), 0.1.733 | 005 `research/told-facts.md` | each per-session row is declared once in one list of 21 rows (`src/core/delivery/session-rows/`, 9 files, 955 lines), and registration, telling and the end of a session walk it; hand-written lists that name per-session rows 3 to 0; rows no end of a session touches 9 to 0 undeclared; calls to the old storage functions outside the storage file 26 writes and 23 reads to 0 (a source scan holds it); order rules with no test that fails when broken 10 and one gap to 0 of 79; `register.ts` 174 to 88 lines. Visible, as the human decided: the end of a session clears everything it was told, and every session start resets the test-command deny (once per run of a session; a compaction is not a new run) | the revision a session registered at is kept past the 12 hour expiry on purpose (clearing it changes what a returning session's Stop does: the human's to decide); the edit and late notes and the view mark stay hand-written steps of the tell sequence; each row write still lists the registered sessions (a session end 79 SQL statements against 69); the code and lint stores' per-session marks are outside the list; the benchmark ends no session in its measured phase, so the added clears are counted but not timed under load |

Decided by the human on the gate's measurements (020 `research/coverage-remote-cost.md`), 2026-12-01: coverage stays off in this repository; no spec for sending the gate's runs to the remote; work on the daemon's own CPU starts with the file watcher's per-path checks and git calls (42% of one daemon's main thread in the profile), after the lanes of this recount have landed.

The gate measurement (020 `research/gate-run-place.md` and its addendum) found that the gate is not what loads the host: 2 `squeal code --base` runs in 11 days across every repository here; the steady local CPU is the daemons' own main threads (1.9 to 3.0 cores in four samples).

The shared-machine defect is fixed in 0.1.721 and 0.1.726 (rows 026-96 to 026-98; design 026 `research/remote-tree-owner.md`): a remote host serves a worktree only while the remote folder is still its own; a late heartbeat alone frees no lease (it had freed a live daemon's lease 25 times in this repository's logs on 2026-11-30 and 2026-12-01); a daemon that lost its lease during a run lets the machine go when the run ends. Both hold on a host only once every daemon there runs 0.1.726. Not built, by decision: working a test file's inputs out locally under remote planning. The store cannot tell which earlier results fall in a suspect window.

A defect found beside this work, not caused by it: on a shared Agent37 machine a lease can be taken from a live daemon, and the old holder keeps running on a tree that is no longer its own; three kinds of false result pass the after-run check (026 `research/remote-mixed-tree-failures.md`, reproduced by seven probes; in the product since 0.1.674). Until it is fixed, a row is accepted on direct runs of its tests and the candidate's CI, not on Squeal's background results.

## Lanes

| Lane | Pieces | Shares files with |
|---|---|---|
| V | verdict, then the proof order tests | lane T: `header-part.ts` (the header's counts feed the delivery header) |
| T | told facts | lane H: `src/harness/shared/deny.ts`, `deliver.ts`, `stop-decide.ts`, `src/core/slow/stop-wait.ts` |
| H | hook traits, the before-tool step, Pi's registration; then the SQLite drifts | lane T, as above |
| gate | row `gate-run-place`; the runner-set module starts after its container part has landed | the runner-set module: `daemon.ts` assembly, `process-runners.ts` |

## Evidence by piece

### Lane T and lane H

### Told facts: still true, most gaps harmless
- ~19 per-session kinds in slots.ts (13 told facts, rest session state). forget clears 11, tellAtRegistration sets 7; neither clears group tiers or commit line.
- Since 2026-11-15: 65 commits in src/core/delivery, 21 fixes, 8 about the life of one told fact (005-91, 93, 97, 98, 100, 108 B1, 113 x2). Findings: 10 new + 5 closures in 23 review files (0.1.527 B1, 0.1.534 B1, 0.1.538 B1).
- Commit-line and group-tier gaps change NOTHING a user sees (registration marks the current report told, register.ts:131; registration writes group tiers incl. null). The review's example was wrong.
- ONE live gap: testCommandDenied (opt-in testCommand.denyWhenCurrent). Neither forget nor registration clears it. A resumed session (claude --resume, same session id) is not denied again, UNLESS another session in the worktree was denied in between (writeSlot cleanup removed the row), then it is denied once more. Comment in the file says an unregistered session "loses it with its other slots"; spec 005 D8 step 4 "once per consumer ... that session" reads either way. deny.ts:113.
- Order constraints in deliver() each encode a fixed bug; a table of kinds can only remove per-kind key/parse/write code, not the sequence.
- Constraints: test/delivery 73 files, 22 import a per-fact file; 95 test files repo-wide; 15 src files outside core/delivery. No key-format/validity guard. No migration if meta keys stay; a new table = schema step and older hooks/daemons report "store version newer".
- Decisions: (1) rule for an ended session's told facts: a forget clears every kind (resumed session denied once more) / b registration rewrites every kind (decide whether resume resets the deny) / c per-kind choices + a test that every key is cleared or rewritten. (2) width of the list: 7 header facts / all ~19 rows / told facts incl. harness-written ones. (3) storage: keep meta keys / new table.
- Explorer's view: build narrowly: a table of kinds + a test that every key is cleared or rewritten; no full rewrite.

### Hook moments: still true, concentrated in Pi and OpenCode
- Before-tool deny written 5 times; OpenCode passes harness:"pi" (bridge-turn.ts:115); names as switches at stop-decide.ts:72,144 and StopWaitHarness (core/slow/stop-wait.ts:120). No traits value per harness; two partial traits as booleans on HookDeps (registrationPrimer, skill).
- Since 2026-11-15: shared 37 commits, 30 touch no adapter. Adapters: Claude Code 0, Codex 3 (0 fix), Antigravity 4 (0), OpenCode 11 (6 fix), Pi 12 (7 fix). 7 shared commits also edited an adapter: 4 = registration second form (005-98, 005-102, 005-117 x2), 2 primer text. 18 findings in 38 review files (0.1.541 B1, 0.1.546 B1, 0.1.556 B1).
- Forced differences: Antigravity invocationNum split (024), its in-order Stop entries (024 D3), Pi tool-call scope (009 D3), no waiting Stop in Pi/OpenCode. Accidental-looking: Pi's own copy of registerAtStart; OpenCode opens the store twice on a prompt; OpenCode's direct core call idleAt; Claude Code passes no command to the deny.
- If OpenCode passed its own name: compile error until added to StopWaitHarness; then waitingEntryRecorded no longer returns early and polls up to 500 ms (STOP_RECORD_WAIT_MS) on a main agent's first hold of a turn: OpenCode's Stop up to 500 ms slower, same text. Nothing pins "pi" there.
- Constraints: all 6 plugin bundles committed, any adapter change = rebuild + version bump; 5 latency tests with 80 ms p95 measure launched hook processes.
- Decisions: (1) traits value per harness: a full (waiting-entry kind, primer, skill, edit/read-only tool names; touches 5 adapters, all bundles) / b minimal (add "opencode" to the name set with the early return) / c leave. (2) one before-tool sequence: a shared function keeping Pi's narrower scope as a trait / b give Pi turn-resume on every tool (changes Pi's turn state and spec 009 D3) / c leave 5 copies. (3) merge Pi's registerAtStart into the shared one / leave.
- Explorer's view: narrowly: fix harness:"pi" with a trait and merge Pi's duplicate registration; no general per-moment engine. Leave Claude Code and Codex alone.

### Lane V

### Verdict beside standing: still true, wider than the review said
- src/cli/verdict.ts 419 lines, 16 src importers (7 in src/cli/wait/), 13 test files. CLI calls fileClassOf/classOf at 6 sites in 5 files; 8 CLI files import core/state/derive only for id helpers; the class function is in src/core/state/file-class.ts.
- Six answers to "does this file pass now" (the wait engine reads #2, not separate):
  1 core standing per file: standingsOf standing.ts:136-260, verdictOf :510; classOf(row, .all).
  2 CLI verdict per set: tally verdict.ts:175, readVerdict :121, selectionResult :297, verdictCode :215, resultCode :330; classOf(row, .all) + failed global setups per project.
  3 header counts: notCurrentOf file-class.ts:241 via header-part.ts:90; classOf(row, .checks): global setups EXCLUDED. Used by status and the delivery header.
  4 status --at current side: stateOf status-at-report.ts:124; raw records at the key; any fail = fail else pass. (row 023-104)
  5 squeal checks: checks.ts:72; setups excluded.
  6 run <group> final verdicts: run-group-base-verdicts.ts:63; fileClassOf.
- Can disagree on the same store:
  #4 vs #1/#2 (read in source): a file queued under its current key while results at that key exist from another worktree or a CI import: --at says pass, standing says pending; a file with only skips reads pass in #4, skip in #1.
  #3 vs #1/#2 (inferred, not checked that a setup state lands at a listed test file's path): a global-setup state at a test file's path counts in .all, not in .checks: current in the header, not current in the verdict.
  #2 vs #1 (inferred): a failed global setup of the project stored outside the selection: #2 says fail (exit 1) while every file line in #1 reads pass.
  #2 internal: heldAsVerdict status-wait-ask.ts:282 rewrites byClass in the CLI.
- Settled: no payload version bump (PAYLOAD_SCHEMA_VERSION = 1, additive fields); evals/lib/grade.mjs:464 requires schemaVersion 1, evals/lib/squeal-text.mjs parses verdict lines; hooks/adapters read delivery, not this payload. Exit codes: edit form 0/1/3 at status-wait.ts:184,204, slowWaitCode :135; named form named-print.ts:269-272. Wait engine decides only the outcome. Spec: 005 D1, D2; 011 C9, C6, C15. Pins: selection-result.test.ts, wait/table.test.ts, named-unlisted-verdict.test.ts, verdict-empty.test.ts, wait/lines.test.ts; ~93 test files assert an exit code on these commands.
- Cost: union of verdict.ts, core/status, status-wait*, named-*: 93 commits / 39 fixes since 2026-11-15; 30 / 12 since 2026-11-30. Fixes that changed one rule in both a core status file and a CLI verdict/wait file: 4 of 44 (013d99e1a0, f9de6b8f27, 105547c37d, da81a705e9). ~9 first-round findings (011 0.1.567 B1, 011 0.1.678 B1, 026 0.1.674 B1).
- Decisions: (1) scope of "one answer": a named wait + snapshot only (#1, #2) / b also #5, #6 / c also #4 = row 023-104 (may change a word status --at prints). (2) the setup rule: one rule (.all or .checks) or keep both and name each; one rule may change a header count or a verdict; measure first. (3) where FileVerdict and NamedWaitPayload (named-print.ts:59; published contract, references/commands.md "Status JSON", 011 C6) live: move to core/types unchanged / leave. (4) glossary: no entry for verdict, file class or standing; "verdict" only in Avoid lists; in code "standing" = why a file without a verdict waits (types/standing.ts:2).
- Explorer's view: worth building narrowly: 1(a) + decision 2; 023-104 should consume this module.

### Proof procedure: moved; not worth a module now
- prove() is src/cli/proof.ts:152-246. Card 3 moved per-file side rules to core/commit-side/side.ts decide; order rules still in prove().
- 34 proof test files, 33 through proofCommand, 31 on real checkouts; 17 raise timeouts to 240-300 s, one to 700 s. Core proof: 7 files in test/proof.
- Order rules with NO test: step 6 "ask the daemon for green before red" (from review 0.1.597 B2; "after the stop" is pinned, "before red" is not; inferred) and step 10 "control run after green" (lessons.md P9, not in the spec).
- Card 3's pins: 11 test/cli/commit-side-pins-*.test.ts, 79 cases, ~39 cover proof: wording and rule order of the commit side, not step order of prove().
- Cost: src/cli/proof*.ts 69 commits / 36 fixes since 2026-11-15; 27 / 8 since 2026-11-30, all 8 about reading the sides; proof.ts last fix 2026-11-22; fixes about order inside prove(): 3 of 36.
- Decisions: (1) scope: a nothing / b pin the two untested order rules (two or three slow tests) / c move the procedure to the core (needs b first; needs fake side session, fake run, clock and git seams). (3) write the order rules of steps 6, 9, 10 into 023 D5 and D7.6, or leave in comments.
- Explorer's view: 1(b) only.

### Runner set and lane H's second part

### Runner-set assembly: still true, partly moved
- Daemon.#run = src/core/daemon/daemon.ts:918-1492, 575 lines. Runner assembly = 970-1271, about 300 lines. Vitest built 3 times (1016, 1058, 1071), its options spread in 3 places (1006, 1156, 1223). The 8 repeated node:test/pytest/Jest keys are GONE (commonRunners 1170-1180 via process-runners.ts). 32 dynamic imports in #run (23 in one Promise.all), 5 more in helpers.
- Ranges: imports 919-969; runner gate 970-973; vitest host/idle/around 974-988; coverage provider + vitest options 989-1012; vitest runners fast 1013-1031, lane 1047-1067, beside 1068-1079; below-root note 1032-1046; remote lane 1080-1144 (65); process host + container wiring 1145-1152; dormant listing 1153-1167; listed runner sets 1168-1213; vitest lanes over the remote 1214-1235; composite + wrappers 1236-1260; opening at start 1261-1271; coverage writer 1272-1291; code pass 1292-1325; lint passes 1326-1376; loop 1377-1433; shared CI reader 1434-1454; ready steps 1455-1487.
- Natural output value (~7 members): runner + runnerGate (loop); vitestRunner (#vitest, retry 1547); remote (#remoteLane; sleep 1654, exit 1948); #listing (loop option, shutdown 1974); #reconcileContainers (policy reload 847); open-at-start promises; provider (coverage writer 1283). Forward references through fields: this.#coverage (1002, 1112, 1186), this.#loop.scheduler (1115, 1119): need getters.
- Order rules: runner gate before remote (onBound); #adoptRemote right after the remote is created (review 0.1.623 B1); remote before listed sets, vitest lanes, listing, composite; container wiring before listed sets; runners open before the coverage writer; awaitsInstall keeps a fresh daemon's runners closed until the install is there (001-113).
- FIVE builders: daemon #run; dormant listing (#dormantListing, dormant-listing.ts); gate collector (code/gate/runners.ts); gate keying (cli/code-gate-runners.ts); CI export (cli/ci-export.ts:208).
  node:test entry with prepare: daemon skips with a note (node-test-runners.ts:47); listing skips (:125); gate collector and gate keying OPEN it; export skips (236). INTENDED (020 D15 the gate runs the prepare itself; D15.6 daemon and export skip).
  pytest/Jest: daemon yes; listing refused; gate and export none. INTENDED (runner-kinds.md:77; 018 left pytest out).
  Container entry: daemon uses the container guard and container key (process-runners.ts:83); listing refused; gate collector runs it ON THE HOST with a host key; gate keying host key; export container key (237-245). NO spec line covers the gate (027 says nothing about it). Inferred, not run: `squeal code --base` runs a container entry's tests on the host, against 027 D4.2 "never runs here"; never finds the daemon's container-keyed results; keeps its own at a host key the daemon never reads. A fidelity gap and lost reuse, not a false pass.
- Loading: cli/main.ts imports core/daemon/daemon.ts statically, so a static import added there is evaluated at every squeal command start; the bundle has no code splitting; each import() is a deferred initialiser (44 in squeal.mjs). Convention from commit 25e7d0904c and "goal 1" comments; no test pins it. Bench cells: cmd.start.main, cmd.status.p95, res.daemonRss.max.
- Tests: 72 test files call startDaemon (29 in test/daemon of 203); DaemonOptions has no way to pass runners in; 23 test files already test assembly parts directly. "#run back to 20" = Squeal's own complexity check (threshold 20), not enforced; 67 functions over 20.
- Cost since 2026-11-15: daemon.ts 58 commits / 23 fixes; 27 commits / 10 fixes in the assembly range (git log -L), mostly remote and container wiring; ~8 findings (0.1.623 B1, 0.1.644 B1, 0.1.680 B1).
- Decisions: (1) what the module covers: a runners only (vitest instances, listed sets, composite; ~150 lines leave; remote stays inline) / b everything up to opening the runners (970-1271), coverage writer and loop as getters / c also code and lint passes. (2) PRODUCT: gate and container entries: a keep running on the host / b refuse with a note / c key in the container's space like the export (only holds when the gate runs inside the image). (3) outside builders: a leave / b one shared table of rules (skip prepare, container key) all 5 read / c one builder for everything. (4) test entry: a test the module directly with fake factories / b a runner option on DaemonOptions.
- Settled: keep the assembly behind one dynamic import. Leave alone: the dormant listing's own adapters (026 D27), the code and lint passes.
- Explorer's view: build 1(b) only; decision 2 is a product rule.

### SQLite openers: still true, cold
- No opener file changed since the review; 0 commits to the lint opener since 2026-11-15.
- Table (main store/open.ts | code code/store/open.ts | lint lint/store/open.ts | relay-thread.ts:198 openHere):
  busy timeout 118 | 73 | 62 | per job (146)
  refuse newer schema 120 | 75 | 64 | none
  WAL switch + migrate: skipped when current (136-147) | always (83, 87) | always (72, 74) | none
  journal_size_limit 144 | none | none | none   DRIFT (open.ts:60 comment says every opener sets it; 021 D4 names only the main store)
  connection pragmas 145 | 86 | none | none      DRIFT for lint (025 D5 names only the main store and the writer)
  wal_autocheckpoint=0: optional (146) | the writer sets it (writer.ts:119) | none | none
  additive indexes 148 | 88 | not needed (index is in a migration) | none
  corruption: moved aside under a lock with a note (225-248) | reported; code pass deletes and recounts (pass/index.ts:143) | reported; lint pass deletes and relints (lint/pass/index.ts:63) | none   INTENDED (001 D12, row 011-391; comments "reported, never moved")
  checkpoint: TRUNCATE when idle, PASSIVE every 15 s | PASSIVE once a second in the writer | default | default   (code: 025 D5)
  fast open when current: main only (025 D5); nothing decided against it for the others.
- If each drift were closed (inferred, nothing measured): code.sqlite-wal stays at its peak size while the store process lives (bounded by peak); lint commits checkpoint under the write lock (the stall 025 D5 removed for the main store); delete-and-recount of a corrupt cache takes NO lock, so another daemon or the store process can keep writing to the unlinked file and writes are lost: the only plausible live defect, needs corruption first.
- Hook path: hook opens the main store with the fast open (harness/shared/context.ts:204); the code store (delivery/code-source.ts:68) and the lint store through the full path; on a current file the extra steps are a few pragma reads and no write. A shared opener must keep "current file, create:false = no write, no lock".
- Constraints: 021 D22.6 (main and lint stores may move into the store process later); three read-only openers (readOnlyOrWhy, status/open.ts:171, ps/work.ts:113); lazily created tables stay outside schema.ts on purpose (key-format alarm bundles that file); busy retry loops wrap opens at daemon/open.ts:333 and status/open.ts:87. Tests: 115 / 24 / 10 test files use the three openers; no table-driven opener test.
- Cost since 2026-11-15: 11 commits / 5 fixes on the three writable openers, all main-store specific; 0 from drift between openers; ~8 findings (0.1.600 B2, 0.1.571 B3, 0.1.568 N1).
- Decisions: (1) wait for D22.6 or design only today's three. (2) scope: a fix drifts in place (~3 small rows) / b one shared writable opener with per-store settings / c also read-only openers and openHere. (3) corruption in the caches: a keep delete-and-recount / b delete under the recovery lock / c move aside like the main store.
- Explorer's view: no shared opener now; close the drifts in place; revisit when D22.6 is decided.

Decided by the human on what the last two pieces found, 2026-12-01: a daemon start that fails after its remote machine was acquired releases the machine ("Q26 Machine: Fix it now"; row `failed-start-remote-release`); the revision a session registered at stays kept past the 12 hour expiry ("Q27 Expiry: No, leave it kept").

Decided by the human on the watcher research that followed (`specifications/025-performance/research/watcher-cpu.md`, `watch-count.md`), 2026-12-02: Linux gets a directory-only watcher that keeps a file watch for hard-linked files ("Q32 Watcher: Build it, watch hard-linked files"), and today's watcher stays selectable by one temporary setting for a few releases ("Q33 Way back: Yes, temporary setting"); row `linux-dir-watcher`.

What followed, 2026-12-02: the import-list compression the store then discards is gone in 0.1.736 (row 025-41, issue #349, filed on the human's word); the Linux directory-only watcher with its hard-link file watch and the temporary `watcher.legacy` key is 0.1.737 (rows 025-36 to 025-40; `specifications/025-performance/research/watch-count-after.md`). The human accepted the one remaining gap ("Q35 Link gap: Accept it"): a file given a second name from outside the worktree after the daemon started gets its own watch at the next full pass, so a write through that name before the pass is found by the pass. One more research was approved ("Q34 CPU: One more research"; `specifications/025-performance/research/daemon-alloc-brief.md`).
