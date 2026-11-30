# Request bridge: one table on each side of the daemon's socket

Design for card 6 of the architecture review of 2026-11-30 (`architecture-review-2026-11-30.md`, lane B; orchestrator task 8e9f68fe, coordinator task eca68fd1). It numbers the proposed row `request-bridge` (decision 1 of `request-intake.md`, "bridge later"). Rechecked on main at `e853f65bdf` (0.1.680) on 2026-11-30. Terms: `GLOSSARY.md` (Request, Request intake, Request bridge); module, interface, seam, adapter as in the `codebase-design` skill. Rows 011-453 to 011-458. Approved: the human, 2026-11-30, task 8e9f68fe ("implement all Strong cards").

## Problem

A request reaches the daemon over its socket, crosses into the main thread, and calls the scheduler. Each request type is written out by hand at every step. Read in source code at `e853f65bdf`, not run (paths under `src/core/`):

| Step | File | What is per type |
|---|---|---|
| Wire types | `types/daemon.ts` (requests 55-290, union 308-341, answers 346-660) | the request and answer shapes |
| Parse | `daemon/protocol.ts` `parseRequest` (52-114) | 24 `case` arms; the 32 MiB line limit by line prefix (14-39) |
| Socket answer | `daemon/handlers.ts` | 24 arms; a stopping check before each (249, 359, 385, 408, 413, 428, 452, 473); "cannot ..." texts (429, 453, 475, 496, 501, 513, 535, 561-562); a memory of 32 answers per type for the `-status` re-ask (65, 572-578) |
| Worker side | `daemon/front-desk.ts` | 9 pending maps (24-67), each filled by its own `new Promise` in `bind()` (90-175) and settled in `receive()` (207-273) with its own fallback text; 15 arms |
| Crossing | `daemon/desk-messages.ts` (36-167) | about 16 `ToDesk` and 21 `FromDesk` variants |
| Main side | `daemon/desk.ts` | the resolve/reject post written 7 times (325-426); `relay` for import and keep (274-282); 21 arms |
| Daemon | `daemon/daemon.ts` (1546-1770) | the guard `this.#loop === null \|\| this.#phase === "stopping"` in 8 request methods (11 copies of the exact text in the file), each answering in its own way |

Drift between the copies:

- `desk.ts:334` posts `String(error)` where the other six post `error.message`: in the worker a failed `run --all` reads "Error: the daemon is not running a scheduler", in-thread "the daemon is not running a scheduler" (`handlers.ts:374`).
- The guarded methods answer a stopping daemon three ways: throw "the daemon is not running a scheduler" (run-all 1641, run-slow 1722, run-group 1742, sync 1761), return nothing (retry 1652, the CI import 1666, promote 1683, focus 1695), or read the store (hold 1709, which also skips `await #starting`). Remote-sleep, write, import, keep and the commit ask have no guard; write and import pass their own `stopping` predicate; keep is not wrapped in `watch` (the store-fault wrapper) as its siblings are.
- The worker's front desk always supplies run-group, hold, resume, remote-sleep, promote, focus and nudge, so a missing one answers later through the state (or `ok` for promote and focus); in-thread, `handlers.ts` answers "cannot ..." at once. Production supplies every one except the commit ask, so only test ports see this.
- Nothing clears the 9 pending maps when the worker or the desk closes.

The two newest request types each touched these 7 files: commit-wake (`27d59ba3f1`, 16 files in all) and remote-sleep (`ebb62b8c53`, 11). The 7 files took 57 commits, 26 of them fixes, since 2026-11-15 (51 and 23 of them `daemon.ts`). No review blocker cites the bridge since 021's `reviews/0.1.450.md` (B1, the line limit reached `write` but not `keep`, closed; B2, a lost keep answer, closed): the cost is editing.

## The modules

The seam is where the socket's thread meets the daemon's main thread. One port, two adapters: in-thread calls the port; in-worker is a generic call over `postMessage`. The socket side gets one table. The guard is one function.

**`src/core/daemon/requests-port.ts`**: the port and its one table.

```ts
/** What the main thread answers: today's `DeskEvents` request members, same names and signatures. */
export interface DaemonRequests {
  readonly onActivity: () => void;
  readonly onNudge?: () => void;
  readonly requestRetries?: () => Promise<void>;
  readonly requestFullSuite: (r: FullSuiteRequest) => Promise<FullSuiteCheckpoint>;
  readonly requestGroup?: (group: string, held: Held, paths?: readonly RelativePath[],
                           options?: NarrowRunOptions) => Promise<GroupRequested | null>;
  // requestSlowSuite, requestSync, requestHold, requestResume, requestRemoteSleep,
  // requestPromotion, requestFocus, commitAsk, requestWrite, requestImport, requestKeep,
  // onStop, onStepDown: as `DeskEvents` declares them today
}
export type PortMethod = keyof DaemonRequests;
/** tell: no answer, a throw is reported; send: no answer awaited; ask: answered. */
export const PORT_METHODS = {
  onActivity: { kind: "tell" }, onNudge: { kind: "tell" }, onStop: { kind: "tell" },
  onStepDown: { kind: "tell" }, commitAsk: { kind: "tell" },
  requestRetries: { kind: "send" }, requestPromotion: { kind: "send" },
  requestFocus: { kind: "send" }, requestResume: { kind: "send" },
  requestFullSuite: { kind: "ask" }, requestSlowSuite: { kind: "ask" }, requestSync: { kind: "ask" },
  requestGroup: { kind: "ask", missing: GROUP_NOT_SUPPORTED },
  requestHold: { kind: "ask", missing: "..." /* today's text */ },
  requestRemoteSleep: { kind: "ask", missing: "..." },
  requestWrite: { kind: "ask", missing: "..." },
  requestImport: { kind: "ask", missing: "..." },
  requestKeep: { kind: "ask", missing: "..." },
} as const satisfies { readonly [M in PortMethod]-?: MethodRule };
/** What the desk reports that is not a request. `onCallWait` replaces `onWriteWait`. */
export interface DeskLifecycle {
  onFailure(error: Error): void;
  onError?(error: Error): void;
  onCallWait?(method: PortMethod, waitMs: number): void;
}
export type DeskEvents = DaemonRequests & DeskLifecycle;
```

`guarded()` (`desk.ts:197-264`) becomes one loop over `PORT_METHODS`: a `tell` gets `safe`, a `send` or `ask` gets `asked`.

**`src/core/daemon/requests-rpc.ts`**: the in-worker adapter, no per-type code.

```ts
type RpcCall = { type: "call"; method: PortMethod; id: number | null; args: unknown[]; sentAt: EpochMs };
type RpcReply =
  | { type: "reply"; id: number; ok: true; value: unknown }
  | { type: "reply"; id: number; ok: false; error: string }
  | { type: "progress"; id: number; slot: number; event: unknown };
/** Worker side: a port with every method; a function argument becomes a progress slot. */
export function rpcClient(post: (call: RpcCall) => void): { port: Required<DaemonRequests>; settle(reply: RpcReply): void };
/** Main side: runs the call on the guarded port and posts one reply shape. */
export function rpcServer(port: DaemonRequests, life: DeskLifecycle, post: (reply: RpcReply) => void): (call: RpcCall) => void;
```

- One pending map, in `rpcClient`. A `tell` or `send` has `id: null`: no entry, no reply.
- run-group's `held` callback crosses as progress slot 1; a progress after the reply is dropped, as today.
- `main-step`, `phase`, `commit-state`, `bind` and `close` stay desk messages: they push state and answer no call. `ToDesk` and `FromDesk` shrink to those plus `RpcCall` and `RpcReply`.
- `onWriteWait` comes from `sentAt` through `onCallWait`; `daemon.ts` records it for `requestWrite` only, and in-thread never calls it, as today.
- `relay` goes: `RequestDesk.take` already turns a rejection into `{failed: message}` (`request-desk.ts:86`).
- A method the port lacks is rejected with `PORT_METHODS[m].missing`, which keeps today's split between the transports (the worker's port has every method).

**`src/core/daemon/socket-requests.ts`**: the socket side's one table.

```ts
export const SOCKET_REQUESTS = {
  "remote-sleep": remembered({ method: "requestRemoteSleep", parse: bare("remote-sleep"),
    stopping: "refuse", activity: false, absent: { now: "..." }, answer: (id, settled) => ({ ... }) }),
  "remote-sleep-status": statusOf("remote-sleep"),
  focus: signal({ method: "requestFocus", parse: parseFocus, activity: true, absent: { now: "..." } }),
  // ... every DaemonRequest type; ping, write, import, keep and commit-* as their sessions
} satisfies { readonly [T in DaemonRequest["type"]]: SocketRequest<Extract<DaemonRequest, { type: T }>> };
```

- `remembered` owns `MAX_REQUESTS` and the order every arm keeps today: the stopping check, the capability check, activity, remember, the call (not awaited).
- `protocol.ts` parses from the table and takes the 32 MiB limit from the entries marked `longLine` (write, keep, commit-ask).
- `handlers.ts` keeps the per-socket state and dispatches through the table, with no per-type arm.
- `WriteDesk` (lease, sequence, cancel), `RequestDesk` (import and keep: schema and worktree checks, `idOf`, the 1,024 kept answers), `CommitDesk` and ping stay their own sessions; only how write, import and keep cross moves to the RPC.

**`src/core/daemon/running.ts`** and `daemon.ts`: the stopping guard written once.

```ts
export const NOT_RUNNING = "the daemon is not running a scheduler";
export type WhenStopped<R> = { refuse: true } | { skip: true } | { answer: () => R | Promise<R> };
export function running<L, A extends unknown[], R>(
  gate: { starting(): Promise<void>; loop(): L | null },
  rule: { stopped: WhenStopped<R>; awaitStart?: false },
  call: (loop: L, ...args: A) => Promise<R>,
): (...args: A) => Promise<R>;
```

- `daemon.ts` holds the expression once: `#scheduling(): Loop | null`. The timer callbacks (753, 762, 807 and the five negated forms) use it too; they are not requests and keep their answers.
- `#requests(): DaemonRequests` declares a rule per method, checked by `satisfies`: an `ask` or `send` with no rule fails typecheck. run-all, run-slow, run-group and sync `refuse`; retry, promote, focus and the CI import `skip`; hold `answer`s from the store with `awaitStart: false`, and resume calls hold; remote-sleep, write, import, keep and the commit ask are `ungated`, each with its reason beside it. run-group keeps its startup `held` call before the wrapper. `watch` stays a wrapper outside `running`; keep stays unwrapped with its reason named.
- Every call from `daemon.ts` into the scheduler keeps its method and arguments, character for character (lane A's card 5 relies on it: lane A, request 172695a5, 2026-11-30).

## Coordinator's calls (repo-local; recorded with the reason)

- **Design B of two (ports and adapters), 2026-11-30.** Rejected: design A, a typed map of request kinds with one `(body, progress) => Promise<answer>` port per kind. It reaches 3 files per new request type against B's 4, but it changes the shape of `DeskEvents` and `HandlerContext`, which 28 test files build; B keeps today's names and positional signatures, so those fixtures stay. From A: the fallback texts that fire only when both value and error are null become unreachable and are deleted; the per-method stopping rule is declared beside the method and checked by the compiler.
- **What stays outside the port**: ping (answered from the socket's own memory), the commit desk's snapshot (`setCommit` is a state push), `main-step` (a state push from the main thread), and the three socket sessions (`WriteDesk`, `RequestDesk`, `CommitDesk`), whose rules are their own.
- **Move first, then fix.** Rows 011-453 to 011-456 change nothing a client sees. The drifted `String(error)` is kept by a named set (`LEGACY_STRING_ERROR = ["requestFullSuite"]`) until row 011-457, the one fix this card makes (it was a copy that drifted; the card names it).
- **Preserved, then proposed** (row 011-458, the human decides): the transports' split on a missing capability; pending calls that are never rejected when the desk closes; keep outside `watch`.

## Tests

- New, at the port: `test/daemon/requests-port.test.ts`, one table over both transports (`prepareFrontDesk` with the worker script and with `null`): each request type answered, failed (its text), on a stopping daemon, and with its port method missing; run-group's `held` progress; write's call wait recorded in the worker only. Row 011-453 writes it against today's code and pins the two drifts (worker run-all "Error: ..."; worker promote, focus and hold `ok` when absent).
- New: `test/daemon/requests-rpc.test.ts` (progress slots, a call with no id, a missing method, a synchronous throw) and `test/daemon/request-stopping.test.ts` (each rule; `@ts-expect-error` for an ask with no rule).
- Stay: `desk-guard`, `desk-error-log`, `harness/desk.test.ts` (the bundled `front-desk.mjs`), `request-desk`, `write-desk`, `write-batch`, `write-wait`, `import-through-daemon`, `keep-seen`, `code/gate/keep-daemon-wire` (the line limit), `commit-wake`, `at-asks`, `run-group*`, `run-slow`, `run-all-*`, `sync*`, `covered-id`, `narrow-lead`, `hold`, `request-abort`, `server-handover`, `busy-requests`, `busy-writes`, `nudge`, `cli/remote`, `harness/step-down`.
- Deleted once the table covers them, each named in its row's notes: the missing-capability and transport-parity cases of `promote.test.ts` (134, 143), `focus.test.ts` (86, 99, 152) and `sync.test.ts` (109).

## Rows

| Row | What | First edit |
|---|---|---|
| 011-453 | The port's types and `PORT_METHODS`; the table test pinning today's behaviour on both transports. No runtime change. | `test/daemon/requests-port.test.ts` |
| 011-454 | The RPC adapter: one pending map, one post, no `relay`. No behaviour change. | `requests-rpc.ts` with its test |
| 011-455 | The stopping guard written once. No behaviour change. | `running.ts` with its test |
| 011-456 | The socket table: no per-type arm in `handlers.ts` or `parseRequest`. No behaviour change. | `socket-requests.ts` |
| 011-457 | The drifted error text aligned. | delete `LEGACY_STRING_ERROR` |
| 011-458 | proposed: the bridge's three preserved edges. | |

Waves: 011-453 alone; then 011-454, 011-455 and 011-456 (disjoint but for two regions of `daemon.ts`: 011-454 only `onCallWait`, 011-455 the request methods); then 011-457. Dispatched after card 10 lands (lane A agreed, request 172695a5; whoever lands second rebases).

## Counts that must move

| Count | Before (`e853f65bdf`) | Target |
|---|---|---|
| pending maps in `front-desk.ts` | 9 | 1 (`rpcClient`) |
| resolve/reject post shapes in `desk.ts`, plus `relay` | 7 + 1 | 1 |
| guard copies in `daemon.ts` request methods | 8 | 1 (`#scheduling`) |
| `case` arms in `desk.ts`, `front-desk.ts`, `handlers.ts` | 21 + 15 + 24 = 60 | at most 11, all desk lifecycle |
| per-type arms in `parseRequest` | 24 | 0 |
| bridge files a new request type touches | 7 | 4 (`types/daemon.ts`, `socket-requests.ts`, `requests-port.ts`, `daemon.ts`) |
| texts a failed run-all reads, by transport | 2 | 1 |
