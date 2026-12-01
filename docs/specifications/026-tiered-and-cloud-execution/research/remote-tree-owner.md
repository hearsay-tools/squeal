# A remote host serves a tree only while the tree is its worktree's

Coordinator c600901c, 2026-12-01, at `6bf8783a77` (0.1.717). The defect and its evidence: `remote-mixed-tree-failures.md` (researcher 5a933e67) and its seven probes, which pass at this base (7 of 7, 2026-12-01, each asserting the faulty behaviour). The human, 2026-12-01 (task 8e9f68fe): "Yes, fix it now"; the shared machine stays on meanwhile. This file designs the first row. The lease's rows (a late heartbeat, a daemon that lost its lease, the proof's inputs under remote planning) get their own sections here once the first row has landed and each one's cost is measured.

## The problem in one paragraph

On a machine whose tree is one per repository (Agent37, a `command` machine that sleeps on idle, and an `ssh` pool with `maxLeases`, whose tree is one per slot: D22) the tree directory records its owner in `owner.json`, and a new owner's first `tree` request removes the last owner's leftovers (D16.4). Nothing reads `owner.json` afterwards. A host of the last owner that is still open writes its files into the new owner's tree and runs there, and the per-file blob proof keeps some of those results (findings F4, F5). The lease was meant to keep two worktrees apart, and it failed in two ways (F2, F3); the tree itself must refuse the second writer whatever the lease says.

## What the tree's owner record holds (`tree-owner.ts`)

`owner.json` holds the owner and a mark of the hand-over that made it the owner:

```ts
/** A host's hold of a tree: the owner its attach recorded, and that hand-over's mark. */
export interface TreeHold {
  readonly worktreeId: string;
  /** Random, written once per hand-over: no two hand-overs share one. */
  readonly mark: string;
}

/** What a hand-over did, and the hold the claimant has now. */
export interface HandOver {
  readonly switched: boolean;
  readonly deleted: number;
  readonly hold: TreeHold;
}

/** Whether `owner.json` beside `root` still holds exactly `hold`. Unreadable: false. */
export function holds(root: string, hold: TreeHold): boolean;
```

`handOver(root, owner, given, live)` keeps its signature and its sweep. Three things change inside it:

1. **The same owner attaching again** (a second lane's host, a reconnect) reads the record's mark and returns it as its hold, writing nothing, as today. A record of an older release names the owner without a mark: the attach then writes the record again with a new mark and removes nothing.
2. **Another owner's attach claims first, then sweeps.** Today the record is written after the sweep, so a host of the last owner would pass an owner check for as long as the sweep runs. The hand-over first writes a taking record, `{ "worktreeId": "", "taking": "<claimant>", "mark": "<new>" }`, then removes the other trees (`sole`), sweeps `root/`, empties `tmp/` and `runs/` as today, and last writes `{ "worktreeId": "<claimant>", "mark": "<the same>" }`. The taking record names no owner: every reader, of this release or an older one, sees another owner there. A host that died between the two writes therefore leaves a tree that the next attach, also the same claimant's, sweeps again; that is what today's order (sweep, then record) gave.
3. **A new tree** (no record) is written once, with a mark, and nothing is swept, as today.

4. **Attaches of one tree take turns** (review 0.1.721, blocker B1). The whole hand-over, from the read of the record to its last write, runs while the host holds the lock file `owner.lock` in the tree directory: the lock the install has used since review 0.1.617 B2, whose helpers moved unchanged to `tree-lock.ts`. Without the turn, two hosts of one worktree that attached at once (a new tree, or a record of an older release) each wrote a mark of its own and the one whose mark lost was refused, though no other worktree had attached. A holder that died is taken over as for the install. A write does not take this lock: "one write in flight" below stays as it is.

A mark and not the count of hand-overs the row's text names: the meaning is the same (no hand-over happened since this host attached), and a random mark also holds where a count does not. Two attaches that read the record at once would write the same count; a host of a release before this one writes a record without a count, so A, older B, A again would bring the count back to what the first A holds. Recorded as the coordinator's choice: it touches only our own files.

## Where the hold is read

A host's hold is what its `tree` request with an owner got from `handOver` (`TreeHost.tree`, the first request of every connect: `connect.ts:407`). A tree host that was never given an owner has no hold and checks nothing: no product path makes one (every connect names its owner), and the tests of other behaviour that call `tree(entries)` alone stay as they are.

Each read below is one synchronous read of `owner.json`. Nothing caches the answer: a hold once lost never comes back (marks are never reused), so a second read costs one small file and saves a state.

| Moment | Place | Then |
|---|---|---|
| M1. Before a write | `TreeHost.write`, before the first byte: this covers the `write` request and the files that ride on `invalidate` | throws `HostEnds`; nothing written, `files.json` not saved |
| M2. Before an install or a setup script | `TreeHost.install`, `TreeHost.setup`, before the lock is taken | throws `HostEnds` |
| M3. Before a run | `host.ts` `runOf`, first statement after `started()`, before `differing(expected)` and `runDir` | throws `HostEnds`; the adapter's `run` is never called |
| M4. After a run, before its reply | `host.ts` `runOf`, after `tree.logs(logDir)` and after `tree.blobs(proven)`, the proof's read, which is the run's last read of the tree | throws `HostEnds`; the reply carries no report, no proof, no coverage |

M4 is after the proof's read on purpose: a hold that is still there after the last read was there for the whole run, because a hold never comes back. Read before the proof, a hand-over during the proof's read would pass.

Reads that change nothing (`blobs`, `coreEnvironment`, the adapter's planning calls) are not refused: a compare on a tree that is no longer ours can at worst send files again, and that write is refused.

## How the daemon's side learns it: such a host is a lost host

Two shapes were weighed.

- **A reply field** (`RemoteRunReply.taken`, as `unadmitted` and `refused`), plus a typed error for writes. The lane would need a new branch at each place a write or a run can fail: `attempt`, `runInputs`, `invalidateThere`, the planning calls' `send`, the connect's `prepare`. Five places for one rule, and a reason of its own to carry to the report.
- **The host says it can answer no more, and the connection counts it lost.** Chosen. A lost host already has one meaning everywhere: every open request fails with `HostLost`, the proxy is gone (`runnerHostGone`), the lane goes down (`down(reason, false, host)`), keeps nothing of the run, tells the machine share (`lost`), and connects again, which claims a machine under the lease rules (`machine-share.ts` `reclaim`: "no longer this worktree's; reaching another"). No file under `remote/lane*.ts` changes.

The interface between the two ends:

```ts
// protocol.ts
/** A failed request: the error's message; `ends` when the host can answer no more after it. */
export interface HostError {
  readonly message: string;
  readonly ends?: true;
}
/** An error after which the host answers no request: the daemon counts the host lost. */
export class HostEnds extends Error {}
```

`errorOf` adds `ends: true` for a `HostEnds` and no key for any other value. `HostConnection`, on a reply whose error has `ends`, loses the host with the error's message (`timedOut` false) before the request settles: the channel is killed, the request and every other open one reject with that one `HostLost`, and `lost` is called once. A reply with a plain error rejects with a plain `Error` and leaves the connection as it is, as today. The kill ends the host's input, so the host stops its other runs and exits (`serveRunnerHost`'s input end): the old writer writes no more.

The message, one sentence, written in `tree-host.ts` and matched nowhere: `runner host: its tree was handed to another worktree since it attached (owner.json names <id, or "a hand-over in progress">)`. "Since it attached" and not "is another's now": after A, B, A again the record names A's own worktree, and the first A's host is still refused.

## What a user sees

Decided by the human's answer: such a run reads as not run where it could read pass or fail. The reason is the existing kind `remote-lost` of the closed set, with the host's sentence as its `why`:

```text
remote agent37 unreachable during the run of 12 files (runner host: its tree was handed to another worktree since it attached (owner.json names 41d393f4…)); not run here (whenLost "not-run"); waits retry once agent37 reconnects or run squeal retry
```

Under `whenLost: "local"` the files run here, as after any lost host. No new kind: for this worktree the remote was lost during the run, the three questions about the reason (`healsOnRecovery`, `healsOnLease`, `outageOf`) answer as for any loss, and nothing reads the `why`. Under `not-run` the lane connects once more at once (row 026-30) and runs the files on the machine it then holds.

## What stays outside this row

- **One write in flight.** A write that passed M1 just before another owner's taking record lands while that owner sweeps, or after. The new owner's own proof and its remote-only refusal (row 026-38) are what stand against it. Closing it needs a lock that a write and a hand-over both take. Not built here: measured need first.
- **The old owner's run in flight** ends by itself; until then its test processes share the tree with the new owner's first runs. Its result is dropped (M4). Stopping it early (a read at each sign of life) is a candidate for the next row.
- **Daemons of older releases** do not read the record. The check protects a tree only against hosts of this release or later, so the defect is closed on a machine once every daemon that uses it runs this release.
- **The lease** (findings F2, F3) and **the proof's inputs under remote planning** (F5, E3d): the rows that follow. With this row a daemon that lost its lease stops at its next write or run instead of never.

## Tests

New, each red at `6bf8783a77` and green after:

| File | Holds |
|---|---|
| `test/runner-host/remote/tree-owner.test.ts` | `handOver` and `holds` alone: two attaches of one worktree at once (a new tree, an older release's record, another owner's tree) get one hold and sweep once; the taking record is on disk while the sweep runs (read through the `live` callback, which the hand-over calls while it empties `runs/`); a taking record left behind is swept again by the same claimant; a record without a mark, same owner: marked, nothing removed; A, B, A again: the first A's hold is gone |
| `test/runner-host/remote/tree-host-hold.test.ts` | two `createTreeHost` on one directory: after B's attach A's `write`, `install` and `setup` reject with `HostEnds`, the disk and `files.json` are as B left them; a second host of A's own worktree beside A leaves both holding (D8.1) |
| `test/runner-host/host-tree-taken.test.ts` | `serveRunnerHost` over a tree: M3 (the adapter's `run` not called, the reply's error has `ends`), M4 with the hand-over inside the adapter's run, M4 with the hand-over inside the proof's `blobs` read (the order pin) |
| `test/runner-host/connection-ends.test.ts` | an `ends` reply loses the host: that request and the others reject with one `HostLost`, the channel is killed, `lost` once; a plain error reply leaves it |
| `test/runner-host/remote/lane-tree-taken.test.ts` | the probes as tests, on the lane fixture, with a second tree host attaching as another worktree inside A's run: E3a (a build that fails on a foreign file), E3b (foreign bytes written back), E3c (a file the hand-over removed), E3d (remote planning). Each: nothing of that run is kept, the lane connects again, and the second run on the tree it took back is the report; under `whenLost: "local"` the files run here |

Unchanged and green: `tree-host-handover.test.ts`, `connect-handover.test.ts`, `tree-host-lock.test.ts`, `tree-host.test.ts`, `lost.test.ts`, `host-proxy.test.ts`, `protocol.test.ts`, the `lane-*.test.ts` files. The probes under `probes/remote-mixed-tree/` stay as evidence: they write foreign bytes with no hand-over, which is the proof's gap with a second writer and no longer a state the product reaches.

## Counts that must move

| Count | Before | After |
|---|---|---|
| Reads of `owner.json` after a connect's first `tree` request | 0 | 4 moments (M1 to M4) |
| Probe scenarios E3a to E3d with the foreign writer attached as another owner: results of that run kept | 4 of 4 | 0 of 4 |
| Places in `remote/lane*.ts` that know about a taken tree | 0 | 0 |

## Rows

| Row | What |
|---|---|
| 026-96 | this design: the hold, the four reads, `HostEnds`, the connection's loss, the tests above |
| 026-97 | "A late heartbeat alone frees no lease", below |
| 026-98 | "A daemon that lost its lease while busy lets go when the run ends", below |

## A late heartbeat alone frees no lease (row 026-97)

Added 2026-12-01, after a read of the lease code and the daemon logs (read-only, coordinator c600901c with one explorer).

**Today.** `leaseExpired` (`lease.ts:123`) asks `recordedDaemonLiveness` about a holder in its own scope (same host and mount namespace). That function (`daemon/ensure.ts:178`) reads only the store's heartbeat: older than 10 s (2 × 5 s) is `absent`, and `absent` frees the lease at once. Its own comment promises `absent` "only when that is confirmed". A stale heartbeat confirms nothing: the store's write lock held it back 14.5 s here (finding F2). The same answer lets the start prune and `squeal remote prune` treat a live daemon's machine as nobody's (`prune.ts`, `prune-unused.ts`).

**How often.** The daemon logs of this repository, 2026-11-14 to 2026-12-01 (counted in logs): store waits longer than 10 s that name the heartbeat: 5 on 11-26, 41 on 11-30, 130 on 12-01; "its lease was taken": 0, 4, 21 on those days (25 in all, across 17 daemons; the findings counted 19 on an earlier copy).

**The rule.** `recordedDaemonLiveness` answers `absent` only when no process holds the worktree's daemon lock. The lock (`locks/<worktree>.sqlite`, 001 D10) is released by the operating system on any death, and a daemon stopped or wedged past its heartbeat still holds it (`presence/marks.ts` `lockFree`, lessons defect 22). So, after the store read says the heartbeat is not fresh or no daemon is recorded:

- the lock file is missing, or the lock can be taken (taken and released at once): `absent`, as today;
- a process holds it, or the probe throws: `unknown`.

`leaseExpired` does not change: `unknown` falls to the lease's own limit, `LEASE_TTL_MS` (10 min since the last renewal; a live daemon renews every 60 s).

**What a user can meet.**

| Holder | Today | After |
|---|---|---|
| dead (killed, crashed, machine restarted) | free once its heartbeat is 10 s old | the same: the lock is free |
| alive, heartbeat late | free at once: its machine is taken while it runs there | held |
| alive and stuck (holds the lock, renews nothing) | free at once | free 10 min after its last renewal |
| in another scope (another host, a container) | 10 min after its last renewal | the same |

Only the stuck daemon holds longer, and for that time a second worktree on an uncapped provider creates another machine, as it does today whenever the first is in use. No option here is a user's choice, so it is built without a card. Cost: one `existsSync` and one SQLite open with `BEGIN EXCLUSIVE` on the stale path only; a fresh heartbeat never reaches it. The probe holds the lock for an instant, as the presence probes already do.

**State reads, each with its pin.** (1) The lock is read only after the store read did not say `alive`: with a fresh heartbeat no lock file is created or opened. (2) A missing lock file is not created by the probe. (3) The store connection is closed before the lock is probed (both are SQLite files; keep the order one after the other).

**Tests.** New `test/daemon/recorded-liveness.test.ts`: a store with a daemon row 14.5 s old; the lock held by the test (`acquireDaemonLock`): `unknown`; released: `absent`; no lock file: `absent`, and none appears; a fresh heartbeat: `alive`, the lock file untouched. New `test/runner-host/remote/lease-late-heartbeat.test.ts`: probe E1 as a test with the real `recordedDaemonLiveness`: a holder with a held lock and a 14.5 s late heartbeat keeps its machine against another worktree's `pickForClaim` inside the limit and loses it past `LEASE_TTL_MS`; with the lock released it loses it at once. Unchanged: `lease.test.ts`, `slot-lease.test.ts`, `prune-*.test.ts` (they inject `daemonLive`).

**Counts.** Ways a live daemon in the claimant's scope loses a fresh lease: 1 to 0. Readers of the daemon lock for a lease or a prune: 0 to 1 (inside `recordedDaemonLiveness`, for its four callers).

## A daemon that lost its lease while busy lets go when the run ends (row 026-98)

**Today.** `leaseLost` (`machine-share.ts:303`) marks the machine not awake and asks every lane to close its channel (`sleepAll`). A lane with a run in flight makes that answer `{ busy }` at once (`machine-share.ts:478`); the answer is dropped and nothing asks again (finding F3, probe E2). After row 026-96 such a daemon stops at its next write or run once the new owner attached. What is left: until then its lanes stay ready on a machine that is another worktree's, and a run it starts before the new owner attaches is thrown away when that attach comes.

**The rule.** The share remembers a loss it could not act on: the machine and the incarnation it had (`incarnation`, which each acquire and wake raises). Each `activity()`, which a lane calls when a run or a planning call begins and ends, asks again while that machine is still the share's, the incarnation has not moved, the share is not awake and the exit has not begun: `sleepAll` with the same closing of the SSH master. Once it answers `slept`, or any of those conditions no longer holds, the memory is dropped. One retry is in flight at a time. The next reach claims a machine again, as today ("no longer this worktree's; reaching another").

**What a user can meet.** A daemon whose lease was taken gives the machine up when its run ends, not at its next write or run. Its log line is today's. Nothing in status or delivery changes. No daemon loop code runs here: `activity()` is called from the lane's own promises, so no benchmark comparison.

**State reads, each with its pin.** (1) Each `activity()` with a loss remembered reads every lane's `busy()`, no file and no clock beyond `last = now()` as today; with none remembered it reads nothing new. (2) A reach that made the share awake again before the run ended (the lease was free again and the same machine claimed) drops the memory: the later `activity()` closes nothing.

**Tests.** New `test/runner-host/remote/machine-share-lease-lost.test.ts`: probe E2 as a test: told its lease was taken while a lane is busy, then the lane free and `activity()`: the lane's `sleep` ran once, and the next `reach()` names another machine; pin 2 above; a loss with no lane busy closes at once, as today. Unchanged: `machine-share-lease.test.ts`, `machine-share.test.ts`, `machine-share-exit.test.ts`, `lane-sleep.test.ts`.

**Counts.** Retries after a lease loss met a busy lane: 0 to 1 owner (`activity`). Probe E2's assertion "the lane's channel was never closed": true to false.

## The proof's inputs under remote planning: not built (decided 2026-12-01)

Finding F5's E3d (under remote planning a test file's inputs are worked out on the remote, so a file the remote folder lacks is no input) needed a tree that holds another worktree's files. Row 026-96 refuses that run: `test/runner-host/remote/lane-tree-taken.test.ts`, case E3d, attaches the foreign worktree inside the run under `planning: "remote"`; before the row the false failure was kept, after it nothing of that run is kept and the run is repeated.

The two options went to the orchestrator (request 4b6dd140). A: leave it. B: also work the inputs out here, which opens the local Vitest host that remote planning exists to avoid (0.3 to 2.4 GB of memory per worktree: `spec.md` lines 10 and 264, `lessons.md` line 121). The answer, task 8e9f68fe, 2026-12-01: "A. Decided by the orchestrator, not put to the human as a card: option A changes nothing a user sees, and option B spends 0.3 to 2.4 GB per worktree to close a window of milliseconds once the owner check refuses a foreign folder. The human stated the preference on 2026-11-12: many worktrees on normal memory beat per-edit speed". The human is told and can reverse it.

What stays open under A, with one worktree per tree:

- inputs no import names (a file a test lists, reads or spawns): in neither planner's closure, so the same under B;
- git-ignored files: never sent (021 D10), the same under B;
- an edit that arrives between the sync before the planning call and the call itself (`lane.ts` `runInputs`): the remote's closure may predate it. Not measured; no case seen. This is the one case B would close.
