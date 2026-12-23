# Beta.4: remote discovery starts over before tests run

2026-12-20. Investigated the installed Linux x64 `0.2.0-beta.4` and
[`squeal--v0.2.0-beta.4`](https://github.com/hearsay-tools/squeal/tree/1165aa50e6)
(`1165aa50e6`). Source paths below are at that tag, not the test checkout
(`b5eeee2e4d`). The checkout uses Vitest, lookup-only baseline, remote
planning and `whenLost: not-run`. No full-suite run was requested.

| Question | Finding on beta.4 |
| --- | --- |
| Does the installed binary see edits? | Verified by experiment: yes. A new Vitest file advanced the revision and woke the dormant pool. |
| Did it validate that edit? | Verified by experiment: no under the normal inventory. Yes with the same remote and one discoverable test file. |
| Why does it restart? | Inferred from the timed loss and source below: one 30 s deadline covers thousands of sequential calls. |
| Why does Codex keep registering? | Verified by experiment: the daemon records the PID of a short-lived Node forwarder. |
| Does plain status prove the daemon is down? | Verified by experiment: no. It said down even between two successful live reads. |

## Remote execution

**Verified by experiment, beta.4.** In a new worktree without dependencies,
`squeal checks` said the default group runs after each edit. A temporary
`test/*.test.ts` asserted `expect(1).toBe(2)`. Revision 1 recorded a watch
change. `squeal status --notes` reported `no installed dependencies here`.
`pnpm install --offline --frozen-lockfile` completed. The remote then reported
`awake`, but had no test inventory. The daemon's read-only Stats response
showed `ready=false`, `problem=true`, `fileCount=0`, `executedFiles=0` and
no first inventory acknowledgment. Runner restarts continued. The old
refusal in the notes was not proof of a new dependency mismatch.

To separate runner failure from inventory size, temporarily exclude all
other files with `vitest.exclude` in the same worktree. The remote recorded
the expected assertion **failure** at revision 4 and a **pass** at revision 5
after changing only the expectation to 1. The store had two completed runs.
`status --wait 60000 --full <file>` still timed out without a confirmed
verdict. A second 2500 ms wait printed both `1 pass` and `no verdict`.
The stored outcomes and the CLI's ability to confirm them are distinct.

Restore the exact original policy and repeat. At revision 7 the remote
thread's cumulative write count was still increasing at 29.5 s. The next
sample at 30 s showed `hosts` fall from 1 to 0 and `problem` change from
false to true. A replacement appeared about a second later. No new test
result. The checkout has 2,789 tracked `*.test.ts` files under `test/` and
`src/` outside `test/e2e/` and `test/fixtures/` (candidate count, not a
completed listing). The probe and temporary exclusions were removed.

**Read in source code, beta.4**, relative to `rust/crates/`:

- `squeal-engine/src/assembly/mod.rs:92`, `drive.rs:234-244` and
  `scan.rs:89-97`: one 30 s call budget for a routed discovery job.
- `squeal-engine/src/assembly/remote/discover.rs:30-103`: invalidate,
  list, obtain environments, then wait for one `Method::Closure` per file
  in sequence. `squeal-remote/src/connect/channel.rs:222-227` waits for
  the reply. `connect/pump.rs:167-175` can sleep 15 ms between requests.
- `squeal-engine/src/assembly/host/worker.rs:39-52` returns `native host
  deadline` on expiry. `assembly/drive.rs:36-60` retires the hosts, discards
  the scan and retries after 1 s. The listing error slot is set on invalidation
  or listing failure and cleared on scan completion, not on this outer timeout.
  `squeal-daemon/src/registration/remote/mod.rs:145-155` can reissue an older
  error at a newer revision.

**Inferred, beta.4.** The 30 s loss, continued I/O, retry interval and
one-file control fit exhaustion of the aggregate deadline, not a dead
watcher. At 2,789 files even 11 ms per file exceeds it before setup.
Stats exposes a problem bit, not the exception text or last request, so the
exact call at expiry is unknown. A longer CLI wait does not extend this budget.

## Codex and status controls

**Verified by experiment, beta.4.** On boat.dev with the installed bundle,
a fresh one-file `node:test` project caught an intentional failure at
revision 1 and its correction at revision 2. At revision 2 plain
`status --full` said `no daemon running`, `status --wait 3000 --full x.test.mjs`
said `running, last heartbeat 0 s ago`, then plain status said down again.

In another clean project, from one persistent parent with a fixed environment,
invoke Codex SessionStart, wait 3.35 s, then PostToolUse for the same session.
Use the installed `.mjs` forwarders with only the binary path relocated.
The stored harness PID equaled the Node child PID, the registration disappeared,
and PostToolUse registered again. Direct `squeal hook codex ...` under the
same parent recorded the parent PID, retained the session and did not repeat
registration. The real Codex session also repeated registration between tools.

**Read in source code, beta.4.** `install.sh:1688` and
`squeal-cli/src/update/harness.rs:180` generate `spawnSync` forwarders.
`squeal-daemon/src/lib.rs:65-97` takes the first non-shell ancestor, including
Node. `service/mod.rs:42,376-380` checks every 3 s and
`service/hooks/expiry.rs:17-29` expires a departed owner. Separately,
`squeal-cli/src/status.rs:44-86` reads the store for plain status; only
`status_wait/snapshot.rs:28-43` overlays a live checkpoint heartbeat.
The real worktree's legacy daemon columns were null even while serving.

## Recommendation and open question

Batch remote dependency queries or bound stalled progress rather than the
whole inventory. Keep cancellation and a finite stall limit. Surface the
current discovery error. Test the packaged Codex forwarder across expiry
and use live clone evidence for plain status. Do not treat a zero failure
count as validation. Why the remote path wait could not confirm the stored
one-file result remains open. These experiments do not establish that every
repository, runner or harness is affected.
