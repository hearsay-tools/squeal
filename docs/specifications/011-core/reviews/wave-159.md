# Wave 159 review: 011-499 (#375)

## Verification

Candidate: `cand/0.1.808`, `ca50b0f6473294fd12b2eaac9ea571fbeff42d77`.
Range: `2e12a569ac40ed3db1cca144566df1050d89ee5f..ca50b0f6473294fd12b2eaac9ea571fbeff42d77`.
Reviewed 2026-12-13 against `tasks/wave-159.md`, 011 C4/C15, 021 D18 and 032 D12/D13. Runner traits, composite forwarding, remote lane and related tests are within the coordinator-approved scope. #376 and #377 are excluded.

Commands below ran on the clean candidate before this review file was added, unless identified as supplied evidence.

| Command | Actual result |
| --- | --- |
| `git rev-parse HEAD` | `ca50b0f6473294fd12b2eaac9ea571fbeff42d77`, exact match. |
| `git status --porcelain` | Empty. |
| `pnpm install --frozen-lockfile` | Exit 0. Lockfile up to date; resolution skipped. pnpm 12.15.0. |
| `pnpm run lint` | Exit 0. `Checked 5372 files in 2s. No fixes applied. Found 3 warnings. Found 2 infos.` Diagnostics are outside this range. |
| `pnpm run typecheck` | Exit 0, `tsrs --fast --noEmit`, no diagnostics. |
| `git diff --check` | Exit 0, no output. |
| `gh run view 49034653762 --json headSha,status,conclusion,jobs` | Exact candidate, completed, success. All six Node 22 shards, Node 24 lint/typecheck/version-sensitive, Node 26 version-sensitive and CI result succeeded. Build and bundle-drift steps also succeeded. Nightly and earlier-run proof jobs were skipped. |
| `gh run view 49034653749 --json headSha,status,conclusion` | Rust: exact candidate, completed, success. |
| `gh run view 49034653790 --json headSha,status,conclusion` | Rust parity: exact candidate, completed, success. |
| `squeal checks` | Read repository coverage. Squeal excludes `test/e2e/**` and does not cover typecheck/build. No changed test is in that excluded set. |
| `squeal status --wait 60000 test/scheduler/promoted-remote.test.ts test/scheduler/remote-permits.test.ts test/scheduler/tier-start-batch.test.ts test/scheduler/tier-plan-remote.test.ts test/runner-host/remote/lane-remote-start.test.ts` | Exit 0: `5 test files, each with a current result, after 27.4 s`; zero known failures. Worktree separately reported 23 unknown of 2863 test files, with nothing left running automatically. |
| `squeal status --wait 60000` with every changed `src/` path listed below | Exit 3: 1916 selected, 1915 current/pass, one unknown (`unit: test/ci-shard.test.ts`, never run at its inputs, lookup-only baseline), zero known failures. No result was queued for that unknown file. |

The final source selection named `src/core/daemon/composite-runner.ts`, `src/core/runner-host/remote/lane.ts`, `src/core/types/runner-traits.ts`, and `src/core/scheduler/{local-permits,promoted-tier,tier-live,tier-pass,tier-pick,tier-plan,tier-start,tiers}.ts` (individual paths, not a literal brace argument).

The first source-path status wait timed out while this worktree was finding a remote pool and had not listed tests. That was **unverified**, not a failed check. The later results above supersede that absence, except for the explicitly unknown file. The broader affected selection remains **unverified** as a complete pass. The coordinator supplied 1917 affected files current, zero failures after a Codex latency retry; this is supplied evidence, not a reviewer-run suite, and differs from this worktree's observed count. No local full suite or build was run, as instructed. Exact-candidate CI supplies those checks. No independent timing or floor-runtime rerun was needed to resolve a concrete failure scenario.

### Scheduler benchmark

Read `33503d9f19`'s `bench/results/2026-12-12-0.1.806-vs-0.1.807-default-AMD-EPYC/scorecard.md` and the row's accompanying notes with `git show`. The paired boat.dev `@scheduler` comparison is 24/24 correct. Scores changed by ref −1, size-l +3, wt-3 +3, load-50 −1; every score delta is marked noise. The label 0.1.807 in that comparison identifies `cfe3fb4994`, not the Actions release. `git diff --quiet cfe3fb4994 ca50b0f -- src/core/scheduler src/core/types/runner-traits.ts src/core/runner-host/remote/lane.ts` exits 0, confirming the compared scheduling implementation is this candidate's. This is performance evidence, not an additional release gate.

## Verdict

**PASS** `ca50b0f6473294fd12b2eaac9ea571fbeff42d77`.

0 blocking findings, 0 should-fix findings, 0 nits. No proven or plausible defect found in the reviewed range. Verification limits above do not count as findings.

## Blockers

None.

## Should-fix

None.

## Nits

None.

## What fits

- **Actual routing agrees across selection, admission and execution.** `promotedRunsRemotely` follows the remote lane's `edit` setting; background routing remains independent. The scheduler's shared `runsRemotely` helper also requires the runner's own lane, preventing slow/group lanes from borrowing this exemption. `executeTier` keeps `background` absent for promoted batches, so `remoteTierOf` and `admitRun` classify them as edits with checkpoint admission. A background-only remote does not gain promoted routing. Composite and live traits forward the new trait without replacing its default of false.
- **Remote width controls the bounded pick and published estimate.** `shapeOf.remoteAt` uses the last remote grant, or one worker before the first grant. `pickWall` retains the full batch budget at that width. `candidateOf`, `grantOf` and `batchStarted` carry the same offer into `estimatedEnd` when no local lease exists. The shared public-scheduler cases prove chunks `[5, 5, 2]` for twelve 20 s files at grant 2 and a 120 s timeout, with estimates `[60000, 60000, 30000]`. They also cover no local slots, cold width, a first round over budget and no deadline. Estimates remain estimates at the last known grant, not promises of actual completion time.
- **The grant is learned at the correct boundary.** The lane records a positive admission grant for a named batch carrying permits, even without `background: true`. An ordinary edit does not seed the next batch from its small grant. The real edit-only remote integration test starts cold with three files, receives two workers, then selects the remaining five at that learned grant while the local pool is occupied.
- **Remote batches hold no local lease.** `startsRemote` requires every selected file to route remotely, skips local `take`, and execution receives an already-away permit handle. The focused tests inspect pool availability and actual remote runs, rather than only testing the pure selector.
- **Fallback retains local admission.** A reload that changes routing between start and execution calls `permits.back` before local work. New remote promoted handles use kind `checkpoint`, outside the background ceiling. Existing local dispatch checks cancellation before and after that grant; `executeTier` releases a reacquired lease in its finalizer. A mixed batch still takes a local lease. When a remote prefix becomes mixed, the selector replays the prefix at the local offer before accepting it; if it cannot fit, the remote prefix can proceed alone.
- **The timeout margin preserves progress.** `batchBudget` is half a finite timeout and infinity for null. `BacklogWall` still admits the first worker round even over budget. Longest-first batch order, batch identity, incremental settlement between chunks, and final promotion removal are exercised by the shared cases. The change leaves turn accounting, edit handling, batch lifetime and refusal-as-edit machinery intact; existing affected tests retain those contracts. Fixture timeout increases preserve their original wide-batch setup while the new cases test the reduced budget directly.
- **Honesty and D13.** No new result-validity, revision or delivery shortcut is introduced. Estimates flow through the existing promotion view, and unfinished files remain pending between chunks. This is a TypeScript repair with replayable input/output cases under `test/contracts/promoted-tier/`, consumed by `test/scheduler/promoted-remote.test.ts`. Board row `032-43` explicitly carries remote grant, no local lease, half-timeout budget and estimated end into Rust. Green current Rust/parity CI does not mean that future scheduler row has already shipped.

## Inputs for the next wave

- Dispatch no repair wave from this review.
- For 032-43, preserve the order: determine the actual promoted edit route, select at the last remote grant (cold: one), apply the half-timeout budget with the first-round exception, bypass local admission only for a fully remote batch, then publish the estimate at that same selected width. Do not mark the batch as background to obtain remote execution.
- Reproduce every shared chunk/estimate case in Rust. Keep separate assertions for checkpoint remote admission, learning the next chunk's grant, mixed local admission and checkpoint fallback before local execution. Unknown duration still counts zero; no deadline still means an unbounded selection budget.
- #376/#377 and their mechanisms remain outside this judgment. The coordinator owns landing and any board/status updates; this review changes only its findings file.
