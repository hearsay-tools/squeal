# Wave 158 review: row 011-498

FAIL `8f4711e72d5e1d49f764f0116614b92a80974b7f`.

One proven blocker, one proven test-coverage should-fix, no nits. Candidate
`cand/0.1.797-w158`, range `9793c268d6..8f4711e72d`. Reviewed against the wave
158 brief, issue-371 research addendum findings 2 and 3, 011 C4/C9/C15,
021 D2 and 026 D28.1/D28.3. No product code changed in this review.

## Verification

`git rev-parse HEAD` returned the pinned SHA above. `git status --short` was
empty before verification and after removing the temporary probes.

- `pnpm install --frozen-lockfile`: exit 0, lockfile current, 325 packages reused.
- `pnpm run lint`: exit 0, `Checked 5154 files in 3s. No fixes applied.`
  Three warnings and two infos in unchanged files.
- `pnpm run typecheck`: exit 0, `tsrs --fast --noEmit`.
- The clean-candidate Node 26.13.0 targeted command below: exit 0,
  `Test Files 10 passed (10)`, `Tests 77 passed (77)`, 11.77 s.
- The clean-candidate Node 22.19.0 command below: exit 0,
  `Test Files 5 passed (5)`, `Tests 18 passed (18)`, 8.07 s.
- `git diff --check`: exit 0.
- No local build or full suite was run, as instructed by the brief.

```sh
timeout 900 pnpm exec vitest run --maxWorkers=4 \
  test/scheduler/busy-dormant-listing.test.ts \
  test/scheduler/busy-woken-baseline.test.ts \
  test/scheduler/busy-woken-owed.test.ts \
  test/scheduler/busy-omitted-count.test.ts \
  test/harness/test-command-listing.test.ts \
  test/scheduler/dormant-listing-drop.test.ts \
  test/scheduler/dormant-listing-runtime.test.ts \
  test/scheduler/start-touch-dormant.test.ts \
  test/scheduler/dormant-listing-wake.test.ts \
  test/scheduler/dormant-wake-added.test.ts

timeout 900 env PATH="$HOME/.nvm/versions/node/v22.19.0/bin:$PATH" \
  pnpm exec vitest run --maxWorkers=4 \
  test/scheduler/busy-dormant-listing.test.ts \
  test/scheduler/busy-woken-baseline.test.ts \
  test/scheduler/busy-woken-owed.test.ts \
  test/scheduler/busy-omitted-count.test.ts \
  test/harness/test-command-listing.test.ts
```

Direct targeted tests were explicitly requested because the host's Squeal
remote pool was full. `squeal checks` initially listed zero test files.
The first `squeal status --wait 60000 src/core/scheduler/bootstrap.ts
src/core/scheduler/dormant-listing.ts src/core/scheduler/keying.ts` exited 3:
the daemon had not listed this worktree's tests at revision 0. Later Squeal
independently ran the temporary blocker probe and reported its same failure.
The temporary file was removed, not repaired; its removal is not a product fix.
Final affected-status pull exited 3 at revision 5: selected 1,075 files,
209 current/pass, 369 pending and 497 unknown. Worktree-wide: known failures
0; 1,413 of 2,799 files not current. This is incomplete affected evidence,
not a passing full validation claim.

CI run [48808019481](https://github.com/hearsay-tools/squeal/actions/runs/48808019481)
is for the exact candidate. At the last read its Node 24 lint/typecheck/version
job and Node 26 version-sensitive job passed; Node 22 shards 4/6 and 6/6
also passed, while the other four shards were still running. Full-suite and
bundle-drift completion remain unverified.

The required paired `@contention` benchmark is not in this candidate.
Coordinator 91cf3136 reported that `squeal--v0.1.796` versus this SHA was still
running on boat.dev, asked the reviewer not to wait, and will record it on
011-498 before landing. Its result is unverified, not a correctness blocker.

## Blocker

### B1. Proven: a stale-drop turn leaves the refused lookup's state publishable

**Locations:** `src/core/scheduler/dormant-listing.ts:124`, `:130` and `:132`;
`src/core/scheduler/bootstrap.ts:491`, `:520` and `:534`.

026 D28.3 requires: "The result is dropped, leaving the state `deferredStart`
made" when the revision moves. The wave's done-when extends this to the gap
between a busy refusal and the next apply turn.

`dormantLookup` changes the shared key index, replaces ledger files, settles
lookup results, and queues ledger writes before `commitInSlices`. If that
commit is refused, `Ledger` puts its drained writes back. The new retry
releases the scheduler lock with all those changes still in the shared ledger.
A docs edit can then move the revision and commit that pending state. The next
listing turn detects the move and logs a drop, but has no rollback or isolated
apply state to discard. The listing's results and keys are already published.

**Experiment:** at the pinned candidate, start a dormant sibling beside a
keyed worktree, refuse only `dormantLookup`'s outer `commitInSlices`
transactions, wait for the first refusal, then edit `docs/foo.md` before freeing
the refusal. The listing settles with:

```text
log: ["dormant listing dropped: the revision moved"]
remote wakes: 0
keyOf(A): non-null
keyOf(B): non-null
current(A): true
current(B): true
AssertionError: dropped lookup must not publish its partial state
expected <key> to be null
```

This reproduced on Node 26.13.0 and Node 22.19.0. The otherwise identical
no-edit retry control passes after three refusals. A late-refusal close control
also passes, so the demonstrated leak is the intervening revision/commit path.
This proves a dropped listing was published; it does not prove that these
particular docs-only edits make the adopted result's source bytes stale.

**One-worker repair:** give the dormant apply one owner of its speculative
state, including pending ledger writes, tentative keys and retirements. Before
a retry releases the lock, ensure another lock turn cannot publish an
unaccepted attempt. A later stale drop must discard only that attempt's effects,
without undoing the intervening edit or a completed woken baseline. Keep the
fresh-turn staleness check and the distinction for the apply's own runtime
revision. Merely moving the omitted-count write first does not protect later
refusals.

Add permanent tests refusing the commit after keying/settling, then moving the
revision before retry. Assert both the drop log and the resulting key/state
rows, not just that `ports.apply` was not called a second time. Include a
runtime-selected file and a file retired by the listing, so tentative pins and
pending retirements cannot escape through a different commit.

Minimal reproduction, saved as a temporary test under `test/scheduler/`:

```ts
import { expect, it } from "vitest";
import { refusals, refuseTransactions, through } from "./busy-keying-fixture.js";
import {
  A, B, dormantSide, fakeListing, keyedBefore, keyOf, UNIT,
} from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

it("a late refused lookup leaves no state when dropped", { timeout: 30000 }, async () => {
  const before = await keyedBefore();
  const listing = fakeListing(undefined, true);
  const log: string[] = [];
  const { side, remote } = await dormantSide({
    repo: before.repo,
    root: before.repo.other,
    listing: listing.call,
    policy: {
      ...groupPolicy({ checks: [UNIT] }),
      baseline: { onStart: "lookup-only" },
    },
    busy: true,
    log: (line) => log.push(line),
  });
  const plan = refusals(Infinity);
  const restore = refuseTransactions(side.store, plan, (stack) =>
    through("commitInSlices", "scheduler/ledger.ts")(stack) &&
    through("dormantLookup", "scheduler/bootstrap.ts")(stack),
  );
  try {
    listing.release();
    await expect.poll(() => plan.refused(), { timeout: 5000 }).toBeGreaterThan(0);
    await side.edit("watch", "docs/foo.md");
    plan.free();
    await side.scheduler.dormantListingSettled();
    await side.rest();
    expect(log).toContain("dormant listing dropped: the revision moved");
    expect(remote.wakes()).toBe(0);
    expect(keyOf(side, A)).toBeNull(); // Fails: a published key remains.
    expect(side.current(A) || side.current(B)).toBe(false);
  } finally {
    restore();
  }
});
```

Run with `timeout 900 pnpm exec vitest run --maxWorkers=4 <temporary-test-path>`.

## Should-fix

### C1. Proven in source: permanent tests omit the staged-runtime retry boundary

`test/scheduler/busy-woken-baseline.test.ts:67` covers held-file take,
environments, the import graph and closure storage. It never refuses
`trackUntracked` or `reconcileRuntime`, although both are named by the brief
and the latter changes `#staged` handling in this candidate
(`src/core/scheduler/keying.ts:1136`). The dormant tests likewise refuse only
the omitted count and the first environment write before testing staleness.

Temporary review probes passed for: a newly walked ignored input's
`trackUntracked` write refused three times; a staged ignored runtime candidate's
reconciliation refused three times, with runner-call counts matching its
control; and a dormant commit refused after that apply's own reconciliation
moved the revision, without a false stale drop. Preserve these as regression
tests in the repair. This is a coverage gap, not a second demonstrated product
failure.

## Nits

None.

## What fits

- **Omitted count / runner honesty:** the listing helper returns data only.
  Both callers write the count outside `tryRunner`, in their retried write
  boundary. The busy refusal does not enter the runner-failure path that sets
  `ledger.broken` and produces "no key, a runner call failed". Baseline and
  refinement refusal tests pass without extra runner listings.
- **Baseline write repeatability:** held-file take is transactional;
  `readEnvironments` retains successful key changes while retrying the import
  graph; `resolveClosures` retains tracked changes and writes closures after
  hashing. `#observedBefore`, `#unstored` and `#untracked` cover earlier
  in-memory progress. `reconcileRuntime` now retains staged paths until the
  reconciliation succeeds. The targeted and temporary probes above pass.
- **Owed baseline and edits:** `#catchUp` gives both back on a throw; the
  scheduler returns unseen changes to `#waitChanges`. Temporary non-busy
  failure probes at closure storage, the first sliced commit and the final
  baseline commit all recover A's first edit and B's second edit, with exactly
  one run per file. Existing tests cover an edit arriving during busy retry,
  serialization and close during backoff. No overlapping baseline was found.
- **Dormant retry mechanics:** each retry takes a new lock turn and checks
  abort/staleness; own runtime revision movement does not falsely stale the
  retry. Early-refusal edit/wake/close cases and the late-close control pass.
  B1 is specifically the shared partial state left between turns.
- **Caller audit:** `RunnerWakeListing` is the only production caller of
  `dormantLookup`; it now awaits the task's retry before `onListed`, wake and
  pump. The daemon test wrapper only forwards that call. No other production
  caller relied on the former swallowed busy commit.

## Inputs for the repair wave

Keep this repair inside the dormant apply ownership boundary and its tests.
Retain bounded SQLite slices and existing backoff; no runner call should be
repeated to recover a store write. Do not mask an external revision move by
updating the captured revision outside the failed apply's lock turn. Verify a
stale drop after late refusal leaves no attempt-owned keys, results, tentative
pins or retirements available to an intervening commit. Re-run the targeted
sets above and the new late-refusal tests on Node 22.19. Full-suite completion
and the benchmark comparison remain the coordinator's recorded evidence.
