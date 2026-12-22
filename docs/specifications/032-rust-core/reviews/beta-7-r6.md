# Beta.7 candidate 6: independent review (032-432)

**FAIL `14073f2a774674e88078ece649fa5de3106d4b91`. One proven blocker:
three failed macOS wait contracts.** Reported to the coordinator. The
new-key pass was durable before the direct deadline. That does not make
an old selection current. The two relays also failed, with real traffic.
No evidence of a stale pass, no common cause assumed. One related planner
counterexample below. No other blocking finding, should-fix or nit.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. Instructions from `8bb5ca49bc58` only.
Disposable Linux x64 Boat without inherited environment, snapshots or
monitoring. Isolated homes, XDG and temp. Clean tracked checkout from
local Git objects, not a build of the review branch:

```text
$ git rev-parse HEAD
14073f2a774674e88078ece649fa5de3106d4b91
$ git status --short                         # also after build
[empty]
$ git diff --check af03e530a8 14073f2a77     # source repository
[empty]
$ pnpm install --frozen-lockfile
Done in 3.6s using pnpm v12.15.0
$ pnpm run lint
Checked 5553 files in 5s. No fixes applied.
Found 3 warnings.
Found 2 infos.
$ pnpm run typecheck && pnpm run build && git diff --exit-code
[exit 0; no plugin drift]
```

Compared reviewed R4 `6f326fb8652b`, beta.6 `6378196b52`, checkpoint
`662076ccf435`, unstamped integration `063c060692`, and the verdicts at
[R1](beta-7.md) `f5d84456cf`, [R2](beta-7-r2.md) `112085c2a8`,
[R3](beta-7-r3.md) `529546820a`, [R4](beta-7-r4.md) `4cee595766` and
[R5](beta-7-r5.md) `af03e530a8`. Applied D2/D9/D15/D16 and status, ADR
0006, [430](beta-7-early.md) and dispositions, [validation](../research/beta-5-validation.md)
and [beta.6](../tasks/beta-6.md). No beta.6 waiver. All five commits from
R5: 17 files, +1555/-247. Prior verdict, 481, observer and tests, Darwin
workflow and rollback tests, status tests. **No shipping change**: no
installer, plugin, shim, version, runtime, dependency, key or wire delta.
The measurement harness changed, not the workload.

Under `rust/`: `cargo fmt --all -- --check`, `cargo build --locked -p
squeal-cli --bin squeal` and `cargo clippy --locked -p squeal-daemon -p
squeal-remote -p squeal-cli -p squeal-engine -p squeal-policy --features
squeal-daemon/dev-harness --all-targets -- -D warnings` exited 0. Rustup's
self-update lookup in the isolated HOME failed after installing 1.100.1;
the actual Cargo checks used that installed toolchain. `cargo test --locked
-p squeal-cli --bin squeal -- update::active::recorded::tests`: 4 passed,
4 passed again with aliased TMPDIR. `-p squeal-policy --lib -- refusal_tests`:
7 passed.

The review checkout's `squeal checks` listed zero test files.
`squeal status --wait 60000 docs/specifications/032-rust-core/reviews/beta-7-r6.md`
exited 3 after 60 s: remote dormant, selection unknown, no verdict.
No live provider or full suite requested. Focused `pnpm exec vitest run`
with explicit `.test.ts` paths and `cargo test --locked -p squeal-<crate>`
with these selectors,
`--test-threads=1`, daemon `--features dev-harness`. Node 22.19.0 and
26.13.0 each first on PATH with the other as peer. Counts per order:

| Target and selectors | 22 | 26 |
| --- | ---: | ---: |
| Vitest remote providers agent37-node/bootstrap-node, package-manager, tree-install, connect-setup, lane-install/setup, remote-setup; cli install-sh-loaded-writers/native-stop, version-sensitive, bench bridge/settle, code/pass/staged | 129 | 129 |
| daemon `--lib` remote_retirement stop_expiry driver::idle control::slow waiter_lock retirement_drops_certain `--include-ignored` | 98 | 98 |
| daemon `--test hook_protocol` waiter_lock; `--test hook_process` endings::slow history::idle fixture::start codex_quiet_and_interrupt `--ignored` | 8+19 | 8+19 |
| remote `--test remote` agent37::node lane::close lane::concurrent lane::lifecycle lane::peer connect::transport::loss; `--lib` connect::channel::tests | 30+2 | 30+2 |
| cli `--test cli` daemon::restart::{waiter,handover} daemon::remote_walk update::{loaded,channel} remote::pools::native | 29 | 29 |
| cli `--bin squeal` lifecycle::native and status_wait::pace | 28+13 | 28+13 |
| cli `--test cli` isolated checkout: status_wait::{boundary,pace,movement,relay} update::removed status_at::live | 43/45 then 18/18 | 45/45 |
| engine `--test assembly` remote::routing ignored_seed owed recovery `--include-ignored` | 88 | 88 |

First 22 isolated build put the executable under a custom target without
its relative plugins path. Two `status_at` starts timed out (`refused_settings`,
`join_pending`). Linked the same checkout's plugins there, ran those two
plus all 16 wait/removed controls on 22 and all 45 on 26. Not treating the
first run as green. The first shell loop also incremented a log index in
redirection only. Its summary grepped the wrong file. Counts above are
from actual retained Cargo summaries or fresh targeted runs with distinct
logs, not those shell labels.

## B1. Proven gate failure, not a diagnosis by timing

Read `51008485952` macOS 26 job `157478533203`, lines 1603–1667. CLI
**349 passed, 3 failed, 3 ignored**. Each failed call exited 3,
`timeout/unsynced`, no verdict. Both Linux jobs passed per coordinator.
Against [487](../research/beta-7-r6-challenge.md), the R5 lost-relay
failure is not what these calls show. Times below are ms.

1. `squeal-cli/tests/status_wait/pace.rs:130–178`, direct CLI. From body
   entry: pre-spawn 0.506, release complete 2000.710, consumed by 2045.028,
   exact new key absent at 2359.510, pass visible by 2372.560. Reaped
   2542.940, waited 2525. At least 127.94 before the earliest 2500 deadline.
   Selection running, snapshot current. Not late publication. No timestamp
   for the final client read. The fixture still requires exit 0 settled
   pass, under 3 s. It keeps the 100 primer and 1950 release target, uses
   external body and consumption markers, brackets a different running key
   through reap by read-only autocommit (negative start to positive finish),
   and fails on read error. The separate 1500/1800 negative remains.
2. `boundary.rs:184`, 2500. Stats at 17, Refresh at 25 expired, next
   Refresh 1738–2377 across release at 2086.23. Readers 2380–2412.
   Pending checkpoint at 2418, pass observed by 2419.48, passing checkpoint
   at 2427. No completed plain Status. Correct to reject this split, wrong
   to count it as satisfying the last-second settlement gate. This observer
   counts passes, unlike the direct key probe.
3. `movement.rs:66`, 900. Refresh 36–742 including 600 delay. Proof
   actually flipped and written at 766 after the 757 before-checkpoint.
   Plain Status arrived 833. Even the injected 70 alone takes it past
   900. No answer or fresh pair. No relay error here or in case 2.

**484 fixes R5 B2.** Accepted streams forced nonblocking then made
blocking before cloning. First fault retained, complete frame writes,
partial header failure, bounded drain outside child timing. A timeout
requires answered Stats and forwarded Refresh. EOF or broken pipe at
expiry is not a successful write. EXPIRED in the timeline is not a
client cancellation timestamp. Linux late control also reached two
expiring Refresh requests without plain Status. A local refresh can wait
on the gated test. Movement independently requires an answered delayed
Status, changed proof and, on success, a fresh pair. No skip, retry or
longer budget. Linux direct brackets 2035.67–2040.90 and 2049.43–2054.73;
additional 22 bracket 2055.23–2060.69. These do not clear Darwin.

**Actionable scheduling gap, causality unverified.** Independently imported
unchanged `src/status_wait/pace.rs` in a disposable `rustc --edition 2024`
driver. Wait 2500, discovery 10, base 60, Refresh cost R (call R−18),
then two identical plain passes (call 2), only last cut moved:

```text
R=395 plain=20: 405 Pass(1s), 1425 Pass(1s), 2445 End(55ms)
R=400 plain=20: 410 Pass(1s), 1430 Pass(1s), 2450 End(50ms)
R=290 plain=60: 300 Pass(1s), 1360 Pass(1s), 2420 Pass(30ms)
```

`src/status_wait/pace.rs:89–101` floors the pause at 30 and then needs
30 left. It can sleep away a full measured replacement plus reserve,
or leave 50 for 60 of work. `mod.rs` then sleeps as instructed. This supports 488
(`e1d524ce01`, `research/beta-7-status-deadline.md`),
not a claim that one immediate RPC would fix all three. No proof of a
specific scheduling sequence for direct, nor enough information to price
the entire next pass in either relay.

**Next owner:** seek approval before a fifth correction after 348. One
CLI pacing owner. Pin these budgets plus stable pending, unknown first
plain cost and repeated movement. Reserve a bounded full replacement when
it fits without spin or deadline extension. Preserve initial reads,
ordinary cadence, promotion, original RPC deadlines, both checkpoints,
revision and marker. Never accept the split or a stale snapshot. Require
unchanged integration gates and exact macOS CI. Separate publication,
remaining time and complete pass cost if any still miss.

## Prior reds and the remaining delta

- **481.** Only the rename tree shares four blobs. `countMissing` looks up
  by blob. Staging still visits all 128 paths. The two per-turn reads,
  pre-switch removal, final exact coverage and 5 s bound remain. The
  negative filter at `test/code/pass/staged.test.ts:184` alone would not
  prove a NEW observation. Added a counter and a final exact NEW assertion
  in a disposable copy: `pnpm exec vitest run test/code/pass/staged.test.ts
  -t 'removes a renamed'` saw OLD 25, NEW 1, passed on each Node. Other
  four cases unchanged. R5's timeout before staging and later closed DB
  do not prove a torn switch. The exact CI shard now passed.
- **485, R5 B1 and the other PTY red.** macOS-only isolated production
  install, frozen lock, scripts off. Only the Parcel link under the Claude
  plugin, no checkout root modules or tsx, no new packer activation. Real
  Node resolution at `dist/cli`, version 2.6.0, subscribe/unsubscribe and
  Python PTY required before Cargo. Darwin job shows watcher setup and
  29 live plus three removed-root passes. Under `status_at/mod.rs:13–48`
  that resolution enables all five TS comparisons (`live.rs:104,223,320`,
  `live/provenance.rs:14`, `live/regressions.rs:191`), not five new Rust
  tests. Cargo does not log each inner invocation separately.
- `update/removed.rs:233–368` keeps tty stdin but drains stderr through the
  exact prompt and EOF. Wrapper 0, child 1, exact `squeal update: daemon
  inventory changed; check again`. Four labels become five; same pinned
  server, PID and three original active registrations, then all four,
  including removed-root evidence. Post-refusal report identical to the
  changed one, listing, launcher bytes and link unchanged. The successful
  rollback separately requires the restored CLI to serve and stop.
- **459/468/469.** R1/R2 Linux-only helpers still guarded. Private `mkfifo -m 600`
  refusal case retains both no-writer forms and time bound. No claim that
  later crates ran after the macOS CLI failure. All four recorded-store
  cases passed there. Canonicalizing only the fixture parent keeps the
  unsafe alias, hash and WAL checks. Real paired remote retirement still
  commits Main at the key. After-submission alone disables unrelated
  complexity: active Code gate, depth 0, one submission, sidecar then fence
  depths 1 and 2, empty coverage and unfinished owner until unblock, then
  one fence and that key. Before submission still Main only.
- **470/471.** `git diff --exit-code ace84ed8f3 14073f2a77 -- plugins/codex
  plugins/codex-runtime plugins/antigravity` empty. Stable 0.1.812 tree IDs
  `eca88ae7bea6fbb1db6697c360e638c1b7d2de13`,
  `5d3ba88f874dc0b80363dec8cc8c36b01f605d37`,
  `6e3ef29e6582653832f042bb017b68e70c1f7168`. Evaluated the Node script in
  all six Claude, Pi and OpenCode `ps` and `squeal` bundles. Each matched
  unbundled JS; exact script present in compiled Rust. No stable restamp.
- My `createTreeHost.write/install` fixture used real checksum-verified
  fresh Nodes. Matching Node returned before `.local/bin`. Fresh 22 retained
  Corepack Yarn/yarnpkg, 26 had neither, no pnpm/pnpx shims. Cold and warm
  pnpm 12.15.0 and 12.30.1 trees installed locked `is-number` on each Node,
  exact versions, unchanged locks, unchanged repeat skipped. Fixture seeding
  initially used an incompatible system pnpm lock. Generated inputs with
  each matching pin before testing. Existing wrapper preserved: one
  `install --frozen-lockfile`, exit 37, no installed marker. Former 22
  Corepack shims stayed and still failed on `pnpm.cjs` for both pins.
  No migration, install retry or reordering of Setup, Install and Start.

## Installed interruption and once-only delivery

Verified the dispatched 451/458/475 digests and used only the supplied
stable Claude tar. Compared workflow `51008485918` installer with the Git
blob, checked x64 with `bash verify.sh r6` and `pnpm exec tsx
scripts/package-rust-bundle.ts --verify`. Schema 1, exact SHA, beta.7,
Linux x64. Installed binary identical to R5. SHA-256:

```text
aec667894fad1dde8b934a0a4b424391a0b89fd17dce81d8d81a03ffb4851ae3  archive
4c63e962e933e7f8c6886e243e8d691add193a7ff8750be35a662a08cb92ff7d  descriptor
634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3  installer
edd26f0fab1a35fafb600ca00d0d09eaa27cd64254b5ab539e850b206a9bedb7  native binary
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  stable tar
```

Adapted 458 `scripts/runner 26 setup`, `scripts/runner <node> --build
native --case control --assets <r6> --label <fresh> --delay .95 --after 2`.
Two attended fixture hosts, installed hooks, external body-entry counter,
read-only SQL and reduced syscall evidence. Checked actual conditions,
not helper exit. The ordinary wake checker flagged the three replacement
cases and the nonsilent Stop. A separate reducer checked all trials for
actual ownership, attempts, idle state, key, revision, views and delivery.
**15 trials: 14 armed, 11 waiter wakes, three interrupted
runs; one unarmed.** Baseline title listed, lookup-only exit 3. Prior cases
had a pass. Armed means silent Fast and Slow exit 0, real idle record with
running key and revision, no paid view, A Stop and B waiter live before
release. Before the final named wait: exact key failed current, running
cleared, one first-seen or pass-to-fail transition. Named wait exit 1.
One A payment, no second Read replay or B wake. Full keys compared, not
prefixes. Times are waiter exit 2 with failure on stderr, ms after release.

| A control | 22.19.0 | 26.13.0 |
| --- | ---: | ---: |
| First failure | 576 | 294 |
| Prior pass | 295 | 300 |
| Sole Stop waiter admitted before End, first | 401 | 370 |
| Same, prior | 376 | 373 |
| SessionStart holder overlapping Stop | 417 | 404 |
| Ordinary A stop, edit while off, batch restart | unarmed | 359 |
| A-only interruption with live B | first Read | first Read |
| Daemon kill | not run | first Read |

- Early controls saw real Admit with Pending at least 429 ms before the
  pre-End sample. First keys `a468ae6d3` / `87584afe0`, prior `5cdf6fa10`
  / `d50e927bf`. Overlap separately paused the verified holder before the
  edit. Two A waiters at contention, nonblocking flock refused repeatedly,
  old waiter quiet 0, new admitted after transfer. No serving stamp or
  daemon change in the uninterrupted wakes.
- **465, 011 C4, 16784.** Prior pass, ordinary stop. SQL retained the old
  hash through the stopped edit. Both orders then recorded revision 2
  `start`, old and new hashes matching `git hash-object`, body 1→2 before
  wait, no further run or revision after another stop/start. On 22 Fast
  actually reported `lint unknown`. **Not silent, no saved idle**, first
  Read told the failure once. Not a missed armed wake or a waiver.
- **453/398.** A-only stop kept the clone and B serving stamp but changed
  A's. Kill used a pidfd after matching start tick, executable digest,
  serve mode and fixture common path. New daemon after explicit start.
  Each interruption saw another body running at the identical key before
  release (2→3 for A-only, 1→2 for kill). Old waiter quiet 0, only the
  first following batch delivered. No forced retry, duplicate result or
  fourth/third execution on further restart. Decisions 40230/48304 cover
  only this next-boundary delay after actual replacement, never continued
  ownership, a different verdict or lost work.

## Joined boundaries

Extra disposable tests, no product edits: `cargo test --locked -p
squeal-daemon --features dev-harness --lib --test hook_protocol -- review6
--test-threads=1`: **2+1 passed per order**.

- **460+461.** Held a real Fast End write, admitted and rotated the waiter,
  checked old ID Conflict and duplicate Busy. Released writer and body,
  changed Main through another consumer just before idle comparison. No
  contact or view change, saved key intact. Crossed first/prior with both
  vote and cancel. One accepted wake then quiet batch, or cancellation
  invalidating the token without paying. `drive/idle/wake.rs` allows only
  a successful fresh Claude movement comparison before offer. Not failed
  reads, refused or ambiguous effects. `native/admission.rs` limits this
  parking to the stamped live main Wait. No server sleep for End. Durable
  epoch, generation, policy, engine and receipt rechecked. Original clock,
  ≤250 ms polling and touch-only grace. Encoding failure cancels unexposed
  tokens, cancellation beats re-park, ambiguity stays fenced.
- **463/464.** Debug `tr4` and `p22green` had no saved End. Neither Pending
  nor quiet exit proves one. Live Slow's stamp read alone moved under
  `live_requester`, not policy, RecordWait or mutations. Tested both orders
  against Fast preflight and Admit, saved running key, replacement, expiry,
  poll/cancel, real lifecycle and bind Busy. No general Busy queue.
- **466.** `hook/provider/handoff.rs` requires displacement, exact Ready
  incarnation, registration, generation, adjacent turn and lock identity,
  within one second and original clock. A same-turn loser does not take
  an outstanding offer, even after rejected stderr. Ordinary unlock, death,
  departure, prompt or changed generation do not grant it. Process controls
  include two contenders. My lock test varied each of 32 digest bytes:
  mismatch before transfer left the right grant intact; a held successor
  excluded another contender, obsolete pin lost on the next transfer and
  an already taken grant could not be reused.
- **467.** `assembly/plan.rs` retains edits through tentative lists, only
  real planning may clear them. `writer.rs` and `remote/mod.rs` separate
  one fresh wake hint from retained evidence. Routing controls cover warm
  provisional inventory either side of bind/ack, repeated listing, trusted
  hits, unrelated misses, first seed, manual work and clean revert. No
  eager wake on revert, no blanket baseline run or invented replacement
  guest after binding. Publication and queue fences still matter after
  asynchronous walk admission. Return to the owner is not cancellation
  of a blocked call.
- **430 and earlier repairs.** No reopened activation boundary. Check
  committed inventory before refinement, preserve interrupted matching
  claims even on hits, distinguish late Ready intent from registration.
  Manual pool listing/pruning still checks exact native ownership, not a
  TTL alone; do not extend that to automatic pruning. Stable writers loaded
  before cutover block it, including the second pre-publication check.
  Cached hooks route after sealing. Removed labels are not PID authority.
  Retain channel/version identity, pinned shutdown, drain and exit within
  15 s, no signal fallback.

## 472 and 486. Observation is not liveness

[472](../research/beta-7-stats.md) and [487](../research/beta-7-r6-challenge.md):
`socket/desk.rs:164` gives Stats and file status four shared slots, no
queue. A fifth simultaneous observation can get Busy on an otherwise
healthy owner. Neither R4 nor R5 stress retained the failed frame. Neither
can now be called Busy, daemon loss, a pass or a reason to repeat that run.

I copied the actual flat `bench/*.mjs` and unmodified
`rust/shims/client/socket.mjs` as `clone-socket.mjs` away from the
checkout. Fresh six-root synthetic clones, installed binary, not a
benchmark. Real starts, wt0 status then five peer CLI completions held
at a barrier before observation. Counted invocations, frames and Busy,
checked the same owner PID/server and all six active registration IDs,
then serialized stops and checked socket removal.

| Node, independent fixture | CLI exits / Busy | Four aligned tag 7 reads | Five aligned tag 7 reads |
| --- | --- | --- | --- |
| 22 | six 0 / 0 | 4 Stats | 1 Busy + 5 Stats |
| 26 | six 0 / 0 | 4 Stats | 5 Stats |
| 26, fresh clone | six 0 / 1 | 4 Stats | 5 Stats |

Contention is not deterministic. The deterministic staged socket tests
also passed: five CLI invocations, six tag 7 frames, including one Busy,
and the repeated request identical. Replacing a sibling during that read
failed. Aborting a stalled read left zero sockets. `settle-stats.mjs`
uses the real private endpoint and canonical frame reader. Matching Ready, protocol, version, clone, pinned
server and **exact** `[1,server,false,0]` required for one extra passive
read. Bootstrap Busy counted but terminal. Second Busy counted and fails.
Same wall and monotonic 5 s bounds, capped by remaining 300 s after CLI
and import. No settled timestamp at expiry. No CLI, workload, hook or
vote replay. `bridge.mjs` validates PID and owner/cleanup counters, root
cardinality, unique identities, active phases, live sibling pins and
telemetry after the read, not only before awaiting it. Missing frames,
changed owner, registration drift and malformed evidence fail. Failure
aborts peer observations, not an already spawned CLI. Ordinary snapshots
remain strict. Keep `startup[i].statsBusy` on failures too (54390).

## 473 and 474. Admission before mutation

Ran [473](../research/beta-7-serial-stop.md) outside the checkout against
the exact build and matching host on each Node: `python3 direct.py
14073f2a77 <version>`, `serial.py` with `plain`, `timed 2.996`, and
`timed 3.020`, distinct fresh roots. Single pinned direct Unregister
accepted twice, same surviving sibling pins, no writer failures. All CLI
triples 0/0/0, successive real marks, one middle tag 6, socket gone,
lifetime free. The first timed pair sent **before** observed consumer
removal. Not proof of waiting. Second pair (seconds from socket ctime):

| Node | Consumer gone | Tag 6 | Release | Middle stop |
| --- | ---: | ---: | ---: | ---: |
| 22 | 3.0342 | 3.0725 | 3.0804 | 192 ms |
| 26 | 3.0418 | 3.0676 | 3.0880 | 205 ms |

Six Code busy attempts each, no failure or ambiguity. Send time is not
admission. The service test separately observes an actual waiter during
sibling cleanup. My extra test held expiry with two stops: 45 ms caller
expired without mutation, second caller still waiting, release into a
foreground reservation gave Busy, registration intact; fresh stop drained.

`service/registry.rs:395–429` waits only for that expiry, releasing the
map mutex. One second or original deadline, whichever comes first. No
activity renewal. Same service via pinned Ready, literal root, active
registration and engine pointer. Recheck stopping, deadline, lifecycle
and any second reservation before retirement. Shutdown wakes waiters.
Disconnect is not proof of cancellation of an accepted mutation. No RPC
replay. `hooks/expiry.rs` reserves through side cleanup. `LiveFence` drops
on errors too, fails closed before notifying on lost tickets. Tested
late Lint after Main removal, replacement, timeout, shutdown, new expiry,
foreground refusal. Failed retirement retains a draining handle; failed
receipt fence quarantines, not a free slot.

`stop/checkout.rs:141–161` calls `retire_nonblocking` under `checkouts.lock`.
The entire common-dir `squeal/checkouts` namespace remains fail-fast,
including explicit `--at` there. No filesystem guess about who called.
Read-only follow-up on an uncertain or refused unregister must not mutate
a successor. No generic Busy retry.

## 475 and 476. What actually exited

Repeated [475](../research/beta-7-offline-stop.md) per `probes/README.md`
with `python3 probes/probe.py <rust|ts> <mode> <version>` on both Nodes.
Synthetic command pool, local stand-ins, fresh roots. Required real lists
and ready unknown states before the loss. Read the actual stop exit,
operation log, marks and SQL, not the script exit.

- Rust single and mixed idle/edit after exit 255, Vitest-only loss and
  healthy single: stop 0 with one matching worktree `.sqlite.stopped`
  containing positive `at` and a 40-hex `tree`. Stable 0.1.812 TS mixed
  edit: same. No legacy `daemon-stopped` key. Zero results and transitions.
- Single rejected Close or exit only on Close: stop 1, no mark. Added
  controls: Vitest already exited, then the **other** peer rejected Close
  or exited during it. Both still failed, no mark. All modes requested
  one release, no fixture socket left. Injected provider exit 7 separately
  marked at the failing branch on each Node: CLI still 0 with mark, as
  before. A request or mark does not establish provider success.
- `lane/sleep.rs:17–51` limits retirement to sole ownership of a published,
  idle, uncached session at local shutdown. `connect/pump.rs:166` supplies
  actual child status. `channel.rs:124–135,250–282` retains the first loss,
  requires strictly earlier exit and **that pump's completion**. Pipe loss,
  unknown loss, a later exit after timeout, equal timestamp or missing
  acknowledgement cannot substitute. Checked stalled callback, active
  work, local close error, rejection, timeout and public close. No new
  success for direct host Close, shared clients or a lost in-flight run.
- [R5 installed outage](../research/beta-7-package-r5.md#offline-stop-475-and-476-separate-finding)
  independently showed two active roots by stop, both clean replies, marks
  and lock release, A's release exit 0 and no result. Only A was known
  bound before loss. B's registration record came 1057 ms after its edit,
  revision 0 baseline, no prior active proof. Neither an established lost
  edit nor proof of recovery. No inference of individual child status from
  SSH loss. Keep the failed cold setups separate from armed delivery.

## Other gates and limits

Coordinator evidence, not my workflow runs:

- CI `51008485955` passed all six Node 22 shards including 4/6, Node 24
  and 26, aggregate and results jobs. Bump, nightly and prior proof skipped.
  Parity `51008485939` 6/6, private `51008486011` passed. Bundles
  `51008485918` 4/4 verified, installer and all four payload manifests
  except commit identical to R5. My independent verification was x64.
  Rust remains red. No release approval.
- 434 (`e1d524ce01`, `research/beta-7-managed-r6.md`) reports cold then
  queued reuse, fixture pin pnpm 12.30.1 (guest executable not measured),
  **ESLint 9.39.5** under 54157. Node 22.19.0 then 26.13.0
  after cleanup. Stored `no-unused-vars` then clean, CC 25→1, seven
  current, one failure and recovery per root, both guests removed.
  **9.39.1 remains a failed floor trial.** Shared provider `require.cache`
  failure on 22 also reproduced with stable, no lint verdict. This is a
  separate fixture, not a fix or a waiver for missing lint.
- 433 interim: parent reports active remote listing and strict first
  delivery, switch guard, rollback and new stable inputs. In r12 the same
  daemon and B registration survived A replacement. New A failure stored
  before wait, delivered once on first subsequent batch. Within 48304.
  Final OpenSSH matrix including outage and cleanup not verified here.
- 435 pending here. Require matching `14073f2a77` TS and Rust sources
  and the new flat harness, default 24 steps × 3, paired `ref,stress`
  and `size-l,wt-3,load-50`. Retain every Busy separately, startup,
  broad edits, delivery, stops and closed-store checks. R5's good scheduler
  cells and slower PostToolBatch tails do not substitute for R6.

**R2 startup is separate and not waived.** [Retained evidence](../../../../bench/results/2026-12-22-ts-112085c2a870-vs-rust-112085c2a870-default-AMD-EPYC/INCOMPLETE.md):
only TS wt0, 600 s startup checkpoint exit 3 at 600.5 s. Publication at
137 s, first result at 404 s, 200 finished, 200 running, 100 queued.
No observed lost/refused writes or integrity failure. Work was progressing,
not settled. No Rust leg or five peers. One slower sample on a different
machine does not localize a regression. The intervening TS source delta
is remote bootstrap, not that local workload. No affirmative evidence of a
current correctness bug from this trace; no successful startup inferred.
No rerun. Decision 45436 covers only the known **six-worktree TS broad
edit** 300 s timeout and consequent idle exits on beta.7, never this
startup, a Rust failure or another missing verdict.
