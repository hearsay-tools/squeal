# 032-473. Busy during serial stop

**Hold publication. Fix admission of ordinary Unregister in the daemon, not the benchmark.**
A supervisor removing a departed consumer can refuse an unrelated root's only stop.
The failure is reproducible on both commits. The original run did not record the refused frame.

Versions throughout: Rust 0.2.0-beta.7, **R3** `529546820ab91b362ce43aed4ea965ea0bfafab0`
(failing build), **staged** `23e138a1d6adb8c8230b74ee718db4d9aeedc4d6`.
Source references are at R3. The cited stop, socket, registry, expiry, departure and
benchmark paths are unchanged on staged. Hook waiter changes leave the call to
`harness_process()` intact. `CLI/` and `D/` below mean
`rust/crates/squeal-cli/src/` and `rust/crates/squeal-daemon/src/`.

| Question | Finding | Evidence |
| --- | --- | --- |
| Which stop failed? | The second standalone CLI, not a session hook. The cell never closed. | verified by experiment, saved R3 |
| Can the line identify an RPC? | Stats or Unregister, not Shutdown. It does not report failed retirement. | read in source code, both |
| Can a quiet sibling cause this? | Yes. A pinned Unregister got Busy during consumer expiry without writer contention. | verified by experiment, both |
| Did that happen in R3? | Best fit, not proven. The surviving process is consistent with a still-active root. | inferred, R3 |
| Who owns the correction? | Daemon registry admission before mutation. Preserve exclusion, deadlines and nonblocking sweep. | inferred, both |

## What the failed run recorded

**Verified by experiment, saved R3.** Default Linux x64 release, Node 26.13.0,
Rust `wt-3`, repetition 1. Sources: run metadata and logs, three session logs,
`cell.json` and `samples.json` (SHA-256 prefixes `31602a1303fe49e1` and
`47f38f0d3f5f68e5`). Each session completed 24 steps, Stop and end. Hook exits
were 0 (148/183/164 ms), as were the session processes. The store still had three
consumers at 0, 120 and 420 seconds. From the last boundary (+420.123 s) to
`preStop`, server and registration identities and writer submission and commit
counts did not change. Three active roots, each ready and quiet at revision 19,
500 files each. No pending or running work, host PIDs, intents, owner or cleanup
failures. Writers idle, zero `busyAttempts` or write failures.

`shutdown` in root order: **359.158 / 74.319 / 265.122 ms, exits 0 / 1 / 0**.
None killed. The middle stdout was empty, stderr `squeal: daemon refused request: Busy`.
Both others reported stopped. The final process samples show one foreground at a
time, then the daemon alone. Separately, the run worker reported the same daemon
PID and start ticks 52.7 s later. There is no post-call inventory, mark check,
durable process identity or RPC trace. Sampling cannot exclude short-lived callers.

**Read in source code, both.** `bench/session.mjs:69-87,455-466` runs the native
Stop hook, not SessionEnd. `bench/paired-sessions.mjs:197-231` keeps the Node parents
alive through idle, then releases and joins them **before** `preStop`.
`bench/bridge.mjs:39-60,93-99` checks pinned Stats and awaits each Rust stop in
sequence. `bench/paired-cell.mjs:32-65,153-165` throws `stop failure` after all
three, before writer checks, exit wait, closed-store verification or offline impact.
No closure or integrity verdict follows from this cell.

## Where Busy can come from

**Read in source code, both.** `CLI/lifecycle/stop.rs:16-28,57-78,85-139` and
`CLI/lifecycle/native.rs:52-80,472-645`:

- The native lock-holder probe treats refused Stats as a miss. In ordinary stop
  (`all=false`, 60 s native budget), ping reads the greeting. A refused Ready
  inventory **Stats (7)** can print the exact line before a mutation.
- Active means send one **Unregister (6)** bound to server, root and registration.
  Busy **or NotRegistered** triggers another Stats, not another mutation. That read
  can itself return Busy. An active row synthesizes the bare Busy line even if its
  registration changed. Starting adds a suffix, retiring is observed, absence resolves.
  This error exits before the stop mark. After success, observation ignores failed
  Stats reads. An uncertain send is never replayed.
- **Shutdown (8)** is the all-roots branch only. The daemon stops atomically on
  removal of the last live-clone slot. Incomplete retirement retains a draining
  or quarantined handle and returns Unavailable. Reported `failed` or `cleanupFailed`
  yields a cleanup error. Neither explains this line.

`D/socket/desk.rs:159-174` can refuse before dispatch if a lane is full (four
Stats/Files, eight default including Unregister, one separate Shutdown).
`D/socket/message.rs:78-80` and `D/socket/message/response.rs:10-27` define tags and
`false,0` = Busy. Admitted Stats returns inventory (`D/service/mod.rs:154-156,236-242`).
`D/service/registry.rs:124-168,226-246,341-382` refuses Unregister if clone-wide
`changing` is set **before** checking the target, stopping it or marking it retiring.
Otherwise a transitioning target can be Busy, absence NotRegistered and a mismatched
active pin Conflict. A completed sibling Unregister does not leave `changing` set.

**Inferred, R3.** A genuine lifecycle change or lane saturation is possible, but
there is no positive evidence of competing requests. If the third stop observed the
same Ready owner throughout, its success after retirement required target absence
and another visible root (`native.rs:618-625`). History slots are hidden. The middle
root surviving fits this and the later PID. Process presence alone proves neither
which root remained nor a hung exit. Lock release or owner replacement are distinct
success paths. Healthy quiet registrations have a 600 s inactivity threshold
(`D/service/registry.rs:25`, `D/service/supervise.rs:25-40`).

## Why releasing the parents matters

**Read in source code, both.** A native hook can record its Node parent's identity
(`CLI/hook/mod.rs:67`, `D/harness_process.rs:5-45`). A gone process qualifies
independently of ten-minute free-lock or twelve-hour idle expiry. The supervisor
checks roughly every 3 s with a 5 s pass budget (`D/service/mod.rs:43-45,428-444`,
`D/service/hooks/expiry.rs:12-80`). Thus fresh work can begin *after* quiet Stats.

`D/service/hooks/fence.rs:21-24,66-99,176-186` reserves the entire clone for one eligible
consumer. `D/lifecycle/departure.rs:205-239` rechecks the pin, revokes and drains,
then commits removal in main. The reservation spans subsequent code and lint
cleanup (`D/lifecycle/sides.rs:125-145`) until fence release. Seeing zero consumers
is not seeing the end of that reservation. This exclusion protects accepted writes
across roots (`D/service/NOTES.md:236-250`). It is not a SQLite Busy translation.

## Focused controls

**Verified by experiment, both.** Disposable Linux x64 Boat. Exact archives, Rust
1.100.1, `CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -j4 -p squeal-cli --bin squeal`.
Each used its matching `plugins/claude-code/dist/cli/squeal.mjs` as runner host.
For each commit and Node 22.19.0 / 26.13.0, use fresh HOME, XDG dirs, temp and clone
per attempt. Start three linked roots with one trivial node:test. Pin all three via
Stats. A Node parent on wt2 alone runs Claude Code SessionStart and Stop (both 0).
Verify one consumer and the recorded parent. Stop wt0, then let that parent exit.
This moves release later than R3 to isolate the middle call. No benchmark load,
420 s idle or release optimization. One mutation at most per root per fixture.

| Middle call, then CLI stop wt2 | Result across the four commit/Node pairs |
| --- | --- |
| CLI 150 ms after consumer disappearance, no hold | All 0/0/0. Three marks, socket gone, lifetime lock free. |
| CLI during expiry, widened window | Captured 0/1/0 and exact stderr on each pair. Middle ms in Node order: R3 100/73, staged 77/106. |
| One direct, preassembled wt1 Unregister immediately on wt2 consumer disappearance, **no hold** | 4/4 refused `false,0` by the pinned Ready server. All three writers had zero busy attempts, failures and ambiguous writes. No cleanup failures. Only the original active wt1 remained after stop wt2. |

For the widened window only, take `BEGIN IMMEDIATE` on fixture `code.sqlite`
before parent exit, roll back 46 ms after observing main consumer deletion, launch
wt1 near socket age 2.996 s. `strace -ttt -xx -e trace=sendto,recvfrom` showed
**7 OK (holder), 7 OK, 6 Busy, 7 OK**. Same server and original active wt1/wt2
after refusal. Only wt1 after wt2 stopped, marks only for wt0/wt2, lifetime lock
held. Code writer recorded contention but no failure or ambiguous write. No cleanup
failures in those captures. Timing is not a barrier: calls before or after the window
also gave 0/0/0. Two exploratory longer holds gave 0/0/0 **with** a cleanup failure
each, not clean controls. No frequency estimate. The direct control separates the
refused mutation from a refused read and removes the artificial writer conflict.
Neither control establishes the historical frame.

## Ownership and regression check

**Inferred, both.** Distinguish supervisor expiry from all other reservations under
the registry lock. Let only an exact active ordinary Unregister await expiry *before*
mutation, outside that lock, within its original deadline. Inspect without touching
activity (`Registry::active` touches it). On wake recheck acceptance, time, change
kind, literal root and original registration under lock before stopping. Never adopt
a successor. Preserve fail-fast competing changes, shutdown, failure and reservation
release on every exit. Do not retry Busy in the CLI or relax the lifecycle fence.

**Read in source code, both.** Dead-checkout sweep sends the same `[root, registration]` with
no caller flag (`D/socket/message.rs:213-214,385`). It holds `checkouts.lock` through
`retire_nonblocking` (`CLI/status_at/checkout/places.rs:119-137`,
`CLI/status_at/checkout/sweep.rs:31`,
`CLI/lifecycle/stop/checkout.rs:141-159`, `CLI/lifecycle/native.rs:203-281`). A wait
for every active target would stall place admission under that lock. Keep immediate
refusal for managed checkout trees, e.g. conservatively exclude the validated
`<common>/squeal/checkouts/` namespace. Do not infer the caller from time remaining
or probe markers under the registry lock. See `reviews/wave-11a-4-r4.md:69`.

**Inferred, both.** Pin a deterministic regression with a barrier after main expiry commits and before
side cleanup finishes. Observe wt1's one pinned request enter while wt2 is fenced,
then release. Require 0/0/0, three marks, unchanged wt2 until its own stop, no
cleanup failures, socket gone and lifetime lock free. Separately hold expiry and
prove managed sweep returns promptly. Cover non-expiry changes, wrong or replaced
pins, deadline and shutdown while waiting, and no replay after lost replies.
The proposed fix is untested. Keep the failed cell incomplete, with no retry or waiver.
