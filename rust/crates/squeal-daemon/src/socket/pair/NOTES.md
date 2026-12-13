# Private operation (032-151)

For the dedicated hook process, **before** any lifetime acquisition. No
service, detached helper, shell, probe, ensure, endpoint, greeting or Ready.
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
   Only Preflight may run conditional Git, outside lifetime ownership.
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

## Slow observation only (032-215)

`socket::pair::slow::start(dev, scratch, anchor, token, &request, by,
&cancelled)` uses the same dedicated parent, private clone, fresh public
pair nonce, descriptor isolation and cleanup as above. Pass the original
hook deadline and `AtomicBool`. The only input is 149's `Request::Native`
with `Admit { engine: None, prior: Expected(stamp) }`, no leave mark,
main `Prepare` with no generation of its own, `StopSlow { guarded: false }`.
No progress, digest or secret. This is a separate `private-slow` entry,
**not** an ordinary Admit or an extension to the clone socket.

* `io::Result<Result<slow::First, Refusal>>`: errors are terminal. Preserve
  the first reply. `First::Private { reply, held }` keeps `(Pair, end)`
  only for a held answer. Use 161's private path with **that** end and
  the original nonce for the exact vote. Private Pending is invalid.
* `First::Ready { owner, op, reply }`: the child has exited. Use that
  `Pong` as `Target::Ready`, that `Admit` and its checked `Reply::Hook`
  with the original hook and settings in 161's `Exchange::received`.
  Recheck cancellation before output. Send controls only to the same
  engine (9) or history epoch (12), including cancellation of a forwarded
  Pending. Never resend Prepare. The pair alone wraps this first live
  success as `{ready:[1,token,version,clone,incarnation,engine|null,success]}`.
  This checks shape and binding, not evidence of actual owner selection.
* Replace the refusing closure in `slow/observer.rs::inherited` at join.
  Capture scratch and token. It receives `(&Request, observer_time::Local,
  &Watch)`. Authenticate the actual generation/turn. Call `watch.check()`
  synchronously before effects, cloning it into jobs. Use `sleep_until`
  outside ownership. Drain before returning or sleeping. Supply either
  `Finish::Private(frame, held.map(Box::new))` with writers closed and only
  a suspended offer, or `Finish::Ready(first_pong, Box::new(reply))` from
  the authenticated transfer. No admission, transfer or CLI wiring here.

Initial frame expiry covers startup and admission to the callback only
(2 s). The parent caps observation at the earlier of its original deadline
and one hour. Child clock 190 starts before input, debits pre-entry time and
caps **all** work at one hour. Terminal I/O and verdict share at most 2 s
within those bounds, not 2 s per frame. Parent reserves 20 ms for cleanup.
Parent checks cancellation every 25 ms during the long wait. Child polls
for EOF or premature data during sleep and at each check. This cannot
interrupt arbitrary callbacks or retract a job past its final check.
Cancellation during a short exchange can race a commit. No retry on loss.
EOF **after** a complete verdict is required, not a second cancellation.
EOF without a complete verdict never pays. No D15 exception.
