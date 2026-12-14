# Spec 032 Wave 8b R3: FAIL

**2 proven blockers, 0 should-fix, 0 nits.** B2a still lets `Before` deny a failing pytest command. B4a now stages the lost write promptly but breaks log disposal on acknowledgement. B1, B2b, B4b and S1 close for the reviewed cases. Do not land.

## Verification

Clean `cez/72aefa73`, `export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD origin/cand/032w8b-r3 origin/main`:

```text
fe9296ba1758def446be8dd2fcc7bcdb096ebbf7
fe9296ba1758def446be8dd2fcc7bcdb096ebbf7
855dc148ba3e1c781ac811168714b3ff840ef80a
```

[Previous findings](wave-8b-r2.md) at `387b5d9e2a`. `git diff --shortstat 387b5d9e2a HEAD`: 35 files, +825/-212. Inspected `ec2b7df583`, `981c2f8273`, `285d8d1124`, `be529774c5`, `3c4b8f6116`, `fe9296ba17`. Full wave from `origin/main`: 90 files, +6059/-795. `git diff --check` clean for both ranges.

`gh run list --commit fe9296ba1758def446be8dd2fcc7bcdb096ebbf7`, `gh run view` and job logs, attempt 1:

- Rust parity `49387597254` **failure**, job `152002781335`. First Node order: 61 assembly and 9 peer passed. Terminal: 3 passed, 1 failed at `terminal.rs:143`. The step stopped before the reverse order. Both orders reproduced locally below.
- Rust `49387597273` **failure**. Ubuntu x64 and ARM passed. macOS 26 job `152002777015`, `squeal-ps/tests/model.rs:434`, `every_case_is_typescripts`: `host daemons-tests-and-pool` got `squeal-$ID(alpha).sock` instead of `squeal-0123456789abcdef.sock` first in `output.discovery.sockets`. **Unverified attribution**: no change under `squeal-ps` in the wave. Investigate separately. No green CI claim.
- Private material `49387597226` **success**.

| Command on candidate | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Done, pnpm 12.15.0 |
| `pnpm run lint`; `pnpm run typecheck` | 5483 files, no fixes, 3 warnings, 2 infos; `tsrs --fast --noEmit` clean |
| `pnpm run check:board`; `pnpm run check:private` | 161 files, 332 open and Triage, OK; 6059 added lines in 90 files, OK, empty local denylist skipped |
| `cargo fmt --check` | exit 0, no diff |
| `cargo clippy --locked -j 2 -p squeal-hosts -p squeal-engine -p squeal-daemon --all-targets -- -D warnings` | finished in 20.79 s; with `--features squeal-daemon/daemon-allocator` before `--`, 41.35 s, both clean |
| `cargo test --locked -j 2 -p squeal-hosts -- --test-threads=2` | 93 passed, 0 failed |
| `cargo test --locked -j 2 -p squeal-engine --test keying --test assembly -- --test-threads=2` | keying 32 passed, 2 ignored; assembly 36 passed, 61 ignored; 0 failed |
| `cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test daemon_service -- --test-threads=2` | 146 passed, 4 ignored, 0 failed |
| `cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored groups::pending_nudge lost_root::loss policy::overload --test-threads=2` | 3 passed in each Node order |
| `cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored --test-threads=2` | 61 passed, 0 failed per order (26.50 s, 26.75 s) |
| `cargo test --locked -j 2 -p squeal-engine --test terminal -- --ignored --test-threads=2` | 3 passed, 1 failed per order, exit 101 |

`~/.cargo/bin/cargo` from `rust/`, Cargo tests under `squeal hold`. `SQUEAL_NODE`/`SQUEAL_PEER_NODE` were the absolute nvm binaries for 22.19.0/26.13.0 then 26.13.0/22.19.0. `squeal checks` lists no Rust suite. `squeal status --wait 60000 $(git diff --name-only origin/main HEAD)` timed out at startup. Repeat: revision 0, `test/policy/board-layout.test.ts` current, no known failures. No Rust verdict (status exit 3); 1 unknown of 2892 worktree tests. No build script or local full suite. Step 6c: base and candidate above, no paired job or measurements supplied. Phase 3a defers launcher comparison to Wave 10.

Independent probes used temporary `rustc --edition 2024 --test` harnesses outside the worktree linked to the candidate libraries, the assembly and service fixtures, real pytest 9.2.0 and the scratch `squeal-dev`. `probe review_ --nocapture --test-threads=1`, `daemon review_denial --nocapture` and `probe review_mount --nocapture --test-threads=1` produced the observations below. Docker means the fixture CLI with real Python, not a live Docker daemon.

## Blockers

Paths below are relative to `rust/crates/`.

### B2a (proven, 032-279/280): a new plugin registration inherits the old pass

`squeal-hosts/src/pytest/environment/site.rs:125-135,182-205` fingerprints the entry-point text for comparison. But `environment/hash.rs:89-105` does not include that selection, and `squeal-engine/src/assembly/host/graph.rs:65-72` uses only the module. `host/python.rs:92-105` attaches the new fingerprint to discovery, not to the result that earned the pass. On rediscovery `assembly/plan.rs:262-274` accepts the old known result at the same key. Final confirmation then compares the new install with itself. This breaks 032 D15 and 032-280's requirement to allow an unproved command.

Use `squeal-daemon/tests/service/native_proof.rs`'s plugin fixture, without the interpreter shim. Keep the empty `hook_one.py` and ignored `demo-1.dist-info/METADATA`. Set `[pytest11]` to `demo = hook_one`. In `test_sample.py` use:

```python
def test_sample(pytestconfig): assert pytestconfig.pluginmanager.hasplugin('demo')
```

Settle a pass. Open a consumer. Change **only** the entry-point name in `entry_points.txt` to `other = hook_one`. The first `Before` for `pytest test_sample.py` returned:

```text
DENY The command did not run. Squeal holds current results at revision 0 for the 1 test file it runs (test_sample.py): 2 checks passed, no known failures, none inherited.
```

The daemon still reported a pass at the same key. Independent engine and direct controls:

```text
first confirm=Ok(false) changed=true
second inventory: same key=true current=true confirmed=Ok(true)
.venv/bin/python -m pytest -q test_sample.py: exit 1, 1 failed
fresh: same key=true Accepted [Fail, Pass]
```

**Repair:** bind selection evidence to the result being reused. If it differs or is missing, withhold currentness and any denial through rediscovery until fresh settlement. Cover same-module renames, not only module switches, through inventory ack, quiet, `Before` and restored evidence. Keep local inode/stat evidence out of portable keys. Respect D3 and the repair budget; escalate any required contract change.

### B4a (proven, 032-279): lost-root acknowledgement leaves the log path live

`squeal-engine/src/assembly/drive.rs:62-69` stages loss before reaping. `run.rs:279-295` clears the tier and acknowledges the result, but queues its logs until **all** retiring workers are removed. A worker finishing does not itself drain that list. `host/worker.rs:178-184` does that on a later step. This changes the lifecycle checked by `tests/terminal.rs:134-144` and described in `assembly/NOTES.md:66-73`.

Block the JS run, rename the root away and release the child. Step to loss, obtain the stale `End::Lost` batch, reject the wrong token and step once. The retry retains its launch facts. Acknowledge the right token. `pending_run()` is empty, but `missing_root_loss_retains_dispatch_facts` fails at `terminal.rs:143:5`: `assertion failed: !logs.exists()`. Same failure on CI and both local orders. This proves an acknowledgement boundary regression, not a permanent leak.

**Repair:** keep terminal staging and planner deadlines independent of retirement. Retire the acknowledged path at ack while retaining private ownership for safe cleanup until its writer exits. Do not recursively delete live scratch, block the owner on a join, or drop the retry and path assertions. Test a delayed retiree through disposal and shutdown. Run both `terminal` and `assembly` in both orders.

## Should-fix and nits

None. S1 closes below. B3 was settled in R2; the delta did not reopen its rebuild cases.

## What fits and inputs for the next repair

- **B1 closed.** `Slot::expand` serves graph and execution. Local discovery enumerates permitted variants or refuses unbounded/excessive templates. The portable local environment still hashes the templates. `src{slot}`, max 1, `src1/colorsys.py` now changes the key, withdraws the pass through inventory and confirmation, and runs to failure. Later slot plugin candidates passed. My `src{slot0}`, max 2, `src0/colorsys.py` variant also passed those checks.
- **B2a partial.** Finder source and `.pth` target changes invalidate selection. The quiet plugin switch and late `hook_one` to `hook_two` switch passed. The latter returned Silent, settled a failure at a new key and then denied for the same consumer. Neither test holds the module constant.
- **B2b closed for mounted install comparisons.** `host/container/mounted.rs` compares recorded links, listings and file digests via the pinned tree on the admission worker. The `extra.pth` tests pass both directly and at quiet wake, including reversal before journal ack. My same-module entry-point rename on the mount also withdrew in both modes, kept the launch count at one through comparison, stayed noncurrent through revert/ack, then rekeyed and failed on reapplication.
- **B4a partial.** Both planner deadlines, the retryable lost write, and nonblocking quiet retirement passed. Keep the replacement barrier at discovery, not ahead of scheduling or terminal writes.
- **B4b closed.** `squeal-hosts/src/container/runner.rs:212-245` retains the pending name and then the ID across removal errors. The worker's final close reports independently of discovery. Cancelled launch removal, persistent failure and cleanup beyond budget passed. With a 250 ms delay before each failed removal, my 100 ms shutdown returned `TimedOut` in 100.4 ms. The reaper reported `late host cleanup failed` with `docker rm failed: busy`. Three removal attempts, live marker retained, no payload.
- **S1 closed.** A computed import marks only its closure incomplete with a line. My transitive `importlib.import_module(name=name)` yielded `helper.py:4: dynamic import_module`, unkeyed and noncurrent; the sibling was keyed and current. Removal during execution and JS relisting both survived acknowledgement.
- **Hygiene.** Largest delta files: `assembly/mod.rs` and `tests/assembly/container.rs`, 299 lines each. No new unsafe, third-party dependencies, integration binaries, TS source edits or live-store writes. Only the local `squeal-hosts` dependency edge in the full wave.

Keep producer checks ahead of the disk fence, withdraw through journal ack and confirm outside SQL before spending a denial. Preserve the caller's shorter deadline across polls (registration defaults: Git 5 s, call 30 s, close 2 s). Require independent review and green exact-SHA CI on the repair.
