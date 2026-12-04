# Wave 39 review

## Verification

Candidate: `cand/0.1.745`, `772dd24fc737144dffe052c5069bc36b7dea4fc9`.
Range: `origin/main..772dd24fc737144dffe052c5069bc36b7dea4fc9`; local `origin/main` was `d10f840dbb6a243861773414f2cfe915ce221bfe`.
Reviewed against spec 005 D3's 2026-12-04 amendment and `tasks/wave-39.md`, rows 005-144 through 005-148. No product code changed.

Commands and actual results on the clean candidate, Node `v26.13.0`:

| Command | Result |
| --- | --- |
| `git rev-parse HEAD` | `772dd24fc737144dffe052c5069bc36b7dea4fc9`, exact match |
| `git status --short` | Empty before verification and after build/probes |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 325 packages reused, none downloaded |
| `pnpm run lint` | Exit 0; `Checked 4860 files in 1769ms. No fixes applied. Found 3 warnings. Found 2 infos.` Diagnostics were outside this range. |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit` |
| `pnpm run build` | Exit 0; TypeScript build and all five plugin builds completed |
| `git diff --check` | Exit 0, no output |
| `node dist/cli/index.js setup --check` | Exit 0; `Nothing is outdated.` |
| Candidate's absolute `dist/cli/index.js setup --check`, cwd `~/projects/cezar` (Squawk) | Exit 0; `Nothing is outdated.` This reference checkout was at `6abbbcd1a020c3e1bcaee71b72099ceb8f7ca8a9` with two dirty entries. Its clean-checkout integration result is **unverified**, not a finding. |
| `pnpm exec tsx /tmp/wave39-review-probe.mts` | Exit 0; B1's public setup path wrote the overbroad exclude, reproduced below |
| `pnpm exec tsx /tmp/wave39-project-probe.mts` | Exit 0; real Vitest listing and real store probes produced B2, B3 and B4 below |
| `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec tsx /tmp/wave39-project-probe.mts` | Exit 0; same B2/B3/B4 output on the Node floor; SQLite experimental warning only |

Both scratch scripts imported candidate sources and existing fixture helpers, created disposable repositories, and called `cleanupFixtures()` in `finally`. They did not alter candidate files. The reproductions below specify their inputs and discriminating output; they ran on the clean candidate before this findings file was written.

### Squeal and CI

Read the session-pinned Squeal skill and ran its absolute launcher, shown here as `$SQUEAL` to avoid recording a home path. `checks` reports default `tests`, after each edit, 2616 test files. It excludes `test/e2e/**` and does not cover typecheck/build. No full-suite run or checkpoint requested.

The initial source-path wait timed out, exit 3: at least 375 selected files, 21 current passes and 354 unknown. This was incomplete evidence. Narrowed to relevant test-file paths and waited again:

```sh
"$SQUEAL" status --wait 60000 \
  test/cli/setup/plan-vitest-list.test.ts test/cli/setup/lint.test.ts \
  test/cli/setup/candidates.test.ts test/cli/setup/exclude-bounded.test.ts \
  test/cli/setup/exclude-proposal.test.ts test/cli/setup/build-outputs.test.ts \
  test/cli/setup/plan.test.ts test/cli/setup/setup-flow.test.ts \
  test/cli/setup/pytest.test.ts test/cli/setup/jest.test.ts \
  test/harness/setup-skill.test.ts
```

First narrow wait: exit 3, 3 current passes, 7 unknown, 1 pending. Repeated wait: exit 0:

```text
Named test files at revision 0: no known failures; 11 test files, each with a current result, after 3.1 s.
Worktree: known failures 0; not current: 533 of 2616 test files (4 running, 6 queued, 523 unknown)
```

Also read:

```sh
"$SQUEAL" status --wait 60000 \
  test/cli/setup/init-flags.test.ts test/harness/init.test.ts \
  test/cli/codex.test.ts test/cli/antigravity-init.test.ts \
  test/cli/init-node-test.test.ts test/cli/setup/plan-runners.test.ts \
  test/cli/setup/setup-exclude.test.ts test/harness/antigravity/plugin-schema.test.ts
```

Exit 0:

```text
Named test files at revision 0: no known failures; 8 test files, each with a current result, after 2.7 s.
Worktree: known failures 0; not current: 529 of 2616 test files (4 running, 2 queued, 523 unknown)
```

These are affected checks, not a full-suite pass. Results outside these selections remain incomplete.

`gh run list --commit 772dd24fc737144dffe052c5069bc36b7dea4fc9 --json databaseId,name,status,conclusion` and `gh run view 47290699935 --json jobs` showed:

- [Private material 47290699876](https://github.com/hearsay-tools/squeal/actions/runs/47290699876): success.
- [CI 47290699935](https://github.com/hearsay-tools/squeal/actions/runs/47290699935): in progress. Node 22's six shards, Node 26 version-sensitive, and Node 24 lint/typecheck/version-sensitive were still running. Full-suite evidence is **unverified** at filing, not a finding.

No benchmark comparison is required for these setup/init/build-copy changes: they alter no store, daemon, scheduler, hook or delivery mechanism. Generated hook changes are the version substitution; the rebuild left no drift.

## Verdict

**FAIL. 4 proven blocking findings; 0 should-fix; 0 nits.**

The blockers are behavior and spec failures demonstrated independently of the passing existing tests. Unavailable or incomplete verification above does not contribute to FAIL.

## Blockers

### B1. Proven: filtering checks-owned files broadens an exclude onto those same files

Location: `src/cli/setup/candidates.ts:40`, `:43`, `:93`; exclusion bound at `:166`.

D3, Slow tests and build-output tests: a suite that prepares itself from sources stays a slow candidate; exclude proposals require build-output evidence. The 2026-12-04 amendment also says files owned by `checks` are not proposed as slow candidates. Removing them from candidate discovery must preserve their configured coverage.

Reproduce with the existing `squealShaped` fixture, replacing only its config:

```ts
const root = squealShaped({
  "squeal.config.json": json({
    checks: [{
      name: "manual-e2e", runner: "vitest", at: "manual",
      tests: ["test/e2e/shipped-*.test.ts"],
    }],
  }),
});
const plan = await buildPlan(root, { env: harnessEnv() });
```

`plugin-copy.test.ts` names the committed build output. `shipped-plugin.test.ts` has no qualifying build-output evidence and belongs to the manual group. Actual:

```json
{"files":["test/e2e/plugin-copy.test.ts"],"exclude":{"globs":["test/e2e/**"],"into":[{"runner":"vitest","glob":"test/e2e/**"}],"kept":[]}}
```

Then, using `capture(root)`, `main(["setup", "--yes", "--no-warmup", "--block", "none", "--harness", "none"], io)` exits 0 and prints:

```text
exclude (default, --yes)
squeal init: added test/e2e/** to vitest.exclude in squeal.config.json
```

The resulting config retains the manual group but adds `vitest.exclude: ["test/e2e/**"]`. Both files disappear from Vitest coverage, including the manual group's file. This also turns a partial exclude, which must default to keep, into an apparent full exclude that defaults to exclude.

Cause: the same filtered `universe` serves candidate discovery and the safety bound for directory globs. `every(evidenced)` no longer sees the protected sibling. The new `candidates.test.ts:137` case checks only remaining candidate files, not its exclude.

**One-worker fix:** keep the full runner file universe for exclusion bounds; filter checks-owned files only from candidate selection. Propose the literal evidenced file here. Extend this fixture through public setup defaults and assert the checks-owned sibling remains covered. Cover a protected descendant as well.

### B2. Proven: a valid project-only Vitest check is treated as owning nothing

Location: `src/cli/setup/candidates.ts:132`; project/file association discarded at `src/cli/setup/repo.ts:215`. New contrary assertion: `test/cli/setup/candidates.test.ts:147`.

D3's amendment: “test files already owned by a `checks` group in `policy.checks` are not proposed as `slow.include` candidates or flagged as missing `"slow"`.” Row 005-146's brief explicitly includes groups whose `tests` is omitted.

Probe: `squealShaped` with a real installed Vitest (symlink the candidate's `node_modules`), config:

```json
{"checks":[{"name":"manual-e2e","runner":"vitest","project":"e2e","at":"manual"}]}
```

Real `vitest.config.ts`:

```ts
export default { test: { projects: [
  { test: { name: "e2e", include: ["test/e2e/*.test.ts"] } },
  { test: { name: "unit", include: ["test/cli/*.test.ts"] } },
] } };
```

`readRepoFacts` reports `source: "vitest"`, projects `["e2e", "unit"]`, and all three expected files. Yet `buildPlan` still returns both E2E files in `slow.groups`, and:

```json
{"outdated":["squeal.config.json has no \"slow\" key"]}
```

There is no unknown project in this reproduction. The core's check selector (`src/core/daemon/check-groups.ts:166`) owns those files by runner and project without requiring `tests`. Setup's new branch deliberately returns no owner. With a wholly evidenced group this can also offer exclusion of an already configured manual suite.

**One-worker fix:** carry the Vitest listing's project/file association into setup facts and apply the actual group selector, including `project` with or without `tests`. Preserve store project identities too. Replace the contrary unit expectation with a real workspace test: project-only ownership yields no slow group or missing slow key. A group for another project with overlapping path globs must not claim this project's files.

### B3. Proven: `source: "store"` is falsely taken as proof of Vitest ownership

Location: new `src/cli/setup/candidates.ts:100` and `:112`; its input at `src/cli/setup/repo.ts:155` unions all runner projects.

D3's amendment: “`nodeTest` project files are never classified as Vitest files.” The row 005-146 brief mistakenly permits `source === "store"` as if it were a Vitest listing; the implementation follows that shortcut, but it does not meet the spec goal. The newly added dual-listing test also asserts this shortcut without supplying genuine Vitest provenance.

Probe: `cezarionShaped` with this config:

```json
{"nodeTest":[{"name":"package","cwd":"packages/cezar","include":["test/e2e/*.test.ts"]}]}
```

Open its real store using `openStore(join(root, ".git"), { busyTimeoutMs: 10000 })` and insert exactly one test-file key:

```ts
store.testFileKeys.upsertMany([{
  worktreeId: worktreeIdFor(root),
  testFile: { project: "package", path: "packages/cezar/test/e2e/update.test.ts" },
  key: "key-1", revision: 1, pending: null,
}]);
store.close();
```

No Vitest project listed this file. `readRepoFacts` returns:

```json
{"source":"store","paths":["packages/cezar/test/e2e/update.test.ts"],"current":0,"runs":1}
```

Actual exclude targets:

```json
[{"runner":"vitest","glob":"packages/cezar/test/e2e/**"},{"runner":"nodeTest","project":"package","glob":"test/e2e/**"}]
```

The first target is false. Once a daemon has listed a node:test file, the new safeguard no longer protects it. The live Squawk plan also offered `vitest.exclude` for node:test unit groups, but the isolated store reproduction is the evidence for this finding.

**One-worker fix:** distinguish store rows by their recorded project and corresponding runner before deciding Vitest membership. Retain the proven dual-run case only when actual Vitest and node:test rows both exist. Test a genuine store containing only a node:test row, not a synthetic change of `source` on a path list. This can share B2's facts repair without changing the store schema.

### B4. Proven: real Vitest discovery undercounts runs for a file in multiple projects

Location: new `src/cli/setup/repo.ts:221`, `:229`; consumed by `src/cli/setup/runners.ts:170`.

D3 step 2: “The warm-up counts one run per project and test file, as the daemon runs them.”

Probe: fresh `squealShaped`, empty config, real installed Vitest, with both projects selecting the same single file:

```ts
export default { test: { projects: [
  { test: { name: "one", include: ["test/cli/*.test.ts"] } },
  { test: { name: "two", include: ["test/cli/*.test.ts"] } },
] } };
```

Actual:

```json
{"listing":{"source":"vitest","paths":["test/cli/main.test.ts"],"projects":["one","two"],"current":null,"runs":null},"warmup":{"source":"vitest","testFiles":1,"paths":1,"withoutCurrentResult":1}}
```

There are two project/file runs, one path. The new listing discards the per-project entries and returns `runs: null`; the warm-up reader counts deduplicated paths. Its accurate-listing wording now presents an undercount as a fact. At the 100-run boundary this also defeats the new safer warm-up default: 51 shared paths across two projects produce 102 runs but count as 51.

**One-worker fix:** preserve/count distinct included `(projectName, path)` entries while separately deduplicating `paths`, and have non-store `warmupOf` consume that run count. Add the real two-project fixture and a boundary test with 102 runs/51 paths. Share the listing-data change with B2 to avoid conflicting ownership.

## Should-fix

None.

## Nits

None.

## What fits

- Exact candidate verified; install, lint, typecheck and build succeeded with no committed bundle drift.
- Minimal init config is shared by Claude Code, Codex and Antigravity; the empty-inputs upgrade preserves refusal of non-empty arrays.
- Actual Vitest workspace listing discovers non-default E2E filenames and constant-config exclusions; the relevant new tests are current. Policy path exclusions and simple project-name patterns are applied before returning facts. Missing/failed listing retains the documented fallback.
- Fixture/docs seeder skips and explicit pytest/Jest empty-array opt-outs are implemented. Comment-only and arbitrary ignored-directory build-output evidence is rejected in the targeted current tests.
- `checks` groups with matching `tests` globs are removed from candidate selection, subject to B1/B2/B3. Dead `checks[].tests` globs are reported.
- The isolated new safe-default tests are current: existing Squeal mentions default to no block, partial excludes default to keep, and more than 100 counted uncached runs default to no warm-up. B1/B4 are defects in the facts those defaults consume.
- All three setup skill copies match; Antigravity's build copies the setup skill unchanged. The source is 4673 bytes. It delegates mechanical wiring to CLI, authors minimal config, reads policy, handles `runtimeFiles`, verifies, and never stages or commits. The setup-skill and plugin-schema checks are current.

## Inputs for the fix wave

1. Fix B2/B3/B4 at the shared facts seam first: preserve `(runner, project, path)` evidence and per-project run counts at discovery, then consume that evidence in candidate ownership and warm-up. A source label alone cannot prove runner membership. Keep missing-binary/list-failure fallback and the 15000 ms listing timeout; no new listing or full suite is needed to classify stored rows.
2. Fix B1 using the complete file universe, even when candidate selection omits checks-owned files. Do not repair it by disabling check ownership or changing the new keep default. Exclusion globs must be bounded against all files they will remove.
3. Keep the existing shared-store current-result count semantics. A Vitest CLI listing proves what would run, not that any result is current. Do not assign current passes from listing output.
4. Add discriminating regressions for B1 through the public apply path, B2 with a real project-only workspace, B3 with genuine store rows, and B4 with shared paths in two real projects. Update the tests that currently bless the false project/store assumptions. Target these tests through Squeal; no full suite for the repair review.
5. Coordinator rebuilds bundles, raises the candidate version as required, and supplies exact-SHA CI. This FAIL neither authorizes landing nor replaces the passing full-suite CI required for release.
