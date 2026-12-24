PASS 0e0ff3e793d662fe2e9b7c3d85062880fcaad0a0

Zero blockers. Two notes on the release check's coverage and timing. Merge-only review against exact parents main `7145e8a418efd5d6d4ce60c7ad6e8c036725fa45` and beta.34 `5ad8603ab9865321cf2057fd9fd54ec2f7e807d5`, common base beta.28 `af556b9485ee93ae496e3ee12ff1721b6189671e`. Underlying product changes remain covered by their prior reviews. Exact-head full CI is pending.

## Verification

Git inspection used `GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD` matched the candidate, whose two parents and merge base match the brief. Compared object IDs and modes over the union of all four trees. The sandbox's 38,108 tracked entries reconstructed candidate tree `33a0b961a89b5792f321e1808e07e1c62bbd91ae` before dependencies or checks, with the exact commit restored as HEAD.

All execution used this review's new, secret-free boat.dev sandbox. Install, lint, typecheck and build used Node 26.13.0 and pnpm 12.15.0; focused tests used the Node 22.19.0 floor. No full local suite, benchmark, live checkout, installation, store or remote pool was used. Cargo was not run: `rust/` is byte-for-byte and mode-for-mode beta.34.

| Command/check on the verified candidate | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; one transient registry download failure recovered during installation |
| `pnpm run lint` | Exit 0; 5,577 files, 3 warnings, 2 informational diagnostics; no fixes |
| `pnpm run typecheck` | Exit 0 |
| `pnpm run check:board` | Exit 0; 162 files, 531 open and Triage rows |
| `pnpm run build`, then `git diff --exit-code` | Both exit 0; no tracked drift |
| Node 22 focused version/installer files listed below | 9 files passed; 142 tests passed, 35 skipped |
| Node 22: `pnpm exec vitest run test/keys/key-format.test.ts --maxWorkers=4` | Exit 0; 12 passed |
| Extracted Python release-check functions with synthetic SQL and clock | Passed the checks described below |
| Final `git status --short` in the sandbox | Empty |

The first test command was `pnpm exec vitest run` with `--maxWorkers=4` and these explicit paths: `test/version-sensitive.test.ts`, `test/keys/key-format.test.ts`, `test/harness/antigravity/plugin-version.test.ts`, `test/harness/antigravity/plugin-schema.test.ts`, `test/harness/codex/packaging/runtime-version.test.ts`, `test/cli/install-antigravity.test.ts`, `test/cli/install-sh-codex.test.ts`, `test/cli/install-sh-loaded-writers.test.ts`, `test/cli/install-sh-native-stop.test.ts`, `test/cli/install-sh-rust.test.ts`. Its aggregate exit was 1 because the extra key-format file could not load without an ancestor release tag in the synthetic Git repository. The other nine files passed. Restoring the real beta.34 tag, parent commit objects and missing baseline objects fixed that setup failure; the key-format file then passed all 12 tests against beta.34 without changing tracked files. The remaining 35 skips require a built native binary, which this merge-only review did not build. They are not passes.

Squeal's `checks` reported zero selected test files. Its registration also reported a dormant remote and unlisted tests. There is no current affected-test proof for this candidate from that service. The explicit isolated checks supply the evidence above. No new performance path was introduced by the merge; no paired benchmark was assigned or run here, and earlier reviews' performance limits remain in force.

## Merge findings

- All **161 paths changed only on main** retain main's objects and modes. All **217 paths changed only on beta.34** retain beta.34's objects and modes. No one-sided change was discarded. Of paths unchanged in both parents, only the two declared `bench/beta-check` files changed.
- `rust/` and `src/` equal beta.34 exactly. The beta product changes are preserved. The sole `src/` change relative to main is the Antigravity beta exception and comments advancing beta.28 to beta.34.
- The entire committed `plugins/` tree, root `package.json`, `pnpm-lock.yaml` and `.github/` equal main. All conflicting paths except `install.sh` choose main's object. The plugin build reproduces main's bytes, including the three committed `cli/ps.mjs` files. No new stable bundle is shipped under an existing version.
- Root and ordinary plugin versions remain **0.1.812**. The Codex adapter remains **1.0.4**. Its stable runtime and Antigravity stable pin remain **0.1.812**. The older `0.1.368` Codex seed manifest is also unchanged from main, not a merge-selected rollback of that adapter.
- `install.sh` equals beta.34 except its root `SQUEAL_VERSION`, retained as main's **0.1.812**. Relative to main, only the native beta default and the Codex/Antigravity native-beta exceptions and comments advance from beta.28 to **beta.34**. This is the intended combined resolution, not an unexplained third implementation.
- Runtime beta pins consistently name beta.34: native installer default, Rust update default and native-beta harness exceptions, with matching tests. `git grep -F '0.2.0-beta.28'` outside historical docs, benchmark results and eval results found no match. Other older beta literals are explicit test fixtures or usage examples, not current defaults.
- The merge changes neither hub/marketplace configuration nor release workflows, and publishes nothing. Stable latest and `v0` are not moved by this review.

Reviewed ancestors, including the move confirmations rather than their superseded originals:

| Change | Existing review | Ancestor |
| --- | --- | --- |
| 032-557, beta.29 | `reviews/row-557.md` | `ffd52e80a2952fc22b62d1c7b906dd0540b98f1c` |
| 032-551, beta.30 | `reviews/row-551.md`, round 3 follow-up | `e199d0da94dce0ca619c556d5b8d825088699858` |
| 032-559, first part, beta.31 | `reviews/row-559.md` | `82679823c8b445ed3d519af21bc7892ac34193b3` |
| 032-556, beta.32 | `reviews/row-556.md`, move confirmation | `b6b1629ae4c5b7380c04aeb476cd2914f0479041` |
| 032-560, part 0, beta.33 | `reviews/row-560.md`, beta.33 move confirmation | `8f827182782cc010fbd7693504e97eae4b9625e1` |
| 032-574, beta.34 | `reviews/row-574-r3.md` | `5ad8603ab9865321cf2057fd9fd54ec2f7e807d5` |

## Novel release-check changes

Only `bench/beta-check/check.py` and `scenario.py` introduce new behavior beyond the parents, **11 insertions and 1 deletion**. I compiled every beta-check Python file without importing its live provider, then executed the actual extracted `selected`, `key_of`, `saved`, `unsaved`, `no_unsaved` and `cli_reference` functions with synthetic inputs on boat.dev. No credentials, real store or remote profile were read.

**Own runs:** the new `STARTED` cutoff in `scenario.py:179` is applied only to used-store checks and never lowers an explicit phase cutoff. The existing SQL filters the selected worktree and `started_at >= since`. An in-memory fixture confirmed that newly completed and newly crashed own runs with missing results remain bad, while copied historical runs and peer runs are excluded. This narrows the claim to runs from this trial; it does not certify all imported history.

**Late affected results:** `scenario.py:182` waits up to 200 seconds, sampled every 15 seconds, for stale or pending entries. It still ends with `check(not bad)`; no remaining missing result is forgiven. Synthetic persistent stale and queued entries failed after 210 virtual seconds, an unexplained missing result failed immediately, and a valid catch-up clearing after 30 seconds passed. Waiting for a result that really arrives is appropriate for the delayed catch-up path. This is no longer an immediate-result or latency guarantee. The first probe attempt used the wrong worktree fixture type and was corrected before these assertions; another fixture was corrected to quote `stale` as the real diagnostic does. Neither was a product failure.

**Re-upgrade setup:** `check.py:138` restores B's test to its original bytes after stopping both sessions. This removes the stable phase's deliberate extra edit before upgrading again. It occurs after that phase's explicit failure/fix checks, so it does not clear a recorded failed step. It prevents B from acquiring the sole guest merely because of fixture residue. The original beta B failure/fix, guest handoff and rollback checks remain unchanged. The later re-upgrade phase now starts from that normalized test, so it does not cover re-upgrading while B still has the stable phase's extra edit.

### N1. A used-store run no longer proves the dedicated CLI-reference current-pass assertion

**Proven coverage reduction; no product defect established.** `scenario.py:170` returns unconditionally in used-store mode. A fresh-store run still checks this file, and `no_unsaved` still checks missing results for files selected by new runs. Those are narrower guarantees than the removed dedicated assertion that this particular file has a **current pass or skip**.

This can hide a used-store-only failure of current classification: if a new run selected `cli-references.test.ts` and a result exists at its key, but its known states remain stale, `unsaved` excludes it because `mine` is nonempty (`observe.py:126`), while the dedicated assertion would have rejected the absence of a current state. The fresh-store counterpart does not prove that inherited-state case. Thus a used-store green must not be reported as proof of this dedicated assertion. No such product failure was reproduced here, so this is not a merge blocker. A bounded improvement is to skip only when no run from this trial selected the file, and retain the current-pass assertion once one did; record the deliberate skip in the result rather than returning invisibly.

### N2. Five seconds is a delay, not proof that stable finished scanning

**Proven test limitation.** `check.py:95` sleeps five seconds after observing the stable daemon version. It does not observe scan completion. On a slow stable start, the following edit can still fall into the lookup-only initial scan and time out without a run. That causes a failure rather than a false green, but the statement that the driver now edits only after stable has scanned is stronger than the implementation. A bounded improvement is to wait for stable's complete listing/readiness with a deadline, then edit. This reviewer did not repeat the live stable-start timing experiment.

## Exact-commit CI

Read `gh run list --commit 0e0ff3e793d662fe2e9b7c3d85062880fcaad0a0 --json databaseId,name,status,conclusion,headSha,headBranch`. All runs below are on `cand/land-beta.34` at the exact reviewed SHA.

| Workflow | Run | Observed state |
| --- | --- | --- |
| CI | [51541972716](https://github.com/hearsay-tools/squeal/actions/runs/51541972716) | In progress |
| Rust | [51541972735](https://github.com/hearsay-tools/squeal/actions/runs/51541972735) | In progress |
| Rust parity | [51541972767](https://github.com/hearsay-tools/squeal/actions/runs/51541972767) | In progress |
| Rust release bundles | [51541972785](https://github.com/hearsay-tools/squeal/actions/runs/51541972785) | Success |
| Private material | [51541972740](https://github.com/hearsay-tools/squeal/actions/runs/51541972740) | Success |

This PASS judges the merge and the bounded new driver behavior; it does not erase the earlier reviews' limits, certify the reduced used-store assertion, or replace pending CI. The coordinator must read the final exact-head results before landing under the existing process. Only this findings file was changed by the review. No push or board edit was made.
