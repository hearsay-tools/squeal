# Wave 41 narrow re-review

## Verdict and verification

**PASS** at `a605f7c72a703fac0149bd973c260f5c19ff99d0` (`cand/0.1.748`). **B0 S0 N0**. Prior B1 and N1 are resolved. No new findings.

`git rev-parse HEAD` returned the requested candidate; `git rev-parse origin/main` returned `3cde06ff92897fdf0120eee16f53cca8add458bc` (0.1.747). The review began on a clean tree. This re-review is bounded by `reviews/wave-41.md`: the repair commits `c9c7832ca0` and `4ca902d647`, the subsequent version/build/board/status changes, and the rebase of the reviewed `75b4ad1a5e` over 0.1.747. Inputs include spec 005 D3, its status amendments and Wave 41 brief, row 005-155, spec 028 D5.3, and the Jest implementation. No product edits were made.

Heavy verification ran in a fresh boat.dev sandbox, `bx_x55kynfq`, with the exact candidate's Git objects and clean tracked tree. The genuine `squeal--v0.1.744` tag, release tree and intervening commit ancestry were supplied for the key-format guard. Toolchain: pnpm 12.15.0, Node 26.13.0 and 22.19.0. No local full suite was run.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0 in the review worktree and sandbox. No lockfile change. |
| `pnpm run check:version origin/main` | Exit 0 on both Node versions: `version bump: 0.1.747 -> 0.1.748, ok`; `adapter version: 1.0.4 -> 1.0.4, ok`. |
| `pnpm run check:board` | Exit 0 on both: `board: 153 files, 324 open and Triage rows, ok`. Row states were also read separately for N1. |
| `pnpm run check:private origin/main` | Exit 0 on both: `private: 211937 added lines in 78 files over origin/main, ok`. The local denylist was empty, with the explicit skipped-rule warning. Exact-candidate Private material CI passed. |
| `pnpm run lint` | Exit 0 on both. Three existing warnings and two informational diagnostics in unchanged tests; no fixes applied. |
| `pnpm run typecheck` | Exit 0 on both. |
| `pnpm run build` | Exit 0 on both. `git diff --exit-code` exited 0 after each build; `git ls-files --others --exclude-standard plugins` and final `git status --porcelain` were empty. The committed 0.1.748 bundles reproduce. |
| Targeted Vitest command below | Exit 0 on each: **33 files, 347 tests passed**. Node 26: 25.74 s; Node 22.19: 23.20 s. |
| Pre-repair regression command below | Exit 1 on each: **4 failed, 20 skipped**. Every selected failure was the intended warm-up path count or missing Jest test-universe assertion. |
| `git diff --check 3cde06ff92..HEAD -- src test 'plugins/*/skills/**' docs/board/active/005-agent-adoption.md docs/specifications/005-agent-adoption/status.md` | Exit 0. |

The targeted command, run once per Node version on the clean candidate:

```sh
pnpm exec vitest run --maxWorkers=2 \
  test/cli/setup \
  test/cli/checks.test.ts \
  test/scheduler/unmatched-notes.test.ts \
  test/scheduler/declared-inputs.test.ts \
  test/harness/setup-skill.test.ts \
  test/harness/skill-pools.test.ts \
  test/harness/skill-remote-defaults.test.ts \
  test/harness/codex/packaging/skill-description.test.ts \
  test/harness/antigravity/plugin-schema.test.ts \
  test/keys/key-format.test.ts \
  test/version-sensitive.test.ts
```

For the red proof, a separate sandbox checkout used the exact pre-repair source at `6625ad58340242262ed6a3e94a5824724272a208` (`c9c7832ca0^`), with only the candidate's `test/cli/setup/plan.test.ts` overlaid. The candidate checkout stayed clean. On each Node version:

```sh
pnpm exec vitest run --maxWorkers=2 \
  test/cli/setup/plan.test.ts -t 'Jest paths counted once'
```

Actual failures: Jest plus node:test reported `testFiles: 4, paths: 3` instead of `4, 1`; both declared and seeded Jest-only cases reported `testFiles: 2, paths: 2` instead of `2, 1`; the Jest-only `checks/*.check.js` slow/input glob was falsely reported to select no test file. All four pass in the clean candidate runs above. These are behavioral assertions through real Jest 30 config reads and `buildPlan`, with no mocked reader.

A separate read-only Node 26 assertion probe called the changed public functions. With two Vitest runs, two node:test projects, one pytest project and two Jest projects selecting one shared file, `warmupOf` returned seven runs and one path. `testFileUniverse` retained a Jest-only path absent from tracked/default discovery. A store-backed fixture retained its authoritative six runs, one path and two without current results even when additional estimated Jest paths were supplied. All assertions passed; no probe entered the repository.

Squeal was inspected through the session's absolute launcher, abbreviated here as `squeal`. `squeal checks` reported the default edit-triggered test check, with typecheck/build and excluded `test/e2e/**` outside its coverage. The targeted result was:

```text
$ squeal status --wait 60000 test/cli/setup/jest.test.ts \
    test/cli/setup/plan.test.ts test/cli/setup/plan-runners.test.ts \
    test/harness/setup-skill.test.ts test/harness/skill-pools.test.ts
Named test files at revision 0: no known failures; 5 test files, each with a current result, after 2.3 s.
```

The earlier broad source-path selection had no verdict: 163 selected files were unknown, with unrelated failures in `remove.test.ts` and `scratch-identity.test.ts`. Their remote run on `proxmox:pve2:lxc:120` refused a scratch root with mode 775 instead of 700; scratch-marker checks also failed. One `squeal retry ... --reason environment` reproduced the 14 failing checks in those two files. The final wait for those files reported both current and still failed, with 628 of 2617 worktree test files unknown. This is disclosed environment evidence outside the narrow change, not a clean whole-worktree claim or a new candidate finding. The independent clean sandbox results above provide the requested Node-floor and targeted evidence.

CI observation: both named runs report the exact candidate SHA. Private material run **47351517738** is **completed/success**. CI run **47351517702** remains **in_progress**: Node 26 version-sensitive and Node 24 lint/typecheck/version-sensitive are **success**; all six Node 22 shards are still running. The version-bump and nightly jobs are skipped. Full-suite evidence is therefore **unverified**, and release still requires passing full-suite CI for its exact commit.

No scheduler-area benchmark comparison was supplied. `status.md` now explicitly records the rationale: `unlistedProjectDirs` runs at bootstrap and policy reload, with zero per-edit hot-path work. Reading `bootstrap.ts:280` and `revision.ts:174` confirms those call sites, and the latter is reached only after a policy reload. The status amendment accounts for the prior missing-evidence note; it is not a measured benchmark result. No benchmark was started for this re-review.

## Prior findings

- **B1 resolved, proven.** `jest-seed.ts:128` retains the sorted worktree-relative files from the existing successful read; `setup/jest.ts:63` unions the declared reads and `:97` unions the seeded lists. There are no additional config reads. The existing four-process pool and 60 s reader bound remain. `setup/runners.ts:190` still sums runs per project, while its single set unions Vitest, node:test, pytest and Jest paths. `setup/plan.ts:340` passes the same `jest.paths` into `testFileUniverse` and `:357` into `warmupOf`. The store branch remains authoritative. Missing reads still omit counts and successful empty reads retain zero. `JestRunner` JSON keeps its prior fields and numeric `testFiles`; retained paths live outside it. `writeJestSeed` still projects only `name`, `config`, `project` and `cwd`. Existing apply/empty/missing-install tests and the new overlap/JSON regressions pass on both Node versions.
- **N1 resolved, proven.** `docs/board/active/005-agent-adoption.md:51` through the new 005-155 row say `review`, identify the integrated repair and await this narrow review. They no longer present integrated workers as running. The coordinator still owns final archival with the landing evidence; no board edit was made by the reviewer.

## What fits

- The coverage correction matches spec 028 D5.3 and `src/runners/jest/coverage.ts:33`: Jest uses V8 coverage arguments. `ProjectCoverage.key` notes the unsupported child setting once, `changed` detects the enabled toggle, and `adapter.ts:208` recreates/re-keys on that toggle. `adapter.ts:299` supplies the coverage options and `:305` collects the payloads. The corrected Coverage prose and table name Vitest, Jest and node:test, exclude pytest, and limit `coverage.children` to Vitest and node:test. `test/harness/setup-skill.test.ts:236` pins the coverage runners, toggle scope and child limitation and rejects the former false Jest claim.
- All four policy mirrors are byte-identical: SHA-256 `039e43a3078347c08b08fbe2c581cd561cf19e62e5bd3c7361089a0a57a81fb9`. The complete `Pools and remote runs` section and `remote.allowed` row are byte-identical to 0.1.747, including `pools.json` precedence, the deprecated alias and local-pool behavior when remote runs are forbidden. Wave 41's container mounts/cwd/consent, observation/keying, prerequisite and quality-gate text remain. Both the setup-skill and Pools reference tests pass.
- A scoped `git range-diff 95452e55f9..75b4ad1a5e 3cde06ff92..a605f7c72a -- src test 'plugins/*/skills/**' docs/board/active/005-agent-adoption.md` marks all nine original source/skill-bearing Wave 41 commits equal. Additional source changes are the bounded B1 repair; additional skill text is the Jest coverage correction. The shared policy merge retains both waves. The already reviewed 0.1.747 runtime changes are inherited from the pinned base, not re-prosecuted here.
- Root version, install pin, generated manifests and bundles agree on 0.1.748. Frozen Codex seed/bridge files are unchanged since the prior candidate. Clean builds and the key-format/version-sensitive guards pass on both Node versions. The first review's other settled conclusions remain intact.

## Blockers, should-fix and nits

None. Unverified full-suite/benchmark evidence and the unrelated remote scratch failures are recorded above, not promoted to findings.

## Inputs for the coordinator

No repair wave is needed. Retain the single bounded Jest-read data flow, per-project run counts and distinct path union, clean seed/plan JSON, and the corrected four policy mirrors. Observe CI run 47351517702 to conclusion and resolve any actual failure before release. Archive the review-state rows with the final landing evidence. The separate three-project setup trial remains outside this code review.
