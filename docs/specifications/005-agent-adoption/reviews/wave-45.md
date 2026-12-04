# Wave 45 review

Candidate: `cand/0.1.753`, `3d3a55460f85ad2dd77ceb8c04ed446220527eff`.
Range: `3d08736a6e..3d3a55460f`.

**FAIL: 2 proven blockers, 1 plausible should-fix, 1 proven documentation nit.**

## Verification

The checkout's `git rev-parse HEAD` matched the candidate exactly. `git status --short` was empty before verification and after removing the temporary review probe. Product source was never changed.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile unchanged; 325 packages reused. |
| `pnpm run lint` | Exit 0; 4,872 files checked; 3 warnings and 2 informational diagnostics in unchanged files. |
| `pnpm run typecheck` | Exit 0. |
| `pnpm run build` | Exit 0; all five harness builds completed; no tracked or untracked build drift. |
| `squeal checks` | Default test check; lookup-only baseline; E2E tests, typecheck and build outside coverage. |
| `squeal status --wait 60000` with the eleven test paths below | Exit 0 on the clean candidate at revision 4: `no known failures; 11 test files, each with a current result, after 12.2 s`. Worktree: 0 known failures; 519 of 2,625 files not current (1 running, 518 unknown). |
| `timeout 60 pnpm exec vitest run test/code/coverage/wave45-review-probe.test.ts --maxWorkers=1` | Node 26: the four initial assertions failed, proving B1 and B2. |
| `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 60 pnpm exec vitest run test/code/coverage/wave45-review-probe.test.ts --maxWorkers=1` | Exit 1; 7 tests: 4 failed as expected for B1/B2, 3 passed. |
| `squeal status --wait 60000 test/code/coverage/wave45-review-probe.test.ts` | Same four failures current at revision 3; all seven probe tests had results. |
| `gh run view 47443651389 --json status,conclusion,headSha,jobs` | Exact candidate SHA. Node 26 version-sensitive and Node 24 lint/typecheck/version-sensitive jobs passed; all six Node 22 shards still running at the last observation. Overall `in_progress`, no full-suite pass claimed. |

The eleven selected files:

```text
test/code/coverage/writer-drain.test.ts
test/code/coverage/writer-busy.test.ts
test/code/count/type-keyword.test.ts
test/cli/run-implicit-lint.test.ts
test/scheduler/implicit-lint-request.test.ts
test/cli/setup/allow-container.test.ts
test/harness/setup-skill.test.ts
test/runner-host/container/consent.test.ts
test/runner-host/container/runner.test.ts
test/lint/cli/report.test.ts
test/lint/surface/report.test.ts
```

The CLI written as `squeal` above was the absolute launcher supplied by this session's SQUEAL messages. The first broad source-path wait timed out: 164 selected files passed, 3 remained queued, and 561 were unknown. The narrower named-test wait then obtained current results for the eleven files. No local full suite or full-suite checkpoint was run.

The temporary probe only added tests to this exact candidate. Its failures are direct reproductions against unchanged product source, not a clean-tree suite result. It was removed before the final clean-tree status read and is reproduced sufficiently below for the repair worker.

**Unverified verification item:** no Wave 45 boat.dev benchmark comparison was found in the candidate or `bench/results/`. W2's brief requests the cells to compare, rather than a run. Step 6c's performance evidence remains absent; this is not a product blocker. No benchmark was run on this host.

## Blockers

### B1, proven: an existing pace wait defeats the shutdown drain and its bound

Location: `src/core/code/coverage/writer.ts:500`, `:589`, `:617`; daemon caller `src/core/daemon/daemon.ts:1461`.

Contract: W2's done-when requires that close never exceed the drain bound plus one in-flight file. The dated human decision in spec 015's `status.md` requires storing completed results' coverage for up to 10 seconds, then dropping the rest as `closed`.

`paced()` checks `draining` only before awaiting `pace.wait()`. Starting a drain cannot wake a wait already in progress. At the drain deadline, `finish()` sets `closed` but still awaits `running`, which includes that same sleeping loop. No mapping or write needs to be in flight for this delay. It also wastes the entire drain interval instead of processing the queued records.

Reproduction, using `commonDir` and `ON` from `test/code/helpers.ts`, real `createCoverageWriter` and `shareRecord`, and Vitest fake timers:

```ts
vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"], now: 1_000 });
let lookups = 0;
const w = createCoverageWriter({
  commonDir: commonDir(), format: "sha1", policy: () => ON,
  worker: null, log: () => {},
  resultKey: () => {
    if (++lookups === 1) vi.setSystemTime(Date.now() + 30_000);
    return "key";
  },
});
const record = shareRecord({ v: 1, sources: [], unread: [] }, COVERAGE_RECORD_VERSION);
w.recordMapped("run", { project: "", path: "test/a.test.ts" }, record);
w.recordMapped("run", { project: "", path: "test/b.test.ts" }, record);
await vi.advanceTimersByTimeAsync(1); // first lookup finished; next job waits
let ended = false;
const closed = w.close({ drainMs: 10_000 }).then(() => { ended = true; });
await vi.advanceTimersByTimeAsync(10_001);
expect(ended).toBe(true); // FAIL: false
```

Advancing another 20,001 ms lets `closed` resolve. Only one result lookup occurred, and one already mapped record was dropped as `closed`. The probe does not spend 30 seconds processing a file after close: the first synchronous lookup completed before close was called. Its elapsed time established an ordinary pace debt. Spec 015 D8 explicitly allows slow main-thread mapping, and the shared pace has no maximum debt.

The daemon awaits this writer in its common shutdown path. The later relay, runner and cleanup steps cannot make this wait shorter. This proves an overrun, not an infinite hang.

**Repair:** make the writer's existing pacing wait interruptible when draining or closing starts, without changing ordinary pacing. A local wake promise raced with the current wait is one possible approach. Add a regression with a pace debt greater than the drain bound and no mapping in flight; both queued mapped records should store promptly, `idle()` should settle, and close should leave no timer. Also retain the busy-store and in-flight-flush coverage.

### B2, proven: inherited object names bypass undeclared-target validation and throw

Location: `src/cli/setup/allow-container.ts:75`, `:85`.

Contract: W4 requires an undeclared container target to produce a usage error without writing consent.

The declaration check uses `declared[t] === undefined`. For `constructor`, `toString` and `__proto__`, an ordinary containers map supplies an inherited property. Validation passes, then `target?.image.includes(...)` throws because that inherited value has no image. `setupCommand` rejects instead of resolving with exit code 2 and a clear undeclared-target diagnostic.

Reproduced on Node 26 and 22.19 with a repository declaring only:

```json
{ "containers": { "backend": { "image": "backend" } } }
```

For each of those three target names, this assertion failed:

```ts
await expect(setupCommand(["--allow-container", target], io)).resolves.toBe(2);
```

Actual error: `TypeError: Cannot read properties of undefined (reading 'includes')`, at `allow-container.ts:85`. No consent was written, but the specified usage-error behavior is broken.

**Repair:** use `Object.hasOwn(declared, t)` for membership before looking up the target. Add these three inputs to the undeclared-target tests and assert exit 2, the diagnostic, and an unchanged consent file.

## Should-fix

### S1, plausible: concurrent setup commands can lose consent updates

Location: `src/cli/setup/allow-container.ts:37`, `:44`, `:50`.

The new writer reads existing consent, computes the updated entry, reads the document again, then truncates and writes it without a lock. Two setup processes for different repositories can read the same document before either writes; the last write can erase the other's new entry. Commands for the same origin entry can also lose an added target because the merged entry was computed from the first read.

Sequential preservation passed, including an existing `targets: "all"` origin entry, its Compose/network settings, top-level metadata, and another repository. No concurrent-process reproduction was run, so S1 is not blocking. If concurrency is supported, serialize read/merge/write under a user-config lock and use atomic replacement; atomic rename alone does not prevent lost updates. Add a two-process regression before claiming concurrent preservation.

## Nits

### N1, proven: board and normative text still await completion updates

All five rows remain `running` in `docs/board/active/{005-agent-adoption,015-coverage-complexity,017-lint-checks,027-docker-execution}.md`. Spec 015 D8 still ends the busy retry budget at writer shutdown; spec 027 D4 still names plain `squeal setup` and only documents the network placeholder. Spec 017 D8 does not yet describe the implicit named lint request and bounded unknown-file field.

The dated 2026-12-04 decisions authorize the new behavior, so the stale normative paragraphs are not grounds for blocking it. The coordinator should reconcile them and move the rows when the repaired wave lands, as the briefs already require. The reviewer changed none of those files.

## What fits

- **Proven, W1:** the seven contextual words are replaced only at retained identifier ranges, with exactly the same UTF-16 length. Existing regression tests cover the three reported files, comparisons and actual type uses. Independent probes preserved parse errors for malformed expressions beside each word and preserved the following function's range with astral Unicode and CRLF before it. Names and hashes still read original text. `COUNTER_VERSION` 5 to 6 is required because the same blobs now have different parse-error/count evidence.
- **Proven, W2:** the existing drain tests cover backlog storage, deadline drops and counted notes, unstored-run discard, and a final lookup of held results. Busy-store tests cover recovery and expiration. An independent controlled asynchronous `putPartsBatch` probe confirmed that close joins an in-flight flush, stores once, settles an earlier `idle()`, and that `runRecorded` after close starts no work or timer. B1 is the uncovered path. Shutdown order is otherwise unchanged.
- **Proven, W3:** `namedGroup` resolves declared names first. CLI resolution, daemon classification, scheduler release, tool selection and wait reads use the same rule. A declared lint group excludes unowned tools, and a declared test group named `lint` is also selected before the implicit fallback by the same source branch. Implicit lint uses the declared-group wait/verdict function, preserving exits 0 for clean, 1 for findings, and 3 for no verdict; an absent implicit group is usage error 2. CLI and scheduler regressions pass. `unknownFiles` is additive in `v: 1`, bounded to 20 checks with the total still in `unknown`; text names the overflow and lets a folder query expose the rest.
- **Proven, W4:** ordinary undeclared names and unreadable/non-object JSON are refused. Sequential updates retain other repositories, union existing enabled targets, preserve `all`, and extend an existing origin entry. A new entry uses the canonical current worktree root; D4 explicitly permits a canonical root or origin, and the consent reader checks that root first. It need not grant Docker consent to every sibling worktree sharing an origin.
- **Proven, W4:** the admitted target's resolved image is used by container startup; missing Compose bindings are refused, the setup warning shows the declaration unfilled, and the container tests pass. Plan wording distinguishes a setup suggestion and names `--slow none`.
- **Proven, mirrors:** there are three active setup skills, in `claude-code`, `codex-runtime`, and `antigravity`; they are byte-identical (SHA-256 `ae712227266bb22d6570dd9594163bc4b85635f831652df8b03ffb295cf3946a`). There is no Pi setup skill in the base or candidate. All four active `squeal/references/policy.md` mirrors, including Pi, are byte-identical (SHA-256 `e56db4465eae25d3033047740877fd3f8b8ad59b1934db2d54647aca44fc55ce`). `git diff --name-only 3d08736a6e..HEAD -- plugins/codex/` is empty. The frozen Codex setup skill is deliberately not one of the active mirrors.

## Inputs for the repair wave

1. W2 owner: interrupt an existing pace wait on drain/close, then retain the single-flight flush, busy-store retry, post-close guard and drop-count contracts. Keep the daemon's 10,000 ms constant and shutdown order.
2. W4 owner: validate declared targets by own membership. Leave the existing root/origin precedence and sequential preservation intact. S1 remains a non-blocking concurrency question.
3. Coordinator: reconcile the board/spec text after repair, record the missing performance evidence, and read the final exact-candidate CI result. CI was still pending at review completion; its passing Node 26/24 jobs do not establish a full-suite pass.

Re-review can be bounded to B1/B2 and the repair delta. No product code was changed by this review.
