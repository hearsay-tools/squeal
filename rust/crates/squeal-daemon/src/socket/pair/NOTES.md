# Private operation (032-151)

For the dedicated hook process, **before** any lifetime acquisition. No
service, detached helper, shell, probe, ensure, endpoint, greeting or Ready.
`Pair` is available without the allocator. Only the `daemon-allocator`
development executable has the inherited entry. It currently refuses every
complete frame with `Unavailable`, even a malformed payload. That is not
validation. Bad framing or layout closes the connection without a reply.

## Join

1. Supply an explicitly configured, trusted absolute `squeal-dev` executable,
   `&Scratch` and canonical anchor of that initialized clone. Generate a fresh
   non-secret pair incarnation (32 lowercase hex digits). Never use a receipt,
   history epoch, wait id or credential. Only `private-pair`, anchor, clone id,
   incarnation and exact version are in argv. Environment cleared, cwd `/`,
   stdout and stderr null. One unnamed Unix stream socketpair via child stdin.
   No fork from the child. In particular do not inherit stdin into another
   process. Parent assumes the dedicated hook and its deadline thread, no
   concurrent non-CLOEXEC descriptor creation or competing child reaper.
2. Use 149's `socket::native` request encoder. `Pair::start(dev, scratch,
   anchor, token, &packet, by)` accepts one **framed** packet and returns
   `(pair, body)`. Decode the **body** with the token and original request.
   Immediate answer or refusal: require `pair.finish()?`. Only on a validated
   terminal offer, keep `pair` across output. Pass one framed PrivateVerdict to
   `pair.verdict(&packet)?` and validate its returned body. Both consume the
   pair. No Pending, continuation or second operation. No retry on loss.
3. Replace only the refusal closure in `child::inherited`. Decode body against
   scratch and token; validate the allowed initial operation and root before
   state access. Use the earlier of the packet expiry and `by`. Return a framed
   reply and `None`, or a framed terminal offer and `Some(Box::new(...))`.
   That callback must retain the exact suspended book, expiry, identity and
   effects. Validate the verdict body against all of them and its own expiry
   before resume. Return a framed ack. The transport cannot infer a vote from
   an EOF. A complete verdict followed by write EOF is required. Extra or
   incomplete bytes instead abandon the callback. No token reaches a successor.
4. Joining writers still requires proven endpoint absence, exclusive lifetime,
   recheck, prior store checks and fencing. Drain and close writers before
   releasing lifetime and before handing out a suspended report (142). No
   guard, writer or transaction over output. No path here authorizes a write.

## Bounds and loss

Four-byte BE length, 1..256 KiB request body, 1..2 MiB reply body. One parent
budget through spawn, exchange, output and reap, capped at 2 s. I/O and
normal exit must fit before the last 20 ms reserved for failure cleanup.
Child has its own 2 s absolute budget from entry through any verdict, not
renewed by progress. Handlers must honor it independently. Caller watchdog
`_exit` closes descriptors without running Drop; a child waiting for bytes
sees EOF or expiry and exits, then relies on OS reparenting and reaping.

Normal finish requires EOF, no trailing bytes and confirmed successful exit.
On abandonment or error Drop disconnects and kills only the still-running
**direct private child**, then reaps synchronously. No PID from a request or
endpoint is signalled. No hard realtime guarantee against a stalled filesystem,
exec, scheduling or kernel wait after SIGKILL. A future writer must tolerate
crash at any point: EOF or kill is not rollback. Unvoted offers stay owed;
an immediate effect or delivered verdict can already have committed, even a
prefix across stores. Never infer success, compensate or replay on loss.
EOF cannot interrupt a running callback. Bound its work and retain lifetime
through cleanup, even when the caller has gone away.
