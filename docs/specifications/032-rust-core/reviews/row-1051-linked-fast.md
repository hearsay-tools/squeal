# Row 1051, linked-install startup: independent review

PASS `261b4afc50f45faf8ea407876c8fd90f9462fa9a`. Zero blockers, zero should-fix findings. This verdict covers part A of `review-238-small.md`, against `8c0c4a106636db2b72e045b2fbaf3b244ef95896`. The coverage change also present in the head is part C and receives its own review.

## Verification and limits

All execution was on GitHub Ubuntu 24.04 free runners. No host tests, installed Squeal changes, product patches or full-suite request. `GIT_NO_REPLACE_OBJECTS=1` was set. The shipping release binaries were built from the pinned sources, with each source's committed runner host. Stable was `squeal--v0.1.812`.

| Evidence | Actual result |
| --- | --- |
| Release build, run [52129815950](https://github.com/hearsay-tools/squeal/actions/runs/52129815950), head `261b4afc50` | `pnpm install --frozen-lockfile`; `cargo build --locked --release -j 2 -p squeal-cli`: exit 0 |
| Same build, `cargo test --locked -j 2 -p squeal-cli --test cli -- daemon::first_look:: --include-ignored --test-threads=1` | `11 passed; 0 failed; 0 ignored; 707 filtered out` |
| Ordinary/package/seam/idle matrix [52132230889](https://github.com/hearsay-tools/squeal/actions/runs/52132230889), probe `333af1949f75e943174d0bc85575b8ca6a44d93c` | All eight jobs passed; all expected rows present |
| Lag matrix [52132230885](https://github.com/hearsay-tools/squeal/actions/runs/52132230885), same probe | All twenty jobs passed; all expected rows present |
| Exact-head existing Rust parity CI [52129480769](https://github.com/hearsay-tools/squeal/actions/runs/52129480769) | success |
| Exact-head existing Rust CI [52129477672](https://github.com/hearsay-tools/squeal/actions/runs/52129477672) | cancelled; not a full-suite pass |

[Preserved raw commands, exits, status payloads, hooks, plain-run oracles, original failing pilot, repaired pilot, build log and aggregate](https://github.com/hearsay-tools/squeal/actions/runs/52132230885). The durable snapshot is [evidence.tar.gz](/p/squeal/tasks/e94079b0-3d1d-44e2-a28f-ddd388f564c7/files?artifact=ee1afb23-37b1-4df9-9346-40ead7213210).

The full matrices use Node 26 and Linux. A separate Node 22 floor run and these independent matrix scenarios on macOS were not run. Root lint/typecheck and a new root JavaScript build were not run for this Rust-only range. This review is not release authorization: passing full-suite CI for the exact release commit remains required.

## Repaired blocker

The earlier head `1195f9bede13aa4352ace18882eaf7fc3a9074d0` failed the independent permanently held node:test-host pilot [52128019134](https://github.com/hearsay-tools/squeal/actions/runs/52128019134), probe `f70bf29d3293074585fc0a8ea6651035767c5e98`.

In both head rounds, changing linked package code and its lockfile immediately after `start` returned left pathless status and JSON saying 30 current, zero failures at about 36.812 seconds. Base retained the first-look marker and showed unknown, exit 3. Stable did not show an old pass at that checkpoint. The independent plain run failed five of thirty files. The named wait gave exit 3/no verdict, although its nested selection still described the old current pass. This was an actual lost freshness withdrawal, not an exit-0-only complaint. The coordinator accepted it as FAIL and stopped the proposed ten-round run on that version.

The repaired head rechecks install fingerprints after 1, 2, 4 and subsequent bounded pauses, at most 30 seconds, until the first whole inventory. A mismatch withdraws results without requiring the failed or held runner to answer. A partial inventory does not retire that responsibility. The new source and full runs close this finding.

## Full evidence

The fixture has thirty test files. Five import a private linked package before the test callback. A package change makes exactly those five fail in a separate plain runner invocation. Each side has a private HOME and store. Base, head and stable alternate; run counters and database snapshots detect reruns. CPU affinity is two processors for the lag series. Large fixtures have about 2,035 tracked files, including 1,970 fillers.

Every runner has:

- 150 unchanged-start rows: fifty each on base, head and stable;
- eighteen stopped package-code-plus-lockfile changes: six per side;
- thirty ownership/install seam rows: ten cases per side;
- 150 lag rows: ten per side in each of normal, large, broken, hang and hang-two;
- three 300-second idle CPU samples, one per side.

There are no fixture errors, missing rounds or bad plain-run oracles. All head package-change rows avoid a wrong current claim. All head unchanged starts are current without another execution or stored run.

### Unchanged linked starts

Seconds, median / p95. `start` is the shipping command's wall time until its response. The first status is a separate command immediately after that response. Both costs are reported because head now returns from `start` before the runners finish their first listing.

| Runner | Side | `start` | First `status` |
| --- | --- | --- | --- |
| node:test | base | 1.557 / 1.869 | 0.0077 / 0.0112 |
| node:test | head | 0.303 / 0.566 | 0.148 / 0.234 |
| node:test | stable | 0.626 / 0.859 | 0.327 / 0.400 |
| Vitest | base | 0.713 / 0.727 | 0.0059 / 0.0063 |
| Vitest | head | 0.125 / 0.129 | 0.0679 / 0.0717 |
| Vitest | stable | 0.425 / 0.437 | 0.197 / 0.208 |

Each cell has fifty observations. Each side has zero unknown starts and zero reruns. The improvement is not time hidden in an extra test run.

### Package change immediately after `start`

Time from the completed write until a JSON status no longer calls all files current with no failure. These are polling upper bounds, including the status call's duration.

| Runner | Case | Base median / highest | Head median / highest | Stable median / highest |
| --- | --- | --- | --- | --- |
| node:test | normal | 0.228 / 0.502 | 0.871 / 1.073 | 1.253 / 1.610 |
| node:test | large, two processors | 0.208 / 0.250 | 0.797 / 0.970 | 1.203 / 1.326 |
| Vitest | normal | 0.192 / 0.646 | 0.724 / 0.805 | 1.051 / 1.197 |
| Vitest | large, two processors | 0.180 / 0.506 | 0.512 / 0.543 | 0.645 / 0.668 |

Each cell has ten observations. The human's accepted linked-package observation bound is thirty seconds, as relayed by the coordinator for row 613.

For a permanently broken first runner, every round reads pathless status, JSON, a named `status --wait`, PostToolUse and Stop at 5, 35 and 60 seconds. For a held first host, and for node:test and Vitest held one after another, it reads them at 35 and 90 seconds. Calls at a checkpoint run concurrently so one reader cannot shorten another reader's window.

At every checkpoint of 35 seconds or later, head has zero old-pass claims, including the named selection and hook output. All shipping hook calls exit 0 with meaningful context or silence; an exit 0 from a hook is not treated as a test verdict. Named waits on an unavailable runner return 3 rather than success. After releasing held hosts or restoring the runner, all one hundred head settled named waits return 1, matching the plain failure. Stable's permanently broken-runner recovery remains exit 3 in these fixtures; head does not inherit that limitation.

### Ownership and install seams

Each runs once per side per runner. Zero head-only faults:

1. Package index code alone, without changing its version or lockfile.
2. Lockfile alone, with no install.
3. Link replaced by another folder with equal content.
4. Link replaced by another folder with unequal content.
5. Two install roots, only the second changed.
6. Stable serves the same worktree between head registrations, with a package change.
7. Base serves it between registrations, with a package change.
8. Genuine older inventory row restored with its original registration stamp.
9. Genuine newer inventory row restored after an earlier database snapshot, retaining its original stamp.
10. Package changed during a real fingerprint read, triggered by Linux inotify on opening a padded valid lockfile.

The inventory-restore fixture uses SQLite backup into the same database. An earlier copy-file/WAL variant caused SQLite I/O errors; those pilot rows were fixture errors and were replaced before the full matrix.

Code-only changes still show the old pass at 35 seconds on base, head and stable, despite a failing plain run. The same issue exists without this range; it is recorded here as a pre-existing limit, not a blocker of this change. Lock-only changes remain passing, as the plain run does. Unequal links, second-root changes, registration-stamp mismatches and the during-read change do not preserve a wrong pass on head.

### Idle CPU and exit policy

One runner remains broken beside a working runner, with unchanged package identity. The daemon's own user plus system CPU over 300 seconds:

| Fixture | Base | Head | Stable |
| --- | --- | --- | --- |
| node:test primary | 0.92 s | 0.90 s | 0.35 s |
| Vitest primary | 0.83 s | 0.86 s | 0.29 s |

All remained alive through that observation. In the following separate start with `idleExitMinutes` and `unusedExitMinutes` set to 0.05, base and head remained alive at thirty seconds; stable ended at about 3.57 seconds. These are actual observations. Per the coordinator and @6524.37, Rust uses fixed limits: ten minutes without use when ready, thirty minutes without progress otherwise, or sixty seconds without a worktree. The settings therefore do not impose a three-second Rust deadline. The coordinator's longer confirmation is separate evidence, not this reviewer's run. No resource or exit regression attributable to part A was demonstrated.

## Source contracts and next-wave inputs

The stored fingerprint map is written with the ledger/inventory transaction, qualified by registration time. A different registration cannot borrow a matching-looking row. A whole inventory retires the startup comparison; a partial inventory cannot. Until then, linked installs continue to receive bounded comparisons even when their first runner never lists successfully. A changed install withdraws old results independently of runner recovery.

A fresh registration has no inherited first-look marker to owe. The known slow first-Stop fault and the older stop-delivery test issue are separately attributed by the coordinator; neither is a reason to reinterpret this row's source. Their other workers' figures are not counted as runs here.

Future changes must preserve registration ownership, keep the continued comparison until whole inventory, and distinguish an honest unknown/no-verdict response from a current pass. Keep the 35-second permanently broken and two-held-runner cases: the earlier passing ordinary startup series did not catch that failure mode.
