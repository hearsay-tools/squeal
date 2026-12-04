# Wave 45 narrow re-review, round 2

Candidate: `cand/0.1.753-r2`, `e9592946d64304fe316ca995c09f1479b8d5d02a`.
Repair delta: `3d3a55460f..e9592946d6`.
Prior findings: [`wave-45.md`](wave-45.md).

**PASS. B1 and B2 are closed. New findings: B0 S0 N0.**

This review covers the two repairs, their tests and rebuilt bundles only. The original review's non-blocking S1 and N1 remain recorded there; this re-review does not reconsider them or the other Wave 45 mechanisms.

## Verification

`git rev-parse HEAD` matched the supplied candidate exactly. The checkout was clean before verification and after removing the temporary independent probe. Product source was never changed.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile unchanged. |
| `pnpm run lint` | Exit 0; 4,872 files checked; the same 3 warnings and 2 informational diagnostics in unchanged files as round 1. |
| `pnpm run typecheck` | Exit 0. |
| `pnpm run build` | Exit 0; all five harness builds completed. `git diff --name-only` was empty; `git status --short` showed only the temporary probe until it was removed, then was empty. Bundles and `plugins/codex-runtime/runtime.json` match the build. |
| `squeal status --wait 60000` with the six paths below | Exit 0 on the clean pinned candidate, revision 9: `no known failures; 6 test files, each with a current result, after 10.6 s`. Worktree: 0 known failures; 477 of 2,625 files not current (179 running, 275 queued, 23 unknown). |
| `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 60 pnpm exec vitest run test/code/coverage/wave45-r2-review-probe.test.ts --maxWorkers=1` | Exit 0; `Test Files 1 passed (1)`, `Tests 9 passed (9)`, duration 5.36 s. |
| `squeal status --wait 60000 test/code/coverage/wave45-r2-review-probe.test.ts` | Exit 0; the independent probe file had a current result and no known failures at revision 8. |
| `gh run view 47443651389 --json status,conclusion,headSha` | Round 1's exact SHA `3d3a55460f85ad2dd77ceb8c04ed446220527eff`, `completed`, `success`. This is not repair coverage. |
| `gh run view 47449496372 --json status,conclusion,headSha,jobs` | Exact repair SHA `e9592946d64304fe316ca995c09f1479b8d5d02a`, overall `in_progress`; Node 26, Node 24 and all six Node 22 jobs still running at the last observation. |

The named paths for the clean-tree Squeal read were:

```text
test/code/coverage/writer-drain.test.ts
test/code/coverage/writer-busy.test.ts
test/code/coverage/writer-pace.test.ts
test/code/coverage/writer-turns.test.ts
test/code/coverage/pace-shared.test.ts
test/cli/setup/allow-container.test.ts
```

The `squeal` commands used this session's absolute plugin-data launcher. No local full suite or full-suite checkpoint was run. The temporary probe added only review assertions, used unchanged candidate source, and was removed before the final clean-tree status read. Its direct result is independent probe evidence, not a clean-tree suite result.

**Unverified:** full-suite CI for the repair commit is still pending. No passing full-suite claim is made for it. The coordinator must read the final exact-candidate CI result before landing or release according to the project gates.

## B1, proven closed: drain and close wake an existing pacing wait

Repair: `1a8bf5e5a9`; locations `src/core/code/coverage/pace.ts:42` and `src/core/code/coverage/writer.ts:211`, `:577`, `:611`.

`Pace.wait` now accepts an optional abort signal. Both natural completion and abort clear its timer and remove its listener. An already aborted signal creates neither. The writer owns one controller and aborts it only after setting `draining` or `closed`, so a resumed pacing loop sees the stop condition before another wait. The shared pace's debt is not reset.

The committed regression reproduces the original 30-second pacing debt, closes with the 10-second drain, stores both mapped records promptly, settles `idle()`, and asserts no drops or timers. It passes in the current targeted results.

Independent probes added the following checks, all passing:

- The original 30-second-debt scenario with a 10,000 ms drain completed within one fake millisecond, performed both lookups, stored records, settled a previously requested `idle()`, and left no drop, timer or abort listener.
- The same pending wait with `drainMs: 0` also closed within one fake millisecond, stored the already batched record, dropped the remaining job as `closed`, settled `idle()`, and left no timer or listener.
- An ordinary unsignalled zero-delay wait remained asynchronous. A later unsignalled wait preserved its full measured 50 ms debt.
- Thirty natural completions using the same signal had exactly one abort listener while waiting and zero afterwards, with no remaining timers.
- Aborting one of two waits on a shared pace removed only that wait. The other wait and the full 30-second debt remained until due, then completed with no timer left.
- An already aborted signal created no timer or abort listener.

Listener counts were read through Node's `getEventListeners(signal, "abort")`. The writer probe injected a `Pace` subclass that recorded the signals passed to the real `Pace.wait`, so cleanup assertions inspected the writer's actual signal. Existing writer pacing, turn-yielding, shared pacing and busy-store tests also have current passing results.

## B2, proven closed: undeclared target membership uses own keys

Repair: `7be80790b4`; location `src/cli/setup/allow-container.ts:76`.

`Object.hasOwn(declared, t)` rejects inherited names before any target fields are accessed. The committed tests cover `constructor`, `toString` and `__proto__`, with exit code 2, a clear undeclared-target diagnostic, and no new consent file.

Independent probes tested each of those three names while a user-local consent file already held another repository's enabled `targets: "all"` entry. Each command resolved with exit code 2, named the undeclared target, and left the existing file byte-for-byte unchanged. No exception occurred.

## Blockers, should-fix and nits

No new findings in the repair delta. Both previous blockers are resolved by source inspection, current regression results and independent probes. The original S1 concurrency note and N1 documentation completion note are unchanged and remain non-blocking.

## Inputs for the coordinator

The two repairs need no further code change from this review. Read the final result of CI run `47449496372`; its pending state is not a full-suite pass. Reconcile the original review's documentation and performance-evidence notes through the existing landing process.
