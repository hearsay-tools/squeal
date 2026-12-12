# Wave 47 review

## Verification

Reviewed `cand/005-47-discovery`, pinned range `1bab4322a010210a2110a2d6d93369bbca98a92a..1a805ae7c8bcd084f1a9402ac9a818d3466ddcfb`, on 2026-12-13 (Europe/Warsaw). Inputs: `tasks/wave-47.md`, the three row notes, 005 D6 and its status amendments, 019 D6 and its status amendments, 032 D7/D13 and its status amendments, the reviewer and installed Squeal skills, process, vision and styleguide. Rust implementation is outside this review.

Build and targeted test runs below ran with HEAD at the pinned candidate and no tracked changes. Later status reads while drafting this review are identified separately. In commands below, `$SQ` denotes `~/.codex/plugins/data/squeal-hearsay/bin/squeal`, the session's installed 0.1.807 launcher. Candidate source and committed 0.1.808 bundles were tested separately from that launcher.

| Command | Actual result |
| --- | --- |
| `git rev-parse HEAD` | `1a805ae7c8bcd084f1a9402ac9a818d3466ddcfb`, matches the brief. |
| `git status --short` | Empty at start and after build and targeted runs. |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 325 packages reused, none downloaded. |
| `pnpm run lint` | Exit 0; `Checked 5382 files in 2s. No fixes applied. Found 3 warnings. Found 2 infos.` Diagnostics are in unchanged tests. |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit`, no diagnostics. |
| `$SQ hold -- pnpm run build` | Exit 0; TypeScript build and all five plugin builds completed. No tracked drift. |
| `git diff --check 1bab4322..1a805ae7` | Exit 0; no output. |
| `$SQ checks` | Default test check at edit; typecheck, build and excluded `test/e2e/**` remain outside its coverage. |

### Affected checks

Read twice with:

```sh
$SQ status --wait 60000 src/cli/checks.ts src/cli/checks-config.ts \
  src/cli/checks-text.ts test/cli/checks-config.test.ts \
  test/contracts/cli/checks-cases.ts test/docs/docs-drift.test.ts \
  test/harness/skill-discovery.test.ts test/harness/skill-host-config.test.ts \
  test/harness/setup-skill.test.ts test/harness/skill.test.ts
```

Both returned exit 3. The second selected 399 files through the CLI import graph: 254 current passes, 10 pending, 135 unknown, with no verdict after 60.2 seconds. This broader selection is **unverified**, not a suite pass. Squeal's automatic work continued; no full-suite request was made.

The focused read, after the targeted runs, was:

```sh
$SQ status --wait 60000 test/cli/checks-config.test.ts test/cli/checks.test.ts \
  test/docs/docs-drift.test.ts test/harness/skill-discovery.test.ts \
  test/harness/skill-host-config.test.ts test/harness/setup-skill.test.ts \
  test/harness/skill.test.ts test/contracts/cli/gaps.test.ts
```

Exit 0: `Named test files at revision 9: no known failures; 8 test files, each with a current result, after 1.0 s.` The same snapshot reported one worktree failure and 282 of 2,866 files not current (10 queued, 272 unknown). These counts do not claim a clean worktree-wide result.

**Recovered timing failure:** Squeal ran `test/harness/latency.test.ts:274` and recorded `session-start: expected 82 to be less than 80` on the clean candidate, run `1bd547cf-4ded-45cf-88ea-8ca34a3ddded`, revision 8. Read `$SQ why '[isolated] test/harness/latency.test.ts > bundled hook latency > stays under 80 ms p95 over 20 launched runs per hook, compile cache warm'`. It reported load 0.24 per CPU and older keys with intermittent failures and recoveries. A later Squeal message reported `FAIL -> PASS` under the same tracked inputs, inherited from the coordinator's worktree, and the coordinator confirmed automatic rerun recovery. That shared recovery is not a second exact-commit measurement by this reviewer. The reviewed session-start bundle changes only the embedded version from 0.1.807 to 0.1.808; no hook implementation changes. No manual latency rerun or benchmark was run.

**Installer failure, B1:** Squeal subsequently reported `test/cli/install-sh.test.ts:220`, `expected '0.1.807' to be '0.1.808'`. `$SQ why` identifies run `d7456571-03ab-48e8-9637-62ac75183f6c`, revision 9, exact candidate commit, clean tree. Reading the committed files independently confirms the mismatch. A later status read while only this review was uncommitted reported one current failure, the installer assertion, with 2,626 current files, four pending and 236 unknown. It is not evidence of a clean full suite.

`$SQ status --wait 60000 test/cli/install-sh.test.ts` then returned exit 1: `Named test files at revision 10: 1 known failure: 1 test; 1 test file, each with a current result, after 1.3 s.` This was a status read with the review draft dirty, not a new clean-tree run; the failure's recorded clean-candidate provenance above supplies the evidence.

### Live contract and targeted checks

Fetched the site once, outside Vitest:

```sh
curl --fail --silent --show-error --location --proto '=https' --max-redirs 3 \
  --connect-timeout 10 --max-time 30 --max-filesize 1048576 \
  --user-agent 'squeal-docs-drift (GitHub Actions; hearsay-tools/squeal)' \
  --output /tmp/squeal-wave47-docs-contract.json \
  https://squeal.hearsay.tools/docs-contract.json
```

Exit 0. SHA-256: `36b13029d9a67a912c5536b453890b5d163a360d51818167ac3b2995fa2f58e0`. Schema 1, informational version 0.1.807, 69 repository leaves, five host leaves, 24 public command families, 16 examples.

```sh
$SQ hold -- env SQUEAL_DOCS_CONTRACT=/tmp/squeal-wave47-docs-contract.json \
  pnpm exec vitest run test/docs/docs-drift.test.ts --maxWorkers=2
```

Node 26.13.0: exit 0, `Test Files 1 passed (1); Tests 21 passed (21)`. Includes the live comparison, offline negative contract cases, exact missing/stale comparisons and real-loader example rejection tests. The published examples all loaded without problems.

```sh
$SQ hold -- env PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH \
  SQUEAL_DOCS_CONTRACT=/tmp/squeal-wave47-docs-contract.json \
  pnpm exec vitest run test/cli/checks-config.test.ts test/cli/checks.test.ts \
  test/docs/docs-drift.test.ts test/harness/skill-discovery.test.ts \
  test/harness/skill-host-config.test.ts test/harness/setup-skill.test.ts \
  test/harness/skill.test.ts --maxWorkers=2
```

Node 22.19.0: exit 0, `Test Files 7 passed (7); Tests 155 passed (155)`. SQLite experimental warnings only. The floor and local-contract environment are outside the ordinary affected run's settings, hence this explicit run.

```sh
$SQ hold -- env SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh \
  SQUEAL_BIN_KIND=typescript pnpm exec vitest run \
  test/contracts/cli/cli.parity.test.ts -t 'checks-rejected' --maxWorkers=2
```

Node 26.13.0: exit 0, `Test Files 1 passed (1); Tests 2 passed | 245 skipped (247)`. Both new cases match the rebuilt committed bundle's stdout bytes and exit code. This is a focused self-check, not a claim about all parity cases.

### CI and remaining uncertainty

Read `gh run list --branch cand/005-47-discovery --limit 4 --json databaseId,headSha,status,conclusion,name,url` and `gh run view` job details. All runs below name the exact candidate SHA:

| Run | Observed result |
| --- | --- |
| [CI 49041275014](https://github.com/hearsay-tools/squeal/actions/runs/49041275014) | Initially in progress. Final exact-run read: all six Node 22 shards cancelled, Node 24 and Node 26 jobs passed, aggregate `CI result` queued. Full-suite result **unavailable/unverified**, not a pass. |
| [Rust parity 49041274955](https://github.com/hearsay-tools/squeal/actions/runs/49041274955) | Completed, success. The two new cases remain declared Rust gaps for 032-56. |
| [Rust 49041274924](https://github.com/hearsay-tools/squeal/actions/runs/49041274924) | Completed, success. |
| [Private material 49041274976](https://github.com/hearsay-tools/squeal/actions/runs/49041274976) | Completed, success. |

The new release-triggered workflow has not been exercised by a release in this review. Its fetch and comparison were checked locally; hosted trigger execution remains unverified. No local full suite, `squeal run --all`, benchmark or workflow dispatch was run. No store, daemon, scheduler, hook or delivery implementation changes require a benchmark comparison here; generated hook changes are version constants. This review is not release full-suite evidence.

## Verdict

**FAIL. One proven blocking finding, zero should-fix findings, zero nits.** The skill, diagnostics and docs-comparison changes fit their contracts. The candidate's version integration leaves the release installer pinned to the preceding release.

## Blockers

### B1, proven: the 0.1.808 release installer fetches 0.1.807

**Locations:** changed `package.json:3`; its dependent `install.sh:45`, consumed at `install.sh:279` and `install.sh:288`; regression assertion `test/cli/install-sh.test.ts:220`.

The candidate raises the package and plugin bundles to 0.1.808, but leaves `SQUEAL_VERSION=0.1.807` in the installer. Both files were 0.1.807 at the pinned base, so the inconsistency is introduced by this range. This is a changed boundary, not a pre-existing installer defect.

**Contract and concrete failure:** 005 D3 says the installer is "pinned to a release"; process step 6a publishes that release's tagged `install.sh` as its release asset. Publishing this candidate as 0.1.808 would therefore serve an installer that requests `squeal--v0.1.807` for Codex runtime update and the Pi, OpenCode and Antigravity source archive. Those paths install the preceding release instead of this wave's new guidance and diagnostics. The existing deterministic version assertion failed on the exact clean candidate, and the coordinator independently confirmed it during review.

**One-worker fix:** raise `SQUEAL_VERSION` in `install.sh` to match `package.json` in the final version-bump commit, including any subsequent landing-version change. Read Squeal's result for `test/cli/install-sh.test.ts`, verify the package/installer/plugin versions agree, and obtain CI for the repaired candidate. No installer logic change or new test is needed. A narrow re-review can cover this repair and its evidence.

## Should-fix

None.

## Nits

None.

## What fits

- **005-163, 005 D6:** all four runtime skill copies qualify when checks run and send capability questions to installed version, local policy, command help, effective checks and setup's `config.problems`. Rejected, disabled and manual configurations are distinguished from unsupported features. The cookbook is optional. Harness-specific CLI locations and descriptions remain intact; the fixed Codex plugin is untouched. Setup guidance and all runtime host-policy tables agree with the loaders, including all five host leaves, defaults, scopes and absolute-XDG handling. Increased skill budgets remain below D6's 10,000-character cap.
- **005-164, 019 D6:** `checksCommand` takes policy and problems from one `loadPolicy` call before rendering. `checksConfig` filters the loader's check diagnostics with an anchored match; other keys whose values contain `checks` do not leak into that block. Missing and empty keys do not imply absence. Rejected-only and mixed configurations retain defaults and valid siblings, identify rejected entries and reasons, and name recovery. Malformed files explain default use without the parser's config excerpt. Rejected values are removed while valid group names survive. Existing exit codes, store results, default checks and read-only behavior remain covered.
- **005-165, 005 D6:** the independent workflow selects the published Squeal tag or dispatch ref, grants read-only contents access, bounds one identified HTTPS fetch, and checks a nonempty local file before targeted Vitest. The tests spy on real loader shapes rather than copying defaults, compare exact leaf and help-family sets, and validate repository, host and pools examples in isolated fixtures without executing their commands. Bad schemas, missing data, duplicate names, unknown fields and rejected examples fail offline. Version equality is deliberately absent. Flags, prose, glob matches and installed-tool availability are explicitly outside this contract.
- **032 D7/D13:** rejected-only and mixed parity recipes are additive, wired into the common cases, and accompanied by bounded `exit code`/`stdout` Rust gaps and board row 032-56. No Rust port or frozen-surface change is smuggled into this wave. The rebuilt bundles and runtime manifest reproduce without tracked drift.

## Inputs for the next wave

- 032-56 must port `checks` against the effective policy and its diagnostics from the same read, preserve listing order, defaults, read-only behavior, recovery command, stdout and exits, then remove both `cli/checks-rejected-only` and `cli/checks-rejected-mixed` gaps. Run those shared recipes against the Rust binary; the TypeScript self-check already passes.
- Future site repairs can rerun `Docs drift` with the release tag selected. Preserve the fetch/test separation, 30-second/1-MiB fetch limits, 15-minute job bound, and local-file interface. Extend the site contract when loader leaves or public help families change; do not turn informational patch versions into an equality gate.
- Repair B1 before landing and request a narrow re-review. The coordinator still needs the repaired candidate's completed CI result. Before release, obtain passing full-suite CI for the release commit or the process's allowed tree-equivalent proof. The latency failure recovered automatically; do not treat that recovery as full-suite evidence.
