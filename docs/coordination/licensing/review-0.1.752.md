# Candidate 0.1.752 licensing review

## Verification

Reviewed commit: `0f74f8a0a039fbd7c1bfa5bf4cb404b8c0f3aa79`.
Range: `6f444e958d..0f74f8a0a0`. Review date: 2026-12-04.
The assigned licensing brief is the contract; no numbered licensing spec or board row was named.
All local verification below ran on the candidate before this review file was added, with Node `v26.13.0` and pnpm `12.15.0`.

| Command | Actual result |
| --- | --- |
| `git rev-parse HEAD` | `0f74f8a0a039fbd7c1bfa5bf4cb404b8c0f3aa79`, matches the assigned candidate. |
| `git status --porcelain --untracked-files=all` | Empty before verification and after rebuilding. |
| `pnpm install --frozen-lockfile` | Exit 0. Lockfile up to date; 325 packages reused, none downloaded. |
| `pnpm run lint` | Exit 0. `Checked 4866 files in 1995ms. No fixes applied.` Three warnings and two informational diagnostics in unchanged files. |
| `pnpm run typecheck` | Exit 0; no diagnostics. |
| `pnpm run build` | Exit 0. TypeScript build and all five plugin builds completed; no tracked or untracked drift. |
| `pnpm run check:version 6f444e958d 0f74f8a0a0` | Exit 0. `version bump: 0.1.751 -> 0.1.752, ok`; `adapter version: 1.0.4 -> 1.0.4, ok`. |
| `squeal checks` | Default `tests` check covers 2,620 files and runs after edits. Typecheck, build and `test/e2e/**` are outside its coverage. |
| `squeal status --wait 60000 test/harness/license-notices.test.ts test/harness/antigravity/plugin-schema.test.ts` | Exit 0. `Named test files at revision 4: no known failures; 2 test files, each with a current result, after 2.3 s.` |
| `squeal status --wait 60000 test/harness/license-notices.test.ts test/harness/antigravity/plugin-schema.test.ts src/harness/build.ts src/harness/codex/build.ts` | First wait exited 3 after 61.1 s: 293 selected files, 71 current/pass, 73 pending, 149 unknown, zero known failures. Pending work was waiting for the parent's run of the same keys. These wider results were incomplete, not a pass. |
| `git diff --numstat 6f444e958d..0f74f8a0a0 -- plugins/codex` | Empty. The fixed Codex plugin is unchanged. |

The second wider Squeal wait also exited 3: 192 selected files current/pass, zero pending, 101 unknown (98 not queued and three waiting for matching runs elsewhere), zero known failures. No broader affected-test pass is claimed.

Here `squeal` is the session's `~/.codex/plugins/data/squeal-hearsay/bin/squeal` launcher. Current Squeal results can be inherited through matching tracked inputs; they are not a fresh local full-suite run. No local full suite or full-suite checkpoint was requested.

CI observation: `gh run view 47417164716 --json headSha,status,conclusion,jobs` reported the exact candidate SHA and `status: in_progress`, with no conclusion. All six Node 22 shards, Node 24 and Node 26 jobs were still running. Node 24 lint and typecheck had succeeded; its build and drift checks were pending. The version job and nightly matrix were skipped by their event conditions. This is **unverified full-suite and Node-floor evidence**, not a finding or a full-suite pass. [Candidate CI](https://github.com/hearsay-tools/squeal/actions/runs/47417164716).

No benchmark comparison is required: this diff changes licensing, build copies, manifests, version constants and tests, without changing store, daemon, scheduler, hook or delivery behavior.

## Verdict

**PASS `0f74f8a0a039fbd7c1bfa5bf4cb404b8c0f3aa79`**.

Zero blocking findings. One plausible test-coverage note and one proven punctuation nit. Pending verification above does not change the review verdict; release still needs passing full-suite CI for its exact release commit.

## Blockers

None. Independent bundle and upstream-package inspection found no missing component or substantive license text in the candidate's stated scope.

## Should-fix notes

### S1. Plausible: future harness-specific dependencies can escape the notice test

Location: `test/harness/license-notices.test.ts:42`, called at line 109.

The test claims to list every bundled dependency, but derives its package set only from `bundleOptions(CLAUDE_CODE_PLUGIN, ...)`. A future dependency imported only by Pi's extension, Codex's runtime entry, Antigravity's entries or OpenCode's separate plugin bundle could be shipped without a notice while this test stays green.

This does not block this candidate. An independent probe of all five configurations plus OpenCode's separate plugin bundle found exactly the same nine npm packages in each main configuration, and none in OpenCode's separate plugin bundle.

One-worker follow-up: collect the union of name/version pairs from all five builds, including both OpenCode configurations, before checking the notices. Keep `write: false`; no full suite is needed to verify that test change.

## Nits

### N1. Proven: smol-toml's disclaimer loses one comma

Location: `THIRD_PARTY_NOTICES:171`, propagated to the five plugin copies.

The installed `smol-toml@1.9.1/LICENSE` says `INCLUDING, BUT NOT LIMITED TO, THE IMPLIED`; the notice says `INCLUDING, BUT NOT LIMITED TO THE IMPLIED`. A whitespace-normalized full-text comparison differs only at that comma, and restoring it makes the complete upstream license match.

This is a transcription nit, with no identified change in the disclaimer's meaning. Preserve the upstream text verbatim by restoring the comma in the root notice and rebuilding the five plugin copies and Codex runtime manifest. The test currently checks component headers, so it does not detect this textual difference.

## What fits

- Root `LICENSE` matches the canonical [Apache-2.0 text](https://www.apache.org/licenses/LICENSE-2.0.txt) after whitespace normalization, verified by a Python `urllib.request` comparison. The root and licensed plugin manifests declare `Apache-2.0`, and README links resolve to the added files.
- An independent `node --import tsx --input-type=module` probe called esbuild with each harness's options, `write: false` and `metafile: true`, then walked every `node_modules` input to its owning package manifest. Claude Code, Codex runtime, Pi, Antigravity and OpenCode's bridge each yielded the following set. OpenCode's separate plugin bundle yielded no npm dependencies.

| Bundled package | Version | License |
| --- | --- | --- |
| acorn | 8.19.0 | MIT |
| chokidar | 5.0.0 | MIT |
| enhanced-resolve | 5.26.0 | MIT |
| es-module-lexer | 3.0.3 | MIT |
| graceful-fs | 4.2.11 | ISC |
| readdirp | 5.1.1 | MIT |
| smol-toml | 1.9.1 | BSD-3-Clause |
| tapable | 2.3.3 | MIT |
| web-tree-sitter | 0.27.1 | MIT |

- Every package/version has a notice. Each installed package's complete license text is present after whitespace normalization, except the single comma in N1. `web-tree-sitter`'s notice covers its bundled JavaScript and copied runtime WASM. `vitest` and `@parcel/watcher` are external in the build options, so they are not missing bundled dependencies.
- A Python `urllib.request`/`tarfile` probe fetched the exact published grammar tarballs named in the two vendoring READMEs. Both complete upstream MIT licenses occur in the notices. Both vendored WASM files match the tarball bytes, with SHA-256 `16108b50df4ee9a30168794252ab55e7c93bfc5765d7fa0aa3e335752c515f47` for `tree-sitter-python@0.25.0` and `79e5da75ea62855a0cd67177685f0164eac87d5f630b3cbe1e0a099751ad30f8` for `tree-sitter-typescript@0.23.2`.
- All five plugin configurations include `LICENSE_COPIES`. Their actual build entry points call the copy operation. All ten committed license/notice copies are byte-identical to their root source, checked independently with `Buffer.equals` and by the clean rebuild.
- Codex's `GENERATED` list includes the two added files. `validateRuntimeTree('plugins/codex-runtime', { expectedVersion: '0.1.752' })` succeeds and lists both files with matching hashes. Its release packager reads the committed whole runtime tree, so these copies also enter the release artifact.
- Both CI drift commands include `plugins/*/LICENSE` and `plugins/*/THIRD_PARTY_NOTICES`; the following whole-plugin status check also detects missing committed outputs. The root package's publish allowlist includes the notices; package managers include `LICENSE` automatically.
- The version check confirms the patch raise and unchanged fixed-adapter version. Rebuilding reproduces committed bundle version constants, plugin versions, install version and the runtime manifest. The added notices do not change validation-state provenance or delivery contracts.

## Inputs for the coordinator

No repair wave is required for this candidate. S1 and N1 are optional, bounded follow-ups. Preserve the existing order for a notice edit: update the root notice, copy it through the five plugin builds, then generate Codex's runtime manifest over the copied files. Keep `plugins/codex` outside that routine build.

Before release, read the final result of candidate CI run `47417164716`; this review does not certify its still-running full suite. If the release commit differs, obtain the exact release commit's CI evidence under `docs/process.md`.
