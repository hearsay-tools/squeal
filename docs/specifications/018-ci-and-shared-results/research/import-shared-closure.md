# Import re-keying against the shared closure list (row 018-79)

Topic `import-shared-closure` (`research/README.md`), brief `tasks/wave-26.md`. Researcher task e9020a43, 2026-12-05. Source examined at `8ee8243bde`, which equals the released 0.1.751 that Squawk's daemons ran for every file read here (`git diff squeal--v0.1.751 HEAD` is empty for `src/core/store`, `keys`, `shared`, `status/imports.ts`, `scheduler/keying.ts`). Evidence: Squawk's store read-only, the export of CI run 47440609716 at `cbeda929` (blob `abe62474`), daemon logs, git objects. Probes: `probes/import-shared-closure/` (they run the real `rekeyFiles` in a scratch store). Squawk's store is live, so counts are from one snapshot (2026-12-05 00:17Z) unless named otherwise; the probe README shows a second snapshot 9 min earlier.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Which list keys a file; does a worktree at `cbeda929` key an `e2e` file with the deleted paths? | The daemon keys by an in-memory list: the stored shared row (at start) or its own walk, plus **its own** declared inputs and the shared observed entries. Only the key reaches `test_file_keys`. The re-key reads the shared row with **no** declared inputs of the importer. Yes: all 114 `e2e` keys of `93a1b1e0` reproduce only with its own declared inputs, which hold both `*-proof.md` files the shared rows lack. | read in source code; verified by experiment |
| 2 | Why the second import recovered none | It never ran: the importer was a dormant worktree whose revision was already refined. Had it run, it would have read the same shared rows, which only that worktree's own walk can replace, and a lookup-only start walks nothing. `93a1b1e0` never imports for itself: its import id equals the importer's. | verified from logs and store; read in source code |
| 3 | Candidates, counted over the 930 | (a) own list: **872 current**, 0 at a key the worktree does not hold. (a') CLI list: 799 current / 3 other. (b) commit list: 704 / 223. (d) union: 847 / 80. Today's rule: 0 at import time; 680 over the rows as they stand now. | verified by experiment |
| 4 | Status reason | Confirmed: `reasonOf` tests the environment before the closure. All 930 read "environment differs (only in fields an imported pass may differ in…)", while D10 finds no difference for `e2e` or `server`. They should read "closure list differs". | read in source code; verified by experiment |
| 5 | Recommendation | (a), applied by each worktree for itself, and applied again when that worktree's list of an imported file changes. Details below. | inferred from 1–4 |

## Q1. Mechanism

**The daemon's list (read in source code, 8ee8243bde).** At start, every path (`bootstrap.ts:160`, `:344`, `:389`, `:452`) calls `keys.setClosure({ paths: store.testFiles.get(ref).closure.paths }, saved = true)`. After a walk, `setClosure` takes the runner's closure (`revision.ts:374`, `refinement.ts:348`). Either way `Keying.#assemble` (`keying.ts:659-660`) keys `assembleClosure(base, this.#declared.for(path), [...observed, ...globbed])`, so **this worktree's** `inputs` globs over **its own** files always enter its key. `storeClosures` (`revision.ts:406-423`) writes that assembled list back to `test_files` only for files the worktree walked, with `INSERT OR REPLACE` (`test-files.ts:43`), one row per (project, path) for every worktree. `test_file_keys` holds key, revision and pending state, no list. So the list a worktree keys by exists only in its daemon's memory (`keys.index.closure(ref)`).

**The re-key's list.** `rekeyFiles` (`transfer-rekey.ts:97-110`) takes the shared row, adds the shared observed entries, adds **no** declared inputs (`assembleClosure(..., [], observed)`), and skips the file unless that list holds every exported path (B1). The row carries its writer's declared inputs, taken from the writer's tree.

**Squawk, verified from the store.** `e2e` declares `packages/web/e2e/fixtures/**` and `packages/web/src/**` among its inputs (Squawk's `squeal.config.json`), so an `e2e` list is mostly declared inputs. All 114 shared `e2e` rows lack exactly `packages/web/e2e/fixtures/appearance-action-proof.md` and `settings-mounted-proof.md`; their writer is worktree row `e1dcce2b` (task `d4d557d4`), whose branch is based on `cbeda929` and deletes those two files (`git diff $(merge-base) HEAD -- packages/web/e2e/fixtures`: 2 files deleted). `server` rows lack 9 to 218 exported paths, written by branches that move code (`e1dcce2b`, `8ec7369a`, `9c4a4c60` and others). The rows flip within minutes: 902 of the 930 rows were rewritten after the import, and `8ec7369a` rewrote the `server` rows again at 00:16Z.

| project | file | shared row lacks | `updated_by` | key `93a1b1e0` holds | CI's key |
|---|---|---|---|---|---|
| e2e | `activity.e2e.ts` | the 2 `*-proof.md` | `e1dcce2b` | `6856cad6` (rev 12) | `3878e68b` |
| e2e | `agent-browser-tabs.e2e.ts` | the 2 `*-proof.md` | `e1dcce2b` | `f68f3e22` | `793726a6` |
| server | `boot.test.ts` | 18 paths, e.g. `delegation/process-liveness.ts` | `8ec7369a` | `32fc949b` (rev 1) | `316fe31f` |
| server | `cli-dispatch-plugins.test.ts` | 218 paths, e.g. `config.ts` | `8ec7369a` | `ba927741` | `7389f996` |

**Does a worktree at `cbeda929` key an `e2e` file with the deleted paths? Yes (verified by experiment).** The probe reproduces the key `93a1b1e0` holds for each file at its present content, over candidate lists. For `e2e`, 114 of 114 reproduce with the shared row plus its own declared inputs, and 0 with the shared row alone. Its own tree holds the two `.md` files, so its keys hold them; the re-key's list does not, and B1 refuses every file.

**Adjacent finding (verified by experiment, not this row's scope).** A worktree that starts from stored lists keys a file by another branch's list until it walks the file. 39 `server` files of `93a1b1e0` are keyed, at `cbeda929`, by a list that lacks paths CI's run read at the same commit. For example, at snapshot 1 its key for `boot.test.ts` reproduced over a list lacking 14 of them, so a change to one of those paths would not make a local result stale. That exposure exists today for local and inherited results; B1 keeps the import from adding to it.

## Q2. Why the second import does not help

**When it runs (read in source code).** `#take` (`reader.ts:355-372`) reads the latest revision and `isRefined` before the first import. If that revision was refined already, it returns. Otherwise it waits for `closuresStored` and imports the same bundle again; `rekeyFiles` again reads the shared rows.

**What happened (verified from the log and the store).** Import `2f1b05aa` was made by worktree row `e56f14cc` (task `0df31283`, HEAD `cbeda929`, clean). Its daemon started dormant at 22:59:43Z ("dormant listing: 2285 test files"), stored revision 1 at 23:00:00Z, and logged one line at 23:00:12Z: "imported 1234 results from CI run 47440609716 … at cbeda929". No "imported N more results … over revision" line follows. `dormantLookup` commits its revision as refined (`bootstrap.ts:418`) before the reader ran, so the second import was skipped.

**Why it would not have helped anyway (read in source code).** The second import reads the shared rows again. A worktree replaces a row only for a file it walks (`refinement.ts:345-356`). A lookup-only or dormant start walks no file, and a row written by another branch's worktree stays until someone walks again. Row 018-70 closes only the race where this worktree's own refinement is about to write the row.

**Why `93a1b1e0` did not import for itself (verified by experiment).** `importIdHere` hashes the export file with the worktree's environment hashes (`served.ts:80-91`). Both worktrees hold equal hashes for all 7 projects, and both compute id `2f1b05aa66f82b8f`, so `servesHere` returns true at its first test (`served.ts:55`). The store holds one import of `cbeda929`. One worktree's re-key stands for every worktree in equal environments.

## Q3. Candidates

Counted with the real `rekeyFiles` in a scratch store, `cbeda929`'s blobs, and `93a1b1e0`'s environment hashes. D10 finds no difference for any of the 7 projects (`importDifferences` = `[]`). Target: the key `93a1b1e0` computes at `cbeda929`, reconstructed for 911 of the 930. "Current" means the re-key equals the target. "Other" means the file was re-keyed, but to a key this worktree does not hold: a dead row, not a wrong pass.

| candidate | e2e current | server current | other key | all 2,259 files: re-keyed / current | rekeyFiles time |
|---|---|---|---|---|---|
| today, at the import (23:00Z, `import_files`) | 0 | 0 | 0 | — | — |
| today, over the rows as they stand at 00:17Z | 0 | 680 | 3 | 2,006 / 1,995 | 1.6 s |
| (a) the worktree's own list (daemon index) | **114** | **758** | **0** | 2,199 / 2,199 | 1.7 s |
| (a') CLI, no daemon: shared row + own declared inputs over the commit + observed | 114 | 685 | 3 | 2,131 / 2,120 | 1.6 s |
| (b) the export's list + declared inputs over the commit's tree | 114 | 590 | 223 | 2,256 / 1,952 | 1.8 s |
| (c) re-key later | (a)'s 872 now; up to 927 once `93a1b1e0` walks the 39 files B1 holds back (inferred: all except the 3 `.git` files) | | 0 | — | per changed file |
| (d) row 018-74's union | 114 | 733 | 80 | 2,256 / 2,168 | 1.7 s |

The 58 of the 930 that (a) leaves out: 39 because the worktree's own list lacks an exported path (B1, the adjacent finding above); 3 whose exported key does not reproduce because `.git` is in the closure (row 018-75); 16 whose own list the probe could not reconstruct after the 00:16Z row rewrite (4 at snapshot 1).

**Each candidate.**

- **(a) Own list.** It is the daemon's key by construction (verified: 2,199 of 2,199 re-keys are current). It keeps B1, with `holdsEvery` against the own list. It costs no new rows, and CPU equals today's. The reader runs inside the daemon, which holds `keys.index.closure(ref)`. It does not move keys or `KEY_FORMAT_VERSION`: only which list the import compares against changes. Alone it has a gap: the re-key is the importer's, and `servesHere` gives it to every worktree in equal environments. Had the importer been `d4d557d4` (same start point, `cbeda929`), its own `e2e` lists would lack the two fixtures, and `93a1b1e0` would again read 0 of 114. Without a daemon (`squeal import`), (a') is the list a daemon starting now would assemble (`bootstrap.ts:160`).
- **(b) Commit list.** It equals a worktree's key only when that worktree walked at the commit. Stored and borrowed lists differ, which gave 223 dead keys here. It keeps B1, since the list contains the export's.
- **(c) Re-key later.** This is a trigger, not a list: it needs (a)'s or (b)'s list. Each worktree re-keys a held import of its start point for itself, when the import lands and when its list or key of an imported file changes. It needs the export's per-file closure, `keyParts`, key and observed entries after the import: keep the fetched file (8.3 MB gzipped for Squawk, one per start point, pruned with its import) or a table of them. Rows: results are copied only to keys no row holds (`addResults` skips held keys), so worktrees with equal lists share them. It subsumes 018-70's second import.
- **(d) Union.** It is right only when the worktree's list equals stored ∪ exported (018-74's race). Here 80 `server` files went to keys no worktree held. It needs B1's four pinned cases redesigned (row 018-74).

## Q4. Status

Confirmed (read in source code, `status/imports.ts:135-145`): `reasonOf` returns `"environment"` whenever the worktree's hash differs from the hash the import recorded for the file. A file the import did not re-key keeps the export's hash (`transfer-rows.ts:160-166`), so every such file counts as an environment difference. `environmentOf` then names only blocking differences. For the 930, D10 finds none (verified: `importDifferences` = `[]` for `e2e` and `server`), so `--full` prints "930 environment differs (only in fields an imported pass may differ in, but the import kept the export's keys)" (`import-lines.ts:40-41`, `:94-97`). The default line is silent because `named` is empty (`import-lines.ts:84`). These files should read **closure list differs**: the environment re-keys, and the list is what refused them. The fix: count `environment` only when `rekeyedHash(file's environment, here)` is `null`, and otherwise fall through to the closure test. Under (a) the closure test should use the reason the worktree's own re-key recorded, not the shared row's hash. A `.git` file (unproven key) also falls to the closure reason, until row 018-75.

## Q5. Recommendation

**(a), applied by each worktree for itself, with (c)'s trigger.** It is the only candidate whose re-keys all equal a key the worktree holds: 872 of 930 here, against 0 at the import and 680 over today's rows. It keeps B1 unchanged. It moves no key.

Design sketch for the slice:

1. `Rekeying` gains `closure(ref)`, the list the re-keying worktree keys the file by. The daemon passes `keys.index.closure(ref)?.paths`. `squeal import` with no daemon of this worktree passes the stored row assembled with this worktree's declared inputs over the export commit and the shared observed entries (a'). `rekeyFiles` stops reading `store.testFiles` for the list. `holdsEvery` and `proven` are unchanged.
2. Each worktree's re-key is its own. The import keeps the exported results at CI's key and records, per worktree, the key it re-keyed each file to, or why it did not: list lacks an exported path, key unproven, environment. `servesHere` stops treating another worktree's re-key as serving this one; the results fetch stays shared.
3. The trigger: while a worktree holds an import of its start point, a key change of an imported file (`setClosure` after a walk, a dormant wake, refinement) re-keys that file from the kept export. This replaces 018-70's second import. Its tests keep their meaning: a file whose closure gained a path reads current after refinement.
4. Status: the order fix above.

Proposed D11 wording, replacing its last sentence: "It also re-keys only when the list this worktree keys the file by contains every input of the exported closure, observed files and listings included (2026-11-09, review wave-5 B1). That list is the worktree's own: its daemon's, or, for `squeal import` with no daemon, the stored list with this worktree's declared inputs at the export's commit and the shared observed entries. It is never a list another worktree stored. Each worktree re-keys an import of its start point for itself, when the import lands and again when its list of an imported file changes (row 018-79; replaces 018-70's second import)."

Tests that prove it, each failing at `8ee8243bde` where marked:

- Two worktrees, one store. B's branch deletes a file matched by declared inputs and stores the list. A, at the export commit, imports, and its file reads current. Fails today.
- The importer is B (same environments, same start point). A still reads the file current. Fails today.
- B1 kept: A's own list lacks an input the export read. The file stays at CI's key, and status reads "closure list differs".
- After the import, A walks a file, and its list gains an exported path. The file re-keys and reads current without a second fetch. Covers 018-70's race and 018-74's case.
- `squeal import` with no daemon, stored row lacking a declared input: a daemon started afterwards reads the file current.
- Status: a D10-equal environment with a refused list reads "closure list differs"; a blocking environment still reads "environment differs" with the difference named.
- Concurrency: two worktrees import the same export at once, and a walk lands between the re-key's list read and its write. Each worktree ends at its own key.
- `test/keys/key-format.test.ts` passes with no format raise.

Effect on other rows: 018-74 (union) is superseded. Its race closes through the trigger, and (d) makes dead keys (80 here). 018-75 (`.git`) stays, since 3 of the 930 need it. 018-70's second import is replaced by the trigger.

**Question for the human.** CI's results for a test file count in your worktree only when your worktree's own record of what that test reads covers everything CI's run read. Today Squeal checks a single record that every worktree shares and the last one to look overwrites. Should each worktree check its own record instead, and check again whenever its record changes? Example: a branch deleted two fixture files under `packages/web/e2e/fixtures/`, and every other worktree lost all 114 browser specs from CI. With its own record, a worktree on main gets all 114, plus 758 more server files here. Cost: each fetched CI export, 8.3 MB for Squawk, stays on disk per main commit, so a worktree can re-check later without downloading it again. Results are copied only where two worktrees' records differ. No new way for a wrong pass: the "covers everything CI read" rule stays.

## Open questions

- Is a re-key record per worktree, or per distinct list hash? The second shares rows across worktrees with equal lists, but status needs a per-worktree view. The slice decides.
- The adjacent finding: 39 files of `93a1b1e0` keyed by lists lacking paths their test reads at the same commit. Whether a dormant wake walks them, and when, was not determined: the probe read keys and could not watch walks.
- The `.git` files (3 here) need row 018-75 under any candidate.
- Counts are from one live store. The rows flip within minutes, so the 680 for today's rule is one moment's number. 0 is the number the import actually got.

## Sources

- Source at `8ee8243bde`: `src/core/store/transfer-rekey.ts`, `transfer-rows.ts`, `transfer-import-slices.ts`, `repos/test-files.ts`; `src/core/scheduler/keying.ts`, `bootstrap.ts`, `revision.ts`, `refinement.ts`; `src/core/shared/reader.ts`, `look-again.ts`, `served.ts`; `src/core/status/imports.ts`, `import-lines.ts`.
- Squawk store `~/projects/cezar/.git/squeal/store.sqlite` (read-only): tables `imports`, `import_files`, `test_files`, `test_file_keys`, `worktree_environment_hashes`, `environments`, `meta`, `revisions`, `file_hashes`.
- Squawk daemon log `~/projects/cezar/.git/squeal/logs/daemon-e56f14cc4de7aa24.log`, lines 2315-2325 and 2405-2450.
- Export blob `abe62474206e3cde0d7fc8624d1b9202a01d00ef` in `~/projects/cezar`; trees of `cbeda929` and of worktrees `93a1b1e0`, `d4d557d4`.
- Spec 018 D3, D5, D10, D11, D14; `reviews/wave-5.md` B1; `status.md` 2026-11-21 lines on 018-70 and 018-74; board row 018-79.
- Probes: `probes/import-shared-closure/gather.mjs`, `rekey.ts`, `result-2026-12-05T0017Z.json`, README.
