# Wave 44: composable GitHub Actions

Use `/worker`. Five parallel slices. Read spec 018 D45-D48 (including the shared rules in D45), D20, D38-D39, D42 and `research/github-action-scope.md`. Use the exact names there. Own only the named files. No changes to the existing `ci/`, CLI, workflows, bundles, dependencies, frozen surfaces or other rows. Contact the parent for a contract change. The project already has `test/ci-action/workflow-yaml.ts`. Keep the implementation and proof small. No nested real recordings in the suite (018-103). Test with a stub where needed, do not access credentials or publish. No full suite, no build. Use Squeal and verify targeted tests also on Node 22.19. Commit your changes and report commands, results and any decisions.

## 018-112

Create `select/action.yml` and helpers in `select/`, `test/ci-action/select-action.test.ts`. Start with the D38 outputs. Prove the actual invocation and upload, default flags, fixed and dynamic sharding, empty and full fallback plans, usage errors. No flags beyond D45.

## 018-113

Create `record/action.yml` and helpers in `record/`, `test/ci-action/record-action.test.ts`. Start with passing the quoted command as one argument. Prove all three modes, valid index and total, quotes and pipefail, exit preservation, lost or stale plan and artifact naming. Prefer a tiny node snippet for reading JSON. Use D46, not a second selection algorithm.

## 018-114

Create `export/action.yml` and helpers in `export/`, `test/ci-action/export-action.test.ts`. Start at D47's pattern. Verify merged parts path and matching output filename, empty and failed downloads, warning-only refusal with no fresh result. Keep it a thin adapter.

## 018-115

Create `publish/action.yml` and helpers in `publish/`, `test/ci-action/publish-action.test.ts`. Start at D48's event guard. Prove trusted event, wrong checkout, PR and target refusal, missing download, and keep forwarding. Stub the publish call, no write. No manual token plumbing.

## 018-116

Own `README.md` and `test/ci-action/action-recipes.test.ts` only. Add concise, tested, copyable examples for both paths, linking from Results from CI without breaking existing recipe tests. Explicitly show selected Vitest with D38 guard, full recording with no shard, then export and trusted publish with only the latter job write-enabled. Test the handoff contract across job boundaries. Keep existing CLI recipes. No repo workflow changes.

## 018-116 integration: combined handoff test

Use `/worker`. Repair the failing `action-recipes.test.ts` artifact-name assertion on the combined tree: record and publish build names in scripts, not the YAML. Exercise the actual handoff (select to record, full record to export to publish, stub CLI and artifacts) instead of checking strings. Remove the skip. The four test files built parallel copies of the same step runner. Consolidate them into one small test helper where it reduces code, using `checkout.ts`, `recipes-kit.ts` and `workflow-yaml.ts`. Preserve behavioral coverage and rejection tests. Own only the five new test files and any needed new helper under `test/ci-action/`. No changes to product scripts, config, README or other files. Confirm the actions work as written or report a concrete break. No real publishing, nested real recording, build, full suite or push. Verify per the common rules above. Commit.
