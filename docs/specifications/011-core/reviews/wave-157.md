# Wave 157 review: row 011-497, gh-371 slice 1

## Verification

Reviewed candidate `cand/0.1.797-gh371`, pinned commit
`cb0a2771481b121d8dad415ae6f33f845f0ed3e3`, range
`9793c268d6..cb0a277148`. Product commit `2f0d2f617f`, C9 amendment
`0231e73853`, bundle/version commit `cb0a277148`.

```text
$ git rev-parse HEAD
cb0a2771481b121d8dad415ae6f33f845f0ed3e3
$ git status --short
(empty, before verification and before writing this review)
$ pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Packages: +325
Done in 218ms using pnpm v12.15.0
$ pnpm run lint
Checked 5144 files in 2s. No fixes applied.
Found 3 warnings.
Found 2 infos.
(exit 0; all diagnostics are outside this range)
$ pnpm run typecheck
$ tsrs --fast --noEmit
(exit 0)
```

Local Node was `v26.13.0`. No build or full suite was run, as instructed.
CI's completed Node 24 job supplies build and committed-bundle drift checks.

Tests ran on a clean `git archive` of the pinned commit in a disposable
boat.dev sandbox, `bx_sak9kw7b`. The two changed source files and the new
test had matching SHA-256 sums in the snapshot and the clean checkout.
`pnpm install --frozen-lockfile` succeeded there with pnpm `12.15.0`.
The exact targeted selection was:

```sh
files=(
  test/cli/start-holds-busy.test.ts
  test/cli/start-stop-busy.test.ts
  test/cli/hold.test.ts
  test/cli/hold-busy.test.ts
  test/cli/hold-wait.test.ts
  test/cli/hold-permit.test.ts
  test/cli/exec.test.ts
  test/scheduler/hold-rows.test.ts
  test/scheduler/hold-placement.test.ts
  test/scheduler/command-hold.test.ts
  test/scheduler/command-hold-note.test.ts
  test/scheduler/command-hold-slow.test.ts
  test/scheduler/decide-holds.test.ts
  test/daemon/hold.test.ts
  test/daemon/exec-requests.test.ts
)
PATH="/tmp/node-v26.13.0-linux-x64/bin:$PATH" \
  timeout 600 pnpm exec vitest run --maxWorkers=2 "${files[@]}"
PATH="/tmp/node-v22.19.0-linux-x64/bin:$PATH" \
  timeout 600 pnpm exec vitest run --maxWorkers=2 "${files[@]}"
```

```text
Node v26.13.0: Test Files 15 passed (15); Tests 94 passed (94); Duration 56.64s
Node v22.19.0: Test Files 15 passed (15); Tests 94 passed (94); Duration 47.01s
Both commands exited 0.
```

Read session Squeal's `checks` and
`status --wait 60000 src/cli/hold.ts src/core/scheduler/hold-rows.ts test/cli/start-holds-busy.test.ts`
through its absolute launcher. The first wait expired during startup. The
next selected 1,670 files: 96 current passes, 1,574 unknown, including ten
awaiting another worktree's shared run. This lookup-only baseline is not a
full-suite verdict. A final narrower wait reported:

```text
$ squeal status --wait 60000 test/cli/start-holds-busy.test.ts
Revision: 0
Selected: test/cli/start-holds-busy.test.ts
Named test files at revision 0: no known failures; 1 test file, each with a current result, after 1.4 s.
Worktree: known failures 0; not current: 1383 of 2796 test files (1383 unknown).
Nothing left runs by itself; waiting again changes nothing.
```

Exact-commit CI observation, via
`gh run view 48805764380 --json status,conclusion,jobs`:
Node 26 version-sensitive and Node 24 lint/typecheck/version-sensitive jobs
passed; Node 22 shards 2 through 6 passed; Node 22 shard 1 was still
running. [CI run](https://github.com/hearsay-tools/squeal/actions/runs/48805764380)
therefore had no final full-suite verdict. Private material run
`48805764320` passed. Pending CI is **unverified**, not a blocker.

No benchmark comparison was supplied or run. The wave brief explicitly
excludes it because CLI `start` is not a benchmark cell area. The scheduler
change extracts the existing parser and partition without changing its rule.

## Verdict: FAIL, B1 / S0 / N0

One **proven** blocker concerns the new test's scheduling assumptions.
No product-code defect was found. The four unchanged contention cases pass
on both requested Node versions, but the explicit review criterion that
they be reliable on slow CI does not hold.

## Blockers

### B1, proven: the local-hold test fails under delayed parent scheduling

**Location:** `test/cli/start-holds-busy.test.ts:178` and `:183`.
The related absolute upper bounds are at `:148` and `:163`.

**Contract:** the wave's done-when requires the four peer-lock cases to prove
the intended start behavior. The review brief additionally requires the new
test not to be timing-fragile on slow CI, criterion 6.

The independent holder starts its 2,500 ms release timer before it writes
`held` to stdout (`test/status/hold-lock.ts`). Only after the parent consumes
that message does `start()` begin measuring `tookMs`. The assertion requires
at least 2,000 ms of that remaining interval. A scheduling delay exceeding
500 ms can therefore fail a correct implementation. It measures how promptly
the test process resumed, in addition to the CLI's actual lock wait.

**Discriminating experiment:** in the disposable snapshot, copy the candidate
test to `test/cli/wave157-timing-probe.test.ts` and insert only this line
immediately after its sole `await holding(database, 2_500);`:

```ts
await new Promise((resolve) => setTimeout(resolve, 750));
```

Run with Node `26.13.0`:

```sh
timeout 600 pnpm exec vitest run --maxWorkers=1 \
  test/cli/wave157-timing-probe.test.ts -t 'clears a local hold once'
```

```text
AssertionError: expected 1768 to be greater than or equal to 2000
Test Files 1 failed (1)
Tests 1 failed | 3 skipped (4)
exit 1
```

The preceding `{ code: 0, stderr: "" }` assertion passed. No product file or
clock was altered. This models delayed parent scheduling while the separate
holder continues its timer. It is an experiment against a perturbed test,
not a claim that the unchanged candidate failed its normal targeted run.
The throwaway test was removed afterwards. The two fast cases' `< 2,000 ms`
checks also depend on unrelated git, socket and status work fitting that
wall-clock interval; those upper-bound failures were not experimentally
reproduced.

**One-worker fix:** change the new test file to use observed holder state,
CLI outcomes and hold rows as its evidence. Remove the lower bound on the
remaining wait. For the no-write cases, success while the peer still holds
the lock already discriminates against the old bounded write failure;
avoid a separate absolute two-second assertion over all of `start`. If an
explicit wait-order proof is needed, control the holder's release while
the CLI runs in a separate process, so its synchronous SQLite retry cannot
block the test controller. Preserve all four outcome checks and their
reported lines. Re-run the focused file on Node 26 and 22.19, including the
delayed-parent probe. No product change is needed for this finding.

## Should-fix

None beyond B1.

## Nits

None.

## What fits

1. **No unnecessary write:** `hold.ts:98-101` reads through `openReadOnly`,
   parses and partitions through the same helpers as the writer, and returns
   before `withStore` when nothing would be cleared. The first two committed
   tests execute real WAL reads alongside another process's `BEGIN IMMEDIATE`
   and succeed without waiting for its release. The kept-remote line and
   removed-live-command line retain their exact prior text and ordering.
2. **Transaction reread:** `hold-rows.ts:216-220` reads the current entries
   inside `store.transaction`. A throwaway probe inserted one local and one
   live remote entry at the `withStore` boundary after the preliminary read.
   Both local entries were cleared, both remote entries kept, and all four
   expected lines returned. No partition from the first read is written back.
3. **Fallback and missing:** five further throwaway probes covered forced
   `openReadOnly === null`, real newer-schema refusal, a corrupt/unreadable
   store, a successful open whose `meta` query throws, and a missing store.
   All passed. A spy delegating to the real `withStore` saw one call for each
   refusal/query failure and zero for missing. The null case cleared its
   local hold through the real write. Newer-schema and corrupt opens retained
   the old no-open result; query failure retained the old failed-write result;
   missing returned `[]` and created nothing. These probes are supplementary
   experiments, not permanent candidate tests.
4. **Existing semantics:** the parser extraction preserves filtering and
   placement normalization; the partition preserves the local/expired/dead
   versus live-remote rule. `pruneCommandHolds`, the heartbeat owner, `hold`
   and `exec` lifecycles are unchanged. The targeted checks exercise actual
   daemon cancellation/resume, orphan pruning at heartbeat, expiry and remote
   exec placement. All passed on both Node versions.
5. **Write routing and budgets:** a required write still calls the same
   `withStore` / `writeWithin` path with `busyBoundMs`, preserving Spec 021
   D1 retry/failure output and D15 daemon routing. The late-entry probe and
   normal busy-bound test support this seam. C9's amendment and its dated
   `status.md` entry describe the implemented behavior. Generated CLI bundles
   contain the same read-first path and the version is consistently raised.

Supplementary fallback/race command on boat.dev was
`timeout 600 pnpm exec vitest run --maxWorkers=1 test/cli/wave157-review-probe.test.ts`:
one file, six tests passed, exit 0, 2.42 s on Node 26.13.0. Its partial mocks
intercepted only the read-only refusal and the pre-write injection boundary;
the clearing operation used the real store and transaction. The probe file
was removed and source hashes remained equal to the pinned candidate.

## Inputs for the repair and next wave

- Repair B1 in `test/cli/start-holds-busy.test.ts`, adding a controllable peer
  fixture only if needed. Re-review is bounded to B1 and the repair delta.
  Keep the proven product implementation and the existing output contracts.
- Preserve the order: read-only observation, shared partition, then only
  when needed `withStore(... clearLocalCommandHolds ...)`. That transaction
  must read and decide current entries again; the preflight is not write data.
- Keep the existing write bound and holder diagnostics. Do not solve test
  scheduling by raising the production busy timeout.
- Slice 2, row 011-498, remains separate. This review establishes no evidence
  about runner-keying or dormant-listing retry changes.
- A later release still needs a passing full-suite CI result for its exact
  commit. This review ran no full suite and the observed candidate CI was
  pending.
