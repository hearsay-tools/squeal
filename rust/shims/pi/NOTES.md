# Pi host callbacks (032-97)

Private Pi 1.0.4 ESM, **not** a package entry. Only use explicitly initialized
disposable scratch and synthetic events. No worker, launch, DB, policy or
installation here. See [client](../client/NOTES.md) for facts, endpoint
trust and the envelope, [hooks](../../crates/squeal-hooks/NOTES.md) for tuples.

## Assembly

```js
import { squealExtension } from './index.mjs';

const install = squealExtension(async ({ session, cwd, phase, by, signal }) => {
  // Supplied by the scratch owner. Resolve this session's retained root,
  // not ambient cwd. Return null if unavailable. No launch on open or end.
  const facts = await lookup({ session, cwd, phase, by, signal });
  return facts; // lifecycle or registered client pins as below
});
install(pi); // one instance; install again on the replacement Pi API
```

- The resolver is trusted, not a host event. Give `endpoint`, `version`,
  `clone`, `server`, `root`, `process` as for `createClient`; for `prepare`
  also give `registration`, `command`, `skill`. The shim sets `session`,
  `agent:'main'`, `harness:'pi'`. Per-session first binding fixes clone and
  canonical root. Re-resolve on each event. No retargeting on cwd changes.
  One immutable client takes a prepare through polls, cancellation and vote.
  The optional second argument `{ client }` replaces `createClient` for tests.
- `session_start` coalesces by ID before awaiting. Resolve `open`, then
  `client.open(['start',reason],{by,signal})`. Only on `opened` or `kept`
  acquire `prepare` facts (the owner's engine handoff point) and prepare
  the same event on the same server. Only a kept reload sends `kept` with
  that exact generation, for this call alone. Never infer `handed` from it.
  No replay on a miss. Later events can resolve even after a missed
  start. `session_shutdown` silences the instance and cancels all its wakes.
  With usable outgoing context and known generation only, except on reload,
  resolve `end` and call `end('endSession',{by,signal,generation})` once.
  A missing pin leaves cleanup to expiry. Never retire an engine.
- `prepare(event,{generation,handed,kept,startedMs,by,signal,renew})`: null generation
  only until the first pin. Preserve that pin through every request. Adopt
  the first `result.generation` only from a validated current client answer.
  On run/boundary a [107 renewal](../client/NOTES.md#in-turn-registration-debt-032-107)
  can rotate a known pin. `renew(prior,next)` checks the live instance,
  context, run epoch, deadline, prior pin and lack of handed header before
  swapping synchronously. Check `renewedFrom`, `generation`, `included` and
  the receipt before delivery. No rollback or retry with null on ambiguity.
  `handed` is null or this instance's accepted generation.
  Only `registration:'included'` on timely acceptance records it. Forget on
  explicit `cleared` evidence or generation change, never on a verdict reply.
  Do not split or deduplicate mixed text in JS.
- One serial lane per session. The **original** 2 s event budget includes the
  prior write gate, lookup and any open. Return Pi output on admission to the
  callback result, or after synchronous `sendMessage` for start/wake. Vote
  once at that boundary, not on model display. The client enforces the same
  deadline. A lost vote is ambiguous. Gate the next call for up to 1 s on
  that vote (TS `daemon-writer.ts` request timeout), not a new vote budget.
  End has 3 s including that gate. Input and run cancel wake before new work,
  even during `endTurn`. Idle waits only in rpc/tui: 59 minutes per arm,
  at most three re-arms 1 s apart after early empties. An end of turn without
  an answer is sent again first, up to seven times over 32 s: no wait can wake
  a session whose end was not recorded (032-562). Input, run and shutdown stop
  that. An end that was recorded and only lost its answer is written again:
  what the agent was told is not in it, so it causes no second wake. Timers unref in the
  background. Resolvers must honor cancellation and avoid keeping Pi alive.
  JS cannot preempt synchronous host work, filesystem stalls or late timers.

## Rebinding and history (032-385)

The installed entry passes `phase` to `squeal hook bind --phase`. `end`
never starts validation. The first binding fixes root and clone. Only a
proven `unsent` first send of open, prepare or end resolves once more and
sends again in the original budget; a sent call that misses, a vote, a
poll and a wait are never resent. On a history binding (stopped:
`registration: null`, `history` epoch) every event works as usual without
an engine, including settle and endTurn. Its one idle wait keeps the usual
value and the owner answers it at once; the extension does not re-arm it
(`state.historic()`). After `squeal start` the next event resolves the
engine and later idles wait as before.

## Proof and limits

`node --test rust/shims/pi/*.test.mjs` on 22.19.0 and 26.13.0. Tests use the
production callbacks with a Pi API recorder. `socket.test.mjs` uses the real
client and disposable synthetic sockets for lifecycle, concurrent votes,
EOF and wait cancellation. `renewal.test.mjs` uses that client for run and
mixed boundary renewal, lost votes, handed suppression and observed clearance.
Only the exit test spawns Node. Client doubles exercise stalled writes,
deadline cuts and unsolicited generation changes. Prove real daemon clearance,
generation rotation,
expiry, offline lifecycle and engine startup in assembly. No real Pi, store,
launcher, process timing or installation parity claim.

TS `pi/host.ts` votes when its worker answer arrives, before `sendMessage`.
Here an exception from `sendMessage` rejects the vote and does not remember
that header. A stale context cannot accept a late wake. This is the wave's
explicit host-acceptance fence, not a D15 prose waiver. A missed settle
still owes endTurn, a silent report does not. Re-entry on reload starts a
fresh instance, so an uncleared header may repeat there as in TS.
