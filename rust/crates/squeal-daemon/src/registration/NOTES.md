# Independent engine owners (032-68 for 69)

## Lifetime

Under the clone lifetime guard create **one** `Owners::new(scratch, main,
capacity, temp_parent, quiet_after)?`. Clone that handle, not the pool.
`main` is `writers.writer(StoreKind::Main)` for that scratch. Keep `Writers`
through every retirement. Use one `Capacity::new(limit, registrations)`
with nonzero widths. A clone shares the slot budget, registration bound,
root exclusions and a monotonic millisecond origin, not engine state.

69 owns a trusted canonical 0700 temp parent (`PathBuf`), specific to the
clone, outside scratch and worktrees. Before accepting registrations, under
exclusive ownership, 69 can enumerate a bounded number of abandoned children
and call `registration::cleanup_abandoned(&parent, &entry.file_name())?` on
each. Only `registration-` plus 32 lowercase hex digits. Never invoke on
an active pool, on retirement timeout, or as proof of child death. The
caller decides when cleanup is safe. Use the private directory assumptions
of `../scratch/NOTES.md`. No symlink traversal: descend from an open directory
by descriptor, check the top identity and limit cleanup to 8,192 entries
and 16 levels per call. Failure can leave partial contents. Never reuse them.

Validate the canonical root against the clone and serialize transitions per
root, including changed settings, unregister, unused exits and shutdown.
`owners.start(settings: socket::Settings) -> io::Result<Handle>` takes one
place. Duplicate root id: `AlreadyExists`; full: `WouldBlock`. Temp creation
and spawn are synchronous. Engine and journal startup run on that root's
thread and can still fail. No vacant-root inference from a slow start.
`handle.incarnation() -> &str` is 128 random bits as 32 lowercase hex, also
the run prefix, independent of server identity, time, root and token counter.
`handle.temp() -> &Path` is that registration's new 0700 directory. Keep
settings private and in memory for equality. No implicit Node, git, PATH,
worktree temp, version, cwd or host environment.

## Threads of a look (032-1076)

`threads.rs` answers before each look of the engine how many threads it may use:
the processors that background tests may fill (three quarters), less the local
workers that all runs of the clone hold now, at least one. The workers of the
engine's own runs that have ended are not counted: those runs do nothing while
they wait for this look. The look asks for no place in the pool and never waits.
Two worktrees that look at the same moment do not see each other.

## Hosted registration (032-410, in the service since 032-556)

`Owners::hosted(scratch, main, host: Host, temp_parent, quiet_after)` builds
the same pool on the execution host's own `Capacity` (a clone of
`Runtime::capacity()`, the same pool, not a new budget) and its `origin`, so
`Pool::now` is `Runtime::now`. `service/pool.rs` makes the `Host`: the
runtime, the resolver, and for a development scratch a runtime directory of
its own, for registrations that name none. `Owners::new` is clone-only and
only tests use it.

`hosted::Resolve` is `Fn(&hosted::Root) -> io::Result<HostSettings>`. `Root`
carries the registration's own worktree id, root, the clone's common dir
and `settings::host_env(&settings.env, &settings.home)`. It runs **once per
registration on that root's owner thread**, as the first step of startup:
never under the roots lock, on the caller's thread or on the agent. It may
block on file I/O; `start` has already returned the handle. The service's
resolver propagates a refusal from `settings::resolve` (403) rather than
substituting default limits, and stores the user config's problems as a note
(`notes::note_settings`, one per distinct text as in stable).

Then `Runtime::register(&admission, Runtime::worktree(env, config))`
exactly once, before `checkout::verified`, `Journal::start` (and so the 393
serving time), remote `configure` (return), `Analysis::start` (lint) and
the first engine step. `Queued` continues the ordinary startup. Otherwise:

- Stopped while resolving: nothing submitted, Main fenced, `Exit.failed`
  false.
- Resolver `Err` or panic, a `Config.id` other than the root's id,
  `Dropped` or `Closed`: the failed-start path, `Exit.failed` true.
- Either way: no journal, ledger row, serving time, engine, lint or remote
  work; `last()` never succeeds; the stop flag stays set; Main, Code and
  Lint are fenced before the admission is released; a failed fence
  quarantines as before. **A root that never submitted does not run
  `claims::clear`**: a running claim on its id belongs to an earlier or
  foreign owner.

`start` also refuses at once with `BrokenPipe`, before taking an admission,
when `Runtime::serving()` is false: the daemon stops. That is a hint; the
submission on the owner thread is the authority. A dead pool thread refuses
nobody (`host_pool/runtime/NOTES.md`). A build for tests (`dev-harness`)
refuses here, with a line on stderr, a registration whose pool directory
would be this computer's real one: `XDG_RUNTIME_DIR` must be the test's own.

### The integrating caller's duties

- Keep the runtime in one `Arc`. Never fall back to `Capacity::new` when
  `Runtime::start` or a submission fails. Call `Runtime::tend` at every tick.
- A handle is not proof of admission. A refused root shows only as
  `last()` never succeeding and `retire` giving `Exit.failed`. Do not lift
  a stop, write a serving time or report a start from `start`'s `Ok`.
- Teardown: stop every handle, `retire` each until `Ok(Exit)`, check
  `owners.quarantined() == 0`, drop every `Owners` clone, then
  `Arc::try_unwrap(runtime)`. `Err(arc)` gives the `Arc` back: an owner
  thread or a pool still holds it; keep it, do not join. (`Arc::into_inner`
  would drop that last reference on `None`.) `Ok(runtime)` then
  `runtime.finish(within)`; `Err(runtime)` is still draining: keep it.
- A quarantined root keeps its `Admission` in the pool. Dropping the last
  `Owners` releases it, so a nonzero `quarantined()` means: keep the pool,
  end the clone safely, never continue service. Dropping `Owners` is not
  proof of retirement.
- The service holds its owners for the life of the process, so it does not
  unwrap the `Arc`: after every root has retired it calls `stop()` and waits
  for the thread to end (`service/pool.rs`, at most 5 s).

### What status shows (`drive/host_wait.rs`)

The step's `Decision` names the lanes that wait and why the pool cannot be
used. The owner writes them as stable does:

- `pool-wait:<id>`: each lane that waited more than 1 s, with the last gate
  the host read. Written when the set of lanes changes and every 10 s,
  deleted with the last wait and at the end of the owner. A lane's wait ends
  when a tier of it starts, when a planned step no longer asks for it, or
  after 30 s without a refusal. Stable writes at the first refusal; a wait
  under a second is the usual turn-taking and costs no write here.
- one note of topic `capacity:pool`, deleted when the pool works again. A
  pool that fails now and then writes it at most every 10 s.

- one note of topic `watch-limit` (032-916, `drive/watch_limit.rs`): the
  system refuses a file watch, and which limit to raise. An owner that starts
  so writes it before it answers, because `squeal start` prints it. Deleted
  when a later try gets the watch and at the end of the owner.

One write at a time, polled and never waited for, except the last one and the
`watch-limit` note of a start. The
jobs are `settlement` jobs: they touch only `meta`, so they must not make
the writer forget what it knows of the worktree. Not shown: the wait of one
returning remote run (stable's `run:<id>` entries, 026-94).

## Service calls

Clone `Handle` and drop shared locks before waiting. A handle never points
at a successor. Return its incarnation with observations and **recheck it**
against the current registration before returning any result after a wait.
Conditional unregister compares the supplied registration incarnation under
the same root serialization, before stopping. The socket's server incarnation
alone cannot protect against replacement within one daemon.

- `last() -> io::Result<Observation>` reads a fixed-size copy, never waits
  behind an engine step. `WouldBlock` until first publication, `BrokenPipe`
  when stopping. Fields mirror `engine.control()`, with `problem` and
  `last_loss` as presence bits. `at_ms` is clone time, not epoch time.
  `unsatisfiable` is the latest step's impossible ask. `notifications` and
  `latest: Option<(i64, i64)>` count and identify committed transitions
  (id, revision) observed by **this handle**. No replay or delivery queue.
- Service calls use `projected_status(files, deadline)` and
  `projected_refresh(files, deadline) -> io::Result<projection::Projected>`.
  `detail` is `None` for compact, `Some(Err(TooLarge))` on excess, or
  `Some(Ok(Detail))` with host pids and per-file metadata and outcome counts.
  Reject above 2,048 files or 2,048 hosts before visiting rows. Charge 1 MiB
  combined UTF-8 bytes for project, path, key and historical run id before
  copying strings. Counting visits check states by reference. Compact status
  reads `last()` directly. Compact refresh skips the file walk. Both detail
  modes use the same readiness, quiet and peer fences below.
- Full internal `status(files: bool, deadline: Instant) -> io::Result<Snapshot>` returns
  `observation` and `detail: Option<squeal_engine::assembly::Status>`.
  False reads `last()` directly. True asks the owner to copy the file states
  on demand. This can scale with inventory and history. No retained second
  inventory. Bound the service's response, select nonsecret fields, never
  forward raw diagnostics, settings or error strings. Last observations may
  lag disk. `ready` is requestable inventory, not a pass. `current` can
  include failures. A quiet inventory makes no current claims.
- `refresh(files, deadline)` has the same result type. It waits for ready,
  nonquiet control. Compact status on live routed JS hosts can join discovery
  and compare the publication against disk instead of restarting the walk.
  So can `fresh`, local or routed, but never on a dormant lane or beside a
  flight (032-525). Beside a run of the published keys, compact `refresh` is
  that comparison too: a new listing proves no more, and the results of the run
  would wait behind it (032-600). Beside a run on a machine that has ended, it
  compares what stands (`Standing::Yes`), as a hook read does; the checkpoints
  without a wait and the phase pages show the same view (032-1264). The files
  of that run count as running, so none of them has a result meanwhile.
  At rest `Refresh` opens the hosts, unless it has `rest` (032-1264), which the
  first look of a status with named files sends. Then the comparison of a hook
  comes first (`can_compare_asleep`), which wakes nothing. It has the files, the
  installs, the Node here and what the keys have of the repository. Not whether
  each machine is what the listing was made on: `rest_compared` asks that after
  it. The listing's own record is compared with what a worktree of this clone
  found on the machine last; unknown is refused. Only JS runners qualify, and
  only while each `node` that they start is itself the program that the hosts
  were (`running`: the process says its id, and Linux says which file it
  runs). A starter (asdf, mise, volta, a script) stays the same file when
  another Node is selected. So with a starter, with a project whose Node is
  not the session's and on macOS, a status at rest lists as before. What
  is refused is listed in the same call, as without `rest`, and so is a rest
  that missed a stored result. The observation's `rest` is a new number for each
  comparison. A checkpoint or a page that gives it back sees the resting
  results until something is withdrawn or the hosts open. Without it the owner
  is quiet and nothing is current: who did not compare must not see a pass.
  Limit: a machine whose Node, platform or Git settings changed while no
  worktree of the clone was connected is not noticed here. The next connection
  corrects it. A machine that sleeps changes nothing by itself.
  A changed route or inputs still require reconciliation. A tentative dormant
  listing never qualifies. After copying requested detail,
  force a shared snapshot and recheck readiness immediately before reply.
  Growth revokes readiness and drives another reconciliation. This is as of
  the check, not an atomic filesystem snapshot or a wait for passing tests.
  One active refresh per root. On error return unavailable, never fallback
  to `last()` as fresh.
- `request(files: Vec<TestFileRef>, promote_ms: u32, deadline) -> io::Result<()>`
  requests listed tests. Use socket-validated names. 1 to 1,024 pairs,
  256 KiB combined names, 1 to 120,000 ms added to clone time. Acceptance
  does not guarantee launch. A rekey can supersede a request.
- 16 queued calls per root, one reply place per call, no blocking sends.
  `WouldBlock` on saturation or competing refresh. Pass the caller's absolute
  `Instant` budget through, at most 120 s. Expired queued calls do not act.
  A timeout cannot undo a mutation already started. Do not retry blindly.

## Drive and retirement

Turn on input, absolute wake or commit. One control per step. Park for 1 ms
at 16 turns in one millisecond even with input. At most 25 ms sleeps, 5 ms
with pending writes or ordinary runner polls, absent synchronous work, but
for an owner at rest (below). Keep stepping through writer contention.
`sync_shared` before nonpending work;
`Journal::poll` alone acknowledges. Reserve Local before launch and finish
against the exact active tiers even on a step error and again on commit.
Unleased edits can exceed the limit and reduce later offers. A step panic
keeps even an unfinished provisional offer until retirement. No lock spans
an engine step, host wait, writer wait or cleanup.

### Rest (032-591, `drive/rest.rs`, `crate::bell`)

40 turns a second for each idle worktree cost more than all the rest of an
idle daemon. An owner with nothing under way sleeps up to 1 s instead, in
`poll`. These end the sleep at once:

- the bell: each request, each answer of the pool, a stop, each finished job
  of the Main and Code writers whichever worktree gave it, and the end of an
  analysis pass or worker. Change first, then ring;
- input on the watch's inotify descriptor. At a limit of the system there may
  be none: then `Command::Look` brings what a hook knows of (below);
- the end of a runner (`WorktreeEngine::rest`);
- the next known moment: watch debounce, held file or full pass, planner wake,
  statement of the catch-up, capacity retry, runner backoff, runner idle exit,
  `quiet_after`, and the 2 s read of the retry row, which a CLI can write.

The bell closes the gap before the sleep: the owner says that it sleeps, then
looks at the bell and the mailbox once more, and a ringer writes a byte when it
sees a sleeper. **Whatever a turn finds only by looking must be one of these, or
a reason in `Driver::rest` or `WorktreeEngine::rest` not to sleep.** The 1 s is
for the age of the observation in status, not a net for lost wakes: the tests
in `tests/registration/rests.rs` fail on a change that only the timer finds.

A busy owner pauses on the same bell (`Mailbox::next`, 032-981): while a write
or an answer is open it used to look every 5 ms, and an edit has about ten such
waits. Now the writer's ring ends the pause, and so does the ring of a runner's
answer (`Registration::ring`: a JS session, a native worker, the question to a
producer). It changes when the owner looks, not what a step may do: a run still
starts only after the write of its keys is acknowledged. A lane on another
machine rings at the end of a run as well (032-1285), and until then the owner
looks every 25 ms. The 5 ms stay below it for what does not ring: the events of
a run here, a cut, a question that is open at the end of a run.

One look has no event, so at rest it can be 1 s late (25 ms before): a
replaced Node executable, of a `nodeTest` project or of the session under a
Vitest or Jest host. It withdraws the stored results at once, before the
listing on the other Node (032-1274): `squeal status` without a name and
`squeal why` read the store alone, so within that second they still say what
the Node from before said. An owner never rests with a
remote lane, in a commit checkout, or on macOS, whose watch has no descriptor.

While the system refuses a watch, the hook of each tool that is not read-only
and of each prompt calls `Handle::look_for_edits`. It posts `Look` and does not
wait: the engine looks at all files at once, and a later hook has the results.
Otherwise the short path of a hook, which reads the store alone, would tell an
edit up to 30 s late (032-916). It costs one atomic read without a limit.

`quiet_after: Duration` measures settled time. Ready, nonrunning engines
without a refresh are idle. In this development service, with no harness
session tracking, unused starts at settlement and resets on refresh or
accepted request. Passive status doesn't keep hosts open. At the shorter
of the owner timer or engine `idle_due`, ask the engine to quiet. It may
refuse runnable work. Watcher, wake scheduling and reconciliation continue.
69 chooses when to retire an unused quiet registration, handles failed exits
and bounds service inactivity separately. No automatic root or daemon exit
on host close. No host load sampler or remote dispatch here.

A stopped owner cancels its runs. If one had finished files, it looks at the
worktree once more and saves those results, for 10 s at most, and starts
nothing (032-739, `drive/last.rs`): an edit's run would wait for a claim that
nobody makes now (`stop_runs`, 032-789).
`stop()` is immediate and independent of queue space. `finished()` is only
a hint. **Only `retire(deadline) -> Ok(Exit)` permits replacement.** It
requests stop too. Keep the handle and wait again after timeout. On failure
of the owner, use the same path. Dropping all handles requests stop but
loses access to the proof. Stop all before waiting during clone shutdown.

The producer consumes its journal and outstanding retry before the FIFO
fence. Failed start, unwind or failed retire require an independent fence
on the cached worktree id after the producer is gone. An unproven fence
leaves a tombstone, temp and charged admission quarantined in the pool.
Do not replace, construct another pool or release the lifetime guard and
continue service. End the clone safely, including writer drain. `Exit.failed`
means startup, drive, panic or normal teardown failed but fencing succeeded.
`Exit.cleanup_failed` means bounded cleanup left scratch. Start any successor
from a new trusted journal snapshot, not an old reply or cached result.
Local filesystem stalls and direct host shutdown can outlive a caller's
budget. No ownership of detached test groups or recovery from process abort.

### Remote coverage at retirement (032-326)

Main and Code commit separately. The first result poll submits Main. Only
when a later poll collects its committed ticket does `Journal::advance`
form the optional remote coverage job and call `save_coverage`. A stop
observed between those polls goes on polling, for 10 s at most (032-739).
Past that limit it can leave the result current on disk and no coverage
row, with `Exit.failed == false`: `retire` itself runs no further poll.
Zero reported drops alone is not evidence of a write.

Once Code accepts the job, dropping its ticket does not cancel it. The
owner fences Code for this root before releasing it. The fence proves
completion, not success. For a live owner, check the coverage commit and
drop counts and the row at the result key. A retiring owner need not see
the commit reply. `tests/registration/remote_retirement.rs` gates the first
pending ticket and holds the Code writer to prove both orders.

### What the code lane remembers (032-552)

Each acknowledged inventory gives the lane its import lists as the engine's
own ids (`analysis/walks.rs`), with one name for each id. A coverage step
keeps a `crap::Memory` in the lane: for each test its key, the stored time of
its record and, for each path it imports, which stored part covers it. For
each source file it keeps the signature. These are facts, never a verdict.
Every trigger still judges at once, and a step with an empty memory leaves
the same rows (`tests/code_pass/crap/sequences.rs` in `squeal-code-pass`).

A fact holds while the store has the same `recorded_at` at the same key. Both
writers, this one and stable, store over a record at a later time, and the
stored signatures already name a record this way. Every step asks for every
key, so a pruned record is forgotten, and one that ran again has a later time.
A step at an earlier clock than the last one forgets all. Part ids are never
used again. Each judgement reads the bytes of its parts again, so a pruned
part is unread.

A quiet worktree keeps no memory: `Lane::quiet` drops it at once and after
each pass that a sibling's record still causes. Such a pass hashes the
signatures again, but reads records only for files that it must judge.

### When the scores are judged during a whole pass (032-1034)

A coverage step reads the times of all records and judges all files, so its
work grows with the project. One for each run would take more of a processor
than the runs' own coverage. While files still run or are due,
`analysis/pace.rs` lets new results and records wait for the pass that runs,
and then for three times as long as it took, at least 400 ms and at most 5 s. The status says
`pending` meanwhile. This is stable's `Pace`, with the engine's own numbers for
runs that gather (`assembly/gather.rs`).

Nothing that somebody waits for is part of it: a new revision, HEAD or policy,
a question to this worktree (`asked`), the result of an edit's own run or of the
last run of a wait (`Haste::Now`) and the record that the helper makes of such a
run (`Stats::hurried`). They take the place of the pass that runs, as before.
The earlier results of a wait for many files are not among them. `Analysis::still`
is false while something waits, so the owner does not rest before it is judged.

An edit of a module that hundreds of tests import has hundreds of results, and a
broken one hundreds of failures (032-1305). Only its first runs have a place of
their own. The others (`Work::many`) and failed runs are `Haste::Soon`: they let
a pass that runs end, and end the time after it 400 ms after the first of them.
The end of the runs is judged at once, so the last of them is never left out.

### Whose scores a record can change (032-1305)

All worktrees of a clone save records in one code store, and each hears of every
save. `coverage/saved.rs` keeps the hashed keys of the last 4,096 records. A
worktree starts a pass only for a key that one of the ready tests in its last
input has. A record of any other key changes none of its scores: once a test here
gets that key and a result, its input is another one, and that pass reads the
store. Who has not looked for longer than the kept keys starts a pass.

A runner without records (`records_coverage`: pytest) changes no score with a
result. `publish` leaves its results, times and keys out of the lane's input,
so its runs start no pass. A changed import list still does.

### What lint keeps when files are written meanwhile (032-1225)

An oxlint call with a plugin of the project takes seconds. Until 032-1225 any
write in the worktree threw its answers away, so an agent that went on writing
got none. Now a finished call may be stored although the revision moved:

- Every path that changed since the call began is known, and each is a file that
  existed before and still does (`WorktreeEngine::pending_writes`). A save by a
  rename onto the file is such a write. A new, deleted or renamed file, a link, a
  file that was a link, a folder, another HEAD, policy or environment and lost
  events refuse the call.
  An event need not have told of the write: after an edit the engine looks at all
  files, and on macOS that look often finds the next write before its event.
- None of them is an input of the call (`LintNeeds`): a config or what it
  extends, a module of the plugin, a file that the plugin was seen to read or to
  look up (`ASKED` in `oxlint/spawn.rs`), or by its name a dot file, a package
  file, a lockfile, a `tsconfig` or a tool's config.
- A linted file that was written loses only its own answer. The others do not
  depend on it, unless the plugin was seen to read it: then all are lost.
- A linted file or a config that was written during the call and has its old text
  again counts as written. Its stamp shows it (`source::stamp`: ctime, inode and
  size), for its bytes do not.
  Such a file or call is asked again after 1 s, without a new revision: Git may
  ignore the file. Something can write it all the time, so each pause in a row is
  twice as long, up to 32 s. A call in which nothing was written ends the row.
- A call that is refused because of a config takes nothing else with it: the keys
  and what the agent was told stay, so it is told of an edit by name, once. In the
  lint call only the files of the call are pending. Before the keying (oxlint is
  asked for its config or its files) no answer is known to be current, so all of
  them are pending, and `refused` in the stored cursor makes the next pass look at
  every file, also when a lint group holds them and after a restart. An answer that
  still holds comes from the store. The same follows whether the file was deleted
  or repaired meanwhile (`refused.rs` in the tests of `squeal-lint`). A daemon that
  starts anew on an edit that is not keyed yet tells a count, as without a refusal.
  Until the next pass the store looks like a full re-lint: every file is on the
  quiet list, no group holds one, and the cursor's environment is empty, so an
  older version keys all anew. `refused` has the real environment and quiet list.
  So a session that starts then is told "linting, 0 of 8 files" and later a count
  (`lane_refused.rs`).

ESLint and oxlint's `import` plugin can read any source, so for them every write
still refuses the call.

Limits, which stable has too:

- **State of a plugin between the files of one call.** oxlint loads a plugin once
  for a call. A rule that remembers something of one file and uses it for the next
  gives answers that depend on which files share the call. Squeal sees no read
  there and no key names it. When such a file is written during the call, the
  answers of the others are kept, though they can rest on its old text. A rule
  that reads the other file from the disk is seen.
- A plugin that uses only the size, the existence or the folder list of a file:
  no key names that. An edit during the call refuses its answers, but a file that
  is as before again, or that changes later, does not lead to a new call.
- Two writes within one tick of the file system's clock have one stamp.
- What the watcher has not reported yet is not known.

### The legacy lock of a live root (032-436)

Stable (TS) probes a worktree's daemon by `locks/<id>.sqlite` (001 D10)
when the store has no fresh TS heartbeat: missing or free is `absent`, and
a same-scope lease of an `absent` owner expires at once
(`recordedDaemonLiveness`, `leaseExpired`). A live owner therefore holds
that lock (`root_lock.rs`) from after hosted admission, before the journal
and remote configuration, until after `claims::clear` and the Code and
Lint fences, and drops it before `run` returns its `Exit`. Stable then
reads the root as `unknown`, so the existing TTL on `leaseSeenAt` decides.
That is the only signal: no row, heartbeat or file beside the lock.

- Same shape as stable: `locking_mode=EXCLUSIVE`, `BEGIN EXCLUSIVE`, no
  busy timeout, a fresh connection per attempt. Retries for 2 s, since
  probes (stable `lockFree`, CLI `store::free`, presence) hold it for a
  moment. A holder past that is a daemon: the root fails to start.
- Fails closed on an unsafe path: a `locks` directory that is a link,
  another user's or world-writable; a lock file or SQLite sidecar that is
  not a regular file, is a link or hard link, or is another user's. The
  file's own mode is not checked (stable creates it with the umask's).
  A stop during the wait fences Main and ends without serving.
- No lock means nothing ran: `claims::clear` is skipped (a running claim
  on the id belongs to its holder). Development roots take no lock.
- Never open the lock path with `std::fs` in this process: closing any
  descriptor of it drops the POSIX locks. SQLite defers its own closes.
- The CLI's start and stop (`squeal-cli` `lifecycle/stop.rs`
  `native_holds`) recognise this holder by the root's own settled row and,
  where `/proc/locks` is readable, by the daemon's pid as the only holder.

## The wait for the report of a commit (032-742)

- The hook after a tool call that moved `HEAD` waits at most 0.5 s, so that the
  report of a commit comes with the same call. The report needs the listing.
- A switch has no commit to report on, and its listing often takes longer. So
  the hook looks at the end of `logs/HEAD`, without git. If every move
  since the published `HEAD` is a checkout, a reset, a rebase or a pull, it asks
  the owner for the pass and goes on. A commit among them, words that git does
  not use, or a log that does not lead from the one to the other: it waits.
- The owner makes that report after its listing. The next hook tells it,
  also one that only reads or ends the turn.
- One commit is waited for once in a worktree, by all hooks that come meanwhile
  (032-1376, `drive/head.rs`). The hook only asks. The owner looks for the commit
  by itself, five times at most, each for 0.5 s at most, since it can answer
  nothing while it compares the files. Any other question takes the look's place.
  A later hook does not wait: it starts a look only if none goes on.
- The hook then reads as one of a reading tool does: an engine that is not ready
  proves nothing, so no result of the old commit is told as current.

## Verification

From `rust/`, absolute `SQUEAL_NODE` and `SQUEAL_PEER_NODE` set to 22.19.0
and 26.13.0, then reversed. The second command includes test-only cuts at
writer submission, retry and the final freshness check.

```sh
~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --test store_and_engine -- registration:: --include-ignored --test-threads=1
~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --lib registration:: -- --include-ignored --test-threads=1
```

Real scratch writer and bundled node:test. Both orders passed locally.
Not a process restart or socket proof (70), platform matrix, benchmark,
D15 exception or resolution of the D14 patch exception.

## Hook caller (032-101, private, not a status reply)

1. Pin the server, root, `Handle::incarnation()` and consumer generation.
   Drop map locks. For pending work use `handle.hook_status(deadline)?`.
   This is inspection only: `fresh`, `keyed` and `current` are false, `growth`
   is absent. `ready` is not freshness. Check `quiet`, `refining`, `conflict`,
   `hold_until`, `phase` and running `tier`. Unknown ownership or omissions
   are not proof of no required tests. An active JS call can delay a full
   reconciliation until it ends. Use bounded polls under the original budget.
2. For current claims `let proof = handle.evidence(deadline)?;` takes the
   same refresh slot as `refresh`. Requires ready, nonquiet, nonrefining,
   `omitted` present (a whole listing, whatever it leaves out on purpose). `proof.policy()` borrows the settled `squeal_json::Object`
   pinned with these rows. Never log it. `files` are in SQLite `(project,path)`
   order. `keyed` validates the inventory key, `current` also requires settled
   history at that key. Current **includes failures**. `known` can be old:
   compare its optional key, provenance, remote, record time and exact check
   identities/outcomes. `closure` carries the dependency/runtime/view digests
   and unmade count, not the ordered walk, released by E on inventory ack.
3. In the short main read require `proof.growth == Some(inventory::stamp(tx)?)`,
   matching revision, ordered key/closure rows and independent result evidence.
   The owner samples the stamp **before** its final forced journal check. Peer
   invalidation or restoration retries discovery. An unrelated later advance
   can conservatively reject the join. Do not fetch a stamp after the fact.
4. Release the read before waiting. `handle.recheck(&proof, deadline)?` requires
   equality with another forced projection, including registration, policy,
   revision, withdrawals (even unnumbered), growth, phase and run details.
   On false/error discard the claim. Recheck outer pins after waits. Revalidate
   store evidence at submission too. This is not a reservation or atomic disk
   snapshot. No socket, receipt, consumer, denial or delivery is bound here.

Excess returns `FileTooLarge`, not a prefix. Internal evidence, unlike socket
detail, admits 32,768 files, 2,048 hosts, 262,144 checks and 128 MiB combined variable fields including
registration, owner, closure, history and names before copies. Ill-formed
names charge UTF-16 bytes. No diagnostics. Policy shares an immutable Arc.

`handle.request_groups(&[&str], deadline)?` once for open required **test**
groups. Deduplicate names before dispatch (1..=1,024 input names, 256 KiB,
2 s max). Unknown, non-required and unsupported groups reject the entire
request. A ready inventory with no runnable misses returns zero. The count
includes joined flights, not completion. Do not replay ambiguous submissions.
`handle.nudge_pending(deadline)?` after successful end-turn (100 ms max)
wakes the planner only. It does not record a turn or establish idleness.

### A group at `pause` or `stop` (032-903)

It starts when no session of the worktree is in a turn, or none is known: the
stable's `consumersIdle`, for tests and lint (`turns.rs`). Until 032-903 the
tests read "this engine has nothing to do", so they ran after each edit. The
owner reads the turns in the store only when a group has files to start. An
answer "in a turn" is good for 15 s, "no" for one start and at most 250 ms. A
silent Stop, and each session that goes (its end, SubagentStop, the cleaner),
make it look again at once. A turn without an end holds the group until the
session is removed or was not heard for 12 h.

### Confirming a pinned SQL projection (032-111)

`Handle::evidence(end)` acquires by full reconciliation (see 136 for a
busy owner). `recheck` is a **second full reconciliation**. In the real keyed
failure test it returned true but rotated `dev.ledger.<wt>.stamp` via
inventory `replace_exact` even without changes. The first hook projection
therefore failed its own 102 SQL revalidation (`durable evidence changed`).
106 checks that stamp too. Keep both guards intact. After such a read use
`handle.confirm(&proof, end)?` instead. This requires a prior fresh proof,
the same registration, a driver step, ready state, forced journal
peer check and whole evidence equality (including the original result
fingerprints). It cannot acquire freshness from inspection. A competing
refresh or dirty engine can refuse.

### Disk comparison before the final peer check (032-125)

Before this fix both a same-size edit with restored mtime and an ignored
listing addition could pass `guard.recheck(&owner)` **and** both SQL checks
for an already prepared test denial. No API change for 111: recheck outside
SQL immediately before submission. Still require `guard.revalidate(tx)?`
and the action-specific guards in the writer. False **or** error refuses the
claim. Reacquire after waits, never switch to stale history on failure.

For `Command::Confirm` only, after the ordinary owner step and poll,
`WorktreeEngine::confirm_inputs(at)` compares a ready publication
with a full pass, independent of watch delivery. The same withdrawal test
as at ack includes unnumbered stat, HEAD and listing changes. On movement
keep that exact pass for journal submission, not a rescan after a possible
revert. Environment-only movement also forces withdrawal. Return `WouldBlock`
without waiting for durable invalidation or rediscovery. On observation error
request reconciliation and return the error. A stable comparison neither
submits a pass nor replaces the inventory. Then project, sample growth and
force the existing peer check as before. No disk work inside a transaction.

Cost **per confirmation**, not per hook (projection and pre-submit recheck
can each call it): one git status and ls-files, optionally check-ignore on
stdin, full membership and exact-input stats, normal racy/changed hashing,
registered listing reads and impact calculation. If unchanged, compare
settled config, install fingerprints per project, project executables and
the session's Node, which a Vitest or Jest host runs on (032-1274).
No host discovery, list, closure or test call for the comparison. Two stable
checks in `tests/confirmation.rs` added no writer submissions or session
Node starts with no version pin. Config resolution can still probe Node
for an eligible pin (uncached executable or PATH shim). An ordinary step
can independently run scheduled work.

A busy refresh, unready or pending owner can refuse. A quiet one, whose test
hosts are closed, compares a listing that still stood when they closed, opens
no host and stays quiet (032-1018). It refuses with a remote pytest whose
machine is awake, which would have to be asked. A synchronous
scan delays this root's mailbox and runner polls. The original deadline
covers queue and reply, not cancellation of started work (git up to 5 s per
child, pin search up to 5 s, no hard filesystem bound). A gated git test
expires a queued request and catches an edit after the last watch drain.
Disk is not atomic with the SQL commit: changes after a path's observation
can still race submission, and unobserved change/revert is not ruled out.
No new D15 exception or change to D14's replacement-patch limitation.

### Acquiring during a flight (032-136)

For `hook_read`'s `Mode::Fresh` use `owner.fresh(self.end)?` with the original
deadline. Only a live owner can create a `Cut<'_>`.
Keep Pending on inspection. The owner chooses at dispatch, never from a
prior inspection. With a flight or a nonquiet remote it uses the 125
confirmation path after the normal step and poll. A dormant remote is not
woken by Fresh: refuse if no suitable publication is ready. No discovery behind the busy host or new inventory on stable inputs.
Competing refresh, incomplete, quiet, refining or changed state can refuse.
Never fall back to inspection for current claims.

While running, sample the scratch ledger stamp digest with growth before
the forced peer check. Whole evidence equality now rejects a stamp rotation
even between acquisition and the first SQL projection at the same revision.
Use `cut.project` or `project_with_external` as before. They recheck after
projection. Keep the outer pins, pre-submit confirmation outside SQL and
`guard.revalidate(tx)` in the immediate job. Do not spend this guard at a
held vote. The 125 cost and observation limits apply to acquisition too.

In `tests/mixed_flight.rs` full refresh timed out at two seconds with a
real gated Node test. The fresh cut lets Stop see a separate current failure
and the required group still open. The running file is keyed, not current.
No extra writer submission or second launch. Completion invalidates the cut.

### Fresh through settlement (032-188)

No caller change. Keep the one `owner.fresh(end)?` and the same outer
rechecks. In 173's gated Slow test, `settling` with a pending write
already occurred **before** `pending_run()` existed. `poll_run` takes the
JS report, requests reconciliation and keeps the flight through revision,
inventory and result acknowledgement. An intermediate ready inventory
is not the settled answer. A `Fresh` dispatched during this flight keeps
the exclusive refresh slot and original deadline across that work. The
ordinary owner loop still services one control per step and polls the
journal. A still executing test gets 136's immediate comparison, not a
wait for completion. `Confirm` and `published` do not join settlement, only
a save of results that is under way: beside many short runs there is nearly
always one, and it takes milliseconds (032-602).

Refuse on withdrawal since dispatch, conflict, engine problem or failed
comparison. Journal failure retires the owner. After ack compare inputs,
pin the ledger stamp even though now idle, check peers and publish before
reply. This does not reserve the evidence for a later SQL read or vote.
The 125 cost, deadlines and observation limits still apply.

### One waiting Stop dispatch through publication (032-262)

Slow calls `handle.dispatch_groups(names, end, Some(pin))` once after winning
and checking the handoff. Keep the decision's policy, consumer and accepted
handoff nonce. `request_groups` remains immediate for ordinary callers. An
executing JS test can still be joined immediately. Only a pinned request
arriving with `settling` takes 188's exclusive slot. This covers
pending revision and result writes, discovery without a write, and the
intermediate ready inventory. Do not retry an error or extend the earlier
of the caller's deadline and the existing 2 s cap.

After result ack require the same withdrawal count, confirmed inputs and
peer check. Compare the settled policy and original consumer and handoff in
a short Main read before queueing. Release SQL and recheck retirement and
deadline first. Submit all names once: the completed file can now contribute
zero while another group still needs a run. Counts do not prove completion.
This comparison does not lease the handoff or freeze disk. The next poll and
TakeHold still have to prove current evidence and the original turn.

## Group slots (032-1127)

The hosted resolver keeps `capacity.groupSlotScope` alongside the CPU
settings. Only a group with `limits.maxParallel` tries a shared slot, once
its trigger, dependencies and CPU offer allow it to start. `step_with_slots`
tries the permits in index order with zero busy timeout, never holding the
clone mutex during I/O. A partial set narrows the run and its charge.
`Turn::finish` returns unused CPU offers. An empty set starts nothing and
rechecks once per group after a second, not once per file. A waiting group
does not cut background work on every retry. A synthetic quiet plan takes
nothing. A real flight holds its SQLite connections through cancellation,
not just until the request to cancel. A dead daemon loses its locks.

`slots.rs` uses stable's `slow.lock`, `slow.<i>.lock` and
`group.<name>.<i>.lock`, `holder` and `holding` in the user's runtime directory
or its `repo.<hash>` child (default). The id is stable's `repository-id` in
the common store directory. Development scratch never creates this file in
the live clone. `drive/host_slots.rs` publishes changes to `slow-tier:<id>`
and `group-tier:<id>` for status and ps. A slot error leaves the group
waiting with a note, cleared on recovery. Local reservations avoid opening
another connection for a busy permit held here.

A first queued run has no inherited `test_file_keys.pending` debt. The same
transaction publishes and clears `slot-queue:<id>` with the waiting groups'
queued file names and keys. `ps` counts only matching keys with no existing
queue mark or running claim. This does not create debt on a restart.

## Runner-host notes (032-1126)

`step_collect` forwards `Event::Note` from the same discovery and run sessions
as coverage. `drive/runner_notes.rs` records the engine revision of the step,
not the later writer turn. A pending batch has the same bounds as the stored
list (20 total, three per topic). One write at a time, polled except at stop.
A repeated named message does not replace itself after a host restart. The
latest message on each topic, including a runner's recovery, is what status
shows. Silence is not a recovery. A message without a topic is a historical
note, as in `src/core/notes.ts`.
