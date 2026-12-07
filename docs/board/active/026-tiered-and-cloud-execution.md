# Open rows: Feature 026: tiered local checks and cloud sandboxes

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/026-tiered-and-cloud-execution.md`.

## Feature 026: tiered local checks and cloud sandboxes

Spec folder `specifications/026-tiered-and-cloud-execution/` (stage: approved, human 2026-11-24: Track 1 local slim/tiered checks + Track 2 provider-agnostic remote execution targeting Agent37 EU `vm`; D2 2-min default settled; D5 pending human pick). Coordinator `2960bce7`.

### Waves 1 to 7 (`specifications/026-tiered-and-cloud-execution/spec.md`, `tasks/wave-1.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-q1 unify file lock (`machines-store.ts` + `tree-host.ts`) | proposed (`/quality` scan `8880743e` on `68f81651d..1e6877453`, 2026-11-24; awaits human approval) | Subtract ~100–220 src lines + merge lock tests: move local `machines-store.ts` onto `daemon/lock.ts` (`withFileLock`), extract shared lock helper for remote `tree-host.ts` | Single local lock + shared remote lock helper; lock tests pass |
| 026-q2 remove unused `withDaemonRemoteLane` / `remoteLaneOf` / `sleepsRemote` | proposed (`/quality` scan `8880743e`, 2026-11-24; awaits human approval) | Port `daemon-lane.test.ts` and `daemon-lane-sleep.test.ts` to `createDaemonRemote` + `vitestOver`, delete ~45 unused lines in `remote/daemon-lane.ts` | Dead exports removed; tests cover production wiring |
| 026-q4 reuse `runInGroup` in `remote/providers/hook.ts` | proposed (`/quality` scan `8880743e`, 2026-11-24; awaits human approval) | Move `runInGroup` from `lint/provider/oxlint/spawn.ts` to a shared process module and reuse in `remote/providers/hook.ts` (~55 lines saved) | Both callers share one group spawner; hook + oxlint tests pass |
| 026-q5 share `nodeTestStart` / `pytestStart` from `process-host.ts` | proposed (`/quality` scan `8880743e`, 2026-11-24; awaits human approval) | Export start-option builders from `runner-host/process-host.ts` and drop duplicate copies (`NO_VITEST_POLICY`, etc.) in `daemon/{node-test,pytest}-runners.ts` (~35 lines saved) | Single builder per runner; daemon runner tests pass |

### Wave 15: the remote cluster (gh-304, gh-303, gh-300, gh-289; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-15.md`; coordinator c507f083)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-42 an intent-to-add file whose name begins with a space reaches the remote index | proposed (from `reviews/0.1.662-r2.md` N2, coordinator c507f083, 2026-11-27; awaits the human) | `agent37/git-index.ts` `intentToAdd` reads `git ls-files --debug`, which prints a leading-space name unquoted; the parser takes it as stat data, so that entry is not transferred. The freshness hash sees the difference, so the remote stays not current (no false current result) and each check tries the sync again. | A `git add -N " leading.txt"` reaches the remote index as intent-to-add; the staged diffs match; an unchanged index makes no SSH call. |

### Wave 27: a closed set of reasons for "not run" (card 2 of `specifications/011-core/research/architecture-review-2026-11-30.md`; design `specifications/026-tiered-and-cloud-execution/research/not-run-reasons.md`; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-27.md`; coordinator b5be8b17)

| Task | Status | Scope | Done when |
|---|---|---|---|

### Wave 44: remote `runtimeFiles[].createdByRun` end-of-run check (brief `specifications/026-tiered-and-cloud-execution/tasks/wave-44-remote-created-by-run.md`; coordinator 3cc55b4e)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-113 check `runtimeFiles[].createdByRun` on the remote tree when a tier runs remotely | running (worker `e6c35cef`, claude/opus/high, 2026-12-07; approved by the human 2026-12-07, task 3cc55b4e; coordinator 3cc55b4e, brief `specifications/026-tiered-and-cloud-execution/tasks/wave-44-remote-created-by-run.md`) | Spec 026 D28.3 (amended 2026-12-07). `RuntimeFiles.unmade()` checks local `this.root` at run end, so a remote run that creates declared `createdByRun` files on the remote (missing locally) is discarded as `unknown`. Pass each remote attempt's `createdByRun` paths in `RemoteRunOptions`, check regular-file presence (`lstat` + `isFile()`) on the remote `TreeHost` at run end, carry per-file `remoteRuntimeUnmade` through `RunReport` (`withoutFiles`, `MERGE_RULES`), and have `recordTier` pass it to `WorktreeKeys.runtimePolicy(ref, unmadeOverride)`. Pure local runs and local fallback files in mixed tiers stay unchanged. | `TreeHost.unmade`, remote host/lane, `withoutFiles`/`MERGE_RULES`, and scheduler tests cover remote created (missing locally) storing in one pass, remote missing/directory/symlink (even when present locally) marking `unknown` with no re-run, fail-closed missing reply, mixed remote+local tiers, and mid-run policy flip; `test/keys/key-format.test.ts` passes (`KEY_FORMAT_VERSION` 21); lint, typecheck, and review PASS. |
