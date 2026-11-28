# Issue #324: development Node pin and CI floor

Researcher, 2026-11-28. Documentation-only triage of [#324](https://github.com/hearsay-tools/squeal/issues/324). Examined `origin/main` at `0885bd20a637c8e0fb0fea14a8c4eac074030cdb` (Squeal source 0.1.669); installed CLI 0.1.668. No tests, installs, runtime reproduction or CI dispatch. No product changes.

**Recommendation:** add a development pin only after choosing whether development follows the Node 22.19 floor or Node 26, while retaining the floor suite and D7's nightly coverage. The missing pin and different local/CI versions are verified; a runtime failure caused by that difference is not reproduced.

## Questions answered

| Question | Answer and evidence tag |
| --- | --- |
| Are the three conventional version files missing? | Yes, both from the examined Git tree and this worktree. **verified by experiment**, read-only file inspection at the commit above. |
| Do local Node and the main full-suite job differ? | Local `v26.13.0`; CI `node22` selects `22.19`. Push subsets select major 24 and 26; nightly covers both in full. **read in source code**, 0.1.669; local version **verified by experiment**. |
| Is the mismatch itself a reproduced failure? | No. No cross-version execution was needed for this configuration question. The issue's historical failures are supporting reports, not a fresh reproduction. **inferred**, bounded by the inspected sources below. |
| What must a pin preserve? | Spec 010 D4's floor coverage and D7's full nightly runs on Node 24/26. `test/node-floor.test.ts` presently recognizes a literal CI version, not a file reference. **read in source code**, 0.1.669. |

## Findings

1. **read in source code, 0.1.669.** `package.json:8-10` pins pnpm to `12.15.0` but declares a Node range, `>=22.19`. The three missing Node files leave no repository development version in those formats. `.github/workflows/ci.yml:79` deliberately selects `22.19`; its comment says selecting major 22 previously allowed a break at the floor to pass CI. D4 and the 2026-10-22 amendment in `status.md` record this as rows 010-33/011-86, already shipped. The CI/local difference therefore combines a missing development convention with an intentional compatibility matrix.

2. **read in source code, 0.1.669.** `ci.yml:139,183` selects major 24 and 26 for push version-sensitive subsets; `:212` has nightly `[24, 26]`, three shards each. D4/D7 require these distinct coverage roles. `README.md:211` recommends an exact `.node-version` for sharing CI results, because results count only on the recording Node version. That passage addresses Squeal users configuring result sharing; it does not already choose this repository's development runtime.

3. **read in source code, 0.1.669.** `test/node-floor.test.ts:30` recognizes only `node-version:`. Its `shipped()` list (`:58`) excludes `.node-version`, and its presence assertion (`:93-108`) requires `ci.yml` to state the floor. It also compares a recognized floor-major version literally with the `major.minor` floor. **inferred, 0.1.669:** replacing the only `22.19` literal with `node-version-file` without adapting this guard would remove the floor statement it requires. An exact `22.19.0` development pin would also need a deliberate comparison with the `22.19` policy; changing `engines.node` to a patch form is rejected by the existing parser test. These are source-derived consequences, not executed failures.

4. **read in source code, commit `65c7f9e13b5920a8801708ee133461f14df075f4`.** The issue's historical example adds Node 26-specific expectations for a shortened loader stack and includes the test in the version-sensitive list. It supports keeping multi-version coverage; it does not establish that a development pin alone fixes runtime defects. **read in source code, census at 0.1.669:** `011-core/research/ci-flake-census.md:42` reports 28 of 33 G3 failed tests on Node 22. Its line 15 explicitly warns that the Node split is not a per-version rate because suite coverage differs. A pin cannot be credited with preventing those cleanup races from these counts alone.

## Decision and limits

**inferred, from 0.1.669:** the human choice is the development baseline and the CI job that consumes it. A floor-aligned pin puts everyday development on the main compatibility target; a Node 26 pin keeps the current host generation and must leave the Node 22.19 job intact. Either choice needs contributor instructions for a targeted floor check and a guard that validates the actual floor selection without confusing the development pin with the minimum supported version. No exact version or implementation is approved by this report.

The sampled load was 7.82 on 16 CPUs, below the task's skip threshold. Live reproduction was unnecessary, rather than skipped for load. Whether a specific reported runtime or filesystem failure recurs on the same inputs under 22.19 and 26.13.0 is **not determined**, because no such execution was performed. No test result is claimed.

## Read-only command record

Commands ran in the supplied worktree. `origin/main` and `HEAD` matched during inspection. The CLI path below uses `~` for the home directory, as the repository's documentation policy requires; execution used its expanded absolute path. All commands below exited 0. Empty output is stated explicitly.

```text
$ git rev-parse HEAD origin/main
0885bd20a637c8e0fb0fea14a8c4eac074030cdb
0885bd20a637c8e0fb0fea14a8c4eac074030cdb
$ node --version
v26.13.0
$ cat /proc/loadavg
7.82 3.98 3.02 20/1895 1220372
$ nproc
16
$ ~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
squeal: this command runs squeal 0.1.668; plugins: Claude Code 0.1.668, Codex 0.1.668 and Antigravity 0.1.665. Run squeal update to bring the plugins to one version.
0.1.668
$ git show origin/main:package.json | rg -n '"version"|"packageManager"|"engines"|"node"'
3:  "version": "0.1.669",
8:  "packageManager": "pnpm@12.15.0",
9:  "engines": {
10:    "node": ">=22.19"
$ git ls-tree --name-only origin/main -- .node-version .nvmrc .tool-versions
(no output)
$ for path in .node-version .nvmrc .tool-versions; do if test -e "$path"; then printf '%s exists\n' "$path"; else printf '%s absent\n' "$path"; fi; done
.node-version absent
.nvmrc absent
.tool-versions absent
```

Issue read with `gh issue view 324 -R hearsay-tools/squeal --json number,title,body,url,state,createdAt,updatedAt`: OPEN, title `[Task]: Pin Node version with .node-version and align CI`, created `2026-11-28T20:49:53Z`, updated `2026-11-28T20:50:40Z`. Its body requests a root pin, matching `node-version-file` job, floor-check documentation and a passing floor guard. Source reads used `git show origin/main:<path>` for `package.json`, `.github/workflows/ci.yml`, `test/node-floor.test.ts`, `README.md`, `docs/specifications/010-ci-cost/spec.md` and `docs/specifications/011-core/research/ci-flake-census.md`; historical read: `git show 65c7f9e13b -- test/runners/vitest/observe-fidelity.test.ts test/version-sensitive.txt`. Relevant outputs are quoted above and in findings 1–4.

Sources: [examined tree](https://github.com/hearsay-tools/squeal/tree/0885bd20a637c8e0fb0fea14a8c4eac074030cdb), [spec D4/D7](../spec.md), [amendments](../status.md), [historical fix](https://github.com/hearsay-tools/squeal/commit/65c7f9e13b5920a8801708ee133461f14df075f4), [CI census](../../011-core/research/ci-flake-census.md).
