# Wave 135: pins for the harness traits (lane H, coordinator 4d1edd02)

Design: `specifications/011-core/research/harness-traits.md` (read "Recount", "The module", "Rows"). Both rows add tests only and change no file under `src/`. Each pins today's behaviour at the place it will move to, so rows 011-471 to 011-474 must keep it. Every pin goes through today's adapter entry points: Claude Code `src/harness/claude-code/hooks/*.ts`, Codex `src/harness/codex/handlers.ts`, Antigravity `src/harness/antigravity/handlers.ts`, OpenCode `src/harness/opencode/bridge.ts` and `bridge-turn.ts`, Pi `src/harness/pi/run.ts` and `session.ts`. Fixtures: `test/harness/helpers.ts` (`squealRepo`), `test/harness/stop-slow-helpers.ts`, and the per-adapter `deps()` patterns in `test/harness/pi/run.test.ts`, `test/harness/opencode/turn.test.ts`, `test/harness/codex/turns.test.ts`, `test/harness/antigravity/hooks.test.ts`, `test/harness/pre-tool-use.test.ts`.

Rules for both: read `squeal status --wait 60000 <test path>` for your files; no full suite; every direct `pnpm exec vitest run <path>` with `timeout 300`. Do not run `pnpm run build`. Lint (`pnpm exec biome check <paths>`) and `pnpm exec tsc --noEmit -p .` clean. One commit per row, message `test(011-NNN): ...`. Do not edit `docs/board*`.

## W1, row 011-469: before-tool pins

Use /worker. Shape: pins. Own: new `test/harness/before-tool-pins.test.ts` only. First edit: a `describe.each` over five cases `{ name, call(repo, tool, opts) }`, each calling one adapter's before-tool entry (Claude Code `preToolUse`, Codex `preToolUse`, Antigravity `preToolUse`, OpenCode `before`, Pi `toolCall`) and returning the reason or `null`. Moments, each its own `it`:
(a) an edit tool after an undelivered `PASS -> FAIL` is denied once; assert the whole reason string, including the CLI command each adapter names (Claude Code with its production deps names `squeal`; for the four others give `deps.command` a sentinel and assert it appears); the second call is `null`.
(b) an edit with `interrupt.onRegression` off resumes an idle consumer (`readTurn(...).turn` leaves `idle`) in all five; a non-edit, non-shell tool resumes it in four; in Pi it opens no store (no `store.sqlite` created in a repo without one; with one, the turn stays `idle`).
(c) with `testCommand.denyWhenCurrent` on and every file current, the shell tool (`Bash`, `Bash`, `run_command`, `bash`, `bash`) is denied once; Antigravity with no `toolCwd` uses the input `cwd`; OpenCode with no `workdir` uses the worktree.
(d) the clock: wrap `deps.now` in a counter; per scenario (edit denied, test command denied, shell silent) record the count; assert the five adapters give the same count per scenario and write today's numbers into the test.
(e) order: the policy is read and the command recognized before the store opens: give a `squeal.config.json` that turns `denyWhenCurrent` on and a store-open spy (`deps.writer` or a wrapped `ensureDaemon`/opener you find in `src/harness/shared/context.ts`); if no seam shows it without product code, write the test for (a) to (d) and say so in your final message.
Done when the file passes, each `it` named for its moment.

## W2, row 011-470: Stop, record and registration pins

Use /worker. Shape: pins. Own: new `test/harness/opencode/stop-required.test.ts`, `test/harness/stop-wait-record.test.ts`, `test/harness/start-sources.test.ts`, `test/harness/opencode/prompt-open.test.ts`. First edit: copy `test/harness/pi/run.test.ts:136` ("answers for the slow tier itself") into `stop-required.test.ts` for OpenCode's `stop` (`bridge-turn.ts`).
P2: OpenCode's Stop with a required slow group blocks itself, ignores `recordStopWait` records under `claude-code`, `codex` and `pi`, and returns in less than `STOP_RECORD_WAIT_MS` (`src/harness/shared/stop-decide.ts`) measured with `performance.now()`; the same timing bound for Pi's `settle`.
P3: the literal JSON of the `stopWait` meta slot (`stopWaitMetaKey`, `src/core/slow/stop-wait.ts`) after `recordStopWait` for each of `claude-code`, `codex`, `antigravity`; read the raw `meta` value and `toEqual` the parsed object and its key order.
P4: Pi `startSession` with reason `reload` on an unregistered consumer registers with `atStart` false (see `test/harness/attribution.test.ts:222` for how `atStart` shows); Antigravity's `sessionStart` sweeps the session's other consumers; Pi's `startRun` primer names the squeal skill.
P5: OpenCode `prompt` (`bridge.ts`): the first prompt on an unregistered consumer, with a daemon serving writes (see `test/harness/daemon-writes-helpers.ts`), answers a non-null `primer`; outside Git `{ text: null }`; in a repository with no store, `primer` is `null`.
P6: a batch of only read-only tools is not an edit for Claude Code (`mayEdit`, `src/harness/shared/deliver.ts`), OpenCode `after` and Pi (`READ_ONLY_TOOLS`, `src/harness/pi/extension.ts`); one write tool in the batch is.
Done when the four files pass, each `it` named for its moment.
