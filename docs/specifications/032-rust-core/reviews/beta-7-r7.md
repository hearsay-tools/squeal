# Beta.7 candidate 7: independent review (032-432)

**FAIL `a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515`. Three gate blockers: four failed CI
tests and a failed measurement.** Darwin still misses positive waits. Exact Node 22 CI
refused a required installer switch. The separate TS size-l measurement also timed
out. None is waived. No evidence here of a stale positive verdict or an unsafe signal.
Stop under 57743. Do not retry green, widen budgets, publish or start another
correction.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. Checklist from
`603adcef1020164f2d56ea15388f2922c180fd76`, not the test target. Local Git objects in
a fresh Linux x64 Boat without inherited environment, snapshots or monitoring.
Disposable roots, HOME, XDG and temp. In the actual test checkout:

```text
$ git rev-parse HEAD
 a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515
$ git write-tree
 f74bbb85001c01c1b6d1ac96e3139947883f41c9
$ git status --short
 [empty]
$ pnpm install --frozen-lockfile
 Done in 3.2s using pnpm v12.15.0
$ pnpm run lint
 Checked 5553 files in 5s. No fixes applied.
 Found 3 warnings.
 Found 2 infos.
$ pnpm run typecheck && pnpm run build && git diff --exit-code
 [0, no plugin drift]
```

Source repository `git diff --check 14073f2a77 a9ea7ce872` clean. Read the entire
five-file delta (+754/-20): review 6,
`squeal-cli/src/status_wait/{pace.rs,pace_tests.rs,pace_final_tests.rs,NOTES.md}`.
Only the planner ships. No second loop, CI, real test, installer, daemon, shim,
version, dependency, key or wire change. Compared reviewed R4 `6f326fb8652b`,
published beta.6 `6378196b52`, checkpoint `662076ccf435`, unstamped integration
`063c060692`, and the six verdicts:
[1](beta-7.md) `f5d84456cf`, [2](beta-7-r2.md) `112085c2a8`, [3](beta-7-r3.md)
`529546820a`, [4](beta-7-r4.md) `4cee595766`, [5](beta-7-r5.md) `af03e530a8`,
[6](beta-7-r6.md) `14073f2a77`. Applied 032 including D15 and amendments, ADR 0006,
[430](beta-7-early.md) and dispositions,
[validation](../research/beta-5-validation.md) and [beta.6](../tasks/beta-6.md). Both
older bases give the same Rust diff stat: 491 files, +60400/-1114. No carried waiver.
No TypeScript repair under D13.

Rust 1.100.1, under `rust/`: `cargo fmt --all -- --check`,
`cargo build --locked -p squeal-cli --bin squeal` and
`cargo clippy --locked -p squeal-daemon -p squeal-remote -p squeal-cli -p squeal-engine -p squeal-policy --features squeal-daemon/dev-harness --all-targets -- -D warnings`
exited 0. Focused `cargo test --locked -p squeal-<crate>` with matching compiled host,
`SQUEAL_NODE` primary 22.19.0 then 26.13.0, `SQUEAL_PEER_NODE` the other, daemon
`--features dev-harness`, process tests single-threaded. Counts are passes, not all
targets:

| Target and filters | 22 | 26 |
| --- | ---: | ---: |
| cli bin `update::active::recorded::tests`, then symlink TMPDIR | 4+4 | 4+4 |
| daemon lib `remote_retirement --ignored` | 2 | 2 |
| policy lib `refusal_tests` | 7 | 7 |
| cli bin `status_wait:: lifecycle::native` | 60 | 60 |
| cli integration `status_wait:: status_at::live update::removed` (3 ignored), then `status_wait::readers --ignored` | 64+3 | 64+3 |
| remote integration `agent37::node lane::{close,concurrent,lifecycle,peer} connect::transport::loss`, lib `connect::channel::tests` | 30+2 | 30+2 |
| daemon lib `stop_expiry driver::idle control::slow waiter_lock retirement_drops_certain --include-ignored`, hook_protocol `waiter_lock` | 96+8 | 96+8 |
| daemon hook_process `endings::slow history::idle fixture::start codex_quiet_and_interrupt history::arrival --ignored` | 21 | 21 |
| cli integration `daemon::restart::{waiter,handover} daemon::remote_walk update::{loaded,channel} remote::pools::native run::owed` | 31 | 31 |
| engine assembly `remote::routing ignored_seed owed recovery --include-ignored` | 88 | 88 |

`pnpm exec vitest run` with
`test/runner-host/remote/{providers/agent37-node,providers/bootstrap-node,package-manager,tree-install,connect-setup,lane-install,lane-setup,remote-setup}.test.ts`,
`test/cli/install-sh-{loaded-writers,native-stop}.test.ts`,
`test/version-sensitive.test.ts`, `test/bench/{bridge,settle}.test.ts`,
`test/code/pass/staged.test.ts`: **14 files, 129 passed per Node**. No routine full
suite. `squeal checks` here had zero files.
`squeal status --wait 60000 docs/specifications/032-rust-core/reviews/beta-7-r7.md`
exited 3 after 60 s: tests not listed, remote dormant, unknown selection, no affected
verdict. This is the docs checkout, not the pinned test tree.

Initial setup failed before checks: sourced `env` resolved the executable (126), then
the pack omitted the root tree (128). Used `./env`, supplied the tree and verified
identity before build. Extra scratch controls below are not changes to that tree.

## B1. Proven: 489 insufficient for the unchanged Darwin gate

Exact Rust `51032180727`, macos-26 job `157558746321`, lines 1618-1673: CLI **349
passed, 3 failed, 3 ignored**. Linux and ARM green per coordinator. No claim for
subsequent macOS targets. Under `rust/crates/squeal-cli/tests/status_wait/`, all three
report 3, timeout/unsynced, no verdict. A current passing `x.test.mjs` in the worktree
summary is not the required fresh named proof.

- `boundary.rs:184`, 1950/2500 with 70 ms plain delay. Stats 24+1 ms. Refresh at 29
  expired. Second 1727+632 spans release at 2083.919. Readers 2364+48. Checkpoint
  2424+15 pending, then 2450+1 pass. First observed stored 2449.935. Unlike
  [488](../research/beta-7-status-deadline.md), plain Status **started** at the relay
  at 2454 but expired. No completed plain call, let alone a full fresh pair. Waited
  2517. Spending the pause can buy admission without buying completion.
- `movement.rs:60`, 600/900. Stats 27, Refresh 38 expired, waited 961. **No moved
  pair**, not even a completed Refresh. Cannot attribute this failure to the pause
  after a moved cut. R6 reached that point. Neither relay reported a first error.
- `pace.rs:206`, late negative (1800/1500) got through its assertions. Short positive
  (200/900) returned 3 after 902 at revision 2. No corresponding publication or final
  read timing. R6's failed direct 1950/2500 now passed, without positive timing output
  in CI. The three reds are not the same three as R6.

The relay logs receipt before the injected delay. `EXPIRED` records forwarding and a
lapsed packet deadline at inspection, not daemon receipt time, the client's exact
cutoff or why the response did not complete. A current count is not a publication
timestamp for the selected key. No common cause established. 011 C6 and the release
gate require the positive cases too. If authorized, one bounded diagnostic task:
preserve each unchanged control, bracket publication, actual forward, reply, wake,
remaining budget and proof on Darwin. Separate lost RPC from late publication and
insufficient time for proof. No sixth repair, weaker success, fixture retiming or
deadline extension authorized.

## B2. Proven: exact full CI lacks the positive foreground drain

CI `51032297109`, dispatched once, Node 22 shard 5/6 job `157559162615` lines 2517-18,
3068-85: **4137 passed, 1 failed, 58 skipped**.
`test/cli/install-sh-rust.test.ts:906,916`: foreground TS daemon, relative `.` in a
linked worktree. `sh install.sh --native --version 0.2.0-beta.7 --pi --yes` listed the
linked root and PID 67733, then `squeal install: daemon list changed; retry`. About
2964 ms, not a drain timeout. Main-root case passed. Other five shards, 24 and 26
green per coordinator.

`install.sh:1442-46` refuses before signaling if rediscovery adds/changes an entry or
loses a still-live original. Correct to refuse drift. The positive test nevertheless
failed. `withWriter` waits for lock existence and finally kills its fixture. Neither
stable inventory nor clean exit follows from that. The bundled TS CLI is beta.7, not
literally 0.1.812. Relevant daemon logic matches. Per 497 (`9695f819d9`), even a fresh
empty tree can write cursors/deletes and asynchronously start a Code store writer. Its
arrival between inventories is **plausible**, not proven: the second inventory is
missing. No evidence that this is a TS defect, a misidentified relative root or a Rust
regression. Unchanged since R6. If separately authorized, capture both identity sets,
establish both writers ready and require both actually drain. Preserve the independent
changed-inventory refusal. No TS fix or blind installer retry.

## 489 against 488 and 490

Independent `rustc --edition 2024` driver, imported the two actual planners. Discovery
10 ms, wait 2500, base 60, Refresh then two identical plain passes (call 2 ms), both
pauses 1000 ms, only last evidence varied. Outputs in ms:

| Refresh | Left / whole plain | Cut | R6 | R7 |
| ---: | --- | --- | --- | --- |
| 400 | 50 / 20 | moved | End | 0 pause |
| 395 | 55 / 20 | moved | End | 0 |
| 290 | 80 / 60 | moved | 30 | 0 |
| 411 | 59 / 10 | pending | End | 30 |
| 260 | 110 / 60 | moved | 30 | 30 |

Last case matters: if another file moves and the selected one publishes 15 ms later,
don't unnecessarily spend the read too soon. Compared 240,192 first decisions
(wait/snapshot, three bases, 0-2501 left, eight costs and both movement states).
10,307 differences, all waits inside the last period. Only immediate moved reads or
newly fitting stable-budget pauses. Zero snapshot changes. Swept continuous movement,
constant costs 0-1000, first Refresh then plain, bases 60/120/600/1200. Max 8 passes
in 2500 and 40 in 20000, one immediate at most. Not a bound on arbitrary changing call
costs. Kept real moving (≤8 passes in 2500 ms, long read bound 2 × elapsed whole
seconds + 6) and long-pending (≤20 reads in 6 s) caps, not just model caps of 8/44.

`pace.rs` measures non-call work plus the last plain call. Until sampled, Refresh is a
fallback. The halfway reserve still applies, tightness uses base plus other work plus
**one** 60 ms allowance and 30 cushion, not one call per page. A 70+15 replacement
cannot fit in 65 even with no pause. The slow Refresh sequence preserves the chance at
425 and spends it at 45. `used_immediate` survives an intervening ordinary poll.
Repeated movement does not spin. Other gaps remain at least 30. The old 59/1 End
expectation changes to sleep 30. Below 30 remaining after sleep, require both whole
work and the 10 start floor (59/29 fits, 59/30 does not; 39/1 out, 40/1 in). Even one
ns under 10 rejected on wake. The simulator still checks gaps other than the single
permitted zero.

`status_wait/mod.rs` rechecks actual time. No extension of the original RPC or
acceptance budget, 750 ms snapshot, page cadence or reader policy. Explicit 9, 62 and
manual reader controls passed. Promotion is not reissued on a tail poll. Missing proof
is not movement. A moved pair earns a new cut, never a verdict from mismatched
checkpoints, revision or marker. [490](../research/beta-7-r7-challenge.md) is right
about the opportunity, not a guarantee of success. B1 settles sufficiency.

## Prior reds, including 481 and 484-486 against 487

R1/R2 platform build and strict lint failures and R3 policy compilation did not recur
before B1. Loaded stable writers, uninterrupted wakes and the two real replacement
cases are separate below. R4 store fixtures, parity and managed floor each need their
own evidence. R5 watcher and relay repairs are not enough to pass R6’s wait contracts.

- **484.** Direct primer alone is insufficient. Body entry, different running key,
  external release and consumption, read-only autocommit samples of that key through
  reap, negative sample start to positive finish, errors fatal. Linux `--nocapture` ms
  from entry (spawn / release / consumed by / absent / present by / reap / CLI
  waited): 22 `0.369 / 1952.048 / 1975.530 / 2054.586 / 2059.942 / 2106.989 / 2101`;
  26 `0.289 / 1950.745 / 1962.364 / 2029.531 / 2034.902 / 2079.610 / 2074`.
- Both relay paths restore blocking after forced inheritance before clone. Only EOF
  before byte one is a ping. Preserve first transport error and require complete
  forwarded request and successful write for an answered call. Late EOF or broken pipe
  on an expired call cannot count as success. Timeout evidence includes answered Stats
  and forwarded Refresh. The Linux late negatives can expire without a completed plain
  Status. Movement flips a real successful proof. Continuous movement must still get
  an answered delayed plain even for timeout. No blanket acceptance of a timeout, new
  delay or child time hidden by relay drain. R5's empty relay failure is not B1.
- **485.** Actual Darwin job enabled the isolated production-only frozen, scripts-off
  Parcel watcher 2.6.0 under the checkout Claude plugin. No root install or tsx to
  activate packing. Resolution at the CLI, subscribe/unsubscribe and PTY
  preconditions. 29 live and three removed-root cases passed. `status_at/mod.rs:13-48`
  thus selects the five TS comparisons (`live.rs:104,223,320`,
  `live/provenance.rs:14`, `live/regressions.rs:191`), not five separately logged
  subprocess proofs.
- `update/removed.rs:233-368` keeps tty input, consumes stderr through prompt and EOF,
  wrapper 0 and child 1 with exact
  `squeal update: daemon inventory changed; check again`. Four labels become five with
  the fourth active registration. Same server, PID, three original registrations and
  removed-root evidence. After refusal the **changed** inventory, listing, link and
  launcher remain unchanged. Successful rollback separately requires restored service
  and stop. Not a substitute for B2.
- **481.** Four shared blobs only in rename fixture, reducing `countMissing` work, not
  the 128 staged paths, two reads per turn, removal timing, final coverage or 5 s
  bound. R5 timeout before staging and subsequent closed DB do not show a torn switch.
  Independently added exact final NEW and counted reads in scratch:
  `pnpm exec vitest run test/code/pass/staged.test.ts -t 'removes a renamed'` OLD 25,
  NEW 1 on each. A negative filter alone would not prove NEW. First scratch setup
  without workspace linked dependencies triggered pnpm precheck and removed 13
  packages. Restored by frozen install (+13) during the 26 daemon lib selection. No
  tracked drift. Missing helper and hash imports prevented the extra check before a
  separate complete workspace. These are fixture errors, not extra candidate passes.
- **459/468/469.** Linux-only helpers guarded, private `mkfifo -m 600` retains both
  no-writer refusals and time bound. Canonicalizing the recorded-store fixture parent
  did not remove the alias, WAL or hash negatives. All four passed on Darwin and on
  Linux with both temp layouts. Real remote retirement still exercised before and
  after submission. Only after-submission disables unrelated complexity. Held Code
  with zero depth, single Main submission, sidecar and fence at depths one and two,
  unfinished owner and no coverage until release, then one fence and exact key. Before
  submission still Main only.
- **470/471.** [Managed](../research/beta-7-managed.md) and
  [pnpm](../research/beta-7-remote-pnpm.md).
  `git diff --exit-code ace84ed8f3 a9ea7ce872 -- plugins/codex plugins/codex-runtime plugins/antigravity`
  empty. Respectively identical 0.1.812 trees
  `eca88ae7bea6fbb1db6697c360e638c1b7d2de13`,
  `5d3ba88f874dc0b80363dec8cc8c36b01f605d37`,
  `6e3ef29e6582653832f042bb017b68e70c1f7168`. Evaluated the Node setup script from
  both CLI and ps for Claude, Pi and OpenCode. All six matched unbundled JS and the
  script in the compiled Rust binary.
- `node j/fresh.mjs` in scratch: separate seed HOME and fresh target HOME for each
  Node and each pnpm 12.15.0/12.30.1 pin. Matching Node returned without `.local`.
  Real checksum-verified fresh provisioning, no preexisting pnpm or pnpx. Yarn and
  yarnpkg present on Corepack 22, neither on 26. `createTreeHost.write/install` cold
  and warm roots installed locked `is-number@7.0.0`, exact pnpm version and unmodified
  lock, unchanged repeat skipped. Existing wrapper survived, saw
  `install --frozen-lockfile` once, exit 37, no installed marker. Prior Corepack 22
  shim preserved and still failed on `pnpm.cjs` for both pins. Setup before Install
  before Start, no retry or migration. Initial harness extraction missed `var` in ps,
  system seed ENOENT, then incompatible seed lock rejected frozen
  (`packageManagerDependencies`). Generated matching inputs separately, not retries on
  the target.

## Installed interruption controls (451, 453, 458, 463, 465, 466)

Independent Linux x64 package verification. Coordinator supplied workflow
`51032180966` for this SHA (4/4, installer identical and 46 payload entries per target
unchanged from R6 apart from native size/hash). `sha256sum`, `bash verify.sh r7`,
comparison with `git show a9ea7ce872:install.sh` and
`pnpm exec tsx scripts/package-rust-bundle.ts --verify` against the x64 pair: schema
1, exact commit, platform and beta.7. SHA-256:

```text
9307f8a4aed019074bd0d285ca907c700e633aa3daa01a13d8511d28b464b5a1  linux-x64 archive
fb6cde4ff01405f266bc5cfe9941bf4e5d0d16df32ceacc3173a7f13bc37d9ca  descriptor
716f13e379588ad102bbff3f198a8bdc1a21396f28b81093a772735f9568c9bf  bin/squeal
634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3  installer
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  stable 0.1.812 Claude archive
62463988d96f5e178e0254c56248fca07a4fceeacd4b82934b0cdeadd286df48  458 repeat source
6e198a542f5efe8a4f3c4110003c9c312ee1bfb8fbef68728923dec02a5e6f35  451 repeat source
a8c10a3549481bfdc352b6cecdc9190aaee175edf9ad7ae339df855098342253  475 repeat source
```

Adapted `bash scripts/run <node> <fresh-label> r7 --trace --after 2 --delay .95`,
local stub and fresh isolated stable home each time. Exact staged switch 0 and version
`0.2.0-beta.7`. Counted body entries, sampled SQL and reduced lock and Pending
evidence (`python3 j/verify.py`). No remote fault. Prior here means a proven pass
before the failing edit, not proof of a stable-served pass. Listed baseline 3 without
result, prior 0 when requested. Wake times ms after release; early lead measured from
first Pending to sample **before** sending Fast and Slow.

| Trial | 22 | 26 |
| --- | --- | --- |
| First observation | 677 | 366 |
| Prior pass | 221 | 131 |
| Sole Stop waiter early, first | lead 379, wake 214 | lead 438, wake 394 |
| Sole Stop waiter early, prior | lead 465, wake 369 | lead 461, wake 383 |
| Held SessionStart across batch, Stop contender | unarmed; separate 403 | 445 |
| Stop, offline edit, batch restart | 172 | 381 |
| Explicit A stop with B live, explicit start | first Read | first Read |
| One daemon kill and explicit start | not run | first Read |

**16 trials: 15 armed, 12 uninterrupted wakes, three replacement deliveries.**
Required silent Fast and Slow 0, real durable idle with exact key and revision while
running, no paid view, Pending and correct session. Checked full keys (first prefixes
`0cf5697e`/`3abe03b2`, prior `5feb2497`/`670f32fd`). After release, before named wait:
exact current failure, no pending claim, one transition, stable consumer, same serving
identities unless deliberately replaced. Uninterrupted: only Stop waiter exit 2 with
stderr, one view. Final wait 1, no repeat on Read, B quiet, both stops 0. A silent
exit alone is not enrollment.

- Held the identified SessionStart waiter with open lock fd across the edit and batch.
  First 22 attempt at 0.2 s edit lag: Fast reported first results and lint unknown, no
  saved idle, first Read told once. Keep it unarmed. With 1.15 s on both Nodes, two A
  waiter processes present, 12/10 failed nonblocking flocks, then predecessor quiet 0,
  Stop delivered. Distinct from coordinator's r11s miss and from a second same-turn
  offer while the first remains valid.
- 465, 011 C4 and 16784: old `file_hashes` survived ordinary stop and edit. Revision 2
  `start` recorded the old and new `git hash-object` values, body 1→2. No further
  body, revision or view after another stop/start. The documented stable `lookup-only`
  misses after a proven stopped edit stay idle. Keep the approved Rust difference, not
  a reason to run unproven baseline misses.
- 453: interrupted a real gated claim. For A-only, same daemon and B serving stamp,
  different A stamp. For kill, checked store, pidfd, start tick, executable digest,
  serve mode and fixture common dir before SIGKILL. New daemon. Explicit `start`, saw
  a **new running body at the interrupted key** before releasing (A-only 2→3, kill
  1→2). No forced retry. Old waiter quiet; original consumer paid on first
  PostToolBatch Read only. No new run or payment on another restart. 40230 and 48304
  permit only these delays for opt-in beta.7. Disclose both. Restore automatic waking
  first under 398. No delay allowance for same owner, wrong verdict, missed work,
  wrong consumer or duplicates.

## Joined boundaries

Disposable additions only:
`cargo test --locked -p squeal-daemon --features dev-harness --lib --test hook_protocol -- review7 --test-threads=1`
**2+1 passed per order**. Initial probe could not call a private mark accessor
(E0624). Read via the pin instead. No production modification.

- **460+461.** Held the Fast End write, admitted Pending, duplicate Busy, Poll
  rotated, old token Conflict. Let the body publish and changed Main via another
  consumer just before idle comparison. Fresh rotation without changing saved idle,
  contact or paid view. First case accepted vote then quiet batch. Prior case
  cancelled, token Conflict without payment. `drive/idle/wake.rs` allows only fresh
  successful Claude pre-offer movement, never refused or uncertain effect.
  `native/admission.rs` confines parking to stamped live main Wait. No server sleep
  for End. Same budget, ≤250 ms polling, touch-only grace. Check epoch, generation,
  engine, receipt and policy again. Cancel unexposed token on encoding failure,
  cancellation before repark wins, ambiguous effect stays fenced. No orphan or epoch
  drift observed.
- **463/464.** Debug `tr4` and `p22green` lack saved End. No inference of wake debt
  from Pending. Live Slow stamp lookup uses `live_requester`, not an exemption for
  policy, RecordWait or mutations. Covered Fast preflight and Admit competing with
  that lookup in both orders, saved running key, replacement, expiry, poll, cancel and
  real lifecycle/bind Busy. No general Busy queue.
- **466.** `hook/provider/handoff.rs`: displacement, same exact Ready server, engine,
  registration, generation, adjacent changed turn and lock identity within one second
  and original clock. Same-turn duplicate loses even if the outstanding offer's stderr
  is later rejected. Death, ordinary unlock, departure, changed pin or generation are
  not a grant. My two orders tried a mismatched contender before and after the valid
  handoff. Early mismatch did not consume it, transferred lock excluded another
  acquirer, old contender could not reuse it after unlock. No following replacement
  owners.
- **467.** `assembly/plan.rs` retains edits during provisional lists until real
  planning. `writer.rs` and `remote/mod.rs` separate one wake hint from retained work.
  Covered warm tentative inventory around bind/ack, repeated listing, trusted hits,
  unrelated misses, manual work, first seed and clean revert. No eager wake on revert,
  speculative baseline or invented guest after binding. Admission does not cancel a
  blocked walk. Require publication and queue fences before treating it as finished.
- **430 and earlier gates.** Preserve committed inventory before refinement, matching
  interrupted claims even on hits, distinguish late Ready intent from registration.
  Manual pool listing/pruning checks ownership, not TTL alone. Do not infer automatic
  pruning authority. Loaded stable writers bar cutover including the second
  pre-publication check. Cached hooks must route after sealing. Removed labels do not
  identify a process. Require pinned channel, version, shutdown and drain to exit
  within 15 s, no signal fallback. B2 remains open.

## 472 and 486. Observation is not liveness

[472](../research/beta-7-stats.md) and [487](../research/beta-7-r6-challenge.md):
`socket/desk.rs:164` shares four unqueued slots for Stats and file status. A full lane
can refuse a fifth observer while the owner is healthy. R4/R5 stress did not retain
the missing frame. Neither can be retroactively classified as Busy, daemon loss or a
successful measurement.

Copied the actual flat `bench/*.mjs` and unchanged `rust/shims/client/socket.mjs` as
`clone-socket.mjs` outside checkout. `node flat/stats.mjs`, installed archive binary,
six synthetic linked roots, not a benchmark. wt0 status then five peer CLI completions
aligned at a barrier. On **each** Node six CLI exits 0. Aligned width four and five
tag 7 reads produced four and five Stats frames respectively. Zero Busy in my real
runs. Verified same server and PID, all six registrations active with matching IDs,
six serial stops 0 and socket gone. Concurrency is not proof of saturation.

Deterministic staged tests provide the positive Busy path: five CLI invocations, six
frames, one identical extra read. Under 54390, startup settlement only.
`settle-stats.mjs` uses the real private endpoint and canonical reader with Ready
protocol, version and clone checks. Only `[1,server,false,0]` on an already pinned
server authorizes one more passive read. Count bootstrap and second Busy but fail
both. Same 5 s wall and monotonic deadline capped by remaining 300 s after CLI and
import. No settled timestamp at expiry. Keep `startup[i].statsBusy` on failure too. No
CLI, work, vote or hook replay. `bridge.mjs` checks owner and cleanup counters, PID,
unique complete roots, telemetry and active sibling pins **after** the await. Replaced
sibling, malformed or missing frame, drift or abort fails. Stalled sockets close, peer
observations abort, not an already spawned CLI. Ordinary snapshots remain strict.

## 473 and 474. Serialization, pins and release

[473](../research/beta-7-serial-stop.md): the original R3 stop error did not
distinguish Stats from Unregister. The later pinned direct reproduction did. My
`python3 direct.py a9ea7ce872 <version>` with the matching build accepted a direct
Unregister on each Node, preserved sibling pins and showed zero writer
Busy/failure/ambiguity. `serial.py` plain and timed (3.018 on 22, 2.992 on 26) all
0/0/0. Progressive real marks, one middle tag 6 each, lifetime free, socket gone.
Timed runs: Code six busy attempts each, no failed or ambiguous writes. **Both missed
the intended send window.** From socket ctime, 22 sent 3.2725 s after consumer removal
3.1480 and release 3.1950. 26 sent 3.0649 before 3.0667 and 3.1155. Send is not
admission. I do not count these as proof of waiting.

The service controls observe the waiter during expiry. In my added collision a 45 ms
call expired with Unavailable while another kept waiting. Releasing into a new
foreground reservation gave the latter Busy, registration still active. A fresh call
then drained. `service/registry.rs:395-429` allows waiting only on the captured expiry
condition, outside the map mutex, at most one second within the RPC deadline. No
renewal. Require pinned Ready server, literal root, active registration and same
engine pointer. Recheck shutdown, time, lifecycle and reservation, including
replacement and a second expiry. Shutdown wakes sleepers. No generic Busy retry. A
lost reply to accepted Unregister is uncertain, not cancellation or permission to
replay. Follow-up inspection must not retire a successor.

`hooks/expiry.rs` holds through side cleanup, including late Lint after Main removal.
`LiveFence` releases and notifies even on error, closes admission before notification
on lost tickets. Failed retirement retains the draining handle. Unproven receipt fence
quarantines. `stop/checkout.rs:141-161` uses `retire_nonblocking` under
`checkouts.lock`. Fail fast for the whole common `squeal/checkouts` subtree including
explicit `--at` there, not a guess about sweep caller identity.

## 475 and 476. Prior exit is not failed Close

Read [475](../research/beta-7-offline-stop.md) and the [R5 installed
outage](../research/beta-7-package-r5.md#offline-stop-475-and-476-separate-finding).
R4 A retired but owner failure still made the command fail. R5 had active roots by
stop, two clean replies, marks and lock release, A release 0 and no result. Only A was
proven bound before loss. B registration 1057 ms after edit, revision 0 baseline,
neither proven lost edit nor recovery. SSH loss alone cannot establish exit of a
particular child. Keep failed cold setups separate.

Followed `probes/README.md`, `python3 probes/probe.py <rust|ts> <mode> <version>` plus
two mixed negatives per Node in scratch. Local command-pool stand-ins, real ready
unknown lists. Checked command exits, SQL, files and operations, not just probe
status:

- Rust after observed prior child exit 255: single and mixed idle/edit, Vitest-only
  loss, and healthy single control all stop 0. Stable 0.1.812 TS mixed edit after two
  losses also 0. Matching per-root `.sqlite.stopped` with positive `at` and 40-hex
  `tree`, no legacy key. Zero results and transitions. No invented verdict to enable
  stop.
- Rejection or first loss **on Close** stopped 1 without mark. With Vitest already
  lost, rejection or new loss of the other peer still stopped 1 without mark. One
  release per case, provider 0 except deliberately failing release 7 (CLI 0 and mark,
  existing log-only behavior). Do not infer provider success from stop success.
- Kept a failed 22 single-break immediate combined release/socket assertion. Stop 1,
  no mark, observed one release 0 and later socket absent, not proof of synchronous
  cleanup. Other negative probes used bounded observation (0-10 ms). Scratch mixed
  helper initially had wrong argument count then an edit typo before use. No product
  retry.
- `lane/sleep.rs:17-51` limits this treatment to sole local ownership of an idle
  published uncached session at retirement. `connect/pump.rs:166` supplies actual
  child status. `channel.rs:124-135,250-282` requires that first loss to prove exit
  **strictly before** retirement and completion of that pump. Unknown pipe loss,
  timestamp tie, later exit and stalled completion cannot turn timeout into success
  even if first-error text matches. Preserve active work, shared-client, local close,
  rejection and timeout errors. Public Close unchanged. Consistent with D15 for this
  measured distinction, not a general unreachable waiver.

## B3. Proven measurement failure, not a Rust comparison

Coordinator report for 435, both inputs `a9ea7ce872`, same flat harness.
`bench/boat-run.sh`, default profile, 24 steps × 3 planned, `ref,stress` and
`size-l,wt-3,load-50`. **TS `size-l` r1** broad wait 300437 ms, 1404 current, 596
pending. Eight preceding pushes OK. No measured Rust mate at report time. This is a
separate failed 2000-file control, not the six-worktree stress case. It prevents
satisfying the paired gate. No inference of lost work, TS cause, matching Rust or
worse Rust. Retain the incomplete scorecard and inspect the actual selection, later
work, closure and stores from that cell. No new run, TS change or scoring exception.

First R7 `ref` pair reported 24 steps each, all 16 pushes. Revision 19, 500 current at
43.987 s TS vs 40.938 s Rust, matching final hashes, Rust Stats Busy 0, closed
integrity OK. Later pairs, remaining scheduler and stress evidence not verified here.
Earlier scheduler passes, including slower Rust PostToolBatch tails, cannot stand in.

### 491 and 493: keep the workloads separate

- **R2 TS startup failed, not waived.** [Retained
  measurement](../../../../bench/results/2026-12-22-ts-112085c2a870-vs-rust-112085c2a870-default-AMD-EPYC/INCOMPLETE.md),
  no rerun. Only wt0. Startup bound 600 s, exit 3 at 600.5 s. Publication at 137,
  first result at 404. 200 done, 200 running, 100 queued. Continued work (159 more
  children in 196 s), no sampler gap over a second, no observed lost/refused writes,
  errors or broken integrity. Stable settled at 507 on a different machine. Greater
  CPU cost under contention is observable, cause not isolated.
  `git diff 112085c2a8 a9ea7ce872 -- src` concerns remote bootstrap, not that local
  workload. No affirmative evidence of a current correctness defect from this trace.
  Not a successful startup, no Rust or sibling measurement.
- **[491](../research/beta-7-broad-stress.md), 493.** R6 Rust settled startup, then
  six distinct step-23 `src/core.ts` hashes matched TS main and R1 across runs. Four
  vCPUs, 100% load, Vitest 5.0.3. All six Rust selections named m0 through m499. Exit
  3 at 300000-300100 ms, no verdict. 404 current on wt0-3, 204 on wt4-5 at their
  respective cutoffs. Two pending, four unsynced, not six simultaneous queue samples.
  Children still observed 68-123 s beyond the individual exits. Not merely an unspent
  final read. All 48 break/repair checks, later 3000 current passes at revision 19
  without another request, all stops, closure and integrity good. Keep the failed
  scorecard.
- Main and R1 TS had four current each except wt3 (81 and 105); two earlier main break
  timeouts are not excused. Stable 0.1.812 has the same relevant scheduling code.
  Comparable symptom, not paired speed or proven cause. 45436 covers only the known
  six-worktree TS broad timeout and resulting idle exits. 58756 covers only comparable
  late Rust completion in opt-in beta.7. Require those same six hashes, actual
  selections, correct earlier pushes, later current results without intervention,
  clean stops, closure, integrity and no other errors on the candidate. Otherwise
  stop. Disclose and investigate capacity, execution and publication separately after
  398. Neither decision covers B3, startup or CI.

## 492 and 494: what the matched drop proves

[Survivors](../research/beta-7-remote-survivors.md) plus [matched
comparison](../research/beta-7-ssh-comparison.md), not another drop. 026 D8.1 requires
sharing. `squeal-remote/src/ssh/mod.rs:38-81` permits at most 86 bytes after reserving
18 of 104. The normal registration suffix alone takes 98. No native master or
corresponding master exit here. **Real D15 difference**, two guest server connections
instead of stable's one. Not two extra runners. Restoring sharing alone would not
ensure delivery of Close through a partition.

59498's matched **idle** comparison is met for the measured stable and R6 pair. Both
had both lists and active roots before one 75 s drop each, retained both original
guest runners at release +1/30/60/135 s and through at least +140. At +135 summed
runner RSS 248764 vs 208764 KiB, sshd 14876 vs 28608. No sampled old children or
increased storage writes during replacement. Not literal silence: old Rust node:test
added 16 paired eight-byte reads/writes through +135 with zero CPU ticks. Similar
small transfers on healthy hosts. Purpose unknown. Earlier Rust replacement meant
longer coexistence, not observed duplicate execution.

Stable's A progress claim preceded any A result. It still lacked the new list and
failure before the named wait. Record that TS defect, not a passing verdict. Rust
recovered automatically with the failing and independent passing keys and one A alert
before waits. B stayed separate. Disk degraded warning 84 ms/sync vs 10, warn policy,
not matched disk performance. Both repaired after waits, not proof of automatic
repair. Stops and provider releases 0, marks, owners gone and leases 2→1→0. **Release
is not guest PID exit.** No natural exit bound, no inference for already dispatched
work or conflicting writes.

Only idle retention and missing sharing qualify for conditional opt-in deferral.
Disclose both, track 495-496 after 398. No relevant transport change in R7. Its own
recovery, work and release checks still required. Stop if worse or inconclusive. No
clearance from this comparison alone.

## Remaining gates and handoff

- Exact parity `51032180972` 6/6 and private `51032180780` green per coordinator.
  Package checks above do not replace either failed CI run.
- 434 `4a8bb78ad0`, `research/beta-7-managed-r7.md`: both Nodes in sequence, cold
  guest and queued reuse, both runners, seven current, one failure and recovery per
  root, local `no-unused-vars` then clean, CC 25→1. Both guests confirmed removed.
  Separate fixture **ESLint 9.39.5** under 54157. **9.39.1 on 22.19.0 remains
  failed**, shared provider `require.cache` load failure also on stable, no lint
  verdict. Disclose it. No loader, dependency or user change.
- 433 interim only. Coordinator reports r11n positive prewait recovery, stable waiter
  blocked upgrade until SessionEnd, switch 0, mixed failure before waits, missing-B
  shell rollback 0, cached wrappers 127, new stable assertion and repair. Neither
  ordinary r11s nor external control proved overlap: first exit syscall 20.00021,
  contender first lock 20.01968, second 20.027, then Pending and one wake. My
  held-lock proof above is separate. Controlled cold and stable-served prior Pending
  before Fast, ordinary prior missed ordering, all woke once. r12 old A silent, same B
  and daemon, new A ran and first subsequent batch told once. Within 48304. Final
  installed matrix, outage and release not verified here.
- No additional blocking product finding or style nit. My disposable Boat deletion
  completed and lookup returned 404. No raw traces retained. Hold on B1, B2 and B3
  regardless of pending results. Require new authorization before any repair or
  further gate run. No beta.6 waiver, no release approval.
