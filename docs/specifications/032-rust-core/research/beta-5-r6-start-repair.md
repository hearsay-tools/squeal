# Beta.5 R6: first registration after a late Ready, repair evidence (032-356)

Worker notes for 032-356, 2026-12-21. Base `33725b546b`. Pre-bind red
reproduction in `9afcfb8263` (tests only, not for the candidate). Repair
per 032 D16 at `4098dbc88a`, answering the
early challenges `reviews/beta-5-r6-start-early.md` (`c241bf4e95`) and
`reviews/beta-5-r6-handoff-early.md` (`ff5818023b`).

**Summary.** The loss reproduces deterministically with the shipping CLI
and daemon. The repair is the D16 startup handoff, implemented in
`f0d2075150` (daemon), `1c1dbcfcf4` (hook) and `656deda57a` (tests). With
a hold after bind and the original schedule (Ready at 2.6 s, first edit at
11 s, no readiness wait), the four positive cases lose the edit on the
unpatched hook and run and tell it once with the handoff. The same holds
for the real SessionStart launcher with a throwaway sleep after bind.
The handoff does not reach a delay before bind, and it does not make an
edit safe in the first few hundred milliseconds after Ready: a write after
the inotify watch exists but before the engine's first published
observation was lost in 4 of 5 runs. The first publication is a measured
proxy for "baseline captured", not a contract witness.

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

**Ordinary stop, cold.** With no ledger and no results, a plain stop
before bind loses the edit too: the write lifts the stop, but the first
registration after it takes the edited bytes as its baseline. This is not
evidence against D16 and not a required first-edit positive: 032-362
(`2f084ade39`) shows a plain stop with an earlier ledger and no results
runs and tells once on R6, while the stable release (0.1.812) keeps the
same lookup-only baseline miss. Plain stop behaviour and the baseline stay
as they are; the held stop stays a negative control. Warm restart
scheduling is resolved separately.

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
`registration`) is the best existing proxy found, measured in these runs
only, not a guarantee by contract. Register, Ready, a registration id, a
consumer generation and the inotify watch are not even proxies.

## Before bind and after bind

`service/mod.rs:356-383`: lifetime adoption, `Server::bind` (366), temp
(367), `Writers::open` (368), `Service::new` (369), then `ready()` (383).
A real cold start spends most of its delay after bind (a fresh store's
schema and syncs, 340 ms in 33 syncs on a slow disk in
`beta-5-validation.md`). A delay before bind (scope start, exec on a loaded
host, a held claim) leaves no endpoint. Nothing can accept intent then.

The pre-bind tests of `9afcfb8263` hold before bind, so the handoff
cannot reach them. They stay on the worker branch as the pre-bind and
early-write reproduction and leave the candidate tree in a later commit
(rerun them with `git checkout 9afcfb8263 -- rust/crates/squeal-cli/tests/daemon`
and the command above). The shipping binary has no deterministic hold after
bind: writers use a zero busy timeout, so a held SQLite lock makes the
daemon exit, and SIGSTOP also freezes the desk. The approved hold is a
`dev-harness` fixture, `service::serve_live_held`, that runs a live daemon
in the test process and calls a barrier after `Server::bind`, before the
writers. It has no preload, delay switch, environment variable or new
artifact. The shipping CLI never enables the feature; `squeal-cli` takes it
as a dev-dependency only.

## Implemented handoff (D16)

**Hook** (`squeal-cli/src/hook/provider.rs`, SessionStart only). The same
2 s deadline as before. `launch::ensure_live_or_starting` runs today's
launch or join unchanged until 150 ms before that deadline. Only from then,
and only when a bound endpoint still greets Starting, does it return that
greeting. The hook sends one `Intend { settings, hook }` frame to that
incarnation (`socket::intend` rechecks incarnation, version and clone
before writing):

- `accepted`: exit silently. No Open, consumer, generation, primer, debt,
  vote or output.
- `ready` from the same incarnation (it crossed the flip, so it was
  confirmed not accepted): continue on the normal Ready path inside the
  same deadline.
- Anything else (refusal, timeout, lost reply, other incarnation): the
  existing silent miss. Never resent, never rebound.

A healthy launch (Ready before the reserve) never reaches the new branch,
including `daemon/budget.rs`'s cases. Trade-off: a Ready that would arrive
in the last 150 ms of the budget now gets the handoff instead of the
normal registration and primer.

**Desk** (`socket/desk.rs`, `socket/intake.rs`). Only the `Intend` tag is
admitted while Starting; everything else is refused as before
(`desk.rs` and `client.rs` both still treat Starting as not ready). One
lock orders admission, the Ready flip and Stopping:

- Starting: accept, or refuse with Busy at 16 roots or 1 MiB in total,
  each intent counted as its complete encoded frame, hook identity
  included (follow-up `bee5708a42`; no eviction). Same root and equal settings: coalesce, no renewal of the
  30 s lifetime. Same root and different settings: the root is voided
  (Conflict), neither starts.
- The flip from Starting to Ready takes the queue exactly once, then
  returns. Ready is not delayed. A frame that crosses the flip gets
  `ready`. Nothing is accepted after the take.
- Stopping accepts nothing and drops what was not taken. A boot failure
  before `Service` exists drops the queue with the process; nothing is on
  disk.

**Start** (`service/intake.rs`, `service/preflight.rs`,
`service/registry.rs`, `registry/history.rs`; follow-up `ccf7853b19` after
the parent review). One thread after Ready starts the taken intents in
acceptance order, one bounded attempt each (2 s, capped by the intent's
lifetime). It skips an intent that is voided, expired, or whose root
already has an engine. Then:

1. Permission: the existing Preflight, which joins or creates the root's
   History binding (its legacy migration is the one the hook's own
   SessionStart Preflight performs). Only `Open` continues.
2. Create only if absent: the intent reserves the root only if the slot is
   still that exact binding. A normal registration (equal settings or
   not), a successor binding or a transition wins and is never touched.
3. The binding's history drains; the slot is now the intent's own
   `Starting`, which excludes every other registration change.
4. Under that reservation, the expiry and a fresh stop decision are read
   again (a legacy mark fails closed). Not open: the intent gives back its
   own reservation, before any engine.
5. Register's own start tail (`start_reserved`, shared) starts the engine.

No post-start fence, no unregister, no rollback against any registration
id. Shutdown joins the thread before the writers close. No consumer,
output, vote or replay. The first version (`f0d2075150`) registered and
then fenced; with equivalent cuts it claimed a competing equal
registration as its own, started a transient engine under a stop that
landed after the permission, and ignored expiry after the permission.

**Privacy.** Settings stay in this process's memory: never on disk, in
arguments, the daemon's environment, logs, Stats, errors or Debug.

**Old peers.** A new hook and an old Starting daemon: the unknown tag is
refused and the hook stays silent. An old hook never sends the tag.
Unequal versions are refused before writing.

## Post-bind results

Disposable Boat sandbox `bx_cb2bmfdq`: large type (8 vCPU), BogoMIPS
5100.0, debug build, deleted after. Command (Linux, from `rust/`):
`cargo test --locked -p squeal-cli --test startup -- --test-threads=6 --nocapture`.
Schedule: SessionStart at 0 while Starting (silent, under 2 s), Ready
released at 2.6 s, at 11 s the optional prompt and PreToolUse(Edit), the
failing write at once, PostToolBatch every 1.5 s, Stop.

| Case | Unpatched hook | With the handoff (3 runs) |
|---|---|---|
| No prompt | ran no, told 0 | ran, told once |
| Headless prompt | ran no, told 0 | ran, told once |
| No PreToolUse | ran no, told 0 | ran, told once |
| Two worktrees join one Starting clone | both lost | each ran, told once |
| Held stop recorded before the clone starts (control) | not run | nothing ran, no root |
| Held stop after the intent started the root (control) | not run | retired, nothing ran |
| Conflicting intents for one root (control) | nothing ran | nothing ran |

"Unpatched" is the same tree with `provider.rs` at `3d7b163088`: the
daemon side is present but never receives an intent. After the follow-up
the suite (7 cases) passed twice more at 4 threads on sandbox
`bx_suyne9zj`. At 7 threads on 8 vCPUs one run failed with hooks taking
2.6 to 3.5 s against their own 2 s budget, before Ready: sandbox overload,
not the start path.

**Stop during start.** A `squeal stop` whose Stats read lands while the
intent holds its `starting` slot exits 1 with "invalid data" and records
no stop (`launch::registration_state` refuses an own `starting` row): 1 in
12 runs of a stop issued while Starting. Any first Register of the same
worktree has this window; the intent's reservation adds the history drain
and one stop-mark read to it. Not changed here (the stop command is
outside 356); the CLI control now stops after the intent started, and the
daemon tests cut the window between permission and effect.

**Daemon cuts** (`tests/service/intent.rs`; red is `f0d2075150`'s
algorithm with the same cut points, a throwaway build):

| Cut | Red | Green |
|---|---|---|
| Equal Register after permission | claims it (Registered) | Skipped, winner untouched |
| Held stop after permission | transient engine (Retired) | Ineligible, no root |
| Held stop under the reservation | transient engine (Retired) | Ineligible, slot given back |
| Register under the reservation | succeeds | Busy |
| Expiry under the reservation | Registered | Ineligible, no root |
| 66 kB settings + 8 kB command | 15 admitted | 14 admitted |

**Launcher proof.** The real SessionStart as launcher, a Boat-only build
with a throwaway 2.6 s sleep after bind (never committed), the same
schedule, one run per variant:

| Variant | Unpatched | With the handoff |
|---|---|---|
| No prompt | SessionStart 1.82 s silent; ran 0, told 0 | 1.67 s silent; ran, told once |
| Headless prompt | 1.81 s; ran 0, told 0 | 1.67 s; ran, told once |
| No PreToolUse | 1.81 s; ran 0, told 0 | 1.67 s; ran, told once |

**Checks.** `cargo fmt --check -p squeal-daemon -p squeal-cli`;
`cargo clippy --locked -p squeal-daemon -p squeal-cli --features squeal-daemon/dev-harness,squeal-daemon/daemon-allocator --tests -- -D warnings`;
`cargo clippy --locked -p squeal-daemon -p squeal-cli -- -D warnings`;
`cargo test --locked -p squeal-daemon --features daemon-allocator,dev-harness --lib -- socket launch service lifecycle registration hook_ intake`
(278 passed, 135 ignored, including the five intake unit tests and the
admission race over the flip);
`cargo test --locked -p squeal-cli --test cli -- daemon:: --skip daemon::first_edit`
(13 passed, including `budget`); `cargo test --locked -p squeal-cli --bin squeal -- hook daemon` (6 passed).
All passed. After the follow-up, on `bx_suyne9zj`: fmt and both clippy
commands clean; the daemon `--lib` filter above 285 passed, 135 ignored;
`service::intake socket::intake` 12 passed; `daemon::` 13 passed; the
startup suite 7 passed twice at 4 threads; the deterministic stop
control 8 of 8 in four parallel processes.

**Held stop and launch (032-366 overlap).** 356 adds no launch path. At
`33725b546b` SessionStart already launches or joins (`ensure_live`)
before any stop check, so a SessionStart under a held stop already starts
a rootless daemon, the same class as 366's UserPromptSubmit finding. 356
reuses that launch unchanged; a launch gate for 366 in the hook would
cover both. 356 adds only a daemon-side Preflight on a clone that already
runs, which under a held stop starts nothing: already stopped (the CLI
case) and stopped during the start (the daemon cuts).

## What the handoff does and does not close

It starts the root's engine right after Ready without a prompt, for the
launcher and for joiners from other worktrees, so the realistic schedule
(first edit seconds after SessionStart) runs and tells once. It does not
reach a delay before bind (no endpoint, nothing can accept). It does not
make an edit safe within the first few hundred milliseconds after Ready:
the engine's first publication came 146 to 185 ms after Service creation
here, and a write before it can be folded into the baseline. Closing that
would need Ready to wait for the started engines, which D16 rules out.

## Files

- `squeal-daemon/src/socket/{mod.rs,desk.rs,client.rs,intake.rs,message.rs,message/settings.rs}`:
  the `Intend` tag, Starting admission, the bounded intake, the client.
- `squeal-daemon/src/service/{mod.rs,intake.rs,preflight.rs}`: startup
  wiring, the start thread, the stop fence, the `dev-harness` fixture.
- `squeal-daemon/src/launch/mod.rs`: `ensure_live_or_starting`, the
  SessionStart observer; other callers unchanged.
- `squeal-cli/src/hook/provider.rs`: SessionStart's handoff branch.
- `squeal-daemon/src/service/{registry.rs,registry/history.rs}`:
  `reserve_intent`, `release_starting` and the shared `start_reserved`
  (follow-up, granted by the parent review).
- Tests: `squeal-daemon/tests/service/intent.rs`,
  `squeal-daemon/tests/socket/intake.rs` (and one match arm in
  `tests/socket/mod.rs`), `squeal-cli/tests/startup.rs` and
  `tests/startup/first_edit.rs`. `squeal-cli/Cargo.toml` adds the
  `dev-harness` feature to a dev-dependency.

## Costs

Hook: one extra frame on the Starting path only, inside the existing
budget, and only in its last 150 ms. Daemon: one short-lived thread per
start with intents, at most 16 intents and 1 MiB until taken or 30 s.
Boat: three large sandboxes, about 75, 60 and 50 minutes, all deleted.

## Unresolved

- Pre-bind delay: unreachable by design. The `9afcfb8263` reproduction
  rerun on the patched tree stays red the same way (no prompt, headless,
  watch-only and plain stop lose; interactive prompt, first-publication
  write and held stop as before).
- Early write before the first publication: not closed; the first
  observation is a measured proxy, not a contract.
- `squeal stop` during any first registration of the same worktree exits
  1 without recording the stop (above); a separate row.
- The 2 s attempt per intent is not tuned for an overloaded host.
- Half-open (kill between Open and Register) was not reproduced.
- Codex, Antigravity and stable were not rerun.
