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

## 018-79 slice: each worktree re-keys an import over its own list, and again when that list changes

Shape: slice. The human chose option A of `research/import-shared-closure.md` (2026-12-05). Read spec 018 D3, D5, D11 and D14 as amended 2026-12-05, `status.md`'s 2026-12-05 line, the findings file (Q1 to Q5, above all "Design sketch" and the tests), `reviews/wave-5.md` B1. Outcome: a worktree at an export's commit reads every file current from the import that its own list proves, whichever worktree imported first or walked the file last.

1. `Rekeying` gains the list the re-keying worktree keys a file by. The daemon passes its index's list (`keys.index.closure(ref)`). `squeal import` with no daemon of this worktree passes the stored row with this worktree's declared inputs at the export's commit and the shared observed entries. `rekeyFiles` stops reading `store.testFiles` for the list; `proven` and `holdsEvery` (B1) stay as they are.
2. Each worktree's re-key is its own: record per worktree the key each imported file re-keyed to, or the reason it did not (list lacks an exported input, key unproven, environment). `servesHere` (`src/core/shared/served.ts`) stops treating another worktree's re-key as serving this one; the fetched results stay shared, results copied only to keys no row holds.
3. Keep the export beside its import (in the Squeal directory, pruned with the import). While a worktree holds an import of its start point, a change of an imported file's list (a walk, a dormant wake, refinement) re-keys that file from the kept export, outside the hook path. Remove 018-70's second import (`reader.ts` `#take`, `look-again.ts` `closuresStored`); keep its tests' meaning (a file whose closure gained a path reads current after refinement).
4. Status (`reasonOf`, `src/core/status/imports.ts`): a file whose environment D10 finds equal and whose re-key was refused for this worktree's list reads "closure list differs"; a blocking environment still reads "environment differs" with the difference named.

Starting seam: `src/core/store/transfer-rekey.ts`; first edit: add the list to `Rekeying` and make the two-worktree test below fail for the right reason.

Owns: `src/core/store/transfer-*.ts`, `src/core/shared/`, `src/core/status/imports.ts`, `src/core/status/import-lines.ts`, `src/cli/import.ts`, the scheduler hook that reports a changed list, the store table or meta rows the per-worktree record needs, and their tests. Leave `docs/`, `package.json`, `plugins/*/dist` and key format files alone; no `KEY_FORMAT_VERSION` raise.

Done when, each new test failing at the branch base where it says so:
- Two worktrees on one store; B's branch deletes a file matched by declared inputs and stores its list; A at the export commit imports, and the file reads current in A (fails today).
- B imports first (equal environments, same start point); A still reads the file current (fails today).
- B1 kept: A's own list lacks an input the export read; the file stays at CI's key and status reads "closure list differs".
- After the import A walks the file and its list gains an exported path; the file re-keys and reads current with no second fetch (018-70's race; 018-74's case).
- `squeal import` with no daemon, stored row lacking a declared input; a daemon started afterwards reads the file current.
- Status: a D10-equal environment with a refused list reads "closure list differs"; a blocking environment still reads "environment differs" with its difference.
- Concurrency: two worktrees import one export at once, and a walk lands between a re-key's list read and its write; each worktree ends at its own key.
- `test/keys/key-format.test.ts` passes; if the row adds store calls on a hook path, `test/harness/work-per-call.test.ts` passes.
- Lint and typecheck pass; `squeal status --wait 60000 <changed paths>` read before finishing; any direct vitest run under `timeout 600`; no full suite; no `pnpm run build` in the worker tree.
- Benchmark (coordinator, after integration): `@ff` paired with 0.1.753.

Final message: commits, the tests that prove each point, decisions the spec did not settle (record per worktree or per list hash, where the export is kept), type and schema changes.

Use /worker.

## 018-79 repair (review `reviews/0.1.754.md`: FAIL, B1 and B2), two workers in parallel on candidate 6148b6c65

Every repair: test first (the regression fails at 6148b6c65); read `squeal status --wait 60000 <changed paths>` before finishing; direct vitest runs under `timeout 600`; no full suite; no `pnpm run build`; touched runtime tests also on Node 22.19. Final message: commits, tests, decisions, type and schema changes.

### R1 (B1): an older daemon reads a new import as it reads its own

Contract (the coordinator, 2026-12-05): `import_files` keeps its 0.1.753 meaning, the key, environment and list the importing worktree stored its results at, so a 0.1.753 status reader sharing the store reads a new import exactly as it reads one 0.1.753 made. The export's own key, environment and list go to an additive table or columns that 0.1.753 does not read. The per-worktree record (`import_rekeys`) stays; the candidate's status overlays this worktree's row on top. Regression: the 0.1.753 `readImports` source (from tag `squeal--v0.1.753`, kept as a test fixture or read through `git show` in the test) and the candidate reader over one store: a D10-tolerated environment difference, and two worktrees with different lists; the old reader reports the importer's file current, as 0.1.753 would. Owns: `src/core/store/transfer-rows.ts`, `transfer-rekeys.ts`, `transfer-import-slices.ts`, `src/core/store/imports.ts`, `src/core/status/imports.ts`, `import-lines.ts`, their tests and a new compatibility test. Leave `src/core/shared/` and `transfer-kept.ts` to R2.

### R2 (B2, S1, S2): a pruned or damaged kept export is fetched again

When this worktree's own held import has no valid kept export (pruned by the eight-export limit, or bytes that fail the hash), the reader treats the candidate as not served: it fetches that ref again, keeps it, makes it the current import and processes changed lists; offline stays bounded as today. S1: a failed or interrupted keep leaves no `.partial` beyond the retention bound (clean this writer's partial in `finally`; remove abandoned partials older than a bound, never a live writer's). S2: refuse an `exports` path that is a symlink (no write outside the Squeal directory). Regression: a reader integration test imports C, evicts its kept export through a ninth export, restarts with a fuller list, and the file reads current from C without running it; the same with a corrupted kept file; a failed rename leaves no partial; a symlinked `exports` writes nothing outside. Owns: `src/core/shared/rekey-here.ts`, `reader.ts`, `src/core/store/transfer-kept.ts`, their tests. Leave R1's files alone.

Use /worker.

## 018-79 repair R3 (re-review `reviews/0.1.754-r2.md`: B1 continues; the human, 2026-12-05: "B: one more repair round")

Shape: repair, on candidate a44687d80. One owner for the rule (the reviewer's input): **an `import_files` row, once written, never changes its key, environment or list.** A worktree whose successful re-key lands a file at a destination other than the one its import id's row holds records it under another import identity, with its own `imports` row and `import_files` rows, so every stored result's import id names a row that holds its destination, and a 0.1.753 status reader reads each worktree's adopted pass as current.

Constraints: the identity is stable for an equal destination projection (re-importing the same export over the same lists reuses it; a later list change that returns to an earlier destination reuses that one); the number of identities per export is bounded (name the bound and what happens past it); results stay add-only and keep the import id of their first writer; the kept export, `import_exported_files` and `import_rekeys` stay shared per export; the new status reader still overlays this worktree's own re-key; served/held logic (`served.ts`, `rekey-here.ts`) treats all identities of one export as that export; import pruning removes them together.

Tests, each failing at a44687d80: with the 0.1.753 reader fixture (`test/status/fixtures/imports-0.1.753.ts`), A imports over the export's list and B over a larger list holding every exported input, in both orders, and both A's and B's adopted passes read current in the old and the new reader; a list change in A after both imports keeps B current in the old reader; the same export imported again by A over the same list adds no identity; the bound. Keep wave-5 B1, key format and hook-path budgets unchanged.

Owns: `src/core/store/transfer-*.ts`, `src/core/store/imports.ts`, `src/core/shared/served.ts`, `src/core/shared/rekey-here.ts`, `src/core/shared/reader.ts`, `src/core/status/imports.ts`, `src/core/status/import-lines.ts`, the import prune, their tests. Rules as for R1 and R2; final message as there.

Use /worker.

## 018-79 proof: the Squawk check, before and after (released 0.1.754)

Shape: research (proof). Outcome: per-project counts (`e2e`, `server`, every other project) of test files current from a CI import in a worktree at a Squawk main commit with a CI export, while another worktree of the same clone, on a branch that deletes a declared input (as branch `5f7377907` deleted `packages/web/e2e/fixtures/{appearance-action-proof,settings-mounted-proof}.md`) or based before a file main has, has written its closure lists; once with Squeal 0.1.753 and once with 0.1.754, same clone setup, same export.

Rules: the Squawk checkout (`~/projects/cezar`) is evidence only: read its git objects, store (read-only) and config; never write there, stop none of its daemons, start nothing in its worktrees. Work in a clone under your own `$TMPDIR` (its own git directory, so its own store), with `origin` pointing at GitHub so the reader fetches `refs/squeal/<sha>`; pin each Squeal version by its released plugin (`squeal--v0.1.753`, `squeal--v0.1.754`), never this repository's working tree. Run as few tests as the setup needs (a lookup-only start, `squeal status --full --json` for the counts); read the load before each step and stop at a one-minute load above the CPU count; no browser test run on this host. Stop every daemon you start and delete the clone before you finish. If the setup cannot be made on this host within about two hours, write what blocked it and stop.

Owns: `research/import-shared-closure-proof.md`, `research/probes/import-shared-closure-proof/`. Nothing else.

Done when: the findings file gives both versions' counts per project, the commit and export used, what the second worktree's branch lacks, and every deviation from this setup; committed on your branch.

Use /researcher.
