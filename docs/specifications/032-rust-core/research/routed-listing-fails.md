# When a routed pytest project cannot list

Rust `fd5c449e0c` gave a wrong pass after remote pytest discovery failed beside a healthy node:test project. Stable `0.1.812` left both files unknown, then reported the real failure on the remote after repair. Rust ran pytest locally despite `whenLost: "not-run"`, called both files current and kept running pytest locally after repair.

## Results

**Verified by experiment, `squeal--v0.1.812` (`ace84ed8f3`) and `fd5c449e0c`, 2026-12-26.** Each cell starts with the exit of plain `run --all`, then what plain `status` said. Every plain `status` exited 0, even with a known failure. A successful request is not a verdict. Each cold case started a fresh daemon with one test file. No body ran locally in these 24 runs. Each repaired case ended with exactly one remote body call and a current pass. No body ran while SSH stayed down.

| Cold case | Stable | Rust | After repair |
|---|---|---|---|
| pytest: invalid `conftest.py` | 0, one unknown, pytest exited 4 | Same | Edit ran it |
| Vitest: invalid `vitest.config.mjs` | 1, dormant | Same | Restart and request |
| node:test: invalid `.mjs` test | 0, one file failed to load | Same | Edit ran it |
| pytest: missing remote `.venv` | 0, no files, checkpoint completed, remote refused | 1, request deadline, `testFiles` refused, no checkpoint | Install there, edit and request |
| Vitest: missing remote Node | 1, dormant | Same | Restart and request |
| node:test: missing remote Node | 1, dormant | Same | Restart and request |
| pytest: SSH down | 1, dormant | Same | Left down |
| Vitest: SSH down | 1, dormant | Same | Left down |
| node:test: SSH down | 1, dormant | Same | Left down |
| pytest: SSH restored | 1, dormant | Same | See delayed recovery below |
| Vitest: SSH restored | 1, dormant | Same | See delayed recovery below |
| node:test: SSH restored | 1, dormant | Same | See delayed recovery below |

“Dormant” means tests not listed, waiting for a lease, pool unreachable. Four seconds after repair the dormant cases still gave `run --all --wait 11000` exit 3. Restart was sufficient, not necessarily required. In the missing `.venv` case the remote lacked the ignored `.venv/pyvenv.cfg`. Stable's completed checkpoint covered zero files, not a passed test. Both recovered without restart. Making an external interpreter inaccessible instead at cold start gave dormant on both when pytest was alone. Beside node:test it gave the same empty checkpoint versus failed listing split as the missing `.venv`.

### The wrong pass requires a different failure

**Verified by experiment, same builds.** Start with both files listed and neither run. Make the Python environment inaccessible only to the SSH user. Edit `test_one.py`. This breaks `invalidate` during rediscovery, before `testFiles`. Rust logged `runner host: invalidate: EACCES: permission denied` on the interpreter. It was not a lost connection.

| Mixed node:test + pytest | Stable | Rust |
|---|---|---|
| `run --all`, then `status` | 0, two unknown, invalidate failed, no bodies | 0, two current, four passed including loads, completed checkpoint, remote proven. Node remote, pytest local |
| `run --all --wait 5000` before repair | 3, no verdict | 0, two already current |
| Restore access, edit again, `run --all --wait 11000` | 1, pytest failed remotely | 0, pytest passed locally again |

The deciding assertion was `assert os.getuid() == 1000`. The daemon user was 1000, SSH user 1001. Healthy Rust ran it remotely and reported one failed test. In the broken Rust case the complete body log was `n 1001`, `p 1000`, `p 1000`, one pytest call per edit, not two on one revision. Stable logged nothing until repair, then `n 1001`, `p 1001`, `p 1001` (the failing test ran twice). Repeating without the assertion gave the same placement on Rust and one remote call per file after repair on stable.

Two controls isolated the exception. Rust with pytest alone left the edited revision unlisted (`run` 1, waited 3), then failed remotely after repair (1). Breaking Vitest config after listing beside node:test left both unknown on Rust (`run` 1) and stable (`run` 0). Both then ran each once remotely and returned 0 with `--wait`.

**Delayed recovery, verified by experiment on both builds.** In a second round for each runner, restore SSH and leave the daemon alone instead of restarting it. About 60 seconds after restoration stable had run each original request. Rust had bound the pool but said one file never run, nothing queued, in each case. `run --all --wait 11000` exited 0 on both, reusing stable's result and running Rust's file. Exactly one remote body per case.

## Commands and setup

One boat.dev Linux sandbox, OpenSSH on loopback with separate users. Node 24.22.1, Vitest 5.0.3, Python 3.12.3, pytest 9.2.0. Each probe printed `git rev-parse HEAD; git status --short` in its source checkout. No changes at either SHA above. Stable used `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs`. Rust used `rust/target/release/squeal` after `(cd rust && cargo build --locked --release -p squeal-cli --bin squeal)`.

Use a new Git fixture, HOME, XDG directories and remote cache each time. Set `baseline.onStart` to `lookup-only`. Map the root to one eager SSH pool, `lanes` and `runners` both `all`, `planning: remote`, `whenLost: not-run`, no local pool. Each body appends its runner and numeric UID to one shared writable file outside the tree. Use an unused SSH port for down, switch back for restored. Remove the configured remote Node path for missing Node. For missing Python keep `.venv` only locally, then copy it into the remote tree to repair. Run `squeal start`, `squeal run --all`, `squeal status`, repair, `squeal status`, `squeal run --all --wait 11000`, `squeal status`. Where noted, `squeal stop; squeal start` and repeat the waited request.

For the wrong pass configure `nodeTest` with `one.mjs` and `pytest` with `test_one.py` and an absolute `python` pointing to a shared virtual environment owned by the daemon user. After `start` and both files appearing as never run:

```sh
chmod 700 "$venv"
echo '# edit' >> test_one.py
sleep 6; squeal run --all; sleep 6; squeal status
squeal run --all --wait 5000
chmod 755 "$venv"
echo '# fix' >> test_one.py
sleep 4; squeal status; squeal run --all --wait 11000
```

## Why the results differ

**Read in source code, `ace84ed8f3`.** `src/core/runner-host/remote/lane-planning.ts:76-108` propagates a live host's error and refuses local planning on loss under `not-run`. `src/core/scheduler/refinement.ts:181-208` records a failed invalidation against all projects. `src/core/scheduler/revision.ts:217-272` retries through the runner. `src/runners/pytest/adapter.ts:145-178,309` and `src/runners/node-test/adapter-project.ts:179` list files without running the tests. Syntax errors in conftest and the Node test surfaced during execution, not listing.

**Read in source code, `fd5c449e0c`.** Under `rust/crates/squeal-engine/src/assembly/`:

- `remote/discover.rs:170-210` invalidates before listing. `scan.rs:190-204` separates `not-planned` from other errors. `drive.rs:327-349` retries the former through discovery. For the latter `gap.rs:214-226` records a gap even for a routed host, then returns false. `drive.rs:42-61` retires hosts.
- `gap.rs:203-209` excludes JavaScript from a separate retry with a machine configured, but not pytest. It needs fewer gaps than hosts. `drive.rs:294-303` puts `Host::Failed` in that slot instead of starting through the route. `gap.rs:359-403` tries it once ready and installs the returned host. `config.rs:193-209` calls `Host::native`, bypassing the routing check at `config.rs:137-148`.
- `host/facts/place.rs:127-131,169-173` already says `starts_with_machine: true` for routed JS and **false** for routed pytest. `host/facts/tests/configured.rs:130-139` checks that distinction against `starts_failed`. It does not check where a body runs.

**Limits.** No second physical host, local fallback policy, multiple pools or other platforms. No forced error inside the `testFiles` method of an otherwise healthy pytest adapter. The wrong pass was on invalidation, not a `not-planned` reply. Body counts do not count failed imports or listing attempts.

**Recommendation for S3 (inferred from both builds):** Treat routed pytest like routed JavaScript on retry. A broken remote project can delay even a healthy sibling's checkpoint until repair. That costs feedback time, but the alternative can certify a test that fails where the user required it to run.
