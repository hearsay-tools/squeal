# Wave 39 narrow re-review

## Verification

Candidate: `cand/0.1.745-r2`, `2948945958dd0a0baa88b69eb6df0bf901cfd8fe`.
Repair range: `772dd24fc737144dffe052c5069bc36b7dea4fc9..2948945958dd0a0baa88b69eb6df0bf901cfd8fe`.
Full candidate range: `d10f840dbb6a243861773414f2cfe915ce221bfe..2948945958dd0a0baa88b69eb6df0bf901cfd8fe`.

Bounded by `reviews/wave-39.md` B1–B4, spec 005 D3's 2026-12-04 amendment, and `tasks/wave-39.5.md` row 005-149. Previously settled work stays settled. Inspected the repair diff, its callers and selectors, `plan.ts`'s missing-key logic, both coordinator CI fixes, and generated bundles. No product code changed.

Commands and actual results before writing this file:

| Command | Result |
| --- | --- |
| `git rev-parse HEAD` | `2948945958dd0a0baa88b69eb6df0bf901cfd8fe`, exact match |
| `git status --short` | Empty before verification and after probes and copying back the ignored build output |
| `pnpm install --frozen-lockfile` | Exit 0 locally, lockfile up to date; exit 0 on boat.dev, 325 packages installed with pnpm 12.15.0 |
| `pnpm run lint` | Exit 0 on Node 26.13.0; `Checked 4866 files in 6s. No fixes applied. Found 3 warnings. Found 2 infos.` Diagnostics are outside the repair range. |
| `pnpm run typecheck` | Exit 0 on Node 26.13.0; `tsrs --fast --noEmit` |
| `pnpm run build` | Exit 0 on Node 26.13.0; TypeScript and all five plugin builds completed |
| `git diff --exit-code` and clean-status assertion after build | Exit 0; `BUILD_CLEAN`, no tracked or untracked drift |
| `git diff --check` | Exit 0, no output |
| `pnpm exec tsx /tmp/wave39-r2-probe.mts` | Exit 0; `ALL 16 PROBES PASS v26.13.0` |
| Same independent probe on boat.dev, Node 22.19.0 | Exit 0; `ALL 16 PROBES PASS v22.19.0`; SQLite experimental warning only |
| `node dist/cli/index.js setup --check` in the candidate checkout | Exit 0; `Nothing is outdated.` |

Install, lint, typecheck, build and the explicit Node-floor tests ran on boat.dev sandbox `bx_hjet637b`. Its source came from `git archive` of the exact candidate. Before installing, `git add -f .` / `git write-tree` yielded `c28a83058edafef3ccbccf445c9585b1212c3804`, identical to the candidate's tree. A snapshot commit established the baseline for the clean-build assertions. The ignored `dist/` copied back from that build supplied the live CLI checks. Thus build evidence covers the exact candidate contents, not a dirty approximation.

### Squeal and Node floor

Read the session-pinned Squeal skill and ran its absolute launcher, abbreviated `$SQUEAL` here. `checks` reports default edit-triggered tests and excludes `test/e2e/**`; typecheck/build remain separate. After installing dependencies, two focused waits both exited 0:

```sh
"$SQUEAL" status --wait 60000 \
  test/cli/setup/candidates.test.ts test/cli/setup/exclude-proposal.test.ts \
  test/cli/setup/plan-vitest-list.test.ts test/cli/setup/setup-exclude.test.ts \
  test/cli/warmup.test.ts test/cli/install-sh.test.ts
```

```text
Named test files at revision 0: no known failures; 6 test files, each with a current result, after 36.0 s.
```

```sh
"$SQUEAL" status --wait 60000 \
  test/cli/setup/plan-runners.test.ts test/cli/setup/exclude-bounded.test.ts \
  test/cli/setup/plan.test.ts test/cli/setup/setup-flow.test.ts \
  test/cli/setup/build-outputs.test.ts
```

```text
Named test files at revision 0: no known failures; 5 test files, each with a current result, after 2.4 s.
Worktree: known failures 0; not current: 58 of 2616 test files (58 unknown). Nothing left runs by itself; waiting again changes nothing.
```

The explicit floor gate ran separately on boat.dev, since the current Node 26 Squeal evidence does not establish Node 22.19 compatibility:

```sh
PATH="$HOME/.nvm/versions/node/v22.19.0/bin:$PATH" pnpm exec vitest run --maxWorkers=2 \
  test/cli/setup/candidates.test.ts test/cli/setup/exclude-proposal.test.ts \
  test/cli/setup/plan-vitest-list.test.ts test/cli/setup/setup-exclude.test.ts \
  test/cli/setup/plan-runners.test.ts test/cli/setup/exclude-bounded.test.ts \
  test/cli/setup/plan.test.ts test/cli/install-sh.test.ts test/cli/warmup.test.ts
```

Exit 0: `Test Files 9 passed (9)`, `Tests 99 passed (99)`, duration `64.09s`. This includes the real-daemon warm-up test with the coordinator's corrected tip-line expectation. No local full suite or Squeal full-suite checkpoint was run. The 58 unknown files outside these selections are not claimed as passing.

### Live reference repositories and CI

Ran the candidate's absolute `dist/cli/index.js setup --check` from both reference repositories. Both exited 0 with `Nothing is outdated.` The Squeal reference checkout was at `66ab87cfa20b25d3ff6bfe1f1a723f75c91bfc70` with one dirty entry; Squawk (`~/projects/cezar`) was at `6abbbcd1a020c3e1bcaee71b72099ceb8f7ca8a9` with two. These live observations are useful smoke checks; clean-reference integration evidence is **unverified**, not a finding. Squawk's node:test groups now offer only their nodeTest excludes, without the prior false Vitest attribution.

`gh run list --commit 2948945958dd0a0baa88b69eb6df0bf901cfd8fe --json databaseId,name,status,conclusion` and `gh run view 47297185698 --json headSha,status,conclusion,jobs` establish:

- [Private material 47297185718](https://github.com/hearsay-tools/squeal/actions/runs/47297185718): success.
- [CI 47297185698](https://github.com/hearsay-tools/squeal/actions/runs/47297185698): exact head SHA; Node 26 version-sensitive and Node 24 lint/typecheck/version-sensitive jobs succeeded. All six Node 22 shards remain in progress at the last inspection. Exact-SHA full-suite evidence is **unverified**, not a blocker or a claimed pass.

No benchmark comparison is required: the repair changes setup discovery and planning, not the store, daemon, scheduler, hooks or delivery. Importing the daemon's pure selectors does not change daemon execution.

## Verdict

**PASS. 0 blocking findings; 0 should-fix; 0 nits. B1, B2, B3 and B4 are fixed.**

No new blocker was found in the repair diff. Pending CI does not change this bounded review verdict or satisfy the separate release gate.

## Previously blocking findings

### B1: fixed, verified through public apply

`src/cli/setup/candidates.ts:46` retains `fullUniverse` before filtering checks-owned files. `excludeProposal` receives it at line 97, so ownership removes a candidate without removing the sibling or descendant that bounds an exclude.

Re-ran the prior `squealShaped` counterexample with the manual Vitest group selecting `test/e2e/shipped-*.test.ts`. The plan and public `main(["setup", "--yes", "--no-warmup", "--block", "none", "--harness", "none"], io)` now exclude only `test/e2e/plugin-copy.test.ts`. The original checks group remains unchanged. No `test/e2e/**` is written.

With both top-level files evidenced and a protected `test/e2e/manual/flow.test.ts` descendant, setup writes the two evidenced literal paths only. The descendant remains covered. These assertions also run in the repair's `setup-exclude.test.ts` regressions on the floor.

### B2: fixed, project identity reaches the real selector

`src/cli/setup/repo.ts:176` preserves store identities; its Vitest listing preserves included `(project, path)` entries and counts them at lines 234–251. `candidates.ts:156` uses `resolveGroups` / `selects`, excluding default groups and requiring every known instance of a path to be checks-owned.

Re-ran the real Vitest workspace with projects `e2e` and `unit`, and a manual `runner: "vitest", project: "e2e"` check without `tests`. Source is `vitest`, all three project/file entries survive, `slow.groups` is empty, and `outdated` is empty. The contrary old expectation was replaced by a real workspace regression.

Independent shared-path probes also pass:

- A check for another project with overlapping tests globs does not own the E2E project's files.
- Owning only one of two project instances leaves both shared files as candidates; owning both removes them.
- `tests: []` owns nothing; checks restricted to `plugin-copy.test.ts` leave `shipped-plugin.test.ts` as a candidate.

The repaired facts therefore reach `plan.ts`'s missing-`slow` decision without discarding still-unowned instances.

### B3: fixed, a store label alone no longer proves Vitest membership

`src/cli/setup/candidates.ts:130` attributes entries by source and recorded project. Vitest-list entries are Vitest's; store entries use configured/seeded node:test names and the core `kindOfProject` table. The adapters record these exact project names without a runner prefix. Config/default fallback remains conservative around node:test paths.

Re-ran the original real-store counterexample: `cezarionShaped`, nodeTest project `package`, and one stored `{ project: "package", path: "packages/cezar/test/e2e/update.test.ts" }` row. Actual targets:

```json
[{"runner":"nodeTest","project":"package","glob":"test/e2e/**"}]
```

Adding a genuine Vitest row with project `""` for that same path adds the Vitest target as well. Configured pytest-only and Jest-only store rows independently produce no Vitest target. Both the original and dual-run cases are discriminating repair regressions; the real store, not a synthetic source-label change, supplies their facts.

### B4: fixed, project/file runs stay distinct from paths and current results

`src/cli/setup/repo.ts:255` deduplicates entries by path and project. `src/cli/setup/runners.ts:171` consumes the listing's run count, while the path count remains deduplicated and `current` remains null. Existing store current-result counting is unchanged.

Independent real-Vitest probes on Node 26.13.0 and 22.19.0 returned:

| Listing | Warm-up runs | Paths | Without current result | Default warm-up |
| --- | --- | --- | --- | --- |
| One shared path, two projects | 2 | 1 | 2 | yes |
| 50 shared paths, two projects | 100 | 50 | 100 | yes |
| 51 shared paths, two projects | 102 | 51 | 102 | no |
| 51 shared paths, second project excluded by `TWO` | 51 | 51 | 51 | yes |

The repair tests additionally pin duplicate listing removal and unnamed-project entries. Missing/failed Vitest listing still falls back; the 15-second listing timeout is unchanged.

## Coordinator CI fixes and what fits

- `test/cli/warmup.test.ts:275` now expects the exact new `/squeal:setup` tip after `Nothing to commit.` It retains the preceding no-change assertions and the subsequent current-results check. The real-daemon test passes on Node 22.19.0 and is current in Squeal.
- `install.sh:45` pins `SQUEAL_VERSION=0.1.745`, matching `package.json`. Its sixteen installer tests pass on the floor. No installer behavior beyond the version pin changed.
- All five committed CLI bundles and Codex runtime hash match a clean rebuild from the exact candidate tree. There is no generated drift.
- The repair keeps one shared project/file-facts seam and reuses the actual daemon selector and runner-attribution table. No competing group selector was added.

## Should-fix and nits

None.

## Inputs for the next wave

No repair row is needed from this review. Preserve per-project entries, the full exclusion-bound universe, and the distinction between listing counts and current results in future setup changes. The coordinator still needs passing full-suite CI for the exact release commit before release; this review supplies no substitute for that evidence.
