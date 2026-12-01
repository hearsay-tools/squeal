# Issue #344: missing node:test inventory after commit setup

Date: 2026-12-01. Recommendation: investigate project-level listing evidence under Spec 023 D7.2 before treating this as a recurrence of #329's dormant-start cause. **The original incident is not reproduced end to end**, because this bounded probe did not open the original Squawk checkout, run a commit daemon, lease a remote or contend on its database. One dependency-free source-seam probe reproduced two ways the current reader can still answer `no runner lists it` without establishing successful discovery of the named project.

## Questions and verdict

| Question | Answer and evidence |
| --- | --- |
| Can unavailable inventory still read as unlisted? | **Verified by experiment**, source 0.1.704: an injected incomplete listing with no recognized blocker wakes once, then the real gatherer and decision function return `no runner lists it`. A whole-worktree header marked complete skips the wake and the lock/outage checks even when the named project's row is absent. |
| Does #329's lock/remote diagnostic still work? | **Verified by experiment**, 0.1.704: with an incomplete listing, injected `openFailed: "database is locked"` produces the lock and retry. An injected recognized refused-remote outage produces `listing incomplete` and the retry. Remote recognition and its text formatter were boundary fakes, not tested here. |
| Is there a node:test-specific path to empty inventory? | **Verified by experiment**, 0.1.704: injecting a failure into `openProject` makes the real node:test adapter record a graph-open problem note and resolve `testFiles()` to `[]`. No exception escapes adapter creation. This does not establish that the incident's graph failed. |
| What caused the original failure, and would restart help? | **Not determined, because** the incident provides no commit-daemon listing header, per-project listing outcome, notes or restart result. The working-tree remote being down is not evidence that the commit daemon's remote caused its missing node:test row. |

## Findings

1. **Read in official docs**, issue [#344](https://github.com/hearsay-tools/squeal/issues/344), reported version 0.1.703. The reporter says the working-tree daemon had validated `.github/scripts/vitest-file-duration.test.cjs` immediately before proof. Proof at the committed HEAD returned bare `no runner lists it`, then `could not open its runners: database is locked` with a retry, then bare `no runner lists it` again. Both bare and `root:test:unit:`-qualified names failed; the last call took 2.5 seconds of 590 and ran zero files. These are reported observations, not independently verified session logs.

2. **Read in source code**, 0.1.704 at `2b34b763bc3607d6cc3cc9f0c36aa033169a445a`. `src/core/daemon/at-asks.ts:75` defines completion as `testFilesListed === true && runnerPartPending !== true`. `src/core/state/header.ts:123` derives pending from the refined revision and listing from `part.listed` or a completed full checkpoint; `src/core/state/header-part.ts:91` defines `listed` as `keys.length > 0`. These are whole-worktree facts, not a successful-discovery record for each configured project. `src/cli/proof-green-steps.ts:98` reads the named inventory, wakes only if it is incomplete and a named key is missing, then reads once again after that wake. It does not keep polling a missing row until the timeout.

3. **Verified by experiment**, same revision, [probe](probes/issue-344/probe.mjs). With an injected incomplete header, no named row and no recognized blocker, `wokenListing` wakes once. `daemonOpenFacts` → `unlistedOf` → `decide` → `proofWords` still returns `no runner lists it at 123456789`. `unlistedOf` has no generic incomplete-listing reason: after checking an opening failure, dormant remote and recognized outage, it returns `undefined`. This is a deterministic diagnostic gap under injected facts, not an actual daemon race.

4. **Verified by experiment**, same revision. With an injected complete header and a sibling project's row, a missing `root:test:unit` row triggers no wake. Even supplied lock and remote facts are not consulted by `unlistedOf`, whose first branch returns when `listingDone` is true. **Read in source code:** proof's additional `blockedOutage` lookup calls `listingOutage`; with a complete header and nonempty global keys, that returns null too (`src/cli/remote-outage-text.ts:188`). Thus that fallback does not rescue this combination. The probe exercises the gatherer and words, not the complete `withGreenDaemon` call.

5. **Verified by experiment**, same revision. `src/runners/node-test/adapter.ts` catches the injected `openProject` error, records `its module graph cannot be built: injected graph-open failure; the project is skipped until that changes`, and returns an adapter whose `testFiles()` resolves to `[]`. **Inferred:** a skipped node:test project alongside successfully listed sibling projects deserves investigation as a way to reach finding 4. The probe injects the header separately; it does not prove that the real scheduler publishes that combination or that the reporter's graph failed. The same adapter handles a missing project directory, but that branch was only read.

6. **Read in source code**, same revision. `CommitStart.#openRunners` retains an escaping opening error as `openFailed`, clears it after a later successful opening call, and leaves setup ready (`src/core/daemon/commit-start.ts:227`). `openFailedOf` also returns no error detail if its snapshot read rejects or the deadline has passed (`src/cli/proof-green-steps.ts:221`). These are further places to capture evidence; neither proves why the reported lock vanished. Prefixing the path does not itself explain a database lock.

## One bounded probe: commands and results

Environment and source reads:

```sh
gh issue view 344 --repo hearsay-tools/squeal --json title,body,url,createdAt
git rev-parse HEAD
node --version
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
```

Source/package and installed CLI: **0.1.704**; incident: **0.1.703**. Node: `v26.13.0`. CPUs: `16`. Initial load: `0.45 0.70 0.96`. `squeal checks` exited 0, listed default tests after edits and zero currently listed files, with typecheck, build and excluded e2e uncovered. That is not a test pass. No install or product test run was requested by this researcher.

The comparison command below exited 0 with no diff, so the examined mechanisms also exist at the reported version:

```sh
git diff squeal--v0.1.703 HEAD -- src/cli/proof-green.ts src/cli/proof-green-steps.ts src/core/commit-side/daemon-store.ts src/core/commit-side/daemon-proof.ts src/core/commit-side/side.ts src/cli/proof-side-words.ts src/core/daemon/at-asks.ts src/core/daemon/commit-start.ts src/runners/node-test/adapter.ts
```

The sole probe execution:

```sh
cat /proc/loadavg
node --disable-warning=ExperimentalWarning docs/specifications/023-results-at-commit/research/probes/issue-344/probe.mjs
```

Load immediately before it: `0.83 0.79 0.97`, below 16 CPUs. Exit **0**, all assertions held:

| Injected case | Wakes | Decision / output |
| --- | ---: | --- |
| Incomplete, no recognized blocker | 1 | `no runner lists it at 123456789` |
| Incomplete, opening lock | 1 | `listing incomplete`; `could not open its runners: database is locked; run the same squeal proof again to wake it` |
| Incomplete, recognized refused remote | 1 | `listing incomplete`; refused remote plus retry; outage recognition and formatting injected |
| Complete global header, missing node project, lock and remote supplied | 0 | `no runner lists it at 123456789`; zero outage-reader calls |

The separate adapter assertion in that same process returned zero files and one graph-open failure note. No tests, remote, daemon, database or timing benchmark ran. No heavy or isolated work was needed, so no boat.dev sandbox was started. No claim is made about affected tests or full-suite validation.

## Recommendation and next evidence

**Inferred:** keep #344 distinct from closed #329 until a project-level cause is captured. #329's archived row 023-94 fixed the absence of an explicit commit-start wake and added recognized blocker diagnostics; the probe's lock and remote controls show those diagnostics still work under their prerequisites. D5.1 and D7.6 still require a clean committed green side, so a working-tree pass cannot substitute for it.

Capture, in the same commit daemon at its first rejection: setup and `openFailed`, whole-worktree header and refined revision, named and sibling key rows, node:test project-open notes, remote summary/notes, and whether every project's listing completed. That distinguishes a skipped project from incomplete listing without a recognized blocker, a store-read failure, a real remote outage, or a legitimate exclusion. The deciding tradeoff is preserving unknown inventory versus declaring a file excluded; D7.2 already reserves `no runner lists it` for completed discovery. No product design or spec amendment is proposed by this research.

Sources: [Spec 023 D5 and D7](../spec.md), [status amendment log](../status.md), [#329 research and correction](issue-329.md), [archived row 023-94](../../../board/archived/023-results-at-commit.md), [#344](https://github.com/hearsay-tools/squeal/issues/344), and the source paths/version above.
