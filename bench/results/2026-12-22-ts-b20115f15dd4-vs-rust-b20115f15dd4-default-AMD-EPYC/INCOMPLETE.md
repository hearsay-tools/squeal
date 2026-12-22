# 032-435: candidate 8 TS size-l missed the deadline and two code counts

**Failed, exit 1.** The broad edit timed out. The 120 s follow-up check
and the closed copy later showed all 2,000 test files current and passing,
but **both checks failed** on CRAP and uncovered counts. This differs
from candidate 7 B3. Neither result qualifies for a six-worktree stress
exception. Retain the TS control defect for later Rust verification under
D13. No TypeScript change or rerun.

Worker @1825.186 for @1825, Squawk job `r8-scheduler`. Default profile,
four vCPUs, one new Boat separate from `r8-hooks`. [Both inputs](meta.json)
are 0.2.0-beta.7. Before launch HEAD was the exact stamp, the checkout was
clean and `git diff --exit-code` against it for `bench/*.sh`, `bench/*.mjs`
and `rust/shims/client/socket.mjs` was empty. Verified all 29 disk blobs,
including the shim staged as `clone-socket.mjs`. [SHA-256 manifest](harness.sha256)
from repository root. Unchanged harness, deadlines, scoring and workload.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref b20115f15dd4ced4b2f3acc513bb041ed8b76a44 --rust b20115f15dd4ced4b2f3acc513bb041ed8b76a44 --steps 24 --repeat 3 --cells size-l,wt-3,load-50
```

## TS, first size-l leg

[Cell](cells/size-l@ts-b20115f15dd4-r1/cell.json): one worktree, no
injected load. Start and cold checkpoint exited 0. Inventory first seen
21.25–21.45 s and first result 46.99–47.19 s after spawn. All 2,000
current at revision 0 by 285.44 s. All three code counts were 2,001.

[Session](cells/size-l@ts-b20115f15dd4-r1/session-wt0.jsonl) exit 0.
`checkSession` on the retained rows reported only `wrong or late broad 23`.
All 50 hooks exited 0 (maximum 858.1 ms). Eight break and repair pushes
matched. Step 23, `src/core.ts`, revision 19, SHA-256
`f860ee688b9dc47a9c492bf34f224fae17eba48c418bdfd2e2bdde4022dfe440`:
`timeout`, exit 3, result `none`, reason `pending`, waited 300,176 ms.
The selection named exactly `test/m0.test.ts` through `test/m1999.test.ts`.
1,804 current passes, 196 pending in one running tier including `m10`.
27 had ended but were not yet confirmed. No stale, unknown or failed
files. Selection `complete: true` does not mean execution finished.

## Progress, shutdown and the two later failures

[Sampled](cells/size-l@ts-b20115f15dd4-r1/samples.json) after the last
hook Stop: 155 more children of PID 36928 first seen, the last still
visible at +27.77 s. These are processes, not test counts. The
[daemon](cells/size-l@ts-b20115f15dd4-r1/logs/daemon-b8aae8b2829e2a30.log)
logged no registered session for three seconds as its stop reason. PID
36878 last seen +35.07 s. First stop client sample +120.29 s. CLI stop
exit 0 in 325 ms meant `No daemon running`. Last sample empty. `closed: true`.
Store and code integrity OK, zero foreign key violations, lint disabled.
No logged failed writes or lock failures. 16 long writes, maximum 1,151 ms.

The [two errors](cell-size-l@ts-b20115f15dd4-r1.log) after the timeout
both say `wt0: crap 2000 expected 2001, uncovered 2000 expected 2001`.
The first is the last live-path check, not proof the daemon was alive.
The second is from `offlineImpact` on private closed copies. Neither
requested more tests. No `final` object, final key hash or impact timing.

What the errors establish at each later check, not at the cutoff:

1. `bench/paired-sessions.mjs` passes the last edit revision to `verified`
   in `bench/paired-start.mjs`. `bench/evidence.mjs` runs `testProof`
   first. Each expected path must have a nonpending latest-revision key,
   one file and six test passes current from one ended run, with matching
   producer and observed revision. A stale or missing file throws first.
2. `codeProof` checks source blobs and parsed counts. `coverage` validates
   manifests, parts, hashes, source blobs and coverage of all sources.
   `checkEvidence` then reports **all** mismatched totals, including any
   revision mismatch. Only the two code measures differed. This establishes
   revision 19, 2,000 current files, 14,000 passing checks, 2,000 manifests,
   2,001 source counts and 2,001 qualifying complexity states. It does not
   date the last result or make the named wait a pass.
3. `bench/gen-project.mjs` writes one `f<i>` per module and one `core`.
   No helper functions: `2000 × (1 + 0) + 1 = 2001` functions expected.
   Each measure counts passing states matching the source blob and function
   identity. One qualifying state short per measure does not distinguish an
   absent row from a stale or nonpassing one. No retained per-function rows
   or log identifies the paths or proves both deficits concern one function.

## Controls and unmeasured legs

Compared saved `size-l` cells at `20dc2fd4fe` (candidate 6 scheduler)
and `35d6e7f463` (candidate 7 scheduler). Same TS bundle and launcher,
Node 26.13.0, Vitest 5.0.3, Vite 8.4.0, coverage-v8 5.0.3. All 19 edit
hashes and the baseline key digest `13cc8e61` match every leg below.

| Candidate | CPU steal | Plain Vitest s | Cold checkpoint s | Broad result |
|---|---:|---:|---:|---|
| 6 TS, three | 0.31–1.99% | 142.26–159.96 | 186.03–230.05 | pass, 166.60–188.53 s edit to verdict |
| 6 Rust, three | 0.14–0.47% | 143.29–146.76 | 166.27–199.87 | pass, 154.15–196.40 s edit to verdict |
| 7 TS, first | 22.54% | 325.66 | 342.24 | timeout, 1,404 current, 596 pending |
| 8 TS, first | 11.60% | 204.90 | 278.85 | timeout, 1,804 current, 196 pending |

All six candidate 6 final key digests matched (`04896bb4`). Candidate 7
selected the same 2,000 files but both later proofs stopped on `m10`.
It did not reach these code totals. Different machines; neither steal nor
plain Vitest timings prove cause. No evidence of a worse or matching Rust
outcome here. [Driver](run.log) stopped at the first failed leg. The
[failed scorecard](scorecard.md) has 17 unrun legs, not 17 more observations.

**Rust size-l:** no startup or session. **wt-3:** neither backend ran.
No shutdown or store result to compare to candidate 3's 0/1 Busy/0 with
no closure proof, or candidate 6's nine successful Rust stops and three
closed proofs. Candidate 7 did not run wt-3 either. **load-50:** neither
backend ran. No Rust `statsBusy` observation in this schedule, not zero.
