# Wave 155: catch-up quiet ignores pure leaf edits and ends on a new commit (row 011-495)

Approved by the human 2026-12-07 (task `7cc8bd0f`, "Both (leaf-edit + end on commit)"), building on `docs/specifications/011-core/research/high-fanout-unrun-and-remote-refusal.md` section 1 and `docs/specifications/011-core/status.md` (Spec 011 C4 step 5 as amended 2026-10-23, row `011-153`, and 2026-12-07, row `011-495`).

## Row `011-495`: catch-up quiet ignores pure leaf edits and ends on a new commit

### Goal

Two general, zero-config improvements to `BacklogQuiet.#catchUp` (`CATCHUP_QUIET_MS = 120 s`):

1. **Pure leaf edits do not restart `#catchUp`.**
   - Today, `quietQueued` (`src/core/scheduler/quiet.ts:165-177`) calls `quiet.queued(lane, now)` for every lane in which a revision queued *any* miss, restarting both `#until` (20 s post-cancel quiet) and `#catchUp` (120 s catch-up quiet). That means editing a single unrelated leaf test file resets the 120 s catch-up timer for an entire lane of unrelated catch-up files.
   - Change `BacklogQuiet.queued(lane, now, catchUp = false)` so:
     - `#until` (`BACKLOG_QUIET_MS`, 20 s) still restarts whenever *any* miss is queued in `lane` (preserving rapid-edit protection after a backlog cancel).
     - `#catchUp` (`CATCHUP_QUIET_MS`, 120 s) restarts **only** when `catchUp` is `true` — i.e., when the revision queued a miss in `lane` that is catch-up (`ledger.queue.isCatchUp(ref)`) OR was already queued as catch-up before `ledger.settle` ran (`wasCatchUp`).
   - Capture `wasCatchUp` before `ledger.settle` in both `rekeyContent` (`src/core/scheduler/revision.ts`) and `applyRunnerPart` (`src/core/scheduler/refinement.ts`), because a non-catch-up edit that re-keys an already-queued catch-up file temporarily marks it `recent` during `ledger.settle` (before `demote` / `quietCaughtUp` runs). Passing `wasCatchUp` ensures editing a shared file (or editing an already-queued catch-up test file) still restarts `#catchUp` immediately on the content re-key as well as when `quietCaughtUp` runs after `demote`.
   - Keep existing invariants intact:
     - `onlyEditorScratch(changes)` still restarts neither `#until` nor `#catchUp` (row `011-117`).
     - A catch-up revision (e.g. `git pull`) when `#catchUp` is not active still starts no `#catchUp` wait (row `011-153`).
     - A new high-fanout edit creating brand-new catch-up still starts/restarts `#catchUp` via `quietCaughtUp` after `demote`.
     - Per-lane handling: if one revision touches catch-up in lane A and only edit-tier work in lane B, only lane A's `#catchUp` restarts (while both lanes restart `#until` if active).
   - Update the status explanation in `src/core/status/next-step.ts:399` from `"120 s after the last edit that queued a file of it, before it runs catch-up"` to `"120 s after the last edit that queued catch-up of it"` (and update `test/status/catch-up-quiet-wait.test.ts` to match).

2. **A new commit ends `#catchUp`.**
   - In `reportHeadMove` (`src/core/scheduler/head-move.ts:73-86`), when `HEAD` moved (`head !== before`) to a commit with no stored report (`reported === undefined`), call `context.quiet?.endCatchUp(context.now())`.
   - `endCatchUp` clears `#catchUp` across lanes and leaves `#until` (20 s post-cancel quiet) intact.
   - Moving back to an already-reported commit (`reported !== undefined`) or staying on the same `HEAD` (`head === before`) does **not** end `#catchUp`.
   - Because `reportHeadMove` runs only when `batch.trigger !== "watch"` (`batch.ts:66,98`), intermediate rebase commits do not end `#catchUp`, and `#handleBatch` (`scheduler.ts:636`) already calls `this.#pump()` right after `#pass`, so the scheduler wakes immediately to pick the newly released catch-up work.

### File ownership

- `src/core/scheduler/quiet.ts`
- `src/core/scheduler/revision.ts`
- `src/core/scheduler/refinement.ts`
- `src/core/scheduler/head-move.ts`
- `src/core/status/next-step.ts`
- `test/scheduler/catch-up-quiet-select.test.ts`
- `test/scheduler/quiet-demand.test.ts`
- `test/scheduler/quiet-wake.test.ts`
- `test/status/catch-up-quiet-wait.test.ts`
- New focused tests under `test/scheduler/` (e.g., `test/scheduler/catch-up-quiet-leaf-and-commit.test.ts`)

Do not edit `package.json`, `install.sh`, `plugins/*/dist`, `docs/board/**`, or files outside ownership without coordinator agreement.

### Acceptance criteria

1. **Unit & scheduler tests for leaf-edit exemption:**
   - Pure leaf edit (queues an edit-only test file in the same lane, touches zero catch-up files) does **not** extend `#catchUp`, so catch-up runs at the original `t0 + CATCHUP_QUIET_MS`, while still extending `#until` (`BACKLOG_QUIET_MS`) when a post-cancel wait is active.
   - An edit that re-keys a file already queued as catch-up (captured via `wasCatchUp` before `ledger.settle`) **does** extend `#catchUp` at the content re-key.
   - A catch-up revision (`catchUp: true`) extends an active `#catchUp` wait and starts none when no wait is active.
   - Multi-lane revision: catch-up-touching lane extends `#catchUp`, leaf-only lane does not.
   - `quietDemand`: a leaf edit (`catchUp = false`) keeps lead demand intact; a catch-up-touching edit (`catchUp = true`) withdraws it.
2. **Unit & scheduler tests for end-on-commit:**
   - Moving `HEAD` to a new unreported commit ends `#catchUp` (and keeps `#until` if active), allowing queued catch-up to start immediately on the pump without waiting the remaining `CATCHUP_QUIET_MS`.
   - Moving `HEAD` to an already-reported commit (`reported !== undefined`) or a pass with `HEAD` unchanged (`head === before`) does **not** end `#catchUp`.
   - A watch batch (`batch.trigger === "watch"`) does not call `reportHeadMove` and does not end `#catchUp`.
3. **Status wording:**
   - `test/status/catch-up-quiet-wait.test.ts` pins `"120 s after the last edit that queued catch-up of it"`.
4. **Gates:**
   - `pnpm run lint`, `pnpm run typecheck`, and explicit Vitest runs for all touched/new tests plus `test/scheduler/catch-up-quiet.test.ts`, `test/scheduler/backlog-quiet-select.test.ts`, `test/scheduler/backlog-quiet.test.ts`, `test/scheduler/commit-report.test.ts`, `test/scheduler/commit-groups.test.ts`, `test/status/quiet-wait.test.ts`, `test/keys/key-format.test.ts` pass on Node 26 (and touched scheduler tests on Node 22.19.0).
   - Do not run a full test suite locally.
