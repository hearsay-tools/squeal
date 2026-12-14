# Spec 032 Wave 8b review: FAIL

**4 proven blockers, 0 should-fix, 0 nits.** `032-278` meets Q3. `032-279` does not preserve currentness or bounded shutdown. The requested `032-280` flows work, but the new pytest denial path can rely on stale engine proof. Do not land.

## Verification

Clean `cez/684957b5`, with `GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD origin/cand/032w8b origin/main`:

```text
bcb3fc8b39a55dbebe012941bfa477b1f4aa85bc
bcb3fc8b39a55dbebe012941bfa477b1f4aa85bc
855dc148ba3e1c781ac811168714b3ff840ef80a
```

`git diff --shortstat origin/main HEAD`: 59 files changed, 3584 insertions(+), 558 deletions(-). `gh run list --commit bcb3fc8b39a55dbebe012941bfa477b1f4aa85bc`: Rust `49370115633` success, Private material `49370115698` success, Rust parity `49370115867` in progress (unverified).

| Command (Cargo from `rust/`) | Result on the candidate |
| --- | --- |
| `pnpm install --frozen-lockfile` | exit 0, pnpm 12.15.0 |
| `pnpm run lint` | exit 0, 5483 files, 3 warnings and 2 infos in unchanged tests |
| `pnpm run typecheck`; `pnpm run build`; `git status --short` | both exit 0, clean tree |
| `pnpm run check:board` | 161 files, 332 open/Triage, OK |
| `pnpm run check:private` | 3584 added lines in 59 files, OK; empty local denylist skipped |
| `cargo fmt --check` | exit 0, no diff |
| `cargo clippy --locked -j 2 -p squeal-hosts -p squeal-engine -p squeal-daemon --all-targets -- -D warnings` | finished in 20.44s; repeated with `--features squeal-daemon/daemon-allocator` before `--`, finished in 41.15s |
| `cargo test --locked -j 2 -p squeal-engine --test keying --test assembly` | keying 32 passed, 2 ignored; assembly 11 passed, 61 ignored; 0 failed |
| `cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test daemon_service -- --test-threads=2` | 139 passed, 4 ignored, 0 failed |
| `cargo test --locked -j 2 -p squeal-engine --test assembly native:: -- --ignored` | Node 22.19.0, peer 26.13.0: `mixed_producers` passed |
| `cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored container:: native:: --test-threads=2` | reversed Node order: 2 passed, including JS inside fake Docker |

`squeal checks` has no Rust coverage. `squeal status --wait 60000 $(git diff --name-only origin/main HEAD)` at revision 7 selected `test/policy/board-layout.test.ts`, current, no known failures. One unknown among 2892 worktree test files. No local full suite. Real Docker unverified. Step 6c: base and candidate above, no matched launcher result or job. `status.md` Phase 3a defers that comparison to Wave 10. No performance claim.

## Blockers

Paths below are relative to `rust/crates/squeal-engine/src/assembly/` unless qualified. I linked a throwaway `rustc --edition 2024 --test` harness against the candidate rlibs with the existing `tests/assembly.rs` and `tests/assembly/container.rs` helpers. `probe review_ --nocapture --test-threads=1` ran six diagnostics on scratch roots. The outputs below are observations, not assertions that the behavior is correct. Python ran real pytest. Docker was the fixture CLI.

### B1 (proven, 032-279/280): a new conftest leaves a failing test current as pass

`host/mod.rs:78-99` builds a closure with only `paths: vec![path]`. `host/python.rs:91-99` supplies no plugin closure to `runner_environment`. `host/container/mod.rs:149-176` uses the same singleton closure. Observed reads cannot cover a file that did not exist. On full rediscovery `plan.rs:244-262` sees the same trusted key and tells the scheduler the result is cached. This breaks 007 D4 and 032 D15, not just affected-test prioritization.

Reproduce with `python(&t)` and `native::registration(&t)`, no Node. Settle the pass for `test_sample.py`. Add this root `conftest.py`:

```python
import pytest
@pytest.fixture(autouse=True)
def broken(): assert False
```

Call `e.reconcile()` and acknowledge the next `native::inventory`. Compare to the pass, then call `confirm_inputs(1234)`:

```text
same key true current true phase Some(Settled) confirmed true
.venv/bin/python -m pytest -q test_sample.py: exit 1
conftest.py:3: AssertionError
1 error in 0.02s
```

**Repair:** supply one pytest closure builder to local and container discovery. Include conftest and package ancestors, import resolution candidates including absent paths, and project plugin inputs. Withdraw rather than certify incomplete evidence. Add the above regression and an added shadowing module in assembly. Check that `Before` allows the unproved edit instead of spending a denial on the old pass.

### B2 (proven, 032-279/280): final confirmation skips native producer changes

`plan.rs:39-52` skips pytest and process when collecting JS install roots. `quiet.rs:126-145` checks settings and those roots only. `writer.rs:143-160` therefore accepts a clean Git pass without checking the venv, image or consent. `scan.rs:172-211` re-admits a terminal flight, not an already published proof. This matters at `squeal-daemon/src/registration/drive.rs:268-279`, where a comparison calls `confirm_inputs`, and `squeal-daemon/src/service/hooks/drive/before.rs:114-143`, where the hook takes a fresh cut and then rechecks before denial.

After an acknowledged native pass, add `extra.pth` containing `# install changed` under the venv's ignored `sysconfig.get_path('purelib')`. Compare immediately, then explicitly reconcile and acknowledge inventory. Separately, after a passing strict `image-id` fixture, create its `rebuilt` marker, confirm, then `allow(&t, false)` and confirm again:

```text
confirmation after ignored install change Ok(true) current true
after reconcile current false key changed true
image changed confirm Ok(true) current true
revoked confirm Ok(true) current true
```

The engine accepted a proof its own rediscovery invalidates. The probe did not force the precise interleaving inside a daemon hook.

**Repair:** retain admission evidence with the inventory. Before confirming a held proof, asynchronously compare the relevant producers, including live consent and image identity. On change, preserve withdrawal through journal acknowledgement. Refuse comparison on uncertainty. Test movement between fresh read and confirmation without a Git edit, including revocation alone, and cover quiet wakeup. Do not hold a SQLite read across a probe.

### B3 (proven, 032-279): default container key accepts opposite pytest outcomes

`host/container/mod.rs:149-176` synthesizes `runner_version: "container"` and raw project config instead of admitting the Python environment in the image. Lines 178-214 copy image variables into the producer, but `../keying/reads.rs:210-213` hashes the policy allowlist. That is not pytest's mandatory set (007 D2, `squeal-hosts/src/pytest/environment/hash.rs:14-23`). The default build-content descriptor alone cannot supply those runner inputs. Even after `scan.rs:172-211` refreshes the producer, `drive.rs:264-284` sees no key difference. This breaks 027 D6/D7 and 032 D15.

Use the container fixture with `image: "demo"`, no explicit `keyMode` or policy allowlist. Return `none` for OS packages on both images. Make `test_sample.py` assert `not os.getenv('PYTEST_DISABLE_PLUGIN_AUTOLOAD')` after importing `os`. On `rebuilt`, change image `abc` to `def`, add `PYTEST_DISABLE_PLUGIN_AUTOLOAD=1` to inspect's `Config.Env` and export it to the payload. Create `rebuilt` in the **second** inventory callback, before the completion write ack. Read the result, shut down and start an empty-seed engine on the rebuilt fixture:

```text
after rebuild Accepted [Pass, Pass] current true
clean rerun same key true Accepted [Fail, Pass]
```

**Repair:** probe the effective in-image pytest interpreter, install, config and mandatory variables. Bind this evidence to selection, execution and completion. Withhold on missing or changed proof. Add the delayed-ack case in both modes and a positive equivalent-rebuild case. Do not replace default build-content sharing with unconditional image-ID keying.

### B4 (proven, 032-279): native close blocks the owner and ignores its budget

`host/mod.rs:144-148` passes the budget only to JS. `host/worker.rs:89-91,112-136` gives discovery no cancellation signal and waits on `join()` even in drop. `host/container/mod.rs:109-135,151` can continue through preflight. `quiet.rs:54-63` waits on that worker on the owner thread. `mod.rs:275-286` promises bounded shutdown but waits for retiring and live workers serially.

Set `reg.close_timeout` to 100 ms. After settlement delay fake `docker rm` by one second, then call `quiet()`. In a fresh fixture delay `docker version` by one second, signal entry and call `shutdown()` immediately:

```text
quiet Ok(true) took 1.012912334s
shutdown 1.054375647s calls version image ps run exec exec ps rm
```

The owner waited through removal, and discovery started a container after shutdown was requested. Removal ultimately succeeded. These probes show blocking and late work, not a leaked container.

**Repair:** propagate cancellation through discovery, preflight and container JS discovery batches. Stop all workers before joining any. Use the existing `retire_hosts`/`reaped` polling path for quiet retirement. Keep ownership through bounded child termination and removal, reporting cleanup errors. Test delayed discovery and removal with a responsive owner, no new launch after stop and no remaining child or managed container.

## Should-fix and nits

None separate from B1-B4.

## What fits

- **032-278:** `Scan` binds each discovered environment to its project `Producer { identity, env }`. `tests/keying/impact.rs:180-278` checks both orders, pinned JS environment bytes (`8cc43977…`) and unchanged key, independent `PATH` and `NODE_ENV`, native and container machine checks, JS consistency, and rejection of missing, extra, duplicate or wrong producers before publication. No synthetic Node needed.
- **032-279:** `Host` dispatch polls active workers. Run cancellation reaches the pool. Native pass, failure, recovery, cancellation, mixed operation and strict image rekey have focused coverage. Moved runs and explicit `Rekey` withhold results. An unassigned pytest failure cannot certify a completed stream. `Registration.processes` defaults empty and requires a trusted caller. `requires.commands` is not executed. Lint stays gated. Containers no longer hit the blanket rejection. Only local JS needs local Node launch.
- **032-280:** `Plan::Test` now includes pytest. Notes and adapter coverage changed with it. An empty node setting maps to private `null` and `session_node: None`; a supplied path still gets validated. Node-free service tests cover pytest settlement, current denial, allowance after edit, unregister and Python PID disappearance, fake Docker cleanup, and a trusted process via `Journal`. These tests do not rule out B1-B2.
- **Hygiene:** no added unsafe code, third-party dependency, integration binary, live TS store write or TS source change. Only the local `squeal-hosts` dependency edge was added. Largest changed Rust file: `assembly/mod.rs`, 295 lines.

## Inputs for the repair wave

Keep Q3 and the private wire. Fix B4's worker lifetime first. Feed B1 and B3 evidence into `Scan` before key refresh. Recheck after the inventory ack, then apply the disk fence before accepting outcomes. Reuse that evidence for B2's final comparison under the original caller deadline, before transactional denial. Registration defaults are 5 s for Git, 30 s per call and 2 s for close; respect smaller supplied budgets. Add regressions to the existing assembly and daemon service binaries. Re-review the repaired SHA against these four cases and the delta, with exact-SHA CI. No public launcher or live-store migration belongs here.
