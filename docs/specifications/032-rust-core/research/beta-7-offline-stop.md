# 032-475: stop after permanent SSH loss

**Recommendation: fix the replay of a prior runner exit at remote lane shutdown.**
Do not turn an outage into a successful test, or a failed shutdown into a
successful stop. The focused case breaks [032 D15](../spec.md#d15-which-differences-matter-2026-12-13)
on both exit status and the worktree stop mark. It explains a possible cause
of the installed failure, not its exact origin.

| Question | Finding | Evidence |
| --- | --- | --- |
| Did A refuse to stop? | No. It retired with an owner error. The command failed. | read in official docs: installed R4 `4cee595766` |
| Was work lost, a root reused unsafely or release broken? | None demonstrated. Stored edits do not prove later execution. | inferred: R4 and both staged sources |
| Must an offline guest make stop fail? | No. It matters which runner still holds a session when shutdown starts. | verified by experiment: `23e138a1d6` vs stable `ace84ed8f3` |
| What should candidate 5 distinguish? | Prior exit on that channel, new close error, owner fence, stop mark and provider release are separate observations. | inferred: `23e138a1d6` |

## What the installed replies prove

**Read in official docs, 433.** [R3](beta-7-package-r3.md#permanent-outage-and-teardown)
(`529546820a`) saw exit 1 and a g1 release call, not its exit status.
In R4 (`4cee595766`, Node 26), A was bound to g1 and B still acquiring when all
guests went down. A ended at revision 1 unlisted, ten unknown without keys,
SSH refused, nothing queued or running. Both source waits returned 3.
Before stop both registrations were active and both failure counts zero.

A's Unregister returned `failed:true, cleanupFailed:false`. Stop exited 1,
`daemon cleanup failed`. A no longer served. B kept the same registration
and service, now with one owner failure and zero cleanup failures. B stopped
with exit 0. Service exit was observed by pidfd. No store holder, daemon or
test process remained. Both provider releases exited 0: g2 after the failed
connection, g1 at A's exit. Counted leases went 2 → 1 → 0. A leftover g2
`awake` record with lease metadata was not a live allocation. Both edits and
hashes remained, with zero results. Provider markers are not stop marks.

**Read in source code, `4cee595766` and `23e138a1d6`.** `git show` at both
commits and `git diff --name-only` found no differences in the paths below.
Paths are relative to `rust/crates/squeal-<crate>/src/`.

- **daemon:** `registration/drive.rs:73-163` breaks on stop and stops the
  checkpoint. `registration/mod.rs:268-300` collects drive errors and calls
  `journal/mod.rs:293-302`: drop the pending ticket, attempt handover,
  shutdown and Main fence even if handover failed. Startup, drive, panic,
  handover, shutdown or a failed first fence followed by a successful
  independent fence can yield `failed`. Live claim clearing where applicable,
  Code and Lint fences and root lock release precede `Exit`. Only scratch
  cleanup sets `cleanupFailed`.
- **daemon:** `service/registry.rs:341-382` requires retirement and the book
  fence before removing A. Unproven retirement or fence gives `Unavailable`
  and retains a draining or quarantined root, not this reply. A fenced
  failure permits a successor from a fresh snapshot, not cached state
  (`registration/NOTES.md:167-183`). `journal/owed.rs:75-119` and engine
  `assembly/owed.rs:189-235` hand over specific unresolved claims, queued
  and inherited work. That is not proof of replay of an unlisted edit.
- **cli:** `lifecycle/native.rs:570-589` maps either bit to the same error
  before `lifecycle/stop.rs:16-23,57-68` calls `marks::leave`. Thus no new
  mark on this error path. This is existing failed-command behavior, not
  confirmation that hooks will keep the root stopped. R4 did not measure
  that mark or a subsequent hook. [011 C9](../../011-core/spec.md#c9-daemon-lifecycle)
  distinguishes no daemon serving from the stop's protection against restart.

**Read in source code, stable `ace84ed8f3` (0.1.812).** Remote lane close
uses `Promise.allSettled` (`src/core/runner-host/remote/lane.ts:1684-1699`);
shutdown steps log errors (`src/core/daemon/daemon.ts:1795-1801`).
`src/cli/stop.ts:83-123` attempts the mark after socket closure, before later
lock or child checks can fail, not on refusal or a still-serving socket.
Exit 1 alone therefore does not identify a mark state across implementations.

## Control: change which channel reaches shutdown

**Verified by experiment, `23e138a1d6` (0.2.0-beta.7) and `ace84ed8f3`.**
Disposable Linux x64 Boat. Built in `rust/` with
`CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p squeal-cli --bin squeal`
(exit 0). Compared the unmodified binary with stable's bundled
`plugins/claude-code/dist/cli/squeal.mjs`. Fresh HOME, XDG, temp and Git
fixture per run. Eager command pool, remote planning and keys, `not-run`,
lookup-only. Local `ssh` substitute ran a deterministic peer based on engine
`tests/assembly/remote/peer.cjs`, one file per runner. No real SSH or pool.

Start, require each peer to list, `status --full` awake with unknown files
and neither mark. Stable alone needed `status --wait 550 n.test.mjs` to
trigger listing. Signal selected peers to exit 255, wait 350 ms, edit the
node:test file where indicated, sample status after 1.7 s, stop once. No
hook. Mixed edit left both files unknown. Stable still said awake, native
reported Vitest unreachable. Same external loss, not identical scheduling.

| Case | Native stop / new mark | Stable stop / new mark |
| --- | --- | --- |
| Vitest and node:test gone, edit, Node 22.19.0 and 26.13.0 | 1 / no | 0 / yes |
| Only Vitest gone in mixed inventory, edit, Node 26.13.0 | 0 / yes | not run |
| node:test alone gone, edit, Node 26.13.0 | 0 / yes | not run |
| node:test alone gone, no edit, Node 26.13.0 | 1 / no | not run |
| Live node:test rejects Close or exits 255 only on Close, Node 26.13.0 | 1 / no in each | not run |
| Healthy peer, provider release script exits 7, Node 26.13.0 | 0 / yes | not run |

**Verified by experiment, separate diagnostic build of `23e138a1d6`.**
Logging the mixed failure on both Nodes showed no retained Vitest session,
close OK. node:test still had a session with `Lost` (exited 255,
`timed_out:false`) **before** close. Close, worker drain and journal retire
returned that loss. Cancel and release returned OK, drive did not error.
Unregister returned `failed:true, cleanupFailed:false`. With only Vitest
lost, node:test answered Close. With one runner the edit removed the dead
session; without the edit shutdown found it. Both genuine close failures
started with no prior loss. On provider exit 7 the engine still saw release
OK. A release invocation or CLI success cannot prove provider success.

**Read in source code, both staged commits.** Remote `lane/planning.rs:231-263`
and `lane/lifecycle.rs:235-272` take the failed session down, discard its
close error and report not planned. Engine `assembly/scan.rs:76-122` stops
at that part. With no flight or restart, `assembly/drive.rs:277-287` retries
without retiring the hosts. A later runner need not see another request.
One unreachable lane outranks ready in remote `summary.rs:71-103`.

On shutdown, engine `assembly/host/routed.rs:141-156` calls remote
`daemon_lane/runner.rs:76-80,249-254` and `lane/sleep.rs:17-39`. Channel send
returns the stored loss instead of sending Close. The error propagates
through the worker join (`assembly/host/worker.rs:134-145`). Engine
`assembly/host/worker/retirement.rs:85-148` still attempts release after
drain failure. Remote `daemon_lane/pool.rs:207-218` and
`machine_share/exit.rs:108-122,147-175` log certain cleanup errors, including
the provider failure here. Neither SSH refusal nor provider availability
alone sets the owner bit.

## Decision and counterexample for candidate 5

**Inferred, `23e138a1d6`, challenging the distinction in `157d56d66d`.**
Limit the exception to lane teardown replaying a proven earlier exit of
that same local SSH child, with positive bounded pump completion. Preserve
actual teardown, direct host and shared-client results, cancellation, local
errors, joins, deadlines, release and fences. No CLI override or fake reply.

- **Too late:** an exit 255 first triggered by Close looks like the earlier
  loss afterwards. Keep it and a rejected Close fatal. Do not reinterpret
  an earlier failed close cached by `lane/mod.rs:281-292`.
- **Too weak:** `RemoteHost::lost()` exposes an error, not typed exit proof.
  In remote `connect/`, `session.rs:229-243` exposes the first loss.
  `pump.rs:56-67,161-167,190-206` and `exit.rs:36-75` distinguish
  `try_wait` status internally but can publish `Lost` for EOF
  after 200 ms without status, protocol failure or a terminal reply. Do not
  parse text or infer guest death. Pump completion alone is insufficient:
  `ssh/process.rs:58-78` can leave a waiter to reap the child.
- **Even identical errors can hide a new timeout:** after observing exit,
  the pump publishes loss then stalls before sending completion, for example
  in the loss logger. Close cannot send and its bounded wait expires.
  `connect/channel.rs:113-132,156-161,170-179,228-249` records the timeout
  through a first-error `OnceLock`, then returns the **old** non-timeout
  loss. Require independent evidence of completion, not equal errors. A
  disconnected completion channel is not success. This is a source
  counterexample, not an observed timeout.

**Open for 433 (inferred, candidate 5).** Keep A bound, B acquiring, all guests down through edits,
waits, session end and one stop each, A then B. No hook or retry during
teardown. Record each registration and service identity, reply vs refusal,
both flags and counters, both roots' `locks/<id>.sqlite.stopped` and legacy
`daemon-stopped:<id>` before and after each stop. Separate per-runner prior
exit, last request, Close and drain from drive and retire errors where
observable. Check provider reason and exit, live lease counts, locks and
processes independently. Compare stored edits, pending work and results.
R4's exact failure site remains unknown. If needed, test an unchanged hook
after failure on a fresh fixture, not between stops. Verify actual replay
after restoration separately from persistence.

## Source pins and repeat control

- [R4 source](https://github.com/hearsay-tools/squeal/tree/4cee5957666c2bfbbbd032e31bc1d684412871ca),
  [candidate 5 source](https://github.com/hearsay-tools/squeal/tree/23e138a1d6adb8c8230b74ee718db4d9aeedc4d6),
  [stable source](https://github.com/hearsay-tools/squeal/tree/ace84ed8f3eb094a23aca0bf28fb20aa36366dfe).
  Installed evidence: `git show 01c63eb8d6:docs/specifications/032-rust-core/research/beta-7-package-r4.md`,
  “Permanent outage and the stop error”.
- Sanitized scratch fixture `offline-stop-475.tar.gz` supplied separately,
  SHA-256 `a8c10a3549481bfdc352b6cecdc9190aaee175edf9ad7ae339df855098342253`.
  See `probes/README.md`. Run `python3 probes/probe.py rust mix-edit 26.13.0`;
  substitute `ts` for stable, `trace` for diagnostics and `22.19.0` for the
  floor. Read the stop line, not the probe's own exit. No installed rerun.
