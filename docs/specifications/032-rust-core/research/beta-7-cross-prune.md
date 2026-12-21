# Beta.7: a stable daemon's startup prune frees live native leases

2026-12-21, 15:40 to 15:48 UTC. Found while working on row 426 ([native lease ownership](../tasks/beta-7.md#426-native-lease-ownership)) and run on the parent's request. This is an experiment only: no product edit, no installed build, no live registry, provider or SSH. It is a separate release blocker, not part of 426's fix.

**Result.** When a stable 0.1.812 daemon starts in any other clone on the same host, its startup prune removes a live native worktree's lease slot and releases that worktree's live keep-0 guest through the provider. Nobody runs `squeal pools prune`. It happened in 3 of 3 runs, about 420 to 450 ms after `squeal start`, before the start command returned. A control run without the stable daemon released nothing in 12 s. In practice, starting 0.1.812 anywhere deletes a guest that a native daemon is using over SSH. The two writers never share a store.

## Why

The stable probe reads the native owner as absent.

- A native clone daemon registers a worktree row without daemon fields: `rust/crates/squeal-daemon/src/ledger/mod.rs:28`, `INSERT INTO worktrees (id,root,common_dir,is_main,registered_at)`. It holds its clone's `daemon-lifetime.lock` in `<common>/squeal/`, never the legacy `<common>/squeal/locks/<worktree id>.sqlite`.
- Stable `recordedDaemonLiveness` (v0.1.812 `src/core/daemon/ensure.ts:185`) returns `"alive"` only for a fresh heartbeat in that row. Otherwise it returns `"absent"` when the legacy per-worktree lock is missing or free. For a native root it is therefore `"absent"`. The Rust twin, `rust/crates/squeal-remote/src/lease/clock.rs:21-50`, answers the same way.
- A same-scope `"absent"` expires a lease at once, whatever its heartbeat age: v0.1.812 `src/core/runner-host/remote/lease.ts:126-133` (`leaseExpired`).
- Every stable daemon start prunes: `src/cli/daemon.ts:58` passes `remotePrune: {}` unconditionally. `src/core/daemon/daemon.ts:533` calls `#pruneRemoteMachines()` after registration. Lines 586-620 prune any repository's records of this machine scope (`scope: machineScope()`). `src/core/runner-host/remote/prune.ts:196` defaults `daemonLive` to `recordedDaemonLiveness`.

Stable source is tag `v0.1.812` (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`).

## Setup

| Item | Value |
| --- | --- |
| Stable | `git archive v0.1.812 plugins/claude-code/dist`, the tag's committed bundle, run as `node dist/cli/squeal.mjs start`. No installed plugin was used |
| Native | cargo debug build of `squeal-cli` at `af0fdc36ff` (row 426 branch). Its daemon code is unchanged from `checkpoint/032-r6-02` (`662076ccf4`). Only CLI list/prune differ |
| Node | 26.13.0 |
| Isolation | one disposable HOME under `/tmp` (0700), shared isolated `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_RUNTIME_DIR`, deleted after each run |
| Clone A | native, registered through `squeal hook claude-code session-start`. It had no legacy lock files |
| Clone B | a separate git repo. The stable daemon starts here. A and B never share a store |
| Pools | `local` (maxLeases 4) and `cloud` (`command` provider, keep 0, keepHours 2). Release appends `release:<id>:<epoch ms>` to a log. No real provider, no SSH |
| Registry | `slot:local:0` and guest `cmd:guest`, both leased by A, same machine scope, heartbeat age 0 at write |
| Trigger | none besides `squeal start` in B. No `squeal pools prune` |

## Timeline

Times are from the script's start. Each daemon stopped in its own clone afterwards.

| Step | Control | Run 1 | Run 2 | Run 3 |
| --- | --- | --- | --- | --- |
| A registered | 168 ms | 178 ms | 173 ms | 168 ms |
| Registry written | 190 ms | 199 ms | 195 ms | 189 ms |
| Fixed CLI list: both `leaseHeld` | true, true | true, true | true, true | true, true |
| `squeal start` (0.1.812) in B | not run | 216 ms | 213 ms | 207 ms |
| Provider release of `cmd:guest` | none in 12 s | 667 ms | 642 ms | 629 ms |
| `squeal start` returned | | 690 ms | 681 ms | 669 ms |
| Registry after | both records unchanged | empty | empty | empty |
| A still registered | yes | yes | yes | yes |

The stable daemon's log in B (`.git/squeal/logs/daemon-<id>.log`), run 2:

```text
squeal daemon: remote machine slot:local:0 (slot) of worktree <D>/native, whose lease expired released
squeal daemon: remote machine cmd:guest (command) of worktree <D>/native, unleased, over keep 0 for its repository and template released
```

Run 3 logged the same two lines. Run 1's log was not captured, but its provider log and registry match.

## What it does not show

- It used a keep-0 pool so that the release is visible in one start. With a larger keep, the same expiry still frees the slot (capacity) and clears the guest's lease. The guest then waits for eviction or idle release rather than going at once.
- It ran one direction only: stable prunes native. A native daemon's own startup prune passes `Unknown` for every root (`rust/crates/squeal-daemon/src/registration/remote/startup.rs:74`), so it falls back to the heartbeat TTL.
- Row 426 fixes only the native CLI (`squeal pools list` and `prune`, commits `7a8f00f4f8`, `1c16b0b299`). It does not change any stable build. Fixing this needs either a native signal that the stable probe already reads (a heartbeat row or the legacy per-worktree lock), or a cutover rule. That decision lies outside 426's ownership.

## Fixture

`run.sh <native squeal> <0.1.812 squeal.mjs> <node> <ts|control>` with a README. It is kept outside the repository, in the 426 worker's task scratch (`x812/`), and the coordinator has its absolute path. It masks the host name in its output and deletes its HOME on exit.
