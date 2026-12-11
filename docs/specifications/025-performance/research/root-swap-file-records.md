# Released code: a root ancestor swapped and restored during a walk, plain file list

**Yes. On released 0.1.799 a closure list that names only files is affected: the next start walks 0 times, keeps the old key and reads the old pass current, where its control walks once, keys differently and reads it stale. Same counts and verdicts on Node 26.13.0 and Node 22.19.0, both swap modes, three runs each.**

Brief: the coordinator's question on review `../reviews/025-58-r4.md` B1. Examined: main `75048da471` (0.1.799 code plus docs). Experiment: `probes/root-swap-file-records/zz-probe-root-swap.test.ts`, real scheduler and store, synthetic runner boundary (as in the review and in `released-walk-provenance.md`). No product code changed.

## Result

Closure list `[test/a.test.ts, src/a.ts]`, no directory entry. K1 is the seeded pass's key, K2 a walk's key after the install change. Per Node: Node 26.13.0 K1 `3131485c…0666`, K2 `ce8ddcf0…e535`; Node 22.19.0 K1 `500c6117…97ce`, K2 `b27c9617…5135` (full keys in `results-node*.txt`). Each cell held in all three runs on its Node.

| Case | Node | Raced start | Next start | Control (package-view rows deleted) | Verdict |
|---|---|---|---|---|---|
| `none`: no race | 26, 22 | 1 walk, K2, stale | 1 walk, K2, stale | 1 walk, K2, stale | matches |
| `in-place`: `src/a.ts` edited and restored inside the walk | 26, 22 | 1 walk, K1, current | 1 walk, K2, stale | 1 walk, K2, stale | matches (row 025-65 guards it) |
| `directory`: root's parent renamed aside, plain directory stand-in, restored | 26, 22 | 1 walk, K1, current | **0 walks, K1, current** | 1 walk, K2, stale | **affected** |
| `symlink`: root's parent renamed aside, symlink to another tree, restored | 26, 22 | 1 walk, K1, current | **0 walks, K1, current** | 1 walk, K2, stale | **affected** |

In both swap modes the raced walk read the stand-in (`imports: ["ext"]`), one package-view row was written, no own-walk row existed (`test_file_own_walks` not created), and the identities of the root, `src/`, `test/`, `src/a.ts` and `test/a.test.ts` (mtimeNs, ctimeNs, inode, size) were equal before and after the swap. Verified by experiment, Node 26.13.0 and 22.19.0, main `75048da471`.

## Exact steps

1. `packagesRepo()`: root `<holder>/main`, where `<holder>` is the fixture's temporary directory; assert `realpathSync(root) === root`. `installGraph(root)`: pnpm install, direct `ext@1` and `ext2@1`, `ext@1` depending on `ext2@1`. `src/a.ts` = `import "ext";\nimport "ext2";\n`.
2. The runner's `closure` returns paths `[T, SRC]` and the packages it reads from `<root>/src/a.ts` (`packagesIn`). Lookup-only policy; environment packages emptied.
3. Age every file and directory under the root except `.git` (mtime and atime 60 s back). Start with `requestFullSuite`: a pass at K1. Close.
4. `installGraph(root, true)`: only direct `ext2` moves to v2. Age again. This start must walk (the install moved the view).
5. Inside the first walk's `closure`, synchronously: record the identities above; `renameSync(<holder>, <holder>-park)`; then either `mkdir <holder>/main/src` and write `src/a.ts` = `import "ext";\n` (directory mode), or `symlinkSync(<alternate>, <holder>)` where `<alternate>/main/src/a.ts` holds those bytes (symlink mode). Read the imports (`ext` alone: the same resolved closure as K1). `rmSync(<holder>)`, `renameSync(<holder>-park, <holder>)`, record the identities again. Close. Nothing is aged after this step.
6. Next start with a failing runner: record walks, key, current. Close.
7. Delete only `test_file_list_package_views`; start again with a failing runner: the control.

`in-place` replaces step 5's swap with writing `src/a.ts` = `import "ext";\n` and writing the original bytes back. `none` skips step 5.

## Why, with tags

- The touch that guards the in-place case is a stat change on a listed path. `reconcile` deletes every stored record naming a path whose stat moved with an unchanged hash (`touchedUnchanged`, `forgetTouched`, `src/core/scheduler/keying.ts:375-395`; wired to `forgetListsNaming` at `bootstrap.ts:101`). `sameStat` compares mtime, ctime, size and inode of that path only (`src/core/hash/stat-cache.ts:17-21`). Read in source code at `75048da471`; the in-place row confirms it by experiment.
- The root swap moves no listed path's stat: it renames and restores the root's parent, so only `<holder>` and its own parent change. No record holds an identity of anything above the root. Verified by experiment (identities equal) and read in source code (the stat cache keys root-relative paths).
- The package record's view is computed from the stat cache's hashes at write time (`walkViews`, `src/core/scheduler/walk-view.ts:44-60`; `storeClosures`, `src/core/scheduler/revision.ts:501`), not from the bytes the runner read. The cache never saw the stand-in's bytes, so the stored view equals the view of the restored tree and the next start attaches the raced packages without a walk (`storedClosures`, `src/core/store/list-packages.ts:120-143`: packages attached when `view === row.view`). Read in source code; the 0-walk next start confirms it.
- Own-walk records (row 025-49) play no part here: the list names no absent path, so it proves itself by row 011-487's rule and no own-walk row is written. Verified by experiment (table absent after the raced start).
- A live daemon's watcher would not report the swap as a change to `src/a.ts` either, since the original files are never written. Inferred, not tested: no real watcher or feed ran in this probe.

## Scope and limits

- Synthetic runner: the probe's `closure` reads the file itself, synchronously, while the stand-in exists. Whether a real runner (vitest, node:test) can be made to read through such a window was not tested. Not determined.
- Only `ext`/`ext2` package views were exercised. A plain list proven by a stored walk at its key (row 023-46, `released-walk-provenance.md` P5b) was not run with a root swap; by the same reasoning (no listed stat moves) it is inferred to be affected as well.
- Linux, one filesystem (the host's temporary directory). Mounts and other filesystems not tested.
- The swap needs a process that can rename the worktree's parent directory during a walk and restore it before the walk ends. How often this happens in practice is not determined.

## Recommendation for Squeal

The 025-58-r4 B1 repair must cover released file-list records too, not only directory listing views: the same root-resolution window reaches row 025-59 package views on 0.1.799 with no directory listing involved. A regression for that repair should include the `directory` and `symlink` cases here with their deleted-package controls, and keep `in-place` as the existing guard. How to close it (record the root's resolution, or decline reuse where it is not guarded) is the coordinator's design; not designed here.

## Sources

- Source at `75048da471`: `src/core/scheduler/{keying,bootstrap,walk-view,revision}.ts`, `src/core/store/list-packages.ts`, `src/core/hash/stat-cache.ts`.
- Review `../reviews/025-58-r4.md` (B1 construction), `released-walk-provenance.md` (P1 plain-file construction).
- Probe and raw output: `probes/root-swap-file-records/` (`results-node26.txt`, `results-node22.txt`).
