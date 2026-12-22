# 032-505: what expired on serial Darwin?

**Keep both jobs failed. Locate the first missing proof before choosing a repair.**
The two short waits share a startup cap, not necessarily a bottleneck.
The six-second wait likely got past startup. No sixth pacing change follows
from these logs.

Static reading only, 2026-12-22. [Brief](../tasks/beta-7.md#505-serial-darwin-refresh-failures)
at `ac57626606`. Source throughout: `git show b20115f15d:<path>` with
`GIT_NO_REPLACE_OBJECTS=1`. Under `rust/crates/`, C = `squeal-cli/src/status_wait`,
T = `squeal-cli/tests/status_wait`, D = `squeal-daemon/src`, E =
`squeal-engine/src/assembly`. Times in ms. No rerun or probe.

## What the relays prove

**Read in source code, R8.** `T/relay.rs:34–78,109–144,171–197,216–280`,
`T/relay/transport.rs:13–28,55–129`. Each connection gets its own threads.
After the upstream greeting, `at` dates a complete client frame **before**
the rule sleeps. Only a successful upstream `write_all` sets `forwarded`.
That unblocks the reply reader. The relay keeps the upstream request
side open until client EOF. `took` ends after a full reply, before writing
it to the CLI. `written` requires the full client write, not CLI acceptance.
`MOVED` means the relay wrote an altered proof, not a natural change.

**Inferred, R7/R8.** Both tests drain after reap. `open EXPIRED` plus
`first relay error: None` means forwarded, no reply frame, no client write.
`EXPIRED` checks envelope index 4 at inspection. Here upstream EOF before
the first reply byte also passed the expiry check when handled. An EOF
handled before expiry or a partial frame would log an error. A broken
client pipe after a reply would have a duration. This does **not** date forwarding,
EOF or client timeout, or prove daemon dispatch. The client encodes an
absolute Unix-ms expiry before connecting. The desk can reject an already
expired packet at decode or drop even a completed operation at its final
deadline check. The client checks again after parsing. See D `socket/`:
`client.rs:51–74,127–164`, `message.rs:146–154,269–295`, `desk.rs:159–223`.

## Which gates failed?

**Verified by experiment (retained macOS 26 jobs only).** [R7](https://github.com/hearsay-tools/squeal/actions/runs/51032180727/job/157558746321)
`a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515`, lines 1618–1673;
[serial R8](https://github.com/hearsay-tools/squeal/actions/runs/51054198676/job/157633695681)
`b20115f15dd4ced4b2f3acc513bb041ed8b76a44`, lines 1619–1675.
Each CLI target: 349 passed, 3 failed, 3 ignored. All six failures:
exit 3, `timeout/unsynced`, `result:none`. No false pass. Relay times
are receipt + duration, not CLI elapsed time. Direct 1950/2500, late,
crossing, moving and rekey controls passed in both jobs.

**Read in source code, R7→R8.** `git diff --name-only a9ea7ce872 b20115f15d`
lists the Rust workflow, R7 review and two installer test files. No Rust
source or test changed. The new failure is a new observation.

| Question | R7 | R8 (`--test-threads=1`) |
|---|---|---|
| Boundary 1950/2500, `T/boundary.rs:184`: enough time after movement? | Stats 24+1. Refresh 29 expired, 1727+632. Release 2083.9. Readers 2364+48. Pending 2424+15, pass 2450+1. Plain 2454 expired. Waited 2517. | Stats 22+0. Refresh 30 expired, 1782+611. Release 2079.5. Readers 2397+46. Pending 2454+0, pass 2464+0. Plain 2474 expired. Waited 2518. |
| Movement 600/900, `T/movement.rs:60`: did the artificial change run? | Stats 27, only Refresh 38 expired. No pair. Waited 961. | Stats 17+1, only Refresh 29 expired. No pair. Waited 905. |
| Direct, `T/pace.rs:105–128,184–208`: same failure? | No. After the late negative, 200/900 returned 3 at 902 despite a current pass (`:206`). No publication timing. Six-second test passed. | 200/900 test passed. Six-second timeout expected, but reason `unsynced` not `pending` at 6009 (`:117`). No read-cap or final pass assertion reached. |

**Inferred, R8.** The CLI starts its clock before Stats, logged at <23
on the relay clock. Its cutoff was therefore <2523. Even starting plain
at proof receipt (2464) plus the 70 rule cannot fit. Actual forwarding
was no earlier than 2544. The 10 between proof and plain is already
shorter than the ordinary 30 minimum pause. R7's 2454 + 70 against a
cutoff <2525 leaves under 1, not proof of the same crossing. The
pass-count observer first saw growth at 2497.3 (R7: 2449.9), not the
exact key's commit time. The differing
checkpoints themselves invalidate the read. The final snapshot can show
`down` without a checkpoint heartbeat despite the pinned connection
(C `snapshot.rs:11–30`, `squeal-status/src/snapshot.rs:79–96`).

## Where can 1752 ms go?

**Read in source code, R8.** C `mod.rs:89–175,198–235,293–333`,
`wake.rs:10–26`, `live.rs:23–123`, `pace.rs:81–134`. Ping and Stats pin
the server and registration. No remote summary, even locally, gives
`None`, not `Some(false)` (`squeal-sections/src/remote.rs:9–17`). To
recheck possible dormancy, the first pass gets `min(end, now+750)`.
That same bound covers its later RPCs. An awake remote skips this cap.
A failed call leaves `refreshed=false`. The CLI still reads selection and
a separate snapshot, without readers or a checkpoint pair. Missing proof
is not movement. Absent a wake, ordinary pacing applies before **another
Refresh** with the remaining wait. Only success switches to plain Status.
The successful path is observation, non-directory reader queries, selection,
optional phase pages, before checkpoint, snapshot, proof checkpoint and
finally the store marker check. The 46 reader call was not the before cut.

**Inferred, R8.** The 30→1782 gap is start-to-start. Without a plain
sample the reserve is `min(1000, max(pass+30, left/2))` here. For 760
spent including 750 in the call and 1730 left, sleep 865 (C
`pace_final_tests.rs:143–148`). That illustrative 1625 leaves 127 of
1752 unallocated. These are not measurements. Store reads, client return,
wake slip, next connection/greeting and scheduling before frame receipt
are unlogged; changing pass cost also changes sleep. The second call
spans about 298 before release and 314 after, not 611 of post-release
work. Earlier retry alone could still hit the same held runner.

**Read in source code, R8.** The real path behind the fixture:

1. Stats reads registry observations. Status(false) reads the last
   observation. Refresh(false) checks registration before and after the
   operation, sends to a bounded mailbox and waits within the deadline.
   One root owner takes one call between engine steps, polls the journal
   and then tries to finish its one outstanding refresh. A competing
   refresh can be refused, not queued behind it indefinitely. Expiry
   abandons confirmation, not the test or all reconciliation work
   (D `service/mod.rs:112–125,140–153,218–270`, `registration/handle.rs:119,201–217,258–315`,
   `registration/drive.rs:73–161,245–326`, `registration/drive/refresh.rs:12–55,116–165`).
2. Boundary warms local node:test, primes for 100 and waits for actual
   body entry. The body checks the external gate every 20. Only plain
   Status gets 70. Claims commit before host dispatch. The JS adapter
   awaits a process pool, one `node --test` per file. Release is not
   consumption, process exit, report or storage (T `pace.rs:25–73,96–100`,
   `boundary.rs:28–91,172–188`, `squeal-cli/tests/daemon/mod.rs:252–263`,
   D `registration/drive/claims.rs:13–57`, E `run/claims.rs:47–80`,
   `src/runners/node-test/{adapter-project.ts:194–227,run/run.ts:134–206}`).
3. Without a busy explicit checkpoint join, a running local flight
   prevents the comparison shortcut. Reconcile requests a full watch
   pass and dirties the engine. It still polls the run and stages disk
   changes, but returns before discovery while this shared adapter is
   active. Only Vitest has the separate session here. After the report,
   discovery can list files, read environment and closures, fence disk,
   key and acknowledge inventory **before** completion checks and result
   commit (E `mod.rs:304–313`, `run/launch.rs:90–112`, `run/poll.rs:43–94`,
   `drive.rs:101–149,155–232,248–325`, `scan.rs:162–285`, `writer.rs:176–205`,
   `complete.rs:77–101,214–252`, D `journal/batch.rs:174–198`). Both second
   replies show ready, running, not executing. Unlike hook `Fresh`, this
   Refresh can return in that interval. Checkpoint then counts unknown
   until ready with no flight or an executing one (E `status.rs:95–119`,
   D `registration/analysis/checkpoint.rs:218–245`).
4. Movement instead settles `x` first. Every Refresh sleeps 600 before
   forwarding, leaving at most about 150 of the probe, not 300. Only the
   second plain checkpoint for a pass starting before 300 is flipped.
   If the probe ran to its cap, at most 150 of 900 remained. No further
   600 delay could fit. No second frame does not exclude a client attempt.
   An idle, complete local JS inventory can compare configuration, install,
   executable and disk including Git status without relisting; drift or
   ineligibility can force reconciliation. Neither branch is logged
   (T `movement.rs:16–38,48–75,139–149`, E `confirm.rs:7–36,94–145`,
   `quiet.rs:177–197`, `../listing/git.rs:119–134`). No held body required.

## Why six seconds is different

**Read in source code, R8.** No relay or primer (`T/pace.rs:105–128`).
Twelve new files after warmup stay gated until reap. `.` skips reader
queries and promotes nothing. The last pass supplies the answer, not the last *successful*
pass. For a directory, `complete:false` with `unlisted:false` means
`!synced`. This outranks pending under [011 C15](../../011-core/spec.md).
The other unsynced branch for an unexplained failure cannot explain these
counts (C `named.rs:20–25,116–136,151–165`, `selection.rs:91–141`,
`ask.rs:65–91`, `mod.rs:209–235,307–333`).

**Inferred, R8.** Revision 1: `x` current pass, four pending with reason
`running` (claims, not proof of body entry), eight with literal `pending`.
The latter have **no stored key phase**. A pending check tally could also
classify them pending, but these files are new with no prior results
expected. The normal explanation is a successful live queued/running
overlay at matching keys and revision. That requires an earlier or same-pass
successful Refresh, a ready observation and a successful phase page in
this pass (C `details.rs:51–56`, `selection.rs:49–81,210–228`,
`phases.rs:25–87`, `mod.rs:142–175`, `squeal-states/src/states.rs:107–121`).

**Inferred, R8.** Example, not a timing reconstruction: a synced pending
plain pass costing 10 with 59 left admits another after 30. With 29 left the
page could complete but the snapshot could exhaust the proof budget.
Missing either checkpoint makes `still=None`. A changed pair or revision,
rejected counts, problem or unsatisfiable flag, row mismatch or failed
marker read/comparison also prevents sync. No per-pass trace distinguishes
these or establishes prior sync. The assertion printed only selection,
not stderr. Even the presence of `slowStatusCall` is unverified.

## Decision and smallest discriminating evidence

**Inferred, R8.** [488](beta-7-status-deadline.md) saw R6 movement reach
the flip and boundary never start plain. [489](../tasks/beta-7.md#489-bounded-final-read)
bought admission, not completion; [490](beta-7-r7-challenge.md) explains
why earlier can also miss publication. Serial scheduling did not remove
the two failures. The delays and gate are artificial. The startup cap,
owner, adapter, journal and proof costs apply to real named waits too.
No single pre-poll cause is established. If authorized,
retain one failed wait's relative times: budget at actual forward, daemon
decode/admission and comparison vs dirty/active, runner terminal and
inventory/result acknowledgements, CLI return, planned/actual pause and
first failed proof condition per pass. For six seconds first ask whether
an earlier synced pass became unsynced **after** successful paging. That
would rule out a startup-only explanation. Expired on arrival rules out
owner service for that call. Prompt idle admission with slow disk comparison
would rule out waiting for an active adapter.

**Inferred, R8.** If blocked on unchanged active JS, investigate only the
registration owner's existing fenced comparison eligibility. This costs
another disk comparison and risks stale reuse on edits. Require full
fallback on drift, withdrawal or uncertain identity. If the injected delay
alone consumes the budget, isolate the planner question in deterministic
coverage, without replacing the live gate. If only a late pass loses proof,
examine admission in `Pace`, not cached success or a second retry loop.
Keep startup wake, promotion, snapshots, fresh pairs, original deadlines,
10 ms wake floor, one immediate recheck, ordinary cadence, 8/44 start and
20-read caps, late/crossing, moving, rekey and direct controls. No repair
or release authorized. TypeScript uses a separate deadline store read
(`src/cli/wait/wait.ts:267–302`, `presence.ts:25–35`). No matched TS run
or TS defect established. Keep these Rust failures distinct under D13/D15.
