# Wave 26: a CI import re-keys whatever worktree last walked a file (row 018-79)

The human, 2026-12-05 (task a038f446): "Start that row with a new coordinator (Opus) to fix both browser and server test imports." Coordinator 8803279f.

## 018-79 research: import-shared-closure

Shape: research. Outcome: one findings file that lets the coordinator amend D11 and brief the slice.

Read: `docs/vision.md` principle 2, `docs/styleguide.md`, spec 018 D3, D5, D10, D11, D14 and `status.md` (2026-11-21 lines on rows 018-70 and 018-74), `reviews/wave-5.md` B1, row 018-79 in `docs/board/active/018-ci-and-shared-results.md`, then the topic `import-shared-closure` in `research/README.md`, which holds the questions and the rules.

Starting seams: `src/core/store/transfer-rekey.ts` (`rekeyFiles`), `src/core/shared/reader.ts` (`#take`, the second import), `src/core/shared/look-again.ts`, `src/core/status/imports.ts` (`reasonOf`), the daemon's key index (`declaredFor`, `setClosure`) and `src/core/store/repos/test-files.ts`.

Owns: `research/import-shared-closure.md`, `research/probes/import-shared-closure/`. Touch nothing else: no product code, no board, no spec text.

Evidence rules: Squawk's store (`~/projects/cezar/.git/squeal/store.sqlite`) read-only through `node:sqlite` with `readOnly: true`; the export of `cbeda929`: `git -C ~/projects/cezar cat-file blob abe62474206e3cde0d7fc8624d1b9202a01d00ef | gunzip`. Never write there, stop no daemon, run no test and start no daemon in its worktrees. No full suite; any direct vitest run gets `timeout 600`. Commit no home paths (write `~`).

Done when: the findings file answers the five questions, each finding tagged (`verified by experiment`, `read in source code`, `inferred`) at a named commit, with the per-candidate counts over the 930 files, and is committed on your branch.

Use /researcher.
