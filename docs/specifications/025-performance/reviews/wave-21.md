# Wave 21 review: 025-66

## Verification

Independent review of `cand/025-66`, exactly
`f6efd074c9276e9ea157931ef9ac9223f35b7b67..151b811375a4f6efa87e10d8a8970af2096c7a29`.
Every shell invocation used `export GIT_NO_REPLACE_OBJECTS=1`.

| Reviewer command | Actual result |
| --- | --- |
| `git rev-parse HEAD` | `151b811375a4f6efa87e10d8a8970af2096c7a29`, matches the brief |
| `git rev-parse HEAD^{tree}` | `4fd2018e256a451070adfde9260aef664b5cbf8d` |
| `git status --short` before and after probes | Empty; candidate clean |
| `git diff --check f6efd074c9276e9ea157931ef9ac9223f35b7b67..151b811375a4f6efa87e10d8a8970af2096c7a29` | Exit 0, no output |
| `squeal checks` using the session's absolute launcher | No listed test files; dependencies absent; no local test results |
| `squeal status --wait 60000 bench/ci-import.mjs bench/run-cell.mjs bench/summarize.mjs test/bench/ci-import.test.ts` | Exit 3: deadline after 60 s, revision 0, list partial, no verdict; local affected checks **unverified** |
| `node --input-type=module` with a disposable injected-command probe | Exit 0: three diagnostic boundary cases passed, described below; candidate remained clean |
| `git diff --numstat 3c38d7b7772f5d653363791f9c2c6f7420465165 151b811375a4f6efa87e10d8a8970af2096c7a29 -- bench test/bench` | Empty; worker-tested benchmark code and tests unchanged |
| `gh run list --commit 151b811375a4f6efa87e10d8a8970af2096c7a29 --json databaseId,status,conclusion,workflowName --limit 10` | Private material succeeded; CI and Rust parity in progress at review |

The probe imported `ciImport`, used synthetic package metadata and stubbed commands/wait, and forced export exit 1. Its three inputs were a sparse part of 16 MiB + 1 byte, an empty parts directory, and JSON `null`. Assertions checked `part too large`, `no part`, and `part unavailable`, respectively; original export exit 1; record/export tails of 400/600 characters; and skipped import. Output:

```text
PASS: oversize, empty and wrong-shape parts preserve original export failure; output tails bounded; import skipped (3 cases).
```

No install, lint, typecheck, build, Vitest suite or benchmark was run locally, following the explicit review brief. The dependency-free probe started no test runner or daemon and removed its temporary files.

### Supplied isolated evidence

Coordinator `ef199983` reports boat job `gate025`, sandbox `bx_uxcvuskt`, fetched the exact candidate from a git bundle, confirmed the tree above, and used Node 26.13.0 / pnpm 12.15.0:

| Command | Reported result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Pass |
| `pnpm run lint` | Pass |
| `pnpm run typecheck` | Pass |
| `pnpm run build` | Pass |
| `git diff --exit-code --stat` and `git status --short` afterward | No drift, clean |
| `pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts test/bench` | 62/62 passed |

These are coordinator-reported exact-candidate results, not reviewer reruns. Coordinator also reports board/version/private checks passed and three affected checks current in its worktree. This review's own affected results remain unknown.

Worker `b47cd8c5` reports `pnpm exec vitest run test/bench/*.test.ts`: 43/43 on each of Node 22.19.0 and 26.13.0 at `3c38d7b7772f5d653363791f9c2c6f7420465165`, plus 25 historical cells reproduced unchanged. The empty diff above confirms relevant source identity. These earlier-commit runs are supporting evidence; exact-candidate Node 22.19 execution and the historical comparison are **unverified independently**.

Exact-candidate remote checks:

- [CI 49175467640](https://github.com/hearsay-tools/squeal/actions/runs/49175467640): pending. Full-suite pass is not claimed.
- [Private material 49175467608](https://github.com/hearsay-tools/squeal/actions/runs/49175467608): success.
- [Rust parity 49175467675](https://github.com/hearsay-tools/squeal/actions/runs/49175467675): pending.

Paired proof remains coordinator-owned and pending: job `ff025`, sandbox `bx_ezk5e24r`, harness `adfffa9365` (reported identical benchmark sources), `bench/boat-run.sh --ref v0.1.810 --ref v0.1.811 --cells ff-ci --repeat 3`, testing `c7ea17bd2f` against `97829ceaff`. Coordinator reports the first four completed cells each exported 500 files / 3,500 results, re-keyed 500/500 files and imported 2,450 new results, with 1,050 already held at their keys. This is not a claim that 3,500 results are newly imported or current after subsequent session edits. The same 2,450 + 1,050 split is visible in the retained `2026-12-05-0.1.753-vs-0.1.754-default-AMD-EPYC/cells/ff-ci@0.1.754-r3/cell.json`. Final paired correctness, timing and scorecard remain **unverified** here.

## Verdict

**PASS** on `151b811375a4f6efa87e10d8a8970af2096c7a29`.
Blocking findings: **0**. Should-fix findings: **0**. Nits: **0**.
Unavailable or pending validation is recorded above and is not a finding against the wave.

## What fits

- **Scope and honesty:** the executable diff is confined to benchmark setup, summarization and tests. No product, certification, plugin, dependency or published benchmark result changes. Coordinator board edits explicitly identify paired verification as in progress. Read the AGENTS prerequisites, 025 spec/status and D8, [wave brief](../tasks/wave-21.md), 018 D9/D30-D33 and the [paired reproduction](../../018-ci-and-shared-results/research/bench-ff-ci-export.md).
- **Certification timing:** `bench/run-cell.mjs:500-530` finishes upstream checkout, edits and commit before calling the extracted helper. `bench/ci-import.mjs:16-35` awaits dependency copy, then the 2,200 ms settle, then starts the timed record command. This meets the brief and 018 D9/D31: an early read cancels evidence even if later reads or endpoints match. The wait is outside command durations; no guard or override changes.
- **Call boundary:** the helper receives `[cliCmd, ...cli]`, the same environment and the same main/upstream paths. The unchanged `ciImportCommands` preserves shipped-launcher/bundle prefixes, record/export flags and import arguments. Only recording adds `CI=true`; record/export run upstream and import runs in main. Existing timeouts remain 3,600,000 / 600,000 / 600,000 ms.
- **Failure accounting:** `bench/ci-import.mjs:17-50` stops on copy, record, export or import failure. Export exit zero without a regular output file becomes `error: "missing export"` and skips import. `bench/summarize.mjs:465-478` counts each actual failing step once, including missing output, and excludes skipped steps. `ff.import.s` is null for a skipped import; a failed attempted import retains its real duration. Historical cells retain all actually attempted failures, including the old export-plus-import pair.
- **Bounded diagnostics:** `bench/ci-import.mjs:53-84` restricts part summaries to the synthetic package, reads one regular JSON part up to 16 MiB, and retains counts, the distinct `touched: "all"` state and at most three allowlisted generated paths. Missing or malformed parts do not hide the original command failure. Raw environment, hashes, test output and arbitrary part paths are not copied. The summary lives under `cell.phases.upstream.ci.part`; `bench/run-cell.mjs:438-439` writes it to `cell.json` before deleting `work`.
- **Coverage:** the eight new tests exercise awaited setup order and command timing, success, copy/record/export/import failure, missing export despite exit zero, skipped-step scoring, legacy failure counts/duration, persistence after fixture cleanup, withheld evidence and synthetic-project restriction. Existing command-builder tests cover both launcher shapes. The reviewer probe checks the additional size/empty/malformed boundaries without repeating the isolated suite. Historical fields are additive; the reader still accepts cells without CI setup.

## Inputs for the coordinator

No fix wave is required. Finish the exact-candidate CI and six-cell paired proof already underway, retain both actual inputs and results, and inspect export/import content and re-key counts before comparing performance. Preserve the command order, 2,200 ms pre-record settle, existing certification and bounded summary if integrating further changes. This review supplies no full-suite or final paired-benchmark pass and does not authorize a push or release.
