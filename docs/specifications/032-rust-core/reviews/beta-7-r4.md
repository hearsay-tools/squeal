# Beta.7 candidate 4: independent review (032-432)

**FAIL `4cee5957666c2bfbbbd032e31bc1d684412871ca`. One proven blocker:**
three macOS CLI tests cannot open their fixtures. **One separate red parity
gate** and **one incomplete managed floor check**. The installed engine-only
wake miss was also reported immediately. It falls outside the parent D15
40230 text, but the coordinator subsequently relayed decision 48304 for this
beta only. No additional should-fix findings or nits. No release approval.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1` throughout. Used the parent
[checklist](../tasks/beta-7.md) for scope, not its HEAD for testing. Fresh
no-env Boat, isolated HOME/XDG/temp, tracked Git checkout:

```text
$ git rev-parse HEAD
4cee5957666c2bfbbbd032e31bc1d684412871ca
$ git status --short
[empty]
$ git diff --check 529546820a 4cee595766
[empty]
```

Compared reviewed R4 `6f326fb8652b`, published beta.6 `6378196b52`,
checkpoint `662076ccf435`, unstamped integration `063c060692`,
[R1](beta-7.md) `f5d84456cf`, [R2](beta-7-r2.md) `112085c2a8` and
[R3](beta-7-r3.md) `529546820a`. Applied 032 D15/D16 and status, ADR 0006,
[430](beta-7-early.md) and dispositions, [beta.5 validation](../research/beta-5-validation.md)
and [beta.6](../tasks/beta-6.md). No beta.6 waiver. Inspected all 12 commits
since R3, 34 files (+2,849/-87), including its verdict, 459, 460, 461,
464, 466 and 467. No change to TS, plugin bytes, dependencies, version,
installer, workflows, benchmark harness, schema, key format or wire.

| Staged checkout command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0, pnpm 12.15.0. |
| `pnpm run lint` | Checked 5551 files. No fixes applied. 3 warnings, 2 infos. |
| `pnpm run typecheck`, `pnpm run build` | Exit 0, including plugin build. |
| In `rust/`: `cargo fmt --all -- --check` | Exit 0, toolchain 1.100.1. Initial combined command timed out during toolchain setup. Checked separately. |
| `cargo clippy --locked -p squeal-daemon -p squeal-cli -p squeal-policy -p squeal-engine --features squeal-daemon/dev-harness --all-targets -- -D warnings` | Linux exit 0. |
| `cargo build --locked -p squeal-cli --bin squeal` | Exit 0. |
| `cargo test --locked -p squeal-policy --lib -- refusal_tests` | 7 passed. |
| `cargo test --locked -p squeal-daemon --features dev-harness --test hook_protocol -- waiter_lock:: --test-threads=1` | 8 passed. |

`cargo test --locked -p <package> <target> -- <selectors> --test-threads=1`.
Daemon with `--features dev-harness`. `SQUEAL_BIN` built above. PATH and
`SQUEAL_NODE` primary 22.19.0 then 26.13.0, `SQUEAL_PEER_NODE` the other.

| Package / target and selectors | 22 first | 26 first |
| --- | ---: | ---: |
| daemon `--lib` `driver::idle:: control::slow:: waiter_lock:: --include-ignored` | 87 | 87 |
| daemon `--test hook_process` `endings::slow:: history::idle:: --ignored` | 14 | 14 |
| CLI `--test cli` `daemon::restart::waiter daemon::restart::handover daemon::remote_walk update::loaded` | 23 | 23 |
| engine `--test assembly` `remote::routing:: ignored_seed:: owed:: recovery:: --include-ignored` | 88 | 88 |

212 passed per order, zero failed or ignored in those selections. Final
`git diff --exit-code` exit 0 and `git status --short` empty. Separate
negative TMPDIR experiment below. No routine full suite. Boat deletion
confirmed completed. No live install, real project or provider access.
Rust outside affected coverage. Documentation worktree `squeal checks`:
zero test files. `squeal status --wait 60000
docs/specifications/032-rust-core/reviews/beta-7-r4.md` exited 3:
“tests not listed: remote dormant”. Selection unknown at 60 s, not green
and not evidence about the staged binary.

### Exact-SHA gates at cutoff

Coordinator results, not inferred from local tests. Reviewed the two
sanitized failing job logs independently.

| Workflow | Result |
| --- | --- |
| Full CI `50920591304`, private `50920565178` | Passed. No repeat of R2 teardown or R3 staged recount reds. No corresponding timeout or assertion changes. |
| Rust `50920564964` | Ubuntu x64 and arm64 passed. macOS `157187951118` failed, B1. |
| Parity `50920565138` | All except floor-first clone daemon `157187951464` passed. See 469 below. |
| Bundles `50920565126` | Passed. Coordinator verified all four pairs. Independently verified Linux x64 below. |

435, coordinator-owned, both paired jobs started, results unverified here.
Default `@hooks` and `@scheduler` union, matching version on each leg:

```sh
S=4cee5957666c2bfbbbd032e31bc1d684412871ca
bench/boat-run.sh --ref "$S" --rust "$S" --cells ref,stress --steps 24 --repeat 3
bench/boat-run.sh --ref "$S" --rust "$S" --cells size-l,wt-3,load-50 --steps 24 --repeat 3
```

Keep both scorecards. Only the known TS 300 s broad timeout at 100% CPU,
four cores, six worktrees and consequent idle exits qualify under 45436
for beta.7. Report the failure. No Rust, other baseline or CI exception.
433 SSH and 434 managed are separate evidence. Coordinator reports 434
Node 26 fresh/reuse, linked queue, failure/repair, lint and complexity
passed. Node 22 guest provisioned but remote frozen install failed before
runner start (Corepack missing pnpm 12.30.1 entry point). No verdict or
root-cause claim. Cleanup reported for both.

## Proven delay: engine-only stop with a live sibling (r12, 398)

012 CC3 requires the idle waiter to print the owed delta to stderr and
exit 2. 032 D15 decision 40230 says **“If the daemon exits”**. In these
two installed runs the clone daemon did not exit. Stopping A is not a
prompt, SessionEnd or cancellation by the attending harness. B stayed live.

1. On linked A/B use an attended main session and a gated title failure.
   After PostToolBatch(Edit), launch A's Stop waiter first. Observe a real
   engine Admit/Pending and polling while still in-turn. Dispatch Fast and
   Slow. Both silent exit 0. Read durable idle, exact running key, live
   waiter and no view before intervention.
2. With the gate closed run `squeal stop` on A only, then explicit
   `squeal start` there. Both exit 0. A's serving stamp changes, not B's.
   The one clone PID and process start tick stay identical across the cut.
   A's key goes running, queued, running again. Count actual entries in the
   test body outside the worktree. Release only after the new entry.
3. The waiter already exited 0. The failure becomes current with no pending
   phase at the **full saved key**, but the turn stays idle and no view is
   paid. Named `status --wait 60000 src/title.ts` exits 1. Only the first
   PostToolBatch(Read) delivers. The next Read and a further stop/start and
   Read do not repeat it or run again. B's waiter stays parked and quiet.

| Trial | PID/start tick | Saved key prefix | Waiter evidence | Body entries including prior |
| --- | --- | --- | --- | --- |
| `stop22`, first failure | 53365/79327 | `9c025642b` | SessionStart pending, batch advances turn, Stop loses flock then takes over after old Poll/Cancel Conflict. New waiter admitted before End. Poll/Cancel NotRegistered (3/3) at A stop. | 1 interrupted, 2 after restart, still 2 |
| `stop26`, prior pass | 62412/86482 | `d167d54f4` | Sole Stop waiter. Admit/Pending before End. Poll Busy (0), Cancel NotRegistered (3). | 1 pass, 2 interrupted, 3 after restart, still 3 |

`rust/crates/squeal-daemon/src/invocation/native/controls.rs:30-63`
cancels on Poll error. `invocation/exchange.rs:134-146` terminates the
exchange. Only Conflict can notify a displaced waiter for another turn.
Here there is no such new turn or contender. This is not a failed 466
transfer or a missing 453 run. Next-boundary delivery is not an idle wake.

**Disposition:** under 40230 alone this was blocking. Later decision
48304, relayed during review, permits both worktree-only and clone restarts
to defer the idle alert in beta.7 **only** if the stored current failure
reaches that consumer exactly once on the very next prompt or tool batch.
Both trials meet that delivery test. Apply it separately to every
r12 trial. No exemption for an uninterrupted miss, missed work, stale or
wrong verdict, duplicate, CI, managed setup or later release.

**After beta.7:** extend 398's recovery design to a proven engine
retirement with the clone still Ready. Add both cuts above, including the
sole waiter. Keep the worktree stopped until an eligible start. Preserve
one holder, original clock, session, generation, turn, policy, key and
cancellation. Require a fenced transition to the replacement engine before
using any new evidence. No generic Busy retry, automatic launch, stale
receipt reuse or replay of uncertain output. Require exactly one wake and
silent next batch.

## B1. Proven blocker (468): three macOS CLI fixtures use a noncanonical common path

Rust job `157187951118`: 117 passed, 3 failed. In
`rust/crates/squeal-cli/src/update/active/recorded.rs:227,278,314` the
hash-proven removed root, live WAL and bare-WAL/closed-store cases see
`store unreadable: unable to open database file` under `/var/folders/`.
The fixture constructs `.git` under the raw temp path. SQLite opens both
immutable URI and live paths with `SQLITE_OPEN_NOFOLLOW` at lines 145-151.

Independent Linux discriminator on the clean SHA, same directory with and
without a symlink ancestor:

```text
cargo test --locked -p squeal-cli --bin squeal -- update::active::recorded::tests
canonical TMPDIR: 4 passed; 0 failed
aliased TMPDIR:   1 passed; 3 failed (same cases and open error)
```

This breaks the supported macOS test gate (032 D2, 429). It does not show
an installed alias bypass or a bad live WAL read. `update/active.rs:359-417`
checks live scratch against the exact common directory and socket, pings
the owner, checks Stats PID and consults the store only on a Git miss.
`squeal-daemon/src/scratch/live.rs:85` and `scratch/git.rs:10-16,34-48`
require canonical paths. The test bypasses that precondition.

**Repair:** canonicalize the fixture parent before deriving all stores,
including negative IDs, which otherwise can pass on an unrelated open
error. Keep deliberate unsafe paths, no-follow, identity mismatch, sidecar
and no-creation assertions. 468 is approved for fixture changes only. Require actual macOS and Linux gates.

## Separate failed parity gate: 469

**Proven failure of the barrier, not a proven production regression.**
Floor-first clone: 147 passed, 1 failed. Two files listed, run proven,
second list, `code.sqlite <id>: journal writer deadline`, engine and Code
writer both time out at `squeal-daemon/tests/registration/faults.rs:58`.
`tests/registration/remote_retirement.rs:83` fails waiting for
`active && depth == 0`. This is **before** releasing the owner, accepting
the sidecar or calling `h.stop()`. No failed final coverage assertion.

- `held_main` pauses the first Pending after Main submission and checks the
  committed result. Only after release can `registration/drive.rs:103-115`
  and `journal/mod.rs:196-213` collect Main and submit coverage. The error
  prefix identifies `registration/analysis/lane.rs:250-273`, not
  `journal/coverage.rs` (`coverage for ...`). A Code analysis write waits
  up to five seconds. The artificial block can last twelve.
- `writer/queue.rs:61-76,90-105` counts **all** jobs. FIFO is per root.
  The Edit gate on root `gate` can overtake a Reconcile from another root.
  Analysis can also arrive behind the gate. Either can leave nonzero depth
  throughout. Exact enqueue order is unverified. Depth 1 or 2 alone also
  cannot label coverage or a fence. This test predates reviewed R4.
- A test-only repair fits if it controls analysis as well. A gate-entered
  signal alone or replacing equality by `>=` does not work. `Lane::drop`
  joins its worker, so a lane awaiting that writer can prevent retirement
  from even enqueuing the fence. Quiesce the competing producer at held
  Main, prove the gate entered, then observe actual accepted coverage and
  the same-root fence behind it under exclusion. Use test-only signals or
  a queue snapshot distinguishing jobs. Keep the before-submission control,
  `!finished`, empty coverage while blocked, successful retirement, one
  fence and exactly the original result key afterwards. No longer deadlines.
- `registration/mod.rs:262-299` still stops producers and fences Main,
  Code and Lint before release. No change to these writers or retirement
  since R3. `remote_fixture.rs:81-103` uses eager remote planning, a fresh
  root and `lookup-then-run-missing`, not a warm stopped edit. No evidence
  tying this red to 467 or a real lifecycle failure. Require green parity,
  not a rerun-based waiver.

**Challenge to the proposed test-only isolation.** The coordinator reports reproducing the gate overtaking analysis by delaying Code selection on R3
and R4 in both orders. That explains a reachable failure, not the exact CI
schedule. No counterexample found to disabling complexity in the **after**
fixture alone, with positive gate entry. `registration/analysis/code.rs:91-101`
returns before writing. Remote mapping in
`squeal-engine/src/assembly/remote/coverage.rs:7-32` independently requires
remote coverage and enabled coverage, not complexity. Keep both files
remote-only, no local mapper, assert the accepted pending record and Main
key. With competing writes excluded, exact depths 0, 1 before stop, 2
before unblock have meaning. Keep all final assertions and independent
contention coverage. This is a design check, not a pass on a patch.

## Independent installed local gate

Matched parent checksums and workflow evidence. `bash verify.sh r4`,
`pnpm exec tsx scripts/package-rust-bundle.ts --verify --archive <archive>
--descriptor <descriptor>` and comparison with `git show 4cee595766:install.sh`.
Schema 1, exact SHA, `0.2.0-beta.7`, `x86_64-unknown-linux-musl`.

| Input | SHA-256 |
| --- | --- |
| Linux x64 archive | `fcf99999b3631aa161b3ea0158055f15ffed225330695ae2e10221ed3c4d18fb` |
| Descriptor | `0566d7d0c5dec143291579339905557898ce099bcff03218b4027ba9f0224deb` |
| `bin/squeal` | `7c30fccfb434d9d524edac60ab54bdb35af0911b2abce4b85e5bcf10663ee74d` |
| Staged installer | `634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3` |
| 433 stable Claude archive only, `squeal--v0.1.812` (`ace84ed8f3eb`) | `a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26` |
| 458 driver | `62463988d96f5e178e0254c56248fca07a4fceeacd4b82934b0cdeadd286df48` |
| 451 restart reference | `6e198a542f5efe8a4f3c4110003c9c312ee1bfb8fbef68728923dec02a5e6f35` |

458 README setup, frozen fixture, serial fresh labels, synthetic attended
Claude, linked A and B. Seed stable HOME, then `sh staged-install.sh
--prerelease --version 0.2.0-beta.7 --release-source <assets> --yes`.
All installs exit 0 and versions match. Used the installed hook table,
not the debug build. `bash scripts/{run,t} <node> <label> r4` for original
controls (`t` traces). Prior adds `--prior` and proves a current pass first.
Adaptations below change ordering and observation, not the binary or store.

**15 trials, 15 armed.** No discarded trials. Listed baseline without a
result (named status 3), running while gated, Fast and Slow silent 0,
`turn:idle` with exact key after Stop and before release/interruption,
one A Stop waiter plus B outstanding at armed. Checked the full keys, not
just these prefixes. For the 12 uninterrupted deliveries below: same serving
identity through delivery, one stderr failure from the A waiter with exit 2,
one A view, no second delivery on two Reads, B still waiting. Actual current
failure and cleared pending **before** the final named wait (exit 1).
Numbers are milliseconds from releasing the body to waiter exit, not SQL
commit timings or a performance benchmark.

| Schedule | Node 22 key / ms | Node 26 key / ms |
| --- | --- | --- |
| `f`, first, delay 1 s | `c9e362986` / 497 | `b0da25fd8` / 520 |
| `p`, prior, delay .72 / 1.48 s | `88e819c98` / 419 | `f3ddffe8d` / 259 |
| `early`, sole Stop before End, first | `c9e362986` / 428 | `b0da25fd8` / 435 |
| `ep`, sole Stop before End, prior | `88e819c98` / 118 | `f3ddffe8d` / 206 |
| `over`, prior holder paused across batch | `c9e362986` / 400 | `b0da25fd8` / 427 |
| `ledger`, stop after pass, edit while off | `26752d1ca` / 445 | `ca1baf3cb` / 230 |

- `early` and `ep`: omit only A's SessionStart waiter. Dispatch the Stop
  waiter about 420 ms before Fast/Slow. Traced Admit/Pending precedes the
  still-in-turn sample by 354/319 and 378/326 ms respectively. Gate holds
  .72 and 1.48 s after Stop. This proves prior enrollment, not by itself a
  collision with the End write.
- `over`: warm A, pause the sleeping A SessionStart holder with an open
  marker before the batch. At saved idle, two A processes and one B waiter.
  Stop lost the nonblocking flock repeatedly. Resume holder: Poll and Cancel
  Conflict (4), old exit 0. New lock, one Admit, Poll, wake and view. This
  is displacement, not permission to retry a same-turn output.
- `ledger`: ordinary A stop after revision 1. B keeps the process alive.
  Saved `file_hashes` for `src/title.ts` still `d893c394f9` after changing
  the disk bytes. Verified both blobs with `git hash-object`. PostToolBatch
  restarts A. Revision 2 trigger `start` records that old hash to
  `4ee0558ab1`. One new gated body before a named wait, no repeat after a
  further restart. This is local 011 C4/16784 evidence, not proof of remote
  listing order.
- The other three trials are `stop22`, `stop26` above and `kill26`. In
  these, the original `scripts/proof.py` correctly rejects the unchanged
  stamp/process invariant. Its exit 0 is **not** a pass. Compared snapshots,
  stamps, body counters and views across the intended changes separately.
- `kill26` (453): sole A enrolled before End. Checked fixture store open,
  executable path and SHA, common directory and live serve arguments before
  SIGKILL of the fixture daemon. PID/start 58345/83612, then no daemon,
  still running claim, explicit start 59175/84046. Body count 1 to 2 on
  the same saved `1fc3dd71c` key before release. One first failure current,
  no pending, waiter silent 0, no view until first Read, paid once there.
  B's waiter exited silently on daemon loss. No third entry or duplicate
  after a second restart. No forced retry. Qualifies for 40230 and 48304.

## What the joined delta establishes

### R3 B2: movement, admission and a distinct requester collision

- **460:** `service/hooks/drive/idle/wake.rs:15-107` uses `movement()`
  only on fresh Claude reads. `hook_read/guard.rs:112-187` must succeed,
  including owner, policy, sides, current pin and deadline. Movement before
  offer polls an empty view on the original turn and clock. No torn wake
  enters the retained machine. Abandon the reservation before deferring.
  Failed policy, lost offer, key change, prompt, replacement and the final
  30 ms are distinct controls. No refusal, uncertain submission or vote
  replay. History and other harnesses do not inherit this permission.
- **461:** `service/hooks/native/admission.rs` only for live Claude main
  Prepare/Wait with matching expected generation and no leave. Compare the
  durable prior under the requester gate. Park one inert Idle slot during
  a write. Reconfirm that epoch before first use, not the local receipt
  counter. A ready call can poll immediately. Preserve the engine fence
  through encoding and cancel unexposed waits on error. `receipts/waits.rs`
  rotates only still-parked Slow or stamped Idle on Busy. A checked-out
  machine cannot defeat cancellation by returning. No sleeping on the
  server for End. Same absolute news cutoff, at most 250 ms poll delay,
  final two seconds for touch only. Ambiguous writes stay quarantined.
  The attended socket test proves one accepted vote, not just output.
- **Combined adversarial probe:** separate disposable test copy, unchanged
  daemon production sources. Added only a test beside `idle/admission.rs`:
  hold same-turn End with a real running key, stamped Admit and Busy Poll,
  release End and body, change the shared Main consumer-generation row via
  another session at `Step::before_idle_check`, then cancel or accept. Old
  nonces Conflict, duplicate Admit Busy, no premature contact or idle change.
  Cancel leaves debt. Acceptance wakes once and next batch is silent.
  `cargo test --offline --locked -p squeal-daemon --features dev-harness
  --lib -- review_joined_movement_and_end --test-threads=1`: 1 passed per
  order, four branches each (first/prior by cancel/pay). Earlier scratch
  attempts missed a source include, referenced private helpers, then hit
  Conflict before the cut because `restored` hardcodes session `s`. Fixed
  only the probe. Not counted as clean checkout tests.
- **463/464:** `tr4` and `p22green` in the supplied debug evidence stayed
  in-turn with no saved key. Silent process exit and Pending polls alone
  neither prove End nor identify the Fast refusal. `drive/slow/admission.rs`
  now serializes just the stamp snapshot with other requester reads, inside
  the existing deadline. Policy, RecordWait and effects remain outside.
  `lifecycle/mod.rs:73-116` still attempts actual exclusion once. Both
  orders of Slow vs Fast preflight and Admit, Slow vs idle poll/cancel,
  actual mutation Busy, replacement and expiry ran. Paired running cases
  require one End, unchanged stamp, saved revision and key, original waiter
  and accepted wake. No general Busy retry or relaxed comparator.

### 466 and 467

`hook/provider/handoff.rs` bounds a contended Stop to one second inside
its original budget. Nonlaunching ping and Stats, same Ready incarnation,
engine, generation and adjacent turn, one retained descriptor. A confirmed
Conflict from a pending engine Poll can publish a notice under flock, not
an ordinary unlock, death, rejected vote or uncertain reply. Marker identity
and consumer scope participate in the digest. The matching entrant consumes
once and rechecks the stamp. Ordinary holders clear old notices. The lock
is not a receipt. The shipping tests cover a third contender, rejected
stderr (debt only for a later explicit invocation), death, prompt, same
turn number with reopened generation, expiry and departure.

Additional throwaway `rustc` probe linked to the built daemon library:
64 cases passed. Changed each byte of a 32-byte pin separately, racing
in controlled order before or after a correct transfer. Wrong contender
could not steal the grant. A second matching contender still lost while
the winner held flock. After the winner notified a different next pin,
the old pin could not consume that notice either. Only the new pin won.
This tests the helper, not a replacement for the shipping process controls.

For 465/467 `assembly/plan.rs:282-294` keeps numbered changes until real
publication, without executing a tentative miss. `writer.rs:342-350` and
`remote/mod.rs:216-249` split the new edit wake hint from retained evidence.
The initial Git dirty check remains. Quiet reconciliation does not spend
an old change as a new wake. Seven provisional cases per order cover bind
before submission, between submission and ack, after ack, trusted hit reuse,
clean revert with or without listing, repeated provisional publication,
README-only reconciliation, first seed versus later code edit, unchanged
dirty restart and manual policy. Clean revert stays dormant until explicit
wake, then plans the affected miss. No baseline sweep. Existing routing
fixtures still default to the old empty seed. No 457 loss/backoff change.

## Prior boundaries and next inputs

- R1/R2 B1 and R3 B1: daemon FIFO and Linux procfs guards retained. 459
  uses checked `mkfifo -m 600` and verifies type and mode. Direct and linked
  refusal, reason, remedy and five-second bound remain. macOS reached CLI
  tests, not the former compilation failures. This does not certify every
  policy test on macOS.
- R1 B2 and S1: no reopening of loaded-writer refusal, second cutover
  check, cached `hooks/run`, version/channel or rollback identity. Stable
  `0.1.812` comparison with `git diff --exit-code` for `plugins/codex`,
  `plugins/codex-runtime`, `plugins/antigravity` and
  `src/core/runner-host/remote` is empty. No transfer of prior installed
  rollback or SSH results to this new binary.
- R1 B3: launch, quiet sibling and rejected stderr controls pass. Keep
  matching-key claims root/owner fenced and clear only accepted debt in
  the result transaction. 443 retirement, 448 refinement on committed
  inventory, 441 forced hit execution and 455 bounded late-Ready intent
  remain distinct. No new producer activation (355), queue replay or
  permission to treat a failed publication as settled.
- 426/427/449/450: exact root for list/manual prune, unknown-owner TTL,
  separate startup pruning, removed-root labels not signaling authority.
  Require pinned drained Shutdown and exit in the same 15 s, no signal
  fallback. B1 concerns fixture paths, not permission to loosen any check.
  Walk responsiveness is not proof of cancellation during a closed gate.

### 434/470: distinguish bootstrap from a failed project install

Managed report `research/beta-7-managed.md` at `fdb61daefc`: both
seeds declared `pnpm@12.30.1`, not this checkout's `12.15.0`. On the
floor guest Corepack tried `bin/pnpm.cjs` and failed with MODULE_NOT_FOUND.
No runner verdict. A successful Node 26 trial does not identify its manager
path. No proof here of cache corruption or a Node-specific product delta.

`squeal-remote/src/providers/bootstrap/node.rs:13,31-43` returns early on
matching Node. Otherwise it can enable Corepack shims before any tree or
user setup. Shared by Proxmox and Agent37. `connect/paths.rs:60` launches
the JS `runner-host --tree`. `connect/session.rs:153-157` orders user setup
before Install. Changing only Rust `manager_env` would miss that JS host.
Stable `providers/bootstrap/node.ts:47-57` also enables Corepack. A Rust-only
bootstrap divergence is observable under D15. Resolve that scope explicitly,
including the enable-argv assertion in `tests/remote/agent37/node.rs:34-37`.

For a cold managed fix, prevent creation of the incompatible shim rather
than replacing an existing executable. Preserve [026-22](../../026-tiered-and-cloud-execution/tasks/wave-8.md):
standalone and user setup managers on PATH win with zero npm calls, including
relative and empty PATH entries. Only true absence uses adjacent npm and
the validated manifest pin, atomic cache publication and reuse. Preserve
Yarn, matching Node, absent Corepack, setup order, lock choice and frozen
flags. Test one actual install failure with no manager swap, retry or success
mark. Require new floor evidence. Neither restart nor TS stress decisions
excuse this missing verdict.

Repeat the failed platform and parity gates, independent review, package,
installed and paired checks on the next exact candidate. Keep timing,
coverage and actual execution separate from a green status or successful
cleanup. No evidence at a different commit clears a red here.
