# Finished rows: Feature 008: OpenCode adapter

Moved verbatim from `docs/board.md`; history only. The coordinator appends finished rows here (`docs/board.md`, Layout).

## Feature 008: OpenCode adapter

### Research

| Task | Status | Scope | Done when |
|---|---|---|---|
| 008-01 research: opencode-plugins | done (`3b325995`, Astra, `research/opencode-plugins.md`) | Topic `opencode-plugins`: extension surfaces and trust, every hook and bus event under `run` and `serve`, mid-turn injection and the primer, deny, `session.idle` as Stop, failure modes and the cost of in-process, per-event `node` and socket shapes. Real OpenCode runs only as `squeal-e2e`. | `research/opencode-plugins.md` committed with every question tagged or "not determined, because". |
| 008-02 research: opencode-sessions-and-wake | done (`03e9afaf`, Opus, `research/opencode-sessions-and-wake.md`) | Topic `opencode-sessions-and-wake`: how Cezar drives OpenCode, idle wake, identity in shells and plugins, packaging and install, lifecycle and child processes, worktrees. Real OpenCode runs only as `squeal-e2e`. | `research/opencode-sessions-and-wake.md` committed with every question tagged or "not determined, because". |

### Wave 0: plugin, bridge and test fixture (parallel; briefs in `specifications/008-opencode-adapter/tasks/wave-0.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 008-10 plugin, bridge and the OpenCode package | done (0.1.176; bridge cost open question 3 to 008-12) | D1 layout, D2, D4, D6, D8; D3's registration, `session.deleted` and `dispose`: `src/harness/opencode/`, `plugins/opencode/`, a per-event `node` bridge with deadlines, the in-process fast path, `build:plugin`. | Stalled or failing bridge is silent within its deadline; the plugin bundle has no `node:sqlite`; bridge p95 recorded with load; full suite green. |
| 008-11 scripted-provider fixture and wave-0 checks | done (0.1.176; open questions 1 and 2 closed, `research/wave-0-checks.md`) | Testing: an OpenAI-compatible scripted provider, `test/helpers/opencode.ts`, OpenCode 1.18.35 pinned; as `squeal-e2e`: isolation, offline provider, open questions 1 (update without remove) and 2 (`chat.message` part). | Fixture test green under `run` and `serve` in CI on Node 22 and 24; `research/wave-0-checks.md` committed. |

### Wave 1: hooks and wake, status, install, review of wave 0 (parallel; briefs in `specifications/008-opencode-adapter/tasks/wave-1.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 008-12 the OpenCode hooks and the idle wake | done (0.1.181; review 008-15 B1 to B4, S1, S2, N1 fixed) | D3 (delivery after, deny before, primer, `chat.message` delta, idle continuation, child idle), D5, D9; the bridge's per-event cost (open question 3). | Unit and real-OpenCode tests of each hook under `run` and `serve`; bridge p95 within 10 ms of the matching Codex hook in one run; full suite green. |
| 008-13 status and pull credit under OpenCode | done (0.1.181) | D2 `shell.env` variables, D7: pull credit for root and child, the `OpenCode:` status line. | Both D7 causes tested; root and child pulls credited; other harnesses' status tests unchanged. |
| 008-14 install and update through OpenCode | done (0.1.181; launcher format 4 by 008-17) | D1 as amended: `install.sh` OpenCode step with the `current` link, update, uninstall, `squeal update`, the launcher's search. | Install, reinstall, update with kept directories and uninstall tested; never `--force`, never an OpenCode config edit. |
| 008-15 review of wave 0 | done: FAIL at 4e846e31, four blockers (`reviews/wave-0.md`); B1 to B4, S1, S2, N1 folded into 008-12 | `/reviewer` over `86f1564c~1..4e846e31`: deadlines, no `node:sqlite` in the plugin, the fast path, D2 identity, `runOpenCode` isolation, the latency test. | `reviews/wave-0.md` committed. |
| 008-16 review of wave 1, re-review of B1 to B4 | done: FAIL at f0c45b2f (`reviews/wave-1.md`); wave-0 B1 to B4 closed; new B1 idle deadline, B2 abort overlap, B3 stale bundle (fixed `d1a3e903`); S1 to S3 | `/reviewer` over wave 1 as integrated; the last round on `reviews/wave-0.md` B1 to B4. | `reviews/wave-1.md` committed. |
| 008-17 repairs of `reviews/wave-1.md` | done (0.1.181) | B1, B2, S1, S2, S3 (launcher format 4), stale bundle names (brief `tasks/wave-1.md`). | Each finding a regression test that failed before; lint, typecheck green. |
| 008-18 focused re-review of 008-17 | done: PASS at 60a2ac8c (`reviews/wave-1.5.md`); two notes to 008-21 and Later | `/reviewer`, last round on `reviews/wave-1.md`. | `reviews/wave-1.5.md` committed. |

### Wave 2: proof and test hardening (briefs in `specifications/008-opencode-adapter/tasks/wave-2.md`; 008-20 after 008-19 lands)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 008-19 end to end | done (0.1.184) | The shipped OpenCode package installed with the real `opencode plugin file:` into an isolated home; baseline, `PASS -> FAIL`, deny, one continuation, wake under `serve`, status credit, no daemon. | Green locally and in CI on Node 22 and 24. |
| 008-20 dogfooding | done: no blocker; goals 1, 3, 5, 7, 8, 9 and OQ4 hold with real models; goal 4 holds under `serve` and the TUI, not stored under `run` (defect 1, 008-25); defects 2 to 4 to 008-26, 009-26/009-28 and 001 (`lessons.md`) | Real models (`gpt-6-luna`, `gpt-6-astra`, one Grok) as `squeal-e2e` on a real Vitest library: Cezar-shaped `serve` with a wake, `run`, TUI; an update with a session open. | `lessons.md` answers open question 4 and the goals with evidence. |
| 008-21 test hardening and the bridge's environment | done (0.1.184) | `reviews/wave-1.5.md` ordering note; `bridge-client.test.ts` process leaks; drop `NODE_USE_ENV_PROXY` for the bridge (about 90 ms against 42 ms Node start). | Idle test 10 green under load; no leaked process; env test. |
| 008-22 the primer after a first registration at a tool boundary | done (0.1.184) | Found by 008-19: with no store at `chat.message`, the consumer registers at the first tool call but the primer waits for the next user message; `after` and `prompt` answers carry the primer (goal 5). | Unit test red then green; real-OpenCode fresh repository carries the primer from the second request. |
| 008-23 review of `cand/0.1.184` | done: PASS at 20647e10, round 2 PASS at 26d306c8 (`reviews/wave-2.md`); S1 to 008-24 | `/reviewer` over wave 2 as integrated, the landing gate. | `reviews/wave-2.md` committed. |
| 008-24 the review's coverage note and an orphaned `opencode serve` | done (0.1.186) | `reviews/wave-2.md` S1 (the proxy switch absent, empty and `"1"` executed; the primer follows a coverage change); `runOpenCode` kills its groups when the test worker exits. | Each new case fails against a broken copy; touched files and the suite green. |

### Wave 3: the dogfooding defects (briefs `tasks/wave-3.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 008-25 the continuation under `opencode run` | done (0.1.186) | Lessons defect 1: news known before idle under `run` is never stored (goal 4, D5); reproduce in the e2e, then make it stored, or `it.fails` with OpenCode's source as evidence for a spec amendment. | e2e `run` then `run --continue` reads the stored message; `serve` tests unchanged. |
| 008-26 the status line's causes and the update's wording | done (0.1.186) | Lessons defect 2: `status` blames the plugin when the repository is not set up; defect 4(a): `update` names Claude Code's `/reload-plugins` with only OpenCode. | A CLI test per cause; update texts per harness set. |
| 008-27 review of `cand/0.1.186` | done: FAIL at ceea98c2, round 2 PASS at 2695a2ef (`reviews/wave-3.md`); S1 to 008-29 | `/reviewer` over wave 3 as integrated, the landing gate. | `reviews/wave-3.md` committed. |
| 008-28 a disposal's report yields to newer input and an abort | done (0.1.186) | Repair of B1 (and S1's diagnostics) on `cand/0.1.186`; then a narrow re-review. | Both gated real-OpenCode cases red then green; `run --continue` e2e green. |
| 008-29 the OpenCode e2e's misses under load | done: landed in 0.1.192 (9af8fc8b) | Review 008-27 S1: the `run --continue` e2e's 500 ms idle deadline under load, and the dispose regression's barrier timeout; tests only. | 10 runs green above load 24, or each failure names its cause. |
| 008-30 re-check of defect 1 with a real model | done: defect 1 fixed (2 of 2 `run` sessions stored and read once); new defect 5 under `serve`, a continued turn continued again (`lessons.md`) | 0.1.186 as `squeal-e2e`: s3 and s3b again (`opencode run`, then `--continue`), and one Cezar-shaped `serve` continuation; gpt-6-luna. | `lessons.md` answers goal 4 under `run` with evidence. |
| 008-31 a continued turn is not continued again | done: landed in 0.1.192 (9af8fc8b) | Defect 5 (goal 4): under `serve` a continued turn whose own edit flips a check before its idle got a second continuation; reproduce through `runOpenCode`, then fix in `turns.ts`. | Reproduction red at main, green after; dispose and `run` tests unchanged. |
| 008-32 review of `cand/0.1.188` | done: FAIL at 9a48aae1 (B1 an aborted continuation wakes on its own news; B2 the e2e retry rule's slack), round 2 FAIL at a6bf2e4f (B2 open), round 3 PASS at 6634e809 (`reviews/wave-3b.md`) | `/reviewer` over 008-31 and 008-29 as integrated, the landing gate. | `reviews/wave-3b.md` committed. |
| 008-33 repair of `reviews/wave-3b.md` | done: landed in 0.1.192 (9af8fc8b); round 2 FAIL at a6bf2e4f left B2 to 008-34 | B1's product fix by the coordinator (d0bdc1a3); the real-OpenCode barrier test, `stopGone()`'s deadline evidence and the timeline tests by a worker; then a narrow re-review. | Each test discriminates; the OpenCode suites green. |
| 008-34 B2's last repair and a narrow third look | done: round 3 PASS at 6634e809; landed in 0.1.192 (9af8fc8b) | Without OpenCode's dispose line the e2e estimates no deadline of dispose's and never retries; the review's paired tests. Candidate renumbered 0.1.192 (main at 0.1.190). | Round 3 PASS at 6634e809, then rebase, re-version, re-gate. |
| 008-35 re-review of `cand/0.1.192`'s shared files | done: PASS at 63289a86, 0 findings; superseded by 0.1.191 landing first | `/reviewer`, process step 6: only the version places and bundles are shared with main's code since 008-32; version, build drift, range-diff against round 3, key format 10. | `reviews/wave-3b.md` Round 4 with a verdict on 63289a86. |
| 008-36 re-review of `cand/0.1.192` on 0.1.191 | done: PASS at 8942d0fe, 0 findings; 0.1.192 landed as 9af8fc8b | `/reviewer`, process step 6 again: 007's 0.1.191 landed after 008-35; candidate rebuilt at 8942d0fe, shared files are again only version places and bundles. | `reviews/wave-3b.md` Round 5 with a verdict on 8942d0fe. |
| 008-37 re-check of defect 5 with a real model | done: defect 5 fixed with gpt-6-luna on 0.1.192 (037-s4c, 037-s4d: one continuation, no second, `FAIL -> PASS` with the next prompt); `run` stores once (037-s3); no new defect (`lessons.md`, 008-37) | `/worker`, proof as 008-30: with 0.1.192 installed, a Cezar-shaped `serve` session whose continuation's own edit flips a check gets no second continuation, and the news reaches the model with the next prompt; `run` still stores news once. | A dated `lessons.md` section answering both with evidence; nothing left running. |

### Wave 4: after shipping (008-39's brief in `specifications/008-opencode-adapter/tasks/wave-4.md`; 008-38 and 008-40 to 008-42 not yet briefed, none blocking)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 008-39 quality pass over spec 008 | done (`quality/2026-10.md`: 0 drop candidates, rows 008-40 to 008-42, slices 1 and 8 widened 009-29 and 009-28, slice 6 amended the spec) | `/quality`, survey of `f4609121..9af8fc8b` in the OpenCode adapter (brief `tasks/wave-4.md`). | `quality/2026-10.md` committed; findings become rows or drop candidates. |
