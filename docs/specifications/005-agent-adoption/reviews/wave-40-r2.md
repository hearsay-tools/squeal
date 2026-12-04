# Wave 40 narrow re-review

## Verdict and verification

**PASS** at `8c6fe97221582bd5f029883ea0a3a793106e161d` (`cand/0.1.746-r2`). **B0 S0 N0 new findings.** Prior blocker B1 is resolved. Prior non-blocking board nit N1 remains a coordinator landing task.

Reviewed range: `ebc318f36c03e2311176089bd68d4c82f1812a7f..8c6fe97221582bd5f029883ea0a3a793106e161d`. This re-review is bounded by `reviews/wave-40.md` and the docs-only repair brief. It does not repeat the settled product review.

Verification below ran before writing this findings file, on a clean tree at the exact requested commit. `git rev-parse HEAD` returned `8c6fe97221582bd5f029883ea0a3a793106e161d`; `git status --porcelain` was empty.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date, unchanged. pnpm 12.15.0. |
| `git diff --name-status ebc318f36c03e2311176089bd68d4c82f1812a7f 8c6fe97221582bd5f029883ea0a3a793106e161d` | Exactly two paths: added `reviews/wave-40.md`, modified `tasks/wave-40.md`, both under this spec. |
| `git diff --exit-code ebc318f36c03e2311176089bd68d4c82f1812a7f 8c6fe97221582bd5f029883ea0a3a793106e161d -- . ':!docs'` | Exit 0, no output. Zero product, test, bundle, version, dependency or workflow changes. |
| `git diff --check ebc318f36c03e2311176089bd68d4c82f1812a7f 8c6fe97221582bd5f029883ea0a3a793106e161d` | Exit 0, no output. |
| `pnpm run check:private` | Exit 0: `private: 654 added lines in 65 files over f85c7a7eafdbfc552901319a0b9542631624c920, ok`. |
| `pnpm run check:private f85c7a7eafdbfc552901319a0b9542631624c920` | Same passing output, using the original review base explicitly. |
| `pnpm run check:board` | Exit 0: `board: 152 files, 321 open and Triage rows, ok`. |

Both local private checks warned: `SQUEAL_PRIVATE_DENYLIST is empty; the private denylist rule is skipped`. The absolute-home-path rule ran locally; CI independently covers the private denylist.

`squeal checks` and the session launcher's `status --wait 60000` naming the two changed docs paths were read. Status exited 3 at revision 0: tests not listed, remote dormant, selection unknown rather than empty, no verdict. No affected-test pass is claimed. Lint, typecheck, build and product tests were not repeated for this narrow docs-only re-review; prior verification remains recorded at its original commit in `wave-40.md`, not represented as a new exact-commit run. No local full suite or benchmark was run.

## Exact-commit CI evidence

Observed through `gh run list --commit`, `gh run list --branch`, `gh run view` and the Private material log on 2026-12-04, during this re-review:

- [Private material 47328698559](https://github.com/hearsay-tools/squeal/actions/runs/47328698559): **completed, success**, branch `cand/0.1.746-r2`, exact head `8c6fe97221582bd5f029883ea0a3a793106e161d`. Its `No private material added` job passed. Log output: `private: 654 added lines in 65 files over f85c7a7eafdbfc552901319a0b9542631624c920, ok` and `board: 152 files, 321 open and Triage rows, ok`.
- [Candidate CI 47327381702](https://github.com/hearsay-tools/squeal/actions/runs/47327381702): **in progress** at final inspection. This run belongs to `cand/0.1.746` at **`ebc318f36c03e2311176089bd68d4c82f1812a7f`**, not r2. Node 24 lint/typecheck/version-sensitive, Node 26 version-sensitive and Node 22 shards 3/6, 4/6 and 5/6 succeeded. Node 22 shards 1/6, 2/6 and 6/6 were still running. No failed job was reported; a full-suite pass is unverified.
- `cand/0.1.746-r2` at the reviewed SHA has only the successful Private material run listed. No full `CI` run exists there at inspection. `.github/workflows/ci.yml` excludes docs-only pushes, while `private-guard.yml` runs for them. The older candidate's pending run is not exact-r2 full-suite evidence. Release still requires passing full-suite CI for its exact release commit.

## B1 resolution

**Proven fixed:** `docs/specifications/005-agent-adoption/tasks/wave-40.md:3` now uses `~/projects/cezar`. The task-file delta contains only that path substitution. It conforms to the styleguide's instruction, "Never commit absolute home paths (write `~`)". The local check that previously failed now passes over the same original base, and the exact-r2 Private material CI succeeds with the board check too. No allowlist or guard was weakened.

## Blockers, should-fix and nits

No remaining blocker, no new should-fix and no new nit. Prior N1 concerns the unchanged board rows and remains outside this repair; the coordinator should archive completed rows with the landing as the prior review requested.

## What fits and inputs for the next turn

The two commits add the prior review and repair B1 without reopening any product conclusion, contract, test or committed bundle. No implementation repair wave is needed. The coordinator retains the landing decision, prior N1 and observation of candidate CI 47327381702. This PASS closes the narrow docs blocker; it does not assert a completed full-suite run or authorize release without exact-release-commit evidence.
