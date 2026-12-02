# #353: direct readers left unqueued

Keep the source-wait hold; investigate the incident's daemon lifecycle before changing automatic scheduling or merging this with #246.

2026-12-02. [Issue #353](https://github.com/hearsay-tools/squeal/issues/353) reports **0.1.740**, Claude Code, worktree revisions 23–27, about 16 changed product files and repeated `npm run prepr` failures. This investigation tested **0.1.741**, the installed version and the checkout bundle, at commit `c9e5cf6f90582d157cc5a92e453ccc60064656b6`. The reported gate and original workspace were not run.

## Questions and verdicts

| Question | Answer | Tag / version |
| --- | --- | --- |
| Are unedited direct readers never queued after live source edits? | **Not reproduced.** One live revision changing 16 sources produced current passing results for a direct reader and a transitive reader, with neither test edited or explicitly requested at that revision. | verified by experiment, 0.1.741 |
| Can the reported stale text and late discovery of a real failure occur? | **Yes, under offline edits followed by explicit restart.** Both readers stayed stale with “nothing queued them (the baseline is lookup-only)”; an explicit named run then found both deliberately introduced failures. This is a partial symptom reproduction, not proof of the incident's cause. | verified by experiment, 0.1.741 |
| Should a source-path wait queue unqueued readers today? | **No.** C15 reserves the one-run request for a test named by its own path; source selections stay lookup-only under the human's hold of 2026-10-20. The probe's source wait selected both readers but returned exit 3 without running them at startup and after the offline edit. | read in source code and verified by experiment, 0.1.741 |
| Does “nothing queued it” lack an actionable command everywhere? | **No.** The source wait printed the exact `squeal retry test/reader.test.mjs test/transitive.test.mjs` command. The issue's external gate excerpt omits guidance; where it was lost is not determined. | verified by experiment, 0.1.741 |
| Does a 16-file change itself suppress execution? | The threshold of 10 keyed paths changes the queue class to catch-up. The live revision still queues misses. A direct-reader-first guarantee for such a revision would change C4's existing ordering. | read in source code, 0.1.741 |

## Bounded reproduction

The host's one-minute load was **0.85**, then **1.06**, against **16 online CPUs**, below the skip threshold. Isolation still required boat.dev. The single sandbox `bx_x4g9h3wm` had **4 CPUs**, load **0.12**, Node **24.22.1**, and no forwarded account secrets. The probe ran from **20:38:57.968 to 20:39:10.171 UTC**, **12.2 s**, without a timeout. No dependencies were installed locally or on the sandbox. The sandbox was deleted afterward.

The [throwaway probe](probes/issue-353/probe.mjs) creates a committed Git fixture with 16 source modules, a node:test reader importing all 16, and a second reader importing one through a bridge. It uses default after-edit checks, a lookup-only baseline, no remote runner, and disabled coverage/complexity. [Output](probes/issue-353/output.txt) preserves commands and exits; home paths are shortened to `~`. The saved script replaces the original literal sandbox home prefix with `homedir()` only.

Commands from the repository root (`boat exec` ran the shown sandbox path after home expansion):

```sh
gh issue view 353 --repo hearsay-tools/squeal --json title,body,comments,url
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
boat new --no-env --no-snapshots --ttl 900 --name squeal-issue-353 --json
boat push bx_x4g9h3wm plugins/claude-code/dist --to ~/squeal-dist --json
boat push bx_x4g9h3wm docs/specifications/011-core/research/probes/issue-353 --to ~/probe --json
boat exec bx_x4g9h3wm -- timeout 600 node ~/probe/probe.mjs
boat delete bx_x4g9h3wm --yes --json
```

In those transfer and execution commands, `~` denotes the sandbox home, not a local shell expansion. The actual calls used its absolute home path. The probe logs every underlying command; `squeal` here abbreviates `node ~/squeal-dist/cli/squeal.mjs` inside the sandbox:

```sh
squeal --version
squeal start
squeal checks
squeal status --wait 10000 src/value0.mjs
squeal run tests test/reader.test.mjs test/transitive.test.mjs --wait 60000
# Write all 16 source values from 1 to 2; wait five seconds.
squeal status --wait 20000 src/value0.mjs
squeal stop
# Write value0 from 2 to -1 while stopped.
squeal start
squeal status --wait 10000 src/value0.mjs
squeal run tests test/reader.test.mjs test/transitive.test.mjs --wait 60000
squeal stop
```

At revision 0 the first source wait returned **3**, two unknown files, followed by the named run's **0**, both current. At live revision 1 the source wait returned **0**, both current, after 0.3 s. At offline revision 2 the source wait returned **3**, two stale files. The explicit run returned **1**, two known failures, both current. These intentional failures are evidence for the fixture; no product test-suite pass is claimed.

## Source explanation and limits

**Read in source code, 0.1.741:** `src/core/scheduler/revision.ts:126` re-keys the content and calls `ledger.settle` without disabling queueing; `src/core/scheduler/ledger.ts:392` queues misses by default unless blocked. `revision.ts:75` defines the 10-keyed-path catch-up threshold. C4 step 4 ranks that group by prior failure and duration, without the edited/direct/transitive subdivision. In contrast, `src/core/scheduler/bootstrap.ts:245–274` preserves lookup-only startup: ordinary unseen changes do not queue misses, while predecessor work, a resumed rest, live dormant-wake edits and held failures have explicit exceptions. A real failure can therefore remain unobserved after an offline edit without the live-revision scheduler dropping it.

**Read in source code, 0.1.741:** C15's 2026-10-25 amendment and `src/cli/status-wait-ask.ts:22–27` retain the source-selection hold. `src/core/status/next-step.ts:144–156` supplies `retry` guidance for stale and never-run files. The report's proposed source-path execution is a policy change, separate from a defect in automatic queueing. The four examined scheduling/wait files above are unchanged between `squeal--v0.1.740` (`ad47b6a6f6ee1bb6d9d5ece46401ad9af5eaa7d2`) and the examined checkout (`git diff squeal--v0.1.740..HEAD -- src/core/scheduler/revision.ts src/core/scheduler/ledger.ts src/core/scheduler/bootstrap.ts src/cli/status-wait-ask.ts` produced no output). This is source equivalence for those files, not a 0.1.740 live reproduction.

**Inferred from this evidence:** [#246 research](issue-246.md) and its held board row cover the reproduced offline-startup behavior. They become a duplicate candidate only if the original daemon lifecycle matches. Held #241 concerns delayed queued transitive work; #245 concerns broad backlog; #351 concerns remote outage policy. None is established as the cause of #353. Their holds stand.

Not determined: whether the original edits occurred while a runner was ready, whether a restart/wake or outage intervened, the original check triggers and closures, or whether the gate selected readers by the same graph as Squeal. This probe uses node:test, two tiny readers, no competing backlog, no harness registration and no remote runner; it does not recreate the original monorepo or 120-second gate. Capture the original daemon start/stop/wake times, revision changed paths, check policy, reader keys/closures and queue reasons before assigning a root cause. Approve any source-path demand or catch-up ordering change separately. The vision's automatic-feedback promise supports fixing a proven dropped live edit while preserving truthful “not current” reporting.

Local artifact checks: `git diff --check` and `node --check docs/specifications/011-core/research/probes/issue-353/probe.mjs` exited 0. `~/.codex/plugins/data/squeal-hearsay/bin/squeal status --wait 60000 docs/specifications/011-core/research/probes/issue-353/probe.mjs` exited 3 at revision 5: “No verdict: no test file's closure holds” the probe; worktree counts were zero known failures and 662 of 2606 files unknown. No local test run or full-suite claim follows from those counts.
