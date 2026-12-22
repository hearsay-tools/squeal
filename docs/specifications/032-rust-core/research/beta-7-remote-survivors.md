# 032-492: remote hosts after lost SSH

**Separate the native loss of SSH sharing from the shared lack of a guest exit bound.**
The first changes which connections can fail independently. Fixing it alone
would not guarantee that even one disconnected runner stops.

Static only, 2026-12-22. Local source and retained evidence with
`GIT_NO_REPLACE_OBJECTS=1`. R6 is [14073f2a77](https://github.com/hearsay-tools/squeal/tree/14073f2a774674e88078ece649fa5de3106d4b91)
(0.2.0-beta.7), S is [ace84ed8f3](https://github.com/hearsay-tools/squeal/tree/ace84ed8f3eb094a23aca0bf28fb20aa36366dfe)
(`squeal--v0.1.812`). Rust paths below start at `rust/crates/squeal-<crate>/src/`,
remote unless named. TS paths start at `src/core/runner-host/`.

| Question | Answer | Evidence |
| --- | --- | --- |
| What survived? | Two pre-drop hosts and their server sessions. No lease or observed client peer at final inspection. | read in official docs, [433 R6](beta-7-package-r6.md#loss-after-binding-457), retained at `8252deb985` |
| New risk? | R6 omits Squeal's multiplexing on the live daemon path. More independent stranded connections are possible. An increase in stranded **runner PIDs** is not determined. | read in source code (path), inferred (effect), R6 vs S |
| Can they pull new tests? | No Squeal pull path. A fresh channel starts a fresh host. Already dispatched work can still run or write. | read in source code, R6 and S |
| Was reuse unsafe here? | Concurrent residence proved. No observed conflicting write, wrong verdict, continued test or handover to another owner. No matched stable drop. | inferred, 433 R6 |

## What the drop establishes

**Read in official docs, 433 R6.** Linux x64, Node 26.13.0, loopback
`command` pool, two linked roots, remote planning, `not-run`. Both ready.
At 18.941 s the fixture dropped both directions of g1 SSH, **before** the
19.289 s edit. Traffic restored at 93.971 s. One wake, no intervening
release or reacquisition. New Vitest and node:test hosts sampled at 108.008
and 109.050 s on the same tree `cf599f1a9121b71c`. A's failure arrived at
111.092 s before manual waits. Both roots recovered after repair.

Both stops returned 0 with marks, no failure flags. Releases returned 0,
locks, taken markers and leases went 2 → 1 → 0, daemon exit confirmed.
The g1 hook removed a marker. The replacement hosts were gone, but the
original node:test 49309 and Vitest 49363 were still present over 133 s
later (214,364 KiB summed RSS, not unique memory). Sleeping, unchanged
sshd parents holding stdin writers, two server-side ESTAB sockets, empty
queues, no sampled client peers. This explains how EOF could be absent;
it does not show usable communication. Neither Close nor EOF was observed.
Deletion ended observation, not a measured natural exit. The kill and
permanent-outage cells did not leave those survivors. Stable sessions
before upgrade, [R5](beta-7-package-r5.md) and [475's substitute peers](beta-7-offline-stop.md) do not compare this drop.

## A changed transport precondition

**Read in source code, R6 vs S.** Both launch piped `ssh -T -o BatchMode=yes`
with target arguments, running Node `runner-host … --tree` per runner
(`ssh/mod.rs:31–36,103–112`, `connect/{mod.rs:174–184,paths.rs:48–70}`;
S `remote/ssh.ts:44–71`, `remote/connect.ts:203–224,282–287`). Sharing
means multiple channels, not a single runner process.

The original `driver-433-r2.tgz` matches [433's digest](beta-7-package-r6.md#provenance-and-controls).
`scripts/scenario-433.py:498–501` selects `command`. `guests.sh:22,31`
returns `-F <config>` and ServerAlive interval/count 15/3. Neither that
list nor the generated config (`boat-setup.sh:55–70`) overrides master
options. S `remote/providers/command.ts:64–114,169–177` sets destination,
args and env, not a custom SSH program. R6 `providers/command/mod.rs:113–121`
sets `ssh: None`. Thus neither the program nor Windows exclusion in S
applies to this setup. This is base script evidence, not independent review
of later driver deltas, PATH resolution or live argv.

- S on Linux with ordinary ssh computes `/tmp/squeal-ssh-<16>` per machine
  and root. It appends `ControlMaster=auto`, `ControlPath`, `ControlPersist`
  after target flags. Persistence (idle sleep interval or 600 s) starts
  **after** the last channel closes. On loss and exit S attempts `-O exit`
  if the socket exists (10 s budget). `remote/ssh.ts:179–230`,
  `remote/machine-share.ts:233,472–477,859,931,959,998–1005`, `remote/daemon-lane.ts:735–756`.
- R6's live daemon supplies a canonical private registration directory.
  Below the private socket directory the proposed suffix alone is
  `/owners-<16 hex>/registration-<32 hex>/squeal-ssh-<16 hex>`:
  **24 + 46 + 28 = 98 bytes**. `ssh/mod.rs:38–81` requires
  `path bytes + 18 ≤ 104`, so at most **86**. The directory is already
  canonical. `control_socket` returns `None`. Both adding the options and
  issuing `-O exit` are conditional on that same function
  (`machine_share/owner.rs:148–201`, `machine_share/exit.rs:85–89`).
- Trace: daemon `scratch/live.rs:85–89`, keys `files.rs:113–119`, daemon
  `service/{mod.rs:76–82,408–417,temp.rs:14–42}`, `primitives.rs:5–13`,
  `registration/{temp.rs:37–44,mod.rs:161,184–205}`. Engine
  `assembly/{config.rs:113–121,remote/mod.rs:65,119}` keeps that temp.
  `daemon_lane/{factory.rs:197–212,pool.rs:32–45,host.rs:71–80}` and
  `pool_router/options.rs:65–80` pass it through the share to launch.
  The helper test `squeal-remote/tests/remote/ssh.rs:59–74` uses `/tmp`
  for success, not this layout. The [292 review](../reviews/wave-9.5a.md)
  documented declining long paths, not losing sharing on every normal
  registration.

**Inferred, R6 vs S.** This is a concrete difference under
[026 D8.1](../../026-tiered-and-cloud-execution/spec.md), [029 D3](../../029-proxmox-remote-provider/spec.md)
and [032 D15](../spec.md#d15-which-differences-matter-2026-12-13).
026 requires sharing. 029 requires closing an existing master on loss,
not killing guest processes. Here Squeal creates no master to close.
Absent independent SSH configuration, lanes can now have separate TCP
connections, timeout clocks and sshd processes. Loss of one need not break
its sibling. Two server sockets fit this, but neither effective client
options nor the failed client's exit reason were recorded. S's options do
not prove an actual shared connection either. Even a single master can lose
its path to the server with both channels open. In either build a client
can give up during a blackhole without delivering teardown. A silent
server can keep the old pipes open after connectivity returns. A new
connection does not send Close on old channels. No causal comparison of
survival rate, duration or trigger follows. This is a difference from S,
not evidence that the sixth stamp introduced it.

## Which clock stops what?

**Read in source code, R6 and S.** Both transports budget 120 s for ordinary
calls, 300 s for Start, 60 s for Cancel, 30 s for Close and another 30 s
for local exit or pump completion. During Run the **host sends** alive every 7.5 s; the
client allows 30 s without life, also bounding total time by timeout +
300 s or file progress by 1,800 s without a timeout. No reverse idle pulse.
`connect/{mod.rs:89–102,run.rs:18–42,channel.rs:29–50,250–283}`;
S `remote/connect.ts:81–92`, `proxy.ts:75–82,244–279,307–321`.

- R6 also has an outer routed discovery deadline: 30 s by default for
  invalidate, 300 s for `testFiles`, including queue time. A listing can
  fail before an SSH timeout. No such cause was captured in this drop.
  Engine `assembly/{mod.rs:94,drive.rs:267–274,scan.rs:90–112,remote/discover.rs:22–44,69–110,182–208}`.
- S drops pending replies and kills the **local ssh child**, skipping Close
  on a lost connection (`connection.ts:216–229`, `channel.ts:190–218`).
  R6 rejects sends on loss. Its pump can finish after local EOF or broken
  pipe plus 200 ms even without exit status. Drop targets the local leader
  with TERM, then KILL after 50 ms, then up to 250 ms before deferred reap
  (`connect/{pump.rs:96–168,exit.rs:36–50,channel.rs:192–200}`, `ssh/process.rs:58–79`).
- [476](../tasks/beta-7.md#476-close-after-observed-runner-loss) permits
  retirement of an idle, exclusively owned, published, not previously
  closed session only on a first loss with earlier local child status and
  pump completion. It does not skip a deliverable Close. The drop's old
  sessions had already been replaced before stop. Ordinary lane loss
  removes the session, attempts close and reports loss to the share;
  a new connect does not wait for guest death (`lane/sleep.rs:20–50`,
  `connect/channel.rs:124–133,250–283`, `lane/lifecycle.rs:141–175,235–272`;
  S `remote/lane.ts:569–585`). Pool release can log close errors and
  continue (`daemon_lane/pool.rs:207–218`). As [475](beta-7-offline-stop.md)
  distinguishes, a stop mark, owner outcome and provider release are
  separate. None proves guest exit.

**Read in official docs, 021/026/029 and 433 R6.** [021 D6–7, D13, D20.5](../../021-remote-store-and-execution/spec.md)
require shutdown on Close or input end. Lost work is incomplete, checks
unknown. There is no packet-loss-to-exit deadline. Neither local
`hostIdleMinutes` nor the 60 s lane rule reaps disconnected remote hosts.
026 D7, D15 and D20 separate
provider sleep, registry detach and bound recovery. Idle sleep defaults to
5 minutes with `sleepOnIdle`, otherwise off. Bound loss does not walk the
stack for a spare (D20.6). Static SSH release is a no-op. Command release
is an optional hook (30 s default). 029 D7 Proxmox daemon exit asks for
sleep, which can preserve state; removal is different.
Its 15 × 3 ServerAlive settings target client detection (~45 s), not guest
reaping. R6 reports the same client values from a command fixture, not a
Proxmox connection or measured expiry. Fixture `ClientAliveInterval 0`,
`ChannelTimeout none`, TCP keepalive 7200 s / 75 s / 9 probes and ~111
minutes remaining in the sample establish no observed end time.

## What the old host could still do

**Read in source code, R6 and S.** Different entry points (R6
`src/cli/runner-host-index.ts`, S `src/cli/index.ts` and `main.ts:522`)
call unchanged `src/cli/runner-host.ts:31–97` and `host.ts:136–163,343–389,419–459`.
S's entry ignores stdout EPIPE; R6's dedicated entry lacks that handler.
No broken output pipe was established. Close or input end starts abort,
admission cleanup and a 5 s adapter-close race; only after serving returns
is the 500 ms exit timer armed. No scheduling loop, store writer or way to
pull a replacement's requests. Replies go to the original pipe only.
Vitest uses `watch: false` (`src/runners/vitest/adapter.ts:260`). An
already delivered frame, adapter work or spawned test is different:
nothing here revokes filesystem access on a client timeout.

- **Same worktree:** tree path is independent of bundle or connection
  (here host name + local root, not a repository or slot override;
  `connect/paths.rs:12–46`, S `remote/connect.ts:167–200`). Reattach sends
  the worktree ID, not a session epoch (`connect/session.rs:128–144`, S
  `remote/connect.ts:451–462`). `remote/tree-owner.ts:79–142,214–224`
  deliberately reuses the same mark for sibling hosts and reconnects.
  Neither stop mark nor fixture release rotates it. Even a buffered
  invalidate carrying a write could pass that check, replace files and
  save `files.json`. Tests can write artifacts. Live PIDs can preserve
  run directories and delay takeover of locks they actually hold
  (`remote/tree-host.ts:305–317`, `remote/tree-lock.ts:34–45,103–107,137–146`).
  No such effects were observed.
- **Different owner on a reused repository or slot tree:** `owner.lock`
  serializes handovers, not runs or writes. A taking record and fresh
  mark invalidate the old hold even across A → B → A. Guarded writes,
  setup, install and runs check before entry; a run checks again after
  reading proof. A failed check gives `HostEnds`, not rollback. The
  install lock serializes installs only. See `remote/tree-host.ts:149–171,228–317`,
  `host.ts:249–327`, [026-96's explicit in-flight limits](../../026-tiered-and-cloud-execution/research/remote-tree-owner.md#what-stays-outside-this-row).
  These checks do not revoke OS access or stop test children.
- **Allocation and results:** 60 s lease heartbeats and 10 min expiry for
  unknown/foreign holders govern claims, not guest access (`lease/clock.rs:11–12,90–99`,
  S `remote/lease.ts:118–133`). A guest admission grant expires unclaimed
  in 30 s; a claimed permit lasts through its run (`remote/admission.ts:82–114`,
  `host.ts:231–246`). Neither is a tree fence. New replies must pass
  environment and per-file proof checks (`lane/attempt.rs:75–104`,
  `lane/proof.rs:90–152`, 021 D11). Both clients can retry an eligible
  non-timeout drop once under `not-run` (`lane/placement.rs:149–186`, S
  `remote/lane.ts:1360–1395`). Proof does not rule out transient changes
  between reads. A retry could repeat side effects. None proved here.

## Narrow controls and remaining cost

**Inferred, R6 vs S.** Native transport owns the socket-path discrepancy.
The cheapest regression check needs no guest: carry a real registration
layout through publish and loss, checking one short, private, scoped path
for both channels and matching master cleanup. Preserve target precedence
and isolation. Separately, a guest operator's dead-client detection can
limit idle retention, not guarantee safe reuse. A product guarantee needs
the runner-host and transport owners to detect loss independently of EOF
and confirm that exact session and its children stopped, or isolate them
before reuse. No blanket kill
by tree, user or PID, no timeout on ordinary quiet hosts. A new wire
contract falls under 032 D3, with prior approval for breaking changes.

If authorized later, compare one matched two-runner drop per build,
requiring actual remote readiness and recording effective sharing, client
exit, server writers, Close/EOF and original PID identities through release.
A separate gated in-flight write with an attributable marker across reuse
would test side effects. An idle repeat cannot answer that question. No
new runs or changes to settings were made.
