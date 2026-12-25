# OpenCode callback assembly (032-98)

Private ESM, **only** for explicitly initialized, disposable scratch. No
plugin entry, package change, discovery, bridge, subprocess, launch or DB.
Use the OpenCode 1.18.35 callback shapes in `src/harness/opencode/api.ts`.
The caller supplies the installation and the trusted directory binding:

```js
import { squealPlugin } from './index.mjs';

const binding = { endpoint, clone, version, server, registration, root,
  process: [harnessPid], command };
const plugin = { id: 'squeal', server: squealPlugin({
  directory, worktree, binding, bin, path: shellPath,
}) };
const hooks = await plugin.server({ directory, worktree, client });
```

- `directory` and `worktree` are exact absolute host paths (`worktree`
  defaults to `binding.root`). Mismatch or absent binding: no hooks. `bin`
  is the absolute package bin directory. `path` is an optional fallback
  PATH, not read from the process. Host-provided PATH wins. No Node probe.
  The caller checks eligibility and supplies plain, immutable facts. See
  [client](../client/NOTES.md) for all pins, process forms and limits.
  `root` is the canonical registered worktree, `command` the display string.
  Neither the host's tool cwd nor a session event selects a socket or root.
- Call `server` once per instance. Each gets its own sessions, pins, primer,
  Stop budget, turn epochs, waits and disposal. Only arrival counts are
  shared across module evaluations, as in `opencode/arrivals.ts`. Each
  `createClient` adds `harness:'opencode'`, `skill:null` and either
  `session:rootID, agent:'main'` or `session:rootID, agent:leafID`.
  Missing ancestry, cycles, more than eight hops or reserved child `main`
  give no identity. A failed lookup doesn't suppress PATH setup.
- First `chat.message` coalesces `open(['register'])` and then
  `prepare(['register'])` with **that** generation. An opened pin is not a
  successful header. Only `registered:true` switches subsequent messages to
  `['prompt',true]`. Tool answers may supply a primer and a pin but don't
  register the instance for prompts. Pass the original `startedMs` and
  absolute `by`, `generation:null` only before learning a pin. Adopt a
  validated first generation only while still unpinned. For prompt/after,
  capture `turn.count(sessionID)` before lookup. The private deadline adds
  `current()` for this arrival and instance, false from disposal entry.
  `prepare` gets a synchronous `renew(prior,next)` for those boundaries.
  Only a live consumer at that prior pin can rotate it. A concurrent open,
  message, abort or retirement fences the old renewal. Check `renewedFrom`,
  new generation and receipt against this call's own swap before voting.
  An accepted swap changes neither `opened` nor `registered`. No rollback
  or replay on a lost operation or verdict.
- `session.deleted` uses `endSession` for a root, `endConsumer` for a child.
  Child idle ends only that child. Both need a known generation: with
  none, nothing is ended (a null end could retire a successor). `dispose`
  cancels this instance's waits, drains registrations and idles, and calls
  only `endConsumer` with pins opened by this instance. Never dispose by
  null or by inferred ownership from a tool. A lost open reply is not
  authority to clean up a successor. End is best effort, not proof of
  removal. The server must fence both generations and turns.

## Rebinding (032-385)

The installed entry passes `resolve({phase,by,signal})` with the load-time
`binding`, which may be absent. Absent binding and no resolver: no hooks.
The first binding fixes root and clone; a resolution elsewhere is ignored.

- Every `chat.message` resolves first (phase `prepare`), so a stop, an
  ordinary edit or `squeal start` reaches that prompt, not one event later.
  No confirmed binding: no news on that message. Other events use the
  cached binding and resolve only when none is cached. `shell.env` never
  resolves.
- A refused `NotRegistered` or `Conflict` is not resent in that event; it
  drops the cached binding for the next safe boundary. A conflicting
  generation keeps being refused: no reopen, no takeover.
- Only a proven `unsent` first send resolves once more and sends again in
  the same budget. A sent call that misses is never resent; no vote,
  poll or wait is retried. Generation, `opened`, `registered` and the
  original budget stay across a rebind; only the client changes.
- End resolves with phase `end` only when its cached binding is gone or
  unsent. Those facts serve that cleanup only and never start validation.
- On a history binding (stopped) the plugin asks register, prompt, after,
  Stop and endTurn as usual, and one idle wait with the usual 59-minute
  value. The owner answers it at once with real idle news or null; the
  plugin never re-arms it (`turns.mjs`), so nothing holds the history-only
  owner past its idle exit. The first idle on a live engine waits as
  before. A wake for a file that finishes only after `squeal start` while
  the session stays idle is not covered here (open, 032-385 P2).

## Timing and receipt boundary

Lookup shares the event's 2 s. Idle uses the last non-null wait, capped at
1,500 ms, plus 500 ms (2 s until known), including `promptAsync`. Wait is
59 minutes with unreferenced client I/O, up to three re-arms 1 s apart after
early empty results or misses. An end of turn without an answer is sent again
first, up to seven times over 32 s, and so is the end that a Stop without an
answer still owes (032-562): no wait can wake a session whose end was not
recorded. A new message stops that. A continued turn stays `continued`, so an
end recorded late leaves its own finished failures to the next prompt, as
before. No separate child process to monitor the
host PID. A wake has a fresh 2 s for `promptAsync`. Disposal has 3 s, with
500 ms reserved for cleanup. Only an outstanding Stop may store on disposal,
with `session.prompt({body:{noReply:true,parts:[...]},...})` after checking
`messages(limit:1)` and rechecking arrivals. No inference from history alone.

Like `bridge-client.ts:heldAnswer`, the plugin accepts a timely answer and
votes **before** SDK prompt acceptance, part insertion or display. It waits
for the verdict exchange, not proof of durable commit. TS grants the bridge
up to another 2 s to exit after the signal. This client charges the verdict
to the original deadline, as 032-92 requires. `deadlines.test.mjs` verifies
one shared deadline and actual aborts. A lost verdict can repeat news from
the server. A refused, timed-out or overtaken continuation keeps the local
copy for one root boundary. Only an exact echo consumes that copy early.

## Correctness races for review, not D15 wording exceptions

Probed `src/harness/opencode/turns.ts` on Node 26.13.0 with `pnpm exec tsx`,
a synthetic `ask` and SDK, not a live bridge, writer or model:

1. `message`, silent Stop, gate the wait after simulated acceptance, inject
   another `message`, then resolve the wait with `{text:'awake'}`. TS ignores
   the replaced waiter: no continuation, `take` returned null. A positive
   verdict could already have spent the report. In `wake.test.mjs` the real
   client sends the positive verdict and the synthetic socket withholds its
   ACK. The shim takes local possession synchronously at acceptance. The
   overtaking message gets the text once, no continuation. Cancellation
   **before** acceptance gives no positive verdict or held text. No transfer
   across deletion, generation change, instance or root.
2. Echo the wake through `message` inside `promptAsync`, then return an SDK
   error. TS `take` returned `awake` again. The shim doesn't re-hold text
   whose echo already arrived. The reverse order (refusal then echo) also
   leaves no duplicate. See `wake.test.mjs` and `turns.test.mjs`.

Run `node --test --test-reporter=spec rust/shims/opencode/*.test.mjs` on
22.19.0 and 26.13.0 and `bun test --timeout 10000 rust/shims/opencode/*.test.mjs`.
`renewal.test.mjs` races ordinary and renewed answers, stalled votes, lookup,
replacement and disposal during drain. Synthetic SDK and disposable Unix
socket only. Still prove actual service
binding, writer outcomes, expiry and restart at assembly. Shipping imports,
Bun packaging, installation and matched launcher measurements remain later.
