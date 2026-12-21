# Beta.7 early challenge (032-430)

## Scope and evidence

Source-only challenge at `582b02a7501745c42e7235f588c594bf3c76582c`, whose
product checkpoint is `662076ccf4359a1f669cfbc4c3c92521572618f3`. **No verdict.**
This file supplies cases for 424–429 before integration. It does not review
their future repairs or establish the cause of the operator's remote failure.

All shell calls exported `GIT_NO_REPLACE_OBJECTS=1`. At entry:

```text
$ git rev-parse HEAD
582b02a7501745c42e7235f588c594bf3c76582c
$ git status --short
[no output]
$ git diff --stat 662076ccf4 582b02a750 -- rust src plugins install.sh package.json
[no output]
```

Read `docs/process.md`, vision, styleguide, board, 032 spec/status,
`tasks/beta-7.md`, `tasks/beta-6.md`, `reviews/beta-6.md`, the installed
package evidence, and ADR 0006. Inspected the callers, lease/prune consumers,
owner loop, discovery timeout, switch guards and focused fixtures below.
The named discovery and lease-clock paths are unchanged between published
beta.6 (`6378196b52`) and the checkpoint. Installer differences include
later inventory checks; the checkpoint's release default still names beta.5.

**Runtime verification: unverified.** Section 430 and the assignment prohibit
installs, test runs, subprocess tests, workers, sandboxes, live state and
provider access. No install, lint, typecheck, build, Squeal command, CI query
or benchmark was run. Session Squeal reported no dependencies installed and
no tests run or inherited. The checks below are executable fixture recipes
for the owners, not claimed reproductions. Exact joined-candidate CI and the
paired `@hooks`/`@scheduler` benchmarks belong to 429's coordinator; neither
inputs nor results for a beta.7 join were supplied here. Beta.6's recorded
CI failures and publication exception are not beta.7 passing evidence.

## 425: a named wait can block the owner before listing can time out

**Proven by source: synchronous wait without the caller's deadline.
Unverified: whether this explains the reported outage.**

The concrete call chain is:

1. `squeal-cli/src/status_wait/live.rs:126` sends `Explicit::Wake` for a
   dormant remote. `run/live.rs:93` also sends it.
2. `squeal-daemon/src/registration/drive.rs:253` checks the call deadline
   once, before dispatch. At `:373` it invokes `e.wake_remote(false)` on
   the worktree owner thread.
3. `squeal-engine/src/assembly/remote/mod.rs:173–177` calls `remote.wake()`.
4. `squeal-remote/src/pool_router/mod.rs:155–175` treats an unbound walking
   `whenFull: wait` stack as dormant. `wake()` joins the walk through
   `Core::settled()` at `:117–119`. That condvar wait has no deadline.
5. The walk can be inside `pool_router/walk.rs:234`'s `first_connect()`.
   A connection or installation still waiting there prevents the owner
   from returning to its mailbox, publishing observations or polling the
   engine's discovery timeout. A client timeout does not cancel this wait.

This is a specific listing/publication stall mechanism even when the writer
and a sibling owner remain healthy. It need not be an infinite SSH call:
`connect/mod.rs` permits 120 s SSH, 300 s start and 1,800 s install windows,
all longer than a short named wait. The owner-side wait itself is unbounded.
Named promotion also calls `wake_remote(true)` in `assembly/groups.rs:7–13`.

**Smallest executable check.** Extend the owner fixture in
`squeal-daemon/tests/registration/remote.rs` and its disposable SSH script
in `remote_fixture.rs`. Gate the first replacement host handshake. Use the
stack shape in `squeal-remote/tests/remote/pool_router/routing.rs`, rather
than the helper's existing legacy single-target setting:

- Start an isolated clone with Vitest and node:test and an on-demand stack,
  `whenFull: wait`, `planning: remote`, `whenLost: not-run`. Let the pool
  walk acquire its slot and enter the connection barrier.
- Send `Explicit::Wake` with a short deadline. While holding the barrier,
  request `Handle::last`/a snapshot and submit a sibling writer operation.
  Assert the owner continues publishing and the caller receives a bounded
  incomplete answer. Release the barrier in cleanup even on assertion
  failure, so this check cannot strand its own teardown.
- Repeat with an initial SSH exit 255 followed by the gated healthy
  replacement. After release, require both runners' complete inventory,
  its writer acknowledgement, scheduling and results without another nudge.

The current call chain waits at the barrier instead of servicing the next
owner request. Keep this owner responsiveness assertion separate from the
client's exit 3: exit 3 alone cannot prove that the owner kept working.

**Discriminating listing checks.** The existing
`assembly/remote/routing/discovery.rs` has a stalled-closure test and a cold
install test. Extend it to gate each of `testFiles`, `environment`, one
`closure`, and inventory writer acknowledgement separately. The owner must
publish a current failure for an expired call, reject a late old reply and
accept the healthy replacement. `Discovery::try_take` at
`assembly/remote/discover.rs:180–209` already implements an owner-polled
timeout; `testFiles` gets at least the 300 s start window. A 60 s observation
alone does not demonstrate that this timeout failed. A log saying
`listed N test files` in `lane/planning.rs` precedes environment, closures
and inventory acknowledgement, so it is not proof of publication either.

**Bounded repair input.** Keep joining/waiting work off the owner loop, or
make the owner observe its progress with the existing deadline and pending
request state. Preserve the planning worker's cancellation and late-reply
fences. Do not repair this with local execution or another manual trigger.
The first failed transition of the reported workload still needs 425's
isolated OpenSSH trace.

## 426: fresh native ownership becomes absence in list and manual prune

**Proven by source: false-expiry decision and destructive consumers.**

`squeal-remote/src/lease/clock.rs:22–51` reads the legacy `worktrees` daemon
heartbeat and `locks/<worktree>.sqlite`. It never reads native registration
or the native lifetime lock. Native uses `daemon-lifetime.lock`
(`squeal-daemon/src/scratch/live.rs:35`), not that SQLite lock, and does not
publish the legacy daemon heartbeat. Thus a native registered root with no
fresh legacy row and no held legacy lock returns `Absent`.

For a same-scope lease, `lease_expired` at `lease/clock.rs:90–98` returns
true on `Absent` **before considering even a brand-new lease heartbeat**.
The consumers make this more than a display error:

| Consumer | Consequence of that answer |
| --- | --- |
| CLI list, `remote/list.rs:175–194` | Fresh native slots and shareable machines render `leaseHeld: false`; pool occupancy is understated. |
| Default `RoomContext`, `lease_wait.rs:35–45`; `lease/slot.rs:117` | Claims remove slots classified expired before counting capacity. |
| `lease/mod.rs:84–90`; `lease/edit.rs:23–43` | A claimant can select a supposedly unheld machine and overwrite its owner. |
| Manual prune, `prune.rs:100–107` | Uses the same default callback, not the native registration callback. |
| `registry/sweep.rs:207–215`, `registry/claim.rs:32–36`, `sweep.rs:270` | Drops the falsely expired slot, clears the machine lease and, for `keep: 0`, claims and releases the active shareable machine through the provider. |

The in-daemon rule is different again:
`registration/remote/startup.rs:31–43` returns `Alive` for IDs in **its own
clone's** pool and `Unknown` for everything else. Automatic startup prune at
`:74` supplies `Unknown` unconditionally. `Unknown` falls through to the
existing 600,000 ms TTL; it is not proof of departure.

**Smallest executable check.** Use real native registrations in the
disposable daemon fixture and an isolated v1 registry. Give an active native
root a same-scope slot and shareable fake machine, each with heartbeat `now`,
`keep: 0`, and no live legacy daemon. First assert native Stats contains the
registration. Then call the real CLI list path and manual prune with a fake
release counter. Require `leaseHeld: true`, one occupied slot, unchanged
ownership, and zero releases. This fails the legacy-only decision even
without waiting for a heartbeat period.

Use the same fixture for this decision matrix, with a pinned clock rather
than a ten-minute sleep:

| Owner evidence | Check |
| --- | --- |
| Active local root; active sibling | Fresh and older-than-TTL leases remain held when that exact native root is proven live. |
| Active root of another clone, same scope/registry | Observe its native registration independently. Another clone's roots-map miss is not absence. |
| Unknown/unreadable owner | Preserve existing TTL and failure handling; do not turn an observation error into `Absent` or permanent `Alive`. |
| Departed root, sibling still active | Clone lifetime alone must not keep the departed root forever. Preserve real expiry and reclaim. |
| Foreign scope or empty scope | Preserve the existing TTL rules and do not probe a foreign root as local. |
| Renewal between prune observation and mutation | A renewed slot/lease survives; an old observation cannot clear the new owner. |

Also start a pool walk with a claimed standalone slot but gate machine
acquisition beyond a pinned TTL. `pool_router/timer.rs:25–45` performs its
standalone heartbeat on the same worker as the walk; it cannot heartbeat
while that walk is blocked. A second clone must distinguish a live exact
owner from expired ownership before reusing its slot/tree. This cross-clone
case is **plausible pending the fixture run**, not proof of the reported loss.

**Bounded repair input.** One explicit native/legacy ownership observation
must feed list, slot and machine claims, renewal safety and both prune paths.
Keep the expiry policy unchanged. Do not fix only the JSON renderer, infer
all roots from a live clone lock, or persist a fabricated legacy heartbeat.

## 427: absent Git metadata can strand every host-wide switch

**Proven by source: missing-root discovery refusal.**

The updater's `update/active.rs:319–341` resolves every Stats root ID from
the main root plus current `.git/worktrees/*/gitdir` files. One registered
ID whose Git administration was pruned raises `cannot locate registered
worktree`. `update/mod.rs:120` discovers before `--check` can return at
`:155`. One such clone prevents the whole host's rollback report.

The installer independently requires live, bidirectionally linked Git roots
in `install.sh:874–909`; `:1155–1156` rejects a Stats ID outside that set.
Deleting just the root can therefore affect installer and updater
differently while stale Git administration remains. Exercise both root
removal and administration pruning, not just one of them.

**Executable check.** Extend the isolated native update/live fixture and the
installer's `validates the complete registration inventory before confirming
cutover` fixture. Register two linked roots, keep one sibling live, remove
the other root and its Git administration, and retain its native registration
and store identity. Invoke both rollback `--check` paths. Require safe
retirement or a recovery command naming the exact missing registration and
daemon. Checks and declines must leave stores, WAL and install files alone.
After the recovery, complete rollback and prove stable 0.1.812 operates on
the preserved results.

Negative controls: reuse the removed path as a root of a different clone;
replace the daemon between discovery and confirmation; retire/re-register
the same root under the same daemon. Do not accept a path hash alone as
proof of the former clone. The updater's `Active` structure at
`active.rs:38–46` records root paths and daemon incarnation but no individual
registration tokens. The installer does pin tokens at `install.sh:1174`.
Same-ID registration replacement is a **plausible parity/safety gap** to
check, not authorization to expand this row.

**Bounded repair input.** Preserve PID/incarnation checks, confirmation,
unknown-writer refusal and WAL flush. Resolve the missing registration from
checked clone-specific identity or give exact safe recovery. Skipping an
unknown ID or retiring the currently reused path is not a repair.

## 428: a cached writer can start after successful cutover

**Proven by source: the switch guards do not fence future cached starts.
Unverified: the exact cached-command reproduction in either direction.**

`update/stop.rs:28–63` re-discovers, drains and guards the listed clones;
`update/install.rs:268–278` holds those guards through the file switch only.
It cannot guard a previously idle clone it never discovered, and the guards
end when the switch returns.

A loaded old hook can retain the original CLI:
`src/harness/shared/ensure.ts:65–68` passes `deps.cli` to `ensureDaemonProcess`;
`src/core/daemon/ensure.ts:306–333` checks the legacy socket and spawns that
CLI. `src/core/daemon/open.ts:190–192` immediately accepts a free per-root
SQLite lock. Native startup holds separate native launch/lifetime locks
(`squeal-daemon/src/launch/mod.rs:59–68`). These locks do not exclude that
old writer after the temporary switch guards are gone.

**Executable check.** In disposable HOME, load the genuine stable hook code
and retain its CLI before installing. Gate execution immediately before its
spawn, finish the native switch, start the native root, then release the old
hook. Require safe refusal or one serving writer, checking actual lock and
store users rather than only the PATH version or renamed process count.
Repeat with a clone absent from the switch's initial inventory. Reverse the
switch with a cached native command using the retained immutable version
path, not just `current`, which rollback removes. A separate child paused
before taking its writer lock catches a start already launched at cutover.
Keep any such process tests with the authorized owner, not this review.

`tests/update/live/cached.rs` exercises cached **files reopened after the
switch** and changed-file refusals. It does not establish that loaded hook
code, an already launched child or an immutable old executable cannot start.

**Bounded repair input.** Propose the admission fence or safe refusal before
editing production files. It must cover hook-originated and delayed starts
in both directions and remain effective after the installer exits. Repeating
the final process scan, changing only `current`, or asking users to restart
sessions cannot prove ADR 0006 decision 6's “no coexistence” rule. Coordinate
any crossing with 427's discovery ownership and 424's fixture helpers.
Also check the pre-spawn hook path: `src/harness/shared/hook.ts:116–123`
opens its writable context before calling the hook body, and
`context.ts:116` documents the read-write open. A daemon-spawn refusal alone
does not prove an old loaded hook cannot write. Treat this as a **plausible
remaining race** until the cached-session check fences actual store writes.

## 424 and 429: evidence that can otherwise pass the wrong experiment

**Proven by source: the existing success fixtures do not choose their stamped
channel.** `tests/update/harness.rs:104–105`, `:180–181` and
`tests/update/live.rs:188–233` stage `env!("SQUEAL_VERSION")` but use plain
`update`. The interactive acceptance helper also uses plain `update`.
`update/release.rs:33–39,71–86` preserves the requested channel even for a
local release directory. Align the positive invocation with its actual
stamp and selected version. At this checkpoint `--prerelease` alone names
beta.5; the coordinator owns changing the final pin.

**Executable check for 424.** Run each real installed success path with both
a stable and the final prerelease stamp, including affirmative terminal
input, then rollback. Keep the mismatched-channel negative case and prove
it refuses before draining writers. Require the real packer and report the
executed case count: `has_packer()` can otherwise return before these live
assertions. Start/export through the archive's own matching runner host,
then deliberately select the old 0.1.812 host as a negative control. The
negative must refuse exact-version identity; never fake a successful
handshake by rewriting the reported version.

**Unverified acceptance matrix for 429.** The old installed canary used fresh
single-worktree Vitest workloads and healthy SSH; its separate node:test
export does not cover simultaneous two-runner recovery. It also read hooks
from installed declarations after the switch. Those successes can miss:

- lost `testFiles`, successful listing followed by lost environment/closure,
  stalled inventory acknowledgement, and a lost client reply after commit;
- a sibling or another clone reusing a slot/tree after the first connection
  failed, and delayed owner polling during the replacement;
- a cached command ignoring updated declarations after cutover.

Repeat 425's two runners and two simultaneous linked worktrees on the actual
staged stamp, comparing reused and fresh guests and the single-worktree
control. Record lease ID/owner, SSH exit, exact host identity, request IDs,
listing decode, inventory acknowledgement and dispatch separately across
at least two 60 s heartbeat periods. Break the empty-title reader test and
add an independent passing test. Require automatic listing, real test runs,
lint/complexity and hook delivery before manual triggers; source waits must
return 1 then 0 on repair, with no duplicate notification. Under permanent
outage require bounded explicit incomplete output. Run 426–428's controls
and stable recovery before treating this as installed-candidate evidence.

## D15 classification and handoff

False `leaseHeld`, understated pool counts, unsafe reclamation, blocked owner
progress, loss of a usable rollback remedy and concurrent versioned writers
change machine meaning, lifecycle or side effects. They are not prose
differences. Preserve the existing JSON, exit meanings, ownership scope,
expiry thresholds, keys, stores and exact-version host checks. Do not mask
timeouts or add a parity gap to make a run green. Stable-versus-native runtime
comparisons remain unverified here; shared TypeScript behavior is not a waiver
of correctness or ADR 0006.

Parent @1825 received early source cases through Squawk progress messages
before this file was committed: 426 false expiry, 425 owner blocking, 426
destructive prune, and 427/428 switch cases. No product, test, board, version,
installation or provider state was changed. The only repository deliverable
is this review file. Owners can implement the fixture recipes within their
assigned rows; the coordinator retains integration and release decisions.
