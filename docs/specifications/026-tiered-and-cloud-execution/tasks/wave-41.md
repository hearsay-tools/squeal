# Wave 41: a runner host here that only ran closes when idle (row 026-109)

Row `026-109` (`docs/board/active/026-tiered-and-cloud-execution.md`, Wave 41). Approved by the human on 2026-12-06 ("OK, start 1 and 2", parent task `db598f09`). Coordinator `d725e02b`.

**Outcome.** Under `planning: "remote"`, a runner host here that was started for a run here (`remote.alwaysLocal`, `requires.commands`, `needsRepository`, git-ignored inputs of row 026-107, `whenLost: "local"`) closes after `runner.hostIdleMinutes` with no run or planning call here, however often the worktree is edited, and an edit never starts it again.

**Evidence (0.1.759).** Three daemons kept a local Vitest host 13 to 22+ minutes past an 8 minute idle limit after one `alwaysLocal` run each (150 to 330 MiB each, 3 to 6 s CPU). Cause: `lane.ts` sets `opened` on `runHere`/`runDirect`, `invalidateThere` then sends every edit to `here.invalidate`, and `runner.ts` `invalidate` restarts the idle clock (`clock.begin(true)`) and, after a planned close, starts a new host at once (the D20.3 branch).

Read first: spec 026 D8.3 bullet "A runner host here that only ran" (amended for this row), D8.5; spec 021 D20.2, D20.3, D20.5; `src/core/daemon/runner.ts`, `runner-idle.ts`, `src/core/runner-host/remote/lane.ts` (`opened`, `invalidateThere`), `lane-planning.ts` (`opened()`).

**Shape.** Repair, reproduction first. Use `/worker`. `--backend claude --model opus --effort high`.

**Design (the coordinator's; report before deviating).**
- The recovering runner gets a passive invalidation, like `recheck` with paths: a live adapter hears the paths with the clock held but not restarted (`begin(false)`); a parked one is not started, and the paths it missed are kept for the first `reopened` report after the next call starts an adapter (D20.3: a config change while closed still recreates its project). A gone or failed adapter is not retried by it.
- `lane.ts` uses it for an adapter opened only by runs here. While planning falls back here (remote down, `whenLost: "local"`, `opened()` from `lane-planning.ts`), invalidations stay counted as today: that host plans every batch.
- Non-remote daemons and `planning: "local"` lanes are unchanged: their `invalidate` still counts and reopens.
- Carry it to every runner a lane wraps (Vitest fast instance, node:test, pytest), through any wrapper between them and the lane.

**Owns.** `src/core/daemon/runner.ts`, `runner-idle.ts`, `src/core/runner-host/remote/lane.ts` (the `opened`/`invalidateThere` lines only), `src/core/types/runner.ts` if a member is added, new tests. Leave `src/core/scheduler/placement/` and the rest of `lane.ts` to row 026-108 (Wave 40); rebase on `origin/main` before the first commit.

**Done when (tests, failing first on the base commit).**
1. A lane under `planning: "remote"` with a ready remote, after one `alwaysLocal` run here and edits every minute: the host here closes at the idle limit (fake timers).
2. After that close, further edits start no host; the next run here starts one, and a project whose environment drifted, or whose config file changed while closed, is reported recreated at the first invalidation after.
3. Remote down under `whenLost: "local"`: an edit still reopens a parked host and reports drift in the same batch (today's D20.3).
4. A non-remote daemon: `test/daemon/host-idle.test.ts`, `runner-idle.test.ts`, `test/runner-host/idle-host.test.ts` unchanged and passing.
5. "Meanwhile" cases: a passive invalidation in flight when the idle time runs out closes after it ends; a run starting while a passive invalidation is in flight against a parked runner gets one adapter, not two.

**Checks.** Touched tests with `timeout 900 pnpm exec vitest run <paths>` on Node 26 and Node 22.19; `pnpm run lint`; `pnpm run typecheck`; `squeal status --wait 60000 <changed paths>`. No full suite, no `pnpm run build`. Do not edit `docs/board*`, `spec.md`, `status.md`, `package.json`. No benchmark cell: the benchmark runs no remote lane. Write `tasks/wave-41-notes.md` (reproduction and its result on the base, the fix, unsettled decisions). End with every exported name added or changed.
