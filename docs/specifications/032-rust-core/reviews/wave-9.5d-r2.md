# FAIL 4e8978c7db158e63f7287a862d7d0d504a93f88e

`cand/032w9.5d`, rows 032-301 to 032-303. **Five proven behavioral blockers across four R1 repairs (B9, B10, B11, B15), one failed lint gate, one unverified path, no nits.** The other twelve R1 items and the macOS proxy fixture fix hold. The passing matrix misses failures after a successful pytest result, during dormant startup, and before Vitest pass dispatch.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`. Independent worktree and isolated Linux x64 boat.dev checkout, both clean at the candidate. R1 `bcdf32ccf1`, repair brief `369c966a76`. Command results:

```text
git rev-parse HEAD origin/cand/032w9.5d   both 4e8978c7db158e63f7287a862d7d0d504a93f88e
git diff --shortstat 743e1a9141..HEAD    159 files changed, 14030 insertions(+), 573 deletions(-)
git diff --shortstat 9761086f8e..HEAD    86 files changed, 4214 insertions(+), 628 deletions(-)
git diff --check 743e1a9141..HEAD        exit 0
git diff --name-only 743e1a9141..HEAD -- src plugins   (empty)
pnpm install --frozen-lockfile           exit 0, pnpm 12.15.0
pnpm run check:board                     161 files, 326 open and Triage rows, ok
pnpm run check:private 743e1a9141         14030 added lines in 159 files, ok (local denylist empty)
pnpm run lint                            exit 1, 5491 files, 1 error, 3 warnings, 6 infos
pnpm run typecheck                       exit 0
pnpm run build                           exit 0
git status --short                       (empty)
cd rust                                  cargo 1.100.1, dev/test debug info off
~/.cargo/bin/cargo fmt --check           exit 0
cargo clippy --locked -j 2 -p squeal-remote -p squeal-scheduler -p squeal-engine -p squeal-daemon -p squeal-cli -p squeal-wire --all-targets -- -D warnings   exit 0
cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --all-targets -- -D warnings   exit 0
cargo build --locked -j 2 -p squeal-cli   exit 0
```

`cargo tree --locked -p <crate>` for `squeal-{cli,daemon,engine,remote}` separately, host plus `--target` each of `{x86_64,aarch64}-unknown-linux-musl` and `{x86_64,aarch64}-apple-darwin`: 20 successes. No `openssl` (including `openssl-sys`), `native-tls`, `aws-lc-rs`, `tokio`, `reqwest` or `hyper`. No `squeal-daemon` or `squeal-engine` in any CLI tree (D2). Dependency resolution, not cross-builds.

Node 26.13.0 and 22.19.0, each with real and symlinked `TMPDIR`, fresh scratch `HOME`, `SQUEAL_NODE` at that version, `SQUEAL_PEER_NODE` at the other. All four cells gave the following results, zero failures:

```text
cargo test --locked -j 2 -p squeal-remote -p squeal-cli -p squeal-scheduler --no-fail-fast
  remote 366 passed; CLI 16 + 59 passed; scheduler 10 + 10 + 12 + 8 + 1 + 10 passed
cargo test --locked -j 2 -p squeal-engine --test assembly -- remote --include-ignored --test-threads=1
  13 passed, 103 filtered out
cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test store_and_engine --test daemon_service -- remote --include-ignored --test-threads=1
  daemon_service 3 passed, 152 filtered out; store_and_engine 14 passed, 145 filtered out
cd ..
SQUEAL_BIN=$PWD/rust/target/debug/squeal pnpm exec vitest run test/contracts/cli/
  5 files, 293 passed
```

- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 743e1a9141..HEAD)`: revision 0, `test/policy/board-layout.test.ts` current, no known failures, one unknown in the worktree. No Rust closure. The review file alone at revision 1 had no closure (exit 3); 0 known failures, 7 stale and 27 unknown of 2892 files, remote dormant. No local full suite.
- `gh run view <id> --json headSha,status,conclusion,attempt,workflowName,jobs`: exact SHA, all completed successfully. Rust `49639414671` attempt 2 (Ubuntu x64 and ARM, macOS 26); Rust parity `49639414534` and Private material `49639414513` attempt 1. The first Rust attempt failed in the macOS CLI `ps::a_docker_child_holding_stdout_does_not_hold_the_command` test, not the proxy fixture.
- Step 6c, daemon/store/scheduler: review base `743e1a9141`, candidate `4e8978c7db`. No paired benchmark job or scorecard supplied. Unverified, not a blocker. D12 assigns the tuned TypeScript comparison to Wave 10.

## Blockers: 032-302

I linked separate Rust drivers against the candidate test build with `rustc --edition 2024 --test` and ran them with `--test-threads=1 --nocapture` on Node 26.13.0. They use the scratch registration and write acknowledgements from `squeal-engine/tests/assembly.rs`, the fake transport from `tests/assembly/remote/routing.rs` and the candidate's `peer.cjs`. No changes to the candidate or its tests. Paths below are relative to `rust/crates/` unless stated otherwise.

### R2-B1. Confirming an unchanged remote pytest result withdraws it (R1 B9, proven)

Remote success and offline `not-run` no longer start local Python. Native fallback also passed. But continue the success case past the results ack. With `python: "./forbidden"`, project `py`, remote planning, `remote-key`, peer install hash `py-install` and no edit, I observed:

```text
revision: 0, ready: true, current: true, remote: Some("box"), phase: Some(Settled)
confirm_inputs(1001) -> Ok(false)
revision: 0, ready: false, pending: true
```

`squeal-engine/src/assembly/remote/discover.rs:50-70,120-134` takes the native identity from the peer but has no local admission. `assembly/plan.rs:44-57` therefore puts the project into the JS install roots. `keying/reads/build.rs:36-47` records the Python hash. `assembly/quiet.rs:121-139` compares it to this tree's JS dependency fingerprint (`none`). `assembly/confirm.rs:63-84` forces withdrawal. This also reaches daemon comparisons via `squeal-daemon/src/registration/drive/refresh.rs:42`.

Classify install proof by producer, not by the presence of a local admission. Keep D14 native identity, local fallback validation and real install drift checks. Regress unchanged confirmation and quiet revalidation without starting local Python, then change the peer install and require withdrawal.

### R2-B2. A local pool disables the entire dormant lookup (R1 B10, proven)

Clean committed node:test scratch tree, `baseline.onStart: "lookup-then-run-missing"`, empty seed, `start: "on-demand"`, `whenFull: "wait"`, `listWhenDormant: true`, stack `[here, box]`. `here` is a free local pool, `box` is SSH `match-local`, both capped at one. After 150 steps advancing 20 ms each: `stack dormant: starts on first code edit or squeal run (here, box)`, `ready=false`, `problem=None`. No lookup-miss wake.

`squeal-engine/src/assembly/remote/dormant/mod.rs:67-78` requires every pool to have a match-local lane unless there is a verified remote machine. Local pools have no lane. `squeal-remote/src/dormant.rs:118-134` also returns no machine here. The job is disabled before it can list. Compare `src/core/daemon/dormant-listing-wiring.ts:64-85` in the repository root and 026 D27/D28.

Determine the mode from remote pools only, defaulting to match-local. Test local-only and mixed stacks with both a stored hit and a miss. Do not waive the verified-machine requirement for remote-key.

### R2-B3. Shutdown leaves the dormant child and host permit live (R1 B10, proven)

With an eligible match-local listing, wrap the registered Node only for project `runner-host` starts. Write its PID, then `exec /bin/sleep 8` instead of answering the handshake. Wait for the marker and call `WorktreeEngine::shutdown()`. It returned `Ok(())` in 1.4 ms. **2.3 s later** the PID was still `sleep` and a fresh `try_lock()` on `dormant-listing.lock` returned `WouldBlock`. Other worktrees cannot list. This is not just a stale answer getting discarded.

`squeal-engine/src/assembly/remote/dormant/list.rs:97-117` checks the stop flag before blocking in `Session::start`. `squeal-wire/src/client/mod.rs:165-166` waits for the handshake. `dormant/mod.rs:48-61` only sets a flag and unparks; `assembly/mod.rs:286-305` returns without draining this thread. 026 D27.4 requires abort at wake or exit, not after the 10 s call budget.

Make startup interruptible, own the child through cancellation and bound the drain and permit release. Regress both wake and shutdown during a withheld handshake. Assert the child is reaped and the next listing can take the permit within the close budget, without blocking the owner on ordinary listing.

### R2-B4. A group-only Vitest pool binds without trying SSH (R1 B11/B15, proven)

Use the stack failover fixture with only Vitest, `checks: [{name:"suite", runner:"vitest", at:"stop"}]`, on-demand wait, remote planning. Pool `a` covers all runners but only `lanes: ["group"]`, target `down`; `b` is healthy `box` covering all lanes. `wake_remote(true)` reported `remote stack a, b: bound to a` and `pool a: ssh down: not connected; group runs of vitest, node-test, pytest, jest`. No remote host started. The binding persists instead of spilling to `b`.

`squeal-engine/src/assembly/remote/mod.rs:143-157` now registers before the walk, but `assembly/host/routed.rs:93-104` registers only the fast Vitest spec. `squeal-remote/src/daemon_lane/runner.rs:35-56,92-111` intersects group with edit/background and creates no lane. `daemon_lane/pool.rs:188-190` has no first connect. `pool_router/walk.rs:231-242` treats static machine acquisition as ready. The TS helpers also have a no-lane fallback (`src/core/runner-host/remote/{daemon-lane.ts:551-558,830-858,pool-router.ts:614-631}`). This is a configured test pool, not exec-only. The explicit B11 requirement and 026 D20.3-4 require the first host connect before binding.

Provide a lazy eligible first-host probe even when the fast tiers do not intersect. Keep per-pass lifetimes and true exec-only reach separate. Repeat eager and on-demand failover, slot cleanup and refusal-without-spill with group-only and slow-only first pools.

### R2-B5. An automatic all-remote Vitest group waits for local capacity (R1 B15, proven)

Single healthy `box`, all lanes, remote planning, `whenLost: "not-run"`, Vitest `suite` at `edit`, one listed file. For 200 `step_with` calls, acknowledge writes but return `None` for local offers. In the paired run I counted 66 `Ask { kind: Slow, want: 1, least: 1 }` requests. The file stayed `Queued`, with just the fast host started. Allow a local grant without changing the pool or the file:

```text
96721 start vitest
96754 start vitest
96754 run group:suite:vitest
96754 close
result remote: Some("box")
```

`squeal-engine/src/assembly/remote/mod.rs:242-267` asks the fast runner whether the group runs remotely. Its tier filter excludes slow and group. The eligible pass is only created later in `assembly/host/routed.rs:176-200`. `squeal-scheduler/src/groups.rs:200-230` thus asks for local capacity first. The new tests use explicit requests, which bypass that grant. A busy local machine can indefinitely delay work that needs no local worker.

Route scheduling by the pass's eligibility and remote width before asking for local capacity. Do not start a pass merely to query placement. Test automatic group and slow work with no local offers, plus real local placement and fallback with capacity handoff.

## Failed gate and remaining evidence

- **G1, proven:** `pnpm run lint` fails on the new `squeal-engine/tests/assembly/remote/peer.cjs:1-52`: `Formatter would have printed the following content`. Run `pnpm exec biome format --write rust/crates/squeal-engine/tests/assembly/remote/peer.cjs` from the root, rerun lint and the peer cases. This is separate from the behavioral count.
- **N1, unverified:** `assembly/host/routed.rs:178-199` handles `beside:` and closes an owned pass before handling errors. `assembly/run.rs:129-146` emits only slow/group lane IDs. I found no beside producer in the engine or scheduler. Distinct process IDs and closes were exercised for group completion and slow cancellation, not for a beside pass or a forced pass error through engine dispatch. Pin those paths before claiming end-to-end coverage. No separate nit.

## What fits and should stay fixed

- **B1:** Independent duplex shutdown covers the unpublished comparing host and a blocked admission. `lane::concurrent::close_interrupts_{unpublished_comparison,admission}` each withheld the reply, closed in under 2 s, drained the work and saw one close marker even on repeated close. The comparing host was not exposed as ready.
- **B2:** Verified core survives sleep in `Environment`, is replaced on verified wake and cleared on loss. The engine consumes that core. The gated sleep tests passed for nonwaiting local fallback, an excluded tier and cancellation of a waiting run.
- **B3/B4/B5:** The missing Git classifier preserves the proven sibling and its coverage, not the unverified remote-only file. Admission caps the minimum by wanted and permanent tier width, not free slots, for background and checkpoint. Late cancellation strips the Git failure before return, remembers local placement and preserves unaffected completions without starting fallback. The peer and held-permit regressions passed.
- **macOS fixture:** `squeal-remote/tests/remote/proxmox/proxy.rs:142-153` restores blocking mode immediately after accept, before the timeout and CONNECT read. Proxy tests passed locally on Linux and the macOS CI rerun passed.
- **B6:** `assembly/remote/proof.rs`, `outcomes/other.rs` and daemon `results/write.rs` separate actual and requested keys per file. `mixed_file_cores` and `always_local` read back scratch results, current matching sibling, unknown mismatch with both machines named, and zero local usage after retirement. `host/routed/local.rs` rejects fabricated local provenance.
- **B7:** `Inputs::select` and `kept` apply the selection to proof and observation growth. Known inputs are not fresh scratch; declared closure and config proof stay separate. Both loss policies passed the `shots/image.png` under written `shots` and runtime cases, and the unwritten or nonignored counterexamples.
- **B8:** `assembly/remote/coverage.rs` stages mapped records; `squeal-daemon/src/journal/coverage.rs` writes after the main commit. `proven_coverage` read back the actual key, decoded manifest and nonempty part in `code.sqlite`, no refused sibling, no rows with coverage off. No SQLite transaction spanning a host wait found. The gated SSH test wrote and read `test-while-waiting=ok` before releasing SSH.
- **B10/B11 positive controls:** Dedicated listing uses a 60 s permit wait, shared 10 s start/call deadline and 2 s close budget. Stored and linked hits, verified-machine lookup, ordinary miss wake, disabled listing and install/wake fences passed. With intersecting fast tiers, eager and on-demand wait both reached the healthy second pool, left one slot then zero at shutdown, and did not spill on refusal. Preserve `create_daemon_remote_deferred` then registration then `start_walk`.
- **B12:** The exact-version protocol handshake uses an inert node:test project in private temp, not PATH inference. Zero local project starts while dormant with listing off or during healthy remote `not-run` planning, one on actual fallback. Jest remote planning without a local install also passed.
- **B13:** `registration/remote/store.rs:95-146` reads the latest committed worktree revision in the note writer turn, strips VT controls and applies three per topic before twenty total. The post-edit note matched the live revision and retained an unrelated row. Pool and summary remain separate metadata.
- **B14:** `squeal-dev` dispatches `remote-tunnel` before scratch parsing. Its generated Agent37 ProxyCommand returned exactly `[0,255,42]` over loopback TLS/WS, exit 0. Usage/open failures exited 2/255 without stdout diagnostics. Spec 029 D1 boundaries passed. Reviewed duplicated descriptor ownership, flag restoration and the CLI signal wrappers. No unsafe soundness defect found.
- **B16:** In each cell I compared Rust stdout with `node plugins/claude-code/dist/cli/squeal.mjs` for `pools`, `remote`, `pools sleep`, `remote-tunnel`, each with `-h` and `--help`. All 32 comparisons equal, exit 0, Rust stderr empty. Raw Node 22 alone emitted its SQLite experimental warning, not alias deprecation. Binary tests cover invalid registration, bypass before `--` and no bypass after it.
- **9.5c R3-B1 and 9.5b N1:** No repair delta to `machine_share`, `pool_router/publication.rs` tests or `connect/force.rs` tests. Private predecessor, successor protection, publication retry/release and the two independently gated `beforeForce` readings passed. No D15 exemption for a real binding, lifecycle, result or command difference. No synthetic byte alias, Punycode, surrogate or slot-index case counted.

## Inputs for the next wave

Repair and re-review before Wave 10. Run the five discriminating cases through assembly, including confirmation after ack, permit availability after abort and placement before dispatch. Retain the scratch-store readbacks, four cells, D2 trees and exact-SHA CI. No live cloud provider or shipping launcher was exercised.
