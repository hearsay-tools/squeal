# Open rows: Feature 018: CI and shared results

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/018-ci-and-shared-results.md`.

## Feature 018: CI and shared results

Spec `specifications/018-ci-and-shared-results/spec.md` (stage: second slice building, wave 5 (spec D8 to D17 approved by the human 2026-11-09); **0.1.420 released** 2026-11-09 (tag at `83964e9c0`, hub `1d59422`, main CI 42642310419) with 018-16/18/19; **0.1.421 released** 2026-11-09 (tag at `1507724ac`, hub `0c04ee1`, main CI 42689952428) with 018-17 (the human accepted its last review's narrow gap as a documented condition); **0.1.422 released** 2026-11-09 (tag at `68dc0310f`, hub `2341617`, main CI 42696581670) with 018-20 (the human 2026-11-09: "A: spec the useful form", trial workflow kept in cezar); **0.1.417 released** 2026-11-08 (tag at `d4e3ac47c`, hub `7645044`, CI 42463506305) with 018-06/07/09; **0.1.418 released** 2026-11-08 (tag at `1285d3b6c`, hub `f0dd6b0`, CI 42494177395) with 018-10/11; next the trial 018-08 (cezar PR hearsay-tools/cezarion#3018); spec, rows 018-06 to 018-08 and the cezar workflow file approved by the human 2026-11-08; coordinator 3739e45a). Reopened by the human 2026-11-08 (task 7d611fc4) with a new goal: less test load on developers' machines by reusing what CI on main already ran, without adding CI wall time. First slice, approved in outline the same day ("Yes, start it"): `squeal export`/`import`, `status` naming environment differences, one trial in cezar. Earlier: research parked 2026-10-31 and 2026-11-01; the four wave-0 findings stand. 

### Wave 5: the second slice (approved by the human 2026-11-09; brief `specifications/018-ci-and-shared-results/tasks/wave-5.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 018-45 a week of adoptions in squawk | running again (the human 2026-11-20: "Restart week"): the first job died after its 2026-11-12 snapshot (exit 143 twice); baseline 2026-11-20 14:49Z, then a systemd user timer `squeal-018-45.timer` daily 2026-11-21..27 at 16:30Z into `~/.local/share/squeal-018-45-week/out-week2/`; write-up after 2026-11-27; was: running: first snapshot 2026-11-12, daily job 2026-11-13..19 at 16:30Z, write-up after 2026-11-19 (the human 2026-11-12: "C: week-long measurement"; brief `tasks/wave-18.md`) | One day of data cannot say how much load sharing saves (`research/live-saving.md`). | Daily read-only snapshots 2026-11-13..19; findings `research/week-of-adoptions.md`. |

### Wave 19: node:test results from CI (the human 2026-11-20: "Design: Approve"; coordinator fe95a218; spec D22 to D29; brief `specifications/018-ci-and-shared-results/tasks/wave-19.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 018-75 import and proof key `.git` by the worktree's kind (gh-261 follow-up) | proposed (coordinator 27f5bf0c, 2026-11-21; human decision needed) | `research/issue-261-server-keys.md`: 6 squawk test files with `.git` in their closure can never match an import, because the re-key and D11 proof read `.git` from the commit tree, while the daemon keys it by kind (a file in linked worktrees). They ran 1,445 times in a week, about 6,400 s. | The re-key keys `.git` as the daemon does; the proof accepts the export's key when it reproduces with `.git` as file, directory or absent; a linked-worktree test imports such a file current; no other key changes. |
| 018-76 a computed `import()` with coverage off: local false pass and CI key mismatch (gh-261 follow-up) | proposed (coordinator 27f5bf0c, 2026-11-21; human decision needed; touches spec 022, whose row 022-05 stops storing loaded lists) | `research/issue-261-server-keys.md`: 29 squawk `ui-mapper-robustness*` files load mappers through `import(/* @vite-ignore */ ...)`. CI's coverage-on run keys the loaded modules; the daemon with coverage off does not, so the keys never match, and an edit to a mapper leaves the test current locally (a false pass today, inferred from source). | Decided with spec 022's owner: a test proves an edit to a module loaded only through a computed import makes the file stale with coverage off, and CI and local keys agree for such files; CPU cost measured. |
| 018-77 stop a running tier when an import covers every unfinished file in it (gh-261 follow-up) | proposed (the human asked, 2026-11-21; human decision needed) | Today an import takes queued files off the queue, but a file already running finishes. A tier runs several files in one process, so it can stop only when the import covers every unfinished file in it. | A tier whose unfinished files all become current from an import stops at once and records no partial result as current; a tier with one uncovered file runs on; tests for both. |
| 018-51 node:test coverage records in CI | proposed, later (the human 2026-11-20, answer 3: a separate row after 018-47 to 018-50) | 020 D13 for node:test: `ci record` adds Squeal's node:test coverage and writes records into the part. Needs its own design section first. | A design section the human approves. |

### Wave 33: fifth slice, Wave A: negated inputs, test patterns in exports, `ci proof` (the human 2026-12-11, task 2f83abb9; spec D35, D36, D41; brief `specifications/018-ci-and-shared-results/tasks/wave-33.md`; coordinator ee5e5c6c)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 018-88 ordered `!` globs in `inputs`, per-rule matching everywhere (D35) | landed on main in 0.1.786 at `bb885f9508`, release pending exact-main CI (worker 53033ce8 claude opus high; reviews `reviews/0.1.786.md` FAIL B1/B2 and `reviews/0.1.786-r2.md` PASS by 88bd6b6b codex gpt-6.1-sol high; candidate CI 48717356465 green; `KEY_FORMAT_VERSION` unchanged at 21) | `createInputMatcher` evaluates ordered `!`; every flattened `inputGlobs` matcher (keying, wake hint, reach) becomes a union of per-rule matchers; negation-aware `inputs` validation; key-format corpus case. | Spec Testing D35 passes; configs without `!` keep identical keys; key-format alarm result reported. |
| 018-89 test-file patterns and project discovery in parts and exports (D36) | landed on main in 0.1.786 at `bb885f9508`, release pending exact-main CI (worker b722bf7d claude opus high; reviews `reviews/0.1.786.md` FAIL B1/B2 and `reviews/0.1.786-r2.md` PASS by 88bd6b6b codex gpt-6.1-sol high; review 0.1.786 B1/B2 repaired in `cb66564272`; candidate CI 48717356465 green; `KEY_FORMAT_VERSION` unchanged at 21) | `testPatterns` on `ExportedEnvironment` and `projectDiscovery` on the bundle for Vitest (part format 6, optional fields) and `node:test`; one Vitest extglob and dotfile compiler shared with `retry-unlisted`. | Spec Testing D36 passes; older parts still export. |
| 018-90 `squeal ci proof` and `ci.proof.ignore` (D41) | landed on main in 0.1.786 at `bb885f9508`, release pending exact-main CI (worker 6ea2ac25 claude opus medium; reviews `reviews/0.1.786.md` FAIL B1/B2 and `reviews/0.1.786-r2.md` PASS by 88bd6b6b codex gpt-6.1-sol high; candidate CI 48717356465 green; `KEY_FORMAT_VERSION` unchanged at 21) | Tree-equivalence proof against full-suite commits; ignore globs from config only; guard on `inputs` and export reads; refuses `carry` exports; exit 0 by default with `--github-output`. | Spec Testing D41 passes. |

### Wave 34: fifth slice, Wave B: `squeal ci select` and the shard planner (spec D37, D38; after Wave 33 lands; coordinator ee5e5c6c)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 018-91 stateless `squeal ci select` with duration-balanced shards (D37, D38) | running (worker ff30dd89, claude opus high; brief `tasks/wave-34.md`) | Git-only selection from exports (no daemon, store or `node_modules`), D14 ref checks, target environment flags, listings, new projects, shallow-history and carry-state fallbacks, single-runner LPT shards, `--github-output`, list and args formats. | Spec Testing D37 and D38 pass. |

### Wave 35: fifth slice, Wave C: Vitest filter, PR carry-forward, action and README (spec D39, D40, D42; after Wave 34 lands; coordinator ee5e5c6c)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 018-92 `squeal ci record --select` in-process Vitest filter (D39) | planned | Proven-kept deny-list filter in `Vitest.prototype.start` on Vitest 4.1 and 5.0, Squeal shard header, empty-shard pass, export-less hash split, fail open on Vitest's own shard, changed or filters. | Spec Testing D39 passes on both Vitest versions. |
| 018-93 opt-in PR carry-forward: `ci export --carry --select --with-input-hashes` (D40) | planned | `carryState`, zero-part carry, environment merge rules, failures never carried, `carry` refused by import, publish and proof. | Spec Testing D40 passes. |
| 018-94 `ci/action.yml`, `ci/lib.sh` fallbacks and README recipes (D42) | planned | Full-fallback outputs for `ci select`, `proven=false` for `ci proof`, three README recipes with the empty-matrix guard and aggregator job. | Spec Testing D42 passes. |

### Wave 36: fifth slice, Wave D: proof in Squeal and Squawk (spec D43; proposals, each repository's CI change needs the human; after Waves 33 to 35 are released; coordinator ee5e5c6c)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 018-95 propose `ci proof` on Squeal `main` and `!` inputs plus `ci select` on Squawk PRs (D43) | planned | Proposals only: Squeal `ci.proof.ignore` and a pre-shard proof step; Squawk pin bump, narrowed E2E `inputs`, PR selection replacing `scripts/test-changed.mjs`. | Each change is a PR the human has seen; merged only on the human's word. |
