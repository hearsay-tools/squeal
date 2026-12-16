# Wave 10a review: kit and CLI gate

**FAIL cfa3951282fa93d6419192b3f7c890b81507543b**. Two blockers, zero should-fix, one nit. Rows 032-304 through 032-309. Range `57f9610e95ec31cd4a2965eb0e103c77e4f0a681..cfa3951282fa93d6419192b3f7c890b81507543b`.

## Verification

Clean candidate, `GIT_NO_REPLACE_OBJECTS=1`. Outputs abridged. Rust commands from `rust/`; `C=~/.cargo/bin/cargo`. `squeal` denotes the installed launcher. No local full suite.

```text
git rev-parse HEAD
cfa3951282fa93d6419192b3f7c890b81507543b
pnpm install --frozen-lockfile              325 reused
pnpm run lint                             5495 checked, 3 warnings, 2 infos, exit 0
pnpm run typecheck && pnpm run build       exit 0
git status --short                        no output before or after checks
squeal status --wait 60000 test/kit test/contracts/cli
Named test files at revision 8: no known failures; 11 test files, each with a current result
Worktree: known failures 0; not current: 1 of 2893 test files (1 unknown).
$C fmt --check                            exit 0
$C tree --locked -p squeal-cli --edges normal
rustls v0.23.49; no native-tls, openssl, squeal-daemon or squeal-engine
$C test --locked -j 2 -p squeal-wire --lib client::tests::session
7 passed; 0 failed
$C test --locked -j 2 -p squeal-engine --test assembly proof::graph -- --test-threads=2
8 passed; 0 failed
$C test --locked -j 2 -p squeal-engine --test assembly kit:: -- --test-threads=2
2 passed; 0 failed; 3 ignored
$C build --locked -j 2 -p squeal-cli       exit 0
# Repo root, Node 26.13.0. Default affected results alone do not exercise SQUEAL_BIN.
SQUEAL_BIN="$PWD/rust/target/debug/squeal" squeal hold -- pnpm exec vitest run test/contracts/cli/
Test Files  5 passed (5)
Tests  315 passed (315)
```

For each Node executable (`22.19.0`, `26.13.0`), with `SQUEAL_NODE="$runtime"` and its `bin` first on `PATH` for Cargo:

```text
node --import tsx test/kit/export-plans.ts --export <temp-file>
69 forms: 12 + 13 + 11 + 11 + 11 + 11; identical SHA-256 on both:
579be1d1db5ea46a6ab15eb62be1181d7bd3eb691bd7fc4cc05faad7f022b23e
$C test --locked -j 2 -p squeal-engine --test assembly -- cancel:: kit:: --ignored --test-threads=2
22.19.0: 9 passed; 0 failed
26.13.0: 9 passed; 0 failed
$C test --locked -j 2 -p squeal-daemon --features daemon-allocator --test store_and_engine -- kit:: --ignored --test-threads=1
22.19.0: K1-K10: 66 PASS, 3 KNOWN (Vitest K4/K5/K10, 011 C12), 0 FAIL, 0 UNEXPECTED PASS
26.13.0: K1-K10: 66 PASS, 3 KNOWN (Vitest K4/K5/K10, 011 C12), 0 FAIL, 0 UNEXPECTED PASS
```

**Candidate CI** (`gh run list --commit <sha>`, `gh run view <id> --json jobs`, `gh api repos/hearsay-tools/squeal/actions/jobs/<job>/logs`):

- Private material 49691148113 and CI 49691148080 passed, including all six Node 22 shards and Node 24/26.
- Rust 49691148158 passed Ubuntu x64 and macOS, **failed** Ubuntu ARM job 153064887427: `unsafe_socket_silent_listener_and_invalid_root_are_not_absence` unwrapped `None` after dropping the listener (`squeal-daemon/src/bin/squeal_dev/hook/engine/tests.rs:266`). Unchanged test and lookup code.
- Rust parity 49691148024 passed Node 22 binary parity (315/315), both engine pairings and daemon build/lint. **Failed** job 153064886961 on the second daemon pairing. `live::proof::linked_worktrees_survive_owner_loss` found the host process still present immediately after quiet (`squeal-daemon/tests/live/proof.rs:104`). The first pairing passed. Same failure as [9.5d R3](wave-9.5d-r3.md). CI skipped dedicated kit and native hooks. Local matrix results are not a CI pass.

Neither CI failure is newly attributed to this range. Track both separately before landing. The one unknown Squeal file was `test/checkout/left-under.test.ts` (lookup-only baseline), no tests queued.

**Benchmark (process 6c): unverified**, no paired result for this SHA. 032-319..322 still owe the private bridge and boat.dev run: TS 0.1.812 (`ace84ed8f3eb`) versus the release-built Rust candidate, alternating `ref`, `wt-3`, `wt-6` three times with code, coverage and Oxlint, plus `size-l`. B2 measures selection, not benchmark latency.

## Blockers

### B1 (proven, 032-305): a late stop can erase an already returned failure

`rust/crates/squeal-engine/src/assembly/run/flight.rs:101-142`, `drive.rs:23-39,72-73`, `host/events.rs:45-47`. The board requires the engine to drain terminal evidence before force kill. `Flight::poll` waits for delivery before taking the run. A receipt error exits via `?` before `Run::try_take`. Even the deadline fallback cannot protect a reply from host loss: `drive` drains host events before polling the run, and the error path retires the hosts and calls `lost()`, clearing both call and report. The wire test at `squeal-wire/src/client/tests/session.rs:258` retains the reply by calling `call.wait()` after the receipt times out. The engine does not preserve that guarantee.

**Reproduction.** External Rust probe against the clean candidate libraries, twice on each Node. Use `tests/assembly.rs`'s `Scratch::new` and change `n.mjs` to `export default 2;` so the real node:test check fails. Point `Registration.cli` at a temporary module importing the committed `squeal.mjs`. Wrap `stdout.write` to forward the unchanged frame first, then save a marker containing the frame with `completedFiles`. In the fault arm only, stall the host event loop for 3,500 ms immediately after this write (default grace 2 s). Enable the kit. Step and ack until executing. Wait without stepping for the marker plus 25 ms. Submit `cancel_with(Stop)` before the next owner poll, then step every 5 ms, ack results and inspect `take_kit_run()` and `control().last_loss`. The marker contained a nonempty `completedFiles` and `outcome: fail` in both arms. No fabricated report or receipt.

```text
# No stall
whole failure transmitted: true
end=Completed decision=Accepted failure=None
raw end=Some("completed") ack=None loss=None
# Host stalls after the same terminal write
whole failure transmitted: true
end=Lost decision=Stale failure=None
raw end=None ack=None loss=Some("runner host: cancel #6 timed out")
```

This is evidence loss, not a false pass or a confirmed cut. A whole failing file disappears because the subsequent cancellation RPC stalled. `failure=None` is the run-level field, not the check outcome.

**Repair and proof.** One engine worker: collect and retain the terminal independently of cancellation receipts, including on the host-loss path before retirement. Preserve raw evidence through ack. Keep loss and stale-publication fences, never certify interruption without delivery, and bound the wait. Test the above ordering at the engine boundary, plus timely delivery, a negative receipt, a missing receipt with a crash report and genuine loss without a report. Cover the analogous receipt-first loop at `host/routed/local.rs:103-118` too (plausible there, reproduced on direct JS only). No wire format change.

### B2 (proven, 032-304): three unrelated adapter edits select the node:test kit

`test/kit/node-test.test.ts:7,27-36` imports `./plan.js` only to check exported K5 and K10 variants. `test/kit/plan.ts:5-8` imports every pack, linking this runner-specific test to all adapters. [Spec 016 goal 8](../../016-extensions/spec.md) says: “An edit inside one runner's folder re-runs no other runner's kit file.” The source-folder boundaries test is green but does not check this test-side import.

**Reproduction.** On clean revision 8, run `squeal status --wait 60000 --json src/runners/<runner>/adapter.ts` separately. Filter `selection.testFiles` to `test/kit/`. Selected basenames:

```text
pytest  node-test.test.ts  plan.test.ts  pytest.test.ts
jest    jest.test.ts       node-test.test.ts  plan.test.ts
vitest  node-test.test.ts  plan.test.ts  vitest.test.ts
squeal impact src/runners/pytest/adapter.ts --json
path: test/kit/node-test.test.ts, mechanisms: ["import"], seconds: 4.477325589
```

The seconds are an impact estimate. The extra selection is real: it includes all 13 node:test plays, not just the export assertions.

**Repair and proof.** One kit worker: move the preload and slow export assertions to the all-pack plan tests and remove the `plan` import from the node-only suite. Keep every assertion. Repeat the three selectors; each should keep its own runner kit and omit `node-test.test.ts`. Check a node-test adapter edit still selects its own kit. Add a test-side boundary guard against importing the matrix into a runner-specific kit.

## Should-fix

None separate from B1 and B2.

## Nits

**N1 (proven).** `git diff --check 57f9610e9 HEAD` reported `docs/specifications/032-rust-core/tasks/wave-10a.md:152: new blank line at EOF.` Trim the trailing empty lines on the next docs edit.

## What fits

- **032-304.** No runner names in `driver.ts`. Both sides score ordered evidence through `Assertions` and the same verdict rules. Reach retains package lookup ancestry and last-run reads; switching or restarting clears those reads. `lacks` also checks the environment, `holds` requires a closure, and direct needs a direct hit or a mark. Errors, non-completed runs, missing or surplus facts, unlisted failures and closed gaps cannot turn into accepted gaps.
- **032-305.** Protocol 1 unchanged. Stop submits both controllers up front; step-down sends only the reasoned signal. Both requested receipts must be positive for verified JS delivery. Live tests cover three Vitest cuts including `it.fails`, Jest, node:test and native pytest, then recovery. Native and routed flights expose hard stop only. These checks do not cover B1.
- **032-306.** `graph.py` catches `SyntaxError` per parsed file, keeps the package chain and unrelated edges. K3 reaches raw file-error and repair. Dynamic K4/K5/K10 retain incomplete publication guards while observations grow. A raw outcome is not a current-state claim.
- **032-307.** Opt-in boxed trace, one inventory/edit/tier. Disabled paths check the option without extra host queries, closure walks or report copies; no claim of measured zero cycles. Forced dispatch uses existing `Work.forced` on idle local engines. Lockless K6 proves lookup and fresh failure at an unchanged key, not automatic scheduling. K7 checks identical size/mtime and a changed hash. Raw, learned and committed evidence are distinct.
- **032-308.** `Repo::init` uses real `Scratch::initialize` and `Writers`. Journals share scratch `store.sqlite`. Dispatch stays held for `b`; restart retires `a` and opens a new journal. The runner drains each acknowledged tier. `tests/kit/readers.rs` reads `observedDirect.<project>` by test and path from `meta`, not the reverse index. The test pins ordered IDs, line counts and exact gap identities.
- **032-309.** No unexpected CLI gaps in the exercised cases. `binary-gaps.ts` unchanged (three Wave 11 path cases and nine Wave 12 old-store cases). Byte/exit comparisons include opt-in stderr, isolated registry checks and independent CI writers. `ps` covers deterministic locks and refusal, not changing live CPU snapshots. CI installs uv 0.12.2 and Python 3.10/3.13 before ignored engine tests. The broad daemon step skips `kit::`; the 25-minute serial step binds each Node and PATH and exercises both Jest majors.
- **Guardrails.** No top-level `src/`, `plugins/`, `rust/Cargo.lock` changes or new top-level Rust test binaries. Scratch writes only in the reviewed harness. Workspace `unsafe_code = "deny"` and CLI dependency boundary retained. No public parser or default changed.

## Inputs for Slice 10b

1. **032-310:** Keep the idle waiter, original turn and key through launch contention. Pin Starting through Ready, no rebind or replay. Prove a single accepted wake without another prompt. Include the separate ARM lookup failure above in triage.
2. **032-311:** After Fast bind, serialize `compare_prior` with first Slow Poll via `Owner::live_requester`, never nested. Release before driving. Test both orders, one rotation, old nonce rejection, one dispatch and terminal hold.
3. **032-312:** Sample nullable one-minute load per CPU at tier start outside SQL. Carry through `PendingRun` to capture. Compare prior same-key evidence before replacement, update producer/load/flip records in one Main transaction, then exact ack. Bound histories at 1,024; prove rollback and cross-root replacement.
4. **032-313:** Test oversized policy payment and refusal against matched TS inputs, Pi synchronous rejection and OpenCode wake/echo races on real hosts. Preserve the 500 ms overhead budget at waits 0 and 1,500 ms in release measurements on boat.dev.
5. **032-314:** Give real `beside:` edits independent flight, receipts, terminal capture and write/ack ownership alongside a held batch. Carry B1's loss test into that split. Prove pass PID cleanup on success, error and cancellation with the fast adapter reusable. A group lane or synthetic label is not that proof.
