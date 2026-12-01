# Remote mixed-tree failures: how a remote run reported another worktree's failures

Researcher task 5a933e67, 2026-12-01, against `main` at `5c652610b6` (the daemons ran 0.1.706 and 0.1.708). Brief: the proposed row `docs/board/proposed/remote-mixed-tree-failures.md`. Evidence and probes: `probes/remote-mixed-tree/` (its README says how to run them).

## Answer

Found and reproduced. On an Agent37 machine, every worktree of a repository uses one remote tree directory (`~/.squeal-remote/squeal/trees/repo-fffa2a1d0fe6268c/root`, spec 026 D16.1, row 026-47). A lease decides which worktree uses that tree. Here the lease stopped doing that job, for three reasons, all present since rows 026-45 to 026-47 (2026-11-28, first built in 0.1.674):

1. **A live daemon lost its lease to a late heartbeat.** The 0b48821d daemon's store heartbeat was held 14.5 s by another connection's write lock. That is past the 10 s grace (2 × 5 s). At 11:37:16Z the 64a131aa daemon's claim judged it absent and took machine `exm3lumgsj`, which was busy running 0b48821d's tests. Then 41d393f4 (lane T, the tree with `src/core/delivery/session-rows/`) took it at 11:38:31, and 61e10b47 at 11:44:16.
2. **The old holder never let go.** Told "its lease was taken" at 11:38:00, the 0b48821d share tried to close its lanes. A lane had a run in flight, so it closed nothing, and nothing tried again. Its lanes kept syncing and running on `exm3lumgsj` until at least 12:21Z, 44 minutes later. At least two writers changed the one tree at once. Each new owner's first attach also removed the previous owner's files (row 026-47's hand-over).
3. **The per-file blob proof does not cover what those runs read.** The proof compares, after the run, the blob ids of each file's closure, the config files and the paths the runner saw loaded. It kept four failures that came from foreign bytes:
   - a nested esbuild build that failed, whose inputs are no import of the test file and, with no metafile, were never observed (`connect-process.test.ts`, `build-inputs.test.ts`);
   - closures planned on the remote tree (`planning: "remote"`, the default for a lane with the edit tier), which leave out a file another worktree's tree lacks (`version-sensitive.test.ts`; probably `stability.test.ts`);
   - foreign bytes written back before the proof reads the tree (shown possible; not shown for these runs).

The 502s were not involved. None of the four daemons on `exm3lumgsj` got a 502 before the false failures. Lane T's coordinator (8690bf64) got one at 11:50:52Z on another machine, after the fact. A reconnect into another tree was not involved either: every run named one tree directory. There was no other.

## Questions

| Question | Answer | Tag |
|---|---|---|
| Does each worktree get its own tree directory on a shared machine? | No. On a provider with `sharing: "always"` (Agent37) the tree is the repository's, `repositoryTreeDir` (`connect.ts:179`, `providers/agent37/index.ts:269`). An `ssh` machine keeps one per worktree; a capped pool one per slot. | read in source code; verified in the run logs (one tree path) |
| What proves, per test file, that the remote ran this worktree's bytes? | The host's blob ids of the file's closure, the configs and the observed paths, read after the run (`host.ts:312`), against this worktree's (`lane.ts:844`). A differing path taints the files that hold it (`lane-proof.ts:145`). Nothing checks who owns or wrote the tree. | read in source code |
| Which path lets a result through without that proof? | A failed nested build (E3a), closures planned on a foreign tree (E3d), writes undone before the after-run read (E3b), and a missing file no closure of the run names (E3c). The proof was built for one writer per tree. With two writers each of these keeps a foreign result. | verified by experiment |
| Older than the changes since 2026-11-28, or came with them? | It came with rows 026-45 to 026-47 (2026-11-28): leases between worktrees, one tree per repository, the hand-over. The proof's gaps are older (rows 026-24, 026-12, 011-141) but needed a second writer. Rows 026-79 to 026-87 move placement and touch none of the proof's functions (`git log -S`). Spec 029's wave 1 only renamed `m.ssh` to `sshOf(m)` in `leaseLost`. | read in source code and history |

## Findings

**F1, the timeline** (verified in logs: `probes/remote-mixed-tree/machine-exm3lumgsj.excerpt.log`, `lease-takeover.excerpt.log`, `store.md`). UTC, 2026-12-01:

| Time | What |
|---|---|
| 11:27:28 | 0b48821d's daemon creates `exm3lumgsj`; its lease. |
| 11:37:01 to 11:37:15.9 | 0b48821d's heartbeat waits 14.5 s for the store's write lock. |
| 11:37:16.5 | 64a131aa's daemon: "Agent37 instance exm3lumgsj reused (running before)". Its tree is 938f095ba, which lacks `test/cli/code-gate-stores-off.test.ts`. |
| 11:37:29.9 to 11:37:33.5 | 0b48821d's run `e626e216`: `version-sensitive.test.ts` fails, "selects no test file: code-gate-stores-off.test.ts". Kept: `PASS -> FAIL`. |
| 11:38:00 | 0b48821d: "its lease was taken"; it keeps running there. |
| 11:38:31 | 41d393f4 (lane T, `session-rows/`) reuses it and attaches. |
| 11:43:37 on | 0b48821d's proofs find the foreign files: "tree differs", "exists only on the remote" (row 026-38). |
| 11:44:16 | 61e10b47 reuses it. |
| 11:44:17 to 11:45:55 | Run `da74bd72`: esbuild fails in 8 files on `session-rows/` imports. The proof refuses 81 of 92 files and keeps 11, among them `connect-process.test.ts` and `stability.test.ts` with that failure: `PASS -> FAIL`. |
| 11:47:45, 12:00:50 | Runs `d675e3d9`, `9f6d4502`: `build-inputs.test.ts`, "the nested run failed": first-seen `FAIL`. |
| 12:21:39 | 0b48821d is still resending files to `exm3lumgsj`. |

**F2, the lease is taken from a live daemon on a late heartbeat** (verified by experiment, E1; read in source). `leaseExpired` (`lease.ts:123`) expires a lease at once when the holder's daemon is in the same scope and `recordedDaemonLiveness` answers absent. That function says absent whenever the store heartbeat is older than `HEARTBEAT_GRACE_INTERVALS × interval` = 10 s (`presence/heartbeat.ts:16`, `daemon/ensure.ts:196`). A write-lock wait of 14.5 s was enough. The row 026-45 comment says the opposite: "a live daemon is never raced for its machine".

**F3, the holder keeps the machine** (verified by experiment, E2; read in source). `leaseLost` (`machine-share.ts:303`) calls `sleepAll`, which returns `{ busy }` at once while any lane has a run in flight (`machine-share.ts:478`). The result is discarded, nothing retries, and the lanes keep their open hosts. The comment says "the channels close". The daemon reaches again only on a new connect, so here it never did. Across the daemon logs still on disk (from 2026-11-30): 19 "lease was taken" events; in 4 the holder kept doing remote work afterwards (2 to 103 remote log lines); 21 claims "reused (running before)".

**F4, the hand-over does not stop the old writer** (read in source). Only a connect's first `tree` request names an owner (`tree-owner.ts:8`); a host's later writes and runs never check `owner.json`. After B's hand-over, A's still-open host writes A's files into B's tree and runs there. So the new owner's results can be mixed too: 61e10b47's daemon logged 29 "exists only on the remote" refusals naming `session-rows/` files (inferred: what it kept was not examined).

**F5, the proof's gaps under two writers** (verified by experiment: `proof.probe.test.ts`, `planning.probe.test.ts`, the tests' lane fixture with a real proxy and tree host):

- E3a, failed build: file B's closure lacks `src/a.ts`; a foreign `src/a.ts` breaks B's bundle. The probe's log is the same as run `da74bd72`'s: two "sending again", A refused "its tree stayed different", B's build failure kept. `observeMetafile` (`test/helpers/build-inputs.ts`) needs the metafile of a successful build, so a failed build observes nothing.
- E3b, two instants: foreign bytes written and read during the run, then ours written back before the proof reads: "run proven", the failure kept.
- E3c, a listing: B walks `test/`; a file no closure of the run names is removed; kept.
- E3d, remote planning: with `planning: "remote"` the closure comes from the remote tree (`lane.ts:891`). A file the foreign tree lacks is no input: "run proven over 3 paths", failure kept. With `planning: "local"` the same run finds it missing, resends it, and passes.

`stability.test.ts`: its closure as stored now holds every differing path the log names, so its closure as planned on the remote at 11:44 must have lacked them (inferred; that closure is not stored).

## How often, under which settings

It needs a provider whose machines are shared (Agent37, `sharing: "always"`; a `command` machine that sleeps on idle), two or more worktrees of one repository with live daemons, and a store heartbeat delayed past 10 s. This host produces such delays often: the 0b48821d log has 14.5 s and 6 s waits within an hour. The proof gaps then decide which foreign results are kept. Remote planning, the default for any lane that includes the edit tier (`settings.ts:394`; this repository's `remote.json` has `lanes: "all"`), adds E3d. Seen: 4 false failures in one worktree in one hour, with 4 worktrees on one machine. An `ssh` machine is not affected (`sharing: "never"`, one tree per worktree).

## Results in the store

Results already in the store may be affected. The store does not record the machine, the tree or the lease of a run (`runs` and `results` have no such column), so the store alone cannot tell. A run is suspect when its daemon log shows it between "its lease was taken" (or another daemon's "reused (running before)" of the same machine) and that daemon's next "no longer this worktree's; reaching another". The four windows of F3 still in the logs, all 2026-12-01 UTC (daemon store id, machine, from "lease was taken" to "reaching another"): `1346e9bb943d86ab` on `l1c61rgux9`, 11:07:25 to 11:15:25; `3c934ce74c5fbb42` (8690bf64) on `9j4dxle51l`, 11:11:33 to 11:15:19; `ecf0370e7e0d8c36` (0b48821d) on `exm3lumgsj`, from 11:37:16 (the other daemon's claim; its own notice came at 11:38:00) with no end in its log up to 12:22; `ff94f1a03c262200` (41d393f4) on `exm3lumgsj`, 11:44:36 to 11:47:45. The four failures are its only kept failures with a foreign signature found (`store.md`, last section). Passes recorded in such windows can be false too: they look like every other pass and were not searched. Remote coverage records are kept only for proven files (`coverage.ts:23`), so they share every gap above.

## What I would do (not done)

1. **Smallest check that refuses such a result: the host serves only while the tree is its owner's.** The host knows the owner its connect named. Before each write and each run, and again after a run before its reply, `owner.json` must still name that owner, and a counter of hand-overs written beside it must not have moved. Otherwise the host refuses: a write fails, and a run's reply carries no proof, so the lane refuses the whole run and reaches again. Place: `tree-owner.ts` (the counter), `tree-host.ts` and `host.ts` (the checks), `lane.ts` `attempt` (a refused run keeps nothing). This drops `e626e216` and `da74bd72`. It also stops the old writer, so the new owner's runs are not mixed. Test: two in-process tree hosts on one directory (as `connect-handover.test.ts`, but with A still open), with A's run spanning B's attach.
2. Make a late heartbeat no proof of absence for a lease: expire on `LEASE_TTL_MS`, or only when the process or socket is gone (`lease.ts` `leaseExpired`).
3. Make `leaseLost` take effect once the busy lane is free: retry the sleep, or mark the host so the lane drops it after its run (`machine-share.ts`).
4. Plan the proof's closures here, or here and there, even under `planning: "remote"` (`lane.ts` `runInputs`).

For the two waiting decisions: until check 1 (or 2 and 3) lands, results and coverage from a shared Agent37 machine can belong to another worktree's tree whenever several worktrees of this repository use it. I would keep remote coverage off and send no more worktrees there until then. No setting closes it today: `sharing: "always"` is the provider's own trait.

## Open questions

- What `stability.test.ts`'s closure was as planned on the remote at 11:44: not recorded anywhere, so not determined.
- Which of 61e10b47's and 41d393f4's results from 11:38 to 12:22 are foreign: their logs and stores were not examined beyond the refusals.
- Whether the full "tree differs" lists of `da74bd72`'s two attempts held other foreign paths: the log shows the first five only (`shown`).

## Sources

- Code at `5c652610b6`: `src/core/runner-host/remote/{connect.ts,lease.ts,machine-share.ts,share-lease.ts,tree-host.ts,tree-owner.ts,lane.ts,lane-proof.ts,coverage.ts,settings.ts,providers/agent37/index.ts}`, `src/core/runner-host/host.ts`, `src/core/presence/heartbeat.ts`, `src/core/daemon/ensure.ts`, `test/helpers/build-inputs.ts`.
- History: `af09d9bbbe` (026-45), `11e20a7044` (026-46), `9f678af600` (026-47), `ae7092723f` (026-12 remote planning), `fb90ae32c3` (029-03); first build with them `0ca95af574` (0.1.674).
- Evidence: `probes/remote-mixed-tree/` (daemon log excerpts, `store.md`, run `da74bd72`'s Vitest log), copied 2026-12-01 about 13:00Z from the repository's Git common directory, `squeal/logs` and `squeal/runs`.
- Experiments: `probes/remote-mixed-tree/*.probe.test.ts`, 7 of 7 passing on Node v26.13.0, Vitest 5.0.3, each asserting the faulty behaviour.
