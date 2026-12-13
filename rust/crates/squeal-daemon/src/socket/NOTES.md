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
* `Server::bind(&scratch, guard.lifetime_file(), Arc::new(service))?` borrows
  the scratch handle and 66's exclusive `&File` until cleanup. Checks the
  lifetime inode and reasserts nonblocking exclusive flock on that same open
  description. No unlock here. Only this owner may remove an old validated
  endpoint: connect must fail with `ECONNREFUSED`, then device and inode must
  still match. No cached path authority. Bind then immediately chmod 0600
  inside 58's 0700 directory before announcing. No umask changes. Death
  between bind and chmod can leave a wrong mode. Even a stale socket like
  that blocks `Scratch::open`. Fail closed, discard the disposable fixture
  and have the developer inspect the orphan, don't repair it on open.
  The private-directory trust assumptions of `../scratch/NOTES.md` apply.
* The desk starts `Starting`. `server.incarnation() -> &str` identifies the
  owner. `server.ready()` advances once. `server.stopping()` is irreversible
  and leaves ping open. `server.lifecycle()` reads the current state.
  `server.finished()` before close signals an early desk exit. Successful
  `Request::Shutdown` sets Stopping before replying: acknowledge **acceptance**
  with `Ok(object! {})`, not completed teardown. 69 must serialize shutdown
  against registration and cancel/wake outstanding service waits. No new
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
  in service code. Supply these values to `WorktreeEnv::new(root, private_temp,
  home, git, Some(node), env)` and `Registration::new` with the absolute CLI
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
  telemetry. `Shutdown` is clone-wide.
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
  complete request takes a thread: 8 for changes/refresh, 4 for compact status,
  4 for stats/file status, 1 for shutdown. No queue. Excess gets `Busy` or
  disconnect. Worker reply writes have at most 500 ms and never past deadline.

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

Check from `rust/`: `~/.cargo/bin/cargo test --locked -j 1 -p squeal-daemon --test socket`.
The handlers in these scratch tests exercise transport, not real validation,
launch, writer or engine teardown. The joined proof belongs to 69 and 70.
