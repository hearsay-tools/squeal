# R6 remote admission and fallback (032-358)

Researcher, 2026-12-21. Topic: `research/README.md`, "R6 remote admission (032-358)". Compared:
TypeScript `squeal--v0.1.812` (`ace84ed8f3`) and Rust R5 `ac1358675531`. HEAD `4098dbc88a`
differs from R5 in these paths only in `squeal-scheduler/src/capacity/mod.rs`, the 032-353 waiter
change, which does not touch the handoff. `src/` has no change since 0.1.812 in the TypeScript files
cited. Source first. One synthetic scheduler-only probe ran on one disposable default Boat sandbox
for about 3 minutes; the sandbox is deleted. No live provider, product edit, benchmark or CI.

**Verdict.** Do not add a local gate in front of remote work. Remote admission is already 0.1.812's:
the destination runs the TypeScript runner host and its pool. All-remote tiers already skip local
admission. The gaps are in one local seam, the fallback permit (`ReturnPermit` →
`capacity::Permit`), plus one wrong kind flag on slow and group runs. Fix those, then let 032-357's
host pool plug in at that seam and at `Turn::offer`.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Who admits remote work on the destination? | The TS `runner-host` from the copied bundle, through `createHostAdmission(machinePool(root))`: the remote user's cross-process pool, D18 ceiling and floor. As in 0.1.812. | read in source code |
| 2 | Does remote work take local permits? | No for all-remote backlog, turn, batch, slow and group tiers, and none while away. TS still charges remote edits (`unleasedCpu`) and remote slow and group tiers (local slow lease). Rust matches D16 here, not 0.1.812. | read in source code |
| 3 | Does local fallback reacquire local permits, once? | Yes. It pays once: `back` replaces the slot, never adds to it. Three defects: G1 to G3 below. | verified by experiment |
| 4 | Does `not-run` ever fall back? | No. `Lane::instead` runs here only under `local`. Ignored-input placement and the Git guard rerun here under both policies, as in TS. | read in source code |
| 5 | Is the kind the destination sees right? | Backlog and turn: background. Edit and batch: checkpoint. **Slow and group: background in Rust, checkpoint in TS (G4).** | read in source code |
| 6 | Cancellation, denied grant, lost connection, rejoin | Parity: polling every 2 s, give-back by token, a late grant returned, exit ends the wait. A lost connection is down plus `instead`, with one reconnect under `not-run`. After an outage, `heals_on_recovery` and placement refresh requeue the files. | read in source code |
| 7 | Rust APIs with no shipping caller | `squeal-remote/src/admission.rs` `MachinePool` and `HostAdmission`: callers only in `squeal-remote/tests/remote/lane/mod.rs:24,97`. Local capacity is clone-local only: no per-user pool across processes and no CPU ceiling (032-357's scope). | read in source code |

## Paths, side by side

| Case | 0.1.812 | Rust R5 |
|---|---|---|
| All-remote backlog or turn | `tier-start.ts` `startsRemote`: no `take`; `TierPermits.away(widest)` | `width.rs:132-141` `Allocation::Remote`, no offer; `capacity/mod.rs:235` charges nothing |
| Mixed tier | Local lease for the whole tier; here first; `admitRun` calls `permits.away()` before the remote part | Same: `Local(n)`; `placement.rs` runs the local part first, then `submit.rs:76` `away()` |
| Promoted batch | Edit routing; all-remote skips local; fallback reacquires as checkpoint | `width.rs:69-100`: Remote prefix, else an urgent `Kind::Batch` offer; fallback through `back()` |
| Edit | No permits; on fallback runs at once | `Unleased`, but carries a permit (every routed dispatch); `away()` drops the charge; fallback waits (G1) |
| Slow or group remote | Local slow lease held; destination ask `checkpoint` | Skips local (`groups.rs:241`); destination ask background (G4) |
| Beside tier | No permits | Routed with `handoff = None` (`routed.rs:127`). Parity. |
| Remote grant sizing | `remoteGrant`, recorded for background or permitted runs; `grant ?? backlogSize` | `fit(files, remote.unwrap_or(backlog_size))`, parity; but the grant is recorded for every permitted run, edits included (G5) |

## Gaps, with exact callers

Every routed dispatch gets `run.permits = ReturnPermit(h.flight())`
(`squeal-engine/src/assembly/host/routed.rs:221`). `Lane::local`
(`squeal-remote/src/lane/placement.rs:66`) calls `back()` on **every** local leg, whether or not the
run went away. `ReturnPermit::back` (`routed.rs:24-33`) reads `want` from `options.workers` and polls
`Permit::back` every 10 ms. `Permit::move_to` (`squeal-scheduler/src/capacity/handoff.rs:45-66`)
takes the slot out (`mem::take`). It keeps an unleased charge if one is left; otherwise it sets
`local = want.min(free)`.

- **G1. Edit and unleased fallback waits behind background.** `away()` zeroed the unleased charge,
  so `back()` must find free local slots. Probe P1: limit 2, an edit's Unleased(2) tier went remote,
  a peer backlog reserved 2, the fallback's `back(2)` gave `Some(0)`, a wait. It gave `Some(2)` once
  the peer released. In TS the edit carries no permits (`lane.ts` `runLocal`: `permits === undefined`)
  and runs at once. This applies only with `edit` in the remote lanes, or to an Unleased batch.
  Severity: priority work queued behind background work.
- **G2. An admitted local tier is admitted again.** A `Local(n)` leg that never went away (all files
  here, the repository part, lanes without this tier, or the remote down under `local`) calls
  `back(n)` against current free slots. Probe P2: limit 4, a backlog `Local(4)` tier, then a peer
  edit Unleased(4). `back(4)` gave `Some(0)`, and usage went from `local 4` to `local 0`: the tier
  lost its grant and polls outside the waiter queue. TS returns the held lease (`TierPermits.back`:
  `#gaveBack === null`). The window runs from the turn's `finish` to `Lane::local`, including
  `refresh_git_with` and a `ready()` wait. Every routed backlog, turn and slow `Local` tier passes
  through it.
- **G3. Fallback width comes from the remote.** `launch.rs:62` sets `workers` to the remote grant
  (`Remote(Some(n))`) or `files.len()`. `back()` takes `want.min(free)` with no `least`. Probe P3: a
  `Remote(Some(8))` tier of files whose runner width is 2, local limit 4: `back(8)` took all 4 slots.
  TS asks `widest(traits, files)` with `least` (`tiers.ts` `tierPermits`, `local-permits.ts`).
- **G4. Slow and group runs ask under the remote's background ceiling.** `launch.rs:134` inserts
  `background: !promoted`, which is true for `Kind::Slow`. `submit.rs:53` then sends no kind, which
  the TS host reads as backlog. In 0.1.812 a slow or group run has no `background` and asks
  `checkpoint` (`admission.ts` `AdmitAsk.kind` comment, `admitRun`). Routing is unaffected:
  `remote_tier_of` reads the `slow:`/`group:` prefix first. This applies only with `slow` or `group`
  in the remote lanes.
- **G5. Edit grants size the backlog.** `submit.rs:90` records the grant when
  `background || run.permits.is_some()`. Permits are always present, so an edit's checkpoint grant
  overwrites `remote_grant()`, which sizes the next remote backlog tier. TS records it for background
  or permitted runs, and edits have no permits. Low severity: sizing only, and only with `edit`
  lanes.
- **G6. No waiter position on fallback (inferred).** `back()` neither joins nor keeps
  `State.waiting`. A polling fallback can take free slots ahead of queued urgent waiters, and
  offers can pass it. TS `back()` waits as a marked waiter (`waitRefused`).

Not gaps: not-run (Q4), cancellation inside `back()` (`ReturnPermit` exits on cancel, stop or
shutdown and charges nothing), a late fallback after ack (`back` gives `None`; covered by
`capacity.rs` `remote_releases_and_reacquires_a_local_slot_until_terminal_ack`), and pays once.

## Recommendation and ownership

Smallest slices, disjoint files. The parent owns `@scheduler` and `@hooks`.

1. **Scheduler handoff** (`squeal-scheduler/src/capacity/handoff.rs`, `tests/capacity.rs` or a new
   `tests/capacity/handoff.rs`). `Permit` records what `away()` gave back, as TS `#gaveBack` does.
   `back()` before `away()` returns the held width and touches nothing (G2). Back from an unleased
   charge restores it unleased, with no wait (G1). Back from local takes `want` with a `least` floor
   and joins the waiter order (G3 floor, G6). The API change is `back(want, least)`.
2. **Engine dispatch** (`squeal-engine/src/assembly/run/launch.rs`, `host/routed.rs` and its
   `tests.rs`). Set `background` only for `Backlog | Turn` (G4). Pass the local runner width
   (`Work::width` over the tier's files) and `least` to `ReturnPermit`, not the remote grant (G3).
3. **Lane grant** (`squeal-remote/src/lane/submit.rs`): record the grant for background runs only
   (G5). Optional.

032-357's host pool attaches at `Permit::back` and `Turn::offer` only. Nothing goes in
`squeal-remote`, and `MachinePool` stays test-only.

## Deterministic tests, no private hosts

- Scheduler, pure API (the P1 to P3 shapes, inverted to the fixed behaviour): an edit fallback under
  saturation runs at its unleased width at once. `back(n)` before `away()` returns `Some(n)` with
  usage unchanged. A fallback under saturation waits as a waiter, never below `least`, and pays once.
  Cancel while waiting leaves no charge. A late fallback after ack gives `None`.
- Engine, the existing fake-SSH harness (`squeal-engine/tests/assembly/remote/routing.rs` with
  `with_capacity`, `peer.cjs`; `wait-admission` makes `admit` refuse; requires `SQUEAL_NODE`):
  1. Local saturated by a peer registration, remote idle: a remote backlog tier completes with local
     usage unchanged.
  2. Remote refusing, local idle: the tier waits for the remote, runs nothing here, and cancel gives
     the grant back by token.
  3. Lost under `local` with local saturated: the fallback waits, then runs at local width (the
     probe file `local` records it).
  4. Lost under `not-run` with local idle: nothing runs here.
  5. Slow and group lanes: `peer.cjs` logs `kind: "checkpoint"` (needs one log line in `admit`).
  6. An edit fallback runs while a peer holds every slot.

## Probe (throwaway, not committed)

A temporary workspace held `squeal-scheduler` and `squeal-json` at R5 with
`tests/probe_r6.rs`, which calls only `capacity::{Capacity, Handoff, Permit}` and `Scheduler`. It
ran on one default Boat sandbox under Rust 1.100.1 with
`cargo test -p squeal-scheduler --test probe_r6 -- --nocapture`. Output, verbatim:

```text
P1 edit allocation Unleased
P1 usage while remote Usage { local: 0, reserved: 0, unleased: 0 }
P1 edit fallback back(2) with peer backlog holding = Some(0) (Some(0) = wait)
P1 after peer released back(2) = Some(2); usage Usage { local: 2, reserved: 0, unleased: 0 }
P2 backlog allocation Local(4), usage Usage { local: 4, reserved: 0, unleased: 0 }
P2 after peer edit Unleased: usage Usage { local: 4, reserved: 0, unleased: 4 }
P2 admitted tier back(4) = Some(0); usage Usage { local: 0, reserved: 0, unleased: 4 }
P3 allocation Remote(Some(8)) files 6 usage Usage { local: 0, reserved: 0, unleased: 0 }
P3 fallback back(8) = Some(4); usage Usage { local: 4, reserved: 0, unleased: 0 } (runner width 2)
test result: ok. 3 passed; 0 failed
```

The probe shows the scheduler half of each gap. That the engine reaches it is read in source: the
`routed.rs:221` and `placement.rs:66` callers. No engine or live-remote run was made.

## Open questions

1. G1 and G4 only matter with `edit`, `slow` or `group` in the remote lanes. How many users set
   them is not determined: no telemetry source.
2. Should remote slow and group runs keep skipping local admission? Rust does, and that matches D16.
   0.1.812 holds a local slow lease. This needs a decision, since it changes local load against
   0.1.812.
3. The size of G2's window in practice is not measured. It depends on `refresh_git_with` and
   `ready()` latency.

## Sources

TypeScript at `squeal--v0.1.812`: `src/core/runner-host/remote/admission.ts`, `lane.ts` (runLocal,
admittedRun, traits), `lane-tiers.ts`, `src/core/scheduler/{tier-start,tiers,local-permits,tier-pick}.ts`,
`placement/placement.ts`, `src/cli/runner-host.ts:89-90`. Rust at R5: `squeal-scheduler/src/{width,groups}.rs`,
`capacity/{mod,handoff}.rs`, `capacity/NOTES.md`; `squeal-remote/src/{admission.rs,lane/{submit,placement,outcome,settle,mod}.rs}`,
`connect/{mod,paths}.rs`, `daemon_lane/runner.rs`; `squeal-engine/src/assembly/{host/routed.rs,run/launch.rs,run/claims.rs,run.rs,remote/mod.rs,plan.rs}`;
`squeal-daemon/src/registration/remote/startup.rs`. Specs: 032 D16, 021 D18 (amended 2026-12-07, 2026-12-12), 011 C10.
