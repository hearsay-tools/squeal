# Issue 394: remote-loss recovery and complete unknown-file selection

2026-12-28. Recommendation: retain a bounded human decision on recovery diagnosis and complete machine-readable unknown-file selection. **Partial reproduction:** a controlled source-seam probe reproduces the 20-file cap in the snapshot and JSON serialization. **The reported live SSH-loss/recovery incident is not reproduced**, because its original worktree, effective remote configuration, revision, store and daemon/provider trace are unavailable; recreating four large remote sessions is outside this bounded triage. No product behavior or existing hold is changed.

## Versions, host and bounds

- **Verified by experiment:** source commit `a622d89ff9449049c3c127c6d9726a6da80e7863`, package version `0.1.812`; installed Squeal launcher `0.1.812`; Node `v26.13.0`. Issue #394 reports `0.1.812` for its fourth run, with earlier versions and revision unrecorded. This report evaluates the TypeScript stable implementation, not Rust beta equivalence.
- **Verified by experiment:** first researcher `/proc/loadavg` was `10.57 5.88 5.97`; CPU count was `16`. Before the probe the one-minute reading was `9.31`, and immediately after it was `9.01`. The coordinator's intake was `5.64/16`. Load did not require skipping the cheap probe. It runs in less than a second without dependencies, database, daemon, test runner, remote provisioning or network disruption.
- **Read in issue #394:** four agent-reported `friction` incidents total an estimated 105 minutes. SSH exit 255 under `whenLost: not-run`, about 515 queued files and 1,941 unkeyed files, and restart/retry recovery are reporter evidence, not independently observed here.

## Questions and findings

| Question | Finding |
| --- | --- |
| Does status lose unknown-file identities? | **Verified by experiment, source 0.1.812:** `unknownTestFilesOf` with 20, 21, 515 and 1,941 synthetic null-key rows returns totals of the same size, but lists only 20 rows in each case. The actual `statusSnapshotJson` serializer preserves that shortened list. Reason lookup and state dependencies are mocked; enumeration and serialization are extracted unchanged from source. This independently reproduces the list-cap component, not a live CLI incident. |
| Does `--full` restore those missing names? | **Read in source code, 0.1.812:** `src/core/status/unknown-files.ts:31` sets `UNKNOWN_FILES_LISTED = 20`; `:56` slices before constructing the snapshot. `unknownFilesLines` renders that stored sample and an omitted count. `src/core/status/status-detail.ts` calls it without a full-list override. A formatter cannot restore rows absent from its snapshot. Full text output was not exercised end to end. |
| Is recovery wholly absent? | **Read in source code, 0.1.812:** no. `src/core/scheduler/outage-recovery.ts` retries planning for files blocked by a matching structured not-run reason, requeues matching unknowns and considers predecessor daemon outages. Its comments identify 026-58 and released 026-108. Whether the reported files retained the matching attribution, and whether a recovery callback fired, is not determined without the incident trace. |
| Does the generic no-key line establish a remote outage? | **Read in source code, 0.1.812:** no. `unknown-files.ts:141` also emits it for unknown environment/closure or an untracked closure path. A nearby awake machine summary does not prove that the correct planning calls completed. **Inferred:** automatic recovery diagnosis should first distinguish failed planning, lost execution, incomplete listing and unrelated local key failures. |
| Can existing retry select all unknown files or re-key any null-key row? | **Read in source code, 0.1.812:** `src/cli/retry.ts:45` accepts explicit test paths and an optional load/environment reason, with unknown options rejected by its parser. At `:117`, a missing/null key is diverted to `notKeyed` in `retry-unlisted.ts`, rather than the ordinary keyed retry request. A complete list alone does not establish a supported re-key operation for every entry. |

## Controlled probe

The throwaway [probe](probes/issue-394/status-cap.mjs) extracts `unknownTestFilesOf` and `statusSnapshotJson`, strips TypeScript types using Node's built-in facility, and supplies synthetic null-key rows in memory. It stubs reason lookup, state tally helpers and file identity only. It tests the actual cap and serialization logic without recreating scheduling, remote transport or CLI presentation.

```text
input rows  snapshot total  snapshot listed  JSON listed
20          20              20               20
21          21              20               20
515         515             20               20
1941        1941            20               20
```

**Verified by experiment:** command exited 0. No suite was run and no test-suite pass is claimed. `squeal checks` reported zero discovered test files in this checkout at the time it was queried, with the remote dormant and dependencies absent; the probe does not need those dependencies.

## Exact commands

Run from the repository root; the source reads below supplied the findings above.

```sh
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
git rev-parse HEAD
head -15 package.json
node --version
$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal --version
$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal checks
sed -n '1,115p' src/core/status/unknown-files.ts
sed -n '110,170p' src/core/status/unknown-files.ts
sed -n '185,230p' src/core/status/unknown-files.ts
cat src/cli/status-json.ts
head -65 src/core/status/status-detail.ts
cat src/core/scheduler/outage-recovery.ts
cat src/cli/retry-unlisted.ts
sed -n '135,157p' src/cli/retry.ts
rg -n 'key === null|notKeyed' src/cli/retry.ts
node --disable-warning=ExperimentalWarning docs/specifications/011-core/research/probes/issue-394/status-cap.mjs
cat /proc/loadavg
```

## Ownership, overlap and decision limits

**Read in repository specifications:** owner 011 C4 (current/unknown/pending and planning failures), C6 (status), C13 (errors), C15 (named demand and supported next steps); shared 026 D8.3, D12, D14 and D20.6 govern remote loss/reconnect and bound-pool behavior. `whenLost: not-run` must continue to prevent unintended local fallback. Nothing unrun becomes PASS.

**Read in existing research and coordinator intake:** approved gh-332 already covers actual failed-call diagnostics and selected-file re-keying, not unconditional fallback. Released 026-108 addresses ended-host reacquisition (issues #343/#341/#351/#352); this report does not prove a regression of that fix. Open triaged #139 overlaps unblocked queued-file stalls. The complete JSON list/all-unknown selector is a distinct additional request; overlap does not establish one common root cause.

**Inferred recommendation:** the human should decide whether to attach the new recovery evidence to existing diagnosis and approve a separate bounded complete-list/unknown-selector extension, or defer recovery changes until the effective configuration and structured per-file outage records are captured. Preserve every existing hold, retry bound, current-revision/key provenance and configured loss policy. No implementation is authorized by this triage report.

Sources: [#394](https://github.com/hearsay-tools/squeal/issues/394), [011 spec](../spec.md) C4/C6/C13/C15 and its amendment log, [026 spec](../../026-tiered-and-cloud-execution/spec.md) D8/D12/D14/D20, [#332 findings](issue-332.md), [#343 findings](../../026-tiered-and-cloud-execution/research/issue-343.md), and implementation paths pinned above.
