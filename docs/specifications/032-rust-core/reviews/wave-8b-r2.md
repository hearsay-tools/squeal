# Spec 032 Wave 8b R2: FAIL

**5 proven blockers, 1 should-fix, 0 nits.** B1, B2 and B4 remain open. B3's rebuild cases pass. `Before` denied a pytest run on an obsolete plugin selection. Two exact-candidate CI runs failed. Do not land.

## Verification

Clean `cez/1d9f65a6`, `GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD origin/cand/032w8b-r2 origin/main`:

```text
9d53f58ee4431d40c1989c4caf4151eab57df46d
9d53f58ee4431d40c1989c4caf4151eab57df46d
855dc148ba3e1c781ac811168714b3ff840ef80a
```

[Prior findings](wave-8b.md) at `2e199eea6b`. `git diff --shortstat 2e199eea6b HEAD`: 39 files changed, 1698 insertions(+), 313 deletions(-). Reviewed `d70324cdfc`, `12b6ac5350`, `b240ce423b`, `59ca7187f2`, `0cb0251807`, `9d53f58ee4`. Full wave: 80 files, +5274/-745. `git diff --check` clean for both ranges.

`gh run list --commit 9d53f58ee4431d40c1989c4caf4151eab57df46d`, `gh run view` and job logs, attempt 1:

- Rust parity `49379329456` **failure**. Job `151973400309`: ignored assembly cases 58 passed, 3 failed. Reproduced all three below.
- Rust `49379329278` **failure**. Linux x64 and macOS 26 succeeded. Ubuntu ARM job `151973400554`, `hook_protocol`: 44 passed, 18 failed, 2 ignored. First failure `dev_hook::desk::waiter::registered_waiter_refuses_a_launch_without_a_socket` at `squeal-daemon/tests/dev_hook/mod.rs:151`: `FileLockingProtocolFailed`, code 15, in `debt`'s scratch snapshot. The other 17 reported `PoisonError`. **Unverified attribution**: no evidence this delta caused the first SQLite failure. Investigate separately and require green CI on the repaired SHA.
- Private material `49379329368` **success**.

| Command on the candidate | Observed result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Done, pnpm 12.15.0 |
| `pnpm run lint`; `pnpm run typecheck` | 5483 files, 3 warnings, 2 infos, no fixes; `tsrs --fast --noEmit` clean |
| `pnpm run check:board`; `pnpm run check:private` | 161 files, 332 open/Triage, OK; 5274 added lines in 80 files, OK, empty local denylist skipped |
| `cargo fmt --check` | exit 0, no diff |
| `cargo clippy --locked -j 2 -p squeal-hosts -p squeal-engine -p squeal-daemon --all-targets -- -D warnings` | exit 0 in 20.21s; again with `--features squeal-daemon/daemon-allocator` before `--`, exit 0 in 44.06s |
| `cargo test --locked -j 2 -p squeal-hosts -- --test-threads=2` | 92 passed, 0 failed |
| `cargo test --locked -j 2 -p squeal-engine --test keying --test assembly -- --test-threads=2` | keying 32 passed, 2 ignored; assembly 26 passed, 61 ignored; 0 failed |
| `cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test daemon_service -- --test-threads=2` | 145 passed, 4 ignored, 0 failed |
| `cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored groups::pending_nudge lost_root::loss policy::overload --test-threads=1` | `SQUEAL_NODE` 22.19.0: 0 passed, 3 failed. On 26.13.0 with peer 22.19.0, two threads, adding `recovery::host_death native::mixed container::container_node_test`: those 3 passed, same 3 failed |

Cargo was `~/.cargo/bin/cargo` from `rust/`. Ran tests under `squeal hold`. `squeal checks` has no Rust suite. `squeal status --wait 60000 $(git diff --name-only origin/main HEAD)` at revision 0 selected `test/policy/board-layout.test.ts`, current, no known failures. No Rust verdict. Worktree: 1 unknown of 2892. No build script or local full suite. Step 6c: base and candidate above, no paired job or measurements. `status.md` Phase 3a defers launcher comparison to Wave 10.

## Blockers

Paths relative to `rust/crates/squeal-engine/src/assembly/` unless qualified. I linked temporary `rustc --edition 2024 --test` probes against the candidate rlibs outside the tree. They reused the assembly and daemon service helpers, real pytest 9.2.0, scratch stores and the fixture Docker CLI. `probe review_ --nocapture --test-threads=1` and `daemon review_entry --nocapture` report observations, not correctness assertions. Real Docker unverified.

### B1 (proven, 032-279): a slot-dependent import root leaves a stale pass

`host/graph.rs:72-89` sends the literal project environment. `host/graph.py:18-21,38-41` uses the expanded overlay only in the image. Local execution expands templates in `squeal-hosts/src/pytest/run/command.rs:149-169`. The graph watches `src{slot}` instead of `src1`. This misses an absent candidate under 007 D4 and 027 D2.

Use the native fixture with `env: {"PYTHONPATH":"src{slot}"}`, `slots: {"max":1}`, an empty `src1/` and `test_sample.py` importing `colorsys` and asserting `hasattr(colorsys, 'rgb_to_hsv')`. Settle a pass. Add `src1/colorsys.py` containing just a comment. Immediate confirmation refused, but after `reconcile()` and inventory ack:

```text
same_key=true current=true confirmed=Ok(true)
PYTHONPATH=src1 .venv/bin/python -m pytest -q test_sample.py: exit 1, 1 failed
```

A clean engine's first result was `Stale []`, not an accepted failure. The daemon did not deny this env-configured command even in the unchanged control. The stale engine claim is proven independently of denial.

**Fix:** share effective slot expansion with graph discovery. Cover every possible import/plugin root or decline to certify an unbounded selection. Keep the unexpanded template in the portable environment key. Test the addition through the second inventory and confirmation.

### B2a (proven, 032-279/280): a changed pytest11 selection spends a denial

`host/python.rs:96-104` uses plugin paths in discovery but saves only hash and fingerprint for comparison. `host/admission.rs:28-36` rereads the environment without comparing the plugin selection. `squeal-hosts/src/pytest/environment/site.rs:123-127,172-197` reads `entry_points.txt` separately from the fingerprint. The new comparison therefore accepts evidence that discovery itself rejects (007 D2, 032 D15).

Use `tests/service/native_proof.rs`'s late-edit fixture. Put an empty `hook_one.py` and a `hook_two.py` with the prior review's broken autouse fixture in the root. Create `demo-1.dist-info` in the ignored venv with `METADATA` and `[pytest11]` entry `demo = hook_one`. After settlement, switch just that entry to `demo = hook_two` during Fresh's graph call, after the venv read. On the real scratch daemon:

```text
Before: DENY ... 2 checks passed, no known failures, none inherited.
.venv/bin/python -m pytest -q test_sample.py: exit 1, hook_two.py:3: AssertionError
```

An earlier probe waiting for automatic failure settlement timed out after 20 s. Independently, the engine returned `Ok(true)`, current, immediately after the edit. Explicit rediscovery changed the key and withdrew the pass. A clean run returned `Accepted [Fail, Pass]`.

**Fix:** retain and compare the plugin and import-root selection evidence used by discovery, including entry-point and editable mapping inputs. Use it at final confirmation and quiet wake. Add this late edit to `native_proof.rs`; assert silent allowance and an unspent denial until new settlement.

### B2b (proven, 032-279): an unchanged image does not prove a mounted install

`host/container/discover.rs:48-83` computes the Python proof. `host/container/mod.rs:123-135` retains only Docker admission for later comparison. `squeal-hosts/src/container/runner.rs:26-48` rechecks consent, target and image ID, not mutable interpreter inputs. An identical image ID cannot prove the contents of the worktree bind mount.

Use the strict container fixture with `.venv/bin/python`. Make the test assert `not os.getenv('PTH_R2')`. After settlement add an ignored `extra.pth` setting that variable under the mounted venv's purelib. Leave image and consent unchanged:

```text
immediately confirm=Ok(true) current=true
after reconcile same_key=false current=false
clean same_key=false Accepted [Fail, Pass]
```

**Fix:** bind the in-image proof to published admission too. Revalidate mutable install inputs asynchronously or refuse comparison when they cannot be established. Test both confirmation and quiet wake, including a revert before journal ack. Do not start a container merely to make a quiet comparison look certain.

### B4a (proven, 032-279): retirement preempts JS scheduler and loss handling

`host/worker.rs:145-182` now retires JS asynchronously too. While any worker is retiring, `drive.rs:62-71` returns `now + 5` before considering the planner or staging lost results. The three parity failures match local output on both Node versions:

| `squeal-engine/tests/assembly/` | Observation |
| --- | --- |
| `groups.rs:36`, `pending_nudge_obeys_stop_moment_and_load_but_a_group_request_releases_it` | wake 6 instead of 20 after quiet |
| `policy.rs:150`, `overload_defers_group_until_budget_then_unused_bound_fires` | wake 59 instead of 55, past the defer bound |
| `lost_root.rs:19`, `loss_is_retryable_until_ack_even_without_the_root` | no terminal write at 1001; `Running(RunId(2))`, executing false, hosts empty |

This proves a missed contract at the tested steps, not permanent loss. **Fix:** separate the retirement barrier for replacement and log disposal from planner wakes and terminal bookkeeping. Preserve the earlier absolute deadline. Keep logs owned until cleanup is safe. If an asynchronous poll is necessary, exercise it to a bounded terminal write with the original retry, token, stale-state and recovery assertions intact. Do not restore blocking joins.

### B4b (proven, 032-279): shutdown reports success after failed launch cleanup

In the Docker fixture, let `run` record the generated name and ID, then delay its reply. Return that pair for name lookup and the ID for removal lookup. Make `rm` fail. Call `shutdown()` after observing creation, with a 2 s budget:

```text
shutdown=Ok(()) elapsed=59.679481ms live=true
calls: version image ps run ps ps rm
```

`squeal-hosts/src/container/manager.rs:198-208` attaches cleanup failure to the cancelled launch. `host/container/mod.rs:123-152` sends it only to the discovery reply. Shutdown does not consume that reply. No ready ID was recorded, so final `runner.close()` succeeds and the reaper sees success. This violates bounded cleanup reporting even though no new payload launched.

**Fix:** carry unresolved cleanup failures on the worker's terminal result independently of the request receiver. Keep ownership of any identified launch through bounded cleanup. Test successful and failed removal during cancellation, including cleanup past the caller deadline.

## Should-fix and nits

**S1 (proven, 032-279):** `host/graph.py:109-112` applies `ast.literal_eval` to every `import_module` argument. With `name = 'os'; importlib.import_module(name)` a valid test left the whole project `ready: false`, `files: []`, `ValueError: malformed node or string on line 4`. 007 D4 calls for an incomplete closure with a line, not a discovery crash. Distinguish dynamic imports from literals, preserve uncertainty for the affected file and test an unrelated sibling. No false pass demonstrated here. No nits.

## What fits and inputs for the next repair

- **B1:** ordinary shadowing, conftest, package ancestors, roots above nested config and project plugin candidates have focused coverage. The service allowed the unproved ordinary edits. My added container conftest probe refused immediate confirmation, changed the key and reran to failure.
- **B2:** local ignored `.pth`, strict rebuild, independent revocation, deadline refusal, quiet install/image wake and withdrawal across revert/ack passed their targeted tests. `squeal-daemon/src/registration/drive/refresh.rs:41-82` polls before stamping the snapshot. `hook_read/owner/mod.rs:202-214` confirms outside SQL. Keep that ordering and the original deadline.
- **B3 closed for the rebuild cases:** `host/container/probe.py:71-99` includes interpreter, install, config and the seven mandatory variables. The payload checks the digest and `scan.rs` refreshes the producer before the final disk fence. Delayed `PYTEST_DISABLE_PLUGIN_AUTOLOAD=1` in both modes and equivalent default rebuild sharing passed. My default rebuild with a changed `.pth` at the second inventory returned `Stale`, zero states, then a different key and `Accepted [Fail, Pass]`. B2b concerns later use of that published proof.
- **B4:** cancellation reaches interpreter query, preflight and JS discovery batches. Quiet returns without waiting for delayed removal. Explicit shutdown signals workers before joining under one remaining budget. The delayed version case stopped at `version`; late removal survived timeout. My blocked container JS discovery shut down in 25 ms with no live marker. Keep these controls alongside the three JS regressions.
- **Hygiene:** largest changed Rust file `tests/assembly/quiet.rs` 300 lines, production `drive.rs` 297. No new unsafe, third-party deps, integration binaries, TS source edits or live-store writes. Only the local `squeal-hosts` dependency edge in the full wave. Keep Q3 and the private wire.

Repair the graph and producer comparisons together where they share evidence. Compare before the disk fence, withdraw through journal ack, then revalidate before transactional denial. Respect shorter caller budgets than the registration defaults (5 s Git, 30 s call, 2 s close). Recheck both Node orders and exact-SHA CI before landing.
