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

### Wave 36: fifth slice, Wave D: proof in Squeal and Squawk (spec D43; proposals, each repository's CI change needs the human; after Waves 33 to 35 are released; coordinator ee5e5c6c)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 018-96 propose `ci select` on Squawk pull requests in shadow, the `0.1.788` pin and `!` E2E inputs (D43 item 2) | proposed: draft PR hearsay-tools/squawk#5265 (CI 48747494345 green); the human 2026-12-11 pointed to its automated review, fixes are row `018-101`; report `research/ci-select-squawk-proposal.md` (worker 71287594, claude opus high) | A draft pull request in `hearsay-tools/squawk`: Squeal action pinned to `0.1.788`, D43's negated E2E `inputs`, a pull-request job that plans with `ci select` and reports its difference from `scripts/test-changed.mjs` without changing what runs; replacement, `ci record --select` and carry-forward written as gated next steps; report `research/ci-select-squawk-proposal.md`. | The draft pull request is open with a local plan comparison and its own CI result reported; merged only on the human's word. |

### Wave 37: the human's answers on Wave 36 (2026-12-11; brief `specifications/018-ci-and-shared-results/tasks/wave-37.md`; coordinator ee5e5c6c)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 018-101 address the automated review on draft PR hearsay-tools/squawk#5265 (D43 item 2) | proposed, awaiting the human's review: draft PR hearsay-tools/squawk#5265 at `9440a0d4` (CI 48763777906 green), review thread answered and left for the owner to resolve; note in `research/ci-select-squawk-proposal.md` (worker 20ddc560, claude opus medium) | Branch `ci/squeal-select-shadow` only: the shadow script handles a full fallback plan with no project list and keeps selective projects beside a full one; the description fills Squawk's template. | Both fixes pushed with tests, review thread answered, CI result reported; merged only on the human's word. |

### Wave 44: composable GitHub Actions (the human 2026-12-12; D45-D48; `tasks/wave-44.md`; coordinator 4750628d)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 018-112 select | running (7c139cf2) | D45, `select/` | One plan and five outputs; full fallback is not empty. |
| 018-113 record | running (5de1aa0f) | D46, `record/` | Vitest shards consume that plan; failure exits unchanged; full and selected parts stay separate. |
| 018-114 export | running (53451532) | D47, `export/` | Only full parts reach export; only a fresh result uploads. |
| 018-115 publish | running (df9821c1) | D48, `publish/` | Only trusted events publish, without running a project's tests or install. |
| 018-116 action recipes | running (9fd85c6e) | D45-D48, README and tested handoff | Working selection and full publication recipes show the required guard and least permissions. |
