FAIL 9bdfb203e37f95f16ff9307da7254ae5e4fc0342
1 proven blocker; 1 proven should-fix; 2 nits (1 proven, 1 plausible).

# Wave 13 review: runner priority at start

## Verification

Row 025-46, candidate `cand/0.1.741`, provisional version. Reviewed range
`f84e740e3973423dbb44cc0d3345fbb22e1510d0..9bdfb203e37f95f16ff9307da7254ae5e4fc0342`,
the merge-base with `origin/main` through the pinned candidate. `git rev-parse
HEAD` returned that candidate exactly. The tree was clean before verification
and after the probes. No product source or committed test was edited. This
file is committed alone.

Commands and actual results:

```text
pnpm install --frozen-lockfile
  Lockfile up to date; 325 packages added; exit 0, pnpm 12.15.0.
pnpm run lint
  Checked 4834 files; no fixes; 3 warnings, 2 infos; exit 0.
pnpm run typecheck
  tsrs --fast --noEmit; exit 0.

timeout 300 pnpm exec vitest run \
  test/runner-host/host-nice.test.ts \
  test/daemon/low-priority.test.ts test/daemon/run-priority.test.ts \
  test/daemon/escaped.test.ts test/daemon/escaped-identity.test.ts \
  test/daemon/escaped-overlap.test.ts test/daemon/escaped-run-mark.test.ts \
  test/daemon/static-imports.test.ts test/harness/work-per-call.test.ts \
  test/verdict/read-moments.test.ts test/verdict/read-moments-run.test.ts \
  test/verdict/read-moments-all.test.ts test/daemon/policy.test.ts \
  test/keys/key-format.test.ts test/runners/jest/warm.test.ts \
  test/runners/pytest/run/run.test.ts \
  test/runner-host/container/docker-args.test.ts --maxWorkers=2
  Node 26.13.0: 17 files, 179 tests passed; 87.30 s; exit 0.

PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH <same timeout command and paths>
  Node 22.19.0: 17 files, 179 tests passed; 75.40 s; exit 0.

timeout 300 pnpm exec vitest run test/harness/work-per-call.test.ts \
  --maxWorkers=2 --reporter=verbose --reporter=junit \
  --outputFile.junit=/tmp/squeal-025-46-work-counts.xml
  Node 26.13.0: 1 file, 1 test passed; 6.63 s; exit 0.
```

The last run recovered the annotations omitted by the default reporter. Every
count equals the unchanged committed limit:

| Call | SQL | File calls |
| --- | ---: | ---: |
| session-start | 188 | 29 |
| user-prompt-submit | 117 | 15 |
| pre-tool-use (Edit) | 63 | 12 |
| post-tool-batch (Read) | 120 | 14 |
| stop | 150 | 16 |
| stop-slow | 0 | 5 |
| waiter (-p) | 0 | 4 |
| status | 71 | 20 |
| status --json | 71 | 20 |
| session-end | 79 | 15 |

The direct runs were requested by the brief. Squeal also lacked a complete
affected verdict: the first source-path `squeal status --wait 60000` timed out
with 27 selected files passed and 498 unknown. The named 17-file wait then
timed out while 12 ran. A subsequent wait returned in 2.3 s:

```text
Revision: 0
Named test files at revision 0: 1 known failure: 1 test;
17 test files, each with a current result.
Worktree: known failures 1 (1 test); not current: 1780 of 2596 test files
(1780 unknown). Nothing left runs by itself; waiting again changes nothing.
```

That failure is `test/keys/key-format.test.ts:34`, recorded on Squeal's remote
at this clean candidate: five changed pytest lines lack case coverage
(`run/run.ts:192`, `adapter-run.ts:83,128-130`). `squeal why` and its run log
were read. The same remote run skips every test of
`test/runners/pytest/run/run.test.ts` on Python 3.10 and 3.13. The validity
driver catches an unavailable Python environment as a case error, which can
leave those lines uncovered. An environment explanation is **plausible**;
the remote's exact missing dependency is **unverified**. Both direct local
key-format runs pass. Do not treat this as a clean Squeal verdict or as proof
that the format changed. Restore the remote pytest prerequisites before
retrying that check; no blind retry or further hand run was made.

[CI run 46927815225](https://github.com/hearsay-tools/squeal/actions/runs/46927815225)
has exactly the pinned `headSha`. At the last query, Node 24 lint/typecheck/
version-sensitive/build checks, Node 26 version-sensitive checks, and Node 22
shards 2 through 6 passed. Node 22 shard 1 was still running. Full-suite CI
is **pending**, not passed. No local full suite or `pnpm run build` was run.
The targeted tests build their own fixtures; committed bundles stayed clean.

## Proven blocker

### B1. P1: optional ionice lookup can prevent every runner host starting

**Proven**, `src/core/daemon/low-priority.ts:132`, called unconditionally by
`src/cli/runner-host.ts:66`. The new lookup uses
`statSync(candidate, { throwIfNoEntry: false })` without handling lookup
errors. That option suppresses absence, not `EACCES` or `ELOOP`.

Put an inaccessible directory first in PATH, followed by `/usr/bin:/bin`.
The candidate throws while inspecting `<first directory>/ionice` and exits
before it can build an adapter or receive a run. A normal run is affected
even though it needs no idle I/O. A looping `ionice` symlink in an otherwise
accessible first directory causes the same failure with `ELOOP`.

Independent probe, using the shipped bundles rather than mocking `statSync`:

```text
git show squeal--v0.1.737:plugins/claude-code/dist/cli/squeal.mjs \
  > /tmp/squeal-025-46-review-0737.mjs
node --input-type=module < the probe below
  inaccessible PATH entry: baseline alive at 500 ms, exit 0 after stdin ends;
  candidate exited before 500 ms, exit 1, EACCES from findIoniceExecutable.
  looping ionice symlink: baseline alive, exit 0; candidate exit 1, ELOOP.
PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH node --input-type=module < same probe
  inaccessible PATH entry: baseline alive, exit 0; candidate exit 1, EACCES.
```

Minimal reproduction for the inaccessible directory case, from the candidate:

```js
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, chmodSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
const dir = mkdtempSync(join(tmpdir(), "squeal-review-path-"));
const blocked = join(dir, "inaccessible");
mkdirSync(blocked);
chmodSync(blocked, 0);
try {
  for (const [name, cli, flags] of [
    ["baseline", "/tmp/squeal-025-46-review-0737.mjs", []],
    ["candidate", process.cwd() + "/plugins/claude-code/dist/cli/squeal.mjs", ["--nice", "10"]],
  ]) {
    const child = spawn(process.execPath,
      [cli, "runner-host", process.cwd(), "--runner", "vitest", ...flags],
      { env: { ...process.env, PATH: blocked + ":/usr/bin:/bin" }, stdio: ["pipe", "pipe", "pipe"] });
    let stderr = "";
    child.stderr.on("data", chunk => { stderr += chunk; });
    child.stdout.resume();
    await new Promise(resolve => setTimeout(resolve, 500));
    const alive = child.exitCode === null;
    child.stdin.end();
    if (alive) await new Promise(resolve => child.on("exit", resolve));
    console.log({ name, alive, code: child.exitCode, error: stderr.includes("EACCES") });
  }
} finally {
  chmodSync(blocked, 0o700);
  rmSync(dir, { recursive: true, force: true });
}
```

The new optional probe turns an environment the old host tolerated into
unavailable tests. This breaks the existing missing/refused-tool fallback,
not just a desired improvement in thread priority.

**Worker-sized fix:** handle lookup errors per PATH candidate and continue
searching, as `findNiceExecutable` already does. Preserve the cached optional
probe and direct execution when no usable binary exists. Add startup tests
with an inaccessible first PATH entry and a looping symlink, including a
normal run and successful discovery of a later valid binary. Preserve actual
test execution; converting the exception to an unknown result is insufficient.

## Should-fix

### S1. Remote and container hosts leave existing Node threads at daemon priority

**Proven**, `src/cli/runner-host.ts:57-62`, with launch paths in
`remote/connect.ts:209` and `container/manager.ts:249`. A direct bundled
`runner-host <root> --runner vitest --nice 10`, matching the remote/container
start, was sampled through `/proc/<pid>/task/*/stat` at 500 and 2000 ms.
The main thread was nice 10; six existing Node threads stayed at nice 0.
The host exited 0 after stdin ended. Its current test at
`test/runner-host/host-nice.test.ts:756` checks only `getPriority(pid)` for
the host, then checks fork/child threads.

The same probe against `squeal--v0.1.737`, without the new unsupported flag,
found all seven host threads at nice 0 at both moments. Its `hostWorkers`
lowers descendants, never the host. This gap is therefore **not a blocker**
under the brief's comparison with how long the old walk left a thread below
the target. The parent explicitly confirmed this classification after the
baseline comparison. It still falls short of the desired every-thread host
behavior and merits the planned repair.

For Linux, a one-time scan lowering each `/proc/self/task/<tid>` is a useful
repair, with the same never-raise and zero guards as `lowerProcess`. A thread
created later by a lowered non-main thread inherits that lowered niceness.
The caveat is creation *during* enumeration/lowering: a not-yet-lowered
creator can create a thread absent from the initial snapshot. A single
snapshot alone does not prove complete coverage; test that boundary or state
the startup quiescence assumption. Starting under `nice` before Node avoids
that race. No periodic walk is needed for inheritance after all creators are
lowered. On macOS, guard out `/proc`; POSIX process niceness is the available
path there. The macOS launch is unit-tested, not verified on a Mac.

## Nits

**N1, proven scope/documentation gap.** At
`src/core/daemon/runner-assembly/assemble.ts:149`, absent `runnerHost` still
chooses in-process Vitest. Its forks now keep the daemon's niceness. The
parent confirmed that this is internal/test-only, not a supported library
API: `package.json` exposes no library exports, and the shipped daemon CLI
passes its script as `runnerHost`. Add one comment at that selection naming
the internal path and its priority. Do not lower the daemon to accommodate it.

**N2, plausible fallback race, not a reproduced regression.** At
`src/core/runner-host/channel.ts:179-181`, when `nice` is absent, only the child
main thread is lowered after `spawn` returns. Existing threads could keep
the inherited value if the child reached thread creation first. An actual
candidate launch with `PATH: ""` had all seven threads at nice 10 at 500 ms:
the parent lowered the main thread before they were created. No bad
interleaving was proved. If S1's startup scan is also intended to cover this
fallback, pass the target to the host even at the default: currently
`runnerHostSpawnSpec` omits `--nice` at 10 and the host interprets absence as
0. Keep zero as a complete no-op.

## What fits

- The duplicated `lowRun` helpers in node:test and pytest are behaviorally
  equal to `isLowRun` for every typed input. Substitution of `runPriority`
  gives the exact same nullish-priority, nullish-lane and `isSlowLane` test;
  explicit normal overrides a slow lane in all three. No extra state read
  or await was introduced there. The single-line off-Linux guards preserve
  their early returns. The bundle-order reshaping hides no observed semantic
  difference, and the key-format test passed locally on both Node versions.
- The static import added to `daemon.ts` is light. `low-priority.ts` imports
  Node built-ins and `types/runner.ts`, whose imports are type-only. Its
  module initialization creates constants, a small argument array and scalar
  defaults. PATH scanning and process execution occur inside functions,
  not at import time. The unchanged static-import boundary checks pass.
- Local hosts with `nice` available start under `nice -n <positive delta>`;
  the target test reads every host/fork/child thread, a later worker thread,
  and a late fork. Zero skips the wrapper and priority read; a parent already
  at or above the target adds no delta. `lowerProcess` never raises a priority.
  Validation rejects non-integers/out-of-range values with `runner.nice` in
  the policy error. The restart test proves edits wait until the next start.
- The effective niceness is taken from the policy already read at daemon
  startup (`daemon.ts:481-485`) and retained in `#startNice`, then copied into
  host launch/full-check options. No existing policy/store read is moved.
  No status, delivery, store or harness source is changed. The read-moment
  pins and work-count limits have no diff and pass unchanged. New reads are
  process-priority/PATH/ionice facts at host start or run I/O transitions;
  they do not decide stored test provenance or selection.
- Low Vitest groups have separate hosts; setting host-main idle I/O before
  the run reaches new forks and their children. Normal hosts remain separate.
  Node:test, pytest and Jest use per-process wrappers; warm Jest signatures
  include `idleIo`, preventing a normal batch reusing an idle worker.
  Reuse, late forks and simultaneous normal/low node:test runs are covered by
  the passing tests. This holds when the optional probe succeeds; B1 is its
  lookup-error gap.
- Both lowering walks and their orphan-lowering state are removed. Cleanup
  retains `afterRun`, `stopMarked`, `atExit`, identity checks, whole-group
  snapshots and termination. The host still waits for marked workers with
  the same one-second-early clock and grace. Escaped-process/termination
  identity tests pass; the overlap test changed only its sweeper stub to
  remove the obsolete `carriers` member.

### Launch-path map

| Path | Priority source and boundary |
| --- | --- |
| Local Vitest fast/group/slow/beside/listing hosts | Daemon's start-time `runner.nice` copied to `RunnerHostLaunch`; common `spawnRunnerHost` wrapper. |
| Local node:test, pytest, Jest hosts | Same wrapper; spawned batches also retain monotonic `lowerProcess`, with per-process idle I/O for low runs. |
| Commit-side daemon | Same shipped daemon CLI and host assembly, hence the same local wrapper. |
| Remote SSH hosts | `hostCommand` passes `--nice` above zero; main-thread self-lowering; S1 covers remaining host threads. Forks inherit main-thread niceness. |
| Container hosts | `openRunnerHostChannel` passes configured process default above zero; same host self-lowering and S1. |
| Internal in-process daemon | No wrapper and no lowering walk; N1 records its test-only scope. |
| `squeal code --base`, CI export | Direct adapter construction, without the daemon's `afterEachRun` before or after this range. Vitest forks keep caller niceness; unchanged path, no new guarantee claimed. |
| Store full integrity check | Not a test runner; explicit start-time niceness now goes to the existing one-shot child-lowering call, with zero preserved. |

### Benchmark and store-process memory

Read the coordinator's scorecard and metadata at
`bench/results/2026-12-02-0.1.737-vs-0.1.741-default-AMD-EPYC/` in its `cand46`
checkout. They are absent from this pinned candidate. Same-machine,
alternated pairs, three repeats, Node 24.22.1, four vCPUs. Correctness PASS;
mean scores `ref` 84 to 84, `wt-3` 70 to 72, `wt-6` 68 to 78. Edit-to-told
fell 12% in both worktree cells; wt-6 post-batch hook p95 fell 55%.
No measured edit-to-told regression triggers the row's stopping condition.
The benchmark labels the provisional version; its exact source SHA is not
independently recorded in the metadata read here.

Peak store-process memory rose from 177 to 203 MiB in wt-3 (166-183 versus
190-213) and 263 to 291 MiB in wt-6 (245-277 versus 278-301), with no range
overlap. This is a real observation in these samples, not dismissed as noise.
No store-process/store implementation, queue limit, cache or payload shape
changes in this range. The store-relay bundle diff is import/declaration
ordering. The new priority module adds no large retained allocation.

A **plausible indirect cause** is the changed scheduling: removing the walks
releases CPU and allocation pressure, and changing host/test niceness alters
the timing of results and writes from several daemons. Different overlap
can change peak queued batches, transient allocations and V8/SQLite memory
high-water marks in the unchanged store process. `store-process/server.ts`
retains queued write requests until their slices complete. The measurements
do not establish this mechanism or a leak; peak RSS alone cannot distinguish
them. Keep the regression visible and inspect queue depth and retained heap
in a paired follow-up if it persists. Do not infer a 26-28 MiB direct cache
addition from this diff.

## Inputs for the repair round

1. Repair B1's optional-tool lookup in one worker-owned change, with actual
   host startup evidence on Node 26 and 22.19 for inaccessible/looping PATH
   candidates and successful normal/low execution afterward.
2. Include the already intended S1 host-thread repair. Assert every host
   task, not just its PID, for direct remote/container-style startup, and
   cover a thread created by an existing non-main thread. Preserve zero and
   never-raise behavior; consider the concurrent-creation caveat and N2's
   omitted default flag. Keep the macOS guard and say what was not measured.
3. Add N1's internal-path comment. Keep the duplicate helpers' proven
   semantics, the static import light, and all existing state-read/work pins.
4. Repair the remote pytest environment before retrying its key-format
   check. Finish current-head candidate CI; local targeted passes do not
   replace its pending full-suite result. Retain the benchmark memory
   observation without claiming an identified leak.

## Re-review

PASS 9dc438665c30cd606451f91a27a4eef394142898

0 blockers. B1, S1, N1 and N2 are addressed. One new proven nonblocking
note, R1, concerns remote shells that already have positive niceness.

### Scope and verification

Reviewed only `9bdfb203e3..9dc438665c`: repair `70b0ca7157` (the cherry-pick
of `dd67a9509c`) and its rebuilt bundles. `git rev-parse HEAD` returned the
exact new candidate, with a clean tree, before verification. The previous
review was then replayed onto that candidate to append this section; no
product code or committed test was edited. This append is committed alone.
The first review's conclusions outside the repair remain in force.

Commands and actual results:

```text
pnpm install --frozen-lockfile
  Lockfile up to date; exit 0, pnpm 12.15.0.
pnpm run lint
  Checked 4833 files; no fixes; 3 warnings, 2 infos; exit 0.
pnpm run typecheck
  tsrs --fast --noEmit; exit 0.

timeout 300 pnpm exec vitest run \
  test/runner-host/host-nice.test.ts \
  test/daemon/low-priority.test.ts test/daemon/static-imports.test.ts \
  test/runner-host/container/docker-args.test.ts \
  test/runner-host/container/runner.test.ts \
  test/runner-host/remote/connect.test.ts --maxWorkers=2
  Node 26.13.0: 6 files, 75 tests passed; 23.15 s; exit 0.

PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH <same timeout command and paths>
  Node 22.19.0: 6 files, 75 tests passed; 24.92 s; exit 0.

timeout 45 node --import tsx /tmp/squeal-025-46-rereview-probe.mjs
PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH \
  timeout 45 node --import tsx /tmp/squeal-025-46-rereview-probe.mjs
  Both exit 0. Shipped-bundle startup, thread and shell probes below passed.

timeout 15 node --import tsx /tmp/squeal-025-46-shell-inherited.mjs
  Exit 0; proves R1 below.

squeal status --wait 60000 <the six named test paths above>
  First wait timed out after 60.4 s: 4 pass, 2 queued.
  Second wait returned after 37.8 s at revision 3, clean candidate:
  Named test files: no known failures; 6 files, each with a current result.
  Worktree: known failures 1 (1 test); not current 1420/2596 files
  (4 running, 440 queued, 976 unknown).
  Final named-path wait after this docs append: all 6 current, no known
  failures, 1.6 s; overall 1 known failure, 1416/2596 files not current.
```

The direct runs were requested by the brief. The throwaway probes import the
source launch/command helpers through `tsx` and launch the committed CLI
bundle. Only child hosts owned by the probe were closed. No daemon outside
this worktree was controlled. No full local suite or `pnpm run build` ran.
The probe files live outside the repository. One initial probe attempt used
an incorrect `HostChannel.close` method; it was corrected to `endInput` and
`ended` before the complete successful runs above.

`squeal failures` and `squeal why` were read. The remaining worktree failure
is the same remote pytest changed-line coverage failure described in the
first review, now observed at the repair candidate: `run/run.ts:192` and
`adapter-run.ts:83,128-130`. It is not a new failing assertion in the repair.
The first review's environment diagnosis remains plausible, not verified;
no retry or local rerun of that unrelated failure was requested. Do not
claim the whole worktree passes.

[CI run 46932238458](https://github.com/hearsay-tools/squeal/actions/runs/46932238458)
names exactly `9dc438665c30cd606451f91a27a4eef394142898`. At the last query,
Node 26 version-sensitive checks and Node 24 lint/typecheck/version-sensitive
checks passed; all six Node 22 shards were still running. Full-suite CI is **pending**. The first review's
benchmark covers the earlier candidate; no new repair benchmark was supplied
or run, and this delta adds no store implementation or retained cache.

### Previous findings

- **B1 resolved, proven.** `low-priority.ts:132-137` catches access/stat
  errors for each PATH candidate and continues. The independent bundled-host
  reproduction used a mode-000 first directory (its `ionice` lookup was
  confirmed to throw `EACCES`) and a self-looping first `ionice` symlink,
  each followed by `/usr/bin:/bin`. On both Node versions, both hosts were
  alive at 500 ms, reported seven threads at nice 10, and exited 0 after
  stdin closed, with neither error. The new adapter tests also execute a
  normal then a low node:test run through each bad PATH: both complete and
  pass, normal I/O stays non-idle and low I/O is idle. Thus the repair
  preserves discovery of a later valid executable and actual execution.
- **S1 resolved for the measured startup, proven.** A direct bundled
  `runner-host --nice 10`, matching container startup and the remote fallback,
  now reports all seven tasks at 10 rather than one at 10 and six at 0.
  Linux performs its one-time task scan before serving a runner.
  Each tid passes through `lowerProcess`, preserving its never-raise guard.
  A bundled host started under nice 15 remained at 15 for every task with
  both `--nice 0` and `--nice 10`, on both Nodes.
- **Later non-main creation checked.** A Node preload started a worker
  before host startup. After lowering, the probe recorded eight tasks at
  10, then signalled that worker to create a nested worker. It recorded
  nine tasks, all at 10, on both Nodes. Inheritance from an already-lowered
  non-main creator works. The source now explicitly states its startup
  quiescence assumption. This does not prove a single snapshot catches a
  thread created during enumeration by a creator not yet lowered; that
  previously noted race remains plausible, with no reproduced failure.
- **N2 resolved for the default fallback, proven.** With no `launch.nice`
  and an empty executable directory as PATH, `runnerHostSpawnSpec` now
  returns `--nice 10` plus `fallbackNice: 10`. An actual default
  `spawnRunnerHost` through that path reported seven tasks at 10 on both
  Nodes. Positive local values always reach host startup; zero omits the
  flag and returns before the thread scan, priority reads or writes.
- **N1 resolved.** `assemble.ts:149-150` now names the internal/test-only
  in-process path and says it keeps the daemon's niceness.

### Repair seams and platform limits

The configured start-time value now flows explicitly through container
assembly, guard, runner and `openRunnerHostChannel`. Nullish defaults preserve
zero; the manager no longer obtains a possibly unrelated mutable process
default. The shipped remote caller likewise passes `launch.nice ?? TEST_NICE`
explicitly. No existing policy/store state read moved. The extra builtin
imports in `low-priority.ts` remain light and do no import-time lookup or
spawn. The static-import test passes. The previously checked work-count and
read-moment code and pins have no diff in this repair.

The actual `hostCommand` string was executed with `/bin/sh -c`, using paths
with spaces and apostrophes, on both Node versions. With `nice` discoverable,
all seven host tasks were 10; with PATH pointing only to an empty directory,
the `else exec` branch also produced seven tasks at 10. Zero produced seven
tasks at the inherited 0. Every host stayed alive until stdin closed and
exited 0. The command's quoting, `if` syntax and both `exec` branches work
under this Linux `sh`; this was not an SSH service integration test.

On macOS, the source skips `/proc` and retains main/process priority lowering;
local start still uses the platform-tested `nice` wrapper. No Mac was
available, so macOS runtime behavior is **unverified**, as in the first review.
No ongoing thread walk was introduced.

### R1. Remote wrapper treats the configured target as an increment

**Proven, nonblocking note**, `remote/connect.ts:223`. `nice -n N` adds N to
the shell's current niceness. Unlike local `runnerHostSpawnSpec`, this new
remote wrapper does not subtract the inherited value. A remote shell already
at 5 with `runner.nice: 10` starts every host thread at 15; a shell at 15
starts them at 19. The startup never-raise guard correctly leaves those values
alone, so it cannot undo the excess lowering. This can unnecessarily delay
remote results on a busy machine.

Independent reproduction generated the real `hostCommand`, pointed its bundle
path at the candidate, then spawned `/usr/bin/nice -n <inherited> /bin/sh -c
<command>` and sampled every `/proc/<host>/task/*/stat` after 500 ms:

| Inherited shell nice | Configured target | Every host task | Exit |
| ---: | ---: | ---: | ---: |
| 5 | 10 | 15 | 0 |
| 15 | 10 | 19 | 0 |
| 5 | 0 | 5 | 0 |
| 15 | 0 | 15 | 0 |

**Follow-up:** make the remote wrapper use the same target-minus-current,
clamped-at-zero rule as the local wrapper, with tests for inherited values
below and above the configured target. Preserve the missing-tool branch and
zero's no-op. This is recorded as a note under the bounded re-review rule:
it does not reproduce the brief's blocker of a thread remaining below the
configured niceness longer than the old walk, nor does it raise priority.

The repair can proceed to the coordinator's landing decision with this note
and the explicitly pending CI evidence.
