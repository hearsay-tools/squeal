# Probes for `import-shared-closure.md` (row 018-79)

Throwaway. Nothing here is product code or a test. Run on 2026-12-05 between
00:05Z and 00:20Z on this host (load 1.4 to 6.9). No daemon was started or
stopped anywhere, no test ran, and nothing was written to the Squawk checkout:
its store was opened with `node:sqlite` `readOnly: true`, and its git objects
and daemon logs were only read.

## Inputs

- Squawk's store, `~/projects/cezar/.git/squeal/store.sqlite`, read-only. It is
  live: worktrees keep writing `test_files` rows, so the counts move between
  snapshots (see "Two snapshots" below).
- The export of CI run 47440609716 at `cbeda929`:
  `git -C ~/projects/cezar cat-file blob abe62474206e3cde0d7fc8624d1b9202a01d00ef`
  (8,337,308 bytes gzipped; 2,259 test files, 39,553 results; written by
  Squeal 0.1.641, key format 21).
- The tree of `cbeda929` (`git ls-tree -r`) and of worktree `93a1b1e0`
  (`git ls-files -s`, HEAD `ad0fcf76`, clean).
- Squeal source at `8ee8243bde` (this branch), run through the main checkout's
  `node_modules/.bin/tsx`. `git diff squeal--v0.1.751 HEAD` is empty for
  `src/core/store`, `src/core/keys`, `src/core/shared`,
  `src/core/status/imports.ts` and `src/core/scheduler/keying.ts`, so the code
  is the code Squawk's 0.1.751 daemons ran.

## Steps

1. `OUT=<tmp>/snap.json EXPORT=<tmp>/export.json node gather.mjs`: for every
   exported file, the shared `test_files` row (list, `updated_by`,
   `updated_at`), the key worktree `93a1b1e0` (row `a642c3a8b5295c19`) holds,
   the key the importer `0df31283` (row `e56f14cc4de7aa24`) holds, and the
   `import_files` row of import `2f1b05aa66f82b8f`; the shared observed maps,
   both worktrees' environment hashes and descriptors, `93a1b1e0`'s stat-cache
   hashes and revisions, and the `cbeda929` tree.
2. `SNAP=<tmp>/snap.json SCRATCH=<tmp>/scratch OUT=<tmp>/result.json tsx rekey.ts`
   (about 90 s). It creates a scratch store with `openStore` under `<tmp>`,
   copies the environments, the worktree's environment hashes and the observed
   maps into it, then for each candidate list writes that list as each file's
   `test_files` row and calls the real `rekeyFiles` with `cbeda929`'s blobs.
   - **Target.** The key `93a1b1e0`'s daemon computes at `cbeda929`. Its list
     lives only in the daemon's memory (`test_file_keys` keeps the key alone),
     so the probe reconstructs it: a list counts as the worktree's own when,
     assembled as `Keying.#assemble` does (base list, the worktree's own
     `declaredFor`, the shared observed entries) and keyed over the
     worktree's present content with the export's `keyParts`, it reproduces
     the key the worktree holds now. Bases tried: the shared row, the export's
     list. The reproduced list, assembled over `cbeda929`'s tree, gives the
     target.
   - **Counts.** Per candidate, among the 930 files the import left at CI's
     key (114 `e2e`, 816 `server`): files re-keyed, files whose re-key equals
     the target ("current"), files re-keyed to another key.
3. `result-2026-12-05T0017Z.json` is step 2's output on the second snapshot.

## Two snapshots

| | snapshot 1 (00:08Z) | snapshot 2 (00:17Z, the file's numbers) |
|---|---|---|
| shared rows of the 930 written after the import (23:00:07Z) | 902 | 902 |
| targets reconstructed | 923 | 911 |
| today's rule over the rows then: current | 756 (0 e2e, 756 server) | 680 (0 e2e, 680 server) |
| (a) own list: current | 872 (114, 758) | 872 (114, 758) |
| (a') CLI list: current / other key | 872 / 3 | 799 / 3 |
| (b) commit list: current / other key | 704 / 223 | 704 / 223 |
| (d) union: current / other key | 872 / 55 | 847 / 80 |

Between the two, worktrees `e1dcce2b` and `8ec7369a` rewrote the `server` rows
(00:16Z). Only the candidates that read the shared rows moved.

## Cleanup

`<tmp>` was this task's scratch directory; the scratch store and the two JSON
snapshots (110 MB each) were deleted after the run. No daemon ran in it.
