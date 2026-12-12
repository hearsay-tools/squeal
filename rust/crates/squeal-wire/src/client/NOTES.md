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
drop the pump kills the direct child and polls for reaping for up to 200 ms.
A child that has still not exited goes to a background waiter without its pipes.
Neither the caller's final reply guard nor drop waits more than one extra
second for the pump. The client does not own detached test process groups.

From `rust/`, `cargo test --locked -p squeal-wire` exercises the scripted
peer without Node. `SQUEAL_NODE=$(command -v node) cargo test --locked
-p squeal-wire --lib client::bundle -- --ignored` exercises the checked-in
CLI on a scratch project. The Rust parity workflow runs it on Node 22.19.
