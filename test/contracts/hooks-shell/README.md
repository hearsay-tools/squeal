# Shell adapter oracle (032-84)

`cases.jsonl` captures 114 independent calls across the 23 runtime entries
of Claude Code, Codex and Antigravity. Source baseline: `9bc523f3db`, runtime
0.1.811, **not** the Codex seed. From the repository root:

```sh
pnpm exec vitest run test/contracts/hooks-shell/shell.test.ts  # compare, no update
pnpm exec tsx test/contracts/hooks-shell/generate.ts          # explicitly replace cases.jsonl
```

The generator runs the same test in an isolated Vitest module graph with
`SQUEAL_GENERATE_HOOKS_SHELL=1` in its child only. Review the diff, then run
the comparison without that flag. Drift is a byte comparison, including the
header, call order and last LF. No Rust binary needed. No D15 deviations.

## Replay in squeal-hooks

Read one UTF-8 compact JSON object per line. First line:
`{contract:"hooks-shell",version:1,runtime:"0.1.811",traits}`. `traits` maps
each harness to its actual `HarnessTraits`: `waitingStop` (`recorded` boolean,
`recordKey` string), `registrationPrimer` and `skill` booleans, `editTools`
and `readOnlyTools` string arrays in declaration order, `shellTool` and
`beforeTool` strings. Check those once. All subsequent lines have this shape:

```ts
{
  name: string, harness: "claude-code" | "codex" | "antigravity",
  entry: string, stdin: string, command: string,
  env?: Record<string,string>, roots?: Record<string,string>,
  skill?: string, waiterTimeoutMs?: number,
  reply: null | string | {news:string} | {block:string} | {fault:true},
  held?: boolean, write?: "error" | "stall",
  calls: Call[], stdout: string, stderr: string, exit: 0 | 2, receipt: string[]
}
```

**Inputs** end at `write`. Do not drive the adapter from `calls` or output.
Dispatch by `harness` and `entry` (the runtime basename, without `.mjs`),
not the event in `stdin`. Feed the decoded stdin string verbatim, even when
invalid JSON. `command` is already shell quoted. `env` defaults to empty.
`skill` supplies a kept skill path and `PLUGIN_DATA=/data with spaces`;
otherwise no copy. No plugin root, kept CLI, filesystem or installation.
`waiterTimeoutMs` is a dependency override, not a parsed environment variable.

Use a fresh virtual root map per line, seeded from `roots` (default empty).
The key is the session id, or session + NUL + agent id. Only `/repo` and
`/other` locate, each as its own root with `<root>/.git` and Squeal in use.
`open` supplies a consumer with the first 16 hex digits of SHA-256(root) as
`worktreeId`, `sessionId` from `session_id` and `agentId` from `agent_id`
or `main`. Clock: 123 ms. No git, database, daemon, waiting for checks or host
state. These are fixture ports, not a proposed wire encoding.

**Pinned decisions.** `startSession`, `submitPrompt`, `deliver`, `waitIdle`
and `stopSlow` return the scripted text or null. `stopTurn` returns news,
block or null. For `beforeTool`, run the actual trait checks. `testCommandOf`
returns `{runner:"vitest",filters:[]}` for a nonempty command in this corpus,
null otherwise. `denyOnRegression` returns the script for edits and null for
other calls. `denyCurrentTestCommand` returns the script. `endTurn`, `endSession`
and `stopFork` return no value. A guard may leave the script unused. On the
scripted operation only, `held:true` first supplies one prepared report;
`{fault:true}` throws `Error: fixture fault` instead of returning. A script
does not assert that a real policy or database would produce that answer.

**Observations.** `calls` is the ordered decision and root-effect trace.
Each object has `op` plus exactly these fields. Compare the projected arguments,
not Rust function names or internal call boundaries.

| op | Fields besides op |
| --- | --- |
| `locate` | `cwd` |
| `setRoot`, `forgetRoot` | `key`, plus `root` for set only |
| `startSession`, `open`, `stopFork` | `input`, `root` |
| `endSession` | `input`, `roots` (ordered root string array) |
| `submitPrompt` | `input`, `root`, `register` (boolean) |
| `stopTurn`, `stopSlow` | `input`, `root`, `waitingStop` as in traits |
| `waitIdle` | `input`, `root`, `timeoutMs` (number) |
| `beforeTool` | `input`, `root`, `call` (`toolName`, `cwd`, optional `command`) |
| `testCommandOf` | `root`, `call` as above, shell normalized to `Bash` |
| `denyOnRegression` | `consumer`, `call` (`edit` boolean, `toolName`, `command` naming the CLI) |
| `denyCurrentTestCommand` | `consumer`, `command` (recognized object above), `now` (number) |
| `deliver`, `endTurn` | `consumer`, plus `edited` (effective boolean) for deliver only |

`input` is the object actually passed, not always the entire parsed event.
It has `session_id` and optionally `agent_id`, `agent_type`, `cwd`,
`hook_event_name`, `turn_id`, `transcript_path`, `source`, `tool_name`,
`command`, `tool_names` (string array), `stop_hook_active`, `stopHookActive`,
`quiet` (last three boolean). Other scalar arguments are strings unless
specified. Omitted fields differ from false or empty. `consumer` is the
three-string object above. For example, `codex/clear` uses the retained
root before mapping its source to `startup`.

Compare `stdout` and `stderr` as UTF-8 bytes offered to each stream, **not**
parsed JSON. No extra newline. On failed writes these are attempted bytes,
not proof the host saw them. Both `split-cap` cases cut an astral pair and
carry an escaped lone high surrogate inside the stdout JSON. Count UTF-16
units before JSON encoding. `exit` is Claude's returned code (2 on wake),
otherwise the Codex and Antigravity normal return convention (0).

`receipt` records `prepare`, stream writes (`stdout` or `stderr`), callback
(`ok` by default, `error` for `write:"error"`), `commit` or `abandon`,
`close` and `sent`, in observed order, only when applicable. `stall` withholds
the callback and exercises `writeThenCommit` with a 1 ms bound. `sent` records
invocation of the flush port, not durable acknowledgement. An empty trace
means neither a held report nor a stream write. `codex/fault` abandons and
flushes inside `withContext` before close, unlike a failed output callback.

## Proof boundary

`oracle.ts` uses production `runHook`, `runCodexHook`, `runAntigravityHook`,
parsers, fork/thread filters, session routing, `mayEdit`, `beforeTool`,
traits, skill lines, caps, output, `PreparedReports`, `HandOff` and
`writeThenCommit`. It substitutes external facts and the shared decisions
above. It does not execute `main.ts`, plugin gates, updates or launchers.

All rows still need native adapter replay. Separately prove OS stdin, streams,
exit and deadline behavior with native processes. Include Antigravity's
1,500 ms pre-tool fail-open and late answer, slow Stop ordering and races,
waiter lock, expiry and stderr wake, interrupted writes and disconnects.
With the private service prove retained roots across calls, registration,
consumer isolation, fresh results and exactly which news is still owed at the
next boundary after each verdict or restart. This file proves none of the
socket, store, scheduler, public launcher or installer behavior.
