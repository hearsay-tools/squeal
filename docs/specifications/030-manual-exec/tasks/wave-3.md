# Spec 030 Wave 3: Observability, telemetry, and harness docs (`030-05`, `030-06`)

Coordinator: `282d7e4d`
Spec: `docs/specifications/030-manual-exec/spec.md` (D6, D7)
Status: `docs/specifications/030-manual-exec/status.md`
Prior waves landed:
- Wave 1 (`030-01`, `030-02`): `0.1.775` / released `0.1.776` (`e38fe4d85c`) — `src/core/capacity/exec-permit.ts`, `marks.ts` (`pool.mark.exec.<hash>` with `exec` metadata), `pool-holders.ts`, `tree-owner.ts` (`dirty`), `tree-host.ts` (`markDirty`/`sweepDirty`/`envPath`).
- Wave 2 (`030-03`, `030-04`): `0.1.777` (`9b04f4fe85`) — `exec-begin`/`exec-end` socket protocol, `MachineShare` busy exec lane, `CommandHoldEntry.placement` / `remoteMachineId` in `src/core/scheduler/hold-rows.ts`, `squeal exec` + permit-gated `squeal hold` CLI (`src/cli/exec.ts`, `src/cli/hold-life.ts`, `src/cli/exec-ssh.ts`, `src/cli/local-permit.ts`), `squeal start` live remote-hold preservation.

Rows `030-05` and `030-06` run in parallel on completely disjoint file seams.

---

## Row `030-05`: `squeal ps` held-command & external permit visibility, minimal agent `squeal status`

### Objective
Implement Spec 030 D6: surface active `commandHold` entries (`squeal exec` / `squeal hold`) and external `LockFilePool` permits in `squeal ps` (text and `--json`), include local held-command process trees in `squeal ps` host totals, exclude active `exec`/`hold` processes (both wrapper and child, including SSH child) from `ps` orphan/leftover flags (`foreign-permit`, `orphan-*`), flag expired `pool.mark.exec.*` files as stale pool marks while leaving live ones unflagged, and expose persisted `placement` / `remoteMachineId` on `StatusHold` while keeping default agent `squeal status` minimal.

### File ownership (strict)
- `src/core/ps/*` (e.g. new `src/core/ps/held-commands.ts`, plus updates to `model.ts`, `shape.ts`, `snapshot.ts`, `snapshot-shape.ts`, `host.ts`, `flags-processes.ts`, `flags-files.ts`, `render.ts`, `work.ts`)
- `src/core/status/holds.ts`
- `src/core/types/standing.ts` (additive optional `placement?: "local" | "remote"` and `remoteMachineId?: string` on the `command` variant of `StatusHold`)
- `test/ps/*` (add/update tests covering held commands, external permits, totals, exclusions, stale exec marks, JSON + text rendering)
- `test/status/*` (add/update tests confirming `placement` / `remoteMachineId` surface on `holds` while default agent `squeal status` and `status --json` remain minimal with no permit-table or process-tree diagnostics)

Do NOT edit `plugins/*/dist/`, `package.json`, `install.sh`, `docs/board/*`, `evals/`, or `plugins/*/skills/`.

### Contract and review inputs (from reviews `0.1.775.md` and `0.1.777.md`)
1. **Reading held commands and external permits (`src/core/ps/`):**
   - Read active `commandHold` entries (`readCommandHolds` from `src/core/scheduler/hold-rows.ts`) from discovered worktree stores (and from the current repository's store when `--repo` is set or no daemon runs in it, using read-only SQLite access consistent with `src/core/ps/work.ts`).
   - Also read live external exec marks via `readMarks(dir, "", now)` from `src/core/capacity/marks.ts` filtering entries with `m.exec !== undefined`, and match `/proc/locks` permit holders of `pool.<N>.lock` (`readPool` in `src/core/ps/host.ts`).
   - **Never infer remote placement from a missing local mark:** use the persisted `entry.placement` (`"local" | "remote"`) and `entry.remoteMachineId` written on `CommandHoldEntry` (and `m.exec` metadata when a local permit is held without a worktree store, e.g. a no-store `squeal hold`).
   - **Permit index:** when a held command's wrapper/child PID holds `pool.<N>.lock`, record its permit index `N` (e.g. `permitIndex: number | null`).
   - **Process tree measurement & host totals:** for **local** held commands (wrapper + child + descendants in the process table), include their PIDs in `measured(...)` / `takeSample(...)` / `measure(...)` so `squeal ps` measures their CPU and private memory/swap over the sample window and includes them in `PsSqueal` totals (`cpuPct`, `privateBytes`, `swapBytes`, `cpuShare`, `memoryShare`) without double-counting if a daemon is unrelated. For **remote** held commands, record local SSH child/wrapper PID as known (for exclusion from orphan flags), and show placement `remote <machineId>` without pretending remote CPU/RAM is local (keep local CPU/RAM null or clearly scoped to local process if measured, per D6.1: "measured CPU/memory (when local)").
   - **Exclusions from orphan/leftover flags (`src/core/ps/flags-processes.ts`):** exclude **both** `wrapper` and `child` PIDs (and local descendants) of active (not `holderGone` and not expired) `commandHold` entries AND live external exec mark holders from `foreign-permit` (and any `orphan-*` check) so `squeal ps` never recommends `kill <pid>` on an active `squeal exec` or `squeal hold`.
   - **Stale exec pool marks (`src/core/ps/flags-files.ts`):** `MARK` currently matches `^pool\.mark\.[^.]+$`, which skips `pool.mark.exec.<id>`. Update it to match `pool.mark.exec.<id>` too (`^pool\.mark\.(?:exec\.)?[^.]+$`) so stale/expired exec marks older than `SLOT_WAITER_FRESH_MS` are flagged as `stale-pool-mark`, while fresh active exec marks are never flagged.
2. **Shape & rendering (`src/core/ps/shape.ts`, `render.ts`):**
   - Keep `PS_SHAPE_VERSION = 1` (additive optional field `readonly heldCommands?: readonly PsHeldCommand[]` on `PsSnapshot`, matching `checkouts?`, `storeProcesses?`, `containers?`).
   - Each `PsHeldCommand` includes: `worktree` (`root` / `worktreeId`, nullable when no store), `command`, `placement` (`"local" | "remote" | null`), `remoteMachineId` (`string | null`), `pid` (child PID else wrapper PID, nullable), `wrapperPid` (`number | null`), `cpuPct` (`number | null`), `privateBytes` (`number | null`), `permitIndex` (`number | null`), `remainingMs` (`number | null`, clamped to `>= 0` when live, or `until` epoch ms).
   - Render a `Held commands` section in `render.ts` (when `heldCommands` is non-empty) showing worktree, command, placement (`local` or `remote <machineId>`), PID, measured CPU/memory (when local), held permit index, and remaining hold bound. When `heldCommands` is empty, keep existing output unchanged so no existing `test/ps/render.test.ts` golden breaks!
   - Respect `--repo` filtering (only held commands belonging to the current repository when `--repo` is set).
3. **Minimal `squeal status` (`src/core/status/holds.ts`, `src/core/types/standing.ts`):**
   - Carry optional `readonly placement?: "local" | "remote"` and `readonly remoteMachineId?: string` from `CommandHoldEntry` onto `StatusHold` (`cause: "command"`).
   - When `placement` is recorded on a hold, include a concise placement note in `holdLine` / `holdVerdictLine` (e.g., `on remote <machineId>` or `locally`) while keeping lines without `placement` byte-for-byte identical so existing status tests stay green.
   - Do **not** add permit-table or process-tree diagnostics to default agent `squeal status` or `status --json` (D6.2, aligned with `018-84` and `#365`).

### Verification
- Run `pnpm run typecheck` and `pnpm run lint`.
- Run targeted `test/ps/` and `test/status/` tests (plus any touched `test/delivery/` tests) on **Node 26** AND **Node 22.19 floor** (`PATH="$HOME/.nvm/versions/node/v22.19.0/bin:$PATH" pnpm exec vitest run ...`).
- Do **not** run a full test suite or wait on hundreds of transitive Squeal affected tests (human 2026-10-25 rule).
- Commit cleanly on your branch with all tests passing.

---

## Row `030-06`: `005 D7` adoption telemetry unwrap, `D8` exemption tests, and skill/help docs

### Objective
Implement Spec 030 D7.1, D7.2, and D7.4: confirm `005 D8` (`denyWhenCurrent`) exempts `squeal exec` and `squeal hold`, unwrap `squeal exec ... -- <cmd>` and `squeal hold ... -- <cmd>` in `005 D7` adoption telemetry (`evals/lib/commands.mjs` and `docs/specifications/005-agent-adoption/research/probes/adoption-baseline/metric.mjs`), and update `SKILL.md` step 7, `references/commands.md`, and CLI `HELP` (`src/cli/main.ts`) with full `squeal exec` and updated `squeal hold` / `squeal start` guidance.

### File ownership (strict)
- `evals/lib/commands.mjs`
- `docs/specifications/005-agent-adoption/research/probes/adoption-baseline/metric.mjs`
- `plugins/claude-code/skills/squeal/SKILL.md`
- `plugins/claude-code/skills/squeal/references/commands.md`
- `src/cli/main.ts` (only `HELP` text review/polish if needed; do not alter CLI routing)
- `test/evals/*` (extend `test/evals/commands.test.ts` or add focused test file for `squeal exec`/`hold` unwrapping)
- `test/harness/*` (add/extend `denyWhenCurrent` / `testCommandOf` tests proving `squeal exec` and `squeal hold` exemption)
- `test/cli/main.test.ts` (only if `HELP` snapshot needs matching update)

Do NOT edit `src/core/ps/*`, `src/core/status/*`, `src/core/types/standing.ts`, `plugins/*/dist/`, `plugins/{codex-runtime,pi,antigravity}/skills/` (the coordinator rebuilds all plugin mirrors and bundles via `pnpm run build` when assembling the candidate), `package.json`, `install.sh`, or `docs/board/*`.

### Contract
1. **`005 D8` (`denyWhenCurrent`) exemption verification (`test/harness/`):**
   - Confirm `recognizeTestCommand` and `testCommandOf` return `null` (do not deny) for `squeal exec -- vitest run`, `squeal exec --max 5m -- pnpm exec vitest run test/foo.test.ts`, `squeal hold -- vitest run`, and absolute-path launcher variants (`<bin>/squeal exec -- vitest run`), while still denying raw `vitest run` when current. Add explicit tests in `test/harness/`.
2. **`005 D7` adoption telemetry unwrap (`evals/lib/commands.mjs` & `metric.mjs`):**
   - In `evals/lib/commands.mjs` `classify(words, depth)`: when `sq >= 0` and the subcommand is `"exec"` or `"hold"`, find the `--` separator in `words.slice(sq + 1)` (after the subcommand and any `--max <dur>` / `--max=<dur>` flags). Return **both** the `squealAction(words, sq, prog)` action AND (when wrapped words follow `--` and `depth <= 2`) `classify(wrappedWords, depth + 1)` filtered to test actions (`a.kind === "vitest" || a.kind === "node:test"`), preserving `execution` and `withEvidence` accounting in `classifyShell`!
   - Also check `squealAction`: keep `sub: "exec"` / `sub: "hold"`, and ensure flags belonging to the wrapped command after `--` (such as `--wait`, `--all`, `--slow`, `--help`, `-h`) are **NOT** misread as `squeal` flags! (Slice `rest` before `--` when computing `squealAction` flags!)
   - In `docs/specifications/005-agent-adoption/research/probes/adoption-baseline/metric.mjs`: include `exec|hold` in `SQUEAL_CLI`, and in `classifyTest(cmd)` unwrap `squeal (exec|hold) ... -- <wrapped>` instead of skipping the whole segment because `SQUEAL_CLI.test(seg)` matched!
   - Add thorough unit tests in `test/evals/` covering `squeal exec -- vitest run foo.test.ts`, `squeal exec --max 10m -- npx vitest run -t "pattern"`, `squeal hold -- npm test`, `squeal exec -- node --test foo.test.mjs`, `squeal exec -- vitest --help` (informational, not a run, and NOT setting `squeal.help`), and non-test wrapped commands like `squeal exec -- npm run build` (yields only `{ kind: "squeal", sub: "exec" }`).
3. **Skill and help docs (`plugins/claude-code/skills/squeal/SKILL.md`, `references/commands.md`, `src/cli/main.ts`):**
   - Update `SKILL.md` step 7 so `squeal exec -- <cmd>` is the documented fallback whenever you need to run a test command yourself (unknown result, file Squeal does not select, custom flags such as `-t` flake stress loops, or repository gates) so the run follows the repository's remote pools without colliding with the daemon, and `squeal hold -- <cmd>` is documented for local-only held commands.
   - Update `plugins/claude-code/skills/squeal/references/commands.md`:
     - Add a clear `## squeal exec` section documenting:
       - Syntax `squeal exec [--max <duration>] -- <command> [args...]`
       - Pool-stack placement (reuses the worktree's leased remote machine and synced tree when a remote pool is configured; takes 0 local permits remotely; falls back locally with 1 host permit + burst control when no remote pool or `remote.allowed: false`; follows `whenLost` when no daemon serves, exiting `125` and naming `squeal hold` under `whenLost: "not-run"`)
       - Provenance start line on stderr, exit code & signal passthrough, zero writes to Squeal's stored results
       - **Important limits (from Spec 030 D2.4, D4.5, review 0.1.777 B2):**
         - Only one remote `squeal exec` runs at a time per worktree's remote tree (a concurrent second request is refused promptly, naming `squeal hold`)
         - Static shared SSH host caveat: on a static SSH host shared by sibling worktrees without per-worktree isolation, `squeal exec` holds this worktree's daemon only, not sibling worktrees' runs
         - Git-ignored local files (`dist/`, `.env`) are never synced to the remote tree; build them remotely or run locally via `squeal hold`
         - Writes inside `node_modules/` are not swept and persist until a lockfile change or reinstall
     - Update `## squeal hold` (notes local-only escape hatch, gated by 1 host permit with burst control and 120 s wait bound, exits `125` on timeout) and `## squeal start` (notes that live remote `squeal exec` holds are preserved until `exec-end` or holder death, while local holds are ended as before).
   - Check `HELP` in `src/cli/main.ts` so `squeal --help` matches the documented behavior cleanly.

### Verification
- Run `pnpm run typecheck` and `pnpm run lint`.
- Run targeted tests (`test/evals/commands.test.ts`, `test/evals/commands-lookup.test.ts`, `test/evals/commands-scope.test.ts`, `test/evals/grade.test.ts`, `test/harness/deny*.test.ts`, `test/cli/main.test.ts`, plus your new tests) on **Node 26** AND **Node 22.19 floor**.
- Do **not** run a full test suite or wait on hundreds of transitive Squeal affected tests (human 2026-10-25 rule).
- Commit cleanly on your branch with all tests passing.
