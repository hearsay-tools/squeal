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

The message, one sentence, written in `tree-host.ts` and matched nowhere: `runner host: its tree is another worktree's now (owner.json names <id, or "a hand-over in progress">)`.

## What a user sees

Decided by the human's answer: such a run reads as not run where it could read pass or fail. The reason is the existing kind `remote-lost` of the closed set, with the host's sentence as its `why`:

```text
remote agent37 unreachable during the run of 12 files (the vitest runner host: its tree is another worktree's now (owner.json names 41d393f4…)); not run here (whenLost "not-run"); waits retry once agent37 reconnects or run squeal retry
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
| `test/runner-host/remote/tree-owner.test.ts` | `handOver` and `holds` alone: the taking record is on disk while the sweep runs (read through the `live` callback, which the hand-over calls while it empties `runs/`); a taking record left behind is swept again by the same claimant; a record without a mark, same owner: marked, nothing removed; A, B, A again: the first A's hold is gone |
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
