# Wave 158 re-review: row 011-498

PASS `2d4a10472a7e6d3102751bcaa388c21dde60695a`.

Zero blockers, one nonblocking documentation note, no nits. Candidate
`cand/0.1.798-w158-r2`, rebuilt on `83e7cf8a65`. This review is bounded to
the previous review's B1 repair, C1 regression tests, and the
`RunnerWakeOpen.#catchUp` conflict with row 018-105. No product code changed.

## Verification

`git rev-parse HEAD` returned the pinned SHA above. `git status --short` was
empty before writing this report, after removing the temporary probes.

- `pnpm install --frozen-lockfile`: exit 0.
- `pnpm run lint`: exit 0, 5,155 files checked; three existing warnings and
  two infos.
- `pnpm run typecheck`: exit 0.
- Node 26.13.0 narrow command below: exit 0, `Test Files 5 passed (5)`,
  `Tests 14 passed | 1 expected fail (15)`, 6.39 s.
- Node 22.19.0 narrow command plus Agent37 Git-sync test: exit 0,
  `Test Files 6 passed (6)`, `Tests 22 passed | 1 expected fail (23)`, 4.63 s.
- Node 26.13.0 lane/lifecycle command below: exit 0,
  `Test Files 4 passed (4)`, `Tests 120 passed (120)`, 5.91 s.
- Two independent temporary review probes: exit 0, `Tests 2 passed (2)`,
  3.22 s. Their source was removed before this report was committed.
- `git diff --cached --check`: exit 0.
- No build or full suite was run, as instructed.

```sh
timeout 900 pnpm exec vitest run --maxWorkers=4 \
  test/scheduler/busy-dormant-late.test.ts \
  test/scheduler/busy-dormant-listing.test.ts \
  test/scheduler/busy-woken-staged.test.ts \
  test/scheduler/busy-woken-owed.test.ts \
  test/runner-host/remote/stale-untracked-copy.test.ts

timeout 900 env PATH="$HOME/.nvm/versions/node/v22.19.0/bin:$PATH" \
  pnpm exec vitest run --maxWorkers=4 \
  test/scheduler/busy-dormant-late.test.ts \
  test/scheduler/busy-dormant-listing.test.ts \
  test/scheduler/busy-woken-staged.test.ts \
  test/scheduler/busy-woken-owed.test.ts \
  test/runner-host/remote/stale-untracked-copy.test.ts \
  test/runner-host/remote/providers/agent37-git-sync.test.ts

timeout 900 pnpm exec vitest run --maxWorkers=4 \
  test/runner-host/remote/lane-invalidate-kinds.test.ts \
  test/runner-host/remote/providers/agent37-git-sync.test.ts \
  test/scheduler/dormant-listing-drop.test.ts \
  test/scheduler/runner-wake.test.ts

timeout 900 pnpm exec vitest run --maxWorkers=4 \
  test/scheduler/review-wave158-r2.test.ts
```

The expected failure is the existing row 018-106 declared-input remote proof
in `stale-untracked-copy.test.ts`, explicitly marked `it.fails`. It is not a
new failure of this row. Direct tests were requested because the Squeal remote
pool was full. The last Squeal pull, `squeal status --wait 60000` with
`busy-dormant-late.test.ts`, `busy-woken-staged.test.ts` and
`busy-woken-owed.test.ts`, exited 0 at revision 10: all three selected files
had current results and no known failures. Worktree-wide, 871 of 2,803 files
were not current: 13 running, 779 queued, 79 unknown. This is narrow evidence,
not a full-suite pass.

Candidate CI [48811887604](https://github.com/hearsay-tools/squeal/actions/runs/48811887604)
names this exact SHA. At the final read, Node 24, Node 26 and all six Node 22
jobs were still running, with no failed job reported. Full-suite and bundle
verification remain unverified. The coordinator's paired `@contention`
comparison is also unavailable to this review; the parent explicitly asked
not to wait and owns recording it before landing.

## Previously blocking B1: closed

`src/core/scheduler/dormant-listing.ts:109` now holds one scheduler lock turn
from the initial abort/staleness check through every busy retry of
`ports.apply`. Only close stops that retry. An edit, wake or install cannot
take a turn that commits the refused apply's partial ledger state, then cause
the retry to log a stale drop. A listing already stale before apply still
drops. This is the same-lock design explicitly requested for this re-review;
it supersedes the earlier review's fresh-turn repair prescription.

The original B1 fixture was re-run with its interleaving adapted to the new
barrier: release the listing, refuse its late `commitInSlices`, queue the docs
edit without awaiting it, assert the edit remains blocked and no key/current
result is published, then free the refusal. Both A and B become current, with
no stale-drop log and no remote wake. Awaiting the edit before freeing an
infinite refusal, as in the original reproducer, now waits behind the lock;
that old interleaving is unreachable.

The permanent `busy-dormant-late.test.ts` tests also exercise a code edit/wake,
a runtime-selected tentative key, a retired file and close during retry.
They assert stored keys, known states and retirements, not just call counts.
Close ends the retry without publishing the partial lookup or retiring its
file. These tests pass on Node 26 and Node 22.19.

## Previous C1 coverage gap: closed

`test/scheduler/busy-woken-staged.test.ts` now refuses `trackUntracked` and
staged `reconcileRuntime` three times each. The tests compare runner-call
counts with controls, and compare the reconciled runtime key with the control
key. Its third test refuses the dormant commit after that apply's own runtime
reconciliation moved the revision, checking successful adoption and no false
stale drop. All three pass on both tested Node versions.

## Conflict resolution: no demonstrated invalidation loss

`src/core/scheduler/runner-wake-open.ts:394` takes `{ paths, invalidations }`
from `forgetOwed`, awaits `#sendOwed` before the baseline, and gives back the
paths plus `baselineOwed` when that baseline throws. Keeping only paths in
`#givenBack` is consistent with the earlier invalidation having crossed the
runner boundary; a later baseline failure does not undo that invalidation.

An independent scheduler probe records invalidations, throws a non-busy I/O
error at the first baseline's environment write, then sends a second edit.
The first edit's invalidation is delivered exactly once. The second baseline
recovers both affected files as current, A runs once, and the second edit's
invalidation is delivered too.

The real remote lane owns delivery after that boundary:

- `src/core/runner-host/remote/lane.ts:1435` and `:1609` queue invalidations
  while ready or connecting, before attempting remote delivery.
- `sendPending` at `:659` restores rejected sends to the pending map, merging
  newer changes. `lane-invalidate-kinds.test.ts` verifies retention on rejection
  and concurrent invalidation.
- Remote planning flushes that map (`lane-planning.ts`), and a remote run
  flushes it before execution (`lane.ts:1060`).
- Reconnect clears old pending paths (`lane.ts:576`) because it sends a fresh
  tree; invalidations arriving during connect are queued and flushed by
  `compareFirst`. The unchanged remote stale-copy tests and wake tests pass.

Thus a failed baseline neither retracts an accepted invalidation nor removes
the lane's pending retry. `#sendOwed` still uses `tryRunner` for an invalidate
call failure, as row 018-105 did. No new loss attributable to this conflict
resolution was found.

## Nonblocking note

**Proven documentation drift:** `docs/board/active/011-core.md:121` and
`tasks/wave-158.md` still prescribe fresh lock turns and stale drops between
refusals. The requested B1 repair deliberately queues edits/wakes behind the
same apply turn. The coordinator should sync that text and record the accepted
design change when closing the row. This is not a blocker against the design
explicitly supplied in the re-review brief. No nits or further code changes
are requested.

## Earlier CI timeout

Run [48808019481](https://github.com/hearsay-tools/squeal/actions/runs/48808019481)
failed on Node 22 shard 1/6 because Agent37's test “follows an amend, a branch
switch, a detached HEAD and a history it never had” exceeded 5,000 ms at
`test/runner-host/remote/providers/agent37-git-sync.test.ts:157`.
That test exercises Git/bootstrap through fake SSH, not this scheduler path.
The provider and its test have no diff from main `83e7cf8a65` to this candidate.
The unchanged test passes in the targeted Node 22.19 and Node 26 runs above.
The timeout was not reproduced; no causal link to row 011-498 was demonstrated.
This does not establish that the earlier CI failure is resolved.

## Inputs for landing

B1 and C1 are closed within this review's scope. Keep the one-lock ownership
of a refused dormant apply and the remote lane's ownership of pending
invalidations. The coordinator still needs the exact candidate's CI outcome,
the benchmark evidence and the documentation sync above. This review makes
no claim about completion of those pending checks.
