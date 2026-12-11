# Issue 371: startup contention and persisted keys

2026-12-11. Recommendation: retain two separately evidenced symptoms in triage.
The 10-second CLI startup refusal is reproduced; persistent runner-key loss is
not reproduced by this bounded probe. No product change is proposed here.

## Questions and verdicts

| Question | Finding and examined version |
| --- | --- |
| Can a store writer make `squeal start` exit 1 after about 10 seconds? | **verified by experiment**, bundled CLI 0.1.794: yes, 10,182 ms, with `could not end the command holds`, `the store is busy after 10.0 s`, holder PID and `nothing started`. A scratch writer stood in for a peer daemon. |
| Does a refused key write erase the existing persisted key? | **verified by experiment**, source 0.1.796: not in the tested store transaction. `SQLITE_BUSY` (`errcode: 5`) left key A intact; an explicit retry after release stored key B. This is a repository-layer result, not a runner or scheduler result. |
| Does a runner-probe failure leave files permanently unkeyed? | **Not determined**: no real runner probe, scheduler recovery, status JSON, edit hook or daemon restart was exercised. The source paths below explain why a failed store write and a runner failure must be investigated separately. |

## Versions, isolation and commands

Issue [#371](https://github.com/hearsay-tools/squeal/issues/371) names 0.1.794 as
the reporting-time version. The actual versions of the December 3–5 incidents
and their revisions are unknown; the issue records no full status JSON.
Read with `gh issue view 371 --repo hearsay-tools/squeal --json title,body,comments,url`.

Source inspected and copied: commit
`3620eae8ffc4da4574af9ab07117a4f1e095b60e`, package 0.1.796.
The bundled CLI copied from this session's retained runtime was 0.1.794;
its `dist/cli/squeal.mjs` SHA-256 was
`06d917ba9d3e0b453d7e11c2e8902bcf1d7bcdad99340bc461a6cca4e8c6ccc5`.
The probe intentionally reports these separate versions: it creates the scratch
store and tests key writes using 0.1.796 source, then invokes the 0.1.794 CLI.

Host preflight commands were `uptime`, `getconf _NPROCESSORS_ONLN`,
`git rev-parse HEAD`, `node --version` and `python3 --version`.
Host one-minute load was 2.60 on 16 CPUs; a later reading was 1.84.
Host Node was 26.13.0 and Python 3.12.3. Neither ran the contention probe.
The disposable, no-secret boat.dev sandbox had Node 24.22.1, SQLite 3.53.4,
4 CPUs and load averages 0.12 / 0.10 / 0.04 at the final probe's start.
This was a bounded lock/refusal experiment, not a performance benchmark.

Exact setup and final probe commands, from the checkout root:

```sh
boat new --no-env --no-snapshots --ttl 600 --name squeal-issue-371-research --json
boat push bx_86cjfhup src --to /tmp/issue371/src
boat push bx_86cjfhup ~/.codex/plugins/data/squeal-hearsay/versions/0.1.794/dist --to /tmp/issue371/runtime
boat push bx_86cjfhup research/probes/issue-371 --to /tmp/issue371/probe
boat ssh bx_86cjfhup -- 'node --experimental-transform-types --disable-warning=ExperimentalWarning /tmp/issue371/probe/probe.mjs /tmp/issue371/src /tmp/issue371/runtime/cli/squeal.mjs'
boat delete bx_86cjfhup --yes --json
```

After the run, the coordinator requested moving the fixture from the temporary
repository-root `research/probes/issue-371` path to
`docs/specifications/011-core/research/probes/issue-371`; use that source path
for `boat push` when repeating it. `boat info bx_86cjfhup --json` subsequently
returned `not_found` (404), confirming deletion.

The probe exited 0 with all assertions met. It created a temporary Git repository,
opened its store through `openStore`, then used a second SQLite connection's
`BEGIN IMMEDIATE` to hold only that scratch store. No real shared store was opened.
The key-write attempt used a 50 ms busy timeout; the CLI kept its normal default.
No stop mark or command hold was seeded in the final probe. No daemon was started.
The scratch directory was removed and the sandbox deleted.

Evidence: [probe and scope](probes/issue-371/README.md),
[executable probe](probes/issue-371/probe.mjs), and
[recorded output](probes/issue-371/result.json).

## Source findings

All source findings below are **read in source code**, 0.1.796 at the commit above.

1. `src/cli/start.ts:59` calls `endStops` before `ensureDaemonProcess`.
   `endStops` calls `clearStoppedMark`, then `endCommandHolds`, and returns failure
   before spawn if either write fails. `src/cli/hold.ts:75` ends holds through
   the command-store write path even when none exist. This matches the measured
   `could not end the command holds` response. The constant in
   `src/core/store/sliced-write.ts:10` is `BUSY_BOUND_MS = 10_000`;
   `src/cli/store-writes.ts:184` applies it to `writeWithin` and formats the holder.

2. The daemon's own opening path is distinct:
   `src/core/daemon/open.ts:56` sets `DAEMON_START_BUSY_TIMEOUT_MS = 120_000`.
   **Inferred**, 0.1.796 source plus 0.1.794 probe: changing only this daemon
   timeout would not address the reproduced CLI failure that happens before spawn.

3. Busy-write recovery already exists. `src/core/store/busy.ts:44`
   implements retry with bounded per-attempt waits and backoff;
   `src/core/scheduler/ledger.ts:764` puts drained updates back when a commit
   throws a busy error. `test/scheduler/unchanged-key-rows.test.ts:198` explicitly
   checks that a refused ledger commit writes its rows on the next commit.
   That existing test was read, not run; the experiment covered only the store
   repository's transaction and explicit retry, without `Ledger`.

4. `src/core/scheduler/context.ts:82` turns a thrown runner call into a recorded
   failure and `null`, without special-casing SQLite busy there.
   `src/core/scheduler/refinement.ts:177` uses that wrapper for invalidation and
   environment calls; `fetchClosures` uses it for closure calls.
   `src/core/status/next-step.ts:232` describes retry on the next edit or
   `run --all`. **Inferred**, 0.1.796: a busy error reaching that runner boundary
   could follow a different recovery path from a refused ledger commit. Whether
   the reported incidents reached it, and which keys/status fields changed,
   remains unproven.

## Limits and next evidence

The reproduced holder was a plain Node process, not a peer daemon. The store was
small, current-schema and synthetic. No successful startup after releasing the
lock, automatic retry, persisted result write, Node 22.19 floor run, or full
multi-worktree incident was tested. The 0.1.794 CLI / 0.1.796 store-source mix and
Node 24.22.1 runtime prevent claiming an exact incident reproduction.

For the second symptom, the deciding evidence would be a bounded real-runner
case with status JSON and key rows captured before the error, immediately after,
and after release without an edit or restart, recording the emitting operation
and actual version. Retaining an old stored key must not make an edited file's
old result current; the experiment establishes persistence only.

Repository tests were not run. The worktree has no dependencies installed and
session Squeal 0.1.794 `checks` reported zero test files. The standalone scratch
probe is the only executed behavioral evidence; cited existing tests are source
evidence. The work remained documentation and throwaway research only.

## 2026-12-11 review addendum

All findings below are **read in source code**, 0.1.796 (`f4b809e7dc`), checked
against the four source friction comments (2026-12-03 to 2026-12-05).

1. **Unnecessary write lock in `squeal start`:** `src/cli/stopped-mark.ts:90-112`
   (`clearStoppedMark`, row 021-39 / #285) checks the per-worktree stop file and
   uses `openReadOnly` for legacy `meta` rows, taking no SQLite write lock when
   no stop mark exists. By contrast, `src/cli/hold.ts:75-85` (`endCommandHolds`)
   unconditionally calls `clearLocalCommandHolds`
   (`src/core/scheduler/hold-rows.ts:203-218`), which opens `store.transaction`
   (`BEGIN IMMEDIATE`) even when no command holds exist. That hits
   `BUSY_BOUND_MS = 10_000` (`src/core/store/sliced-write.ts:10`) before
   spawning the daemon, even though the daemon itself opens with
   `DAEMON_START_BUSY_TIMEOUT_MS = 120_000` (`src/core/daemon/open.ts:56`).

2. **Unretried store write inside `tryRunner`:** `src/core/scheduler/omitted-test-files.ts:30-46`
   (`listTestFilesOf`) calls unretried `recordOmittedTestFiles` (`store.meta.set`)
   inside `tryRunner(context, "testFiles", ...)` in both `src/core/scheduler/refinement.ts:198-204`
   and `src/core/scheduler/bootstrap.ts:153`. When that write throws `SQLITE_BUSY`
   (`database is locked`), `tryRunner` records a worktree-wide (`null`) runner
   failure (`runner testFiles failed: database is locked`) and returns `listed = null`.
   In `applyRunnerPart`, `part.listed === null` calls `keys.unverifyRuntime([null])`
   and `block(ledger, failures)` (`src/core/scheduler/failures.ts:57-85`) marks
   all test files `unknown` with `cause: "runner"` and `ledger.broken = true`.
   `src/core/status/next-step.ts:247-255` renders that as `"no key, a runner call failed"`
   with `"the next edit or squeal run --all --wait calls the runner again"`.
   `fetchRunnerRetry` / `storeRunnerRetry` (`src/core/scheduler/revision.ts:228-251, 331-333`)
   already avoided writing inside `tryRunner` under Spec 021 D2; `listTestFilesOf`
   was left behind.

3. **Unretried store writes in woken `baseline` and `dormantLookup`, plus early `baselineOwed` clear:**
   `src/core/daemon/daemon.ts:1111` lowers `busyTimeoutMs` to `DAEMON_BUSY_TIMEOUT_MS = 5_000`
   once the feed watches. When a dormant worktree later wakes,
   `RunnerWakeOpen.#catchUp` (`src/core/scheduler/runner-wake-open.ts:377-388`)
   clears `this.baselineOwed = false` and calls `forgetOwed()` before awaiting
   `runBaseline`. Inside `baseline` (`src/core/scheduler/bootstrap.ts:139-292`),
   only `commitLast` (`:292`) uses `retryWhileBusy`; five earlier writes
   (`takeHeldFiles` `:151`, `readEnvironments` `:152`, `listTestFilesOf` `:153`,
   `resolveClosures` `:181, :217`, `keys.reconcileRuntime` `:189`) do not. A
   `SQLITE_BUSY` throw from any non-`tryRunner` write rejects `runBaseline`,
   `wakeLater` logs a background error, and `baselineOwed` is already `false`,
   leaving the worktree at `deferredStart`'s unkeyed (`key: null`) rows until
   restart. `dormantLookup` (`bootstrap.ts:461-524`, called from
   `src/core/scheduler/dormant-listing.ts:87-99`) shares the same unretried
   writes (`setEnvironments`, `trackUntracked`, `reconcileRuntime`,
   `recordOmittedTestFiles`) and overlaps `docs/board/approved/dormant-listing-busy-apply.md`.

4. **Already covered / partially mitigated:** `recordTier` / `storeResults`
   already retries on `SQLITE_BUSY` via `TierRecords.#landed`
   (`src/core/scheduler/record.ts:171-182`). Row 025-62 (0.1.793, `7b65efc00c`)
   cut `deferredStart`'s write-lock hold via `known_states` upsert, reducing
   contention frequency without closing the three defects above.
