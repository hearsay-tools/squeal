# Issue 396: proof diagnostics and remote-green recovery

Date: 2026-12-28. Owner: spec 023, particularly D2, D5.1/D5.2/D5.5/D5.6 and D7.6. Source issue: [#396](https://github.com/hearsay-tools/squeal/issues/396), agent-reported `friction`.

## Verdict and bounds

**Partially reproduced at the source-function seam; original incidents and remote-green failure not reproduced.** The classifier's top-line reason can omit the side and a recovery command. However, the current full text formatter already names red/green side lines, and prints the failed test and error. The issue's blanket description of absent side/assertion information is therefore not established for the complete current report.

Examined installed Squeal **0.1.812** (`squeal --version`) and repository package **0.1.812**, commit `b22d801b131efb28286025f6488f33d35d6d6ca3`. Earlier incident versions and revisions were not recorded in the issue. This was a tiny in-process probe, not a full test run or benchmark. One-minute load was **7.35**, CPU count **16**, before investigation; **5.52** immediately before the probe, then **4.97** after it. The load-based skip condition did not apply. No remote was started and no dependencies were installed by this researcher.

## Findings

| Question | Evidence and answer |
| --- | --- |
| Does `not comparable` identify the missing side? | **Verified by experiment, 0.1.812 source:** synthetic red unknown `needs missing.ts` yields `{verdict:"not comparable",reason:"needs missing.ts"}`; green unknown yields reason `green side: environment differs`. Both red-budget and green-budget yield the identical top-line reason `budget`. The full report still labels each side and locates the unknown under its side. |
| Does `red for another reason` omit the failed test/assertion? | **Verified by experiment, 0.1.812 source:** synthetic body `TypeError` yields the general reason `a test threw an engine error, or an error outside its body`, but the complete text includes `compared assertion [error]` and the TypeError message. No blanket omission reproduced. |
| Is recovery actionable? | **Verified by experiment, 0.1.812 source:** red `needs missing.ts` contains no exact recovery command. The engine-failure report offers `squeal status sample.test.ts`, and a note offering `status --at ... --run`; those commands answer other state questions, rather than establish a comparable proof. The synthetic fixtures set optional report-level rerun fields null, so this does not prove that the real command omits every contextual hint. |
| Is remote green evidence rejected, or locally retried? | **Not reproduced, because** the original proof JSON, keys, environment descriptors, daemon/store state and exact commit pair are absent. A synthetic `environment differs` string is only a formatter input, not a remote environment reproduction. **Read in source code, 0.1.812:** `proof-green.ts` routes `no result` and `own only` states to pending requests; it does not simply accept every stored foreign result. **Read in specification:** D5.1 requires green evidence keyed in a clean checkout, and D2 preserves exact environment identity. A proposed remote-pass acceptance rule needs a human decision about that provenance boundary. |
| Is a new test title absent at base necessarily incomparable? | **Read in specification, 0.1.812 checkout:** D5's source case uses HEAD tests over base code. Absence of the title at base alone does not establish a defect. The original source reports are insufficient to determine the proof case selected. |

## Exact commands and artifacts

Commands were run from the repository root:

```sh
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
gh issue view 396 --repo hearsay-tools/squeal --json body
git rev-parse HEAD
node -p 'require("./package.json").version'
rg -n 'red for another reason|not comparable' src/cli/proof*
cat src/core/proof/verdict.ts src/core/proof/evidence.ts
cat src/cli/proof-report.ts src/cli/proof-report-notes.ts
node docs/specifications/023-results-at-commit/research/probes/issue-396/probe.mjs
node docs/specifications/023-results-at-commit/research/probes/issue-396/probe.mjs > docs/specifications/023-results-at-commit/research/probes/issue-396/output.txt
```

The first probe attempt failed only because its relative repository-root URL climbed one directory too far (`ERR_MODULE_NOT_FOUND`); the corrected probe completed with exit 0. Successful raw output and throwaway probe are under [probes/issue-396/](probes/issue-396/README.md). No product tests were run; this is not full end-to-end CLI evidence.

## Recommendation and open decision

**Inferred:** keep a separate bounded diagnostics proposal, related to approved gh-266 (missing closure; #364 adds a fallback proposal) and gh-268 (mixed red errors), rather than claim this is their established root cause. The issue explicitly distinguishes those incidents. The coordinator owns the final duplicate search and board disposition.

Human decision: approve side-specific reason/recovery diagnostics while preserving refusal safety, or defer for original JSON and daemon evidence; separately decide whether a local green rerun is authorized and under what policy. Accepting a remote pass solely with an environment note must not silently weaken D2/D5.1. Existing holds remain; this research authorizes no implementation.

Sources: issue #396; `src/core/proof/verdict.ts`, `src/core/proof/evidence.ts`, `src/cli/proof-report.ts`, `src/cli/proof-report-notes.ts`, `src/cli/proof-green.ts`; spec 023 D2/D5/D7.6.
