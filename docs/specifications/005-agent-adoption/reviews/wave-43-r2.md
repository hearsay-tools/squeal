# Wave 43 narrow re-review: cand/0.1.750-r2

Verdict: **PASS**. **B/S/N: 0/0/0**. Prior **B1 and B2 are closed**, independently verified on Node **26.13.0** and **22.19.0**. No product files were edited. Full-suite CI is still pending; this is not release approval.

## Verification

Scope: `c31ec7a54e844bb98f4d864f97801057e5136109..670651771751e4de3d74024c146c55ce8a32f957`, bounded by B1/B2 in [wave-43.md](wave-43.md). Full candidate range: `cd5ae7cd258d064a559206b5b3b44fa76b4a4f60..670651771751e4de3d74024c146c55ce8a32f957`. Contracts: Wave 43 C1 / row `015-130`, 015 D8 and 028 D5.3. Previously settled P1 and scheduler wiring were not re-prosecuted; the repair changes neither.

Initial local commands:

```text
git rev-parse HEAD
670651771751e4de3d74024c146c55ce8a32f957
git status --short
(no output)
pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Packages: +325
Done in 413ms using pnpm v12.15.0
```

Heavy verification ran on a fresh boat.dev sandbox, `bx_nsbxxm8g`, in a separate clean checkout at the exact same SHA, with authentic ancestry through `squeal--v0.1.748`. No local or remote full suite was requested or run by this reviewer. Commands, probe sources and actual output are preserved in [independent verification evidence](/p/squeal/tasks/d799919f-fb77-4875-8296-8d8dc860b025/files?artifact=909cd108-3c1d-46d3-82fd-2d50497236d2).

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` in sandbox | Exit 0; lockfile current, 325 packages installed. |
| `pnpm run lint` | Exit 0; `Checked 4871 files in 5s. No fixes applied. Found 3 warnings. Found 2 infos.` Diagnostics are outside this repair. |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit`. |
| `pnpm run check:board` | Exit 0; `board: 156 files, 324 open and Triage rows, ok`. |
| `pnpm run check:version cd5ae7cd258d064a559206b5b3b44fa76b4a4f60` | Exit 0; `version bump: 0.1.749 -> 0.1.750, ok`; `adapter version: 1.0.4 -> 1.0.4, ok`. |
| `pnpm run check:private cd5ae7cd258d064a559206b5b3b44fa76b4a4f60` | Exit 0; `private: 2299 added lines in 73 files ... ok`. Local warning: `SQUEAL_PRIVATE_DENYLIST is empty; the private denylist rule is skipped`. That local rule is unverified; exact-SHA Private material CI passed. |
| `pnpm run build` | Exit 0; TypeScript and all five harness bundle builds. |
| `git diff --exit-code` after build | Exit 0; no output. |
| `test -z "$(git ls-files --others --exclude-standard plugins/)"` | Exit 0; no added plugin files. |
| `git status --short` after both targeted runs and after probes | Exit 0; no output. |
| Session Squeal launcher: `code src/core/code/coverage/writer.ts` | All **48 functions at or below CC 20**; maximum **14**, `loop`. `write` 10, `stillOurs` 7, `place` 7, `mapJob` 3, `step` 9, `recordedRun` 11. |
| `git diff --exit-code cd5ae7cd258d064a559206b5b3b44fa76b4a4f60..670651771751e4de3d74024c146c55ce8a32f957 -- test/code/coverage/children.test.ts` | Exit 0; no output. Existing child coverage tests are unchanged across the full wave. |

### Targeted tests on both Nodes

After selecting each exact Node version, `pnpm exec vitest run --maxWorkers=2` with these explicit paths:

```text
test/code/coverage/run-recorded.test.ts
test/code/coverage/writer.test.ts
test/code/coverage/writer-busy.test.ts
test/code/coverage/writer-batch.test.ts
test/code/coverage/other-machine-key.test.ts
test/runner-host/remote/remote-key.test.ts
test/code/coverage/children.test.ts
test/version-sensitive.test.ts
test/harness/skill.test.ts
test/harness/shared/skill-pytest.test.ts
test/harness/skill-wait.test.ts
test/harness/skill-no-edit.test.ts
test/harness/antigravity/plugin-schema.test.ts
test/harness/pi/package.test.ts
test/harness/codex/packaging/skill-description.test.ts
test/harness/codex/packaging/runtime.test.ts
test/keys/key-format.test.ts
test/scheduler/slot-records.test.ts
```

- **Node 26.13.0:** **18 files passed, 149 tests passed**, no skips, exit 0, 15.06 s.
- **Node 22.19.0:** **18 files passed, 149 tests passed**, no skips, exit 0, 16.50 s.
- `run-recorded.test.ts`: all **15** tests passed on each Node, including the four added repair regressions. Unchanged `children.test.ts`: all **8** passed on each Node.

The first Squeal path wait timed out while the daemon had not listed this checkout. Independent two-Node sandbox runs supply the requested verification. A later successful read, with `SQUEAL_CLI` denoting the session's absolute launcher from SQUEAL messages, was:

```text
"$SQUEAL_CLI" status --wait 60000 \
  test/code/coverage/run-recorded.test.ts \
  test/code/coverage/writer.test.ts \
  test/code/coverage/writer-busy.test.ts \
  test/code/coverage/writer-batch.test.ts \
  test/code/coverage/children.test.ts \
  test/code/coverage/other-machine-key.test.ts \
  test/runner-host/remote/remote-key.test.ts
Revision: 0
Named test files at revision 0: no known failures; 7 test files, each with a current result, after 5.5 s.
Worktree: known failures 0; not current: 197 of 2619 test files (197 unknown).
Nothing left runs by itself; waiting again changes nothing.
```

This is evidence for the named files, not a whole-worktree pass.

### Independent probes

The external probe uses real SQLite stores and decodes the final records. Its mid-map wrapper delays importing the real built mapper until a release marker, then forwards the original job. The mapper reads a real malformed `child.json`; the wrapper fabricates no diagnostics. All probes remain outside the candidate checkout.

Commands after selecting each Node:

```text
pnpm exec vitest run --config <external-probe-config>
pnpm exec vitest run --config <external-probe-config> -t 'batch error falls back'
pnpm exec vitest run --config <external-probe-config> -t 'accepted job emits child diagnostic'
```

Initial run on **each Node**: **16 passed, 1 timed out**, exit 1. The timeout was a probe fixture error: it sent two separate `runRecorded` maps for the same run, replacing its own first key and leaving that file waiting for an absent result. Corrected the probe to send one map containing both files, then re-ran only that case: **1 passed, 16 filtered skips**, exit 0 on each Node. Strengthened the accepted-child case to inspect diagnostics inside both actual SQLite transactions, then re-ran only it: **1 passed, 16 filtered skips**, exit 0 on each Node. No product change was made. Final evidence establishes all **17 independent scenarios on both Nodes**, without claiming an all-green initial invocation.

## Prior blockers

### B1 closed: ownership is checked on retry and at every writer write boundary

**Source:** `src/core/code/coverage/writer.ts:411` re-runs `keyOf` for every notified job even when its destination key is cached. `write` at line 270 calls `stillOurs` before opening the code store. Timer/full batches and close flushes share `flush -> write`; non-busy batch failure uses `alone -> write([job])`, which revalidates every single retry too.

`stillOurs` at line 309 handles each lookup exception as a contextual `no-result` drop rather than rejecting the flush or stranding `idle()`. Replaced/null jobs discard cleanly; unresolved jobs return to their result wait, or drop at close. An empty filtered batch returns before `open()`. `flush` calls `onStored` only for a positive stored count. Unnotified runs retain their cached-key fallback.

Independent evidence on both Nodes:

- **Ready timer and ready close:** hold old `r1` coverage during the batch window, transfer ownership to `r2`, store a distinct newer record at the same key, then flush/close the old writer. The decoded record retains `unread: ["new.ts"]`, never `old.ts`; the old writer has zero stored callbacks, drops and notes.
- **Real busy retry:** a separate Node process holds `BEGIN IMMEDIATE`; an instrumented real connection observes an actual busy exception. Transfer ownership, release the lock and store the newer record. The old retry checks ownership again and retains the decoded newer record. Actual trace on both Nodes: `busy attempts 1`, ownership checks `[r1, r1, r2, r2, r1]`.
- **Single fallback:** inject one non-busy batch failure while replacing one job's ownership and writing newer coverage. Its single fallback discards the old record, preserves the decoded newer record and writes the still-owned sibling. Exactly one successful batch callback, no drops.
- **Empty batch and errors:** null cancellation, replacement and a thrown final ownership lookup all settle without opening `code.sqlite`, invoking the policy/open path or calling `onStored`. The thrown lookup produces the expected `no-result` diagnostic. A missing final result waits again, wakes on a renewed handoff and stores after ownership recovers.
- Candidate regressions also compare decoded source paths `new.ts` versus `old.ts`, not only timestamps.

### B2 closed: child diagnostics belong to a job until its outcome is accepted

**Source:** `src/core/code/coverage/writer.ts:428` initializes the active mapping job's buffer and clears `mappingJob` in `finally`. The callback at line 214 buffers by that job's test-file identity. Shallow `Ready`/retry copies share the buffer. `write` calls `tellChildren` only **after awaiting successful `putPartsBatch`** at lines 289-294. Ordinary `drop` publishes buffered children; `discard` clears them and removes payload/children without publishing.

Independent evidence on both Nodes:

- Six real malformed-child cases: **mid-map, held and batch-window**, each with **explicit-null cancellation and replaced ownership**. All resolve `idle()` before close, clean payload plus child directory, and leave **empty drops, zero notes, zero logs, zero stored callbacks and `busy() === false`** after close.
- Accepted malformed-child coverage stays silent before flush and **inside both real SQLite transactions, before and after each transaction body**. Only after both complete does it report exactly one child drop, with the parent record present and one stored callback.
- A genuine no-result outcome retains both the child and no-result diagnostics. Cancelling one job does not leak its buffered diagnostic into the next accepted job.
- Existing `children.test.ts` is unchanged and passes all eight tests on both Nodes, retaining accepted child merging/drop behavior.

## Exact-candidate CI and performance evidence

Read on **2026-12-04 at 19:18 CET (Europe/Warsaw)** using `gh run view` and verified `headSha === 670651771751e4de3d74024c146c55ce8a32f957`:

- [CI 47394369081](https://github.com/hearsay-tools/squeal/actions/runs/47394369081): **in progress**. Node 24 lint/typecheck/version-sensitive and Node 26 version-sensitive jobs **passed**. Node 22 full-suite shards **2/6 and 6/6 passed**; shards **1/6, 3/6, 4/6 and 5/6 remain in progress**. Bundle-version and nightly jobs are skipped. Full-suite evidence is **pending**, not passed.
- [Private material 47394368694](https://github.com/hearsay-tools/squeal/actions/runs/47394368694): **success**, exact same SHA.
- The prior review's missing paired base/candidate benchmark remains missing from `015-130`'s board notes and `bench/results/`. Store/daemon performance under process step 6c remains **unverified**, not a counted finding or blocker. No benchmark was run by this reviewer.

## Blockers, should-fix and nits

None. **B0 / S0 / N0**. No additional finding arose from the repair delta.

## What fits and inputs for the coordinator

Both prior blockers are closed. Preserve ownership revalidation at both `place` and the shared `write` boundary, per-job diagnostic buffers through ready/held/busy copies, post-success diagnostic publication, and silent discard semantics. The prior review's settled P1, explicit scheduler outcomes, committed handoff ordering, bounded run history and unchanged helper contracts remain outside this narrow re-review.

No repair wave is required by these findings. The coordinator still needs exact release-commit passing full-suite CI before release, and must account for the unverified benchmark comparison. This review changes no board/status files and authorizes no landing or release itself.
