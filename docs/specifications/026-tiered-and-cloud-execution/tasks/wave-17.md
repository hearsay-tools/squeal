# Spec 026 Wave 17: Slice 1, dormant remote start and the shared-machine registry (rows `026-44`, `026-45`)

Slice 1 (spec Part 3, D14 to D17), approved by the human 2026-11-28 (session `1f47b4e0`). Two workers on disjoint seams. Wave 18 (`026-46` daemon side, `026-47` providers and tree) builds on W2's registry API.

Both: read `docs/vision.md` principle 2, spec 026 D1, D6, D7.3, D12.5 and Part 3. Do not edit `docs/`. Do not run `pnpm run build` and do not commit `plugins/*/dist`. No key-format change. Finish with lint, typecheck, `squeal status --wait 60000 <changed paths>`, and list decisions the spec did not settle.

## W1: row `026-44`, dormant remote start. Shape: **slice**. Use /worker.

**Outcome.** A fresh worktree with an `agent37` lane starts with zero provider calls and zero runner hosts, and wakes the remote only when test work is owed (D14).

**Seam.** `scheduler.ts` `#keyingDeferred` (used at about 158, 625, 694, 1138, 1445): first edit, split into `#runnerDeferred() = keyingDeferred(policy) || this.#remoteDormant()`, leaving `daemonExits` (`daemon/policy.ts`) and `listingSettled` (`cli/wait/listing.ts`) on `keyingDeferred`. Then `#start` (owed at start: dirty test-relevant paths via `git status`, pending rows, retries), `#pass` (wake on a test-relevant revision), `#namedWake` (only `read: "wait"` wakes). New `scheduler/wake-hint.ts` owns D14.4. `daemon-lane.ts` `eager` false while dormant; `lane.ts` first-wake planning waits for connect (D14.7).

**Owns:** `src/core/scheduler/{scheduler,bootstrap,deferred-keying,runner-gate,runner-work,wake-hint}.ts`, `src/core/types/daemon.ts` (`SyncRequest.read`), `src/cli/wait/snapshot.ts`, `src/cli/status-at-now-ask.ts`, `src/core/delivery/header.ts`, `src/core/status/remote-status.ts`, `src/core/runner-host/remote/{daemon-lane,lane,lane-planning}.ts`, and in `settings.ts` only the `start` key (`ENTRY_KEYS`, `RemoteLane.start`, a `startOf(lane)` reader). Leave alone: `settings.ts` lifecycle fields, `machine-share.ts`, `machines-store.ts`, `machine-claim.ts`, `prune*.ts`, `provider.ts`, `providers/**` (W2, wave 18).

**Done when** tests show: fresh worktree with agent37 mock: 0 API calls, 0 runner-host spawns after start, status line of D14.6 (text and `--json`); `docs/foo.md` edit, `squeal status`, `squeal status <path>`, Stop with nothing owed: still 0 calls; a `src/*.ts` edit and `squeal run` each wake and connect once; dirty test file at start wakes at start; first wake under `planning: "remote"` starts no local host while connecting, and a refused acquire falls back under `whenLost: "local"` only; `ssh` lane stays eager; a policy with tests at `edit` and a dormant lane keeps `unusedExitMinutes` 30. Benchmark cells: daemon start and hook cells of `bench/README.md` (the coordinator runs them).

## W2: row `026-45`, shared-machine registry. Shape: **slice**. Use /worker.

**Outcome.** The registry can lease a shareable machine to one worktree of a repository, expire leases, and keep at most `keep` unleased machines per `(provider, repositoryKey, template)` (D15.1 to 3, 7, 8; D17.2).

**Seam.** `machines-store.ts` `same()` and `isMachineRecord`: first edit, add `template`, `lastWorktreeId`, `lease` with the D15.2 defaults for older records. New `remote/lease.ts`: `claimLease` (D15.3, one locked edit, writes the lease before any provider call), `renewLease`, `releaseLease` (writes sleeping/detached, `lease: null`, `detachedAt`, and returns the records it claimed `deleting` under the keep cap in the same edit), `leaseExpired` (60 s heartbeat, 10 min TTL, own-scope `absent` fast path). Keep today's worktree-keyed functions working for `machine-share.ts` until wave 18 switches it.

**Owns:** `src/core/runner-host/remote/{provider,machines-store,machine-claim,lease,prune,prune-unused,presence}.ts`, `settings.ts` lifecycle part (`keep`, `keepHours`, `deleteUnusedHours` alias, `idleSleepMinutes` default 5 for sleepOnIdle), `src/cli/remote.ts` (`remote list`, `prune --dry-run`), their tests under `test/runner-host/remote/` and `test/cli/remote.test.ts`. Leave alone: W1's files, `machine-share.ts`, `providers/**`, `connect.ts`.

**Done when** tests show: claim prefers own lease, then same-worktree affinity, then newest; never another repository or template; never a fresh foreign-scope lease; takes it after 10 min; two concurrent claimants (two processes, the existing `machines-writer-entry.ts` pattern) never both lease one record; old records parse with D15.2 defaults; release with 3 unleased and `keep: 1` claims 2 `deleting` (gone worktree first, then oldest), `keep: 0` claims all; `keepHours` and the `deleteUnusedHours` alias; prune finishes `deleting` and expires leases; `remote list` text and JSON fields of D17.2. Benchmark cells: none (registry is off the daemon thread).
