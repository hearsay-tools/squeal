# Row 026-94 notes: a run back from the remote that waits for CPU says so

Spec 026, wave 32, shape: slice. Contract: `research/returning-run-wait.md`, brief: `tasks/wave-32.md`.

## Decisions and names

- **`TierCapacity` methods (`src/core/scheduler/capacity.ts`).** The brief did not pin method names and `TierCapacity.refused(): boolean` already exists (for the pump's recheck flag). Added `waitRefused(key: string): void` (delegates to `#told(key, false)`) and `waitEnded(key: string, granted: boolean): void` (delegates to `PoolWaits.granted` or `PoolWaits.left`).
- **Run id formatting in daemon log lines (`src/core/scheduler/pool-wait.ts`).** Logged the full `runId` (matching `escaped.ts`, `outlived.ts`, and `run-groups-stop.ts`, which all print `run ${runId}` without truncation).
- **`PoolWaits.left(key)` for a non-run key (`src/core/scheduler/pool-wait.ts`).** Added a matching lane fallback line (`the <lane> lane's tier stopped waiting for CPU after <n> s with no grant`) alongside the run line (`run <id>, back from the remote, stopped waiting for CPU after <n> s with no grant`) so `left` handles any key cleanly.
- **`groupId` complexity (`src/core/status/standing-groups.ts`).** Adding `s.pool?.since ?? "-"` to the `running` branch took `groupId` from complexity 19 to 21 (over ESLint's 20 limit). Extracted `runningId` and `queuedId` helpers; `groupId` complexity is now 11.
- **`test/scheduler/returning-run-wait.test.ts` cleanup order.** Switched releasing the competing `held` lease from `onTestFinished` to `onCleanUp` (from `test/scheduler/cleanup.ts`), so on a test failure the lease releases before `afterEach` closes the scheduler rather than hitting the 120 s hook timeout.
- **Other `running` standing consumers.** Searched `src/` with `grep -rn 'quietCatchUp\|lastYield' src --include=*.ts -l` and `grep -rn 'kind === "running"\|case "running":\|\.pool\b' src/core/status src/cli --include=*.ts`. No file outside the brief's list lists or words a `running` standing's fields (`standing-yields.ts` only adds yield fields, and `outstanding.ts` checks `setup` only).

## Not verified here

- Full test suite (per repo rule and brief: CI runs the full suite).
- `pnpm run build` / `plugins/*/dist` (per brief: coordinator builds the candidate).
- `@scheduler` benchmark on boat.dev (per brief: coordinator runs it).
- Node 22.19.0 floor run (no runtime, process, or filesystem behavior changed).
