# Wave 44 review: cand/0.1.751

Verdict: **PASS**. **B/S/N: 0/0/0**. Candidate CI is still pending; no full-suite pass is claimed. No product files were edited.

## Verification

Reviewed `0d9d2f3d9bb48f690243d93f2f5b1d4f7fdb78cd..73c379e0ea2530c2797fc814de4f5002ddc9aeec` against `tasks/wave-44.md`, row `005-160`, 005 D3's policy-reference contract and 027 D7's container key modes. Initial commands and actual output:

```text
git rev-parse HEAD
73c379e0ea2530c2797fc814de4f5002ddc9aeec
git status --short
(no output)
pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Packages: +325
Done in 194ms using pnpm v12.15.0
```

Local checks ran on the clean candidate before creating this findings file. Independent targeted tests and the build ran in an owned boat.dev sandbox, `bx_9t5vv5pw`, from a separate clean checkout at the exact same SHA, on Node 24.22.1 and pnpm 12.15.0. Its frozen install also passed. No full suite was requested or run by this reviewer.

| Command | Actual result |
| --- | --- |
| `pnpm run lint` | Exit 0; `Checked 4866 files in 2s. No fixes applied. Found 3 warnings. Found 2 infos.` Diagnostics are outside this range. |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit`. |
| `pnpm run check:board` | Exit 0; `board: 156 files, 323 open and Triage rows, ok`. |
| `pnpm run check:version 0d9d2f3d9bb48f690243d93f2f5b1d4f7fdb78cd HEAD` | Exit 0; `version bump: 0.1.750 -> 0.1.751, ok`; `adapter version: 1.0.4 -> 1.0.4, ok`. |
| `pnpm run check:private 0d9d2f3d9bb48f690243d93f2f5b1d4f7fdb78cd` | Exit 0; `private: 125 added lines in 54 files ... ok`. Warning: `SQUEAL_PRIVATE_DENYLIST is empty; the private denylist rule is skipped`. That rule is unverified locally and verified by candidate Private material CI below. |
| `pnpm run build` in the sandbox | Exit 0; TypeScript build and all five harness bundle builds. |
| `git diff --exit-code` after build | Exit 0; no output, across the entire tracked tree. |
| `test -z "$(git ls-files --others --exclude-standard -- plugins)"` after build | Exit 0; no untracked plugin files. |
| `test -z "$(git status --porcelain --untracked-files=all)"` before tests and after build | Exit 0 both times; the checkout stayed clean. |

### Targeted harness, packaging and version tests

The explicit task requires independent targeted runs. Command in the sandbox:

```sh
pnpm exec vitest run \
  test/harness/setup-skill.test.ts \
  test/harness/skill.test.ts \
  test/harness/antigravity/plugin-schema.test.ts \
  test/harness/pi/package.test.ts \
  test/harness/codex/packaging/skill-description.test.ts \
  test/harness/codex/packaging/runtime.test.ts \
  test/harness/version.test.ts \
  test/harness/version-bump.test.ts \
  test/harness/shared/version-copies.test.ts \
  test/harness/shared/version-copies-antigravity.test.ts \
  test/harness/codex/version-copies.test.ts \
  test/version-sensitive.test.ts --maxWorkers=2
```

Actual output: **12 files passed, 146 tests passed**, no skips, exit 0, 13.46 s. This includes all 31 setup-skill assertions and all 16 runtime-packaging assertions. The latter verify the refreshed runtime manifest and committed bundle hashes after integration.

### Squeal evidence and limits

Using the session's absolute Squeal launcher as `SQUEAL_CLI`, `"$SQUEAL_CLI" checks` lists default edit-driven tests; typecheck, build and excluded e2e files are outside its coverage. After installing dependencies:

```sh
"$SQUEAL_CLI" status --wait 60000 \
  test/harness/setup-skill.test.ts \
  plugins/claude-code/skills/squeal/references/policy.md \
  plugins/codex-runtime/skills/squeal/references/policy.md \
  plugins/antigravity/skills/squeal/references/policy.md \
  plugins/pi/skills/squeal/references/policy.md
```

The first read at revision 0 selected **79 test files: 35 current passes and 44 unknown**, exit 3. A second wait on the same clean candidate selected **52 current passes, 1 running and 26 unknown**, exiting 3 after its 60.3 s deadline. Of the unknown files, 24 had never run at their inputs and were not queued; two awaited another worktree's same-key runs. The running file was `test/harness/antigravity/latency.test.ts`. Worktree totals then were 134 not current of 2619 files (1 running, 133 unknown), with no known failures. These are incomplete affected-check results, not an affected-pass claim. The independent 12-file result above is separate evidence.

### Exact-SHA CI

Queried `gh run list --branch cand/0.1.751` and `gh run view <run> --json headSha,status,conclusion,jobs`. Both workflows name **73c379e0ea2530c2797fc814de4f5002ddc9aeec**. At the final read on 2026-12-04, 20:10 Europe/Warsaw:

- [CI 47404375065](https://github.com/hearsay-tools/squeal/actions/runs/47404375065): **in progress**. All six Node 22 full-suite shards and the Node 24 job remain in progress. The Node 26 version-sensitive job passed. Bundle-version and nightly jobs are skipped by the workflow's candidate-push conditions. Full-suite and final CI build evidence are **unverified**, not passed.
- [Private material 47404375085](https://github.com/hearsay-tools/squeal/actions/runs/47404375085): **success**. Its log reports `private: 125 added lines in 54 files over 0d9d2f3d9bb48f690243d93f2f5b1d4f7fdb78cd, ok` and `board: 156 files, 323 open and Triage rows, ok`. The workflow requires its private denylist on candidate branches.

No store, daemon, scheduler, hook or delivery behavior changes in this range; process step 6c's paired benchmark does not apply. Bundle differences are version substitutions, with generated runtime-manifest hashes refreshed.

## Blockers

None.

## Should-fix

None.

## Nits

None.

## What fits

- **Exact location and text:** An independent byte-level probe checks the `containers` row at line 49 and requires the following exact sentence immediately after the existing sentence beginning `Each project runs in` and ending with the image's `WORKDIR`:

  > Bind-mounting the checkout does not cover files baked into the image (for example generated assets or scripts read under the image's `WORKDIR`), so when a Dockerfile uses a broad `COPY .` use `keyMode: "image-id"` unless every copied runtime ingredient is listed in `dockerfileInputs`.

- **Four identical mirrors:** Whole-file byte equality passes for `claude-code`, `codex-runtime`, `antigravity` and `pi`. Each policy file's SHA-256 is `c1ba31b9a35992666b65656baf851f078f5c8aa0dbb4d34428619036339365e1`. The edit is at `plugins/claude-code/skills/squeal/references/policy.md:49` and the same row in each mirror.
- **Frozen boundaries:** `git diff --name-only 0d9d2f3d..HEAD -- plugins/codex/ ':(glob)plugins/*/skills/setup/SKILL.md'` produces no output. No `src/` file changed. Worker ownership restrictions do not prohibit the coordinator's separately committed version raise and bundle rebuild.
- **Regression coverage:** `test/harness/setup-skill.test.ts:276` adds one case per live mirror, pinning the baked-image warning and the complete broad-`COPY .` / image-ID / enumerated-input decision. Existing whole-file mirror-equality assertions remain. These changes directly cover row `005-160`'s done-when.
- **Contract and honesty:** The clarification distinguishes the live checkout from generated or copied assets accessed elsewhere in an image. It matches the existing same-path mounts and key-descriptor inputs without changing container execution, consent, key modes or setup questions. It addresses the audit's unsafe inference without asserting that a bind mount validates baked assets.
- **Packaging:** The clean rebuild and packaging tests verify the coordinator's `0.1.751` manifests, runtime hashes and generated bundles. The frozen Codex adapter remains `1.0.4`.

## Inputs for the coordinator and next wave

No repair wave or interface handoff is needed for `005-160`. Read the eventual exact-SHA candidate CI result before landing or release; this review leaves it pending. A release still needs passing full-suite CI for its exact release commit. The broad Squeal selection also remains incomplete as recorded above; the 146 targeted passes do not stand for a full-suite result. Archive the board row through the coordinator's normal completion step.
