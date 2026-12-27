# Runner contract 1: PASS 8c88b7ed19 and 4c66779c67

Zero proven blockers. Three should-fix notes and one unverified coverage note. The pinned 8c88b7ed19 candidate proves rows 032-721 and 032-722. The follow-up test head 4c66779c67 also passes and turns the pytest-currentness fault into a regression test for product fix 3f0f0be483.

## Scope and diff

Reviewed `f51d547d1dc166552a2d913d9976f9759e5d9d12..8c88b7ed19c504a8510f280d24fc5ae17f013af6`, excluding the already-reviewed base row 032-730. `git diff --name-status` lists only the two test module additions, their test files, and the two `mod` lines in `tests/assembly.rs` and `tests/assembly/remote/routing.rs`. No existing test body or product file changed.

`git range-diff f51d547d1d..8c88b7ed19 3f0f0be483..4c66779c67` maps the three earlier commits one-for-one and adds only `4c66779c67`, the renamed/current pytest result test. No unrelated change is present in the 4c head.

## Verification

All Rust commands ran in boat.dev sandbox `bx_c2tgkk7n` with uv Python 3.13 and the requested Node versions. The sandbox was clean-built where noted.

| tree / runtime | command | result |
| --- | --- | --- |
| 8c, Node 22.19.0 | `SQUEAL_NODE=$(command -v node) cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored --test-threads=2 contract` | 33 passed, 0 failed |
| 8c, Node 22.19.0 | same with `-- contract` | 6 passed, 0 failed, 33 ignored |
| 8c, Node 26.13.0 | ignored command above | 33 passed, 0 failed |
| 8c, Node 26.13.0 | plain command above | 6 passed, 0 failed, 33 ignored |
| 4c, Node 22.19.0 | ignored and plain commands above | 33/33 and 6/6 passed |
| 4c, Node 26.13.0 | ignored and plain commands above | 33/33 and 6/6 passed |
| 4c | `cargo fmt --check` | passed |
| 4c | `cargo clippy --locked -j 2 -p squeal-engine --tests -- -D warnings` | passed |

After `cargo clean -p squeal-engine`, the complete 8c contract pair was run ten times under `taskset -c 0,1`: 10 ignored runs and 10 plain runs, all status 0. A preceding five-run clean check also passed. An earlier four-run failure was traced to a stale target containing the deliberately broken `gap.rs` mutation; it disappeared after the clean rebuild and is not a product flake.

The valid-report mutation (`valid_report` accepting a report after `lost`) was run against all contract tests and the existing `lanes::`, `first_part::` and `remote::` filters. Contract, lanes and first-part tests passed; the existing `remote::routing::passes::beside_loss_during_close` failed, so that path is covered outside the new rows.

Squeal affected-test status was requested for the changed test paths. It remained unlisted after the 60-second deadline (`remote dormant`, revision 0), so Squeal provides no verdict for this worktree.

## Broken-copy proof

Each mutation was made in the boat sandbox, rebuilt, run once, and restored.

| contract rule | broken copy | test that failed |
| --- | --- | --- |
| 1. Interrupted files never pass | `run.rs`: `End::Cancelled => Finish::Completed` | `contract::cut::process_stop_in_the_middle_of_a_file_is_no_pass` failed (then timed out waiting for settlement) |
| 2. Delivery is stated | `run.rs`: `delivered: f.delivered()` changed to `None` | the same process stop test failed on `Some(Stop)` |
| 3. Stop-only hosts receive only `Stop` | `quiet.rs`: bypassed `if f.routed` in `yield_tier` | `remote::routing::contract::ends::a_yield_cut_reaches_routed_vitest_as_a_stop` failed with no delivery |
| 4. Every completed file names its place | container report changed from `container <target>` to `wrong-place` | `contract::cut::container_refuses_a_policy_cut` failed its place assertion |
| 5. Host loss costs only its own runs | `gap.rs`: `lose_part` iterated every flight instead of only `own` | `contract::lost::container_lost_process_costs_only_its_own_run` failed when the beside run did not complete |
| 6. In-deadline shutdown leaves nothing | `retirement.rs`: `drain_workers` returned immediately | `contract::shutdown::process_shutdown_leaves_nothing` failed with leftover run scratch |
| 3 cause/slot requirement | `Spec::lane` returned `None` for pytest | `contract::slot::pytest_has_a_slot` failed |

The required routed `yield_tier` branch mutation and the pytest `Spec::lane` mutation therefore both have direct failing tests. A second mutation that forced the `run/poll.rs` owned/routed error branch to its global-loss path did not fail `a_lost_jest_connection_leaves_the_pytest_run`; this is an unverified path-coverage note, not a contract blocker, because the `gap.rs` loss mutation and the existing close-loss test do fail.

## Should fix

- **Plausible, non-blocking:** comments that record current faults do not always say the post-fix invariant. `contract/cut.rs:55`, `contract/lost.rs:27`, `remote/routing/contract/places.rs:153`, and `remote/routing/contract/ends.rs:228` say “Today ...” but do not state what must hold after repair. The 4c change fixes the pytest-currentness comment and assertion; update the remaining fault comments when their product rows land.
- **Plausible, non-blocking:** `remote/routing/contract/places.rs:162-164` uses a fixed 1.5-second quiet interval, and `contract/slot.rs:45-49` uses a 500 ms observation window. The clean ten-run two-core loop did not reproduce a failure, but event scheduling on a slower CI host is not fully ruled out. Prefer an event/state predicate over elapsed-time-only proof where practical.
- **Unverified, non-blocking:** the `run/poll.rs` owned/routed error branch has no mutation-sensitive test in this wave. Add a focused error-path test if that branch remains a separate recovery mechanism after the next slice.

## What fits

The new tests exercise all six approved contract rules across local pytest, container, process, routed Jest, routed pytest and routed Vitest. They assert cancellation end state, delivery receipts, currentness, provenance/place, host-loss isolation, slot admission, and shutdown cleanup. The 4c test also fails when the 3f0 product fix is removed: with 3f0 source files restored to `3f0^`, `a_pytest_result_that_came_back_is_current` failed because `current` was false.

## Not tested

- No CI result was available for either exact SHA, and no full workspace suite was run.
- Squeal did not list the changed paths before its deadline, as recorded above.
- No benchmark was required: this range changes tests only.
- The poll-branch mutation note above remains unverified as a distinct path, although the surrounding Rule 5 mutations are covered.
