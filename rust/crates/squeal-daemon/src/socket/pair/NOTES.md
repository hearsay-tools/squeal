# Private operation (032-151)

For the dedicated hook process, **before** any lifetime acquisition. No
service, detached helper, shell, ensure, endpoint ownership or greeting.
`Pair` is available without the allocator. Only the `daemon-allocator`
development executable has the inherited entry. It serves one validated
native operation (032-197). Bad framing, family or layout closes the
connection without a reply.

## Join

1. Supply an explicitly configured, trusted absolute `squeal-dev` executable,
   `&Scratch` and canonical anchor of that initialized clone. Generate a fresh
   non-secret pair incarnation (32 lowercase hex digits). Never use a receipt,
   history epoch, wait id or credential. Only `private-pair`, anchor, clone id,
   incarnation and exact version are in argv. Environment cleared, cwd `/`,
   stdout and stderr null. One unnamed Unix stream socketpair via child stdin.
   Conditional Git runs outside lifetime ownership.
   Never pass the inherited socket to Git. Parent assumes the dedicated hook and its deadline thread, no
   concurrent non-CLOEXEC descriptor creation or competing child reaper.
2. Use 149's `socket::native` request encoder. `Pair::start(dev, scratch,
   anchor, token, &packet, by)` accepts one **framed** packet and returns
   `(pair, body)`. Decode the **body** with the token and original request.
   Immediate answer or refusal: require `pair.finish()?`. Only on a validated
   terminal offer, keep `pair` across output. Pass one framed PrivateVerdict to
   `pair.verdict(&packet)?` and validate its returned body. Both consume the
   pair. No Pending, continuation or second operation. No retry on loss.
3. `child::inherited` decodes and checks expiry before `service::private::dispatch`.
   Only Preflight uses `preflight::child`. `Initial` on a proven zero-byte
   Main start yields eligibility without writers or a stamp. Otherwise
   consume `Ready` with the exact returned owner. Leave, RecordWait and
   Admit open a private owner directly, requiring an existing store.
   No unavailable route falls back to another owner.
4. `prepare` runs the decision in `Private::with_call`. Only paired
   registration collection is admitted on history. A held report suspends
   the book, releasing writers and lifetime before output. Only an exact
   same-pair vote with matching literal settings, identity, report and EOF
   may resume that book. Another lifetime owner invalidates the suspension,
   even if it has already left when the vote arrives.

## Bounds and loss

Four-byte BE length, 1..256 KiB request body, 1..2 MiB reply body. One parent
budget through spawn, exchange, output and reap, normally capped at 2 s. I/O and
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

## Waiting Stop (032-267)

An unguarded main Slow uses `private-pair` too. Only waiting for its first
reply byte can exceed 2 s. The parent checks cancellation every 25 ms and
keeps the original hook deadline. The child checks the socket during sleep
and again before effects. EOF or early data abandons the wait. Only a held
answer allows the usual terminal verdict.

`service::private::wait` releases its private owner between steps. A Ready
ping after a confirmed RecordWait can end the pair with a bounded redirect:
`["resumeSlow",pairToken,incarnation,stamp,resume]`. This is not a decision
or a Pending. The client checks token and stamp, requires EOF and clean exit,
then sends one [native resume](../NOTES.md#native-admission-032-149) to
that Ready incarnation. Never fall back or replay on loss.
