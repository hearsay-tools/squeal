# Beta.5 R6: first registration after a late Ready, repair evidence (032-356)

Worker notes for 032-356, 2026-12-21. Base `33725b546b`. Red regression in
commit `9afcfb8263` (tests only, not for integration while red). No product
file is changed. Design input for 032 D16 at `4098dbc88a`, answering the
early challenges `reviews/beta-5-r6-start-early.md` (`c241bf4e95`) and
`reviews/beta-5-r6-handoff-early.md` (`ff5818023b`).

**Summary.** The loss reproduces deterministically with the shipping CLI
and daemon. Two facts shape any repair. First, an edit is safe only once
the root's engine has published its first observation: a write after the
inotify watch exists but before that publication was lost in 2 of 3 runs.
Second, the test's hold sits before bind, which a socket handoff cannot
reach. The D16 handoff is feasible as designed below. It cannot make the
strict "Ready, then PreToolUse, then an immediate write" schedule safe
without delaying Ready, because the window from drain to first publication
measured 146 to 185 ms. That conflict needs a decision before implementation.

## Evidence

One disposable Boat sandbox `bx_y8eu9he5`: large type (8 vCPU), BogoMIPS
5100.0, 4 KiB `dsync` write 1.6 ms, Rust 1.100.1, Node 24 from the image.
Debug test build of the shipping `squeal` binary. Each run used a fresh
seeded repository (`tests/daemon/mod.rs` `seed`): lookup-only by default,
no earlier results.

**Hold.** The test opens the live scratch and holds `daemon-launch.lock`,
as a launcher holds it until its child is Ready. SessionStart's real
connect finds no endpoint, probes to its watchdog and exits 0, silent, at
1.5 to 1.8 s. The test then releases the claim and launches the shipping
daemon itself (`launch::ensure` with `--serve-live-inherited`). Stats shows
no root for the worktree. This is a delay **before bind**.

**Delivery.** PostToolBatch (one Edit call) every 1.5 s, at most 10, two
more after the first telling, then Stop. "Told" counts hook outputs naming
the failure. "Ran" reads a `fail` result after revision 0 in the store.
"Watch" reads the daemon's `/proc/<pid>/fdinfo` for an inotify watch on
the root inode just before and just after the write, with no wait.

| Case (test in `first_edit.rs`) | Runs | Watch before/after write | Ran | Told |
|---|---|---|---|---|
| No prompt, PreToolUse(Edit), immediate write | 2 | false/false | no | 0 (red) |
| Headless prompt (not attended), PreToolUse, write | 2 | false/false | no | 0 (red) |
| Interactive prompt, PreToolUse, immediate write | 5 | true/true (4 recorded) | yes | 1 |
| Ordinary `squeal stop`, no earlier results, interactive prompt, write | 2 | false/false | no | 0 (red) |
| Write as soon as the root's inotify watch exists | 5 | true (polled) | 1 of 5 | 1 of 5 (red) |
| Write as soon as the first observation is published | 4 | (not read) | yes | 1 |
| Held `squeal stop --until-start` control | 2 | n/a | no | 0, no root (green) |

In the watch-only case the one passing run had already published when it
wrote ("observation published at write true"); the four losses had not.
The first published observation read `revision 0, ready false, pending
true, fileCount 0` at clone time 146, 164, 179 and 185 ms, so it precedes
the first inventory. Run command (Linux, from `rust/`):
`cargo test --locked -p squeal-cli --test cli -- daemon::first_edit --test-threads=3 --nocapture`.
`cargo fmt --check -p squeal-cli` and
`cargo clippy --locked -p squeal-cli --tests -- -D warnings` passed.

**Ordinary stop, cold.** With no earlier results the ordinary stop control
loses the edit too, unlike the research's control with results (`x2600`).
The write lifts the stop, but the first registration after it takes the
edited bytes as its baseline.

## Watch subscribed is not baseline captured

`Watch::start` subscribes inside `WorktreeEngine::start`
(`squeal-engine/src/assembly/mod.rs:233-240`). The owner publishes its
first observation only after its first loop step, which drains the watch
(`squeal-engine/src/assembly/drive.rs:103-106`,
`squeal-daemon/src/registration/drive.rs:148`). The losses fit an event
queued before that first drain being folded into the first reconcile pass,
where a lookup-only baseline does not run it. An event after the first
publication lands in a later batch and marks the file changed
(`assembly/plan.rs:264-276`). This explains the table; the exact fold is
read from source, not traced. The first published observation of the
registration (Stats `roots[].observation` not null for the same
`registration`) is the only existing witness found. Register, Ready, a
registration id, a consumer generation and the inotify watch are not.

## Before bind and after bind

`service/mod.rs:356-383`: lifetime adoption, `Server::bind` (366), temp
(367), `Writers::open` (368), `Service::new` (369), then `ready()` (383).
A real cold start spends most of its delay after bind (a fresh store's
schema and syncs, 340 ms in 33 syncs on a slow disk in
`beta-5-validation.md`). A delay before bind (scope start, exec on a loaded
host, a held claim) leaves no endpoint. Nothing can accept intent then.

The committed tests hold before bind, so they stay red under the handoff
below. The shipping binary has no deterministic hold after bind: writers
use a zero busy timeout, so a held SQLite lock makes the daemon exit, and
SIGSTOP also freezes the desk. Proposed holds, both without a product
switch:

1. Shipping chain: the test acts as launcher. It takes the launch claim and
   the lifetime lock, starts the shipping binary with the locked lifetime
   file on stdin (as `launch/spawn.rs` does) and `LD_PRELOAD` of a test
   shim that blocks the first open of `store.sqlite` until a gate file is
   removed. Linux glibc builds only; the shim needs `cc` or a fixture
   `cdylib`, a new test fixture to approve.
2. Daemon crate: a `#[cfg(test)]` barrier between bind and `Writers::open`
   in `serve_layout`, for the admission and race cuts.

Then the pre-bind tests become the pre-bind limit control, by decision.

## Proposed handoff (D16)

**Sequence.**

1. SessionStart only, after its own settings and opt-in checks
   (`provider.rs` `connect_at`). When the endpoint greets **Starting** with
   a validated incarnation, version and clone id, and budget remains, send
   one `Intend { settings }` frame on that same connection. Any other
   greeting keeps today's path: Ready proceeds as now, no endpoint or
   Stopping stays silent.
2. The desk handles exactly that tag while Starting
   (`socket/desk.rs:196` keeps refusing everything else). Admission takes
   the intake owner's lock: Starting and room, then accept and reply
   `accepted`; Ready, reply `ready` (the hook continues on today's Ready
   path inside its unchanged budget); Stopping or full, `unavailable`.
3. `ready()` takes the same lock, flips Starting to Ready and takes the
   queue, then returns. Ready is not delayed. A frame that crossed the
   flip sees Ready under the lock and is refused explicitly. No entry is
   accepted after the only drain.
4. A drain thread consumes the taken queue sequentially, one entry at a
   time, after `Service` exists. For each: drop it if expired; run a
   validation-only preflight (stop facts, held stop, unchanged-tree
   ordinary stop, settings validation, root identity) with fresh evidence;
   then `Service::register(settings, None, deadline)`. A present
   registration with equal settings is a no-op; different settings refuse
   (`registry.rs:245-269`). No replacement.
5. The hook exits silently after `accepted`: no Open, no consumer, no
   generation, no primer or debt change, no vote, no output. The first
   registering boundary later (prompt or PostToolBatch) behaves as today.

**Authority and replacement.** Settings travel only on the connection
whose greeting named the incarnation; the client rechecks incarnation,
version and clone before writing (as `client.rs:83-93`). The queue lives
in that process only, so a successor incarnation never receives them.
The drain re-evaluates permission at consumption; acceptance is not an
authorization. A stop serializes with the drain through the registry's
per-root transition (`changing`, `reserve_start`); the drain holds no
lock across Git, writer waits or engine bootstrap.

**Bounds.** At most 16 entries (the per-root queued-call bound) and 1 MiB
of settings in total, each frame within the existing 256 KiB request cap.
Intent lifetime runs from acceptance, 30 s (the launch cap), not renewed.
One drain thread; each entry gets one bounded attempt (registration
deadline 2 s), retired before the attempt. Same root with equal settings
coalesces into the first entry without renewal and replies `accepted`.
Same root with different settings marks the root conflicted: neither
entry starts and the later caller gets `conflict`. Distinct roots in the
same clone queue separately (concurrent joiners).

**Failure and teardown.** Partial frames create nothing. A lost `accepted`
is unknown to the hook; it exits silently and never replays. The next
batch reads real state and claims no readiness. Shutdown before the drain
drops the queue; Stopping accepts nothing. Boot failure before `Service`
exits the process with the queue in memory; nothing is written. Entries
are cleared on start, refusal, expiry and teardown.

**Privacy.** Settings are held in memory only: no disk, argv, daemon
environment, logs, Stats, errors or Debug (`Settings` has no Debug). The
queue entry holds `Settings` and an accept instant, nothing of the hook.

**Old peers.** A new hook with an old Starting daemon gets an unknown
tag refused and stays silent. An old hook never sends the tag. Unequal
versions are already refused before writing.

## What the handoff does and does not close

It starts the root's engine shortly after Ready without a prompt, for the
launcher and for joiners from other worktrees. The edit is safe only after
the engine's first publication, 146 to 185 ms after Service creation on
this machine. An agent's first edit normally comes seconds after
SessionStart, so the realistic schedule is covered. The strict schedule
(release, PreToolUse, write within tens of ms) is not; meeting it needs
Ready to wait for the drained engines' first publication, which D16 rules
out. The no-pre-hook case is the same window, and a pre-bind delay is not
reachable at all.

**Proposed positive regression.** Post-bind hold (above), SessionStart
misses Ready, release at a fixed time, PreToolUse(Edit) and the failing
write at a fixed later time (the research's 11 s), only PostToolBatch.
Require a real run and one delivery; record watch and publication order
without waiting on them. Separate limit controls: write while the intent
is pending, write between Register and first publication, pre-bind delay.

## Ownership proposal

- `squeal-daemon/src/socket/{mod.rs,desk.rs,client.rs,message*}`: the
  `Intend` tag, Starting admission and the client's Starting exchange.
- `squeal-daemon/src/socket/` new `intake.rs`: the bounded queue, its lock
  and the Ready flip hook.
- `squeal-daemon/src/service/mod.rs` (`serve_layout`) and a new
  `service/intake.rs`: drain thread, validation-only preflight call.
- `squeal-daemon/src/service/preflight.rs`: a validation-only entry without
  consumer authority, if the existing one needs a hook.
- `squeal-cli/src/hook/provider.rs`: SessionStart's Starting branch.
- Tests: `squeal-daemon/tests/` socket and service cases for C1 to C5,
  `squeal-cli/tests/daemon/first_edit.rs` and a test fixture for the
  post-bind hold.

## Costs

Hook: one extra frame on the Starting path only, inside the existing
budget. Daemon: one drain thread for at most 16 entries per start, memory
at most 1 MiB until drained or 30 s. Boat for this note: one large
sandbox, about 75 minutes, deleted after.

## Unresolved

- Strict immediate-write schedule versus not delaying Ready (decision).
- Post-bind deterministic hold: LD_PRELOAD shim fixture or daemon test
  barrier only (decision).
- Whether the first observation is a sufficient witness by contract, not
  only by these runs. The first drain before the first publication is
  read from source.
- Half-open (kill between Open and Register) was not reproduced here; the
  handoff does not change it, since SessionStart reaches Open only after
  Ready.
- Codex, Antigravity and stable were not rerun.
