# Issue 357: final status read and wait deadline

Date: 2026-12-04. Owner: spec 011 C6 (status) and C15 (named demand); related spec 025 D2/D6 (status/store read performance).

## Verdict

**Not reproduced, because** the incident's exact 43 paths, store and queued-state timeline are unavailable. Faithfully reconstructing that large workspace exceeds the bounded triage budget. No live CLI reproduction, test or benchmark was run. One researcher examined source; the coordinator filed these findings from its returned evidence. No product change is proposed here.

## Evidence

- **Read in official docs (issue report, not independently verified):** [#357](https://github.com/hearsay-tools/squeal/issues/357) reports Squeal 0.1.744, revision 33. A 43-path `status --wait 85998 --json` was terminated after 96 s at load 7.2 on 16 CPUs. About 217 direct readers were current and passing, while about 200 transitive files remained queued. A separate no-wait read reportedly took about 12 s. The report does not supply the actual path list.
- **Verified by experiment (host observation only):** coordinator command `cat /proc/loadavg; getconf _NPROCESSORS_ONLN` returned one-minute load 13.53 and 16 CPUs. The researcher ran the same commands: initially `12.87 14.14 13.65` and 16 CPUs; later `11.87 13.58 13.48` and 16 CPUs. This was not an overload skip. No host performance measurement was attempted.
- **Read in source code (reported 0.1.744 and intake checkout 0.1.747):** `src/cli/wait/wait.ts`, `pollStatus`, computes `final` with `readBound` before calling the synchronous store read. `src/cli/wait/presence.ts` bounds busy waiting, not the CPU cost of a successful synchronous snapshot. `src/cli/wait/named.ts:123` uses a narrow selected read while waiting; its terminal branch at line 241 calls `buildSnapshotWithReads`, then `readNamedFiles` at line 255. `src/cli/named-print.ts:258` awaits `waitForNamed`; JSON serialization follows at line 329. The researcher found no source difference between 0.1.744 and intake HEAD for these four files.
- **Inferred:** this sequencing permits final snapshot and serialization work after the nominal wait deadline. It does not establish that this report's 12 s was spent in those phases, quantify a bound, or prove a regression. The issue's suggested snapshot reuse or early return is an option for later design, not an accepted fix.

## Commands and limits

The incident commands are reported, not rerun here:

```sh
npm run prepr
squeal status --wait 85998 --json <43 changed paths>
squeal status <43 changed paths> --json
```

Angle-bracket text is a placeholder because the report omits the paths. `npm run prepr` belongs to the reporting repository, not this pnpm repository.

Intake fetched with `git fetch origin` and read the report with `gh issue view 357 --repo hearsay-tools/squeal --json state,title,body,labels,url`. Host observations used the exact commands above. The researcher fetched `gh issue view 357 --json number,title,body,state,url,comments` and equivalent reads of #356/#250 without `comments`. Source comparison was `git diff squeal--v0.1.744 HEAD -- src/cli/wait/wait.ts src/cli/wait/named.ts src/cli/wait/presence.ts src/cli/named-print.ts` (empty). Source inspection read those files; no probe was created. Measured CLI version and measured deadline overshoot are therefore **unknown**.

## Duplicates and decision

**Read in official docs / repository board:** origin/main has no #357 row. Open, `triaged` [#250](https://github.com/hearsay-tools/squeal/issues/250) already reports the same no-wait read cost and deadline-overrun symptoms. Its gh-250 proposal and rows 011-408/011-411/011-421 are archived; read optimizations landed in 0.1.572 and 0.1.578. Proposed [gh-356](../../../board/proposed/gh-356.md) covers a 76-path no-wait timeout on 0.1.744. #357 is duplicate symptom/recurrence evidence for #250, with related #356 evidence; a shared present-day cause remains unproven. No open #250 implementation row was found.

The human decides whether to consolidate these incidents and authorize bounded profiling plus a policy for final-read time, or defer until the reporting store and path list are supplied. Any repair must preserve complete, truthful JSON, pending/unknown states and revision/key provenance within an approved small deadline margin. Existing holds stand; no implementation is authorized.
