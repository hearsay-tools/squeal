# Wave 44 review: composable GitHub Actions

**FAIL ed7b88f6ca1a1de14c798aeabc1fe33506e9b4c6.** One proven blocker, one proven nonblocking should-fix, no nits.

Base: `16796fbcae702b8206f71a8360ffd3af32a5adab`. Scope: D45-D48, rows 018-112 through 018-116, and `tasks/wave-44.md`. Reviewed 2026-12-12, starting with the README's two new recipes and `select/action.yml`.

## Verification

Before writing this file:

```text
$ git rev-parse HEAD
ed7b88f6ca1a1de14c798aeabc1fe33506e9b4c6
$ git status --short
<empty>
$ pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Done in 217ms using pnpm v12.15.0
```

Required gates ran in a fresh boat.dev sandbox, `bx_egagay5u`, on Node 26.13.0 and pnpm 12.15.0. The archive's exact commit was restored as a shallow HEAD; both its tree and the local candidate's tree were `70716da3bba20946ef9aff32ec724be68077a7f0`. The sandbox had no project credentials or remote. All commands below exited 0:

```text
$ pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Done in 39ms using pnpm v12.15.0
$ pnpm run lint
Checked 5372 files in 6s. No fixes applied.
Found 3 warnings.
Found 2 infos.
$ pnpm run typecheck
$ tsrs --fast --noEmit
$ pnpm run build
$ tsrs --fast -p tsconfig.build.json && pnpm run build:plugin
$ git status --porcelain
<empty>
```

The lint diagnostics are in unchanged tests, outside this range. Build produced no committed bundle drift.

Independent targeted runs in that sandbox, once on Node 26.13.0 and once on the Node 22.19.0 floor:

```sh
pnpm exec vitest run test/ci-action/select-action.test.ts \
  test/ci-action/record-action.test.ts test/ci-action/export-action.test.ts \
  test/ci-action/publish-action.test.ts test/ci-action/action-recipes.test.ts
```

```text
Node 26.13.0: Test Files 5 passed (5); Tests 61 passed (61); exit 0
Node 22.19.0: Test Files 5 passed (5); Tests 61 passed (61); exit 0
```

Squeal was initially still listing the worktree. After installation, read its scoped results with the session's absolute `squeal` launcher:

```sh
squeal status --wait 60000 select/action.yml record/action.yml \
  export/action.yml publish/action.yml test/ci-action/action-recipes.test.ts
squeal status --wait 60000 test/ci-action/record-squeal-fails.test.ts \
  test/ci-action/wrapper.test.ts test/ci-action/fallback.test.ts \
  test/ci-action/fallback-usage.test.ts test/ci-action/recipes.test.ts \
  test/ci-action/readme.test.ts
```

Actual results: respectively five and six named files, each with a current result, no known failures at revision 0. Final action-path read again reported all five current. Its worktree-wide snapshot still had 132 of 2,862 files not current (one running, 131 unknown). Those counts are not a full-suite result.

```sh
gh run view 49030319482 --json headSha,status,conclusion,jobs
```

At the final evidence read, CI named the exact candidate and was `in_progress`: Node 24 and Node 26 jobs succeeded; all six Node 22 shards remained in progress. Full-suite CI is **unverified**, not a finding. No repository full suite, workflow change, push or live publication was performed. No benchmark comparison is required for these adapters: the range changes none of the store, daemon, scheduler, hooks or delivery implementation.

## Blocker

### B1, proven: a parseable invalid manifest bypasses the promised unfiltered fallback

Location: `record/run.sh:26`, `record/run.sh:50`, `record/run.sh:66`.

D46: **“If the plan is missing or unreadable, warn and run the entire command unfiltered. Reject invalid indices.”** Row 018-113 also requires preserving the command's status. The new reader validates only the format, `to.commit` and whether `shards` is an array. It treats those fields as proof of a readable plan before deriving N or rejecting the caller's index.

Independent probe, using the candidate's actual `record/run.sh`, sibling wrapper and bundled CLI, with a scratch git checkout at `HEAD`, a successful download, selected mode and `shard=1`:

```json
{"format":"squeal-select/1","to":{"commit":"<HEAD>"},"shards":[]}
```

This is not a valid manifest: it lacks `full`, `exports`, `reasons` and `projects`. With `command: echo COMMAND_RAN`, actual output was:

```text
exit=2
stdout=<empty>
::error title=Squeal::The record action's shard is 1, and the plan from squeal select has 0 shards: pass its matrix shard.
```

The command never runs. By comparison, the same probe with `plan.json` containing `{` warns, prints `COMMAND_RAN` and exits 0. Thus a damaged plan's JSON syntax determines whether the test command runs at all.

There is a second manifestation of the same validation gap. Replace `shards` with eight empty objects. The action passes `--select <file> --shard 1/8` to the CLI. Its existing `readSelectManifest` rejects this shape, but its D39 fallback retains the requested shard and splits by hash. D46's adapter fallback must instead remove both flags. An isolated fixture with 16 one-test Vitest files and the real recorder proved:

```text
plan containing "{": exit 0; wrote 1 part with 16 test files
invalid plan with shards=[]: exit 2; no command output
invalid plan with shards=[{},{},{},{},{},{},{},{}]: exit 0
  the manifest is not a squeal-select/1 plan; every spec runs, split by hash for shard 1/8
  wrote 1 part with 4 test files
```

These are adapter failures, not defects attributed to the existing CLI: D39 explicitly permits its hash-split fallback, whereas D46 promises an unfiltered command. The new tests exercise malformed JSON (`"{"`) but do not distinguish a parsed object from a valid manifest.

**One-worker fix:** make the record adapter establish manifest validity before trusting its shard count, consistent with the existing manifest contract. Any invalid manifest must warn and invoke the command without `--select` or `--shard`, retaining `squeal-selected-<attempt>-<i>` artifact naming. Only an index outside a valid plan is a usage error. Add targeted cases for missing required fields, malformed shard entries and inconsistent shard indices/counts, with both passing and failing commands. Keep valid zero-shard plans distinct: requesting an index from a valid empty plan remains a usage error. Do not repair this by weakening the CLI's validator or changing its D39 behavior.

## Should-fix

### S1, proven, nonblocking: `keep` validation differs from the CLI

Location: `publish/guard.sh:32`.

The guard accepts any digits, including `0` and `01`; `src/cli/ci-publish.ts:84` requires `^[1-9]\d*$`. Consequently invalid input fails only if execution reaches the CLI. Direct guard probes on `pull_request` returned:

```text
keep=ten: exit 2, no publish output
keep=0:  exit 0, publish=false, disallowed-event warning
keep=01: exit 0, publish=false, disallowed-event warning
```

This does not permit publication or fabricate success. Align the guard's validation with the existing CLI's positive, non-padded integer syntax, and test those two inputs before any download. It is not a landing blocker.

## Nits

None.

## What fits

- **Actual composite semantics:** checked the official [runner schema](https://github.com/actions/runner/blob/75697f7df6b1104a47f8109b276e38f700fd921f/src/Runner.Worker/action_yaml.json) and [composite handler](https://github.com/actions/runner/blob/75697f7df6b1104a47f8109b276e38f700fd921f/src/Runner.Worker/Handlers/CompositeActionHandler.cs). Composite `uses` steps support `continue-on-error`; their raw `outcome` remains failure while their conclusion allows subsequent steps. Thus download-failure checks and optional-upload status handling are valid GitHub constructs. Output references stay in the composite's step scope. This was source verification, not a hosted execution.
- **D45 / 018-112:** delegates to the same commit's `ci/`, forwards the supported inputs through environment variables, preserves the five CLI outputs, checks matrix consistency and uploads `plan.json`. Actual CLI/no-baseline and wrapper/unavailable fallbacks retain a nonzero matrix despite zero named files. Only an explicit zero permits the README's matrix to skip.
- **D46 / 018-113, ordinary paths:** full, labelled `i/N` and numeric selected modes use the correct CLI argument order. Trusted Bash remains one `-c` argument with `-e` and `pipefail`; failing commands prevent uploads. Lost downloads, partial failed downloads, malformed JSON and other-commit plans use the unfiltered selected-artifact path. Optional upload failures remain nonfatal. B1 bounds the missing case.
- **D47 / 018-114:** same-attempt full-run artifacts alone match `squeal-parts-<attempt>-*`; `merge-multiple: true` feeds the CLI's flat parts directory. Real part names contain UUIDs, avoiding shard filename collisions. The action uses the exact requested export filename and a fresh output directory. Empty/failed downloads and CLI refusal, including a partial output file, leave no upload. The wrapper's zero exit on refusal is not treated as sufficient evidence by itself.
- **D48 / 018-115:** default-branch push and merge-group guards run before download, check the event commit against HEAD, and reject PR, target, tag, branch and dispatch cases. The CLI's own PR/carry-export refusals remain intact. Missing exports and runtime refusal warn; no `published` output is inferred from wrapper status. Publication uses checkout authentication without installing project dependencies or accepting a token input.
- **018-116:** both new recipes connect the declared inputs, outputs, artifact names and dependencies correctly. The required-check shell fails on failed/cancelled plans or shards and accepts skipped shards only with zero. Full recording omits `shard`; export uses a credential-free checkout; publish alone has write permission and full history. Existing CLI recipes remain present.
- Both pinned artifact action sources were read at their declared SHAs. Upload v7.0.2 defaults to archived upload, preserving the requested artifact name and the file basename; download v8.0.2 defaults to the current run and supports the named and merged-pattern paths used here. No actual hosted transfer was attempted.

## Inputs for the repair and next wave

Repair B1 in the record adapter and its targeted tests, retaining the existing CLI, wrappers and artifact protocol. There is no reason to redesign selection or alter the workflows. Re-review can be bounded to B1 and the repair delta; S1 can accompany that small adapter fix.

Preserve the handoff order: one `select` uploads `squeal-select-<attempt>`; numeric `record` consumes it without replanning and uploads only selected artifacts, including fallback runs. Full or labelled recording uploads `squeal-parts-<attempt>-<i>`; export merges those only after tests pass; trusted publish consumes `squeal-results-<attempt>`. All invocations use fresh runner-temp directories, artifacts retain one day, and reruns restore the pipeline by rerunning all jobs. The project still owns checkout, Node, install, matrix, conditions, permissions and command. Finish with targeted Node-floor verification and exact-candidate CI evidence; full-suite completion and hosted artifact execution were not established by this review.
