# Clone startup (032-66)

## 69: two entry points

* Client: `Scratch::open` first. `Launch::new(&std::env::current_exe()?)`,
  set `args` to the literal **dedicated inherited-server** subcommand and
  canonical scratch root (as `OsString`s). Set `runtime_dir` and `bus_address`
  from the client's `var_os("XDG_RUNTIME_DIR")` and
  `var_os("DBUS_SESSION_BUS_ADDRESS")` for Linux scope discovery. No shell,
  relative executable or worktree environment. Child cwd is `/`. Do not send
  credentials or registration data in argv. Send the environment to the
  registration endpoint after startup.
* `ensure(&scratch, &launch, deadline, probe)?` takes a `FnMut(&Scratch,
  Instant) -> io::Result<launch::Ping>`. Pass `socket::ping` directly. `launch::Ping` and
  `Lifecycle` re-export the socket types. Preserve errors. Only `NotFound` and
  `ConnectionRefused` for the socket itself mean absent. The probe must obey
  the passed absolute deadline. An invalid mode (including death between bind
  and chmod), invalid identity, timeout or ambiguous error is **not absence**.
  Return unavailable. Retry with a fresh validated open if transient. Do not
  repair an unsafe scratch path, unlink it or force another launch.
  A connection closed unanswered (reset or EOF) is neither: `ensure` asks
  again until its deadline and launches only on a later real absence.
* `Ready.incarnation` identifies the observed server. A new endpoint can
  replace it after the ping. Fence later requests by incarnation. `launched`
  is `None` for a join, otherwise the launch method this caller used, **not**
  proof of the current cgroup of a replacement. `Ready` is service readiness,
  not engine readiness, a registration acknowledgement or a test verdict.
* Inherited server: `Scratch::open`, then `ServerGuard::inherit(&scratch)?`
  before stdin use, threads or child processes. Do not reopen for ownership
  or fall back to `acquire` on error. For an explicitly foreground invocation
  only, `ServerGuard::acquire(&scratch)?` takes the lifetime lock nonblocking.
  Bind 65 with `guard.lifetime_file()`. Keep the guard through **both** socket
  cleanup and writer close. Never unlock it explicitly. Use `server.incarnation()` from Starting through
  Ready to Stopping. The guard id used by the standalone launch tests is
  not the endpoint identity: one guard can outlive a binding. Bind privately and set mode 0600 before advertising.
  The test server starts with socket-safe umask 0177 in a dedicated child,
  not a process-wide change by launch. That mask also strips directory
  search bits, so don't use it for directory creation or pass it to hosts.

## Claims and failure bounds

No record, PID or stale address grants a claim. Use 58's permanent files,
revalidate on every open, no create, truncate, follow or unlink. Trust the
private filesystem as in `../scratch/NOTES.md`. No step-down or stop here.
Starting and Stopping are observations to wait through, never commands to
act against the next endpoint. A caller seeing absence tries the exclusive
launch lock, probes again for registration, then tries the lifetime lock.
Both must succeed. Busy callers keep probing without a child. Launch claim
lasts through the handshake. The locked lifetime file becomes the child's
private stdin across fork/exec. The server duplicates it CLOEXEC, replaces
stdin with `/dev/null` and verifies inode and exclusive flock on that same
open file description. No unlock/relock gap. The launcher drops its copy on
spawn, not on server exit. Neither launch lock nor caller stdio crosses exec.
If the launcher dies before adoption, the child still holds the lock. A
stalled child can therefore keep the clone unavailable, not double-started.

One absolute deadline (caller, capped at 30 s), 10 ms poll, excluding hung
local filesystem operations. On Linux a separate harmless `/usr/bin/true`
under `/usr/bin/systemd-run --user --scope --collect -q --` tests availability.
The scope has `OOMPolicy=continue`: by default systemd stops the daemon when
the kernel ends one test beside it (032-891). An old systemd (249) refuses that
word and stops nothing, so a second check goes without it.
A failed scope check or absent/inaccessible tool selects `Mode::Setsid`.
A timed-out check returns an error. On success use a **new** transient scope
for the actual daemon. Scope launch failures after preflight never retry:
even exit 1 can be the daemon's own. Both routes use `setsid`; macOS uses
only that route. `Setsid` alone does not leave the caller's cgroup.
One reaper thread per direct child, established before spawn, waits for exit
without holding up the client. A timeout does not signal a possibly serving
process. A child or a stalled scope check can outlive the wait. If the
launcher exits first, its children are reparented by the OS.

## A daemon that hangs (032-902)

`ensure_live_or_hung` is for a call that can print a line. The connection of
the last ping waits for the greeting as before. At `look`, 150 ms before the
call's end, it asks once about the process that listens (`SO_PEERCRED`). If
that process surely hangs, the error is `Hung`. Else the same connection waits
on to the deadline, so no call gets longer and a late greeting still counts.

A wait of 1.65 s proves nothing: a loaded host or a slow disk can take longer.
So `launch/hung.rs` reads what the process does:

- State `T`: it is stopped. Told with the first call.
- Else it hangs if no thread used the CPU between two ungreeted calls that are
  at least 10 s apart, and none runs, waits for a CPU or waits for a disk now.
- Any work, another pid or another start time begins a new measurement.

The first look is kept in `.unheard` beside the socket, one per clone. Nothing
is written while the daemon greets, and nothing removes the note then: a
greeting uses the CPU, so the note no longer fits. That also holds for calls
hours apart and for many sessions. Time asleep does not count.

Not told: a daemon that greets while its engine is stuck, one that uses the CPU
and never greets, and any daemon on macOS, which has neither procfs nor
`SO_PEERCRED`. All read as "slow", which is silent as before.

## A start beside a stop (032-542)

`squeal start` can find a Ready owner that is already leaving. The order at
the daemon decides, not the order in which the commands were typed:

- The owner was there before this start and left before it served it: the
  stop came first. The start observes again within its own deadline and may
  launch. Reset, EOF, broken pipe, a missing socket, `Unavailable` and another
  incarnation all count as leaving.
- The start launched that owner, or its registration there was confirmed: the
  stop came later and wins. The start fails and launches nothing.
- A registration without an answer has an unknown outcome. Only a new
  inventory follows it, from whichever owner answers then.

So a stop typed a moment after a start can lose, if it reaches the old owner
before the start is served. That is the rule, not a fault. Stable decides at
its first ping: Stopping means the start wins, serving means it is done.

### The stop mark after an overlap

The mark must agree with who won at the daemon. Nothing compares clocks. Both
sides compare the daemon's own registration id, under the lock of the mark
file (`<id>.sqlite.stopped.lock`):

- Start, once served, asks which registration is active. Its own: it clears
  the mark and records the id in that lock's database (`served`). Another or
  none: a later stop ended its registration, so the mark stays.
- Stop writes only after its target is gone. An active registration is then a
  later one. A plain mark is not written. `--until-start` is not written when
  the id is the recorded one. Otherwise it is written: a start that is not yet
  recorded clears it, and a hook's daemon never voids it, as in stable.
- The registration itself is not under the lock. That is harmless. One that
  comes after the stop's look belongs to a start that still has to take the
  lock, and a stop unregisters before it takes the lock.
- A hook records and clears nothing. If its registration becomes active only
  after the stop's look, a plain mark stays beside a serving daemon until the
  next edit clears it.

A stop that finds the root served by a later daemon, here or while it waits
for the root lock, says so and exits 1. It never waits for a successor's lock.

## Evidence and limits

From `rust/`: `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon
--features daemon-allocator --test daemon_service -- launch::`.
Only on Linux with a working user bus, append `--include-ignored --test-threads=8 --nocapture` to include
the scope probe. `launch::process::server` and `launch::race::client` are
child entry fixtures. The live proofs check sessions,
Linux cgroups and reaping, literal arguments, crash/restart with four clients
still alive, loss before adoption (isolated Linux subreaper), and a late
ready server after timeout. No existing service is signalled. The test
socket is a stand-in, not 65's wire. No local macOS proof. 032-57's shared
`test/contracts/start-handoff/cases.json` was absent at `09f6ea8657`.
`tests/launch/mod.rs` covers those interleavings against the probe seam. No
TypeScript handoff-record dependency. 69 joins the server, 70 exercises the
integrated binary. Launcher comparisons wait for Wave 10.

### Repair 2: observing release (2026-12-13)

Rust 49113992824 reported `WouldBlock` at `tests/launch/process.rs:177`
on macOS and Ubuntu ARM. A sibling test can fork while `ensure` holds the
claim. Its child shares the locked open file description until exec, even
with CLOEXEC. Closing the launcher's copy cannot release that other copy.

Controlled Linux x64 probe on `1893b83448` (same Rust tree as `cca4bcd06c`):
run the command above with `-- --exact
process::real_setsid_launch_has_one_claim_until_ready_and_no_lock_leak
--nocapture`. Temporary instrumentation, not shipped: at Starting, before
writing `registered`, have another test thread spawn `/bin/cat` with piped
stdin. In `pre_exec`, send its PID and block on a socket pair. After `ensure`
returns, sample `/proc/<pid>/fd` and try the claim once. Release the barrier,
wait for `spawn` to return, check again with cat still alive, then close
stdin and reap. The same server incarnation answered after exec.

| At Ready | Claim fd in launcher / server / paused sibling | Immediate lock | After exec |
| --- | --- | --- | --- |
| Shared test process | no / no / yes | `WouldBlock` | `Ok(())` |
| Isolated test, same fork in outer libtest process | no / no / no | `Ok(())` | `Ok(())` |

This reproduces the failure mechanism, not the exact CI schedule. The
`squeal-dev ensure` process has one request. Its own scope check completes
before server launch, and the server has execed before it can reply. No
unrelated fork there. A future caller forking concurrently could see the
same transient contention. Do not explicitly unlock the shared lifetime fd.

Run lock-release cases in separate `--exact` children, still in parallel.
This covers guard replacement, repeated temporary locks, restart and final
cleanup as well as the live claim. The child marks entry because an empty
libtest selection also exits zero. No lock retry: require `WouldBlock` even
inside the Ready probe, immediate claim acquisition on return, lifetime
exclusion and a fresh Ready reply from the same server before cleanup.
Linux x64 with the allocator feature and eight threads: 12 passed, 1 ignored;
with the user scope enabled: 13 passed. No macOS or ARM run locally.

## Private terminal witness (032-142)

`ServerGuard::acquire`, `ServerGuard::inherit` and `ensure` (before even
launch preflight) invalidate the clone's suspended receipt under lifetime.
Both feature sets participate. Only a **successful** grant of authority
counts. A busy probe is not a grant. Never bypass these entry points with a
raw file, even for an offline writer. The socket owner reasserts the guard's
existing lock, not a new lifetime. Never fork in the private event process.

The allocator-enabled [private book](../receipts/NOTES.md) creates
`squeal-<clone>.suspended` exclusively beside the validated socket after
writer shutdown. Signature, owner, 0600 mode, regular file and one link
identify a disposable witness. Its contents contain no session data or
secret and are **not** a capability. Only the original process retains the
open inode. Removing the name invalidates the offer even if another holder
immediately creates an identical file: the retained inode cannot be reused.
Resume takes lifetime once without waiting, compares and removes the exact
witness before opening writers. Cleanup on abandonment tries the same removal
without granting authority. Neither case may unlink a successor's witness.
A crash leaves at most one witness per clone for the next holder to invalidate.
Death during creation can leave a partial file: like an unsafe socket, refuse
it, inspect the orphan and discard the fixture. Never repair on open.

Use a new disposable clone and the **same build** throughout. The scratch
identity must exclude builds predating invalidation before integration.
Version strings, matching receipt bytes and a free lock cannot establish
that an older binary did not intervene. Assumes the same trusted private
filesystem and no out-of-band mutations as [58](../scratch/NOTES.md), not
protection against same-uid tampering or lock users ignoring this protocol.

## Private entry order (032-212, 032-229)

`service::private::prepare` takes `with_private_entry` before lifetime and
keeps Fast's preflight together across its Git suspension. `Packet::admit_step`
takes it separately for each fresh admission. For a cancellable observer use
`packet.admit_step_checked(by, || watch.check().is_err(), drive)` and check
again at effects. Supply the original cutoff on each observer entry. Each
Call gets at most two seconds, not a new event budget. Both paths close or
suspend the owner before releasing entry. Never wrap dispatch again, or
hold entry over `ensure`, Fast's grace or clean HEAD probe, output or vote.

- One checked scratch directory per clone, advisory exclusive lock, no new
  files. Close on exec, return or death. Do not fork unrelated children.
  Neither the directory lock nor a timeout proves absence. Repeat all the
  existing lifetime, absence and identity checks. An actual launch can still
  revoke Fast during Git. Any lifetime grant can still invalidate a pending
  output vote (142). Do not wait for an orphan witness to disappear.
- `cancelled: FnMut() -> bool` must not block. Check before each attempt
  (at most 5 ms sleep) and again on acquisition. `limit` is the earlier of
  the caller's deadline and entry + 2 s, **including** contention. Honor it
  and cancellation inside the callback too. No preemption of a filesystem
  stall or a callback. Outer I/O error (including Interrupted or TimedOut):
  no operation ran. An inner error can be ambiguous. No replay or retarget.
- No priority or fairness. Slow can miss Fast's 500 ms record window. Keep
  Fast's original clock and inspect the actual record. With open required
  work and no matching record Fast still decides at the cutoff. See
  `tests/launch/entry.rs`, `tests/suspension/entry.rs` and the hooks crate's
  `tests/stop/fast.rs`. No proof of a joined observer or a paid vote.
