# Pi and OpenCode clone client (032-92)

Private ESM. No launch, store, policy or host insertion. Use only a trusted clone.
`liveEndpoint({clone, runtime, common})` resolves the shipping socket under
XDG or the private system temp directory, with a clone-local fallback.
Supply the same runtime and common directory on the binding. `stats` reads
tag 7, pinning the first Ready incarnation on that connection. Pass its
`server` back on later calls. Hook requests always require an existing pin.
The endpoint and pins come from its owner, **not** from an untrusted
host event. See [scratch](../../crates/squeal-daemon/src/scratch/NOTES.md),
[socket](../../crates/squeal-daemon/src/socket/NOTES.md) and
[hook v1](../../crates/squeal-hooks/NOTES.md) for wire types and limits.

## Calls for the host adapters

```js
import { createClient } from './index.mjs';

// One retained binding per consumer. Example Pi start on an existing owner.
// `pins` is the owner's binding: an engine `registration`, or while stopped
// `registration: null` with a `history` epoch. Never neither for open.
const facts = { endpoint, clone, version, server, root, harness: 'pi',
  session, agent: 'main', process: [harnessPid], command, skill, ...pins };
const origin = ['start', 'resume'];
const client = createClient(facts);
const opened = await client.open(origin, { by, signal });
// An open is not engine readiness, and a history open is no engine at all.
if (opened.kind === 'opened') {
  const result = await client.prepare(origin, {
    generation: opened.generation, handed: null, startedMs, by, signal,
  });
  if (result.kind === 'answer') {
    const accepted = acceptInHost(result.answer); // boolean, not model display
    if (result.vote) await result.vote(accepted);
  }
}
```

- `endpoint` must be the full canonical socket path, `clone` 16 lowercase
  hex digits, `version` the **expected** package version, `server` and
  `registration` distinct kinds of pin (32 lowercase hex digits each).
  A history binding (032-384/385) has `registration: null` and `history`
  `h` plus 32 lowercase hex digits instead: never both. `client.history`
  says which. It serves the stopped notice, owed news, votes and cleanup
  with no validation engine, and never stands in for a stale engine pin,
  `root` the explicit canonical registered worktree. `harness` is `pi` or
  `opencode`; give `session` and `agent` even for ping. Use `main` for Pi.
  `process` is null, `[pid]` or `[pid,startTime,pidNamespace]`. Supply a
  display `command` and `skill` (path or null, always null for OpenCode)
  for engine calls. Invalid binding throws `TypeError`. Pass plain data.
- `open(origin, {by, signal?})` returns `{kind:'opened', generation}` on
  success with a new registration. A Pi reload can instead return
  `{kind:'kept', generation}`. For its paired prepare only, pass that same
  g-token as both `generation` and `kept`. Never combine it with `handed`.
  Keep says nothing about delivery, even on a paid generation.
  `end('endSession'|'endConsumer', {generation, by, signal?})`
  returns `{kind:'ended', count}` (0 or 1 target processed, not removals).
  Use one call per target, sessions then consumers under one deadline.
  `endConsumer` is OpenCode only. Do not end a whole session on disposal.
  Open uses tag 19 `[root,target,hook]`, the target being the registration
  or history epoch, so a stale open cannot reach a successor on the same
  server. An open with neither pin fails before I/O. End uses tag 10
  `[root,hook]` with an exact generation; a null generation fails before
  I/O. Neither needs an engine. No off-daemon socketpair here.
- `prepare(event, {generation, startedMs, by, signal?, handed?, kept?})` uses tag 9
  `[root,registration,hook]`, or tag 18 `[root,history,hook]` on a history
  binding; its polls, cancels and vote use the same tag and pin. Use v1 origin, event and answer tuples, not
  raw host objects. `generation` is the known g-token. Use explicit null only
  before a first pin, to resolve at entry. `startedMs` is the original entry
  epoch ms. Success:
  `{kind:'answer', generation, answer, registration, vote}`. Check `kind` even for
  `['report',null]` (silent Stop). Preserve optional delta fields by arity.
- Pi: `handed` is null/absent or the same g-token as `generation`. The latter
  appends that g-token after the event. Remember `result.generation` only for
  the same binding and after timely acceptance of an `"included"` header.
  Keep that memory across an ambiguous clear or lost vote. Send it on the next
  prepare. Forget it on `result.registration === "cleared"` for that same
  generation. `registration: null` says nothing about a header. A held report
  may be other news, a clear retry, or mixed. Do not inspect or strip the
  text. The result field is not the engine pin in the input binding.
- `vote` is null unless held. Call `await vote(true|false)` **once** at
  timely host acceptance or rejection. Only `{kind:'verdict', accepted}`
  confirms that exact report and vote. Never replay on loss. EOF, timeout,
  aborted I/O and malformed or stale replies are `{kind:'miss'}`, as is a
  daemon miss. None proves absence or that a mutation did not land. Valid
  server refusals give `{kind:'refused', reason}`. Do not retarget a call.
  Only the first send of `open`, `prepare` or `end` can return
  `{kind:'unsent'}`: it failed before any byte was written (connect error,
  a replaced server's greeting, not Ready). The host may resolve its
  binding once and send that call again within the original budget. A
  poll, cancel or vote never reports `unsent` and is never retried.
- `by` is an absolute integer epoch ms for **all** I/O including the vote.
  Foreground at most 120 s. Supply the actual shorter host budget. A
  `['wait',ms]` has at most `ms` (1..3540000), at most 2 s per exchange.
  Pending replies sleep 1..1000 ms outside the connection, then poll using
  the new w-token. Reuse anywhere in this wait is a miss. The client keeps
  one token per poll until the wait ends. Wait sockets and timers are
  unreferenced. Use an independent `AbortController` per wait or instance. Aborting closes that
  call and invalidates its vote. A known wait gets one best-effort cancel
  within the original budget. No token before first response; expiry is
  authoritative. Re-arm and disposal ordering belong to the host.

## Boundaries

Each connect checks the canonical, owned, non-world-writable runtime or
common directory, or canonical sticky root-owned `/tmp` for temp endpoints.
It checks the private 0700 owner folder, 0600 single-link socket, protocol,
version, clone, server and Ready before writing. As with scratch, this
does not defend against same-uid replacement or filesystem stalls.
Frame limits 512 B / 256 KiB / 2 MiB (greeting / tagged request / reply), inner 192 KiB / 1 MiB. No clock
synchronization: the client also checks monotonic elapsed time. The daemon
must fence generation, registration and effects through submission.

No D15 host parity claim. The Pi instance owns handed memory, not this
stateless client. The daemon owns durable evidence. Check the installed Bun
import allowlist at packaging. The synthetic shim tests exercise no installed
plugin or launcher.

From the repository root run `node --test rust/shims/client/*.test.mjs` on
22.19.0 and 26.13.0. `bun test rust/shims/client/*.test.mjs` is an additional
compatibility check. These tests bind disposable synthetic sockets only. With
`SQUEAL_BIN` set, `test/bench/shipping.test.ts` reads Stats from a real
shipping daemon in a disposable clone.

## In-turn registration debt (032-107)

For Pi run/boundary or OpenCode prompt/after, capture the **original**
consumer binding and turn before `prepare`. Supply a synchronous local
compare-and-swap. For example, with a new binding object on each replacement:

```js
const binding = active.get(key);
const epoch = binding.epoch;
const result = await binding.client.prepare(event, {
  generation: binding.generation, handed, startedMs, by, signal,
  renew(prior, generation) {
    if (active.get(key) !== binding || binding.epoch !== epoch ||
        binding.generation !== prior || binding.handed != null) return false;
    binding.generation = generation;
    return true;
  },
});
```

The client checks the complete direct `renewed` reply and original budget
before calling `renew` once. The callback must check all local identity and
liveness facts, including disposal, before changing the pin. Do not await,
throw or do I/O. Absent callback or anything but literal `true` gives a miss,
no exposed vote. First resolution from null is an ordinary answer, never a
renewal. Pin it only if still the same unpinned binding. Never fall back to
null to recover a stale pin.

Successful renewal returns the usual `kind: "answer"` with `renewedFrom`
(the prior g), the new `generation`, required `vote`, and `registration`
`"included"` for Pi or null for OpenCode. The pin change precedes acceptance,
not confirmation. Recheck binding, epoch, generation and budget before host
use. On timely Pi acceptance remember **the new g** even if the vote reply
is lost. Never revert the pin or replay on loss. Abort superseded work. The
stateless client cannot observe a host's replacement by itself. Callback
wiring and the durable server CAS are separate assembly work.
