# Wave 152, round 2 review: PASS

Candidate `cand/0.1.762`, exact commit `834583bc30edcbf6e33916a5f5ad8d8608deff9c`.
Repair range `32cfda1448..834583bc30`: `0f07d36e65` (B1), `8db0955828` (B2), `877ab07a1b` (S1), then bundles. Rows 011-491 and 011-492, gh-353. Reviewed 2026-12-06.

## Verification

Commands ran with HEAD at the exact candidate and the tracked tree clean. The build left it clean. Probes and the comparison source snapshot lived outside the checkout under `/tmp/squeal-wave152-r2-GIDEAm`; no product or repository test file was edited. This report is the only committed file.

| Command | Actual result |
| --- | --- |
| `git rev-parse HEAD`; `git status --short` | `834583bc30edcbf6e33916a5f5ad8d8608deff9c`; empty status, also after build and probes. |
| `timeout 120s pnpm install --frozen-lockfile` | Exit 0. Lockfile up to date; resolution skipped. pnpm 12.15.0. |
| `timeout 120s pnpm run lint` | Exit 0. Checked 4916 files; no fixes; 3 warnings and 2 infos in unchanged files. |
| `timeout 120s pnpm run typecheck` | Exit 0, `tsrs --fast --noEmit`. |
| `timeout 120s pnpm run build` | Exit 0, including all five plugin builds. No tracked drift. |
| `timeout 120s pnpm exec vitest run test/scheduler/dormant-kept-validity.test.ts test/scheduler/catch-up-start-order.test.ts test/scheduler/dormant-remote.test.ts test/scheduler/dormant-moved-files.test.ts test/scheduler/dormant-listing-wake.test.ts test/scheduler/handover-queued.test.ts test/scheduler/listed-before-recheck-handover.test.ts --maxWorkers=2 --testTimeout=60000 --hookTimeout=60000` | Node 26: 7 files, 30 tests passed, 6.49 s. |
| The preceding command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Node 22.19: 7 files, 30 tests passed, 7.89 s. SQLite experimental warnings only. |
| `timeout 120s pnpm exec vitest run test/scheduler/catch-up-order.test.ts test/scheduler/queue.test.ts test/scheduler/catch-up-claims.test.ts test/scheduler/catch-up-turn.test.ts test/scheduler/dormant-listing.test.ts test/scheduler/runner-part-bound.test.ts test/cli/status-wait-direct-promote.test.ts --maxWorkers=2 --testTimeout=60000 --hookTimeout=60000` | Node 26: 7 files, 58 tests passed, 14.35 s. |
| `timeout 120s pnpm exec vitest run --config /tmp/squeal-wave152-r2-GIDEAm/vitest.config.mts /tmp/squeal-wave152-r2-GIDEAm/lifecycle.test.ts --testTimeout=20000 --hookTimeout=20000` | Final independent probe: 16 tests passed, 6.50 s. Recipes below. One worker, fixed test version. |
| `REVIEW_LABEL=before-w1 timeout 90s pnpm exec vitest run --config /tmp/squeal-wave152-r2-GIDEAm/baseline.config.mts /tmp/squeal-wave152-r2-GIDEAm/baseline.test.ts -t 'held foreign fail' --testTimeout=60000 --hookTimeout=60000` | Source snapshot of `d4cd05dc70`, main before W1: 2 diagnostic cases passed, 8 skipped, 4.35 s. Both reproduce the pre-existing observation below. Snapshot extracted with `git archive`; shared checkout untouched. |

Manual runs were explicitly requested by the task. Broad affected coverage also remained incomplete. No full suite was run or requested. Probe development corrected two fixture errors: reading scheduler notes through the log callback, and passing a partial policy directly to `WorktreeKeys`. Those initial failures were probe errors; the final run above uses persisted notes and a complete policy.

**Squeal, proven narrow result; broad coverage unverified.** Used `~/.codex/plugins/data/squeal-hearsay/bin/squeal`. `squeal checks` listed the default edit-triggered test check, 2655 files; typecheck/build/e2e are outside coverage. Two `squeal status --wait 60000 src/core/scheduler/ledger.ts src/core/scheduler/bootstrap.ts src/core/scheduler/handover.ts` calls, each wrapped in `timeout 70s`, ended exit 3 after 60.3 s. The last selected 1564 files: 98 current passes, 1466 pending. The worktree had known failures 0 and 1470 of 2655 files not current (1469 queued, 1 unknown). At that read, two old bundle failures, observed at revisions 50 and 51, remained pending rerun. Subsequently Squeal reported both `FAIL -> PASS` at revision 56. The exact-candidate local build also had no drift, and candidate CI's Node 24 build/bundle checks passed.

A separate `timeout 70s squeal status --wait 60000` naming the seven scheduler test paths in the first test command returned exit 0 after 6.9 s: `Named test files at revision 56: no known failures; 7 test files, each with a current result`. That establishes the narrow affected result, not a broader pass. After writing this report, a supplemental wait naming those seven files plus the two bundle test files returned exit 0: all nine current, no known failures; 1067 worktree files still not current (200 running, 867 queued). That supplemental read is at revision 57 on the docs-only dirty tree, so it is unverified as exact-clean-candidate evidence; the revision-56 results above are the candidate evidence.

**CI, unverified full-suite result.** Read `gh run list --commit 834583bc30edcbf6e33916a5f5ad8d8608deff9c --limit 6 --json databaseId,status,conclusion,name,url` and `gh run view 47587781806 --json status,conclusion,jobs`. [Private material, 47587781841](https://github.com/hearsay-tools/squeal/actions/runs/47587781841) passed. [CI, 47587781806](https://github.com/hearsay-tools/squeal/actions/runs/47587781806) was still in progress at the last read: Node 24 lint/typecheck/version-sensitive/build/bundle checks and Node 26 version-sensitive passed; Node 22 shards 2/6 and 6/6 passed and the other four were still in progress. This is not exact-release full-suite evidence.

**Benchmark, unverified.** No wave-152 `@scheduler` comparison of base release 0.1.761 against this candidate was found in the row notes, brief or benchmark trend. This repeats the round-1 verification gap; it is not a new correctness finding or release gate.

## Verdict

**PASS: 0 blockers. B1, B2 and S1 are closed, proven by the recreated round-1 scenarios.** No new break was proven in the repair. One explicitly requested diagnostic concern is proven pre-existing below. N1, the board, is excluded by the brief and was not edited.

This review is bounded by `reviews/wave-152.md` and the R1 section of `tasks/wave-152.md`. It does not reopen the settled combined edited/direct class, quiet-wait policy, source-path wait policy or cap rule.

## Round-1 findings

### B1 closed, proven: an unwoken start keeps the obligation without certifying the predecessor's key

**Locations:** `src/core/scheduler/ledger.ts:313`, `:817`; `test/scheduler/dormant-kept-validity.test.ts`.

Recreated the round-1 recipe with `dormant-fixture.ts`: `keyedBefore({ failing: [A] })`, mark both A and passing B queued, edit and commit `src/core.ts` while no daemon runs, start `dormantSide({ repo, unbound: true })`. Read `buildSnapshot` and `readHeader`, edit `src/other.ts` during dormancy, close, then start and close a second unbound successor. Both starts make no runner call. At every read:

```text
A and B: key=null, pending=queued
knownFailureCounts: { current: 0, pending: 1, stale: 0 }
header.counts.current: 0
header.testFileCounts.pending: 2
```

A bound successor under explicit lookup-only wakes and runs both owed files at its computed keys. The old failure never reads current during the unwoken interval. This closes the vision principle 2 violation, while preserving the C4 obligation across repeated starts.

Also exercised the changed `#write` branch with a real `WorktreeKeys`, `scan`, `deferredStart` and `dormantLookup(await listingOf())`, for unchanged inputs and an offline source edit. The kept row records the key computed by that listing, with `pending: queued` and the predecessor's revision. At unchanged inputs its own stored failure legitimately reads current; after the edit it reads pending, not current. This is a direct bootstrap/ledger boundary probe: normal listing launch excludes work already owed at start (`runner-wake-listing.ts:94`), so no production listing interleaving is inferred from calling the boundary directly.

### B2 closed, proven: baseline supplies catch-up direct classes before enqueueing

**Locations:** `src/core/scheduler/bootstrap.ts:268`, `:312`; `src/core/scheduler/handover.ts:67`, `:103`; `test/scheduler/catch-up-start-order.test.ts`.

Recreated the stopped-predecessor recipe with `catch-up-fixture.ts`: twelve source paths, six 5000 ms direct readers, six 100 ms transitive readers (`imports: []`, their source in `through`), four host slots and backlog size four, virtual clock. Run the initial baseline under `RUN_MISSING`, hold the runner, edit all twelve paths in one revision, cancel-close, and commit. Add a thirteenth, unowed file whose separate source changes while no daemon runs. Start the successor under default lookup-only and flatten its actual runs:

```text
actual: d0 d1 d2 d3 d4 d5 t0 t1 t2 t3 t4 t5
unowed u: no run, not current
```

The repository regression also covers a large live revision accumulated while a remote was dormant. Both are green. `handover` carries the catch-up paths, and baseline asks for direct classes only after filtering the misses it owes. Classification changes priority; it does not grant permission to queue another miss.

### S1 closed, proven: the dormant-handover regression now tests lookup-only

**Location:** `test/scheduler/dormant-remote.test.ts:95` and its killed-predecessor case.

The helper now explicitly overrides the baseline in this case and asserts the resulting policy. The test changes the unowed file's source too and asserts only the owed file runs. The independent version seeds only A pending, starts unbound, changes both sources during dormancy, closes, and starts a bound lookup-only successor: A runs once and becomes current; B never runs and stays noncurrent. The test no longer passes merely because a run-missing baseline queues everything.

## Repair boundary checks

All statements here are **proven** within the stated fixture scenarios, not claims about every possible interleaving.

- **No new graph call for unowed misses.** Settle and close a twelve-reader baseline with no pending rows, edit all twelve source paths offline and commit, then start lookup-only with `affected` counted. Zero affected calls, zero runs. The changed graph call is conditional on queued catch-up, not merely a large unseen revision.
- **Rejected and abandoned affected calls retain owed work.** Start from the B2 stopped predecessor and the changed unowed thirteenth file. In one case `affected` throws `probe affected rejection`; in the other it never answers before a 400 ms virtual runner-part bound. Each makes one classification call, persists the matching failure/abandonment note, runs all twelve owed files, and leaves the unowed miss alone. A late rejection of the abandoned promise is handled. Restore the adapter, edit one source, and its result becomes current again. The test checks core recovery with a fake adapter; it does not claim to reproduce a hung real remote adapter.
- **Wake/edit orderings.** A scripted dormant remote starts with the stopped predecessor's work. Hold its wake before it binds, reconcile an edit, then release; or hold the wake baseline's first `affected`, submit an edit, then release; or let wake complete and hold the edit's first `invalidate`. Each settles all owed readers at current keys, leaves no pending rows, and runs no unowed file. A separate baseline-start/affected barrier also settles an edit submitted while the start holds its lock. These named interleavings expose no lost enqueue or stale final certification.
- **Round-1 deletion probe still holds.** Seed A pending, start unbound, delete A, close, then wake with a listing containing only B. A's row is retired; neither an A run nor an unrelated B run starts.
- **Round-1 cross-worktree claim probe still holds.** Start and hold another worktree's run at the key main will compute. Main starts unbound with its own A pending, closes, then restarts and wakes. The other worktree's running rows are unchanged, main starts no duplicate, and main adopts the result once the claimant completes. No simultaneous production daemons for the same worktree are assumed.
- **Existing contracts stay covered.** The targeted queue, catch-up ordering/turn/claims, listing, runner-bound and direct-promotion tests pass. The small edited/direct class, unknown-duration placement, four-tier turn and 50-slot cap rule were not rewritten in this repair.

## Nonblocking observation requested by the brief

### Proven, pre-existing: a dormant unkeyed row cannot name its held inherited failure

**Locations:** `src/core/scheduler/bootstrap.ts:378` (`deferredStart`), `src/core/scheduler/owed-at-start.ts:30`, and the existing key-based held-failure read used by `why`. This is not a finding against the repair.

Recipe: run and close the two-file fixture, replace A's stored result at its key with an unconfirmed fail from `foreign`, and inspect `readWhy`. It names the held failure. Test once with A queued and once with A's row not pending. Start unbound, read why, close, and repeat the unbound start. Compare the same recipes against sources extracted from main before W1, `d4cd05dc70`:

| Inputs | Candidate | Main before W1 |
| --- | --- | --- |
| Before dormancy | Held fail found | Held fail found |
| After either unwoken start | A key null; held fail absent from why | A key null; held fail absent from why |
| A handed over queued | Pending A survives both starts; each asks a wake | First start erases pending A; second asks no wake |
| A not pending | No pending A; second asks no wake | Same |

The diagnostic loss predates W1: its deferred start already erased the key. It is not evidence that B1's repair introduced a new loss. With a queued A on the candidate, a later bound start recomputes its key, runs its confirmation once, and makes A current. The ordinary nonpending held-failure debt across repeated unbound starts remains a separate pre-existing limitation; deciding its follow-up belongs to the coordinator.

## Inputs for the coordinator

No further product repair is required by this bounded review. Keep the lookup-only filter before catch-up classification, the bound around the new runner call, and the separation between predecessor obligation and keys computed by this start. N1 remains yours. Record the missing benchmark comparison when available and require passing full-suite CI for the exact release commit before releasing; the pending CI and broad affected checks above are not passes.
