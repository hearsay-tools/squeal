# Wave 44.5 re-review: plan validation repair

**PASS 2e12a569ac40ed3db1cca144566df1050d89ee5f.** Zero blockers, zero should-fix findings, zero nits. Prior B1 and S1 are resolved.

Reviewed 2026-12-12. Candidate: `cand/018-actions-r2`. Read `wave-44.md` first. Scope is its B1, S1 and the repair delta only, starting at `record/run.sh` and its reader:

```sh
git diff ed7b88f6ca1a1de14c798aeabc1fe33506e9b4c6..2e12a569ac40ed3db1cca144566df1050d89ee5f
```

This compares the two trees directly, including the reordered version commit. It does not reopen the prior review's settled action, recipe or hosted-runner conclusions.

## Verification

Before writing this file:

```text
$ git rev-parse HEAD
2e12a569ac40ed3db1cca144566df1050d89ee5f
$ git status --short
<empty>
$ pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Done in 240ms using pnpm v12.15.0
```

Required gates ran in a fresh, credential-free boat.dev sandbox, `bx_mnxp6m6b`, on Node 26.13.0 and pnpm 12.15.0. Restored the exact commit object as shallow HEAD and checked the extracted tree against the local candidate: both were `46594c3ebe139040b77968f68244ea3a8e9742e6`. The sandbox had no git remote. The first setup attempt stopped before checks because `corepack enable` could not write a global symlink. Invoking pnpm through `corepack pnpm` resolved that setup problem. All following commands exited 0:

```text
$ pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Done in 5.1s using pnpm v12.15.0
$ pnpm run lint
Checked 5376 files in 5s. No fixes applied.
Found 3 warnings.
Found 2 infos.
$ pnpm run typecheck
$ tsrs --fast --noEmit
$ pnpm run build
$ tsrs --fast -p tsconfig.build.json && pnpm run build:plugin
$ git status --porcelain
<empty>
```

Lint diagnostics concern unchanged tests. Build left no committed bundle drift. On the same clean candidate in that sandbox, changed PATH to Node 22.19.0 for the explicit floor check, which this worktree's ordinary Squeal run does not establish:

```text
$ node --version
v22.19.0
$ pnpm exec vitest run test/ci-action/record-action.test.ts test/ci-action/publish-action.test.ts
test/ci-action/publish-action.test.ts (19 tests)
test/ci-action/record-action.test.ts (39 tests)
Test Files 2 passed (2)
Tests 58 passed (58)
$ git status --porcelain
<empty>
```

Read `squeal checks`, then used the session's absolute Squeal launcher for the scoped status, including a final read before this file:

```sh
squeal status --wait 60000 record/run.sh record/build.mjs \
  record/dist/select-plan.cjs publish/guard.sh \
  test/ci-action/record-action.test.ts test/ci-action/publish-action.test.ts
```

Actual final result at revision 0: `action-recipes.test.ts`, `record-action.test.ts` and `publish-action.test.ts` each had a current result, with no known failures. The worktree-wide snapshot still had 122 of 2,862 test files unknown, none running. That is scoped evidence, not a full-suite result.

```sh
gh run view 49032088953 --json headSha,status,conclusion,jobs
gh run view 49030319482 --json headSha,status,conclusion,jobs
gh run view 49030319482 --job 150812506657 --log-failed
```

New CI names the exact candidate `2e12a569ac40ed3db1cca144566df1050d89ee5f`. At the latest read, Node 26's version-sensitive job succeeded; Node 24 and all six Node 22 shards were still in progress. Full-suite CI is **unverified**, not a finding. Prior CI names `ed7b88f6ca1a1de14c798aeabc1fe33506e9b4c6` and failed: its Node 22 shard 2 reports the two Pi dead-daemon print/json assertions at `test/integration/pi-silence.test.ts:114`, `expected false to be true`. The repair delta changes no Pi implementation, bundle or test. This review does not establish recovery of that failure. Passing exact-candidate CI remains required before release.

`git diff --check` on the two-dot range exited 0. No local full suite, live publication or push was performed. No benchmark comparison is required: this repair changes none of the store, daemon, scheduler, hooks or delivery implementation.

## Blockers

None. **B1 is resolved, proven.**

D46 requires validation with D39's reader before trusting N, and unfiltered execution for an invalid manifest. `record/build.mjs:19` imports the actual `readSelectManifest`; its committed standalone bundle needs only `node:fs`. `record/run.sh:36` invokes it before extracting the count or checking the requested index. Refusal returns with the filter unset, so the recorder receives neither `--select` nor `--shard`. The existing CLI's D39 behavior is unchanged.

Independent scratch probes used the committed reader and `record/run.sh`, with selected mode, a successful download, shard 1, no recording directory and `command: echo COMMAND_RAN; exit 4`:

| Manifest | Reader exit | Command-step result |
| --- | --- | --- |
| Original B1 object containing only format, target and `shards: []` | 1 | Warning; prints `COMMAND_RAN`; exit 4 |
| Required fields present, but eight `{}` shard entries | 1 | Warning; prints `COMMAND_RAN`; exit 4 |
| Shard index 2 in a one-shard array | 1 | Warning; prints `COMMAND_RAN`; exit 4 |
| Valid selected plan with zero shards | 0 | Usage error; no command output; exit 2 |
| Valid selected plan with one shard | 0 | No warning; prints `COMMAND_RAN`; exit 4 |
| Full fallback with a null target and one shard | 0 | No warning; prints `COMMAND_RAN`; exit 4 |

The composite tests separately establish the recorder's exact arguments and artifact names. Each invalid-plan case runs both a failing command and a passing command: failure status survives with no upload; passing fallback uploads only `squeal-selected-7-2`. Cases include missing required fields, malformed nested projects/exports/paths, out-of-order indices and inconsistent counts. Valid selected and full fallback plans retain filtering; an index beyond a valid plan remains a usage error. The helper also refuses impossible full zero-shard plans and missing or placeholder selected targets rather than treating them as trustworthy counts or commit identities.

## Should-fix

None. **S1 is resolved, proven.** `publish/guard.sh:32` rejects empty values, leading zeroes and nondigits, matching the CLI's `^[1-9]\d*$` syntax. This check precedes the event refusal and download. The composite tests assert exit 2 with no download or CLI invocation for `ten`, `0`, `01`, `-1` and the empty string, including on a PR event. Action metadata now describes this usage failure accurately. No publication occurred during verification.

## Nits

None. No additional notes from the repair delta.

## What fits

- One source owns manifest shape validation. The adapter bundles it without requiring installation or TypeScript at action runtime. The byte-for-byte regeneration test and Node-only import test both pass.
- Squeal inputs now connect the drift test to `select-read.ts`, `select-types.ts` and `fs/json.ts`, as well as `record/**`.
- Valid empty selection remains distinct from damaged evidence. Commit matching, command status, selected artifact scope and the original full/labelled paths remain intact.
- D46 and D48 amendments describe the repaired behavior. Prior `wave-44.md` conclusions outside B1/S1 remain settled within this bounded re-review.

## Inputs for the next wave

No repair row is required by this review. Preserve the existing select/record/export/publish handoff and artifact naming from `wave-44.md`. If the shared reader changes, regenerate with `node record/build.mjs`; keep the drift test and declared inputs together. The coordinator must still read the final exact-candidate CI result, resolve any known CI failure before release, and retain the prior review's explicit limit: hosted artifact execution was not established here.
