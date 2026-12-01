# Issue #342: committed rename and a remote-only old path

Recommend a bounded diagnosis of remote file ownership before choosing a repair. The exact refusal is reproducible with an unowned baseline file; an ordinary committed rename with intact sync ownership is not reproduced as broken. Keep the existing holds and refusal policy unchanged.

Examined 2026-12-01: [issue #342](https://github.com/hearsay-tools/squeal/issues/342), reporter version **0.1.693**, source tag `squeal--v0.1.693` at `86990383164192fda0af87f9aa1f5b66a26bff56`; probe source **0.1.700**, checkout `effbc1ac798da089963f57ff05e0be2a3659bb03`. Node **v26.13.0**, 16 online CPUs. One-minute load was **6.60** on arrival and **5.65** immediately before the first probe, below the 16-CPU bound. Only a tiny local source-level experiment ran; no live provider, SSH, daemon, broad test suite or installation was started by this research.

| Question | Answer and evidence |
| --- | --- |
| Can the reported refusal be reproduced cheaply? | **Verified by experiment, 0.1.700:** yes, after deliberately supplying a Git baseline checkout whose old file is absent from `files.json`. The real sender, tree host and classifier produce the exact wording. This reproduces the ownership-gap state, not the live incident's path into it. |
| Does committing `git mv` alone reproduce it? | **Verified by experiment, 0.1.700:** no in the two controls. A baseline file registered by the tree host is deleted; metadata-only bootstrap leaves no old file. The original incident is not reproduced end to end. |
| Is current Git metadata sufficient to repair the ownership-gap state? | **Verified by experiment, 0.1.700:** no. Remote HEAD equals the new local HEAD, the index lacks the old path, and an explicit deletion message still leaves the unowned file. |
| Does #303's repair settle this symptom? | **Read in source code, 0.1.693 and 0.1.700:** #303/026-39 refreshes Git metadata and staged entries. Working-file deletion is separately gated by sync ownership. Similar symptom, but the reproduced boundary is not repaired by index freshness alone. |
| Why would files remain unknown instead of running locally? | **Read in source code, 0.1.700; read in repository specification:** the lane classifies a missing-local, unsynced-remote input as unsyncable; 021 D13 and 026 D8 preserve `whenLost: "not-run"`. The 026 status log explicitly preserves refusal on an explicit run/wait. The probe does not run the scheduler or prove the reported file count. |

## Experiment and result

The [throwaway probe](probes/issue-342/probe.mjs) creates a one-file Git repository and three tiny remote directories. It commits a real `git mv` from `src/delegation/input.ts` to `src/core/agent-input-queue.ts`. Each remote then fetches the new commit and updates HEAD/index without touching working files, matching the relevant metadata-only effect of `syncGit`. It calls real `treeEntries`, `createTreeHost.tree`, `writesFor`, `TreeHost.write`, `TreeHost.differing`, `TreeHost.unsynced` and `classify`. It explicitly sends removal of the old path, so omission of that path from a delta is not required for this failure.

| Remote starting state | Old file after sync and explicit removal | Classifier |
| --- | --- | --- |
| Baseline checkout; no sync ownership record | Still present | `unsyncable`, `remoteOnly` |
| Baseline checkout registered through the tree host | Removed | No differing input |
| Metadata-only clone and `git read-tree --reset HEAD` | Absent | No differing input |

**Verified by experiment, 0.1.700:** all three assertions pass, command exit 0. [Recorded output](probes/issue-342/output.json) includes the exact refusal:

```text
input src/delegation/input.ts exists only on the remote, where no sync wrote it, so a resend cannot remove it; declare it in runtimeFiles when it is runtime state, or list its test files in remote.alwaysLocal
```

Commands run from the checkout root:

```sh
gh issue view 342 --repo hearsay-tools/squeal --json title,body,url,comments
git rev-parse HEAD
git rev-parse squeal--v0.1.693
node --version
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
node --import tsx docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-342/probe.mjs
git diff --stat squeal--v0.1.693 HEAD -- src/core/runner-host/remote/tree.ts src/core/runner-host/remote/tree-host.ts src/core/runner-host/remote/tree-git.ts src/core/runner-host/remote/tree-owner.ts src/core/runner-host/remote/lane-proof.ts src/core/runner-host/remote/providers/agent37/bootstrap.ts src/core/runner-host/remote/providers/agent37/git-index.ts
```

The first probe ran at `research/probes/issue-342/probe.mjs` at the repository root; the artifacts were moved under this spec, imports adjusted, and the final command above reran successfully. The final rerun took about 0.32 s as reported by the command tool. `squeal checks` reported the default edit-triggered test check with zero listed files and no coverage of typecheck/build/e2e. The Squeal skill was read first. This standalone research probe is not a test-suite verdict. No affected product tests were requested because no product code changed.

## Source boundary

**Read in source code, 0.1.693 and 0.1.700:** the final `git diff --stat` above is empty for all seven files. Their relevant ownership/bootstrap logic is unchanged between the reporter's tag and the examined checkout; the 0.1.693 runtime itself was not executed.

- [`tree-host.ts`](../../../../src/core/runner-host/remote/tree-host.ts), `createTreeHost`, `remove`, `tree`, `unsynced`: removal returns immediately if `files[path]` is undefined. Full-tree sync removes absent entries only from the held record. `unsynced` consults the in-memory and saved `files.json` records, not Git history. Consequently a path can be tracked in the baseline but still count as unowned.
- [`lane-proof.ts`](../../../../src/core/runner-host/remote/lane-proof.ts), `classify` and `remoteOnlyReason`: a null local blob plus membership in `unsynced` becomes the exact immediate refusal. [`lane.ts`](../../../../src/core/runner-host/remote/lane.ts), `splitBy`, supplies those inputs from the host proof. [`host.ts`](../../../../src/core/runner-host/host.ts) obtains `unsynced` from the tree host.
- [`providers/agent37/bootstrap.ts`](../../../../src/core/runner-host/remote/providers/agent37/bootstrap.ts), `SYNC_SCRIPT`: refresh uses `git read-tree --reset HEAD`, deliberately never a checkout of working files. [`tree-git.ts`](../../../../src/core/runner-host/remote/tree-git.ts) materializes requested Git blobs through the tree host's writer, which records ownership. Thus a normal current bootstrap does not itself explain an unowned baseline file.
- [`tree-owner.ts`](../../../../src/core/runner-host/remote/tree-owner.ts), `handOver`: a switch from a recorded different owner sweeps leftovers; a new tree with no owner or the same owner does not. The synthetic unowned case uses no previous owner. A real different-owner handover may prevent this state.

## Recommendation and limits

**Inferred from the experiment and source, 0.1.700:** keep #342 open as a distinct ownership diagnosis rather than treating #303's index repair as conclusive. The key tradeoff is removing provably stale repository files without treating arbitrary remote runtime files as repository-owned. The evidence supports investigating that distinction, not a blanket deletion rule or local fallback policy change.

Not determined: how the live remote obtained the old path without ownership; whether its `files.json` was missing, overwritten, or changed during concurrent host activity; whether another process recreated the old path after deletion; and which closure or observation kept the old path relevant. No reporter machine, remote record, live logs, scheduler population, restart recovery, or complete Agent37 lifecycle was inspected. The reported roughly 1,100 unknown files and later CI pass remain reporter evidence, not reproduced measurements. Follow-up should capture those records and ordering before selecting a repair.

Repository decisions consulted: [026 spec](../spec.md) D7.3/D8/D10/D12 and [status](../status.md), especially 2026-11-27 rows 026-38/39/40; [021 spec](../../021-remote-store-and-execution/spec.md) D10–D13 and [status](../../021-remote-store-and-execution/status.md). The former distinguishes Git metadata from tree-host working files; the latter requires proven inputs and honest unknown results. No spec, status, board, skill or product change is proposed as approved by this research.
