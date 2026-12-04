# Issue 359: manual retry and mixed named status

Recommendation: keep this as a human decision on the existing manual-group
policy and its completeness signal; the source confirms the reported mechanism,
but live reproduction was skipped under the host-load rule.

Examined 2026-12-04. Reported version: **0.1.744**. Installed CLI inspected:
**0.1.748**. Repository source: **0.1.749**, commit
`91aed0b8c24b7a21c75802ef12aa1c106202dafc`. No product, spec, status or skill changes.

| Question | Finding and evidence tag |
| --- | --- |
| Does environment retry open a manual group's moment? | **Read in source code, 0.1.749:** no. Retry queues/wakes work, while manual eligibility stays closed until a group request; its text explicitly names `squeal run browser`. This is consistent with 019 D1/D6, not an accidental browser-specific omission. |
| Can mixed named status omit the retried file and exit 0? | **Read in source code, 0.1.749:** yes. Held group files remain visible but are excluded from verdict counts and failures. A retained current passing subset can produce `pass`/0. Existing verdict tests explicitly pin this exclusion, though they were not run here. |
| Does that fulfill the current contract? | **Inferred from specifications and source, 0.1.749:** it implements the specific manual/held-group exception in 019 D1/D6, but 005 D2's general “every selected file” wording and 011 C5's retained-FAIL promise make the mixed result easy to overread. It is not evidence that every CLI-named file passed. Changing the moment or success scope requires the human's policy decision. |
| Was the reported runtime sequence reproduced? | **Verified by experiment, probe guard with Node 26.13.0:** no. Load rose above the CPU count before the fixture started, so the probe exited 3. No retry or mixed status was executed in the fixture. |

## Commands and observed output

`gh issue view 359 --json body,title,url` exited 0 and returned
[issue 359](https://github.com/hearsay-tools/squeal/issues/359), titled
“squeal retry --reason environment leaves manual browser group files unstarted
and status exits 0 while excluding them”. Its author reports two incidents,
including a mixed named wait exiting 0 with two current files and one browser
file left for its group. No JSON was recorded there. Those are reported
observations, not this researcher's reproduction.

Initial host check, `uptime; getconf _NPROCESSORS_ONLN`, exited 0:

```text
17:38:53 up 8 days, 8:25, 7 users, load average: 6.45, 7.51, 5.46
16
```

`"$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal" --version` exited 0:

```text
0.1.748
```

The session Squeal skill was read before testing. The same launcher's `checks`
exited 0: the repository had no `checks` key, default `tests` ran after edits,
and `Test files now: 0`; typecheck, build and excluded e2e tests were outside
coverage. This was discovery, not validation of the repository.

The synthetic probe was then invoked, before relocation to its final path:

```sh
node research/probes/issue-359/probe.mjs "$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal" > /tmp/issue-359-probe-output.txt
```

It exited **3** with exactly:

```text
{"date":"2026-12-04T16:40:32.223Z","node":"v26.13.0","load":19.79,"cpus":16}
SKIPPED: one-minute load exceeds CPU count
```

The guard runs before the fixture, git repository or daemon is created. No
later experiment was attempted. The retained [probe](probes/issue-359/probe.mjs)
and [README](probes/issue-359/README.md) give the intended exact CLI sequence
and caveat that it has not run. No dependencies were installed by this
researcher; no suite, browser, boat sandbox or manual repository test ran.

## What the sources establish

**Read in source code, 0.1.749.** `src/core/scheduler/slow-trigger.ts`
`momentHolds()` returns false for `manual` and `commit`. Retry intake in
`src/core/scheduler/retries.ts` queues forced work and wakes its lane; it does
not itself open a manual group. `src/core/retry/text.ts` `groupHoldText()`
explicitly prints that a manual group waits for `squeal run <group>`.
`test/cli/retry-queued-group.test.ts` pins the same distinction for held groups.
011 C5 says environment retries are queued at once at normal priority and that
the FAIL remains counted until a passing retry. Queued at once does not mean
that the group's execution gate opens.

**Read in source code, 0.1.749.** `src/cli/wait/named.ts` separates
`leftForPause` from the files its wait holds for and passes the excluded IDs to
`readingOf()`. `src/core/verdict/reads.ts` excludes `leftOut` files from the
failure set. `src/core/verdict/decide.ts` excludes them from the counted files,
while retaining each file's answer. Thus the original failure can remain a
worktree known failure while no longer contributing to the selected verdict.
`test/verdict/decide.test.ts` case “leftOut file is answered in files but
excluded from counts” expects `result: pass`, `code: 0`; case 18 in
`test/verdict/cases-waits.ts` pins the same result for a passing file beside a
held slow file. These tests are evidence read, not passes claimed.

**Inferred from current specification text, 0.1.749.** 019 D1 explicitly says
a manual group's named wait “holds not for its files”; D6 explicitly rejects a
named status wait that starts moment-held files and requires the narrow
`squeal run <group> <path>... --wait 60000` advice. The renderer in
`src/cli/status-wait-groups.ts` supplies that advice for at most ten held files.
005 D2 says a test path selects itself and the wait returns on every selected
file's current result. 011 C15 says named demand does not change which files
run. Read together, the specific group exception explains today's result,
while the broad named-set promise leaves a real communication/policy tension.
Neither a browser-only exception nor automatic retry bypass is authorized by
those sections. C6's worktree counts and C5's retained failure do not make a
mixed named verdict a full-set pass.

## Existing overlap and limits

The existing proposed `retry-untriggered-group` row (2026-11-14, row 011-323
notes 6/7 and `reviews/0.1.478.md` check 2) already records the unopened
commit/manual moment. The parent is carrying that proposal into `gh-359`, not
creating an independent implementation task. Its second timing observation,
a retry staged between the final start check and tier selection, was not
reverified here.

The unresolved empirical question is the exact current text/JSON/exit sequence
after a genuine file-load failure and service recovery. Source reading supports
the issue's mechanism but is not a runtime proof on 0.1.748 or 0.1.749. The
throwaway fixture would exercise shared group policy through node:test; it
would not establish browser-runner-specific behavior. No design is proposed.

Sources: [011 C5/C6/C15](../spec.md), [011 amendment log](../status.md),
[019 D1/D6](../../019-run-triggers/spec.md),
[019 amendment log](../../019-run-triggers/status.md),
[005 D2](../../005-agent-adoption/spec.md), the source/test paths above, and
the issue fetched with `gh`.
