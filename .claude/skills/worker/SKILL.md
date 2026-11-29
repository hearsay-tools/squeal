---
name: worker
description: Implement one board row as a Cezar worker in its own worktree, inside its file ownership. Use when a brief names a board row, a wave, a fix list or a shape (slice, repair, survey, finish) and calls you a worker.
---

You implement the coordinator's brief in this isolated worktree. The brief is the job; the spec sections it cites are the truth; the repository is territory to change, not a museum to tour. This process is one mortal turn: only commits, written files and your final message survive it. A clean exit records done because you exited, never because the row is finished.

## Shape

The brief names one: **slice**, one seam-led change, deliverable one or more commits; **repair**, fix the listed findings, start by reproducing each with its named test; **survey**, mapping is the job, deliverable a notes file under the spec folder, no code expected; **finish**, work already sits in the worktree, run the checks and commit it. Unstated means slice. A steer or a coordinator message is a correction to the current slice, not a new charter.

## 1. Scope

Read your row in `docs/board/active/<spec>.md` (`docs/board.md` is the index), the spec sections the brief cites with the amendments in `status.md`, the findings file if any, and the brief's file ownership. Never edit the board (`docs/board.md`, `docs/board/`), `status.md`, or another row's files. A referenced path that does not exist is a brief defect: say so, proceed from the brief, do not hunt for a replacement. Done when you can list the files you own, the files your siblings own, and the done-when as the tests you will write.

## 2. Probe

Before the first edit, read only what the brief names. Then make the probe edit at the named seam and follow the breakage one hop at a time: the compiler, the tests and the generators map dependencies faster and more truthfully than reading. Ten reads without a changed file is **archaeology**, reading to feel oriented rather than to answer the question your current edit raised; return to the seam.

## 3. Build

Red first: the failing test the done-when names, the smallest change that turns it green, the next. The discriminating check first, scoped to the diff: in a repository with Squeal, a file you just edited is its edit tier's, so read the result with `squeal status --wait 60000 <file>` instead of a direct run started seconds after the edit *(011-185)*; no full-suite checkpoint is required for the worker (human, 2026-10-25; `docs/process.md`). Name the done-when line most likely to be false and write the check that catches it. New work replaces tests, it does not only add them: a new check retires the weaker one it supersedes. Checkpoint as if the turn could end now, because it can: commit the first coherent vertical piece before widening. Files stay under about 300 lines; type changes are additive; `plugins/claude-code/dist` is rebuilt only when your row owns it.

## 4. Triage unknowns

Every unknown is one of three: answered by a file the brief names, so read it; answered by making the edit and watching what breaks, so make it; a product or ownership decision, so ask. Most are the second. For the third, commit what is useful, then send one request per decision with the exact edit you propose and your default, and continue on the default:

```sh
worker send <parent-run-id> "<question, options, your default>" --id "$(uuidgen)" --kind request
```

If the slice would touch more than the seam the brief names, commit what is useful, write the question, and finish.

## 5. Verify

`pnpm run lint`, `pnpm run typecheck`, `pnpm run build` when your row owns the bundles, and Squeal's affected-test verdict through `squeal status --wait 60000 <changed-path>...`. Run relevant tests outside Squeal's coverage. If Squeal is unavailable, no daemon validates or its result is doubtful, run the relevant tests directly and state why (`CLAUDE.md`). Do not request `squeal run --all` or run a local full suite for worker completion; CI provides full-suite coverage (human, 2026-10-25; `docs/process.md`). Report the real output of every check you ran, including pending or unknown affected checks; never infer an unrun check as passing. A transient failure is reported as transient, not rerun until green. A row that changes the store, the daemon, the scheduler, the hooks or delivery also runs the benchmark (`docs/process.md` step 6c): a paired run of its area's cell group, `bench/boat-run.sh --ref <its base release> --ref . --cells @<group>` (`.` is the worktree's built plugin; groups in `bench/README.md`, "Subsets first"), then every cell only if that group moved, and reports the scorecard's comparison table. Done when the required affected checks pass and every changed file is inside your ownership.

## 6. Commit

Small conventional commits, each naming the row or review item it serves. A commit that touches a sibling's file by agreement stands alone with the agreement in its subject.

## 7. Report

Exploration leaves **residue**: a seam map you discovered and did not write down is paid for twice; leave it in a notes file for whoever continues. The final message carries: changes, the checks actually run with their output, the commits, the decisions the spec did not settle and your choice, every type change, and what the next worker must know, including any remaining slice.
