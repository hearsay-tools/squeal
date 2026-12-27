PASS 87c321e2d7ad3f69e041fc9b8d1489ddb5759f62

Narrow landing review: points 1–3 pass; exact-head full CI is still pending.
Compared with reviewed `57765c695f` (`landing-next.md`) and main `6865625e5a`, with `GIT_NO_REPLACE_OBJECTS=1`.

## 1. Preservation and landing delta — PASS

Merge `03c96cd9ed` has exactly the reviewed head and named main as parents.
Read the landing delta, including all beta-check changes and tests in the five named commits.
Outside docs, benchmark results and generated bundles, runtime changes from the reviewed head are only the specified version literals: stable `0.1.812` and beta pin `.104`, as on main.
The associated fixture version ranges and `tests/lifecycle/stable_alive.rs` match main.
The reviewed implementation is otherwise unchanged. Other benchmark tools and tests brought by main match main byte for byte.
Checked every file untouched by the beta since the common ancestor against main: only the eleven deliberately updated beta-check files differ; no unrelated main code is lost.
No new blocker found in the local/Boat driver, recorded flaky-test follow-up, inherited-pass validation or guarded hook invocation.

## 2. Rebuilt bundles — PASS

Independently rebuilt a clean archive of the exact candidate on one temporary Boat machine, Node 26.13.0 and pnpm 12.15.0.
The candidate tree digest was independently verified as `bc7bff7b71c1dad5620122e899ce08dddf0a123b`.
`pnpm install --frozen-lockfile`, `pnpm run build`, `pnpm run lint` and `pnpm run typecheck` exited 0.
`git diff --exit-code -- plugins` passed; the drift report is empty and no untracked plugin output remained.
Lint reported seven warnings and two informational notices, without fixes.
Focused `pnpm exec vitest run` of `beta-check-boat.test.ts`, `beta-check-logs.test.ts` and `beta-check-takeover.test.ts`: 3 files, 12 tests passed.
No local full suite was run; prior interaction coverage remains in `landing-next.md`.
The report-only sparse worktree's Squeal status returned no daemon/no verdict; no affected-test pass is claimed there.

## 3. Private material — PASS

Ran the committed `scripts/check-private.ts` off-host against the exact main and candidate trees: 566,790 added lines in 1,338 files, exit 0.
The local denylist was absent and its rule was explicitly skipped; exact-head Private Material CI passed with the required denylist.
Additionally scanned all 258 newly added benchmark files (95,399,028 bytes) for private home paths, host-name fields and common credential/token patterns: no matches.
Inspected the benchmark metadata and log format; recorded compiler targets and synthetic/public fixture paths are not private host identities.
No private material finding.

## 4. Exact-head CI

Read every run for `87c321e2d7` at **01:51 Europe/Warsaw, 27 December 2026**:

| Run | Result or pending jobs |
| --- | --- |
| [Private Material 52032961930](https://github.com/hearsay-tools/squeal/actions/runs/52032961930) | Passed |
| [Rust release bundles 52032961910](https://github.com/hearsay-tools/squeal/actions/runs/52032961910) | All four platform bundles passed |
| [CI 52032961960](https://github.com/hearsay-tools/squeal/actions/runs/52032961960) | Node 24 and Node 26 passed; Node 22 shards 1/6–6/6 pending |
| [Rust 52032961927](https://github.com/hearsay-tools/squeal/actions/runs/52032961927) | Ubuntu x64 and ARM pending; macOS failed as below |
| [Parity 52032961939](https://github.com/hearsay-tools/squeal/actions/runs/52032961939) | Rust kit and floor-first native hooks passed; pending: CLI parity, dev-first native hooks, engine hosts rest/remote for both orders, clone daemon boundary/rest/state for both orders |

The only failed job observed is `Cargo (macos-26)`: clippy rejects unused constant `TELL` at `squeal-engine/tests/assembly/memory.rs:5`; compilation stops before tests.
Read its failed-job log. macOS does not block under this brief; no other failed job was present at inspection.
This PASS covers the narrow landing checks, not a fully green release gate. The coordinator must read the remaining exact-head CI results.

The temporary machine is deleted; none remains stopped from this review. No product file was edited.
