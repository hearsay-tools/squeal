PASS ba6e08b64c410011df31a1a255e04c6f58d15dfe

# Independent review: tier listing (032-1031)

Scope: one commit against parent `162837130a47da0b0cb3861f3f6ea814d72082f4`; product code unchanged by this review. Blockers only. Builds and experiments ran on GitHub-hosted Ubuntu free runners, never on this host or boat.dev.

## Invariants written before the diff

A current pass requires every read in its exact key. A persisted name is insufficient unless its test/project identity and observation kind agree with the live published key. New module loads, directory/missing/link inputs, shared-store history, cancellation and concurrent completion must not convert an unkeyed read into a current pass. A second dependency-only edit must invalidate without a named wait or retry. Coverage and runner choice cannot weaken that proof.

## Verification

Build/test run [52079426350](https://github.com/hearsay-tools/squeal/actions/runs/52079426350) checked both exact source revisions. `pnpm install --frozen-lockfile`, lint, typecheck, build and cargo fmt completed. Generated plugin drift exists on both sides and was recorded; release binaries use the bundles built from each exact source. Rust targeted tests: parent known_reads 8 passed; head known_reads 9 passed and the new keying unit test passed. Independent wrong version replaces recorded membership/kind validation with mere record presence: both author tests fail at runtime (exit 101), not compile time. The exact candidate's [Rust workflow](https://github.com/hearsay-tools/squeal/actions/runs/52076055033) and [Rust parity workflow](https://github.com/hearsay-tools/squeal/actions/runs/52076057809) both completed successfully at `ba6e08b64c410011df31a1a255e04c6f58d15dfe`; these are available CI evidence, not hand-run suites. The required adversarial experiments below are independent. No performance benchmark or full TypeScript suite is claimed.

## History and lifecycle

[52087393301](https://github.com/hearsay-tools/squeal/actions/runs/52087393301): both exit codes zero in each empty/stable/beta.207/beta.234 cell. Each side compares 45 empty-store answers or 53 answers after public-version fill, with numerical plain-run values and exit codes checked. Persisted reads plus restart, simultaneous gated new reads, stop/restart after reading, sibling worktrees sharing the common store, both branch switches, and node:test to Jest at the same project/test identity all match. Each new dependency is edited again without a healing command.

The stop gate proves a read before stop; it does not prove a stop precisely after the observation-record transaction and before index publication. That exact interval remains experimentally unverified. In source, `walked` runs before merging the current report; genuinely new growth invalidates keying before another completion can claim settled inventory. `settled_inventory` requires the ready, published, fresh index with no pending invalidations/withdrawal. A restart builds a fresh inventory from the persisted union.

## Paired edit matrix and listing counts

[52087190047](https://github.com/hearsay-tools/squeal/actions/runs/52087190047): 32 cells: four runners × coverage off/on × empty/public stable-filled stores × exact/diagnostic-counter executables. Each cell runs both source revisions. Every side completed 72 edits: eight edits for each of the eight dependency kinds, plus eight edits of the newly learned module. This leaves **64 in-worktree edits per runner/side/cell**, beyond the required 60, and eight outside-root edits. The matrix contains 4,608 edit comparisons. All **4,096 in-worktree comparisons pass**, with no invalid plain-run numerical oracle. All corresponding base/head edit classifications and final outcomes agree.

Each mutation records actual file contents, selected dependency, numerical intended value, independent plain-run value and exit code, passive per-file `status --json`, key and persisted run provenance. No named wait, forced run or retry is used after a matrix mutation. Initial public-version fill and explicit startup are setup only. Node/pytest generic data reads use their declared per-test inputs; module-only dependencies remain undeclared. The dedicated Vitest promotion probe exercises observed data-to-module promotion without such declarations.

The raw workflow is **red on both sides in every cell**: outside-root misses are deliberately retained. Per side, of 256 outside-root edits, 64 compare correctly, 112 end with a wrong current verdict, and 80 cannot prove a new correctly keyed answer. None of those 192 misses is called passing, and none is a head-only regression. See the baseline findings below.

Independent counter builds add only append-only tracing at full runner-list request submission and key inventory construction. Exact release executables are tested separately. The table totals the per-edit deltas over all 72 mutations, including outside-root cases; the archive retains every edit's individual counters and values. Whole-list requests mean `host.test_files` for the three JavaScript hosts and `worker.discover` for pytest; these are separate from key-inventory construction. They are operation counts, not elapsed-time measurements. This correctness workload does not establish a throughput improvement or reproduce the reported 25-file timing.

| Runner | Coverage | Seed | Whole-list requests base/head | Key inventories base/head |
| --- | --- | --- | ---: | ---: |
| jest | off | 0.1.812 | 36 / 36 | 84 / 84 |
| jest | off | empty | 35 / 36 | 83 / 84 |
| jest | on | 0.1.812 | 36 / 36 | 84 / 84 |
| jest | on | empty | 37 / 37 | 85 / 85 |
| node | off | 0.1.812 | 39 / 41 | 83 / 85 |
| node | off | empty | 36 / 36 | 80 / 80 |
| node | on | 0.1.812 | 41 / 43 | 85 / 87 |
| node | on | empty | 35 / 35 | 79 / 79 |
| pytest | off | 0.1.812 | 610 / 607 | 630 / 629 |
| pytest | off | empty | 487 / 494 | 510 / 518 |
| pytest | on | 0.1.812 | 503 / 501 | 534 / 540 |
| pytest | on | empty | 484 / 485 | 510 / 510 |
| vitest | off | 0.1.812 | 43 / 47 | 91 / 95 |
| vitest | off | empty | 50 / 50 | 98 / 98 |
| vitest | on | 0.1.812 | 47 / 44 | 95 / 92 |
| vitest | on | empty | 49 / 50 | 97 / 98 |

Across the eight extra module-only edits in each JavaScript counter cell, there are zero whole-list requests per edit on both revisions, while the key inventory changes once per edit. Newly observed/directory/missing-name cases retain listing work. The author's deterministic known-read assembly test separately asserts zero additional key steps for the recorded-only case and additional steps for a genuinely new read, and rejects the wrong implementation.

## Findings

**Blockers: 0.** No proven break introduced by this one-commit diff. No nits or unrelated repairs are proposed.

**Proven pre-existing behavior, outside this range:** [52087393335](https://github.com/hearsay-tools/squeal/actions/runs/52087393335), all four Vitest cells (coverage off/on, empty/stable-filled). Fixed test reads `entry.cjs` and `choice.json` as data, then loads entry as a module. Both revisions publish a new correct pass after that switch. Create `choice.js`, which Node resolves ahead of `choice.json` and which loads a previously unread leaf with value 1: the plain run fails, while both revisions keep the previous current pass and key. Edits of choice.js and its new transitive leaf are also missed. This probe does not establish a regression in the commit and is not counted as passing.

**Baseline outside-root behavior:** dependency-only edits are not reliably invalidated on either revision. The full matrix records identical outcomes on both revisions. A separate public stable-only comparison at default coverage is recorded below. These mismatches remain explicit, with no unknown or stale answer counted as a pass.

## Public stable comparison requested after the verdict

[52093634588](https://github.com/hearsay-tools/squeal/actions/runs/52093634588), one GitHub-hosted job, `comparison=0`, no fixture errors. Public stable uses its own downloaded launcher/package and fresh private home/store per runner/trial; no Rust records are imported. The actual config omits `coverage`, using each implementation's default. Each public stable case is reproduced twice; outside-root cases are also reproduced twice on the reviewed beta source. The outside-root module starts at 0 with a correct current pass, then only that dependency becomes 1; each plain run computes 1 and exits 1. Each final status is pass/current after the bounded passive observation.

| Case | Public stable 0.1.812 | Reviewed beta source | Classification |
| --- | --- | --- | --- |
| Vitest promotion: create `choice.js` beside the required `choice.json` | Wrong current pass, 2/2 | Wrong current pass in all four paired coverage/store cells above | Proven pre-existing wrong pass; neither implementation honestly withdraws the pass in this case. |
| Outside-root dependency-only edit, all four runners | Wrong current pass, 2/2 per runner | Wrong current pass, 2/2 per runner | Proven pre-existing wrong pass on both; not merely stale/unknown. |

| Outside-root runner | Stable 0.1.812, failing edit | Reviewed beta source, failing edit |
| --- | --- | --- |
| Vitest | current/pass, 2/2 wrong | current/pass, 2/2 wrong |
| Jest | current/pass, 2/2 wrong | current/pass, 2/2 wrong |
| node:test | current/pass, 2/2 wrong | current/pass, 2/2 wrong |
| pytest | current/pass, 2/2 wrong | current/pass, 2/2 wrong |

None of those 16 failing outside-root edits yields an honest not-current answer. Changing the dependency back to 0 agrees with the existing pass but proves no rerun. Stable's promotion case also misses subsequent failing choice/transitive-leaf edits. The reviewed source itself still declares version `0.1.812`; its identity here comes from the exact candidate release artifact at the pinned SHA, distinct from the public stable package, rather than from `--version`.

## Why the changed shortcut fits

`recorded` requires the same `(project, test path)` and path membership, and requires prior module membership when the new observation loads that file. A data-only read cannot authorize a loaded-module shortcut. `files_read` refuses directory/recursive observations, malformed fields, and the caller excludes environment growth. The shortcut asks before merging this run's observations. A genuinely new merge invalidates the keying generation before a later completion can use it; settled inventory requires the ready, published, fresh index. Shared-store updates fence or rebuild affected keys, while startup takes a new inventory of the persisted union. The mixed-history experiments exercise these consumers rather than only the helper predicate.

The exact after-record-commit/before-index-publication interruption remains **unverified experimentally**, as explained above; the real-CLI stop probe establishes only the test read before stop. It is not labelled a proven race or a blocker. Nothing in this review authorizes a release beyond the repository's normal release checks.

## Evidence and handoff

[Preserved independent probe evidence (tar.gz)](/p/squeal/tasks/55a77e57-94af-4423-a894-80860106b3bb/files?artifact=136d21a2-c9d3-4b7a-8e0c-db04848a32bf), SHA-256 `221aebc1681a1a45ff19d0027a9daca64378c008d08349b0050ea0b82ac1e431`. The archive contains the invariant draft, probe/workflow sources, targeted ordinary/mutant logs and exit codes, every final matrix/history/promotion comparison with values, per-edit listing counters, and the public stable follow-up. It excludes disposable worktrees, private stores and duplicate snapshots. GitHub run links above provide the execution provenance. Initial probe setup failures were repaired before these final runs; no abandoned fixture run is used to establish a product finding.

No product, board or specification changes are part of this review commit. Baseline limitations above need their own scoped decisions; they are not silently fixed or promoted to candidate blockers here.
