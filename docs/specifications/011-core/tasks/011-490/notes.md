# Row 011-490 W2 notes: node:test stores its walk

Worker 2db6161e, 2026-12-05. Wave 151 W2 (`../wave-151.md`). Spec 011 C3 as amended 2026-12-05 (row 011-487), spec 015 D11. Commits: `4cb7adb819` (reproduction), `310cb98c4e` (fix), `200cb4696e` (format), the walk-reader tests after them.

## 1. Reproduction (fails on main)

`test/scheduler/borrowed-list-node-test.test.ts`, real node:test and Vitest adapters, a real store and git:

- the existing case, extended: after A's lookup-only start refuses B's borrowed list and walks `N`, a **second** lookup-only start of A walks nothing. On main it walked `[N]` again;
- a new case: A runs `N`, whose list names the absent candidate `nt/test/helper.mjs`; A's lookup-only start walks nothing. On main it walked `[N]`.

Both failed on `58a384bd7e` (`expected [ 'nt/test/n.test.mjs' ] to deeply equal []`) and pass with the fix. The existing assertion (B's borrowed list, whose walk resolved the helper absent here, is refused and `N` walked) still holds.

## 2. The fix: the brief's lead, no core change

`recordImportGraph` already stores the walk of any `RunnerClosure` that carries `imports`, at the key the closure was keyed with; `listTrust` finds it through the writer's key. Only Vitest gave `imports`. So the node:test adapter now gives them, and `proven-walks.ts`, `revision.ts` and `import-edges.ts` stay unchanged.

- `src/runners/js-graph/modules.ts` (shared with Jest; coordinator agreed 2026-12-05): `ModuleNode.dynamic`, the deps only an `import()` or a glob reaches; `ModuleTable.sha1(file)`, the sha1 of the bytes the cached parse read, kept in the parse cache entry, so it goes with the parse on `reparse` and `reset` and those stay unchanged.
- `src/runners/js-graph/graph.ts`: `Graph.imports(testFile)`, one `FileImports` per parsed module of the static closure: its sha1, its static and dynamic worktree imports, sorted. A leaf (JSON, an unreadable file) has no entry of its own; its importer names it. An absent candidate is in no entry. An unlisted file has an empty walk; the adapter's `closure` throws for it before.
- `src/runners/node-test/graph/index.ts`: `NodeTestGraph.imports`.
- `src/runners/node-test/adapter-project.ts`: `closure()` returns `imports` only when the static closure is complete.

Type changes, additive: `ModuleNode.dynamic`, `ModuleTable.sha1`, `Graph.imports`, `NodeTestGraph.imports`.

### Decisions the spec did not settle

1. **No walk for an incomplete closure.** A node:test file with a computed `import()` or an unparsable module is keyed by what its runs load (observed entries, spec 016 D4). Those paths are in its list and in no walk, so the rule would take an absent observed path as a candidate. It stores no walk and is walked at a start as before (`NO_WRITER_WALK`). Vitest stores walks with observed entries too; whether the rule should refuse an absent observed path is W1's (row 011-489) question, not changed here.
2. **A target imported both ways is static**, as Vitest's `static` holds every `import`/`export from`. `dynamic` holds the rest.
3. **Jest gives no walk.** It shares the graph but does not call `imports`; `test/runners/jest/adapter.test.ts` pins `closure.imports` undefined, and the Jest graph tests' exact closure lists pass unchanged.
4. **sha1 per parse.** The store drops `sha1` (`serializeImports`), but `FileImports` requires it and Vitest skips a file without one; it is hashed from the bytes the parse already read, one sha1 per parse.

## 3. The other readers of `test_file_imports` (coordinator condition 2)

`test/runners/node-test/walk-readers.test.ts`: one node:test project under a real daemon (`t.test.mjs` imports `src/a.mjs`, which imports `src/b.mjs`; `import("src/d.mjs")`). "Before" deletes the project's `test_file_imports` rows, as main stores none.

| reader | before | after |
|---|---|---|
| named selection (`selectNamedFiles`), a, b, d | `t.test.mjs` each | the same |
| wait promotion (`directImportersOf`) | a `[]`, b `[]`, d `[]` | a `[t]`, b `[]`, d `[t]`: **gain**, direct importers found |
| `squeal impact` a, b, d | route `import: 1 test file, 0.1 s`, no chain | the same test files, seconds and shares; route `direct through nt/test/t.test.mjs` with `chain: nt/test/t.test.mjs → nt/src/a.mjs` (b: `transitive through nt/src/a.mjs`, three-step chain; d: direct) |

Impact's printed lines change: no file lost, no new wording (Vitest files print these lines today). The JSON route kind moves from `import` to `direct`/`transitive` with `gateway` and `chain`, and the files list regroups: the `nt/src` folder group of a, b, d (kind `import`) becomes a group of a and d (direct) and b alone (transitive), `totalFiles` 6 → 7. The coordinator accepted this (2026-12-05, option A) for the human at landing. The test pins named selection equal, the promotion gain, and impact's route and chain lines before and after.

Named selection cannot lose a file: it unions the stored closures with the walk readers, and a walk visits only closure paths.

## 4. Squawk, read-only: node:test walks per lookup-only start

Method: `squawk-node-walks.ts`, output `squawk-node-walks-2026-12-05T1403Z.json`. Read only: Squawk's store (`node:sqlite`, `readOnly`), each worktree's `squeal.config.json`, `git worktree list`, `stat()` of listed paths, and the source files the node:test graph parses (the adapter's own static graph, `createNodeTestGraph`, run in-process over each root). No daemon was started or stopped; nothing was written but the output.

For each keyed node:test file whose stored list names a path absent on disk here (row 011-487's "no writer walk" class: walked at every lookup-only start today):

- **before**: walked;
- **after, the list as stored**: the writer's walk, built today in the writer's root, proves it unless the closure is incomplete (no walk), or the walk resolved a target absent here, or the writer's root is gone;
- **after, steady state**: the worktree's own list and walk, which its first walk after the release writes: only an incomplete closure is walked.

The writer's walk is built from its files today, not from the bytes it read when it wrote the list: an approximation.

36 worktrees hold node:test keys; 35 have lists naming an absent path.

| | walks per start, summed |
|---|---|
| before | **655** |
| after, lists as stored | **229** (104 writer resolved a target absent here, 83 incomplete closure, 42 writer's root gone) |
| after, steady state | **69** (incomplete closures only) |

Per worktree: the 20 worktrees on the current tree (160 to 162 node:test files) go from 20 to 23 walks to 2 or 3; the 12 older ones (50 files) from 16 to 13 as stored, 2 steady; two (154 files) from 19 to 15 as stored, 1 steady. At about 12 ms a file (row 011-487's inferred figure), 20 walks are about 0.24 s of a start, 2 about 0.02 s.

Counted differently from row 011-487's 457 (416 refused hits + 41 misses over 25 worktrees): this count takes every worktree with a HEAD (not only the 25 with an environment hash row) and every node:test list naming an absent path, hit or miss, without recomputing the start key.

## 5. Checks

- Node 26.13.0 and Node 22.19.0, `--maxWorkers=2`: `test/scheduler/borrowed-list-node-test.test.ts`, `test/runners/node-test/graph-imports.test.ts`, `test/runners/node-test/walk-readers.test.ts`, `test/runners/jest/adapter.test.ts`, `test/runners/jest/graph/graph.test.ts`, `test/harness/work-per-call.test.ts` pass (Node 26 also `test/scheduler/proven-walks-rule.test.ts`).
- Coordinator condition 3: the walk is written by `recordImportGraph` inside the scheduler's `storeClosures`, in the same transaction as the closure; only `src/core/scheduler` calls them, and the hook code imports from there only `omitted-test-files` and `slow` (reads). `work-per-call.test.ts` passes unchanged on both Nodes.
- `pnpm run lint` and `pnpm run typecheck`: clean.
- Key-format alarm (`test/keys/key-format.test.ts`): Squeal's run of the first fix failed it, `NODE_TEST_ADAPTER_VERSION`: changed lines no validity case runs, in `ModuleTable.reparse`/`reset` (a separate sha1 map) and `Graph.imports`' unlisted-file throw. The sha1 moved into the parse cache entry and the throw became an empty walk, so those lines are unchanged or gone; the test passes on Node 26 and 22.19. No key moves: closure paths are unchanged, and no adapter version bump.
- Squeal, the 697 test files the `js-graph` and node:test sources select: see the final report for the verdict at the time. Expected failures there: the four bundle drift checks (`plugin.test.ts`, the Codex, OpenCode and Pi package tests: no `pnpm run build` in this row) and two hook latency tests at their limit (Antigravity 80 ms vs < 80, Codex 84 vs < 80; Codex passed on Squeal's next run). Both time bundles built from the worktree, so the shared `cli/squeal.mjs` carries the new graph lines; no hook runs them. Antigravity, run directly at load 1.5 to 2.4, `src` switched between main's four files and the branch's, alternated in the last eight runs: **main 3 failures in 10, branch 3 in 9**, every failure a p95 of exactly 80 ms. A flake at the limit, not this change.

## 6. Benchmark

None run. The start cells (`@worktrees`) keep every worktree at one commit, so no list names an absent path and they cannot show this (row 011-487's notes, "Benchmark"). The added cost is one sha1 per parsed module and one `FileImports` list per node:test closure, plus a `test_file_imports` row per node:test key; no cell is expected to move beyond noise.
