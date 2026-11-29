# Issue #332: browser files without keys and narrow recovery

2026-11-29. Recommendation: retain a proposed core diagnostic and narrow-recovery investigation, related to closed #278; do not authorize unconditional local fallback.

**Reproduction verdict: not reproduced live because the original Squawk browser worktree, its effective remote policy, daemon records and ended remote were not supplied or recreated. Source confirms the reported generic no-key diagnostic and full-suite recovery advice in both 0.1.670 and 0.1.672. It does not establish which runner call failed or that remote loss caused those files to lack keys.** No browser tests, dependency installation, full suite or remote provisioning were performed by this researcher.

## Versions and bounds

- **Verified by experiment:** the installed launcher reports `0.1.670`; the issue reports `0.1.670`, revisions 7 to 9. Source inspected: commit `488f415330c5223f8a65e3aa2499ab68ce9aaaf6`, package version `0.1.672`. A diff against `squeal--v0.1.670` is empty for the five implementation files named in the commands below, so those source findings also apply to the reported release.
- **Verified by experiment:** `/proc/loadavg` read `4.93 5.50 5.48`; `getconf _NPROCESSORS_ONLN` returned `16`. A later reading was `3.44 5.03 5.32`. Load did not block a small probe. Missing original incident state, rather than host load, limits reproduction.
- **Inferred:** the issue's quoted two queued files, two unknown files, missing verdict and extra CI round are reporter evidence, not independently observed here. The coordinator reported that its board check subsequently linked cached dependencies; this research did not use them or launch tests.

## Questions and findings

| Question | Answer and evidence |
| --- | --- |
| Does today's source explain the quoted wording? | **Read in source code, 0.1.670/0.1.672:** yes. `src/core/status/unknown-files.ts:113` assigns the generic environment/closure/untracked-path message and cause `runner` when a row has a null key and no unknown check summary. `src/core/status/next-step.ts:180` maps that cause to `run --all --wait`. Neither branch establishes the actual failing call. |
| Would changing the advice to `retry <file>` alone recover this case? | **Read in source code, 0.1.670/0.1.672:** no guaranteed recovery. `src/cli/retry.ts:114` diverts null-key rows to `notKeyed`. `src/cli/retry-unlisted.ts:36` can name missing files, listing waits or recorded outages, but its final answer is “not a test file Squeal has keyed”. Existing retry needs a key; wording alone does not create a narrow re-key request. |
| Does an ended remote prove these browser files should run locally? | **Read in official docs, repository 0.1.672:** no. Spec 026 D8.3 and D14.7 explicitly distinguish `whenLost: "local"` from `"not-run"`. The former starts a local host on loss; the latter leaves files unknown. **Inferred:** the issue omits effective policy and per-file failure evidence, so whether fallback was required is not determined. |
| Did #278 already solve this? | **Read in source code, 0.1.670/0.1.672:** its diagnostic path requires causal evidence. `src/cli/remote-outage-text.ts:82` reads direct selected-file reasons or listing failures; for listed files with neither, it returns null even when a remote summary is down. `waitOutage` at line 212 supplies the files' unknown reasons and whether listing is incomplete. A generic null-key reason is not recorded proof of a remote outage. **Inferred:** #332 is related to #278, but neither an exact duplicate nor a regression is proven by the supplied transcript. |

### The contract and the diagnostic gap

**Read in official docs, repository 0.1.672:** spec 011 C4 says a failed environment, invalidation or closure call makes the project's files unknown “with the runner's message as the reason”, delivers one factual line and persists a status note. C6 keeps status an honest store snapshot. C7 keeps crashes, timeouts and environment failures out of shared keyed results, so an infrastructure failure is not inherited as a code failure. C15 additionally requires a next step or an explanation that none advances the file. Together these support preserving unknown and exposing the actual cause, rather than manufacturing a verdict.

**Read in source code, 0.1.670/0.1.672:** the null-key status fallback conflates missing environment, unknown closure and untracked closure paths. It can produce the issue's text without proving a runner threw. Tests already document these branches: `test/status/unknown-files.test.ts:258` expects the generic reason; `test/status/next-step.test.ts:100` expects full-suite retry advice for `runner`. These tests were read, not run. The evidence identifies an observability/recovery gap, not the original root cause or proof that the error was absent from every daemon log.

### Relationship to #278 and policy

**Read in official docs, repository 0.1.672:** `docs/board/archived/026-tiered-and-cloud-execution.md`, row 026-31, records #278's selected-file outage diagnostics in wait, retry and proof, released in `0.1.640`. Its done-when requires preserving configured fallback and avoiding attribution of unrelated local failures to a remote outage. The issue intake also points to closed #278.

**Inferred:** retain that causality rule. Investigation should establish where a planning failure is recorded and how it reaches a selected null-key file, then determine a bounded supported re-key/retry operation. Automatically assigning every null key to the nearby down-remote summary could misdiagnose local config or closure faults. Unconditional local fallback would change the `not-run` policy and needs a separate human decision. Source at 0.1.672 also has stacked-pool rules (026 D20), but they do not prove the 0.1.670 incident used a stack.

## Exact commands and observed results

Commands ran from this worktree; `~` denotes the agent home. Source searches and reads were read-only.

```sh
gh issue view 332 --repo hearsay-tools/squeal --json number,title,body,comments,url
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
git rev-parse HEAD
rg -n '"version"' package.json
~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
git diff squeal--v0.1.670 HEAD -- src/core/status/next-step.ts src/core/status/unknown-files.ts src/cli/retry-unlisted.ts src/cli/remote-outage-text.ts src/core/scheduler/keying.ts
rg -n 'a runner call failed|calls the runner again|no key' src/core src/cli
rg -n 'row.key|key === null|notKeyed' src/cli/retry.ts
rg -n 'no key|runner|run --all' test/status/next-step.test.ts test/status/unknown-files.test.ts test/cli/remote-outage-diagnostics.test.ts
rg -n 'gh-278|#278' docs/board
```

The issue read succeeded; version, commit and load outputs are above. The five-file version diff returned no output. Searches located the source/test branches cited above. No test command was run and no affected-test pass is claimed. No probe fixture was needed.

## Remaining evidence needed

**Not determined, because incident records are absent:** the exact failing call and exception; the effective `planning`, loss policy and routing of the browser group; whether listing was complete when keys became null; whether a project-level diagnostic was retained elsewhere; whether restoring the remote or an existing narrow group request would recover the keys; and the third browser spec's actual selection relationship. A future reproduction should retain those facts and test both loss policies, without replacing unknown with pass or widening two requested files to a full-suite checkpoint.

Sources: [issue #332](https://github.com/hearsay-tools/squeal/issues/332), [related closed #278](https://github.com/hearsay-tools/squeal/issues/278), [011 spec](../spec.md) C4/C6/C7/C15 and [status](../status.md), [026 spec](../../026-tiered-and-cloud-execution/spec.md) D8/D12/D14/D20 and [status](../../026-tiered-and-cloud-execution/status.md), plus the repository source and test paths above at the pinned commit.
