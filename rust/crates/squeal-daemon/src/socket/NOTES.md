# Clone socket (032-65)

Private development protocol, not the runner-host wire, CLI or a live daemon.
One connection per operation. No SQL, database path, implicit environment,
temp directory or server log in this layer.

## 66 / 69: probe and owner

* `socket::ping(&scratch, deadline: Instant) -> io::Result<Pong>` connects to
  `Scratch::socket()` and reads the immediate greeting. No registration,
  engine lookup or request worker. `Pong { version: String, clone_id: String,
  incarnation: String, lifecycle: Lifecycle }`. Protocol 1, exact
  `squeal_daemon::VERSION`, exact `scratch.clone_id()` and a fresh 128-bit
  hex incarnation per bind. Pass `socket::ping` directly to `launch::ensure`. A listener is not necessarily ready.
* `InvalidData` includes a mismatched or malformed greeting. A layout error
  is wrapped as `Other` so a missing marker isn't mistaken for a missing
  endpoint. Only connect `NotFound` / `ConnectionRefused` suggest absence.
  **Never treat a timeout, full backlog, mismatch, EOF or transient mode
  error as permission to launch, unlink or replace.** A probe is not a lock.
  Reset and EOF only allow another probe (032-542).
* A valid greeting of another version is `InvalidData` too, and carries
  `OtherVersion` (032-597). `ping_any` accepts it, for a stop only: `call`
  sends such an owner `Stats`, `Unregister` and `Shutdown` in its own version
  and refuses every other request. Never launch beside it or replace it: two
  installations would end each other's daemon in turns.
* `Server::bind(&scratch, guard.lifetime_file(), Arc::new(service))?` borrows
  the scratch handle and 66's exclusive `&File` until cleanup. Checks the
  lifetime inode and reasserts nonblocking exclusive flock on that same open
  description. No unlock here. Only this owner may remove an old validated
  endpoint: connect must fail with `ECONNREFUSED`, then device and inode must
  still match. No cached path authority. Bind under a random, unpublished
  name inside 58's 0700 directory. Chmod 0600 before exclusive rename
  (Linux NOREPLACE, macOS EXCL). No umask changes. Clients see absence
  or the private socket, never two links or the mask-derived mode. Death
  before publication can leave a staging inode, never adopted on restart.
  An unsafe published socket still blocks `Scratch::open`.
  The private-directory trust assumptions of `../scratch/NOTES.md` apply.
* The desk starts `Starting`. `server.incarnation() -> &str` identifies the
  owner. `server.ready()` advances once. `server.stopping()` is irreversible
  and leaves ping open. `server.lifecycle()` reads the current state.
  `server.finished()` before close signals an early desk exit. Successful
  `Request::Shutdown` sets Stopping before replying: acknowledge **acceptance**
  with `Ok(object! {})`, not completed teardown. 69 must serialize shutdown
  against registration and cancel/wake outstanding service waits. While
  `Starting` the desk takes validation intents and a shell SessionEnd that
  withdraws its session from the queue (032-1188). It answers `Miss`: there
  is no consumer to end. An intent accepted during the first SQLite open (including WAL
  recovery and writer contention) or the one-time store reset
  answers `preparing` instead of `accepted`, so SessionStart can explain the
  delay without claiming a registration or any results. `Abandon` (tag 20) ends the start, and a Ready desk
  refuses it with `Conflict` (032-592). No new
  dispatch after the desk observes Stopping. Drain the service, then call
  `server.close()?` to stop accepting, drain remaining socket workers (2 s
  total) and remove only the same still-validated inode. Drop is best effort.
  Keep the guard through close **and** writer shutdown. A handler that ignores
  cancellation/deadlines cannot be killed by Rust: close reports `TimedOut`
  and detaches unfinished workers. On that fault don't release the guard and
  continue in the same process with another owner. Exit after safe teardown.

## 69 / 70: calls and dispatch

Use `let owner = socket::ping(&scratch, end)?;` then
`socket::call(&scratch, &owner, &request, end) -> io::Result<Reply>`.
Reuse `owner` across calls. A fresh greeting must match its identity **before**
any request bytes go out. Even a delayed shutdown packet must name the same
incarnation. Re-probe explicitly after restart. Never automatically replay a
mutation on a broken connection. The operation may have taken effect.

Implement `Handler: Send + Sync + 'static` with
`fn handle(&self, request: Request, deadline: Instant) -> Reply`.
`Reply = Result<squeal_json::Value, Refusal>`. Success is an object built
with `squeal_json::object!`. 69 owns its service fields, not another copy of
engine or writer types here. Failures are `Busy`, `Unavailable`, `Invalid`,
`NotRegistered`, `Conflict`, `TooLarge` or `Failed`, never free-form text.
Only include bounded non-secret facts. Do not copy settings, raw diagnostics
or environment into telemetry, panic messages, logs or storage. The transport
drops its registration buffers after use. This is not memory zeroization.

* `Request::Register { settings: Settings, replace: Option<String> }`. `Settings` has
  `root`, `home`, `git`, `node`, `bundle` (`PathBuf`), `env`
  (`BTreeMap<OsString, OsString>`). Validate `scratch.validate_root(&root)`
  in service code. An empty `node` path represents no session Node (JSON
  `null` in that slot, not a missing field or a failed executable check).
  Use `settings.worktree_env(private_temp)` for both registration and hook
  evidence. Pass the environment to `Registration::new` with the absolute CLI
  bundle and a **different**, per-registration incarnation. Temp belongs to
  68. No daemon defaults or `Debug`. Compare literal path bytes via
  `as_os_str()` as well as environment entries when joining: `PathBuf`
  equality alone can fold different session inputs.
* `Status { root: PathBuf, registration: String, files: bool }` serves the last observation.
  `files: false` is compact (32 KiB including envelope), not a directory scan
  or ready/current claim. Only `true` asks for file detail. `Refresh { root,
  registration, files }` requests reconciliation with the same detail option. Return
  unavailable if not reconciled by the deadline. The service must distinguish
  history from currentness, and fence old registration replies.
* `Run { root, registration, files: Vec<squeal_store::repos::TestFileRef>, promote_ms: u32 }`
  requests 1 to 1,024 explicit project/relative-path pairs. Socket and
  `Handle::request` share `selection::valid`: at most 256 KiB of combined
  UTF-8 names, no NUL in either name, no empty, `.` or `..` path components.
  The request frame must separately fit 256 KiB including tag, envelope and
  escaping. Add `promote_ms` (1 to 120,000) to the **engine** clock for
  `engine.request(&files, until)`, not to an epoch timestamp.
  `Unregister { root, registration }` retires only that root. `Stats` requests clone-wide
  telemetry. `Differs(settings)` shares its tag and answers the name of what
  keeps this caller out of the root's engine or History, or null (032-1232). `Shutdown` is clone-wide, and so is `Abandon`, which ends only an
  owner that is still `Starting`.
* 69: `replace: None` (wire null) creates or joins identical settings.
  An explicit replacement requires the expected registration id. All
  existing-owner operations take that id just after root, even status.
  Exactly 32 lowercase hex digits. Old boolean replacements and unpinned
  packets fail decoding. This is separate from the server incarnation.
* Service calls can run simultaneously. Never hold a shared service lock over
  a wait. Recheck the deadline before mutation. Keep the compact status path
  independent of pending transitions. The desk polls nonblocking streams and
  handles at most 64 incomplete peers, 8 KiB per peer per turn. Oldest partial
  evicted first. Receive budget 2 s from accept, not reset per chunk. Only a
  complete request takes a thread: 32 for hooks (`message::hook`), 8 for
  changes/refresh, 4 for compact status, 4 for stats/file status, 1 for shutdown.
  Excess gets `Busy` or disconnect. Only hooks have a queue (032-1015): 64 more
  wait without a thread, in the order they came, until the client hangs up at
  its own limit. A refused hook had no second try, so a session was not told, or
  was told twice. Worker reply writes have at most 500 ms and never past deadline.

## Framing and limits

Four-byte big-endian body length. Frames are compact `squeal-json` D9 UTF-8.
Greeting (512 B): `[1,version,clone,incarnation,"starting"|"ready"|"stopping"]`.
Request (256 KiB): one leading binary tag byte **inside** the length, then
`[1,version,clone,incarnation,expiresEpochMs,params]`. Tags and positional
params in `message.rs`. Reply (2 MiB unless compact): `[1,incarnation,true,object]`
or `[1,incarnation,false,refusalNumber]`. Maximum 32 nested containers and
65,536 container openings plus commas. Invalid frames close the connection.
Session inputs must be UTF-8, no NUL. Explicit absolute paths up to 4,096 B.
At most 2,048 unique nonempty environment names without `=`. Reject, don't
lossily convert. Keep service objects small before encoding: frame limits
aren't an allocation limit on trusted handler code.

One absolute `Instant` budget through client I/O, at most `MAX_WAIT` (120 s).
Calls need at least one whole millisecond. Use the same host clock: transmit
an absolute expiry to charge transit, validate a remaining 1 to 120,000 ms on
receipt, then use an `Instant` again. A wall clock jump can change remaining
server time in transit. No hard realtime bound on filesystem stalls, parsing
or scheduling. Client rejects late replies. Nonblocking connect/poll use
`libc` in `sys.rs` because `std` has no Unix connect timeout or poll API.

Check from `rust/`: `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --test daemon_service -- socket::`.
The handlers in these scratch tests exercise transport, not real validation,
launch, writer or engine teardown. The joined proof belongs to 69 and 70.

One connection carries one request. After the answer to a poll of Claude's
waiting hook the handler may keep the stream (`Handler::hold`, 032-1429): its
end is the only message. It is no peer of the desk and has no thread.

## Hooks (032-91): 92 and assembly

Use `ping` and `call` as above. On the existing socket, use the same greeting,
lengths, absolute expiry and reply envelope. For JS, `body` is one **binary**
byte `0x09` or `0x0a` concatenated with UTF-8 `JSON.stringify` of the array
below. Prefix the body byte count as u32 BE. No line terminator. `payload` is
an array, not a quoted string. `success` is the entire `{hook:[...]}` object.
See [exchange v1](../../../squeal-hooks/NOTES.md) for inner examples and caps
(192 KiB payload, 1 MiB success). No change to the runner-host protocol.

```text
09 [1,version,clone,server,expiresEpochMs,[root,registration,payload]]
0a [1,version,clone,server,expiresEpochMs,[root,payload]]
   [1,server,true,success]   or   [1,server,false,code]
```

* `09` is `Request::Hook { root, registration, hook: squeal_hooks::Hook }`.
  Include the engine registration (32 lowercase hex) even for a poll,
  cancellation or verdict. `0a` is `Request::HookLifecycle { root, hook:
  squeal_hooks::Hook<squeal_hooks::Lifecycle> }`. Only open or end. Both
  routes verify the canonical scratch root in a worker before dispatch.
  Both share the places of the hooks. Return `pending` and release
  the lane. Use `Authority::wait` once. For `Action::Poll(id)` take
  `authority.poll(&pin, &id)` and retain `poll.deadline()`. On deferral return
  `Reply::Pending { wait: authority.defer(poll)?, retry_ms }` (map authority
  errors first). Both socket ends reject the just-used ID. Authority rejects
  retired IDs. Poll or cancel only the latest token. Sleep **outside** the call. Do not refresh the original wait
  budget. EOF is neither cancellation nor a vote. Never replay on loss.
* `code` is 0 Busy, 1 Unavailable, 2 Invalid, 3 NotRegistered, 4 Conflict,
  5 TooLarge, 6 Failed. Malformed requests normally disconnect. An exhausted
  lane can refuse before parsing. For success return `Ok(answer.encode()?)` in `Handler`
  with `squeal_hooks::Reply` or `LifecycleReply`. Both transport ends check
  the success shape, open vs end, echoed vote and ID, poll continuation ID
  and explicit prepare generation on answers. `miss` confirms nothing.
  After `call`, decode the object with the corresponding `::decode(&value)`.
  Check the original event's answer family in the adapter, including on poll.
  Only assembly can verify the live engine registration, generation and
  receipt authority at admission, submission and after projection. No such
  authority, SQL or business decisions here.

### Pi handover (032-96)

Match `Action::Prepare(p) | Action::PrepareHanded(p) | Action::PrepareKept(p)`
on tag 9. A kept main compact/reload (032-137) must not include a new header,
renew or settle old debt. Only `PrepareHanded` asserts that the Pi instance has the header for `p.generation` (always
Some there). Resolve and verify the actual generation as usual. Preserve the
handed flag, pin and original event in 95's continuation state. A poll alone
carries none of them. Neither socket end can check an earlier call's pin in
isolation. JS checks that pin and answer family through the final poll.

For a handed header still owed, suppress only that header, not other news.
Retry the exact clear held with the new answer. Never report that proposed
write as a durable clear. Return `squeal_hooks::Reply::Answer` for no evidence.
Use `Reply::PiAnswer { generation, report, answer, registration }.encode()`
(from `squeal_hooks`) with `PiRegistration::Included` for a held header or
`PiRegistration::Cleared` for an observed clearance of **this** generation.
A direct handed prepare cannot return Included. Enforce that in the deferred
handler too. Never renew a pin implicitly. No lifecycle or verdict changes.

`SQUEAL_NODE=/absolute/path/to/node ~/.cargo/bin/cargo test --locked -j 2
-p squeal-daemon --test daemon_service -- socket::continuation:: --include-ignored` from
`rust/` uses 95's authority, the real socket and client, synthetic answers and
scratch writers. It checks vote and cancellation, not durable delivery or
engine service binding. Without the flag, the Rust caller still tests rotation.

### Private pre-engine operation

Only after proven absence, acquire `let mut guard = ServerGuard::acquire(&scratch)?;`
from `launch`. Busy lifetime, invalid layout or uncertain probe: no takeover.
`lifecycle::client` calls `socket::local_lifecycle` with the guard and an
open or lifecycle request. The guard pins the scratch lifetime and supplies
a private incarnation. Validate request size and shape, recheck absence
and root before the callback and validate its reply against `Expected`.
No socketpair, advertised endpoint or greeting. Do not remove stale sockets here.

The callback runs on the caller's thread. It must honor the deadline and
perform only the lifecycle operation. Check prior store usability before
opening writers. Assembly owns opening writers under this guard after the
recheck, draining and closing them even on errors, then dropping the guard
**before** any ensure. No detached work. An uncooperative callback can delay
return, never make a late reply current. No engine launch, receipt or proof
of freshness. The tests use disposable clones and injected handlers, not
real delivery or JS clients.

### In-turn renewal (032-107)

For the [eligible direct Prepare](../../../squeal-hooks/NOTES.md#guarded-header-renewal-032-107)
only, compare the caller's known `prior` to the exact pinned consumer. A
null g permits first resolution at entry only, never renewal or re-resolution
after a wait. No renewal on the prepare paired with open, a handed Pi header,
a continuation or a shell call. Both socket ends reject mismatched success
shapes. This does **not** check durable debt. Service assembly must:

1. Serialize replacement under lifecycle exclusion for that binding. Keep
   server, root, engine, harness, session, agent and turn fixed. Revoke and
   drain prior authority per [95](../receipts/NOTES.md) outside map locks.
   Compare the exact prior pin and still-owed mark in the main writer job.
   Use `pin.repeat_owed(tx, &facts)?` ([87](../consumers/NOTES.md)) on a
   **later** prompt/tool. Preserve its primer bit, not the new event's guess.
   Only a committed replacement by this call qualifies. Never adopt another
   caller's successor. On conflict, ambiguity or missing debt do not publish
   renewal. Reconcile under exclusion before admitting more work.
2. Enroll that distinct g, reserve and prepare the actual held header and
   clear on the new pin. Recheck the binding, deadline and current authority
   after projection. Return `Ok(Reply::Renewed { prior, generation, report,
   answer }.encode()?)` using `squeal_hooks::Reply`. A late response cannot
   retarget the requester. On verdict, resolve the **requesting** identity,
   not the token owner. Verify the one-shot receipt and prior marks under
   the new pin before settlement. Never replay a lost response or vote.

`tests/socket/continuation` checks the JS handoff and real receipt authority
(including old-pin and cross-session rejection), with synthetic replacement
and effects. No service CAS, SQL settlement or host acceptance is proved here.

### Native open before ensure (032-113, checked in 032-218)

On a usable scratch Main, take `lifecycle::OpenPrior::observe(&scratch,
&settings, &hook)` **before** the launch check. Compare its generation and
turn or absence with the Preflight reply. Never refresh the prior. Two null
stamps alone do not rule out an intervening replacement and departure. A
zero-byte Main at start permits only the eligible ensure, not Open.

Use `socket::OpenCheck::new(target, prior)` with the exact Preflight
`lifecycle::OpenTarget::Engine(id)` or `Inactive { history }`. Supply this
check and the original literal settings, identity and harness to
`lifecycle::open_seeded(&scratch, &settings, expected, check, hook, deadline)`.
`expected` is the pinned Ready `Some(&Pong)` or `None` after proven absence.
Only the latter can join a first arriving peer or take private lifetime, and
only without an engine or history pin. Keep the returned server pin through
ensure and admission. No replay or fallback on miss, refusal, deadline or
ambiguous reply. Pair with the returned generation and exact Opened or Kept
disposition. Only main compact/reload can keep an original generation.

Tag `0x0b` is `Request::HookOpen { settings, hook, check }`. Register's six
literal fields precede `[engine|null,history|null,prior,H]` in the last slot.
`H` is the unchanged Claude Code, Codex or Antigravity lifecycle Open.
`prior` is `[generation,decimalTurn,null]` (stamp below) or
`["absent",lastReplacementGeneration|null]`. Reject the old bare `H`.
Same checked frame and 256 KiB combined limit for service and private pair.
A named history epoch requires an inactive engine and that exact peer
binding. Stats and Preflight expose no history epoch, so the shell provider
checks engine absence, not continuity of an unnamed history binding. Tag 10
remains the ordinary lifecycle route for shim opens and ends.

### Native admission (032-149)

Tag `0x0c` is `Request::Native { settings, op: native::Operation, hook }`.
Same first six literal settings as tag 11. The last field is one tuple
below. `H` is the unchanged inner Hook, native harnesses only. Service
success is `native::Reply::encode(&self, &op, &hook)`; after `call`, use
`native::Reply::decode(&op, &hook, &value)`. For actual owner dispatch and
limits see [032-197](../service/NOTES.md#trusted-native-dispatch-032-197).
No changes to tags 9 through 11.

```text
["preflight",engine|null,H]             {"native":["preflight",eligible,stamp|null]}
["leave",engine|null,expected,H]        {"native":["leave",eligible,stamp]}
["recordWait",engine|null,expected,H]   {"native":["recordWait",eligible,stamp]}
["admit",engine|null,prior,H]           {"native":["admit",route,hookSuccess]}
["resumeSlow",expected,resume,H]        {"native":["resumeSlow",route,hookSuccess]}
["control",history,H]                   {"native":["control",history,hookSuccess]}
["observe",H]                           {"native":["observe",route,hookSuccess]}
["privateVerdict",H]                    {"native":["privateVerdict","private",hookSuccess]}
```

* Preludes use unpinned Prepare inside `H`. The outer target selects an
  engine or requires absence. `expected` is the prior consumer stamp.
  Preflight eligibility is a launch hint,
  never proof of death. Leave requires a real child Stop, RecordWait an
  unguarded main slow Stop. On success return the **committed** stamp, not
  a later read. No stamp available: refuse the mutation, don't fabricate
  success. `stamp = [g,decimalTurn,leave|null]`, canonical u64 string,
  `leave = [at,nonce]` only for real-child Leave and matching admission.
  `at` is a nonnegative safe integer. Nonce and engine are 32 lowercase
  hex digits; generation adds `g`, history epoch adds `h`.
* `prior` is `"missing"`, `"paired"` (tag 11's exact g in Prepare or
  PrepareKept), or the stamp itself. Starts require pairing; an interactive
  prompt or first PreInvocation may also pair. Kept cannot offer a report.
  Wait and marked child may repeat Expected's g in Prepare. Only an unpinned
  prompt or tool can return an owed replacement header on a new g with a
  report. Require verified prior debt and this admission's own replacement.
  Under exclusion compare the real consumer, harness, turn and applicable
  leave mark. Recheck the pin and writer and repeat comparisons at mutation.
  The codec cannot establish any of these facts or transfer a receipt.
* `route` can be the exact requested engine or a history binding for an
  absent engine (`null`). For [unbound observations](native/NOTES.md),
  keep the Ready owner and latest wait ID until binding or cancellation.
* `resumeSlow` is Ready-only after a [private redirect](pair/NOTES.md).
  `resume = [policyDigest,handoffNonce|null,groupSinceMs|null,cleanHead|null]`.
  Compare the original settings, generation, durable turn, wait record,
  policy and accepted handoff at admission. Use the original unpinned main
  Prepare and its `started_ms`. Keep the **first** hook success,
  original identity, server pin, route and deadlines. Engine controls use
  tag 9. History controls require this epoch. Recheck the original event
  family and pin on poll: the request alone has only a token. Rotate on
  deferral. No retry on ambiguous loss.
* Inherited pair only: use a 32-lowercase-hex setup token, no greeting.
  `native::encode_request(&scratch, token, &request, end)` and
  `native::encode_reply(token, &request, result)` return **full frames**.
  `decode_request(&scratch, token, body)` returns `(Request, Instant)`;
  `decode_reply(token, &request, body)` returns `Result<native::Reply,
  Refusal>`, both inside `io::Result`. Supply bounded bodies **without**
  the four length bytes. Preserve the tighter local deadline. No engine,
  history controls or Pending. An absent-target admission returns route
  `"private"`. Pair assembly must enforce one operation, then at most one
  `PrivateVerdict` on that same channel matching the exact offered report,
  settings and identity. The codec validates individual frames, not their
  sequence, exclusive lifetime, suspension or settlement.

### First Fast on an inactive peer (032-235)

On the pinned Ready service, use `Client::admit(None, Prior::Missing,
hook, cancelled)` for an unpinned, unguarded main Stop after the owner has
checked launch suppression. Active Codex and Antigravity Stops are quiet.
Active Claude Code Stops still qualify. Only this missing case can return
`Route::Unbound` with `Pending`. As for registered observations, consume
`Exchange::poll` or `cancel` on the latest wait. Tag 12 `Operation::Observe`
rotates the token or echoes exact cancellation. Fast never follows an engine.

Return the same terminal `Route::History(epoch)` and `Answer` whether on
admission or after polling. Use `generation: Some(opened_generation)` from
the actual first registration and `report: None`. No vote. The caller checks
the original admission again on Poll and passes through this generation. It
cannot prove the opening or identify a substituted generation from a missing
prior. The owner must fence absence and supply its own committed generation.
A bare Observe carries neither prior nor event. Do not treat successful frame
decoding alone as authority. Private admission is separate and never parks.
