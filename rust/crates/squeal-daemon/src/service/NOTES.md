# Private clone service (032-69)

Development driver only. Not `squeal`, a hook, a migration or a live writer.
Use trusted **disposable** clones and synthetic, non-secret inputs. The developer,
project code, executables and private filesystem are trusted as in
[58](../scratch/NOTES.md). No other service may use these fixtures.

## 70 / 71: invocation

From `rust/` (add `--release` and change `debug` to `release` on boat.dev):

```sh
export GIT_NO_REPLACE_OBJECTS=1
~/.cargo/bin/cargo build --locked -j 2 -p squeal-daemon --features daemon-allocator --bin squeal-dev
D="$PWD/target/debug/squeal-dev"
B="$PWD/../plugins/claude-code/dist/cli/squeal.mjs"
```

Prepare canonical absolute UTF-8 0700 directories. Run git init/commit/worktree
add with `umask 077` **in the git child**, never change the daemon's umask.
`C` is a stable root of this clone. `R` is the root to register, possibly `C`
itself. `H` is the fixture home. `G` and `N` are absolute git and session Node
executables. For native pytest set `N` to the empty string and pass an
absolute `B`; only JS hosts need the matching bundle to exist. Keep PATH
explicit even without Node. `tests/service/native_hosts.rs` exercises that
case. For node:test use a project with an explicit name and the desired
`node` or PATH. `tests/service/mod.rs` gives an example. Supply dependencies
as in the engine fixtures. No ambient worktree variables are copied. Feed
only the environment that this session should have,
including PATH, as UTF-8 `NAME=value` records separated by NUL, then EOF. No
`env -0`, shell expansion of secrets or variables in command arguments.

```sh
"$D" init "$C"                   # once: {clone}
"$D" ensure "$C"                 # {server,launched}; save server as S
"$D" ping "$C"                   # {server,lifecycle,version,clone}
"$D" stats "$C" "$S"
printf 'PATH=%s:/usr/bin:/bin\0GIT_NO_REPLACE_OBJECTS=1\0' "${N%/*}" |
  "$D" register "$C" "$S" "$R" "$H" "$G" "$N" "$B"  # {registration}; save as A
"$D" status "$C" "$S" "$R" "$A"
"$D" refresh "$C" "$S" "$R" "$A" files
"$D" request "$C" "$S" "$R" "$A" 5000 app x.test.mjs
"$D" status "$C" "$S" "$R" "$A" files
"$D" unregister "$C" "$S" "$R" "$A"
"$D" shutdown "$C" "$S"
```

* One compact JSON object on stdout. Exit 0 for success, 1 for
  `{"error":"Invalid"}` or another [65 refusal](../socket/NOTES.md).
  `serve C` instead of `ensure C` runs a foreground owner until exit.
  `serve-inherited` is for [66](../launch/NOTES.md) only. Do not retry it
  directly. For tests, `serve C --quiet-ms N` and `serve-inherited C
  --quiet-ms N` replace the default host retirement delay with N milliseconds.
  Both server paths check actual jemalloc settings. `ensure`
  passes only bus discovery inputs. `launched` is `"scope"` (Linux user
  scope), `"setsid"` (session, **not** cgroup isolation), or null (join).
  Check actual cgroup/session independently with `stats.pid`.
* `ping` reports `starting`, `ready` or `stopping`. Pin `S` from a ready
  endpoint. All other calls connect and validate version, clone, incarnation
  and ready lifecycle at send time. No automatic replay. A stale sender
  cannot stop a replacement. A server ID is not a registration ID.
* `register` returns an **asynchronous** registration, not a successful host
  handshake or a result. Identical settings join. Changed settings require
  the expected old `A` as one extra argument after `B`. An old ID cannot
  create a missing root or affect a successor. Save the returned ID. The
  handler checks the real root and settings before retirement and again
  before starting. Actual bundle and host verification is engine work.
* `status` and `refresh` take an optional final `files`. Both return
  `{registration,fresh,observation,files,hostPids}`. `status` adds `trace`
  and includes host PIDs even without `files`. Last status is never fresh.
  Without detail it reads only the bounded last observation and telemetry. Refresh
  waits for a new ready, nonquiet reconciliation and peer check, never falls
  back to last. This does not wait for all tests, nor prove an atomic disk
  view. Recheck the registration after any wait, including reply projection.
* `observation` has `atMs` (clone clock), `revision`, `ready`, `quiet`,
  `running` (through ack), `executing`, `pending`, `conflict`, `held`,
  `fileCount`, `hosts`, `events`, `problem`, `lastLoss`, `idleDue`,
  `unsatisfiable`, `notifications` and `latest` (last committed transition
  `[id,revision]` or null, within this registration). Ready is requestable,
  not passing. `files` is null unless requested. Each file:
  `{project,path,key,current,phase,known}`. Phase is queued/running/settled/
  unknown or null. Known is null or `{runId,revision,recordedAt,pass,fail,
  skip,unknown}`. Counts include file checks. Known is history, even if its
  revision matches. Require `current` at the inventory key and check outcomes.
  Quiet files are not current. A current failure is still a failure.
* `request` takes promotion ms (1..120000) then 1..1024 project/path pairs.
  Returns `{registration}` for acceptance only. A rekey can supersede it.
  `unregister` returns `{registration,failed,cleanupFailed}` after fencing.
  `shutdown` returns `{drained:true,writers}` after writer joins. Wait for foreground exit or
  verified lifetime release before discarding a fixture. Socket absence
  alone is insufficient. Verify direct child exit separately after a crash.

* `bench-run C S R A --all --wait [--timeout-ms N] [--settle-analysis]`
  promotes misses in the owner, not through the bounded `request` selection.
  The client polls that same registration after a forced reconciliation,
  for at most 600000 ms. Analysis adds code and lint settlement at that revision.
* `bench-status C S R A [--json] [--wait N] [--] [file...]` renders D9 from
  the explicit scratch databases and a pinned owner heartbeat. Wait selects
  test closures and named lint (all if pathless), checks the keys again
  after rendering, and wraps JSON in `{selection,wait,status}`. Both bench
  commands exit 0 on pass, 1 on failure, 3 on unknown or unavailable evidence.

## Limits and failure handling

* 30 s driver deadline per socket operation, including transit. Close stdin
  promptly: reading local registration input waits for EOF. Max 256 KiB and
  2048 entries, then the socket's separate framed limits apply. Compact
  status 32 KiB. File projection caps at 2048 files, 2048 host PIDs and 1 MiB
  combined variable fields before the 2 MiB frame limit. The owner counts checks
  by reference and copies only admitted fields. The budget counts UTF-8 bytes
  before JSON escaping, not serialized frame bytes. No raw diagnostics, settings or session
  values in service output. Not memory zeroization or a sandbox for test code.
* 32 owner slots including starts and retirements. Shared Local slots:
  the CPUs at startup, as the most that `hostSlots` can be. The limit in use
  is the pool of all the user's daemons on this computer (`pool.rs`,
  `host_pool/NOTES.md`): `capacity.hostSlots`, default `max(1, cpus - 1)`,
  and the background ceiling, read from each registration's user config.
  Unleased edits can exceed that limit. See [68](../registration/NOTES.md)
  for the owner mailbox, boot, polling and quiet behaviour. See 65 for
  independent bounded socket lanes. The map lock never spans an engine call
  that waits, a start, join, cleanup or disk I/O. Shutdown closes admission,
  stops all roots, drains reservations and reaps before joining the writers
  and then closing the socket, all under the same lifetime guard.
* Supervisor tick 25 ms. Consumer expiry is 3 s, independent of host
  retirement. Settled hosts quiet after 120 s by default. A positive
  `runner.hostIdleMinutes` overrides the default (including `--quiet-ms`);
  null uses it and zero disables this timer. Engine idle due can still
  quiet hosts earlier. No-op watch scans do not restart the host timer.
  Normal retirement after 600 s unused **and** settled quiet. A settled root with a
  registered session counts as used (032-680), so it goes 600 s after its last
  session left by the rules of `hooks/expiry.rs`. Targeted calls,
  changes in revision/events/notification count and active flights renew use.
  A periodic no-op write defers expiry without renewing. No expiry while
  running, executing or pending. A stalled start or unsettled owner with no
  activity and no flight or pending write has a separate 1800 s limit. These
  decisions use the latest published observation, not an atomic watcher
  barrier. Finished threads are reaped promptly. Empty clone exits after 60 s.
  Stats and ping are not keepalives. No hard bound against a filesystem stall.
* `stats`: `server`, actual `pid`, `capacity` (`limit`, `local`, `reserved`,
  `unleased`, `thread`: how the pool's thread is, `restarts`: how often it
  was started again), `roots` (`worktree` id, `registration`, `phase`, last
  `observation` or null, `hostPids` of runners and analysis helpers, `trace`
  with first milestones in clone-clock ms and current file provenance counts),
  `ownerFailures`, `cleanupFailures`. `writers` keys
  `main`, `code`, `lint`: cumulative `submitted`, `commits`, `failures`,
  `ambiguous`, `full`, `fences`, `waitUs` (queue), `busyUs` (SQLite BEGIN
  including backoff), `busyAttempts`, `shrinks`, `checkpointBusy`,
  `maintenanceErrors`, `peakDepth`, plus `depth`, `active`, `idle`, `closed`.
  `committedChanges` counts SQLite changes from committed jobs only. `maxHoldUs`,
  `holdsOver250ms` and the last 16 long `recentHolds` exclude BEGIN contention.
  [61](../writer/NOTES.md) parks after 1 s empty. `allocator` reports actual
  `dirtyDecayMs`, `backgroundThread`, `purges`, `purgeFailures`. One purge
  attempt on new shrink counts with all writers parked, independent of host
  close. Not proof of RSS release. Samples across owners and DBs are not atomic.
* `Busy` can mean startup, a transition, competing refresh or saturation.
  `NotRegistered` after an asynchronous failure: inspect counts and fixture
  inputs. `Conflict`: do not retarget a delayed operation. `TooLarge`: ask
  for compact observations. `Invalid`: check arguments and private layout.
  `Failed` or `Unavailable`, lost connection or deadline: outcome may be
  unknown. Inspect ping/stats and reconcile intentionally. A timed-out
  retirement retains the handle until `Ok(Exit)`. An unproven fence stops
  the clone, retaining the quarantined owner through writer close. Never
  force unlock, delete its temp on timeout or start a second pool.
* Startup under the guard clears the abandoned `registration-<32 hex>` folders
  in the 0700 `owners-<clone>` sibling of the socket, only before creating the
  pool. 68 opens each without following links and descends the same way (8192
  entries, depth 16 each; 32 times 8192 entries in one start). A runner that
  outlived its daemon can still write there and makes the folders again with
  the mode of its umask (032-711). So a folder of our own user is cleared
  whatever its mode is, and whatever cannot be cleared stays for the next start
  with one line in the daemon log. It never ends a start. `owners-<clone>`
  itself is made private again when only its mode is wrong. As a link, or of
  another user, it fails closed. Cleanup does not prove child death. Wrong-mode
  sockets, including death between bind and chmod, or unsafe paths fail closed.
  Re-open after transient errors. If persistent, inspect the orphan and
  discard the disposable fixture, never repair it on open. No D15 exception
  or change to the D14 patch limitation.

For both Node orders set `SQUEAL_NODE` and `SQUEAL_PEER_NODE` to absolute
22.19.0 and 26.13.0 paths, then reverse. From `rust/`:

```sh
~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test daemon_service -- service:: --include-ignored --test-threads=1
~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --lib service:: -- --include-ignored --test-threads=1
```

## Hook driver boundary (032-109)

Inside `service::hooks` (`daemon-allocator`), `drive.rs` supplies
`fn drive(ctx: &mut Live<'_>, hook: &squeal_hooks::Hook) -> Result<squeal_hooks::Reply, socket::Refusal>`.
The five live adapters share one authority. Never retry an ambiguous operation.
`ctx` borrows `scratch`, `settings`, `handle`, `env`, `owner` and `book`
(`Authority<settlement::Held, Continuation>`). Keep `deadline`, `key`,
`pins: Option<(consumers::Pin, receipts::Pin)>` and `fence` through the call.
Use `ctx.presence()?` for the pinned engine and `ctx.recheck()?` after waits
and projection. Replace the receipt pin on an intentional turn advance.
Use `ctx.adopt(committed_consumer)?` only for this call's own fresh open,
repeat or at-stop, never a raced keep. Do not re-resolve to a successor.

* `HookOpen` supplies the exact session settings and opens under 114, even
  without an engine. The temporary environment in that case lasts through
  registration only. With a pinned engine, `HookOpen` and native operations
  observe that registration's settings. Literal tool paths, home, root,
  implicit CI mode and `env.allowlist` must match. Ambient task variables
  may differ; they neither replace the engine environment nor affect runs.
  After `squeal stop` the root's History takes the engine's place in the same
  comparison (`join_history`). An engine that then starts gets the settings of
  the session that starts it.
  No engine admission. `HookLifecycle` open needs an
  existing engine. End needs neither engine nor settings. Check the `Pong`
  incarnation separately. No-launch lookup: `Stats.roots[]` with `phase`
  `active`, exact `worktree_id_of_real_path(root)` in `worktree`, and exact
  `registration`. No raw path, environment or generation in stats.
* `Request::Hook` enters `Service::event` with exact root and registration.
  [032-127](hooks/drive/NOTES.md) dispatches controls and checks out polls.
  Poll, cancel and
  vote must still match their exact book tokens. Never infer a valid token from `ctx.pins`. A missing
  consumer is possible only for unpaired Prepare. The owner resolves once
  and enrolls lazily, including after a restart. Missing or invalid scratch
  `dev.consumer-harness:` provenance fails closed, not a harness default or
  migration. Kept registrations retain their pin. Replacing a generation,
  even within one millisecond, invalidates the old pin.
* Obtain `Inputs { scratch: ctx.scratch, env: ctx.env, presence:
  ctx.presence()? }` before borrowing `&mut ctx.fence`. Use `super::now()?`
  for epoch ms inside `drive.rs`, `ctx.deadline` for every budget. Pass the
  owner, fence and actual hook harness/process to `hook_registration::open`
  or `at_stop`. On success use `ctx.adopt(opened.consumer)?` only after a
  new registration. A raced InTurn keep refuses. Propagate lifecycle errors
  immediately. Never discard an error and retry on the same context.
* Use `ctx.advance(pin)?` with the actual pin returned by `book.immediate`,
  `immediate_reserved`, or settlement. This updates the lifecycle compare
  too. `ctx.end_child()?` removes only that child, requiring the exact
  generation and turn at revocation. No outstanding held news: if output
  needs a verdict, leave the child enrolled, settle its exact positive vote
  first and advance to the returned pin **before** departing. No positive
  acknowledgement inferred on negative vote, timeout or lost reply. After
  intentional departure `ctx.pins` is `None`. Final recheck verifies the
  same engine and no intervening lifecycle change on this root, without
  resolving again. Unrelated lifecycle changes can conservatively refuse
  a missing-pin reply. The service rechecks after reply encoding. Drivers
  recheck after waits and before mutation, use the book for actual writes,
  and still need fresh evidence and transaction-local checks.
* Presence uses this handle's published loop observation and clone clock,
  not registration success. Before first publication the view is starting
  with no heartbeat. After two default 5 s heartbeat intervals without an
  update it refuses rather than infer health or death. `scanned` requires
  current `ready` (conservative during reconciliation). No separate feed,
  rest or shortfall evidence here. Neither this nor a last snapshot proves
  validation. See [105 limits](../context/NOTES.md).
* Foreground lifecycle admission is fail-fast (a start's three calls wait,
  see the last section). A logical transition excludes
  register, replacement, unregister and supervisor retirement even for other
  roots, so linked-session revocation cannot miss a draining writer. No map
  lock spans SQL, OS probes, waits or joins. Revoke before draining and
  reseeding. Before reuse, close the receipt gate and fence all three shared
  FIFOs in addition to the owner's retirement. No replay. No cross-store
  atomicity.
* An accepted vote moves `ctx.deadline` to 2.5 s after its arrival, for its
  write and for the end of a child. The hook may be gone by then. Until the
  write answers, the next hook of that consumer gets `Busy`: its preflight asks
  again, and it can end without a word. A Stop does not wait. No later hook may
  come to tell what the vote's message left out. So it withdraws the vote of a
  hook in the middle of a turn (`Bundle::yields`), unless its write has begun,
  and tells that message again. The vote of a Stop stays: the slow Stop of the
  same turn would tell the same twice. A refusal of a tool waits: it must write
  to the same store before it can refuse. Each vote that waits holds one of the
  eight requests that the socket serves at a time, those of all sessions.
* A hook's deadline never stops the service (032-545). A lifecycle write still
  queued then is withdrawn: nothing is stored and the next hook registers.
  One that has begun keeps its exclusion until it answers, and a committed
  registration is finished for up to 10 s, so its start message stays owed to
  the next hook. Meanwhile other lifecycle calls of the clone get `Busy`:
  `squeal stop` asks for the same registration again until its deadline, never
  for a newer one (032-604). A
  drain that misses the deadline leaves its barriers with the book of that
  worktree, which admits no consumer before they are reached. The service
  stops only for a write without an answer for 30 s or a lost reply. The
  reason is the last line of `logs/daemon-<worktree id>.log`.
* Unregister alone may wait up to one second within its original deadline
  for the current supervisor consumer expiry, before stopping anything.
  Its condition variable releases the registry lock. The fence covers the
  side writes too. Release or shutdown wakes waiters. Under the lock require
  the same literal root, registration and engine in this service, open
  admission and no new reservation. Pinning does not refresh activity.
  Never replay the RPC. Keep `<common-dir>/squeal/checkouts` fail-fast:
  the dead-lease sweep holds `checkouts.lock` during that same RPC, and
  `stop --at` is indistinguishable there. No marker read (032-474).
* Supervisor scans active roots roughly every 3 s, with a 5 s pass budget
  (not a hard bound on filesystem calls or fencing). Pre-engine and retired
  roots wait until registered again or explicit end/sweep. Probe process
  identity and waiter state outside SQL. Only `Free` supports 10 min idle
  expiry. A gone process, leaving over 10 s or 12 h idle is independent.
  Owner rechecks the exact generation and predicate. Cleanup removes free
  locks only for explicit ends and expiry, not startup sweeps. Busy or
  changed targets defer to a new scan. Errors count in `cleanupFailures`.
* `--test daemon_service -- service::` covers lifecycle dispatch, restart
  and lost replies on the real socket. `--lib service::` includes the callback
  probes, stalled tickets, shutdown and quarantine. These do not prove event decisions,
  delivery, CLI assembly, performance or parity of unpublished engine facts.

## Trusted native dispatch (032-197)

Use [161's Client](../invocation/native/NOTES.md) with a pinned Ready
server or confirmed absence. Keep the original deadline, literal settings
and identity across distinct operations. Never retry a lost response.

* Only `Preflight` obtains 184's launch proof. Compare it in the actual
  `Call` before reading the stamp. An active engine skips Git and is not
  launch eligible. An inactive root can be eligible only on `Decision::Open`.
  A true bit permits a separate launch check, not a claim of death. Open a
  consumer with tag 11 before ensure where required. No engine starts here.
* `Leave` and `RecordWait` go directly to the current authority. Success
  returns the committed stamp and `eligible=false`. Do not repeat Leave
  to check launch. Use a separate Preflight and retain the original mark.
  A wait record alone does not admit an unguarded Slow decision.
* [Native preludes](../socket/NOTES.md#native-admission-032-149) originally
  lacked pins. Today `Preflight` selects an engine or requires absence
  but carries no expected stamp. `Leave` and `RecordWait` specify the
  target **and** the expected consumer stamp, including generation and
  turn. The owner checks them under exclusion. Neither operation leases
  the engine or a history epoch across calls. Compare stamps before reuse.
* `Admit` requires its exact target and prior. An unavailable engine never
  becomes a history request. [Private](../socket/pair/NOTES.md) verdicts
  stay on the same pair. No private Pending.

## Registered observations on Ready (032-238)

* Tag 12 `Admit(None, Expected)` starts unguarded main Slow, registered
  Fast (including marked children and immediate fork cleanup), or Claude
  main Wait. No earlier RecordWait for Slow. Pass the original Prepare,
  settings and stamp. Do not retry on loss, even without a returned token.
* `Unbound` Pending: sleep on the client. Send tag 12 `Observe` with Poll
  or Cancel on this server and **only the latest** ID. No history lookup
  before checkout or cancellation. Cancel can win against a checked-out
  poll until its first effect, binding or publication. Fast stays on the
  original peer. Slow and Wait may bind a first engine. An engine that
  came and went between observations is not proof of binding.
* `Engine(id)` even on Pending: tag 9 only on that registration. A terminal
  peer report uses tag 12 `Control(epoch)` on its `History` route. Never
  retry an old ID or switch books after engine arrival or vote loss.
* `hooks/observations.rs` owns one 32-slot table per service.
  Each slot bounds literal inputs and retained
  progress separately at 256 KiB. No receipt or engine in parked state.
  `Candidate::new(slot, encode)` stages one answer or delay inside checked
  admission. `Output::win` precedes effects. On `Continue`, publish the
  encoded ID only after final owner checks, subject to expiry, cancellation
  and retained-size checks. On error drop the checkout. See the [Slow](hooks/drive/slow/NOTES.md)
  and [Wait](hooks/drive/idle/NOTES.md) limits. No transport or launcher
  parity claim from these scratch dispatch tests.

## Two worktrees that start at once (032-546)

The registry refuses a lifecycle change with `Busy` while any other worktree
of the clone is starting, closing or changing. A SessionStart hook asks once
and its host gives it no second try, so that refusal used to leave the
worktree without an engine, silently. `dispatch` now asks again every 5 ms
within the caller's deadline for the three calls of a start: Preflight, tag 11
Open and Register. The startup intent waits the same way for its Preflight and
its reservation. This is not a replayed mutation: their `Busy` comes before
any write (reservation, lifecycle exclusion, or a writer queue that took no
job), except from a side seed after Main committed, and then the checked prior
of tag 11 answers `Conflict`. A session's end waits in the same way for the
start it ends (032-595). All other calls keep the refusal at once.

A session-wide Open also moves the revocation mark of every binding in the
clone, so a Preflight that another worktree reads at that moment ends in
`Conflict`. It wrote nothing: `dispatch` reads it once more, and a second
`Conflict` (other settings, another engine) is the answer.

## A clone that is gone (032-589)

- The rule is stable's (`storeCondemned`, `store-file.ts`): the store file at
  the path is missing, or is another device and inode. Stable also ends on any
  error of its look at the root. Here an error other than `NotFound` or
  `NotADirectory` proves nothing, so an unreadable tree or a failing mount
  keeps its daemon.
- The supervisor looks every 3 s, in the step that expires consumers: one
  `lstat` on a loop that already wakes. It stops at the second look in a row,
  so 3 to 6 s after the clone went. A rename away and back does not end it, a
  rename that lasts does, as in stable. The next hook or `start` at the new
  path starts a daemon on the moved store.
- A new clone at the same path has the same clone id and socket name. The desk
  looks at each connection too. When the file is another one it greets as
  stopping, which every starting client waits out, and the service stops at
  once. The new daemon has its own lock and store.
- The leaving daemon finds no valid layout, so it writes nothing at the path.
  It unlinks its socket while it still listens: the lifetime lock of the new
  clone is another file and would not keep the two apart.

## A socket that is gone (032-713)

- A cleaner, or the last logout, deletes `<runtime>/squeal` or its parent under
  a daemon. It still holds the clone's lifetime lock, so nobody can replace it,
  and no client finds it. Stable recovers in about 13 s.
- The look for a gone clone also looks at the socket's path: one more `lstat`
  every 3 s, on a loop that already wakes. Missing at two looks in a
  row ends the daemon in the normal way after 3 to 6 s. Another error proves
  nothing, as for the clone, and nor does another socket at the path, which can
  be a relay.
- It does not bind again. The temporary folders of its registrations were in
  the same folder, so its runs have lost them too. Saved results stay.
- A test can fail only because its temporary folder is gone. An engine whose
  folder was deleted therefore stands still at its next step: it takes no
  reply, starts nothing and says nothing. Its open runs stay open, so the end of
  the daemon hands them over as a stop does, and the next daemon runs them
  again by itself. The engine looks through its own descriptor at every step,
  not at the path, which a runner's coverage can make again.
- The daemon also ends when only such a folder is gone and the socket is not:
  no run of that worktree could end any more. It looks with the 3 s look.
- A folder that was deleted under its registration counts as cleaned. What an
  orphan makes there again is cleared by the next start (032-711).
- A runtime folder that is missing or not usable puts the socket below `/tmp`.
  (Stable has no daemon then: it cannot make `/run/user/<uid>`.) When the folder
  comes, by a login, clients look there. So the same 3 s look asks where a client
  with the daemon's own `XDG_RUNTIME_DIR` would look now. Another place at two
  looks in a row ends the daemon as above, but its runs still have their folders.
  The next daemon is in the right place, so nothing changes again until the
  folder does.
- A start waits for the lock up to its 30 s. After that it names the processes
  that have the lock file open: `/proc/locks` names only the launcher, which
  took the lock and has ended.

## A start beside another process that writes (032-592)

- The rule is stable's (task 001-161, `src/core/daemon/open.ts`): a start waits
  up to 120 s for a store that another process writes to. `squeal hold`, a
  stable daemon beside this one, a backup and a checkpoint all take that lock.
  Before this, one look at a locked store ended the daemon, and Squeal was off,
  silently, until a later hook launched it again.
- `Writers::open_while` tries again every 20 ms and only on `BUSY` or `LOCKED`.
  Each attempt opens the store by its path again, so a deleted clone ends the
  wait. Only the daemon's start waits: `Writers::open` and the writers of a
  daemon that serves keep their short retries.
- Meanwhile the socket greets as starting. A hook leaves its intent and returns
  at its own deadline, `start` says after 30 s that the daemon is still starting.
- A stop reaches a starting daemon with its own request, `Abandon`. The desk
  decides it (`Intake::abandon`) under the lock that also decides Ready: it
  ends the wait, or is refused because the daemon serves by now, perhaps other
  worktrees too. The condition is the request's and not the client's, whose
  look is old by the time the request arrives. A daemon that does not know the
  request hangs up. After any refusal `squeal stop` looks again and stops its
  own worktree only. `Shutdown` stays unconditional, and only a daemon that
  serves takes it. `squeal stop` sends `Abandon` only when the
  start has lasted 1 s, since a normal one takes about 0.1 s and is then stopped
  as before. It ends the start for every worktree of the clone: no worktree is
  registered yet. Their next hook launches a daemon again.
- An intent has 30 s **from Ready** (032-1188). The same owner holds it
  while opening its stores. A shell SessionEnd during that wait withdraws
  its own wish, not another session's for the same worktree. Only the first
  remaining wish per root goes to Preflight. It starts validation only. The
  session's next hook still opens its consumer and delivers its first report.

## A session that starts beside another process that writes (032-595)

- Here the daemon serves already, for another worktree. The writer gives up on a
  locked store after 63 ms. A SessionStart's Open then failed, its hook never
  sent Register, and the worktree stayed without an engine until its next hook.
- `Owner::persist` submits a start's own writes again until the caller's
  deadline. Only a job that came back with `WouldBlock` is repeated: it never
  began. The other lifecycle writes keep one submission.
- When that Open ends, stored or not, with less than `TO_REGISTER` left, the
  daemon registers the worktree itself (`start_unattended`), as from a
  startup intent: only if absent, and only if no stop holds it. This writes no
  session, so a session that ended or was replaced cannot come back. The next
  hook registers its own session. The hook does not wait for it: it ends at its
  own deadline as before.
- An Open refused earlier than that failed for another reason, such as a legacy
  daemon that still beats, and nothing is registered for it.
- The retry holds the worktree's lifecycle reservation for as long as the hook
  lives. An end that comes meanwhile waits (above) and wins.

## The end of a removed worktree (032-666)

- `cleaner.rs` is one thread of the daemon. A minute after the start and then
  every 5 minutes it looks at the folders of all rows in `worktrees`. One is
  removed when its `.git` is missing, the folder around it can be read and git
  has no worktree there (`<common>/worktrees/*/gitdir`), at two looks in a row.
  So a disk that is not mounted and a folder that is moved away and back cost
  nothing. The price: a worktree that was deleted without `git worktree remove`
  stays until git prunes it. The stable asks once and only for `.git`.
- After `git worktree move` the old path is a removed worktree, for git and here.
  An id is the hash of a root, so nothing reads the old rows again: the worktree
  registers at its new path and takes the results, which stay.
- `removal.rs` lists what goes, in this order: rows and `meta` of the code and
  the lint store, the ledger's proof with the sessions, the tables of the main
  store, its `meta`, the row in `worktrees`. Results, runs and checkpoints stay
  for their own age. A key of `meta` belongs to the worktree when it holds the
  id, 16 digits of a hash. A table with a `worktree_id` that nobody added to
  `TABLES` fails `a_removed_worktree_leaves_the_stores_in_small_writes...`.
- Each step is one write of `Priority::Prune`: 256 rows, or as many parts of 32
  as begin within 50 ms. A pause as long as the step follows. It asks for `.git`
  again under the lock: a new worktree at that root writes only after its `.git`
  is there. A worktree in the registry is left alone, whatever its folder is.
- A stop between two steps needs no repair. The row in `worktrees` is left, so
  the next daemon finds the worktree again. A worktree that comes back at the
  same root has no proof of its ledger any more: it reads its files again, and a
  result whose rows are cut does not fit its witness (032-655).
- A step waits until no request is under way, no writer has work, and no
  worktree starts, ends, runs a test or has an edit to look at. After an hour
  without such a moment it goes beside the runs, at most one step a second, but
  never beside a request or another write.
- `prune:last-at` is the clone's hour, as the stable takes it: whoever finds it
  older than an hour takes it. A cleaner keeps its own hour from worktree to
  worktree. So a stable and this daemon on one store do not clean together.
  Every step is right without it, too.
- The writes say that they touch the removed worktree only (`Effect::Worktree`),
  so the hooks of the others keep what they read. An inherited check names the
  folder of its origin, which goes with the last step. That folder is read for
  each hook and never kept (`test_news/parity/images.rs`).

## What is too old (032-666 b)

- Once an hour, after the removed worktrees and in the same free moments, the
  cleaner takes what nothing uses and what is older than `store.retentionDays`,
  the longest of all registered worktrees. `cleaner/aging/rules.rs` has one rule
  for each table: how a key is found, when it is due, what is deleted. A rule
  has the terms of the stable's (`src/core/store/prune-rules.ts` and its
  neighbours).
- After ageing results and orphaned texts, `store.maxSizeMb` (032-1133) caps
  used main database pages. The largest explicit limit among registered trees
  wins. There is no cap by default. `results_by_last_use` supplies candidates,
  by `last_used_at` then rowid, in two tiers: first unprotected sets, then
  newest main results. Live keys never go. A hit advances the use timestamp
  at adoption, at most once an hour per result. A write rechecks the
  key, its use and its protection, and stops after 32 rows or 50 ms, finishing
  the last set. Its newly orphaned failure texts go by id, not a table scan.
- Incremental vacuum releases free pages in all three stores in steps of eight
  pages, yielding after a step reaches 50 ms. It stops on no progress.
- A walk reads 512 keys of a table, asks for each whether it is due, and takes
  those in writes of 256 rows or 50 ms. A write that took longer with its commit
  halves the rows of the next, down to 64. The write asks again under the lock. It
  reads a large table by searches only (`no_rule_reads_a_whole_table...`).
- Results go by whole set, all rows of one key in one write: a set that is cut
  reads as a pass of the rest. So one set may exceed the 256 rows. One row that
  is kept keeps its set. A run goes after its results only. Another worktree
  takes a pass over from exactly these rows (032-657).
- We keep more than the stable: the run that a worktree's proof of a result
  names (`dev.results.*`), as the proof covers the row of the run; the newest
  row of `runs` and the highest id of each `checks`, as SQLite gives a number at
  the end out again; a check that is younger than the cutoff; an old coverage
  record without a result, until it is too old itself.
- Two sides of a rule can lie in two stores (coverage and its results). The
  other side is read before the write. A result that comes back at an old key
  writes a new record.
- `runs/` keeps the folder of each run in the store. The cleaner removes a
  dropped run's folder after the write commits (032-1131), even for a retention
  of less than one day. The size cap in the stable counts database pages, not
  log bytes. Other folders go after the cutoff and a day: orphaned logs and
  the logs of `squeal code` gates, which have no row.
- The writes say that they touch no worktree's own results and keys, as the
  write of a peer does. What a failure says about other results of its test is
  read for each hook and never kept (`test_news/parity/images.rs`).
