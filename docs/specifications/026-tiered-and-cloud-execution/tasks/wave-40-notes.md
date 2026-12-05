# Wave 40 notes (row 026-108)

Worker W1 (slices S1 to S3). Base `2d464fe6de`; `src/` and `test/` at the wave's start (`6d3d286d16`) are identical to it (`git diff --stat 2d464fe6de 6d3d286d16 -- src test` is empty), so each reproduction ran on the base's code.

## S1. An ended machine is acquired again

**Reproduction.**

- `test/runner-host/remote/machine-share-gone.test.ts`, on a `command` (leased) and an `ssh` (unleased) share: reach, the lane loses it (`share.lost()`), the provider deleted the machine, so its wake throws. On the base code both "is dropped with its record, and the next reach acquires another" cases **failed**: after the failed wake `share.current()` was still the deleted machine, so every later reach would wake it again (`expected { id: 'command:m1', … } to be null`, and the same for `ssh:m3`). The two "kept when its wake fails for another reason" cases passed on the base and still pass: a wake failing with HTTP 502 keeps the machine.
- `test/runner-host/remote/lane-reach-now.test.ts`: within the backoff a lane answers the cached outage (`remote-unreachable`) and does not connect; there was no way for an explicit request to reach past it. All four cases **failed** on the base (`reachNow is not a function`).
- `test/daemon/remote-reach-now.test.ts`: `retry`, `run-all` and `run-group` reach the remote. With the base `daemon.ts` it **failed** (timed out waiting for the first reach).

**Fix.**

- `src/core/runner-host/remote/machine-gone.ts`: `MachineGone`, the typed error a provider's `wake` throws when it proved the machine gone. A leaf module, because providers extend it at load and `provider.ts` imports the providers' registry (an `extends` there would meet the import cycle).
- Agent37's `goneError` is a `MachineGone` now (its `release` checks `instanceof` instead of comparing the message); Proxmox's `ProxmoxGoneError` extends `MachineGone`.
- `machine-share.ts` `reachOnce`: a wake rejected with `MachineGone` while the machine is still the share's drops it (`dropGone`): the machine, `awake`, the disk verdict and the idle timer cleared, the lease dropped, the shared SSH connection closed, its registry record forgotten by `(provider, id)`. The reach still rejects; the next reach finds no machine and acquires (the claimed record is gone, so the provider makes another). A wake that fails for another reason keeps the machine, as before.
- `lane.ts` `RemoteLaneRunner.reachNow()`: a lane down after a loss or a refusal connects now, past its backoff. Left alone: a lane that never connected (dormant, lazy), a closed one, a ready, connecting or asleep one, and one waiting for a slow disk's recheck (that recheck has its own time, row 026-59). The loss policy is unchanged: under `not-run` a run waits for that connect, and when it fails the files stay not run, nothing here.
- `DaemonRemote.reachNow?()` (optional: stand-in remotes have no lanes): `poolRemote` calls it on each of its own lanes, the pool router on its bound pool's remote. `RunnerAssembly.reachRemote()` calls it. `daemon.ts` calls `reachRemote()` on `squeal retry` (`requestRetries`), `squeal run --all` (`requestFullSuite`), `squeal run <group>` (`requestGroup`) and a commit daemon's ask or wake (`commitAsk`, the proof's path). A status read (`sync`) and a named wait's promotion do not.

**Tests.** `machine-share-gone.test.ts` (4), `lane-reach-now.test.ts` (4: not-run reconnected, not-run failing again, local, untouched lanes), `daemon-lane-reach-now.test.ts` (1: `createDaemonRemote` over a `command` machine), `test/daemon/remote-reach-now.test.ts` (1: the daemon's requests); `agent37.test.ts` and `proxmox-machine.test.ts` assert the typed error.

**Decisions the spec did not settle.**

1. The gone wake drops the machine and rejects; the acquire waits for the next reach (the brief's wording) rather than acquiring in the same reach. With `reachNow`, the next explicit request reaches it at once; an ordinary edit after the backoff.
2. The registry record of a gone machine is forgotten outright, not marked: the provider proved it no longer exists, so no worktree can use it.
3. Which requests count as explicit: `retry`, `run --all`, `run <group>` (with or without paths) and a commit daemon's ask or wake. A named wait (`status --wait`) does not reach past the backoff; S3 makes it return instead.
4. `commitAsk`'s reach is covered by reading the code only: no test drives a commit daemon with a lost remote.
