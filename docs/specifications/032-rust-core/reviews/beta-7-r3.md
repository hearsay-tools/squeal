# Beta.7 candidate 3: independent review (032-432)

**FAIL `529546820ab91b362ce43aed4ea965ea0bfafab0`: two proven blockers,
no additional should-fix findings, no nits.** The macOS test build fails in
`squeal-policy`. An installed Claude waiter misses a required wake without
any daemon replacement, on two distinct schedules. Both blockers were
reported to the coordinator. Neither is waived.
This is not a verdict on a subsequent repair.

## Verification and identity

All shells used `export GIT_NO_REPLACE_OBJECTS=1`. Read the newer parent
[checklist](../tasks/beta-7.md), not its HEAD as the product. Confirmed
in a disposable clone and on an isolated, no-env Boat with the tracked
release tree, private HOME/XDG/temp and real Git identity:

```text
$ git rev-parse HEAD
529546820ab91b362ce43aed4ea965ea0bfafab0
$ git status --short
[empty]
```

Compared reviewed R4 `6f326fb8652b`, published beta.6 `6378196b52`
(stamp and related fixtures), starting checkpoint `662076ccf435`,
unstamped integration `063c060692`, [R1](beta-7.md) `f5d84456cfeb` and
[R2](beta-7-r2.md) `112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b`. Applied
032 D15/D16 and status, ADR 0006, [430](beta-7-early.md) and dispositions,
[beta.5 validation](../research/beta-5-validation.md) and [beta.6](../tasks/beta-6.md).
No beta.6 exception carries forward.

### Independent focused checks

| Command at the staged SHA | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0, pnpm 12.15.0, lockfile up to date. |
| `pnpm run lint` | Exit 0, 5,553 files, no fixes, three warnings and two infos. |
| `pnpm run typecheck`, `pnpm run build`, `git diff --exit-code`, `git status --short` | Exit 0, no drift or untracked files. |
| From `rust/`: `cargo fmt --all -- --check` | Exit 0, Cargo 1.100.1. |
| `cargo clippy --locked -p squeal-engine -p squeal-daemon --features squeal-daemon/dev-harness --all-targets -- -D warnings` | Linux exit 0. This does not cover the macOS policy test target. |
| `cargo build --locked -p squeal-cli --bin squeal` | Exit 0. |

`cargo test --locked -p <package> --test <target> -- <selectors> --test-threads=1`.
Daemon tests used `--features dev-harness`. Once on Linux: `squeal-daemon`
`host_runtime` 7 passed, 2 ignored (child helper and TypeScript comparison);
`hook_process fixture::start` 4 passed, 4 paired cases ignored;
`squeal-remote remote` with `unreachable_unbinds_refused`, `wake_retargets_registry`
and `failed_wake_is_not_proof` 3 passed. Explicitly enabled paired tests
below. Pinned Node 22.19.0 then 26.13.0 as primary with the other as peer,
matching PATH and `SQUEAL_BIN` pointing to the built CLI.

| Package / target and selectors | 22 first | 26 first |
| --- | --- | --- |
| daemon `host_runtime ts_typescript --ignored` | 1 passed | 1 passed |
| engine `assembly remote::routing --ignored` | 59 passed | 59 passed |
| daemon `hook_process` with `fixture::start`, `endings::slow::first_poll_rotates_once_then_holds_on_the_new_nonce`, `endings::codex_quiet_and_interrupt`, `history::idle::`, `--ignored` | 15 passed | 15 passed |
| CLI `startup` including held Stop, late first edit, headless, two worktrees and conflicts | 8 passed | 8 passed |
| CLI `cli` with `daemon::budget::a_cold_session_start`, `daemon::remote_walk`, `daemon::restart::handover::killed` | 9 passed | 9 passed |

92 passed per order. Final `git diff --exit-code` and empty `git status
--short` check: `CLEAN`, job exit 0. Owned Boat deletion confirmed.
No local full suite. No live installation or real provider was used for
review. Rust is outside affected coverage. The documentation worktree's
`squeal checks` listed no test files; `squeal status --wait 60000
docs/specifications/032-rust-core/reviews/beta-7-r3.md` exited 3:
“tests not listed: remote dormant”. Selection unknown, not a pass and not
an affected result for the staged SHA.

### Exact-SHA gates and scope of transfer

Coordinator-supplied workflow results, not inferred from a dispatch, a
worker commit or a rerun of an isolated selector:

| Workflow | Result at cutoff |
| --- | --- |
| Private material `50903736817` | Passed. |
| Rust `50903736900` | Linux x64 and arm64 passed. macOS failed (B1). |
| Parity `50903736397` | All six passed. Native hooks `157130544483`, `157130544513`: 97 passed, five filtered each, including both former reds, both expiry and both late-Ready controls. `157130544580`: engine 197 passed, 55 filtered per order, both backoff selectors executed. |
| Root CI `50903939519` | Failed. Manually dispatched. Node 24/26 green. Only Node 22 shard 4 and dependent summary red. Shard 1 passed all seven handover tests (456). |
| Bundles `50903736497` | All four green; coordinator verified all four archive/descriptor pairs. |

`git diff --check 112085c2a870 HEAD` clean. Inspected all six commits,
19 files (+993/-39): the R2 verdict; 454's two host test files; 455's dev
hook, launch/service wrappers and process fixtures; 457's three production
engine files and two routing test files. No 456 change. The diff is empty
for `src`, `test`, `plugins`, `install.sh`, `scripts`, `.github`, `bench`
and the package/version inputs. **The product changed.** Remote
discovery and owner scheduling run in the shipped binary. The measurement
scripts are identical, not the measured path.

`git diff --exit-code squeal--v0.1.812 HEAD --` for the three retained
plugin trees and `src/core/runner-host/remote` returned 0. `git ls-tree`
confirms the original stable bytes and modes, not a restamped TS proxy:

```text
plugins/codex          eca88ae7bea6fbb1db6697c360e638c1b7d2de13
plugins/codex-runtime  5d3ba88f874dc0b80363dec8cc8c36b01f605d37
plugins/antigravity    6e3ef29e6582653832f042bb017b68e70c1f7168
```

Independent Linux x64 digest comparison against the supplied 50903736497
artifacts and `git show 529546820a:install.sh`:

```text
installer  634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3
archive    3538395c7e6c1ea567fc0a86ab52a0858f9257e2133072e6934fa4dcf7b043f9
binary     7b18f04e0bce112919cf42c022ea25ad69beba0911a77ead1fa37e860d115e84
```

Descriptor: this full commit, `0.2.0-beta.7`, `x86_64-unknown-linux-musl`.
The installer matches R2. The binary does not (`b6ab91b6…` on R2).
R2 proves the prior reproductions and informs unchanged source boundaries.
It is **not** R3 installed, recovery, performance or CI evidence. Require
fresh package and installed controls, including first-connect versus bound
loss, and new stable inputs and actual execution after rollback. Reused
current keys and wait exits 1 then 0 do not establish execution. The
coordinator owns the full package proof, 433/434 and paired 435 evidence.

435 (`@1825.132`, `bcb0ad4e`), default `@hooks` and `@scheduler` union:

```text
bench/boat-run.sh --ref 529546820ab91b362ce43aed4ea965ea0bfafab0 \
  --rust 529546820ab91b362ce43aed4ea965ea0bfafab0 \
  --cells ref,wt-3,stress,load-50,size-l --steps 24 --repeat 3
```

First pair reported correct: 24 steps each, four break/fix, broad 500/500.
Full results and timing pending, not inherited from R2.

## B1. Proven blocker: a third macOS test-build failure (459)

Rust `50903736900`, macOS job `157130545629`, strict all-targets Clippy:
`E0425` at `rust/crates/squeal-policy/src/user/refusal_tests.rs:21`.
`rustix::fs::mknodat` is unavailable there. `user.rs:34-35` includes the
module under `cfg(test)` on both systems. This is the remaining call under
`rust/crates`, introduced since reviewed R4. It breaks the supported
platform gate (032 D2, 429), not necessarily the installed macOS runtime.
Linux and archive builds cannot substitute for that target.

**Disposition of R1 B1 and R2 B1:** 444 replaced the *daemon* settings
FIFO call with checked `mkfifo`. 454 gates `Duration`, `Submitted`,
`offer`, `Started::current` and `ProcRoot::proc` with their two Linux
procfs callers in `tests/host_runtime/{source,started}.rs`. No portable
case was removed, no warnings suppressed. Both procfs cases still run on
Linux. This is a different crate, not permission to skip macOS tests.

**Repair:** use the daemon fixture's checked `mkfifo -m 600` pattern here;
verify file kind and mode. Keep the direct and symlink no-writer refusal,
message and five-second bound. The coordinator reports a local correction
at `2561719242` with Linux tests and an Apple-target compile comparison.
It is not in this tree. Require actual macOS and Linux gates on the fix.

## B2. Proven blocker: uninterrupted idle waiter exits 0 on owed news (458)

012 CC3 requires the attended waiter to print the matching delta on stderr
and exit 2. The wrong exit is a parity failure under 032 D15.
`squeal-hooks/src/stop/idle.rs:73-82,183-191` checks an explicitly owed
file's saved key **before** the new-file rule. No prior pass is needed.
`squeal-daemon/src/delivery/scope.rs:88-121` limits delivery to that turn's
scope. A first failure at the recorded title key is eligible even with
`newTestFiles=false`.

- **R2 r11n:** inspected the sanitized timeline and store. A's SessionStart
  waiter had already exited 0 (18 ms). B was a different consumer. Silent
  Stop armed A on the running title key `b0da25fd8`, revision 1. No daemon
  replacement was reported. The Stop waiter exited 0 about 306 ms after
  release. Idle remained recorded; the current failure reached the next
  batch once, then repair once. The later driver with extra flags is not
  the exact r11n driver. A local R2/22 control also missed (+356 ms).
  This is a missed wake, not proof of lost validation, nor R3 proof.
- **R3 installed Linux x64:** 458 supplied the `f326b` Node 26.13.0 trace
  summary, local two-root control, first failure, `--delay 1`, tracing only
  A's Stop waiter. Same PID and start ticks, serving marks, registration
  and consumer generation. A had one owner, B still pending. The exact
  title key became current. After Pending, a poll 52 ms after `recorded_at`
  got `[false,1]` after 63 ms; cancellation got `[false,4]` on the same
  incarnation. No Answer, vote or view. Exit 0 at +422 ms from gate release.
  First next batch delivered the failure once. This independently meets the
  failure condition on the **new** binary without SSH or replacement.
- **Controls:** 458's longer-held R3 local first cases woke exit 2 on 22/26
  (+635/+483 ms), as did prior-pass controls and stable first and prior.
  433's untraced R3 remote r11n and r11np woke (+292/+281 ms). The passing
  cases show schedule sensitivity, not that B2 needs a guest, a competing
  A waiter or a missing prior pass. They do not cancel the miss.

`socket/mod.rs:267` and `socket/message/response.rs:10-24` decode those
refusals as `Unavailable`, then `Conflict`, not an empty success or a
normal timeout. In `service/hooks/drive/idle.rs:238-256` a pending read can
suggest wake but cannot authorize it. `idle/wake.rs:3-31,52-69` claims and
reads again under the pinned turn. A disappearing wake can defer; a failed
read propagates. `hook_read/guard.rs:102-116` distinguishes evidence
movement from an actual read error, but `recheck` maps both to errors.
The wire trace alone does **not** identify which operation refused. In a
separate instrumented cut (460, 0.72 s gate, poll +33 ms), the coordinator
reports a post-claim Fresh `Plan::Both` test revalidation mismatch with a
current pin, before machine poll or offer. That is consistent with
`guard.rs:166-186` returning `Movement::Main` and the same terminal
refusal. It is not a trace of every miss. 457 changes remote planning loss,
not this local delivery path.

**Repair (460):** cut the poll across publication. For live Claude only,
on proven transient movement before machine poll, offer or write, abandon
the reservation and defer as for a vanished wake. Re-evaluate under the
same ownership, turn and absolute deadline. Keep real read errors,
cancellation, changed identity and unknown submission fail-closed. Never
retry an ambiguous vote. Pin first and prior verdicts on both Nodes, same
daemon and exact key, sibling quiet, one exit 2 with matching stderr and
no repeat at later boundaries. Preserve broken-output, timeout, turn
change and replacement controls. No broader 40230 exception.

### Separate B2 schedule: before Stop returns (461)

433's **untraced R3 OpenSSH r11n2** has the same missed wake but cannot be
explained by the post-release poll alone. A's first waiter had exited in
24 ms. The Stop waiter exited silently in 8 ms at 7.816 s. Stop completed
silently at 7.854 s; at 7.855 s A was idle on the running title key at
revision 1. Release at 10.867 s, still owed a minute later. Same daemon,
wait 1, one next-batch failure, one repair and wait 0. No waiter remained
for publication. This is a second required control for the same
broken guarantee. A fix confined to post-claim revalidation cannot cover it.

`install.sh:2107-2121` declares Stop, StopSlow and asyncRewake together.
The 433 driver submits them before waiting. There is no requirement that
Wait start *after* End. `squeal-cli/src/hook/provider.rs:298-340` takes the
per-consumer lock. B cannot own A's lock. An observed registration takes
one stamped Admit, not the ten-second absence loop. In-turn with empty
scope should park, not finish (`drive/idle.rs:133-159,258-268`). Silent
End alone does not advance the turn (`settlement/turn.rs:333,402`).

**Separate reproduced admission failure:** Fast End's
`drive/fast/decide.rs:136` guarded submission marks the slot writing
(`receipts/submission.rs:62`). First Prepare checks quiescence via
`service/hooks/native.rs:165-210` and `receipts/mod.rs:137-147,229`.
`receipts/waits.rs:78-89` can also reject Idle parking while writing;
only Slow is exempt. Busy here can terminate the only Wait before Pending.
The coordinator reports 461 reproduced Busy deterministically with the lock
held and a first engine Admit during same-turn End. This confirms the cut,
not the precise cause of untraced r11n2. Distinguish a local exit
before Admit, a refusal and a lost reply. Preserve writer exclusion, the
original deadline, turn and one-owner rule. Require **both** this schedule
and the already-polling schedule to wake; do not serialize the fixture or
blindly resubmit on failure.

An inert continuation is not delivery authority. 156's Slow already checks
quiescence before recording (`drive/slow/admission.rs:27-45`). A first Wait
can arrive earlier. Preserve and compare the durable stamp as well as the
receipt pin before any read or effect. Exercise an early poll while the
writer is held, then same-turn release versus advance or quarantine. Only
a still-parked token may rotate. Never block the server, extend the clock,
let a duplicate take over or use stale state after turn advance.

## Re-review of the complete R2 delta

### 455: late Ready is not late completion

The R1 Codex failure (Ready at 5.298 s) and R2 floor-first slow failure
(2.093 s) both faulted at the two-second entry limit with no active root.
Neither reached its quiet/interrupt or nonce assertions. The development
hook previously needed Ready and a join. Shipping SessionStart already had
D16. Compared `squeal-cli/src/hook/provider.rs:104-134` with the dev
`hook/engine.rs` and `hook/provider/native.rs`. The new wrappers expose
existing launch and held-service behavior under `dev-harness` only.

- Still a real launch or join. Only an eligible Start without a selected
  owner can take the new dev path. At 150 ms **inside** the original
  budget, a bound Starting owner may receive one `Request::Intend`.
  `Accepted` is silent and not a registration. `Ready` proves nonacceptance
  and allows ordinary join to that incarnation. Refusal or uncertainty is
  terminal. No second launch, resend or extra budget. Production intake
  (`service/intake.rs:162` onward) still rechecks eligibility and expiry.
- Only pristine `empty_start` permits alternative evidence. A usable-store
  `Plan::Open` can already have opened a consumer. The strict check stays
  distinct. `history/start.rs` pins launch count, PID, clone, incarnation,
  sole active root, registration and actual fixture owner. Empty roots are
  only transiently accepted while waiting after intent. `late_ready.rs`
  requires exactly three messages and silent completion **under** two
  seconds. Missing completion, watchdog, replacement, vote or expired call
  cannot stand in. The post-bind FIFO is a test barrier, not a hook timeout.
- Both Node orders execute held-before-bind and expired-after-prepare
  negatives, early release with strict join, held after bind with no
  consumer then actual first edit, and both former red selectors. Shipping
  cold CLI separately requires registration **and output** inside two
  seconds. `rust-parity.yml:265-272` explicitly runs the paired tests via
  `--ignored`. No new workflow skip, deadline widening or suppressed red.
  The specific Ready-instead-of-Accepted race still lacks a dedicated
  process cut. That is a coverage limit, not a demonstrated break.

### 457: preserve the bound lane, not a spare-guest promise

026 D20.3-6 and D21.3 agree with stable `pool-router.ts:286,414` and
Rust `squeal-remote/src/pool_router/walk.rs:128`. First successful connect
binds the pool, **not** first list, edit or run. Before bind, unreachable
means release the attempted slot and walk on. An unavailable pool rests at
least a minute under `wait`. Refusal binds rather than spilling. After bind,
loss immediately before **or** after an edit uses that pool's `whenLost`.
A permanently unreachable destination can legitimately leave no verdict
under `not-run`. A spare alone is not authority to replace or run locally.

Compared stable `machine-share.ts:632-695`, `providers/command.ts:188` and
`lane.ts` with `machine_share/acquire.rs:202`, `providers/command/mod.rs:225`
and `lane/{lifecycle,planning}.rs`. Successful command `wake` returns no
new target. Failed SSH is not `MachineGone`. A genuine moved target retargets;
typed disappearance forgets the machine for a later acquisition. Neither
was reported for R2's bound guest. **317 wakes in about 325 seconds** was
the defect, not failure to buy another guest.

R3 `squeal-engine/src/assembly/remote/discover.rs:182` propagates the
current typed `PlanError` reason. `scan.rs:100` records the failure and
selects only `kind=not-planned`, not text or a prior failure. In
`drive.rs:277` only a completed refusal without flight, sibling or restart
keeps the adapter. Keying is invalidated, partial scan discarded, problem
visible and reconciliation requested in one second. That is not a one-second
reconnect. Timeout, disconnect, invalid inventory and `lane-closed` still
take the loss path. Outstanding work still uses retirement and outcome
fences. Numbered edits clear obsolete listing evidence. New invalidations,
reloads and changed project nodes retain their restart rules
(`writer.rs:348-392`, `drive.rs:332` onward).

The `routing/backoff.rs` published-inventory test cuts `testFiles` after
an edit. Same outage start, zero wakes through 29,999 ms, one at 30,000
and still one at 89,999, second at 90,000. Same `cmd:one`, one accepted
current result, no local execution, slot held, one release on shutdown.
The other test edits during failed discovery and calls `reach_now` directly.
This proves a lower-level explicit reach, **not** that a named wait or
every CLI request overrides backoff. `run/live.rs:93` uses `Explicit::Wake`;
follow the separate reach-now job in `registration/remote/mod.rs:256` and
owner path in `registration/drive.rs:375`. No request policy changed.
Do not infer continuous retention across a required restart, or a full
installed outage proof from the simulated lane.

433 reports exact installed automatic mixed verdicts and repairs, independent
new-file pass, lint and complexity, and named waits 1/0. Rollback with an
absent unpruned root released both guests. Restored stable used new keys
`fa565df3` and `e2d37343` on a new guest (three completed runs including
retry), both transitions once. This addresses R2's reuse ambiguity.

433 separately reports R3 OpenSSH loss **after inventory**, with only
three same-target wakes (+30, +91, +123 s), no premature release or spill
and a working sibling. SSH restored at +75 s; Vitest back at +92.747 s,
node:test at +124.246 s. Automatic title failure by 150 s preceded the
named waits after 330 s. Waits 1/0, repair once. The mixed runners are
not a single lane clock. This supports bound recovery, not an installed
first-connect spill or every permanent-outage schedule. Those remain
unverified here.

## Separate red release gate: Node 22 shard 4

**Proven CI failure, cause unverified.** `157131236788` timed out at
`test/code/pass/staged.test.ts:157` (5,022 ms against 5,000 ms). Also
reported: unhandled “database is not open” in asynchronous `countMissing`.
No reported staging assertion failure. The test and helpers, `src/core/code/pass`
and `src/core/code/store` are unchanged from both R2 and stable 0.1.812.
`watched` interleaves reads and a recount across event-loop turns
(lines 70-94). `test/code/helpers.ts:13,41` closes stores at teardown;
`pass/blobs.ts:70-92` can resume DB work after yielding. A cleanup racing
an unfinished pass is **plausible**, not proof of what consumed five seconds
or of product corruption. The coordinator's exact-SHA frozen-install
`pnpm exec vitest run test/code/pass/staged.test.ts --reporter=verbose`
passed 5/5 per Node, with this case at 2,341 ms (22) and 2,475 ms (26).
Pin the phase and outstanding work at teardown. Keep the visibility and
rename assertions and original limit. This red blocks publication
regardless of attribution. Do not waive it as load or
count it as a third proven source defect.

## Prior dispositions and next boundary

| Issue | What survives the new diff, and limits |
| --- | --- |
| R1 B2, 428/438/446 | Future cached commands route through guarded `hooks/run`. Both forward switches gate loaded stable writers before activation and again at cutover. R2's original loaded writer and sibling waiter refused safely. End attended sessions before switching. No broader claim for arbitrary aliases, embedded writers or already-loaded reverse writers. |
| R1 B3, 442/451/453 | Scratch completion clears only accepted same-key queued debt in the result transaction. R2 arrival/launch controls and this pass's idle launch controls do not prove uninterrupted installed delivery. Dead-running recovery remains root and owner fenced. R2 stop/kill plus explicit restart produced one replacement run, no second replay and one next-boundary verdict. **Only** that delayed wake across daemon replacement qualifies for beta.7 decision 40230. Disclose it and fix 398 first after publication. No waiver for lost work, stolen claims, wrong session, duplicate or B2. |
| R1 retirement, publication and queues | 443 accounts for owed handover then fence, not replay of a failed publication. 448 advances refinement with committed inventory, not mere revision. Forced checkpoint 441 still needs the old hit key queued, one actual run and cleared pending. 457 adds no partial publication or new settlement route. Hosted activation remains out: production `Owners::new`, not 355. |
| R1 S1 and distribution | 445/447/452 retain action stamp, selected runtime identity and three installed Antigravity skills. Native, Pi and OpenCode keep release identity; Codex and Antigravity use stable 0.1.812. No relaxed channel, runner-host, prerelease, key, schema or protocol checks. |
| 426/427/449/450 | List/manual prune still require exact-root evidence. Startup pruning is distinct; unknown owners retain TTL treatment. Removed and unpruned roots are labels, not authority to signal reused paths. Require pinned identity, successful drained Shutdown and exit within the same 15 s, no signal fallback. The prior live-WAL timing limit is not newly proved. |
| 431/437/439 | Bounded client and owner progress during walks remains covered. Shutdown after opening the provider gate does not prove cancellation while closed. Optional-tool lint still needs a working selected tool and no retained missing-tool state. |
| R2 cleanup (456) | Node 22 shard 1 timed out after ten seconds in `step-down-helpers.ts:43` after `test/daemon/handover.test.ts:66`. Not a reported handover assertion failure. Stop errors discarded and PID presence alone cannot locate the delay. Nine disposable executions per Node passed, not a waiver. No code, workflow or timeout change. If repeated, capture stop reply, identity, exit and reaping separately. |

Fix B1 and both B2 schedules. Repeat affected controls, independent review,
actual exact-SHA platform and full CI gates, package identity and installed
recovery. Re-pair measurements for changed performance paths. Pending or
unavailable checks are unverified, not additional source findings. No
release is authorized by this review.
