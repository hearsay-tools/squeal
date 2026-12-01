PASS 7d6d7f0c4dee6cd8f3671ddaeb3b9eaf540ad456: 0 blockers, 0 should-fix, 0 nits.

## Verification output

Reviewed on 2026-12-01 at exactly `7d6d7f0c4dee6cd8f3671ddaeb3b9eaf540ad456`, confirmed by `git rev-parse HEAD`. `git status --short` was empty throughout verification. This narrow re-review covers only B1 from `lane-v-visible.md` and the repair delta: test commit `00711d2b668c9f750e452b8e208c543fa76f830a`, then fix commit `7d6d7f0c4dee6cd8f3671ddaeb3b9eaf540ad456`. The first review's other conclusions are retained, not re-prosecuted. Only this findings file is changed and committed.

- **Proven:** `git fetch origin` exited 0; read the first review with `git show origin/main:docs/specifications/011-core/reviews/lane-v-visible.md`.
- **Proven:** `pnpm install --frozen-lockfile` exited 0 in the candidate worktree and each scratch snapshot: lockfile up to date, 325 packages reused, pnpm 12.15.0. All runs below used Node `v26.13.0`, separately, with explicit paths and `--maxWorkers=2`.
- **Proven:** `git diff --check b52d8f1299..HEAD` exited 0. The repair changes only `src/cli/named-file-lines.ts`, its caller in `src/cli/status-wait-lines.ts`, and the new `test/verdict/setup-overlap.test.ts`.
- **Proven:** `git diff --exit-code b52d8f1299..HEAD -- src/core/verdict test/verdict/setup-lines.test.ts test/verdict/lines.test.ts test/verdict/read-moments.test.ts test/verdict/read-moments-run.test.ts test/verdict/read-moments-all.test.ts` exited 0 with no output.
- **Unverified:** `gh run list --commit 7d6d7f0c4dee6cd8f3671ddaeb3b9eaf540ad456 --limit 10 --json databaseId,status,conclusion,headSha,url` returned `[]`. No exact-candidate CI result is available.
- **Unverified:** the session's Squeal launcher (`~/.codex/plugins/data/squeal-hearsay/bin/squeal`) reported default tests, 0 listed files for `checks`. `status src/cli/named-file-lines.ts src/cli/status-wait-lines.ts test/verdict/setup-overlap.test.ts` exited 3 at revision 0: `Selection: unknown, not empty: tests not listed: remote dormant` and `Named test files have no verdict`. No background pass is claimed. The task requires direct evidence because background results are doubtful today.
- Per the narrow brief, verification used targeted tests only. No lint, typecheck, build, full suite, benchmark or Squeal full-suite request was run. The repair changes no store, daemon, scheduler, hook or delivery behavior requiring a benchmark. These results are not release evidence.

Direct candidate runs:

```text
timeout 600 pnpm exec vitest run test/verdict/setup-overlap.test.ts --maxWorkers=2
Test Files  1 passed (1)
     Tests  2 passed (2)
exit 0

timeout 600 pnpm exec vitest run test/verdict/setup-lines.test.ts test/verdict/lines.test.ts test/verdict/read-moments.test.ts test/verdict/read-moments-run.test.ts test/verdict/read-moments-all.test.ts --maxWorkers=2
Test Files  5 passed (5)
     Tests  21 passed (21)
exit 0
```

**Proven, differential evidence:** independently extracted scratch copies with `git archive` at base `1d71ae82f846cbec270660ef2518a744596aff84`, rejected candidate `b52d8f1299055224ebc4c66c3d9fc40469b2c690`, and repaired candidate `7d6d7f0c4dee6cd8f3671ddaeb3b9eaf540ad456`. All 1,565 source files in each copy matched their commit's git blobs. Each copy had its own frozen install. Only throwaway tests were added in scratch; no candidate product file was edited.

Copied the candidate's `setup-overlap.test.ts` byte-for-byte into the rejected copy:

```text
at b52d8f1299055224ebc4c66c3d9fc40469b2c690:
timeout 600 pnpm exec vitest run test/verdict/setup-overlap.test.ts --maxWorkers=2
Test Files  1 failed (1)
     Tests  1 failed | 1 passed (2)
exit 1
```

The first, counted case passes there. The second, real-scheduler case fails at line 126, after its `leftForPause` and absent-`setups` assertions pass:

```text
AssertionError: expected 'Revision: 1 ...' to contain '  FAIL  test/slow.test.ts (global set...'
Missing:
  FAIL  test/slow.test.ts (global setup)
        setup failed: db down
        at test/slow.test.ts:1:41, observed at revision 0, pending
```

Also extracted the original review's complete scheduler reproducer into `test/verdict/lane-v-real-overlap-probe.test.ts` in scratch. At the repaired candidate, added assertions that `setups` is absent and that the entire `namedText` string equals the base renderer's string for that same scheduler snapshot. A separate three-case probe imported the base's real snapshot and print functions alongside the candidate's:

```text
at b52d8f1299055224ebc4c66c3d9fc40469b2c690:
timeout 600 pnpm exec vitest run test/verdict/lane-v-real-overlap-probe.test.ts --maxWorkers=2
Test Files  1 failed (1)
     Tests  1 failed (1)
exit 1; same missing three-line block

at 7d6d7f0c4dee6cd8f3671ddaeb3b9eaf540ad456:
timeout 600 pnpm exec vitest run test/verdict/lane-v-real-overlap-probe.test.ts test/verdict/lane-v-byte-equal-probe.test.ts --maxWorkers=2
Test Files  2 passed (2)
     Tests  4 passed (4)
exit 0
```

## Blockers

None. **B1 is closed, proven by the candidate pass and rejected-candidate failure above.**

## Should-fix

None.

## Nits

None.

## What fits

1. **Proven, existing text is preserved at overlapping paths.** `namedFailures` (`src/cli/named-file-lines.ts:250`) again selects by the same project/path identity as base `1d71ae82f8`, without a kind filter. `failureBlock` is the base's inline formatter extracted unchanged. Thus every selected failure keeps its bytes and relative position, including a setup, counted or not. `namedSetupFailures` (`:265`) suppresses the matching selected identity only in its appended block. The independent case-11 probe adds an ordinary failure at C after the overlapping setup at B; the entire text equals the base snapshot/rendering, the setup occurs once, and stays before C's failure. The original scheduler probe establishes full-text equality for the uncounted, left-for-pause case too.

2. **Proven, the limit of byte equality is exactly the authorized addition.** A store can also contain a counted failed setup at an unselected project/path identity. Then whole text differs from the base by that setup's new block, even if an overlapping setup is also present. The third independent probe seeds case 11 plus `test/another-setup.ts`: removing only the latter's three-line block makes the entire candidate string equal the base string; B's block still occurs once. More generally, the restored selected-failure filter and unchanged formatter preserve all old blocks for any snapshot. Only the supplied counted setups outside selected identities can add blocks. I found no store-dependent loss or reordering introduced by this repair. Identity includes project; equal path text in another project is not deduplicated against this selection.

3. **Proven, overlapping JSON remains additive.** The case-11 probe calls both commits' actual `printNamed --json` functions. Candidate `selection.setups` remains `[{project:"",path:"src/b.test.ts",summary:"Error: db down",observedAt:4}]`. Removing only that member yields byte-equal `JSON.stringify(selection)` to the base; exit code and stderr are equal too. `setupsPayload` (`src/cli/named-print.ts:228`) is untouched by the repair and applies no text deduplication. There is no reason to remove the member: it describes a counted setup failure, while `testFiles` describes the file's own result. Hiding it because text already printed the block would make the structured answer depend on presentation and omit counted evidence.

4. **Proven, the separate-path block keeps its place.** Unedited case 8 passes through both `namedSnapshot` and `waitForNamed` in `setup-lines.test.ts`. The second independent probe adds a selected test failure to case 8 and checks the exact contiguous text: the selected failure's three lines, immediately followed by the setup's three lines. Removing only the setup block leaves full text equal to the base. The call remains directly after `namedFailures` and before focus/class lines (`src/cli/status-wait-lines.ts:435`). `setup-lines.test.ts` and `lines.test.ts` are byte-unchanged since the first review.

5. **Proven, one counting rule and no moved state read.** `src/core/verdict/reads.ts:79` still excludes left-out files, derives their counted projects, then collects failed setups only for those projects or the whole worktree (`:89`). The repair changes none of that module or its callers' reads. Snapshot and wait continue carrying the module's list; the CLI's extra `files` argument only tells the renderer which blocks its preceding call already printed. It reads no store, checks no project eligibility and decides no count or verdict. The three existing read-moment test files remain unchanged and pass.

## Inputs for the coordinator

No fix wave is needed for B1. The repair preserves the first review's passed behavior and the two authorized visible additions. The later version/build step and exact-release full-suite CI remain outside this re-review.
