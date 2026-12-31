# Beta.261 combined review

Source `e6b193722ba68d9a1725c12d48eca93bfcf4ff0f`, base `e33e32e0183bfba429ee4fe4d2be26fa885dd7e8`.
`git rev-parse HEAD` in the supplied review checkout gave `d9324486e7` (beta.10), not this source. I read the pinned objects instead. `git rev-parse ea46eb68f4^` gave the full source above. `git diff --stat` from source to that probe: `.github/workflows/random-hunt.yml | 2 ++` (only `max-parallel: 5`). Linux runs only. No local builds or tests. Candidate CI, installer and release checks are separate.

## Invariants

- After the first saved look, a current state must have the cold key and the disk verdict. An unresolved alias must not authorize another worktree's walk (`assembly/shared_walks`, walk format 2). A `.git` reader needs the corresponding repository inputs. A first recursive walk with links cannot certify its own expansion (`outcomes/selection.rs`).
- Failed listing withholds its files. A moved row under the write lock needs another look, not a verdict (`assembly/gap.rs`, `status_wait/one_run.rs`). A start may retry a refusal but not an uncertain Open or an observed session end (`hook/provider.rs`).
- Older stores must preserve good results and pending work without presenting unverified keys as current. A normal edit should cost the tests that depend on it.

## 1. Random hunt: one proven wrong pass, base not yet known

`gh workflow run random-hunt.yml --ref probe/review-261-hunt -f seeds=16 -f steps=28` (repository selected explicitly), run **52875449637**. `gh run view 52875449637 --log`: 15 `HUNT CLEAN` with one test passed each. `clean 12` failed at step 25:

```text
HUNT FOUND OLD KEY list.test.mjs: says pass=true, the files give Some(false), directly after the step. HUNT_SEED=12
```

In the first tree, after a write of the existing build output, the hunt restarted the engine as killed, then removed `e0` from `.build/listed`. The directory went from `vx.js` and `e0` to just `vx.js`. The test requires an even count (`rust/crates/squeal-daemon/tests/hunt/world.rs:64-67,145-148`). `hunt/life.rs:120-143` saves the next non-watch look. `hunt/mod.rs:240-283` rejects an unlooked store as evidence and selects only `known_states.validity='current'`. The saved pass had a different key from a new engine on the same files with the same observations. This is a flat listing, not the known import-shadow or link case. No evidence yet of how long it lasted or whether a hook delivered it.

Reported immediately under D15. The coordinator is checking the base and timing of the look. Check that the first post-restart look covers the removal before allowing the listing reader to stay current. Retain the seed and a focused regression for the proved order. Do not treat an eventual correction as proof of the earlier pass.

## Not tested yet

Peer session and catch-up extensions, live daemon loss, combined key cases, listing and wait scenarios, both store round trips and the paired edit cost. Review continues at the coordinator's request.
