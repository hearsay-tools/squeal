# Row 011-489 W1 notes: the walk that wrote the shared list

Worker 02915abb, 2026-12-05. Brief: `../wave-151.md` W1. Review 011-487-0.1.756 S1. Decision (a) by coordinator ac734b45, 2026-12-05 (request 1b81ecec).

## 1. The window opens, and holds a false pass for an aliased import

`test/scheduler/borrowed-list-moved-key.test.ts`: two git worktrees on one store, the real scheduler, Vitest adapter and keying.

1. A (main) runs `T` while `src/x` has no file: key K0, and a walk at K0.
2. B adds `src/x.js` after its start; its walk of `T` resolves it and writes the shared list (`src/x.js`, the snapshot path, `T`).
3. B deletes `src/x.js`, and its refinement is held at its first runner call (`runner.invalidate`). `batch.ts` has already re-keyed `T` over the shared list and committed: B's key is K0 again, and the list still names `src/x.js`.
4. Main gains `src/x.ts` exporting `x = 2`, which fails `T`. A starts lookup-only.

Before the fix, the rule read the walk at B's current key, which is K0's walk.

- Relative import (`import("../src/x")`): K0's walk is `[["test/t.test.ts",[],["src/x"]]]`. Vite keeps an unresolved relative specifier as its path (`depToPath`), so the walk names `src/x`. It is absent here, so the rule returned `resolved-target-absent` and A walked. That was a refusal by accident, not proof of the writer.
- Aliased import (`import("@x/x")`, Vite `resolve.alias`): an unresolved alias is a bare id to the walk (`depToPath` returns `null`), so K0's walk names no path at all. The rule proved B's list, and A held K0's pass, `current`, with no walk. Vitest on A's tree fails. On main the test fails with: `walked (held: K0, pass, current): expected +0 to be 1`.

The window is not only a race. It stays open for as long as B's refinement waits after the commit: a dormant runner, or a daemon stopped between the batch commit and the refinement.

## 2. The brief's lead (match the walk to the list by content) does not hold

`walk-match.ts`, read only: the store through `node:sqlite` `readOnly: true`, `git worktree list`, and `stat()` of paths in each worktree root. It looks at every keyed Vitest file of every live worktree whose shared list names a path absent there (snapshot and listing paths aside) and whose writer's walk, at the writer's current key, passes the 011-487 rule. For each absent listed path it asks how that path relates to the walk.

| store | pairs proven today with an absent path | every absent path explained by the walk (named, a loose resolution candidate, or a `package.json`) | an absent path left unexplained |
|---|---|---|---|
| Squeal (13 worktrees) | 1,469 | 24 | 1,445 |
| Squawk (36 worktrees) | 30,411 | 0 | 30,411 |

An earlier run on Squeal's store, with more worktrees live, gave 5,371 of 5,424 unexplained.

The unexplained paths are postcss and deno config probes (`test/fixtures/.postcssrc.*`, `test/deno.jsonc`), lockfiles, observed runtime paths, and plain source files from other branches (`src/cli/code-gate-durations.ts`; on Squawk mostly `packages/**/*.{ts,mjs,js}`). The core cannot tell these apart from the `src/x.js` that a false walk misses. A content match would therefore refuse almost every list the rule proves today.

The other direction always holds: every path a writer's walk names is in its list (31,880 of 31,880). It holds for the false walk too, though, so it proves nothing.

No stored data tied a walk to a list:
- `test_files` holds no key or revision.
- Walks at a key are first-come (`ON CONFLICT DO NOTHING`).
- `test_file_keys.pending` and `revision` carry no marker.
- Timestamps would be inference.

## 3. The fix: the list records the walk that wrote it

The coordinator chose option (a).

- **Table** `test_file_list_walks (project, path, key, list_hash, recorded_at)`, primary key `(project, path)`, `STRICT, WITHOUT ROWID`, in `src/core/store/list-walks.ts`. It is additive: made by the first write, no `user_version` raise (011 C7), no key reads it, outside `IMPORT_GRAPH_TABLES`, as `test_file_closure_paths` is.
- **Write.** `storeClosures` (`revision.ts`) hands `recordImportGraph` the lists it just wrote. For each walk it records, the list written in the same transaction goes into `writeImportGraph`'s `lists`. The row holds the key the walk is stored at and a sha256 of the list as `test_files.closure_paths` stores it (its JSON).
- **Rollback.** The table is made with `CREATE TABLE` after a `sqlite_master` check, never remembered per connection, so a rolled-back transaction leaves no stale belief that it exists.
- **Read.** `listTrust` reads the walk at the recorded key only when `list_hash` equals the hash of the stored list. No row, another hash, or a pruned walk gives `NO_WRITER_WALK`. The writer-key lookup (`test_file_keys` of `updated_by`) is gone, and so is `ListTrust`'s `writer` argument (two call sites in `bootstrap.ts`).
- **Prune.** The walk prune after a test file's walk keeps the walk the row names, so a later walk of the file with no list write (`import-rewalk.ts`) does not take away the list's proof. One extra walk is kept per test file at most.

What this refuses, all of it safely:
- a list written by a release before this row (no row);
- a list rewritten since without a walk, with other contents (another hash);
- a list whose recorded walk was pruned.

A list rewritten without a walk but with equal contents keeps its row: the recorded walk produced exactly that list.

## 4. One-time cost: walks at the first lookup-only start after release

Stores written before this row hold no rows. So every list that names an absent path, and that the rule proves today, is walked once. The same probe counts these per worktree (`firstStart`, `perStart`):

| store | worktrees | per first start: min / median / max | sum |
|---|---|---|---|
| Squeal (`walk-match-squeal-2026-12-05T1412Z.json`) | 13 | 62 / 117 / 118 | 1,469 |
| Squawk (`walk-match-squawk-2026-12-05T1413Z.json`) | 36 | 43 / 889 / 1,629 | 30,411 |

These are upper bounds per worktree. Lists are shared: the first worktree to walk a file writes a list with its row, and a later worktree's start finds it proven, when the walk's targets exist there. At row 011-487's 12 ms a file (inferred, not measured here), Squawk's median first start walks about 11 s more, and its largest about 20 s more.

After that, starts read recorded walks as today. Not measured: how often a walkless list write with other contents (a cache-served closure while shut, row 025-42) leaves a list without a recorded walk in steady state.

## 5. Tests

- `borrowed-list-moved-key.test.ts`, the done-when test:
  - alias case: red on main, green with the fix;
  - relative case: green both ways;
  - both cases assert the real scheduler records B's list at B's key.
- `proven-walks-rule.test.ts`, on a real store:
  - a list written with its walk is proven;
  - an earlier release's write (no row) is refused;
  - a list rewritten with another hash is refused;
  - a recorded walk outlives a later walk with no list write, and once pruned the list is refused.
- Mutation checks:
  - dropping the prune's keep clause fails the last case;
  - on main, the writer-key lookup fails the alias case.

## Benchmark (coordinator ac734b45, process step 6c)

`bench/boat-run.sh --ref squeal--v0.1.757 --ref . --cells @scheduler` from the candidate `66dc236de1` (released unchanged as 0.1.758), one boat.dev sandbox (AMD EPYC, 4 vCPU), three runs per cell and version, alternated: `bench/results/2026-12-05-0.1.757-vs-0.1.758-default-AMD-EPYC-2/` (the `-2` suffix: row 018-82's pair of the same label is the directory without it). Correctness PASS in every cell.

| cell | 0.1.757 | 0.1.758 | Δ |
|---|---:|---:|---|
| ref | 92 (92–92) | 87 (82–89) | −5: two runs logged 2 store lock holds over 250 ms (longest 328 ms), none for 0.1.757; Commands −8 (`squeal impact` 0.3 → 0.4 s, noise) |
| size-l | 66 (47–81) | 72 (65–78) | +6, noise |
| wt-3 | 71 (62–87) | 75 (72–82) | +4, noise |
| load-50 | 89 (87–92) | 89 (87–92) | 0 |

No cell drops by 15 points or more, so no rerun (step 6c). The `@worktrees` cells keep every worktree at one commit, so no list names an absent path and the one-time first-start walks do not show here; their cost is the read-only estimate in section 4.
