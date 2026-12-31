# Beta.261 combined review

Source `e6b193722ba68d9a1725c12d48eca93bfcf4ff0f`, base `e33e32e0183bfba429ee4fe4d2be26fa885dd7e8`.
`git rev-parse HEAD` in the supplied review checkout gave `d9324486e7` (beta.10), not this source. I read the pinned objects instead. `git rev-parse ea46eb68f4^` gave the full source above. `git diff --stat` from source to that probe: `.github/workflows/random-hunt.yml | 2 ++` (only `max-parallel: 5`). Linux runs only. No local builds or tests. Candidate CI, installer and release checks are separate.

## Invariants

- After the first saved look, a current state must have the cold key and the disk verdict. An unresolved alias must not authorize another worktree's walk (`assembly/shared_walks`, walk format 2). A `.git` reader needs the corresponding repository inputs. A first recursive walk with links cannot certify its own expansion (`outcomes/selection.rs`).
- Failed listing withholds its files. A moved row under the write lock needs another look, not a verdict (`assembly/gap.rs`, `status_wait/one_run.rs`). A start may retry a refusal but not an uncertain Open or an observed session end (`hook/provider.rs`).
- Older stores must preserve good results and pending work without presenting unverified keys as current. A normal edit should cost the tests that depend on it.

## 1. Random hunt: timing note (032-1258)

`gh workflow run random-hunt.yml --ref probe/review-261-hunt -f seeds=16 -f steps=28` (repository selected explicitly), run **52875449637**. `gh run view 52875449637 --log`: 15 `HUNT CLEAN` with one test passed each. `clean 12` failed at step 25:

```text
HUNT FOUND OLD KEY list.test.mjs: says pass=true, the files give Some(false), directly after the step. HUNT_SEED=12
```

In the first tree, after a write of the existing build output, the hunt restarted the engine as killed, then removed `e0` from `.build/listed`. The directory went from `vx.js` and `e0` to just `vx.js`. The test requires an even count (`rust/crates/squeal-daemon/tests/hunt/world.rs:64-67,145-148`). `hunt/life.rs:120-143` saves the next non-watch look. `hunt/mod.rs:240-283` rejects an unlooked store as evidence and selects only `known_states.validity='current'`. The saved pass had a different key from a new engine on the same files with the same observations. This is a flat listing, not the known import-shadow or link case. No evidence yet of how long it lasted or whether a hook delivered it.

Reported immediately under D15 with base not yet known. **Reclassified as a hunt note**, not a proven product verdict. I read the timing change (`31904aa239`) and the raw logs of **52877221238**. The first non-watch revision to finish is not proof of when that comparison began. The harness checks the stored rows directly, not the daemon's freshness fence. Continuing to turn the same engine, without another request, cleared this mismatch in all ten seed 12 trials per side: base 135–222 ms, head 126–179 ms from the first check. On restart/folder alone, seeds 1–8, 60 steps each, the same 22 late comparisons on each side, no `HUNT STAYS`, all 16 runs reached `HUNT CLEAN`. Row 032-1258 should fence `Life::look` on a comparison begun after the edit, not tolerate a wrong pass with a delay.

**52877157736**, test-only extension `c9330cc721` on the same product. Four fixed first-step orders (1–4), then those orders with catch-up on both trees (5–20), 16 steps each. All 20 raw logs show `HUNT CLEAN` and `1 passed`, a commit, new file, branch checkout and engine restart each. 320 sibling prompt/Stop/session cycles and 26 catch-up steps. This run was already underway before the timing diagnostic was supplied. It used the stricter immediate check and had no mismatch to diagnose. The hunt restarts journals and engines, not the process.

## 2. Git reads, alias and recursive list

**52877341955** checked out the exact source, installed from the frozen lockfile and built `cargo build --locked -p squeal-cli`. The following jobs reuse that executable and the source's committed runner host. The unstamped native binary prints `0.1.812`, so its version string alone is not the build identity.

The first fixture linked to a **directory**. All 21 comparisons returned no result on both sides, not the expected test verdict. The runner said `inputs changed during 3 runs in a row` even at rest. The warm file could reach six selections across two explicit waits. This is not a savable test: `squeal-engine/src/listing/NOTES.md:136-142` refuses a recursive walk that follows a directory link. The generic reason is unhelpful here. No false pass.

**52878568093** used a link to a **file** instead. A Vitest test reads `.git/HEAD` (follows the gitdir pointer in two linked peers), the loose branch file on `next`, recursively lists `walk`, and tries a missing `~/later` alias. Only the main tree changed. At each step `status --wait 16000 --json joint.test.mjs` in each tree, a fresh clone with a new store and the same branch, then the original tree again: **21/21 agree**, `MISMATCHES []`. Walk files had `squeal walks 2`. The peers stayed green. Main, in order:

| State | Verdict | File selections, warm / cold |
| --- | --- | --- |
| initial | pass | 2 / 2 |
| switch to bad | fail | 2 / 3 |
| switch to next | pass | 2 / 2 |
| empty commit | fail | 2 / 3 |
| back to trunk | pass | 1 / 2 |
| add alias target | fail | 2 / 3 |
| fix target | pass | 1 / 2 |

Counts are from `runs.test_files`. Each peer had at most two selections per step. No test needed a fourth selection for a verdict.

## Not tested yet

Live daemon loss, listing and wait scenarios, both store round trips and the paired edit cost.
