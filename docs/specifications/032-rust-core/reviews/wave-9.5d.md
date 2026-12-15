# FAIL 9761086f8ef41a5bc1aa2e8ce488a9081e2d399d

`cand/032w9.5d`, `743e1a9141..9761086f8e`, rows 032-301 to 032-303. **16 proven blockers, 0 should-fix, 0 nits.** The carried publication and force fixes pass. The new lane and assembly lose or misclassify real results, skip configured placement and miss lifecycle guarantees. The documented CLI help example fails.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`. Clean review tree. Heavy checks on a separate Linux x64 boat.dev checkout of the same commit, scratch stores and fake peers only. Output excerpts:

```text
git rev-parse HEAD                      9761086f8ef41a5bc1aa2e8ce488a9081e2d399d
git diff --shortstat 743e1a9141..HEAD   113 files changed, 10060 insertions(+), 189 deletions(-)
git diff --check 743e1a9141..HEAD       exit 0
git diff --name-only 743e1a9141..HEAD -- src plugins   (empty)
pnpm install --frozen-lockfile          exit 0, pnpm 12.15.0
pnpm run lint                           Checked 5490 files. No fixes applied. 3 warnings, 2 infos, exit 0
pnpm run typecheck                      exit 0
pnpm run build                          exit 0
git status --short                      (empty)
pnpm run check:board                    161 files, 326 open and Triage rows, ok
pnpm run check:private 743e1a9141        10060 added lines in 113 files, ok (local private denylist empty)
cd rust                                 rustc 1.100.1
~/.cargo/bin/cargo fmt --check          exit 0
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote -p squeal-scheduler -p squeal-engine -p squeal-daemon -p squeal-cli -p squeal-wire --all-targets -- -D warnings   exit 0
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --all-targets -- -D warnings   exit 0
cargo build --locked -j 2 -p squeal-cli   exit 0
```

`cargo tree --locked -p <crate>` for each of `squeal-cli`, `squeal-remote`, `squeal-engine`, `squeal-daemon`, host and `--target` each of `{x86_64,aarch64}-unknown-linux-musl` and `{x86_64,aarch64}-apple-darwin`: 20 successes, zero `openssl` (including `openssl-sys`), `native-tls`, `aws-lc-rs`, `tokio`, `reqwest` or `hyper`. **Zero `squeal-daemon` and zero `squeal-engine` in all five CLI trees.** Resolution, not a local cross-build.

Four independent cells: Node 26.13.0 and 22.19.0, each with a real and a symlinked `TMPDIR`, fresh scratch `HOME`, `SQUEAL_NODE` at that Node and `SQUEAL_PEER_NODE` at the other. Same result in each, zero failures:

```text
cargo test --locked -j 2 -p squeal-remote -p squeal-cli -p squeal-scheduler --no-fail-fast
  remote 356 passed; CLI 16 + 54 passed; scheduler 10 + 10 + 12 + 8 + 1 + 10 passed
cargo test --locked -j 2 -p squeal-engine --test assembly -- remote --include-ignored --test-threads=1
  3 passed; 103 filtered out
cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test store_and_engine --test daemon_service -- remote --include-ignored --test-threads=1
  1 + 5 passed; 152 + 145 filtered out
cd ..
SQUEAL_BIN=$PWD/rust/target/debug/squeal pnpm exec vitest run test/contracts/cli/
  5 files, 293 passed, including 277 cli.parity cases
```

- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 743e1a9141..HEAD)`: revision 0, selected `test/policy/board-layout.test.ts` current, no known failures. One unknown in the worktree. No Rust closure. The review path alone at revision 1 also has no test closure. No local full Vitest run.
- `gh run view <id>` at the full SHA above: Rust `49619381686` success on macos-26, ubuntu-24.04 and ubuntu-24.04-arm (attempt 2); Private material `49619381666` success; Rust parity `49619382257` success (attempt 2).
- Step 6c: `743e1a9141` vs `9761086f8e`, daemon and scheduler. No paired scorecard or pending benchmark job supplied. Unverified, not a failure. The shipped launcher still runs TypeScript; D12 puts the comparison against the tuned baseline in Wave 10.
- Additional probes below used throwaway Rust drivers linked against the test build and `squeal-remote/tests/remote/lane/{real,peer,lifecycle}.rs` on Node 26.13.0. No product or test changes. Rust paths below are relative to `rust/crates/`.

## Blockers: 032-301

### B1. Closing a comparing host waits for the call deadline (proven)

`squeal-remote/src/lane/lifecycle.rs:157-191`, `lane/sleep.rs:20-35`, `lane/mod.rs:245-259`. A peer marked entry into `coreEnvironment`, withheld that answer and would answer `close` immediately. `Lane::close()` returned `Ok(())` after **2.990 s** with a 3 s call and 500 ms close budget. The default call is 120 s. Shutdown sees no session until comparison and warmup finish. Even for a published host, `Session::close` needs the mutex held through blocking calls such as `admit` (`lane/submit.rs:71-75`).

Give shutdown an independent cancellation handle as soon as the host exists, without making it ready. Abort the outstanding call, reap once and drain the connect. Port `test/runner-host/remote/lane-close.test.ts:107-113` and repeat with a withheld admission.

### B2. Sleep both changes the key and blocks work that need not wait (proven)

`squeal-remote/src/lane/sleep.rs:54-64,90-96`, `lane/planning.rs:222-239`, `lane/compare.rs:258-260`, `lane/placement.rs:88-110`. Local planning, `remote-key`, Linux x64 here and arm64 there: the same environment had `core.arch=arm64` when ready, **no `core`** after sleep. Only the discarded session retained the verified core. `squeal-engine/src/assembly/remote/discover.rs:45-56` then selects the local identity. Separately, with the sleep callback gated, `whenLost: local`, no `awaitConnect`, a background run was still blocked at 400 ms (`Err(Timeout)`). `begin` waits even before checking cancellation or tier.

Retain the verified core while asleep, clear on loss, replace on verified reconnect. Wait for sleep only on a waiting reach, interruptibly for a run. Regress the above and cancellation during sleep against `src/core/runner-host/remote/lane.ts:714-733,1656-1658` and `lane-sleep.test.ts:54-64`.

### B3. An unavailable Git classifier discards a proven sibling (proven)

`squeal-remote/src/lane/proof.rs:160-181`, `lane/placement.rs:178`. Two-file peer: return the expected proof plus `generated`, observed only by B, unsynced and absent here. Make Git unavailable just before the reply (moved the scratch `.git` aside). Instead of keeping A and refusing B, `Lane::run` returned `Err(Other(... git ls-files ... exited 128: fatal: not a git repository ...))`. `tree_paths_for(...)?` aborts the tier before checking the independent remote-only evidence.

Use the conservative in-tree fallback from `lane.ts:1164-1174` on this classification failure only. Do not waive proof. Test A survives, B remains refused and A's coverage is retained.

### B4. A minimum wider than the machine starves forever (proven)

`squeal-remote/src/admission.rs:36-46,251-278`. Empty `MachinePool::new(3,3)`, `HostAdmission`, `want=least=4`: **grant 0**, even on an otherwise idle machine. No release can change that. This is the new in-process admission API, not the separate JS host pool. `src/core/capacity/pool.ts:337-339` caps the minimum at achievable capacity; `test/runner-host/remote/admission.test.ts:507-528` requires 3 once the competing work clears.

Normalize the minimum to the lesser of wanted and the pool's permanent maximum, not currently free width. Cover background and checkpoint, with one permit held and after its release.

### B5. Late cancellation bypasses the repository guard (proven)

`squeal-remote/src/lane/settle.rs:73-80,98-103`, `lane/attempt.rs:155-173`. Return a proven report with a `fatal: not a git repository` file error. Set `run.cancel` in the `run proven over` log callback to pin the race. Result: `end: completed`, the file still in `completedFiles` and `fileErrors`, `cancelled true runs remotely true`. Only coverage was filtered. The false failure stands and the next placement repeats it.

Guard and strip these files before the cancelled return. Remember them for local placement, but start no fallback on cancellation. Keep unaffected completions. Compare `src/core/scheduler/placement/placement.ts:90-99,127-133` and `lane.ts:949-957,1003-1004` (021 D19.2).

## Blockers: 032-302 and integration seams

### B6. An expected cross-machine placement becomes whole-flight loss (proven)

`squeal-engine/src/assembly/remote/proof.rs:70-87`, `assembly/run.rs:197-211`, `assembly/drive.rs:22-42`. Under `remote-key`, a Linux-keyed test reading an ignored local input runs here on macOS, while its sibling stays on Linux. `lane/placement.rs:79-85` and `lane/attempt.rs:49-55` correctly tag the two cores. `provenance` returns an error at the first differing machine. `poll_run` propagates it before saving the report; the engine retires the hosts and loses the flight. Even a single `alwaysLocal` file hits this path.

Handle actual versus selected core per file. Store only at the actual key when available, leave the requested mismatched key unknown with the reason, and accept the matching sibling. Keep rejecting fabricated local tags. Test a mixed `fileCores` report through persistence, not just report merging. See 026 D8.5/D10 and `src/core/scheduler/record-tier.ts:213-257`.

### B7. Proof weighs scratch and runtime paths the key excludes (proven)

`squeal-engine/src/assembly/remote/proof.rs:15-39`, `squeal-remote/src/lane/mod.rs:173-180`, `lane/proof.rs:134-155`. Assembly installs declared and created paths but leaves `proven_observed` returning every path. With `shots/` ignored, a peer reporting `written: ["shots"]`, a new observed `shots/image.png` and its remote-only unsynced proof returned **`notRun.kind=remote-refused`**. This is the screenshot case in `test/runner-host/remote/lane-proof-runtime.test.ts:119-146`. Declared runtime-only observations hit the same missing filter.

Install selection-scoped `provenObserved` from `src/core/scheduler/proven-observed.ts:30-49`. Retain known observations, closure and config proof; exclude only fresh ignored scratch below a written directory and effective runtime exclusions. Test those positive and negative cases under both loss policies.

### B8. Mapped coverage stops at a no-op (proven)

`squeal-remote/src/daemon_lane/host.rs:68-89` requests remote coverage. `lane/attempt.rs:27-62` strips it from the report and keeps the proven records separately. `lane/settle.rs:122-132` sends those only to `hooks.coverage`. Its default (`lane/mod.rs:178`) does nothing. Neither `squeal-engine/src/assembly/remote/proof.rs:15-39` nor `squeal-daemon/src/registration/remote/store.rs:131-144` replaces it. The peer test injects its own sink. Thus a successful remote run with coverage enabled cannot update `code.sqlite` (026 D9.2).

Connect the mapped-record sink to the writer with the run, file and actual key. Test a real scratch readback for a proven sibling, none for a refused file, and no records with coverage off. Do not hold a transaction waiting for the host.

### B9. A selected pytest runner bypasses the remote entirely (proven)

`squeal-engine/src/assembly/config.rs:67-80,133-143`, `assembly/remote/mod.rs:55-68,179-191`. Non-container pytest always enters `Spec::Pytest` then `Host::native` before checking the route. Only JS specs can become routed; route refresh assigns other hosts local placement. Configure pytest, `runners: ["pytest"]`, all tiers, remote planning and `whenLost: "not-run"`. After wake, even an offline target does not prevent local execution. `reference/pools.json:38-39` and 026 D8.2 include pytest.

Route eligible pytest planning and execution through the shared lane with a lazy native fallback, preserving D14's native identity. Add remote success and offline not-run cases that detect any local test process.

### B10. No dormant lookup or lookup-miss wake (proven)

`squeal-engine/src/assembly/drive.rs:132-136`, `assembly/remote/mod.rs:120-150`. Clean eligible node:test, on-demand, `match-local`, `listWhenDormant: true`: the dirty state returns before discovery every 100 ms. The setting is parsed but has no engine or daemon reader. No background inventory can adopt a stored hit, or wake on a `lookup-then-run-missing` miss. `squeal-daemon/tests/registration/remote.rs:132-154` checks no SSH then an edit wake, not a listing.

Implement 026 D27/D28's dedicated local environment/list-only call outside the owner turn (60 s permit wait, 10 s combined start/calls, 2 s close). Fence application by revision, install and wake, use the verified machine for remote-key, never run from unverified walks. Test hit, miss, disabled and wake-during-list.

### B11. The stack can bind before trying SSH (proven)

`squeal-engine/src/assembly/remote/mod.rs:107-150`, `assembly/drive.rs:132-157`, `squeal-remote/src/daemon_lane/pool.rs:188-190`. The engine wakes before wrapping a runner. With `whenFull: "wait"`, the walk itself keeps discovery gated. No lane exists. `pool_router/walk.rs:220-241` then accepts machine reach alone; static SSH acquisition constructs a target without contacting it. Replayed this order with two eligible on-demand SSH pools and `start_host` returning offline: **`pool lab: ssh box: not connected`, 0 starts**, then wrap and list: **1 start, lab unreachable**, still bound to lab. The second pool never gets a chance. The passing named-pool test wraps *before* wake.

Register a lazy first runner before the walk, including eager startup, or supply an equivalent first-host probe. Regress offline first then healthy second, slot cleanup, and refusal without spill. Keep actual exec-only reach distinct (026 D20.3-4).

### B12. Local runner hosts start even when the policy excludes them (proven)

`squeal-engine/src/assembly/remote/mod.rs:55-74` starts and closes the first JS runner to obtain identity before even creating the remote. That includes clean dormant `listWhenDormant: false`. `assembly/host/routed.rs:146-183` then starts a persistent local `Client` before wrapping each active remote runner. Even a healthy remote-planning `not-run` lane needs the local runner to start successfully. This contradicts 026 D8.3/D14.3. An identity check is not permission to load the local project adapter.

Defer local adapter startup to actual local work. Obtain required D14 identity via a verified exact-version host handshake without opening the project runner; do not infer it from PATH. Count actual starts for disabled dormant listing, healthy remote planning and first local fallback.

### B13. Remote notes retain the registration revision and can evict unrelated warnings (proven)

`squeal-daemon/src/registration/remote/startup.rs:17-22`, `remote/store.rs:99-114,131-135`. The callback captures the startup revision by value. A disk refusal or lane recovery after an edit still appears in `daemonNotes` at the old revision (`squeal-sections/src/daemon_notes.rs:70-94`). Only the last 20 rows survive, regardless of topic. Twenty changing lane messages can erase an unrelated warning. `src/core/daemon/daemon.ts:1613-1627` takes the current revision; `src/core/notes.ts:27-65` strips VT controls and retains at most three per topic before the global cap.

Use a current revision snapshot when recording each note and the shared note semantics, leaving summary and pool rows separate. Test a post-edit note and repeated same-topic replacement alongside a different warning.

### B14. Daemon-created Agent37 targets invoke the wrong ProxyCommand (proven)

`squeal-remote/src/daemon_lane/pool.rs:30-69`, `daemon_lane/host.rs:69-80` now reach the provider from the clone service. `providers/agent37/config.rs:65-91` uses `current_exe()` for `remote-tunnel`; `providers/agent37/mod.rs:206-218` immediately uses that target for `ensure_node` over SSH. In the actual service that executable is `squeal-dev`, not `squeal`. Ran `rust/target/debug/squeal-dev remote-tunnel agent37 example`: **exit 1, stdout `{"error":"Invalid"}`**. The private driver parses `agent37` as a scratch anchor (`squeal-daemon/src/bin/squeal-dev.rs:27-73`). Only `squeal-cli/src/main.rs:96` dispatches the tunnel. This breaks bootstrap before any lane or exec can use that target, independent of socket format.

Supply the trusted tunnel-capable executable explicitly to the provider, distinct from the JS bundle path, or share the hidden entry in the service driver. Preserve D2 and vendor boundaries. Exercise the generated ProxyCommand from the daemon process against a local mock, asserting a clean binary stream.

### B15. Vitest group and slow passes reuse the fast host (proven)

`squeal-engine/src/assembly/host/routed.rs:174-191,222-239` creates one generic `LaneSpec` per part and submits every run to that same wrapped runner. `assembly/run.rs:129-153` changes the lane string but still calls `self.hosts[part].run`. With all lanes remote, an edit followed by a slow pass uses the same process, with no pass-owned close. `squeal-remote/src/daemon_lane/runner.rs:26-56` implements the Vitest split but the engine never calls it. This violates the host lifetime in 026 D8.1 and `test/runner-host/remote/vitest-lanes.test.ts:21-28`.

Wrap the fast adapter with `vitest(None)` and create a pass-owned runner for each slow/group/beside pass on the same machine. Close it on completion, cancellation or error without closing the fast adapter. Assert host IDs and closes through engine dispatch, not just tier labels.

## Blocker: 032-303

### B16. Pools and alias help have the wrong exit and streams (proven)

`squeal-cli/src/main.rs:95`, `squeal-cli/src/remote/mod.rs:24-50`. Ran `pools --help`, `remote --help` and **`pools sleep --help`** (the `reference/commands.json:698-701` example) against both binaries. `node plugins/claude-code/dist/cli/squeal.mjs`: 0, `Usage:` and all three operations on stdout, empty stderr. Rust: 2, empty stdout, usage on stderr plus deprecation for the alias. This is D15 exit and command behavior, not prose wrapping.

Handle `-h` and `--help` before parsing, deprecation and environment lookup, up to `--`, with the alias using pools help. Add binary parity cases from `src/cli/main.ts:530,553-559` and `test/cli/remote.test.ts:635-644,702-709`.

## Should-fix and nits

None separately. The blockers above concern observable behavior, not synthetic JS edge cases.

## What fits and notes

- **9.5c R3-B1 (4721) closed.** `machine_share/acquire.rs:110-155` carries the private claim separately from a shared wake. `owner.rs:236-280` checks the unique predecessor, root, owner, Awake status and entire persisted record including lease stamp inside `try_change_within`, also on retry. Same ID preserves creation time. A refused edit is not serialized. `tests/remote/pool_router/publication.rs:182-289` exercises both IDs across three cycles including transient failure: two allocations, one wake, one detached unleased shared row. Foreign, deleting, duplicate and incoming-ID takeovers leave rows and call log untouched, including release.
- **9.5b N1 closed.** `tests/remote/connect/force.rs:11,29` both sends `beforeForce: true` and rejects its absence in the peer. The two readings remain independently gated.
- `squeal-remote` boundaries, token isolation, expiry and cancelled late-grant return passed. Reviewed policy filtering, tier choice including beside, per-attempt snapshots, one resend, config drift, selection-scoped declared inputs, remote `createdByRun`, mid-run edit handling, reconnect, disk recheck and explicit reach. The tests distinguish ordinary wake from overriding a disk refusal. A custom coverage callback works; that does not prove B8's daemon path.
- Scheduler handoff uses a flight generation, gives back local capacity before remote admission and reacquires on local fallback. Unbound reports distinguish lease wait. The scratch tests exercise predecessor outage, retry and replacement by a proven failure. Summary and pool have dedicated meta rows, while listing failure carries structured `notRun`. The existing status projection derives dormant and lease-wait fields from the summary.
- Accepted seams: pinned clone `Request::Remote` tag 13 with action/id-bound polling for sleep, exec begin/end/reconcile and reach-now; public `squeal-wire` observation parsers `environment_entry`, `environments`, `files`, `closure`, `affected`, `invalidation` and `InvalidatedPath::json`. No second scratch NDJSON socket required. Startup prune checks the registry sentinel and uses registration roots off the start path.
- **No SQLite transaction spanning a remote wait found.** `registration/remote/{mod,store,startup}.rs` returns owned snapshots, starts external work outside the writer and rechecks the live hold in a new placement write. The gated SSH test wrote and read `test-while-waiting=ok` before releasing SSH. CLI socket lookup also finishes the store read first.
- CLI fixtures cover list JSON, lease/keep and orphan counts, hidden alias, NDJSON daemon-first sleep, direct fallback, static SSH, corrupt replies, dry-run and actual prune outcomes. Inspected tunnel stream/usage/open-failure exits 0/2/255, stderr-only diagnostics and mock credential/header non-reflection. `remote/tunnel.rs:80-101` duplicates owned descriptors and restores original flags on drop, including partial setup. `exec_ssh.rs:102-147` confines signal install/restore and pre-reap PID signalling to three function-level allowances. The handler sets atomic bits only. No soundness defect found in these five libc wrappers. SSH quoting, PID file, TTY-only `-t`, shared ControlPath forwarding and local fallback are exercised separately from the daemon proxy failure.
- D15: no blocker for lone surrogates, malformed trailing-hyphen Punycode, raw-byte replacement aliases or extreme synthetic slot indices. No new exception to a real output, key or lifecycle contract assumed.

## Inputs for the next wave

Repair and re-review before Wave 10. Run the new probes through assembly and scratch-store readback, not only injected lane hooks. Keep D14, the D2 dependency checks and the four-cell matrix. In particular, pair a real remote-key split with the capacity handoff and a proven sibling. Exercise Vitest pass isolation and Jest through the engine. Jest is included in eligibility and routed JS startup; the three targeted engine cases use node:test, not an end-to-end Jest project.

Keep the CLI's live per-worktree NDJSON tests separate from the pinned scratch protocol until Wave 11. `exec_ssh` and `outage_text` are helper-level evidence, not proof of a complete `exec`/wait dispatcher. At cutover check the actual launcher, daemon ownership/liveness and tunnel executable together. No live cloud provider, full local Vitest suite or paired benchmark was used as evidence.
