# Wave 41 review

## Verdict and verification

**FAIL** at `75b4ad1a5e70f521a1b128239ac3010993654238` (`cand/0.1.747`). **B1 S0 N1**: one proven product blocker, no should-fix findings, one proven board-state nit.

Reviewed range: `95452e55f9fe8e160c18b463289609ae0b45a7df..75b4ad1a5e70f521a1b128239ac3010993654238`. `git rev-parse HEAD` returned the requested candidate. `origin/main` was the base above. The review began on a clean tree. Inputs: process, vision, styleguide, board, spec 005 D3, its amendment log, and `tasks/wave-41.md`. No product files were edited.

Heavy verification ran in a fresh boat.dev sandbox, `bx_92zbwqdc`, on a clean copy of the exact candidate. Git objects preserved the exact candidate and base identities. Release-tag history through `squeal--v0.1.744` was supplied for the key-format comparison. Toolchain: pnpm `12.15.0`, Node `26.13.0` and `22.19.0`. No local full suite was run.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0 in the review worktree and boat sandbox on Node 26; lockfile unchanged. |
| `pnpm run check:version 95452e55f9 HEAD` | Exit 0: `version bump: 0.1.746 -> 0.1.747, ok`; `adapter version: 1.0.4 -> 1.0.4, ok`. |
| `pnpm run check:board` | Exit 0: `board: 153 files, 323 open and Triage rows, ok`. This checks layout, not the N1 state drift. |
| `pnpm run check:private` | Exit 0: `private: 211437 added lines in 76 files over 95452e55f9fe8e160c18b463289609ae0b45a7df, ok`. The local private denylist was absent and that rule was skipped with its warning. Exact-candidate Private material CI passed with its configured environment. |
| `pnpm run lint` | Exit 0 on Node 26 and 22.19. Three existing warnings and two informational diagnostics in unchanged test files; no fixes applied. |
| `pnpm run typecheck` | Exit 0 on Node 26 and 22.19. |
| `pnpm run build` | Exit 0 on Node 26 and 22.19. `git diff --exit-code` exited 0 on each; `git ls-files --others --exclude-standard plugins` and final `git status --short` printed nothing. Bundles reproduce cleanly. |
| Targeted Vitest commands below | Final results: **32 files, 337 tests passed on each Node version**, including all of `test/cli/setup/`, the changed tests, packaging/skill tests and the key-format guard. |

The version, board and private guards also passed on Node 22.19, with the same local-denylist limitation. The targeted command was:

```sh
pnpm exec vitest run --maxWorkers=2 \
  test/cli/setup \
  test/cli/checks.test.ts \
  test/scheduler/unmatched-notes.test.ts \
  test/harness/setup-skill.test.ts \
  test/harness/skill-pools.test.ts \
  test/harness/codex/packaging/skill-description.test.ts \
  test/harness/antigravity/plugin-schema.test.ts \
  test/keys/key-format.test.ts \
  test/version-sensitive.test.ts
```

On Node 26 this first returned `30 passed` test files, `321 passed` tests, and one failed setup with 12 skipped tests. Node 22.19 returned the same counts. The failed setup was solely `key-format.test.ts`: the sandbox initially lacked a release tag, so `lastRelease()` could not compare against an ancestor. After supplying the genuine history/tag, `pnpm exec vitest run test/keys/key-format.test.ts --maxWorkers=2` passed **1 file, 12 tests**, exit 0 on each Node version. This was an environment repair, with no candidate edits. The initial runs took 44.21 s and 27.16 s; the key-format reruns took 3.22 s and 3.21 s.

The extra boundary check, `pnpm exec vitest run test/scheduler/declared-inputs.test.ts --maxWorkers=2`, passed **1 file, 4 tests** on each Node version (5.72 s and 5.96 s). It exercises unmatched notes at baseline, policy reload, and restart without duplicate notes. The explicit independent runs satisfy this review's Node-floor gate; Squeal's inherited results alone do not prove that floor.

Squeal evidence used the session's absolute launcher, abbreviated here as `squeal`:

```text
$ squeal checks
squeal.config.json has no checks key; these are the default checks.
tests: after each edit
Squeal does not cover typecheck, build, or the excluded test/e2e/** files.
```

The initial source-path wait selected 1542 files: 1405 current/pass and 137 unknown, exit 3. The final targeted wait was:

```sh
squeal status --wait 60000 \
  test/cli/checks.test.ts test/cli/setup/jest.test.ts \
  test/cli/setup/plan.test.ts test/cli/setup/pytest-seed.test.ts \
  test/cli/setup/setup-flow.test.ts test/harness/setup-skill.test.ts \
  test/scheduler/unmatched-notes.test.ts
```

```text
Revision: 0
Named test files at revision 0: no known failures; 7 test files, each with a current result, after 4.7 s.
Worktree: known failures 0; not current: 78 of 2617 test files (78 unknown).
Nothing left runs by itself; waiting again changes nothing.
```

Exit 0 for the named files. The 78 unknown files are unverified coverage, not a full-suite pass or a finding against the wave.

CI for the exact reviewed SHA:

- [Private material, run 47343596937](https://github.com/hearsay-tools/squeal/actions/runs/47343596937): **success**.
- [CI, run 47343597080](https://github.com/hearsay-tools/squeal/actions/runs/47343597080): **in progress** at inspection. Node 26 version-sensitive, Node 24 lint/typecheck/version-sensitive, and Node 22 shards 2/6, 3/6, 4/6 and 5/6 passed. Node 22 shards 1/6 and 6/6 were running. Full-suite evidence remains unverified; release still needs a passing full suite at its exact commit.

`git diff --check 95452e55f9..75b4ad1a5e` reports one generated dependency-comment trailing space in each of the five rebuilt CLI bundles, at line 69617. The deterministic rebuild preserves it; this is not a handwritten-code defect. No benchmark comparison was linked in the Wave 41 brief or board notes. Because `bootstrap.ts`, `revision.ts` and `notes.ts` change scheduler behavior, process step 6c calls for an area comparison. Its absence is **unverified performance evidence**, not a blocker or a finding against the wave; the reviewer did not start an unrelated benchmark run.

## Blockers

### B1, proven: Jest counts are added as if every selected file were a distinct path

**Location:** `src/cli/setup/runners.ts:188` and `:195`; identities are discarded in `src/cli/setup/jest.ts:65` and `src/cli/jest-seed.ts:128`.

`warmupOf` correctly adds one run for every Jest project/file, but also adds that run count to the distinct path count. Two Jest projects can select the same path; so can Jest and another runner. `Warmup.paths` explicitly promises "The distinct test-file paths among them" (`plan.ts:266`). This is a new false fact in the machine-readable plan, and can become a false path count in text output. Spec 005 D3 requires the plan to count the warm-up as the daemon does; the styleguide requires recording a fact where it is known instead of inferring it from something that does not prove it. Row 005-152's brief specifically asks to keep the Jest file paths available for plan counting.

An independent throwaway Git repository with real Jest 30 reproduced this through `buildPlan` and `formatPlan`, without mocking their dependencies. Fixture configuration:

```js
// jest.config.cjs
module.exports = { projects: [
  { displayName: 'one', testMatch: ['<rootDir>/shared.test.js'] },
  { displayName: 'two', testMatch: ['<rootDir>/shared.test.js'] }
] };
```

```json
{
  "jest": [
    { "name": "one", "config": "jest.config.cjs", "project": "one" },
    { "name": "two", "config": "jest.config.cjs", "project": "two" }
  ],
  "nodeTest": [
    { "name": "node-one", "include": ["shared.test.js"] },
    { "name": "node-two", "include": ["shared.test.js"] }
  ],
  "pytest": []
}
```

There is exactly one physical test path, `shared.test.js`. The file can run in either runner with `const test = globalThis.test ?? require('node:test').test; test('works', () => {});`. Both Jest projects report `testFiles: 1`. Actual plan output:

```text
warmup: { source: "default", testFiles: 4, paths: 3, withoutCurrentResult: 4 }
Warm-up: runs all 4 test files, one run per project and file (3 paths), 4 without a current result (estimated: no daemon has listed them)
```

Expected: four project/file runs, **one** distinct path. Removing the two node:test entries still yields `testFiles: 2, paths: 2`, instead of `paths: 1`. The regression is in the new `paths + jest` expression, not a pre-existing runner listing defect. The scratch repository was removed; no probe entered the candidate.

**One-worker repair:** preserve worktree-relative paths from the existing bounded Jest reads through the seed/declared-project plan path. Keep summing each project's count for `testFiles` and `withoutCurrentResult`, but compute `paths` from the union of the actual Jest, Vitest, node:test and pytest paths. Retain the authoritative store branch. Do not write counts or paths into `squeal.config.json`. Use the same retained identities for the brief's plan universe where applicable, rather than doing another config read. Add regressions for overlapping declared and seeded Jest projects and overlap with another runner: four runs/one path in the fixture above, two runs/one path for Jest alone. Preserve the existing empty-project and unreadable-count behavior.

## Should-fix

None.

## Nits

### N1, proven: the board still calls the integrated implementation workers running

**Location:** `docs/board/active/005-agent-adoption.md:51`, `:52`, `:53`.

All three rows still say `running`, although their implementations are in the review candidate. Process step 5 requires completed rows to move verbatim to the archive. The coordinator should record this review and the B1 repair state, then archive completed rows with the landing and final review/CI evidence. This does not block the product judgment. The reviewer made no board edits.

## What fits

- Jest's new `listed` filtering agrees with the adapter: worktree boundary, cwd-relative include/exclude and sorted worktree-relative paths. Counts remain absent after a missing install or failed read and include zero after a successful empty read. Declared-project reads retain the four-process pool and 60 s per-read bound. Seed writes explicitly project only `name`, `config`, `project` and `cwd`, so `testFiles` never enters policy JSON. Existing seeded/declared/inline-Jest tests pass on both Node versions. B1 concerns retaining the path identities after this correct filtering.
- Pytest seeded excludes use stable first-occurrence deduplication. The default and `norecursedirs` duplicate is covered without changing discovery semantics.
- Both container displays use the actual consent implementation: repository path before remote URL, enabled flag and target membership. Setup uses `options.env`, checks uses `io.env`, and both resolve the common Git directory. They read files without spawning Docker. Partial/all/no consent and absent declarations are covered. Setup keeps consent informational, and its test proves an unallowed target alone does not fail `--check`.
- Installed lint filtering follows the requested fallback: when a group's configured tools include an installed tool, it names only installed tools as active and annotates missing ones; when none is installed it preserves policy-only text. Default and explicit lint groups are covered.
- `unlistedProjectDirs` normalizes configured cwd values, infers the Jest config directory when cwd is absent, excludes root projects and uses a slash boundary. Both baseline and policy reload pass it to `unmatchedInputNotes`. Suppression applies only to test-key globs under an unlisted directory; dead keys elsewhere and unmatched input-file globs keep their notes. Existing scheduler boundary tests and the new mixed-runner note tests pass.
- `showChanges` scopes both tracked diff commands and untracked status to the same managed set, including gates. Unrelated tracked build state and an untracked note are excluded by the new end-to-end CLI test. Instruction diffs and commit advice remain.
- The four policy mirrors are byte-identical (SHA-256 `8192be3fc703a98deab837c3ce17df5e2ec5b5dbab51384678c6da8d44377d15`). Container claims match `manager.ts`, `docker.ts`, `runner.ts` and consent source: same-path mounts, read-only bundle, per-project cwd, no pull/build and network-only placeholder expansion. The text correctly corrects the brief's `--workdir` assumption: the current implementation only includes `workdir` in the launch stamp and passes no such Docker flag. No container behavior was changed here.
- Pytest config/venv keying is in `adapter-environment.ts`; Python observation records imported modules rather than arbitrary data-file reads. Jest environment keying includes its config evaluation dependencies, preset and transform config files. The new documentation correctly avoids declaring those config files unobserved by the key. Neither runner has a `prepare` field. `coverageOn` and `gate/with-stores.ts` confirm the documented stored-result fallback when coverage or complexity is off; pytest/Jest take no V8 coverage.
- All three runtime setup skills are byte-identical (SHA-256 `19a6e7e3cd3f5ec1a6dd17c9325186dfb9994b0346fc7552880bd1ee55d5f69c`), **4932 characters**, and retain the exact description. They inspect Docker/Compose and suite prerequisites, preserve uncovered gates, use `:(glob)` for authored globs and request live smoke verification with honest unresolved results. Their tests and fixed-bridge description packaging tests pass.
- `git diff --name-only 95452e55f9..75b4ad1a5e -- plugins/codex/seed plugins/codex/skills/setup/SKILL.md` printed nothing. Frozen seed and fixed setup bridge are untouched. Root version and install pin are both `0.1.747`; the key-format guard passes unchanged.

## Inputs for the repair and next review

Dispatch B1 as one bounded repair of Jest plan data flow and warm-up path counting, with its tests. Reuse the existing read results; retain the bounded reader and store authority. Keep all seed JSON fields, container consent behavior, lint fallbacks, notes suppression, runtime mirror equality and frozen Codex boundaries intact. Rebuild and raise the candidate version as repository policy requires, then submit B1 plus that delta for narrow re-review. Finish observing candidate CI, resolve actual failures and attach the exact-SHA result before release. Supply or explicitly account for the missing scheduler-area benchmark evidence and update the board as in N1. The coordinator's three-project setup trial remains separate from this code review.
