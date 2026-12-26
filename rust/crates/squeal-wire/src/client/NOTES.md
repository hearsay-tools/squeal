# Local host client (032-42)

`Client::start` takes absolute Node and CLI paths, the worktree root, its
complete environment and temp directory. The CLI build script supplies
`BUNDLE_VERSION` from `package.json`. Only `started().host` after the two
handshake checks supplies Node identity to the engine. A runner's options
and policy, method arguments and success values use ordered `squeal_json`
values. Preserve those values through `describe_runner_failure`; do not
convert error strings to UTF-8 before projection.

`request` returns an owned `Call`. Keep its id to cancel it. `Call::wait`
consumes it and can run on a different thread from the event consumer.
The caller sends `Notice::Policy` on change and `Notice::Forced(run)` after
handling `Event::BeforeForce`. Do not wait synchronously for a run with that
hook while leaving events unread. Each cancel has its own reply; the run
can still return a partial report. Node's adapter acts on `Cancel::Stop`,
not `Cancel::Signal`. It reports a note for the bare fixture, not `fileEnded`.

The caller chooses a finite total deadline per request, including start and
cancel. Events do not extend it. A missed deadline, malformed frame, terminal
error or exit loses all outstanding calls. One poll loop owns the child and
all three pipes. Each turn services bounded chunks, even under continuous
output. After exit it allows at most 200 ms to drain inherited pipes. Close
has one deadline for the reply, then the same budget for exit. On loss or
drop the pump kills the group, polls for reaping for up to 200 ms and then for
up to 2 s until every member has at least begun to exit (032-993): the kernel
frees a large heap first. Between the kill and that look it ends what the runs
left (032-990). Another child in a group of its own is not killed and gets
200 ms. An error names what still runs.
A child that has still not exited goes to a background waiter without its pipes.
Neither the caller's final reply guard nor drop waits more than one extra
second for the pump, and a stop no more than `AFTER_CLOSE`. The client does not own detached test process groups.

From `rust/`, `cargo test --locked -p squeal-wire` exercises the scripted
peer without Node. `SQUEAL_NODE=$(command -v node) cargo test --locked
-p squeal-wire --lib client::bundle -- --ignored` exercises the checked-in
CLI on a scratch project. The Rust parity workflow runs it on Node 22.19.

## Engine round trip (032-50)

`src/client/bundle.rs` is the executable example on the committed CLI.
Use `squeal_wire::runner::Session` with `squeal_store::repos::TestFileRef`.
No store opens here. One session serves one local host. The engine owns
config resolution, the clock for scheduling, run evidence and restart.

1. `Session::start(launch, HostRunner::NodeTest, options, policy, budget)`
   validates the same handshake as `Client::start`. `options` is ordered
   `{"childEnv":{},"process":{"project":project}}` for the bare node:test
   adapter. Supply the resolved entry (name, node, argv, env, include, etc.),
   not a config file or a guessed executable. `launch.program` starts the
   host; the project's `node` runs tests and can differ. `policy` is the
   wire HostPolicy (observe, exclude, excludeProjects, coverage,
   coverageChildren, optional tierSize and inputs). Send `policy(new)`
   on change before the next request. Read only `started().host` for D14.
2. Requests take a final `Duration` and return `Result<Pending<T>, ClientError>`.
   Keep the handle. `id()` is per session, `deadline()` is monotonic.
   `try_take()` returns `None` until ready. Retire on the first `Some`,
   whether success or failure. `wait()` consumes the handle. Dropping it
   does not cancel the request. Start and close are bounded synchronous
   operations. Run them off a shared dispatcher.
3. For 51, `test_files(budget)` lists refs. `environment(budget)` returns
   one `Environment` per project. Give `.runner` to the keys crate;
   `.root`, `.packages`, `.observed_loads`, `.imports` and `.roots` carry
   the additional observations. `closure(&file, budget)` checks the returned
   identity and gives `.paths`, `.packages`, `.imports` and `.globs`.
   Missing packages mean unknown, not empty. Keep import order, and check
   each `FileImports.sha1` against the bytes read before trusting its edges.
   Package names are `JsString`. Fields required as Rust strings by keys
   and file refs reject lone surrogates instead of replacing them. Remote
   core overrides are unsupported. `enumerate` and `global_setups` return
   ordered records, not projections. `global_setups` and `recheck` return
   `Ok(None)` when not advertised.
4. On edits `invalidate(&changes, budget)` sends path and kind (`NamedTouch`
   adds `named:true`). Handle `recreated_projects` and optional `relist`
   before relying on old observations. `affected(&paths, budget)` returns
   direct and transitive refs. The host can serialize these calls behind
   a run. Submit without waiting in the edit loop.
5. For 53/54, `run(&files, options, budget)` takes ordered WireRunOptions:
   `runId` string, absolute `logDir`, `timeoutMs` number or null, then any
   optional fields such as `workers`, `childEnv`, `beforeForce:true`. Even
   with null, supply a finite transport budget. There is no renewable idle
   timer here. Poll pending handles and drain `try_event()` in bounded steps
   even without edits. `event_timeout(duration)` waits for an event only.
   Drain again after a reply before using `values()`. At most 1,024 events
   queue. Overflow loses the host rather than blocking or skipping events.
   No event history is kept after delivery. With `Launch.sweeps`, a run's
   reply comes once what its tests left running has ended (`leftovers.rs`);
   `answered()` says that the host itself is done. Call `forced(run)` after the
   `BeforeForce` hook. `cancel(id, Cancel::Signal | Cancel::Stop, reason,
   budget)` returns whether the host found the run, not a result. Use the
   pending run's numeric id, not `runId`. Keep polling the run itself.
6. The report checks the required top-level shape and stays an ordered
   `Value`, including UTF-16 errors, `observed` and provenance. The engine
   validates each result and stability, not the wire. Even `completed` may
   have **no** completed files. `ClientError::Lost { timed_out, .. }` is
   not a report. Retire this host and all unproved work. Check `lost()`
   even while idle. `Rejected` is a method error. `Invalid` includes bad
   evidence, never an empty discovery or pass. `close(budget)` consumes
   the session. See the exit bounds above.
