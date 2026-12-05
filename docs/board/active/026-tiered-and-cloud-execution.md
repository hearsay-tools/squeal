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

### Wave 40: unsyncable git-ignored build inputs (gh-308; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-40.md`; coordinator c9ec54cf)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-108 decide local routing for unsyncable ignored build inputs | planned; no code until the human picks the routing policy (card from coordinator c9ec54cf); 026-40's “Keep refusing” and all holds stand until then (coordinator c9ec54cf, 2026-12-05); was: approved (the human, 2026-12-02, digest card 1 of coordinator 95b12144, digest `triage/2026-12-02-digest.md` group B, "As recommended (Recommended)"); was: proposed (triaged 2026-11-28; human decision needed) | [#308](https://github.com/hearsay-tools/squeal/issues/308), agent-reported `friction`; [research/issue-308.md](../../specifications/026-tiered-and-cloud-execution/research/issue-308.md); owner 026 D8.3/D12/D13, related 021 D10/D11/D13/D19. Synthetic reproduction on 0.1.665 at load 1.78/16 CPUs: 8/8 probe cases passed; ignored closure/observed inputs refuse under `not-run`, fall back only under `local`, and preserve clean siblings. Original Agent37/scheduler UNKNOWN incident not replayed. No existing #308 row or exact open duplicate including `triaged`; recurrence of closed #280's same `packages/cezar/dist/hsq.js` and `packages/cezar/web/dist/index.html` symptom, whose released 026-24 deliberately isolates and refuses offending files under `not-run`. #306 concerns tracked-file drift; #307/#309 concern missing modules. Human decides retain policy with explicit local routing, or approve automatic pre-routing of affected files locally; 026-40's “Keep refusing” decision and all existing holds stand until that decision. No implementation authorized. | Tests that need locally present, unsyncable ignored build inputs obtain current proven results through an explicitly selected local route or a human-approved automatic route; clean siblings keep remote validation. Preserve input proof, never retain an old PASS as current after inputs change, and cover declared and observed inputs, mixed batches, named waits, and both loss policies. Under retained `not-run`, name the offending path and supported recovery without silently starting local execution. |
