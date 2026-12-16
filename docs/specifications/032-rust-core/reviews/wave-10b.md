# Wave 10b: host evidence and concurrent edit dispatch

**FAIL 1c4c923db09845910641b5476294c5071b3afa5e**. Two proven blockers, one should-fix, zero nits. A quiet sibling can erase an owed Claude wake (032-310). A command hold stops only one of two cancellable Vitest passes (032-314). Neither is a D15 presentation difference.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`. Independent review of `dfe3a5ba70ddd099be6cc885c5a8ca3c6b5fb625..1c4c923db09845910641b5476294c5071b3afa5e`, [rows 032-310 through 032-314](../tasks/wave-10b.md). Abridged output before adding this review:

```text
git rev-parse HEAD origin/cand/032w10b
1c4c923db09845910641b5476294c5071b3afa5e
1c4c923db09845910641b5476294c5071b3afa5e
git ls-remote origin refs/heads/cand/032w10b   1c4c923db09845910641b5476294c5071b3afa5e
git diff --check dfe3a5ba70..1c4c923db0         empty, exit 0
pnpm install --frozen-lockfile                 done, pnpm 12.15.0
pnpm run check:board                           161 files, 336 rows, exit 0
pnpm run check:private                         3925 added lines, 74 files, exit 0
pnpm run lint                                  5505 files, 3 warnings, 2 infos, exit 0
pnpm run typecheck; pnpm run build             both exit 0, no tracked drift
```

Disposable Linux x64 boat.dev checkout at the pinned SHA. `C=~/.cargo/bin/cargo` (1.100.1) from `rust/`, dev/test debug info off, debug assertions on. Each Node first on `PATH` and as `SQUEAL_NODE`, the other as `SQUEAL_PEER_NODE`. `SQUEAL_REAL_HOSTS=1`. Counts are passes per invocation. Separate throwaway test extensions below are not counted as clean-tree passes.

```text
T="$C test --locked -j 2"; D="$T -p squeal-daemon --features daemon-allocator"
A="$T -p squeal-engine --test assembly"; S=--test-threads=1
                                                         26.13.0  22.19.0
$C fmt --check                                            exit 0   exit 0
$C clippy --locked -j 2 -p squeal-states -p squeal-hooks -p squeal-scheduler -p squeal-engine -p squeal-daemon --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
                                                          exit 0   exit 0
$C build --locked -j 2 -p squeal-cli --bin squeal          exit 0   exit 0
$T -p squeal-hooks -p squeal-scheduler                   1+122+53 1+122+53
$A --lib                                                   14+50    14+50
$A -- --ignored remote::routing:: cancel:: groups:: kit:: $S   49       49
$D --lib -- pin_entry slow:: $S                                33       33
$D --lib -- --ignored pin_entry slow:: fast::live::envelope:: $S
                                                               55       55
$D --bin squeal-dev --test hook_protocol --test hooks_and_settlement --test store_and_engine -- $S
                                                    14+62+263+71 14+62+263+71
$D --test daemon_service -- launch::process:: $S                 3        3
$D --test hook_process -- --ignored history::idle:: history::attribution:: history::first:: history::limits:: endings::slow:: pi:: opencode:: $S --nocapture
                                                               33       33
node --test --test-concurrency=1 shims/pi/*.test.mjs shims/opencode/*.test.mjs
                                                               62       62
$D --test store_and_engine -- --ignored kit:: $S                1        1
```

`kit::journal_matrix` reported `K1-K10: 66 PASS, 3 KNOWN (Vitest K4/K5/K10, 011 C12), 0 FAIL, 0 UNEXPECTED PASS` in each Node order.

`git diff --name-only` empty for `src/`, `plugins/`, `rust/Cargo.lock`; no additions matching `:(glob)**/tests/*.rs`. Workspace `unsafe_code = "deny"` intact. `$C tree --locked -p squeal-cli` shows rustls 0.23.49 and no daemon or engine. No openssl-sys, native-tls, aws-lc-rs, tokio, reqwest or hyper in the lock. Scratch Main writes and disposable host homes only in the reviewed paths and probes. No live user store test. The systemd user-bus launch probe stayed ignored.

`squeal status --wait 60000` on the changed paths selected `test/policy/board-layout.test.ts`, current at revision 0. No Rust or shim verdict there. Unscoped wait returned quiet, zero known failures, 1 of 2893 unknown (lookup-only `test/checkout/left-under.test.ts`). The review file selected no tests. No local full Vitest suite.

`gh run list --commit <sha>` and `gh run view <id> --json headSha,status,conclusion,attempt,jobs`: exact SHA, attempt 1. Rust `49782479461` passed Ubuntu x64, Ubuntu ARM and macOS 26. Private material `49782479409` passed (local denylist empty). Rust parity `49782479475` failed, Clone daemon 126/127 on the floor-first pairing, see S1. No TS CI listed.

## Blockers

Paths below are relative to `rust/crates/`: D = `squeal-daemon`, E = `squeal-engine`, H = `squeal-hooks`.

### B1. Proven, 032-310: a quiet file ends launch observation for the entire idle scope

D `src/bin/squeal_dev/hook/provider/wait.rs:78-105,138-149`. `needs_producer` returns false on the first current, missing or rekeyed file. A current PASS need not be news. Before the target registers, Stats can still find only the sibling root. The unbound Admit then runs history, which has no live queue for the outstanding key. H `src/stop/idle.rs:85-95` drops that key too. D `src/service/hooks/drive/idle/history.rs:108-122` commits the trim. Later registration cannot put the key back in this wait.

**Real process counterexample, both Node orders.** In a separate scratch copy extend D `tests/hook_process/history/idle.rs::idle_waiter_crosses_launch`, keeping the inotify launch barrier, original session, generation and turn. Set `runner.tierSize: 1`, add a gated passing `a.test.mjs` beside the helper edit. Stop saves running a and queued x. Release a, observe a current PASS and x running, then reap the old owner before x finishes. Cross the held peer launch. Observe the saved files before binding the target. Register it separately, verify x really starts again at the saved key, then release its failure without a prompt. With an 8 s waiter, `$D --test hook_process -- --ignored idle_waiter_crosses_launch $S --nocapture` gave:

```text
at Stop saved ["app\0a.test.mjs", "app\0x.test.mjs"]
held: true
after Ready: Some([])
same key, before failure: Some([])
x.test.mjs: current true, revision 1, fail 1
waiter: 0 (empty stderr); expected 2
```

**Repair:** use a read-only scoped news hint, distinguishing a wake from a history-only trim. Reuse D `src/consumers/idle.rs::scoped` planning inputs. Admit promptly for eligible news, but do not surrender another still-matching unresolved key merely because a sibling is quiet or moved. Simply waiting for *all* files to be current would hide an early failure behind a long runner. Keep the original deadline, turn, policy, cancellation and Ready checks, one Stats and one Admit. Pin both completion orders, including the silent sibling and broken stderr.

### B2. Proven, 032-314: a worktree-wide command hold misses the batch Stop

E `src/assembly/run/flight.rs:48-65` makes `cancel()` choose just the foreground edit via `cancel_with`. D `src/registration/remote/mod.rs:99-106,134-138` handles `exec-begin` with a live hold by calling `e.cancel()` once, then waiting for `!executing`. The desk does not submit a second Stop. Hold suppresses new starts, not existing runs. The omitted batch can block command placement until it finishes or hits its ordinary runner timeout. This breaks 030 D3 and the all-cancellable-tiers behavior of `src/core/scheduler/step.ts:204-213`. Shutdown's two-flight loop does not run on this path.

**Real Vitest counterexample, both Node orders.** In a disposable copy of E `tests/assembly/groups.rs::slow_stop_while_the_edit_is_running_preserves_both_writes`, keep both gates shut. Instead of the targeted slow cut, use the desk's engine sequence `e.hold_until(Some(100_000)); e.cancel().unwrap();`. Step to the first result and exact-ack it. Check execution and whether a first slow Stop can still be submitted. `$A -- --ignored groups::slow_stop_while_the_edit $S --nocapture`:

```text
Got: b.test.mjs Cancelled
delivered Some(Stop)
still executing: true
new slow Stop submitted: true
```

`cancel_tier` returns false on an existing cut. This proves omission, not just a slow receipt. This was an engine probe, not a CLI invocation.

**Repair:** keep foreground and addressed cuts for independent cancellation. Make the command-drain operation request Stop on every live flight before waiting, even if the first submission errors or the edit is already terminal awaiting ack. Retain independent receipts, the two-second grace, capture and exact ack. Test an actual held `exec-begin` with both gates shut and require both Stops without manually releasing either test.

## Should-fix

**S1. Proven CI failure, plausible setup race, 032-313.** `gh run view 49782479475 --log-failed` shows `combined_overflow_and_lost_vote_leave_both_news_and_count_owed` at D `tests/service/fast/envelope.rs:96:6`: `not ready to request tests`. `combined` now runs at 8000 and 210000. It adds y after registration, takes `h.evidence`, opens the consumer, then unwraps a separate named request for x. A fresh observation is not a readiness lease. E `src/assembly/groups.rs:33-36` rejects before enqueue or promotion; no combined Stop, cut, vote or `beside:` dispatch has happened. Both widths passed in each serial review run. The CI log cannot identify which width or readiness predicate changed. This is not evidence that the envelope spent incorrectly.

Create both files before registration or synchronize the fixture's named request with a fresh inventory. If retrying, bound it and distinguish a definitive pre-mutation refusal from an ambiguous send. Never replay Groups or a lost response. Keep both vote and writer assertions. Require green exact-candidate parity before landing.

## Nits

None.

## What fits

- **032-310 outside B1:** pending scope and stamp share a Main snapshot. Launch contention is not absence. The pre-pin shared probes drop before waiting. A seen Starting incarnation must match Ready. Busy lifetime, invalid peers and changed policy do not authorize a launch, fallback or replay. The single-key host test and desk controls pass. Isolating the listener's descriptor table, parking the Linux waiter outside an open Main descriptor and recovering the fixture-only exclusion guard preserve the tested refusal and debt checks.
- **032-311:** `compare_native_prior` uses `live_requester` after bind, returns before drive and keeps history exclusive. Deadline, quiescence, mutation Busy and replacement Conflict remain meaningful. `pin_entry` gates actual post-bind comparison and first Slow Poll in both orders. The process test checks rotation, stale Poll and Cancel, one gated start and terminal payment. Prompt rotation uses durable turn state, not a wall-clock inequality. `Family` unwinds under `CHILDREN`; the guard drops before panic resumes.
- **032-312:** Main `results::apply` reads prior shared check/key pairs before replacement, excludes unresolved startup paths and records both flip directions. Accepted states and witnessed dormant hits update worktree failure keys and run/time producers independently of transitions. Unknown is not a producer. Independent 1024-entry maps, rollback, same-key cross-root replacement and 011 C5 advice have targeted coverage. A peer replacing the same fingerprint does not inherit the original caller frame. The owner samples nullable one-minute load per CPU outside SQL on launch, not from scheduling defaults or completion. It follows the pending flight and is stored only for a failing accepted run.
- **032-313:** Fast first, registered and Slow project the assembled answer, not the seed. Codec checks remain. Codex at 155000 `w`s gives 8000 units and one immediate policy hold in service tests. Claude's uncut oversized reply is refused before spending. Combined news and a Fast hold remain owed on rejection. No larger frame or repeated cut. The [host evidence](../research/wave-10b-host-evidence.md) explicitly distinguishes the 1 MiB payload from stdout and the seed, and records the negative-slice limit for extreme display commands. All five `history::limits::` cases passed in both orders with `attribution::recorded_here` feeding the expected load and advice. No D15 waiver.
- **032-313 hosts:** The real Pi RPC checks distinguish stale synchronous refusal from a later async insert error after acceptance. OpenCode 1.18.35 serve exercises both sides of the vote, both echo/rejection orders and rejection without echo. The SDK error is injected; positive votes do not prove model delivery.
- **032-314 outside B2:** the scheduler selects an unleased same-lane edit without spending a backlog turn. `passes.rs` gates peer replies rather than injecting the lane. Distinct fast, slow and `beside:vitest` PIDs exercise success, labeled crash, cancellation and loss during close. Per-run input evidence, `DispatchEvidence`, launch load, tokens, wrong-ack rejection and fast reuse are checked. The opposite completion order uses local Vitest. For a requested remote Stop, protocol 1 submits stop and signal before waiting and requires both receipts. Capture precedes close. At 1999 ms the cut can still wait; at 2000 ms loss fences publication without erasing raw evidence or the other pass.

## Next inputs

Repair B1 and B2 independently and stabilize S1. Preserve [Wave 10a R6](wave-10a-r6.md#next-inputs) on each flight, including during hold drain. Run both Node orders and recheck all three CI runs on the repair SHA.

**Performance unverified on this SHA.** The worker's release table reports 2/6 timely zero-wait Stops, three misses with server debt and one paid before SDK timeout with no continuation by the observation cut. All six 1500 ms samples were timely. These are measurements, not a passing 500 ms gate or proof of permanent loss. The review reran installed-host races in debug, not the release-only timing loop or 155000 process cell. Repeat both on the integrated release build in 10c-2, separating lookup, answer, verdict, SDK and provider observation. Do not extend 500 ms. Process 6c paired results are pending for 032-319 through 032-322: TS 0.1.812 vs release Rust on quiet boat.dev, `ref`, `wt-3`, `wt-6` three times with code, coverage and Oxlint, plus `size-l`. No benchmark run here.
