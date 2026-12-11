# Wave 157, round 2: B1 re-review

## Verification

Candidate `cand/0.1.797-gh371-r2`, pinned commit
`8d3cf2a4ed461153ed2b4d68dda0cdc613e1e767`.
Read [the prior findings](wave-157.md) first. Scope is B1 and repair commit
`2466b4c270`; the other addition is the prior review, cherry-picked onto the
candidate. `src/`, bundles and versions are unchanged from `cb0a277148`.
The earlier product inspection is not repeated here.

The review branch initially held the first review commit. Rebasing onto the
requested candidate dropped that already-present patch and produced this
clean verification tree:

```text
$ git rev-parse HEAD
8d3cf2a4ed461153ed2b4d68dda0cdc613e1e767
$ git status --short
(empty)
$ pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Done in 45ms using pnpm v12.15.0
$ pnpm run lint
Checked 5144 files in 2s. No fixes applied.
Found 3 warnings.
Found 2 infos.
(exit 0; existing diagnostics outside the repair)
$ pnpm run typecheck
$ tsrs --fast --noEmit
(exit 0)
```

Through this session's absolute Squeal launcher:

```text
$ squeal status --wait 60000 test/cli/start-holds-busy.test.ts
Revision: 3 · 8d3cf2a4 + 0
Selected: test/cli/start-holds-busy.test.ts
Named test files at revision 3: no known failures; 1 test file, each with a current result, after 2.0 s.
Worktree: known failures 0; not current: 939 of 2796 test files (939 unknown).
Nothing left runs by itself; waiting again changes nothing.
```

Independent runs used a clean source/test archive of the pinned candidate on
boat.dev sandbox `bx_fzaasf6w`, pnpm `12.15.0`, Vitest `5.0.3`.
The changed test and both product source files had matching SHA-256 sums in
the snapshot and checkout. Installation with the frozen lockfile succeeded.

```sh
PATH="/tmp/node-v26.13.0-linux-x64/bin:$PATH" \
  timeout 600 pnpm exec vitest run --maxWorkers=1 test/cli/start-holds-busy.test.ts
PATH="/tmp/node-v22.19.0-linux-x64/bin:$PATH" \
  timeout 600 pnpm exec vitest run --maxWorkers=1 test/cli/start-holds-busy.test.ts
```

```text
Node v26.13.0: Test Files 1 passed (1); Tests 4 passed (4); Duration 5.25s
Node v22.19.0: Test Files 1 passed (1); Tests 4 passed (4); Duration 5.60s
Both exited 0.
```

Repeated the original discriminating experiment in a throwaway copy,
`test/cli/wave157-r2-timing-probe.test.ts`. In `holding()`, immediately before
`return holder`, inserted:

```ts
await new Promise((resolve) => setTimeout(resolve, 750));
```

This delays the parent after every holder is ready, including the local
hold case that failed in round 1. Product source and the committed test
remained unchanged.

```sh
# Node 26.13.0
timeout 600 pnpm exec vitest run --maxWorkers=1 test/cli/wave157-r2-timing-probe.test.ts
```

```text
Test Files 1 passed (1)
Tests 4 passed (4)
Duration 7.43s
exit 0
```

The throwaway file was removed. No build, full suite or benchmark was run.
The independent four-case runs above are new r2 evidence; the prior review's
94-test runs remain evidence at the earlier commit, not new r2 results.

Exact-candidate [CI run 48808108035](https://github.com/hearsay-tools/squeal/actions/runs/48808108035)
was still `in_progress` when read with `gh run list --commit
8d3cf2a4ed461153ed2b4d68dda0cdc613e1e767`. Private material run
`48808107852` passed. The full-suite CI verdict remains **unverified** and
does not block this bounded review.

## Verdict: PASS, B0 / S0 / N1

**B1 resolved, proven.** The helper no longer measures `tookMs` and none of
the four cases asserts an elapsed duration. The first two cases retain
their success, output and hold-row assertions beside a 30-second holder
and a five-second write bound. A write attempt that exhausts that bound
still discriminates against the old unconditional write path.

For the local-hold success case, `writeLockHeld()` uses its own connection
with `busy_timeout = 0`, attempts `BEGIN IMMEDIATE`, rolls back if acquired,
and closes the connection in `finally`. Its precondition precedes `start`
without an intervening test `await`. Success and removal of the local hold
remain required. The over-bound case still requires exit 1, the holder's
diagnostic, the original hold row, and no daemon request. The 750 ms delay
that exposed B1 no longer causes a false elapsed-time failure.

## Blockers

None. The previously blocking B1 is closed.

## Should-fix

None.

## Nits and notes

### N1, plausible, non-blocking: finite holder timer remains a setup assumption

**Location:** `test/cli/start-holds-busy.test.ts:196-199`.
The new precondition expects the holder's three-second timer not to have
expired before the parent probes it. An unusually long parent scheduling
pause could fail this setup assertion even with correct CLI behavior. The
repair removes the demonstrated 500 ms scheduling allowance and passes the
750 ms probe; a pause exhausting the new three-second window was not tested.
This is not a reproduced regression or a remaining blocker under B1.

If this setup becomes flaky, one worker can replace the fixed release timer
with a release handshake while running the CLI in a separate process, so
the controller can release the peer during synchronous SQLite waits. There
is no reason to change a production timeout for this note.

## What fits and inputs for the next wave

- The repair changes only the test and introduces no product, bundle,
  protocol or type-contract change. The prior review's settled product
  conclusions continue to apply.
- All four contention outcomes remain checked, including the exact kept,
  ended and busy-holder output. Both requested Node versions pass.
- No further B1 repair is required. N1 is an optional fixture improvement
  if longer scheduling stalls become an observed problem.
- Release still needs passing full-suite CI on its exact release commit.
  The pending CI observation above is not a full-suite pass.
