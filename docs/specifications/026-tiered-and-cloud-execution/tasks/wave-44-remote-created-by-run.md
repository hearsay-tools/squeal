# Wave 44: remote `runtimeFiles[].createdByRun` end-of-run check (row 026-113)

Coordinator 3cc55b4e, 2026-12-07. Use /worker.

**Outcome.** When a test file with `runtimeFiles[].createdByRun: true` runs on a remote host, Squeal checks those `createdByRun` paths for regular-file existence (`lstat` + `isFile()`) on the **remote** tree at run end, not on the local worktree disk. A remote run that creates the declared files on the remote stores PASS/FAIL current on the first pass even when the paths are absent locally; a remote run that leaves any applied `createdByRun` path missing, a directory, or a symlink on the remote stores nothing and marks the file `unknown` naming the path(s) with no re-run (even if a file happens to exist locally). Pure local runs and local fallback files in mixed tiers keep checking local disk unchanged.

**Read.** Spec 026 D28.3 and `status.md` (2026-12-06 and 2026-12-07 amendments), `docs/vision.md`, `docs/styleguide.md`, `src/core/keys/runtime-files.ts`, `src/core/runner-host/remote/{tree-wire,tree-host,lane,lane-repository,daemon-lane}.ts`, `src/core/runner-host/{host,proxy}.ts`, `src/core/daemon/{report-merge,runner-assembly/remote,runner-assembly/assemble}.ts`, `src/core/scheduler/{keying,tiers,store-decision,runtime-moved,scheduler}.ts`, `src/core/types/{runner,scheduler}.ts`, `test/scheduler/runtime-files-created-by-run.test.ts`, and `test/runner-host/remote/`.

**Shape.** Slice, test first.

**Seam.**
1. **Remote wire & host check:**
   - Add optional `readonly createdByRun?: readonly string[]` to `RemoteRunOptions` and optional `readonly unmadeRuntime?: readonly string[]` to `RemoteRunReply` in `src/core/runner-host/remote/tree-wire.ts`.
   - Add `unmade(paths: readonly string[]): Promise<string[]>` (or equivalent single helper) to `TreeHost` in `src/core/runner-host/remote/tree-host.ts`: returns the paths among `paths` that fail `insideRoot(path)` or whose `lstat(join(root, path))` throws or is not `isFile()` (missing, directory, and symlink all count as unmade, matching `RuntimeFiles`'s `entryReason`).
   - In `src/core/runner-host/host.ts` (`runOf`): strip `createdByRun` from `wire` before passing `data` into `current.run(...)`; after `current.run(...)` completes and before `checkTreeHeld()`, if `createdByRun` is non-empty, call `options.tree.unmade(createdByRun)` and include `unmadeRuntime` on `RemoteRunReply` (even when `[]`). Verify `src/core/runner-host/proxy.ts` forwards `createdByRun` in `WireRunOptions & RemoteRunOptions`.
2. **Per-file `RunReport` transport & merging:**
   - Add `export interface FileRuntimeUnmade { readonly testFile: TestFileRef; readonly paths: readonly RelativePath[]; }` and optional `readonly remoteRuntimeUnmade?: readonly FileRuntimeUnmade[]` to `RunReport` in `src/core/types/runner.ts`.
   - Add `remoteRuntimeUnmade: listedWhenFound((report) => report.remoteRuntimeUnmade)` to `MERGE_RULES` in `src/core/daemon/report-merge.ts`.
   - Filter `remoteRuntimeUnmade: kept(report.remoteRuntimeUnmade)` in `withoutFiles` (`src/core/runner-host/remote/lane-repository.ts`).
   - Strip `unmadeRuntime` (and `unsynced` if appropriate, check existing tests) in `stripped()` in `src/core/runner-host/remote/lane.ts`.
3. **Remote lane wiring:**
   - Add optional `readonly createdByRun?: (testFile: TestFileRef) => readonly RelativePath[]` to `RemoteLaneOptions` (`lane.ts`) and `DaemonRemoteOptions` (`daemon-lane.ts`), and wire it in `src/core/daemon/runner-assembly/remote.ts` (and `assemble.ts` / `types/scheduler.ts` / `scheduler/scheduler.ts` / `scheduler/keying.ts` via `WorktreeKeys.createdByRun(ref)` → `this.#runtime.createdByRun(ref)` — single owner of the overlap rule).
   - In `lane.ts` (`admittedRun` + `attempt`): compute each file's `createdByRun` list once for the attempt, pass the sorted deduplicated union in `RemoteRunOptions.createdByRun` when non-empty. On reply (`ran`), for each completed file whose requested list `need` is non-empty, attach `{ testFile, paths }` in `remoteRuntimeUnmade` where `paths` is `need` if `reply.unmadeRuntime === undefined` (fail closed) else `need.filter((p) => unmadeSet.has(p))`. Attach before `provenPart` / `withoutFiles` so unproved/refused files drop cleanly.
4. **Scheduler end-of-run check:**
   - Allow `RuntimeFiles.runPolicy(ref, application, unmadeOverride?: readonly string[])` (`src/core/keys/runtime-files.ts`) and `WorktreeKeys.runtimePolicy(ref, unmadeOverride?: readonly RelativePath[])` (`src/core/scheduler/keying.ts`) to use `unmadeOverride` when provided (falling back to local `this.unmade(ref)` when `undefined`).
   - In `recordTier` (`src/core/scheduler/tiers.ts`), build a `Map<string, readonly RelativePath[]>` from `report.remoteRuntimeUnmade ?? []` keyed by `testFileId(entry.testFile)` and pass `remoteUnmade.get(testFileId(ref))` into `context.keys.runtimePolicy(ref, ...)`.
   - Verify `KEY_FORMAT_VERSION` stays unchanged (21) and `test/keys/key-format.test.ts` passes (check `test/keys/validity/cases/` if `runtime-files.ts` is covered there).

**Owns.**
- `src/core/types/{runner,scheduler}.ts`
- `src/core/keys/runtime-files.ts`
- `src/core/runner-host/{host,proxy}.ts`
- `src/core/runner-host/remote/{tree-wire,tree-host,lane,lane-repository,daemon-lane}.ts`
- `src/core/daemon/{report-merge,runner-assembly/remote,runner-assembly/assemble}.ts`
- `src/core/scheduler/{keying,tiers,scheduler}.ts`
- Tests under `test/runner-host/remote/`, `test/scheduler/`, `test/daemon/`, `test/keys/`.

**Leave alone.** `docs/board/**`, `docs/specifications/**`, `package.json`, `plugins/*/dist/**` (do NOT run `pnpm run build` in the worker tree).

**Done when.**
- Failing tests written first (TDD), then passing for every case:
  1. `TreeHost.unmade` returns missing paths, directories, symlinks (even to existing regular files), and outside-root paths, and excludes regular files.
  2. Remote host + lane (`host.ts` + `lane.ts` + `daemon-lane.ts`): a remote run of a file with `createdByRun: true` whose path is absent locally and created as a regular file on the remote returns `remoteRuntimeUnmade: [{ testFile, paths: [] }]` and passes proof without `remoteOnly` refusal; when the remote leaves the path missing, a directory, or a symlink, `remoteRuntimeUnmade` names it; when a host omits `unmadeRuntime` after being asked, lane fails closed naming all requested paths.
  3. Scheduler end-to-end with remote report:
     - Missing locally + created as regular file on remote (`paths: []`) → stores PASS current at the steady-state key on the first run (no double-run, no `unknown`).
     - Present locally + missing/directory/symlink on remote (`paths: [path]`) → stores nothing, marks file `unknown` naming the path, no re-run.
     - Mixed tier (file A ran remotely with `remoteRuntimeUnmade`, file B ran locally via fallback/alwaysLocal without entry) → file A uses remote check, file B uses local disk check.
     - Policy flip of `createdByRun` mid-run during a remote run still discards and re-runs.
     - Refused/retried file stripped by `withoutFiles` does not leak stale `remoteRuntimeUnmade` into a retry or local fallback.
  4. `report-merge` tests cover `remoteRuntimeUnmade` merging across parts (including remote + local parts).
  5. `pnpm exec vitest run test/keys/key-format.test.ts` passes with `KEY_FORMAT_VERSION` unchanged at 21; relevant remote, scheduler, and report-merge tests pass; `pnpm run lint` and `pnpm run typecheck` pass; `squeal status --wait 60000 <changed paths>` verified (or fallback vitest paths reported if Squeal unavailable).
- No `pnpm run build` in the worker tree.
- Final message lists any decisions the spec did not settle and any type changes.
