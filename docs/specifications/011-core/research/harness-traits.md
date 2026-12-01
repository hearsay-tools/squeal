# Harness traits and one before-tool step, 2026-12-01

Lane H's first piece of the architecture recount (`architecture-recount-2026-12-01.md`, "Hook moments"), coordinator 4d1edd02. The human's size (larger): a traits value per harness in place of name checks, one shared before-tool step, Pi's registration at start merged into the shared one; Claude Code's and Codex's handlers stay thin calls; no general engine for other hook moments. Specs 002, 008, 009, 012, 024 (each adapter's D-sections on hooks), 001 D9. Terms: `GLOSSARY.md` (Harness traits, new; Runner traits); module, interface, seam as in the `codebase-design` skill. Rows `011-469` to `011-474`, approved (the human, 2026-12-01, task 8e9f68fe: "Build as before"): none changes what an agent sees.

## Recount at `b4f1e640a4`

| Count | Recount file | Now |
|---|---|---|
| Harness names used as a behaviour switch in `src/harness/shared` and `src/core` | `stop-decide.ts:72,144`, `StopWaitHarness` | 3 comparisons (`:72` one, `:144` two) and the union type `core/slow/stop-wait.ts:120` |
| OpenCode passing another harness's name | `bridge-turn.ts:115` | 1 (`harness: "pi"`) |
| Copies of the before-tool deny chain | 5 | 5: `claude-code/hooks/pre-tool-use.ts`, `codex/handlers.ts:67`, `antigravity/handlers.ts:84`, `opencode/bridge-turn.ts:47`, `pi/run.ts:50` |
| Copies of the registration at session start | 2 | 2: `shared/session.ts:65`, `pi/session.ts:57` |
| A harness's tool list inside `src/harness/shared` | not counted | 1: Claude Code's read-only tools, `shared/deliver.ts:16` |
| Per-harness flags on `HookDeps` | 2 (`registrationPrimer`, `skill`) | 2 |
| OpenCode store opens per prompt | 2 | 2 (`bridge.ts` `prompt`: `submitPrompt`, then a second `withContext` for `isRegistered`) |
| Adapter calls of a core turn function past the delivery | 1 | 1 (`bridge-turn.ts` `endContinued`, `idleAt`) |
| Before-tool copies that pass no CLI command to the deny | 1 | 1 (Claude Code; production `deps.command` is undefined there, so `formatDelta` prints `squeal` either way) |

Read in source, not run: what the recount said OpenCode would do with its own name. With `harness: "opencode"` and no other change, `waitingEntryRecorded` would no longer take its early return and would poll up to `STOP_RECORD_WAIT_MS` (500 ms) before a main agent's first hold. The design does not rest on it; row 011-470's pin P2 holds that OpenCode's Stop never waits, and row 011-471 must keep it.

A test survey at the same base (native explorer, nothing run) found these pinned per adapter: the regression deny of each adapter's edit tools, the test-command deny with each shell tool name, the waiting-entry wait for Claude Code and Codex (`test/harness/stop-first-last.test.ts`), Antigravity's in-order entry (`test/harness/shared/stop-decide-antigravity.test.ts`), Pi's own Stop (`test/harness/pi/run.test.ts:136`), the registration sources and reasons. Unpinned: the order of the before-tool reads in every adapter (policy, real path, store open, clock); the CLI command in the deny for Antigravity, OpenCode and Pi; an edit with `interrupt.onRegression` off resuming the turn in Codex, Antigravity, OpenCode and Pi; Pi's non-edit tool opening nothing; OpenCode's Stop with required checks; the literal bytes of the waiting-entry record; Pi's reload while unregistered registering with `atStart` false; Antigravity's sweep at start; Pi's skill line; OpenCode's prompt answer without a store or a registration.

## The module

### Harness traits (`src/harness/shared/traits.ts`)

What a harness states, once, about its hook moments. Each adapter states its own in `src/harness/<harness>/traits.ts` with `declareHarnessTraits`, which freezes the value, has no defaults, and throws when a tool is both an edit and read-only. The value travels on `HookDeps.harness` (required), set where each adapter builds its deps; the adapter entry points fill it, so tests through them do not name it.

```ts
export interface WaitingStop {
  /** Whether the 2 s Stop must find this entry's record before it leaves the required checks to it:
   *  true when both entries start at once (019-30: Claude Code, Codex); false when it always runs
   *  after a silent stop, in order (024 D3: Antigravity). */
  readonly recorded: boolean;
  /** The key its record keeps the version under, in the worktree's `stopWait` slot. Stored: never renamed. */
  readonly recordKey: string;
}

export interface HarnessTraits {
  /** The waiting Stop entry beside the 2 s one; `null` with none (009 D3: Pi; 008: OpenCode):
   *  the 2 s Stop then decides the required checks itself, reads no record and waits for none. */
  readonly waitingStop: WaitingStop | null;
  /** Row 005-117: a registration's text carries the primer; `false` where the system prompt has it. */
  readonly registrationPrimer: boolean;
  /** Row 005-126: the harness ships the squeal skill the start message sends the agent to. */
  readonly skill: boolean;
  /** The tools that write files: what `interrupt.onRegression` denies once. */
  readonly editTools: ReadonlySet<string>;
  /** The tools that change no file: a batch of only these edited nothing (001-112). */
  readonly readOnlyTools: ReadonlySet<string>;
  /** The shell tool, whose command may be a test command (005 D8). */
  readonly shellTool: string;
  /** Which calls the before-tool step opens the store for: every call, which also resumes an idle
   *  turn, or (009 D3, Pi) only an edit or a test command, and only an edit resumes. */
  readonly beforeTool: "every-call" | "edits-and-test-commands";
}
```

| | waitingStop | registrationPrimer | skill | editTools | readOnlyTools | shellTool | beforeTool |
|---|---|---|---|---|---|---|---|
| Claude Code | `{ recorded: true, recordKey: "claude-code" }` | true | true | Edit, Write, NotebookEdit | the 14 now in `shared/deliver.ts` | Bash | every-call |
| Codex | `{ recorded: true, recordKey: "codex" }` | true | true | apply_patch | none | Bash | every-call |
| Antigravity | `{ recorded: false, recordKey: "antigravity" }` (its `stop-slow` still writes the record) | true | true | its five writers | none | run_command | every-call |
| OpenCode | null | false | false | edit, write, apply_patch | its 11 (`OPENCODE_READ_ONLY_TOOLS`) | bash | every-call |
| Pi | null | false | true | edit, write | read, grep, find, ls (from `extension.ts`) | bash | edits-and-test-commands |

Pi's run whose system prompt lacks the primer (review 0.1.556) is not a trait: it is the run's state. `HookDeps` keeps one per-call field for it, `unprimedRun?: true`, set by Pi's `toolBoundary` where `registrationPrimer: session.primed !== true` is set today; `owedOf` reads `deps.harness.registrationPrimer || deps.unprimedRun === true`. The traits stay frozen; no caller spreads them.

`src/core` gets only the record key, as a string: `stopWaitRuns(store, consumer, key, version)` and `recordStopWait(...)` write `{ registeredAt, [key]: version }` as today. `StopWaitHarness` goes.

The rules that read the traits:
- `stopRules`: `elsewhere = main && w !== null && (!w.recorded || stopWaitRuns(store, consumer, w.recordKey, version))`.
- `waitingEntryRecorded(context, deps, deadline)`: returns `false` at once when `w === null || !w.recorded || !main`.
- `stopSlow`: unchanged rules; it records under `w.recordKey`. Only adapters with a waiting entry call it.
- `mayEdit(readOnlyTools, names)`: Claude Code's batch passes `deps.harness.readOnlyTools`; OpenCode's `after` and Pi's extension read their own traits in place of their local sets.

### The before-tool step (`src/harness/shared/before-tool.ts`)

```ts
export function beforeTool(
  input: ConsumerInput,
  location: HookLocation,
  deps: HookDeps,
  call: { readonly toolName: string; readonly command?: string; readonly cwd: string },
): Promise<string | null>
```

The reason to deny the call with, or `null` to let it run. Its reads, in today's order, each a moment row 011-469 pins: (1) `readPolicy(location.root)`; (2) when `call.toolName === traits.shellTool`, `testCommandOf(location, policy, { toolName: "Bash", cwd, command })`, which reads the real path of `cwd`; (3) under `edits-and-test-commands`, return `null` with no store open unless the tool edits or (2) found a test command; (4) open the store (`withContext`); (5) `denyOnRegression` (under `every-call` always, with `edit` from `editTools`; under `edits-and-test-commands` only for an edit), with `command: deps.command` and the tool's name, `"tool"` for an empty one; (6) when (5) gave `null` and (2) a test command, the clock (`deps.now ?? Date.now`) and `denyCurrentTestCommand` in its one write transaction. `deny.ts` is not edited (lane T owns its told fact at `:113` and `:150`).

What each adapter keeps: the input it reads and its output. Claude Code: the fork check first, then `{ tool_name ?? "", cwd, command }`, and its `hookSpecificOutput`. Codex: `{ tool_name ?? "", cwd, command }`, `deny(reason, deps.command)`. Antigravity: `consumerOf(input)`, `{ toolName ?? "", toolCwd ?? cwd, command }`, `deny`. OpenCode: `locate`, then `{ tool, workdir ?? worktree, command }`, `{ reason }`. Pi: `locate`, then `{ toolName, cwd, command }`.

Differences that go, each invisible: Claude Code now passes `deps.command` (undefined in production: the deny still says `squeal`); the shell-name test runs before `testCommandOf` in Claude Code and Codex, where `testCommandOf` returned `null` for another tool before any real path; OpenCode's `command !== undefined` guard (`testCommandOf` returns `null` first).

### Registration at session start (`shared/session.ts`)

`registerAtStart` is exported and takes a source from one vocabulary: `SWEEP_SOURCES = { startup, resume }` (no earlier run goes on) and `KEPT_SOURCES = { compact, reload }` (the same run goes on). Claude Code, Codex and Antigravity send `compact`; Pi sends `reload`; neither sends the other's. (1) A main agent at a kept source that is still registered hears the primer alone when `registrationPrimer` (Claude Code, Codex, Antigravity after `compact`), nothing otherwise (Pi after `reload`). (2) A main agent at a sweep source unregisters the session's other consumers. (3) The owed text is `owedOf(deps, main && source === "resume")`. (4) It registers with `atStart: !KEPT_SOURCES.has(source)`. Pi's `startSession` keeps its outer function (`entered()`, review 0.1.546 B1) and passes `{ session_id, source: reason }`; `new` and `fork` neither sweep nor keep, as today. Reads in order as today: `isRegistered`, the sweep, the registration.

### OpenCode's two accidental differences

- `prompt` opens the store once: one `withContext` that runs `turnNews` and answers the primer when the consumer is registered **as `turnNews` left it**, not by a second read of the store. A registration's writes go to the daemon while one serves (021 D15) and land only at `sent()`; a re-read inside the same open could miss them, which is the moved read this row must not make. Outside Squeal (`usesSqueal` false) the answer stays `{ text: null, primer: null }`.
- `endTurn` after a continued turn ends it through the delivery: `context.delivery.endTurn(consumer, { waitFor: "pending" })`, a new option of `EndTurnOptions` that leaves out the undelivered entries, as `endContinued` does today (lessons defect 5). Pi's `endRun`, which ends with the undelivered entries, is not changed: making the two alike would change when a Pi or OpenCode agent is woken, which is the human's call and not in this piece.

## What stays outside

The other hook moments and their order of steps in each adapter (Antigravity's `invocationNum` split, 024; its in-order Stop entries; Claude Code's waiter; Codex's subagent hooks); `deny.ts`, `deliver.ts`'s `deliver`, `stop-wait.ts` past the record key (lane T's, agreed with 8690bf64: lane H edits `stop-wait.ts` and `stop-decide.ts` first); the store and its record bytes.

## Tests

Moved to the new interface: `test/harness/shared/stop-decide-antigravity.test.ts` and `test/harness/stop-first-last.test.ts` pass traits in place of a name; the four files importing `StopWaitHarness` (`stop-nudge`, `stop-require-slow`, `stop-retry-bound`, `stop-slow-helpers`) take a record key; `register-and-hand-over.test.ts` and `primer-forms.test.ts` pass traits for `registrationPrimer`. About 25 test files that call shared functions with a `HookDeps` literal name a harness. Deleted: none. New: `test/harness/shared/names-no-harness.test.ts`: with comments stripped, no source under `src/harness/shared` or `src/core` holds a quoted harness name (`claude-code`, `codex`, `antigravity`, `opencode`, `pi`), except `src/core/ps`, which names installed harness processes for `squeal ps` and is no hook moment; a second case that each `src/harness/<harness>/traits.ts` does match, so the rule can fail.

## Rows

| Row | Shape | Owns | Done when |
|---|---|---|---|
| 011-469 before-tool pins | pins, no product code | new `test/harness/before-tool-pins.test.ts` | one `describe.each` over the five adapter entry points, today's code: (a) the deny text of an edit after a `PASS -> FAIL`, exactly, with the CLI command each passes (Claude Code's production deps: `squeal`); (b) an edit with `onRegression` off and a non-edit tool each resume an idle consumer, except Pi's non-edit non-test tool, which opens no store and leaves the turn as it was; (c) a current test command under each shell tool name is denied once, with Antigravity's `Cwd` absent falling back to the input's `cwd` and OpenCode's `workdir` absent to the worktree; (d) the clock: `deps.now` calls counted per scenario (edit denied, test command denied, shell silent), the same in all five; (e) the policy is read and the command recognized before the store opens (a `deps.writer` or store-open spy records the order) |
| 011-470 Stop, record and registration pins | pins, no product code | new `test/harness/opencode/stop-required.test.ts`, `test/harness/stop-wait-record.test.ts`, `test/harness/start-sources.test.ts`, `test/harness/opencode/prompt-open.test.ts` | P2: OpenCode's Stop with a required slow group blocks itself, as Pi's (`pi/run.test.ts:136`), ignores records under `claude-code`, `codex` and `pi`, and answers in less than `STOP_RECORD_WAIT_MS`; P3: the literal JSON of the `stopWait` slot after each of Claude Code's, Codex's and Antigravity's waiting entries; P4: Pi's `reload` while unregistered registers with `atStart` false, Antigravity's start sweeps, Pi's primer names the skill; P5: OpenCode's first prompt on an unregistered consumer, with a daemon serving the writes, answers the primer; outside Git `{ text: null }`; with no registration the primer is `null`; P6: a batch of only read-only tools is not an edit, for each adapter's list |
| 011-471 harness traits | slice | `src/harness/shared/traits.ts` (new), `src/harness/<harness>/traits.ts` ×5 (new), `shared/hook.ts`, `stop-decide.ts`, `stop.ts`, `stop-slow.ts`, `owed.ts`, `deliver.ts` (`mayEdit` and the list), `src/core/slow/stop-wait.ts`, each adapter's deps builder and Stop calls, `test/harness/shared/names-no-harness.test.ts` (new) | 011-469 and 011-470 pass unchanged; the guard test passes and fails on a quoted name put back; `HookDeps` has no `registrationPrimer` or `skill` |
| 011-472 one before-tool step | slice, after 011-471 | `src/harness/shared/before-tool.ts` (new), the five before-tool functions | 011-469 passes unchanged; each adapter's before-tool function is its input, `beforeTool`, its output |
| 011-473 Pi's registration at start merged | slice, after 011-471 | `shared/session.ts`, `pi/session.ts` | 011-470 P4 and `test/harness/pi/session.test.ts`, `session-lifecycle.test.ts`, `session-resume.test.ts`, `registration-owed-harnesses.test.ts`, `pi/served-start.test.ts` pass unchanged; `pi/session.ts` has no `registerAtStart` |
| 011-474 OpenCode's prompt opens once; its continued idle through the delivery | slice, after 011-471 | `opencode/bridge.ts` `prompt`, `opencode/bridge-turn.ts` `endTurn`, `src/core/delivery/delivery.ts` `EndTurnOptions` (lane T told before the edit) | 011-470 P5 and `test/harness/opencode/turn.test.ts:66-104,268,280` pass unchanged; `bridge-turn.ts` imports nothing from `core/delivery/turn.js` |

Every adapter change rebuilds all six committed plugin bundles with a version raise. Guards: the five hook latency tests (`test/harness/latency.test.ts`, `codex/latency.test.ts`, `antigravity/latency.test.ts`, `pi/latency.test.ts` at 80 ms p95; `opencode/latency.test.ts` within 10 ms of Codex), and `docs/process.md` step 6c's hook cells on boat.dev.

## Counts that must move

| Count | Before | Target |
|---|---|---|
| Harness-name behaviour switches in `src/harness/shared` and `src/core` | 3 and a union type | 0, held by `names-no-harness.test.ts` |
| OpenCode passing another harness's name | 1 | 0 |
| Copies of the before-tool chain | 5 | 1 |
| Copies of the registration at start | 2 | 1 |
| Harness tool lists in `src/harness/shared` | 1 | 0 |
| Per-harness flags on `HookDeps` | 2 | 0 (one `harness` traits value) |
| OpenCode store opens per prompt | 2 | 1 |
| Adapter calls of a core turn function past the delivery | 1 | 0 |
| Before-tool copies passing no CLI command | 1 | 0 |

## Choices, each the coordinator's, with its reason

1. **Traits on `HookDeps`, not an argument of each shared function.** Designed twice (native designers, 2026-12-01). As arguments, eleven shared signatures gained a fifth parameter and Pi's per-call primer became a spread of the traits at the call site; on `HookDeps`, one hook process is one harness, so the value is set once where the adapter builds its deps and no shared signature grows. Its cost, that a test calling shared code must pick a harness, is the point: the choice of waiting entry is then explicit.
2. **No defaults.** A default waiting Stop would hide an adapter that forgot to state one; OpenCode's `"pi"` is that mistake.
3. **Pi's unprimed run is a per-call field, not a trait.** It is the run's state (`session.primed`); a trait that a caller spreads is no longer stated once.
4. **One source vocabulary, not a trait, for the run that goes on.** `compact` and `reload` mean the same to the registration and no harness sends both.
5. **The record key stays the harness's name**, inside the traits, because the stored slot must stay byte for byte (older hooks and daemons read it).
6. **A forged record under `pi` stops counting for OpenCode** (review 0.1.710 N1). Today OpenCode passes `harness: "pi"`, so a `stopWait` record under `pi` would make its Stop leave the required checks to an entry that does not exist. Nothing writes such a record: only `stopSlow` records, and only Claude Code, Codex and Antigravity call it. With `waitingStop: null`, OpenCode reads no record at all. Unreachable before, so nothing an agent sees changes; pin P2 covers the three keys that are written.
7. **`src/core/ps` is outside the guard.** It identifies installed harness processes; no hook rule reads it.
