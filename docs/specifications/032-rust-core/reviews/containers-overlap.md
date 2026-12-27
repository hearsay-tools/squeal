PASS 1c78d6b7395b985ada2289d8ebe71f7b386aaaa7

Independent review of `57765c695f1bde38ed78815737a69afc750da50f..1c78d6b7395b985ada2289d8ebe71f7b386aaaa7`, seven commits. Zero proven blockers introduced by this range. Required runs A, B and C completed against real Docker and plain runners on both releases. The child-input misses below also occur on stable 0.1.812.

## Verification

The candidate worktree was clean at the pinned SHA. No product changes were made. Source and an independent invariant list were read before the author's invariant list.

One Linux x64 machine, 8 CPUs and 16 GiB, reused throughout. Docker 29.7.0; Rust 1.100.1; Node 22.19.0; Jest 30.2.0; pytest 8.4.2 with xdist 3.8.0. Docker used a Node 22.19.0 Bookworm image with Python and pytest. The native follow-up used Python 3.12.3 and Vitest 5.0.3. All builds and test runs ran on that machine.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Completed, pnpm 12.15.0 |
| `pnpm run lint` | Exit 0; Biome reported 7 warnings and 2 informational messages |
| `pnpm run typecheck` | Exit 0 |
| `pnpm run build` | Exit 0; all five harness builds completed |
| `cargo build --locked --release --target x86_64-unknown-linux-musl -p squeal-cli -j6` | Both head and base completed |
| `cargo fmt --all --check` | `FMT_EXIT=0` |
| `cargo clippy --locked -p squeal-engine -p squeal-hosts -p squeal-scheduler --all-targets -- -D warnings` | `CLIPPY_EXIT=0` |
| `cargo test --locked -p squeal-hosts --lib container::wrapper::tests::ends_the_processes_of_its_run_alone -- --exact --nocapture` | `1 passed; 0 failed; 14 filtered out`; `WRAPPER_EXIT=0` |

The shipping musl bundles were packaged using the repository script. The executable hash was checked against the live daemon's executable:

- Head: `63a07c542639e57da773ee394c6b67bc1ef133f5d450c291873b359c51d1555e`.
- Base: `078aa35a8c77235dfdf3fa6a326843a4821c726d060aee2ab065bc21e8a527c1`.

An initial shared Cargo cache reused head scheduler metadata while building base. Invalidating source mtimes and rebuilding repaired the setup before any comparison. An initial Jest fixture lacked its dependency mount; copying its dependency tree into the mounted fixture repaired it. Neither setup failure is a product finding.

Squeal lists no affected Rust test coverage here. Its path status wait returned exit 3 with remote dormant and tests not listed. The explicit remote Rust test above supplies the targeted evidence; no local full suite was run. This review is not a performance benchmark or a claim that the 1.1-times-stable speed goal is met.

Exact-candidate CI is not green:

- [Rust 52031689755](https://github.com/hearsay-tools/squeal/actions/runs/52031689755): ARM passed. macOS clippy failed as known in the brief. Linux x64 had `641 passed; 1 failed; 53 ignored` in the CLI target: `daemon::outer_run::a_daemon_that_a_test_started_outlives_the_recorders_of_its_run`. After that test kills a runner host, discovery returned SIGTERM and unknown at revision 1. The coordinator identifies this existing cross-branch failure as row 1027. This review did not prove its cause independently.
- [Rust parity 52031692421](https://github.com/hearsay-tools/squeal/actions/runs/52031692421): 13 jobs passed; `Engine host tests (floor-first, rest)` reached the 20-minute job limit. The coordinator confirms the base also reaches that limit. No assertion failure was reported for that job.

These CI limitations remain release inputs. They do not prove a new blocker in this range.

## A. Histories and plain-runner witnesses

Twelve test files per fixture. Each reads a local value and shared input through one of four mechanisms: static module import, computed import, direct file read, or a child interpreter reading a text file. Test delays allow edits during execution. Node and Jest also create a detached child to exercise cleanup. The plain witness uses the same assertions, without the delay and cleanup probe.

Histories use fixed random seed 94823: break, repair, rebreak, edits to shared and runtime inputs, forced checkout between passing and broken branches, replacement by a distinct Docker image, and lockfile metadata changes. Several files are edited in each round. Results were collected through the release CLI and real Claude Code and Codex hooks. Plain Docker executions use node:test TAP, Jest JSON or pytest JUnit, with source fingerprints checked before and after the witness. Each judged status has all test files current and a revision at or after the edit.

| Runner | Base judged answers | Head judged answers | Base wrong answers | Head wrong answers | New wrong answers |
| --- | ---: | ---: | ---: | ---: | ---: |
| node:test | 156 | 156 | 1 | 1 | 0 |
| Jest | 156 | 156 | 0 | 0 | 0 |
| pytest | 156 | 156 | 1 | 1 | 0 |

The two shared misses are case 11, round 2: only a child reads `input11.txt`. They are described below. No other wrong pass or stale failure presented as current was observed.

## B. Two linked worktrees

For each runner and release, two linked worktrees of one repository ran together. One stayed broken, the other passing. Twenty paired rounds made 40 edits. Each round judged both worktrees against plain Docker executions.

All six runner/release cells completed: zero mismatches and zero crossover. At the final sample, each worktree's container had 4 processes for node:test, 5 for Jest, and 3 for pytest on both releases. Head RSS sums per container were about 71–72 MiB, 179–183 MiB, and 3.7–3.8 MiB respectively. These are finite samples, not a long-duration memory bound.

## C. Removal, pause, stop and daemon death

For each runner and release: five `docker kill`, five `docker rm -f`, five `docker pause` for 20 seconds, five `squeal stop` followed by start, and five daemon SIGKILL followed by start. The fault was applied after a test logged entry. A subsequent source edit exercised normal recovery. Every recovery was judged against the plain runner.

All six cells completed 25 faults, 150 faults total, with zero wrong answers. The candidate's first attempt stopped at a harness guard when the revision advanced during the plain witness. The revised harness records both snapshots and retries at the newer revision, at most five times. The recorded moving snapshots did not contain a wrong current answer. All 25 candidate faults per runner were then repeated and completed.

Recovery times below are median / maximum milliseconds for five trials. They include the fault command, recovery, CLI/hook exchange and plain witness. Pause includes the intentional 20 seconds. They are not isolated product latency measurements.

| Runner | Fault | Base ms | Head ms |
| --- | --- | ---: | ---: |
| node:test | kill | 2358 / 2395 | 2436 / 2610 |
| node:test | remove | 3138 / 3739 | 2789 / 3514 |
| node:test | pause | 21986 / 23946 | 23008 / 23190 |
| node:test | stop/start | 3837 / 4533 | 2792 / 3378 |
| node:test | daemon SIGKILL/start | 3416 / 4387 | 2429 / 2936 |
| Jest | kill | 6548 / 6785 | 4188 / 4480 |
| Jest | remove | 4956 / 7635 | 5343 / 6636 |
| Jest | pause | 25037 / 25535 | 23391 / 24017 |
| Jest | stop/start | 5135 / 5231 | 3829 / 4216 |
| Jest | daemon SIGKILL/start | 4663 / 4903 | 3814 / 4737 |
| pytest | kill | 4595 / 4746 | 4781 / 5706 |
| pytest | remove | 4978 / 6013 | 6424 / 6769 |
| pytest | pause | 24804 / 25311 | 22841 / 24199 |
| pytest | stop/start | 4568 / 4956 | 5007 / 5207 |
| pytest | daemon SIGKILL/start | 4679 / 5275 | 4580 / 5273 |

A paused container could be removed and replaced before the harness unpaused it; normal validation recovered. Every fixture's final stop left zero managed containers. A final process scan found zero remaining fixture daemons or runner hosts. No accumulated process growth relative to base was observed in the sampled trials.

## Proven, nonblocking note: child-only input reads

A test launches a CLI/helper which reads a text or JSON fixture. Editing only that fixture can leave a current pass although the plain runner fails. This is ordinary use. It requires no environment clearing and no container failure.

The A example uses `input11.txt`, initially `1`, then `0`. The unchanged node:test parent obtains its value using `execFileSync(process.execPath, ['-e', "process.stdout.write(require('fs').readFileSync('input11.txt','utf8'))"])`. The unchanged pytest parent uses `subprocess.check_output([sys.executable, '-c', 'print(open("input11.txt").read())'])`. The parent assertion requires the value to be truthy. Both base and head retain the pass. Stable 0.1.812 reproduces both inside Docker. Head also reproduces both without Docker.

### Native comparison requested after A–C

Fresh fixtures compared stable 0.1.812 and head without Docker for every cell below. There are three separate test files per runner, one per child kind. Each first passed both Squeal and its plain runner. Then only its `input-<kind>.txt` changed from `1` to `0`, followed by `squeal status --wait 60000 <test-file> --json` and the native plain runner. No test source, config or environment changed between the passing baseline and input edit.

“Right” means Squeal returned current fail, exit 1, agreeing with the plain runner's exit 1. “Wrong” means current pass, exit 0, while the plain runner exited 1. All 18 cells completed with a current verdict; none was unknown.

| Parent runner | Child | Stable 0.1.812 | Head |
| --- | --- | --- | --- |
| node:test | `node -e` | Wrong | Wrong |
| node:test | Python `-c` | Wrong | Wrong |
| node:test | `/bin/sh -c cat` | Wrong | Wrong |
| Vitest 5.0.3 | `node -e` | Right | Right |
| Vitest 5.0.3 | Python `-c` | Wrong | Wrong |
| Vitest 5.0.3 | `/bin/sh -c cat` | Wrong | Wrong |
| pytest 8.4.2 | `node -e` | Wrong | Wrong |
| pytest 8.4.2 | Python `-c` | Wrong | Wrong |
| pytest 8.4.2 | `/bin/sh -c cat` | Wrong | Wrong |

There is no stable-right/head-wrong cell in this experiment.

### Inputs Squeal lists

The passing baseline was exported with `squeal export --out <file>`. The table gives its exact `testFiles[].closure.paths`, with `{kind}` expanded to `node`, `python` or `shell`. Every closure reports `complete: false` and method `static imports plus declared inputs`. Missing candidate paths such as snapshot and `subprocess.py` are included as listed; they were not created in these fixtures.

| Runner / child | Stable closure paths | Head closure paths |
| --- | --- | --- |
| node:test / each kind | `{kind}.test.mjs` | `{kind}.test.mjs` |
| Vitest / node | `__snapshots__/node.test.mjs.snap`, `input-node.txt`, `node.test.mjs` | Same |
| Vitest / python | `__snapshots__/python.test.mjs.snap`, `python.test.mjs` | Same |
| Vitest / shell | `__snapshots__/shell.test.mjs.snap`, `shell.test.mjs` | Same |
| pytest / each kind | `subprocess.py`, `subprocess/__init__.py`, `test_{kind}.py` | `__init__.py`, `conftest.py`, `subprocess.py`, `subprocess/__init__.py`, `test_{kind}.py` |

Only Vitest's Node-child case lists its text input in the observed set on either version. For every other cell, `squeal status --json input-<kind>.txt` selects zero test files and exits 3; `squeal impact --json` also lists no reader of that input. Node:test and pytest baseline observed sets are empty on stable and hold only the parent test file on head. Vitest records its Node child's `input-node.txt` on both.

### Test code and child environment

The following are the complete test files used in the native matrix. Only the absolute path of the Python virtual environment has been normalized to `/opt/review-venv` for this report. Node resolves through PATH to 22.19.0; that Python is 3.12.3 with pytest 8.4.2. Each JS `execFileSync` call has no options object, so it inherits the framework process environment. Each Python `check_output` call omits `env`, so it also inherits the framework environment. No recorder variables or `NODE_OPTIONS` are removed by these tests.

**node, `node.test.mjs`**

```javascript
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
test('child-node', () => {
  const value = Number(execFileSync('node', ['-e', "process.stdout.write(require('node:fs').readFileSync('input-node.txt','utf8'))"]));
  assert.equal(value, 1);
});
```

**node, `python.test.mjs`**

```javascript
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
test('child-python', () => {
  const value = Number(execFileSync('/opt/review-venv/bin/python', ['-c', "print(open('input-python.txt').read())"]));
  assert.equal(value, 1);
});
```

**node, `shell.test.mjs`**

```javascript
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
test('child-shell', () => {
  const value = Number(execFileSync('/bin/sh', ['-c', 'cat input-shell.txt']));
  assert.equal(value, 1);
});
```

**vitest, `node.test.mjs`**

```javascript
import { test, expect } from 'vitest';
import { execFileSync } from 'node:child_process';
test('child-node', () => {
  const value = Number(execFileSync('node', ['-e', "process.stdout.write(require('node:fs').readFileSync('input-node.txt','utf8'))"]));
  expect(value).toBe(1);
});
```

**vitest, `python.test.mjs`**

```javascript
import { test, expect } from 'vitest';
import { execFileSync } from 'node:child_process';
test('child-python', () => {
  const value = Number(execFileSync('/opt/review-venv/bin/python', ['-c', "print(open('input-python.txt').read())"]));
  expect(value).toBe(1);
});
```

**vitest, `shell.test.mjs`**

```javascript
import { test, expect } from 'vitest';
import { execFileSync } from 'node:child_process';
test('child-shell', () => {
  const value = Number(execFileSync('/bin/sh', ['-c', 'cat input-shell.txt']));
  expect(value).toBe(1);
});
```

**pytest, `test_node.py`**

```python
import subprocess

def test_child_node():
    assert int(subprocess.check_output(['node','-e',"process.stdout.write(require('node:fs').readFileSync('input-node.txt','utf8'))"])) == 1
```

**pytest, `test_python.py`**

```python
import subprocess

def test_child_python():
    assert int(subprocess.check_output(['/opt/review-venv/bin/python','-c',"print(open('input-python.txt').read())"])) == 1
```

**pytest, `test_shell.py`**

```python
import subprocess

def test_child_shell():
    assert int(subprocess.check_output(['/bin/sh','-c','cat input-shell.txt'])) == 1
```

Native config has `baseline.onStart: "lookup-then-run-missing"`, `interrupt.onRegression: false`, no container, no declared inputs, and default runtime observation and coverage settings. node:test has `nodeTest: [{"name":"app","include":["*.test.mjs"]}]`. pytest has `pytest: [{"name":"app","include":["test_*.py"],"python":"/opt/review-venv/bin/python"}]`. Vitest has `vitest: {}` and this config:

```javascript
export default {test:{include:['*.test.mjs'],maxWorkers:2}};
```

Plain commands are `node --test <file>`, `node node_modules/vitest/vitest.mjs run <file> --no-file-parallelism`, and `/opt/review-venv/bin/python -m pytest -q <file>`. The same fixture environment is passed to Squeal and its plain runner.

The initial native probe used an unsupported `vitest.include` in Squeal's config. It was removed, leaving inclusion to `vitest.config.mjs`, before the complete 18-cell comparison above. The initial export invocation lacked `--out`; the completed comparison uses the accepted form and preserves all six exports.

## What fits and what remains open

The inspected code separates request ownership and per-run marks, gives marks a terminal delimiter to prevent prefix collisions, and checks container identity before accepting warm results. pytest cuts its own stream before cancellation. Container coverage is disabled as spec 027 D4.4 requires. A–C found no new wrong result or neighbouring-work failure at those seams.

Not exercised: deliberate Docker control-plane delay before launch, an image without `grep`, actual package reinstall during an open run (lockfile metadata was exercised), rollback or in-place upgrades from stable and beta.232, and long-duration memory growth. These are unverified, not blockers. The native matrix tests inherited environments only; it does not establish support for helpers which intentionally clear their environment.

The coordinator will assign the pre-existing child-input note a row. Its regression tests should include the nine native cases above and preserve the already-correct Vitest/Node case. This range has no blocking repair to dispatch. Exact-candidate CI limitations and the ordinary performance benchmark remain separate landing/release inputs.

Raw CLI/hook records, plain-runner output, executable provenance, process samples, all six native exports, exact unnormalized test source and harness scripts are preserved in the review task's notes. They are not committed as session transcripts. The findings file is the only repository change.
