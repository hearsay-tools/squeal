# Issue 333: a lost remote, named waits and pending retries

2026-11-30. Owner: spec 026 D8 (remote planning), D12 (CLI and observability), with D14 (wake/reconnect lifecycle); related 021 D13 (remote loss policy), D17 (status), and 011 named waits/retries.

## Verdict

**Not reproduced, because** the failed remote and its original worktree/store are unavailable here. Recreating a host-ending incident against a shared provider would affect other sessions, and a faithful isolated provider/daemon fixture was not established in this bounded investigation. No cloud machine was started or stopped. The isolated diagnostic probe below exercises current source, not the reported lifecycle failure.

The issue reports Squeal **0.1.673**, revision 38, in Squawk task `514d249f` on 2026-11-29. Examined source is **0.1.673**, commit `5f50f50d0d3b5a8f51f6ced85db32f17e3eb147f`. The installed CLI also reports 0.1.673. Initial coordinator load: **0.50**, CPU count **16**. Researcher readings: **0.57**, then **0.87**, CPU count **16**. The load guard did not prohibit reproduction.

## Questions and evidence

| Question | Finding |
| --- | --- |
| Is this the same concern as closed #278? | **Read in source code:** archived row 026-31 shipped outage diagnostics in 0.1.640. `test/cli/remote-outage-retry.test.ts` covers unlisted/unkeyed files; #333 instead reports an already-requested run that retry joins. Treat it as a suspected recurrence/coverage gap, not proof that the old fix never worked. |
| Can retry say pending without checking remote health? | **Read in source code:** `src/cli/retry.ts`, `askLine`, first checks current failures and pending states. Its `askNoResultRun` joined branch returns the exact reported “has a run asked at its inputs already, pending” text, without consulting outage evidence in that branch. This confirms the wording path, not why the request failed to start. |
| Does a sleeping summary necessarily erase a recorded outage? | **Verified by experiment:** `outageOf` keeps the supplied direct unknown reason when the summary names a different target identity. With a matching target and sleeping summary, it returns null. `src/cli/remote-outage-text.ts` deliberately ends a matching outage when the summary says it is healthy. The report shows an old lost host and a later sleeping machine, but lacks the full store evidence needed to identify which branch its named wait took. |
| Is the remote-only input refusal the same fault? | **Read in source code:** `src/core/runner-host/remote/lane-proof.ts`, `unsyncableText`, deliberately refuses an input present only remotely when no sync wrote it. Its existing guidance names `runtimeFiles` or `remote.alwaysLocal`. That protects result provenance. It is a secondary symptom; its causal connection to the later host loss is **not determined**. |
| Should named waits silently fall back locally? | **Read in source code:** `src/core/runner-host/remote/lane.ts` distinguishes `whenLost: local` from `not-run`. **Inferred:** automatically overriding `not-run` would change project policy. The human should choose whether this proposal is diagnostics/request lifecycle repair only, or also a new explicit fallback policy. |

## Commands and isolated probe

Run from the repository root:

```sh
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
squeal --version
gh issue view 278 --repo hearsay-tools/squeal --json title,state,body
rg -n 'has a run asked|pending' src/cli/retry.ts
rg -n 'only on the remote' src
node --disable-warning=ExperimentalWarning docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-333/diagnostic.mjs
```

Here `squeal` names the session's plugin launcher, `~/.codex/plugins/data/squeal-hearsay/bin/squeal`. The version command used that launcher explicitly. Probe: dependency-free Node script, imports stripped TypeScript source into a data URL and invokes only `outageOf`; it neither starts a daemon nor touches a store/remote. This is a throwaway source-level diagnostic probe, not a test-suite pass.

Probe output: with the supplied old-host reason and the summary target `agent37:eu:vm:swt59qc3t4`, all three states (`unreachable`, `sleeping`, `awake`) retained `{remote: agent37, state: unreachable, reason: the host ended, since: 2026-11-29T22:26:56.929Z}`. With a same-target sleeping summary, output was `null`. These synthetic summaries do not establish the exact stored summary in the reported session.

## Recommendation and remaining uncertainty

Propose one human-gated repair investigation under 026: named waits and keyed retry joins should explain a lost runner truthfully and distinguish an outstanding request from runnable queued work, preserving `not-run` policy and unknown results. A regression should cover a keyed named request surviving remote loss/replacement, beyond #278's unlisted-file fixture. Whether an obsolete request remains stuck, the daemon stalls, or diagnostics lose their evidence is not established. Do not promise a recovery ETA unless the provider has one.

Sources: [#333](https://github.com/hearsay-tools/squeal/issues/333), [closed #278](https://github.com/hearsay-tools/squeal/issues/278), `docs/board/archived/026-tiered-and-cloud-execution.md` row 026-31, the source and test paths cited above. Reported incident details are issue-author evidence, not independently verified experiments.
