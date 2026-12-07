# Hybrid impact CLI and `/squeal:impact` skill (row 015-133)

Researcher, 2026-12-07, 14:55Z to 16:30Z. Brief: `impact-skill-brief.md`. Squeal source read and run at `8a2a9def5` (0.1.776); the stores were last written by daemons up to 0.1.774. Store copies (`store.sqlite*`, `code.sqlite*` with `-wal` and `-shm`) taken 15:00Z into `/tmp`; no live store or daemon was opened. Worktrees read for bytes only: squeal `282d7e4d` at `0330ac714`, cezar `27aa2cc4` at `59a5983f4`. Probes and outputs: `probes/impact-skill/` (README there). Host: 16 vCPUs, one-minute load 1.8 to 7.8 during timings, stated per number.

**Units.** *Window*: the kept edits `squeal impact` reads (watch revisions where HEAD did not move, paths this worktree has): squeal 350 edits from 2026-10-07, re-running 365,441 s; cezar 530 from 2026-10-14, 249,974 s (125 manual-group test files left out). *Claim*: a gateway's `editSeconds` in `squeal impact --json`. *Cut*: removing import edges in every stored test and setup walk while keeping every other route (other imports, setup, declared inputs, runtime reads, child loads); *saved* is the window seconds no longer re-run. The probe's base equals the product's window total within 0.06% (squeal) and 1.7% (cezar; the cause is not determined, likely paths the product's `isSource` skips, such as test files another test imports). *Stale coverage*: both repositories set `coverage.enabled: false` on 2026-11-20 and 11-21 (squeal `54a0100a9`), so no record exists at current keys; the newest record at any key covers 1,784 of 2,720 squeal and 2,011 of 2,178 cezar test files (recorded 2026-11-09 to 11-29). It is a proxy, labelled as such.

## Questions answered

| # | Answer | Tag |
|---|---|---|
| 1 | Single-path claims rank real savings poorly (Spearman 0.47 squeal, 0.41 cezar over the top 100 gateways). 51 and 52 of 100 save under a tenth of their claim; 13 and 15 save more than claimed. Top claims `run-store.testkit.ts` 10.4% and `plugin/runtime.ts` 6.9% save 0.0%; `run-database.ts` claims 1.8% and saves 11.6% | verified by experiment |
| 2 | Walks, setup walks, durations, edits, observed maps and declared inputs suffice for exact cuts; per-name imports and current coverage are missing. `squeal impact` takes 9 to 15 s on these stores, 45% of it per-pair classification; a lean read takes 1.5 to 4.6 s and a cut 34 to 403 ms | verified by experiment, read in source code |
| 3 | Keep the store and graph readers (about 1,000 lines); replace the single-path layer and remove the advice text (about 1,500 lines). The only in-repo consumer of `--json` reads time and memory only | read in source code |
| 4 | A setup-shaped skill works if the CLI gives facts plus a cut query: check stale, coverage and window first, rank by cut, split by coverage, then read code for feasibility | verified by experiment (walkthrough on both stores); workflow inferred |
| 5 | Jest and pytest store no walks; observed reads, child processes and dynamic imports cannot be cut by imports; coverage is off in both repositories; edits of removed worktrees are lost (015-123). Eight decisions listed | read in source code, verified by experiment |

## 1. Single-path attribution against multi-path cuts

`pairs.ts` gives each (file, test file) pair one path, the strongest, and `importPair` takes the *last* barrel or helper on one shortest chain as its gateway. `gateways.ts` sums pairs per gateway. A test reached by three chains is charged to one gateway, and cutting that gateway leaves the other two. *read in source code.*

| Repository | Gateway (kind) | Claim | Edge cut | Node cut | Of the edge cut: uncalled / no record |
|---|---|---|---|---|---|
| squeal | `test/scheduler/vitest-harness.ts` (helper) | 9.2% | 4.4% | 5.3% | 0.4% / 3.5% |
| squeal | `test/cli/status-at-real-daemon.ts` (helper) | 7.0% | 1.5% | 1.5% | 0.1% / 1.3% |
| squeal | `src/core/store/prune.ts` (transitive) | 4.3% | **6.3%** | 6.3% | 2.5% / 3.9% |
| squeal | `test/scheduler/catch-up-fixture.ts` (helper) | 3.8% | **0.0%** | 1.4% | 0 / 0 |
| squeal | `src/core/daemon/daemon.ts` (transitive), claim rank 21 | 1.3% | 3.8% | 5.1% | 0.8% / 2.8% |
| cezar | `runs/run-store.testkit.ts` (helper) | 10.4% | **0.0%** | 0.0% | 0 / 0 |
| cezar | `features/conversations/boot.testkit.ts` (helper) | 7.7% | 2.3% | 2.5% | 1.5% / 0.8% |
| cezar | `workflows/worker-wait-core.testkit.ts` (helper) | 7.4% | 2.1% | 6.3% | 0.0% / 0.9% |
| cezar | `plugin/runtime.ts` (barrel) | 6.9% | **0.0%** | 0.3% | 0 / 0 |
| cezar | `web/vitest.setup.ts` (setup) | 2.8% | 0.0% | 0.0% | the edits were of the setup file itself |
| cezar | `runs/run-database.ts` (transitive), claim rank 14 | 1.8% | **11.6%** | 13.9% | 1.6% / 5.2% |
| cezar | `web/src/routes.tsx` (transitive), claim rank 17 | 1.4% | 4.1% | 4.4% | 3.1% / 0.7% |

Shares are of the window's re-run seconds; the rest of each edge cut is tests whose stale record says they call the file. *verified by experiment* (`cut.ts`, loads 2.9 and 2.9; `out/cut-*.json`).

- **By kind, all gateways of a kind cut at once.** Cezar barrels: 22 gateways claim 13.2%, cutting all of them saves 1.9%. Helpers: 69.7% claimed, 28.6% saved. Transitive hubs: 28.9% claimed, 44.4% saved. Squeal (after Wave 28 removed its barrels): barrels 1.2% claimed, 0.0% saved; helpers 52.6% claimed, 22.9% saved; hubs 65.3% claimed, 39.9% saved. *verified by experiment.* Claims of the top 100 gateways sum to 104% of the window: they are not additive.
- **Last helper wins.** `squeal impact src/core/store/prune-imports.ts` lists "test helper through `test/scheduler/repo.ts`: 125 test files", yet that chain passes `prune.ts`; cutting `repo.ts`'s edge saves 0.0% and cutting `prune.ts -> prune-imports.ts` saves 6.3%. *verified by experiment.*
- **The best three cuts together.** Squeal: `prune.ts -> prune-imports.ts`, the `vitest-harness.ts` edges, the `daemon.ts` hub edges: 14.5%, of which 3.7% in tests whose stale record shows no call and 10.2% with no record. Cezar: `run-database.ts -> {report-rows, run-database-migrations, run-database-version}.ts`, the `routes.tsx` route imports, `task-session-client.testkit.ts`: 18.0% (6.0% uncalled, 7.0% no record). An edge cut is an upper bound: whether the importer can drop the import is a code question. *verified by experiment; feasibility not determined.*
- **Cross-checks.** `~/projects/notes/projects/cezar/barrel-exports-test-selection.md` (cezar `f6ea4808e`): removing every runtime re-export with name-level re-imports saves 1.2% of re-run seconds while `squeal impact` labels 10% as barrel. My edge cut without re-imports bounds it at 1.9%. Agrees. `squeal-test-rerun-cost.md` (2026-11-14): cutting the named helper for the 8 worst files stopped 0 to 10% of their tests, and issue #183 freed 18% where 88% was shown. Agrees with 52 of 100 gateways under a tenth of their claim. That note's 60% "called" (one coverage run, 2026-11-14) is consistent with the large called share of most cuts here. *read in notes; agreement inferred.*

## 2. Data, gaps and read cost

| Fact | Where (squeal / cezar rows) | Runner limits |
|---|---|---|
| Keys per worktree | `test_file_keys` (33,030 / 100,792) | all |
| Closure, last writer | `test_files.closure_paths` (5,497 / 3,525) | all |
| Direct import edges per key | `test_file_imports` (29,227 / 29,110) | Vitest; node:test only when its static graph completes; none for Jest, pytest (`src/core/types/runner.ts` `imports`) |
| Setup and config walks | `environment_walks` (19 / 88) | Vitest |
| Seconds | `results` (2.1 M / 4.7 M) | all |
| Edits | `revisions` watch (1,007 / 2,076, 350 / 530 kept) | all; removed worktrees' edits lost (015-123, proposed) |
| Runtime reads, child loads, worker loads | `meta` `observed.` 13.2 / 9.4 MB, `observedDirect.` 6.1 / 3.3 MB, `observedModules.` 24.8 / 29.5 MB | merged across worktrees, never pruned |
| Called / loaded | `code.sqlite` `coverage` (3,446 / 3,996), none at current keys | Vitest, node:test; never pytest, never child processes |
| Loaded lists | `loaded_modules`, 0 rows (removed 2026-11-21, spec 022 D4) | |

Missing for exact advice: which names an importer takes from a barrel (a bypass that re-imports what is used); type-only edges; "called" while coverage is off. *read in source code and the copies.*

**Read cost.** `report.ts` runs the product's `readSnapshot` then `buildReport`. Squeal: 6.5 + 6.1 s (load 1.8), 7.5 + 6.5 s (load 5.0), named `prune-imports.ts` 2.8 + 9.0 s and 3.6 + 6.8 s (loads 5.1, 6.7). Cezar: 3.8 + 5.1 s (load 2.1), 5.5 + 6.4 s (load 7.5). The bench's `cmd.impact.s` reads 0.2 to 0.8 s on its small fixtures (`bench/results/2026-12-06-*`), so it does not show this. A CPU profile of squeal (`out/profile-squeal.txt`) puts self time in per-pair classification (`addPair` 13%, declared-input glob matching per pair 11%, `isHelperPath` 5%, chain walks 9%), SQL row reads 21%, garbage collection 6%, walk decoding 3%. *verified by experiment.* This answers 015-124's "where": the classification of every (file, test) pair, not the reads.

**The primitives.** `prim.mjs` reads the same facts with plain SQL and builds a path-to-tests index, five runs each: squeal 2.3 to 4.6 s (load 6.9 to 7.4), cezar 1.5 to 3.2 s (load 6.9 to 7.5); walk decoding 0.6 to 1.9 s, durations 0.3 to 1.8 s, the index 0.4 to 0.7 s. One edge cut over the window: 160 to 300 ms. In `cut.ts`, after an 8 s per-test build, each cut takes a median 34 to 197 ms on cezar and 93 to 403 ms on squeal (four runs each, load 2.9 to 9.3). *verified by experiment.*

## 3. What to keep in `src/core/reach/` and the CLI

- **Keep, facts:** `store/import-graph.ts` (159 lines), `stale.ts` (81), `window.ts` (62), `chains.ts` (106, BFS), `read.ts` (209), `called.ts` (70), `modules.ts` (85, barrel and types-only facts), `proposals.ts` (66), `named.ts` (84, paging), `report-types.ts` (217). About 1,140 lines.
- **Replace, single path:** `pairs.ts` (251: one strongest path and one gateway per pair), `analyze.ts` (282: sums by that path; `avoidable` counts uncalled seconds the cut cannot remove), `gateways.ts` (246), `entries.ts` (264: collapse by shared gateway). A multi-path form keeps, per pair, the set of route kinds that hold, and answers "what would this cut save" by a walk. About 1,040 lines.
- **Remove, advice text:** `suggest.ts` (180: `suggestionFor`, `secondGateway`, `siblingText`), `names.ts` sibling and helper-name rules (`isHelperPath`, `areSiblings`; keep `isModulePath`, `isConfigPath`), `adviceOf` in `gateways.ts`, and most of `cli/reach-format.ts` (252) and `reach-text.ts` (82). The table above shows their leads: "split `catch-up-fixture.ts`" and "split `run-store.testkit.ts`" save 0.0%. About 500 lines, plus the tests that pin texts (`test/reach/*`, 2,958 lines in all, `repairs.test.ts` and `round2.test.ts` mostly).
- **Compatibility.** `--json` is `v: 2` with documented fields (`plugins/claude-code/skills/squeal/references/commands.md` "squeal impact"). The bench reads only time and peak memory of `squeal impact --json` (`bench/run-cell.mjs` 7b, `summarize.mjs` `cmd.impact.s`); no other code in the repository reads its fields. `squeal reach` stays a hidden alias (D11, 2026-11-22). Removing `suggestion` and `note`, or changing `gateways` from claims to cuts, changes meaning: a `v: 3`, or v2 kept with additive fields. *read in source code.*

## 4. The skill workflow

`/squeal:setup` is the model: 4,998 bytes, mirrored for Claude Code, Codex runtime and Antigravity (`test/harness/setup-skill.test.ts` reads all three); Pi ships no setup skill. Walkthrough on both copies, from the CLI JSON only:

1. **Data quality first**, all in the JSON today: `history`; `stale` (cezar: 12 closures, 14 walks from other keys); `notRecorded` pairs (cezar 858); `absent` paths (2,892 cezar, 5,359 squeal); `coverage.on` false in both; the window's size and start; `leftOut` manual test files (cezar 125). Coverage on and `squeal warmup` cost one run of the whole suite (recorded 7,879 s squeal, 8,907 s cezar, serial) and about a tenth more CPU per later run (D10): ask before. Without it, go on and say "called unknown".
2. **"Why do edits re-run so much?"** Squeal: 1,044 s per edit, 13% of the suite. Its largest buckets cannot be cut by imports: broad runtime readers `test/daemon/*` 11%, `package.json` readers 4%, child-process `test/integration/*` 4%. Their lever is config (`checks` moment, `runtimeFiles`, narrowing `inputs`). Cezar: 472 s per edit, 5% of the suite; most of it is helpers and hubs.
3. **"Do barrels widen selection?"** No, in both: 0.0% and 1.9% when all barrels are cut.
4. **"Which 2 or 3 changes cut most?"** Rank candidate cuts by saved seconds (section 1), check the three together (non-additive), and split each by coverage: only the uncalled share is waste. Then read the importer's code to judge whether the edge can go (a lazy `import()` does not help: dynamic edges are walked).
5. **Weighing.** A config lever is exact: moving a group off the edit moment removes its tests' window seconds outright, and narrowing a declared input is a cut the CLI can compute (squeal `src/**/*.ts` for OpenCode tests: claim 2.7%, cut 1.5%). A refactor is an upper bound until coverage says who calls the file.
6. **Verify by asking the CLI again,** never by parsing TypeScript or querying SQLite: the skill names the cut, the CLI answers saved seconds, test files and coverage split; after the change lands, the daemon re-walks and `squeal impact` measures it.

*verified by experiment for the numbers; the workflow is inferred.*

## 5. Limits

- Jest and pytest store no walks: their pairs read `import`, unsplit, and no import cut applies. node:test gives edges only for a complete static graph. *read in source code.*
- Runtime reads and child-process loads are merged across worktrees and never pruned; an import change cannot remove them. Dynamic imports are edges. *read in source code.*
- Coverage is off in both repositories; records at older keys are a proxy. Coverage never sees child processes. *verified by experiment; read in source code.*
- Edits: the window is what revisions keep; edits of removed worktrees are lost (015-123). *read in the board.*
- Seconds are recorded on a loaded host; shares hold better than absolute seconds. A worktree sees only paths it has bytes for.

## Recommendation for Squeal

Replace the single-path gateways and advice text with deterministic multi-path facts and a cut query in the CLI, and put the judgment (which cut is feasible, refactor or config) in a `/squeal:impact` skill. Numbers: claims ranked real savings at rho 0.41 to 0.47; half the top 100 gateways save under a tenth of their claim; the best three real cuts save 14.5% (squeal) and 18.0% (cezar) of window seconds; a cut costs 34 to 403 ms; a lean facts read 1.5 to 4.6 s against 9 to 15 s today.

## Open questions for the human (D11 amendment)

1. Remove `suggestion`, `note` and `secondGateway` text from the CLI, or keep them one release beside the facts?
2. `--json`: `v: 3`, or `v: 2` with additive fields only?
3. Cut surface: flags on `squeal impact` (`--cut <from>[:<to>]`, `--without-input <glob>`, `--group <name>=<moment>`) or a subcommand; which cut kinds ship first.
4. May the CLI read the newest coverage record at any key, labelled stale, as 015-128 did for walks? It relaxes the "one rule" for this report only.
5. Skill harnesses: Claude Code, Codex, Antigravity, and Pi? Same 5,000-byte cap as setup?
6. May the skill propose `coverage.enabled` plus `squeal warmup` (one suite run), and only after asking?
7. Take 015-124 (read cost) into the trim, and raise 015-123 (lost edits)?
8. Terminal text: a short facts summary that points at `/squeal:impact`, or the current lists?

Not determined: whether each best edge cut is feasible in code (needs reading the importers), and the saving with current coverage.

## Sources

- Squeal `8a2a9def5`: `src/core/reach/*.ts`, `src/cli/reach*.ts`, `src/core/store/import-graph.ts`, `src/core/store/import-edges.ts`, `src/core/types/runner.ts`, `src/core/keys/observed.ts`, `src/core/store/repos/edits.ts`, `src/core/status/open.ts`, `bench/run-cell.mjs`, `bench/summarize.mjs`, `plugins/claude-code/skills/setup/SKILL.md`, `plugins/claude-code/skills/squeal/references/commands.md`, `test/harness/setup-skill.test.ts`.
- Spec 015 D11 and `status.md`; `research/edit-reach.md`; spec 022 D4; `docs/specifications/005-agent-adoption/tasks/wave-39.md`; board rows 015-123, 015-124.
- Notes: `~/projects/notes/projects/cezar/barrel-exports-test-selection.md`, `~/projects/notes/projects/cezar/squeal-test-rerun-cost.md`.
- Store copies of `~/projects/squeal/.git/squeal/` and `~/projects/cezar/.git/squeal/`, 2026-12-07 15:00Z; probes and outputs in `probes/impact-skill/`.
