FAIL 6c09adf5c10f4f8c9f8d756d52a46ff120a98a7e

One proven blocker: an ordinary broad edit in a mixed native/container worktree kills that worktree's validation owner. The review stays on the pinned candidate, including checks completed after the repair began.

## Verification

Range: `3e5671ebb361014f304d5becd5d70089cdc2e5dd..6c09adf5c10f4f8c9f8d756d52a46ff120a98a7e`. Independent invariants were recorded from the base before reading the author's handover. All eight changed files and the affected scheduling, cancellation, acceptance and process-ownership callers were read. Experiments used exact release binaries built separately from these two commits; each artifact records its source SHA. Builds and experiments ran on GitHub's free Linux runners. No heavy work ran on the review host.

- Run **52054066892**, both sources: `pnpm install --frozen-lockfile`, `pnpm run build`, `git diff --exit-code -- plugins`, `pnpm run lint`, `pnpm run typecheck`, `cargo fmt --check` and `cargo build --locked --release -j3 -p squeal-cli` passed. The workflow's subsequent test invocation named the nonexistent `engine` integration target; that invocation is excluded from evidence.
- Corrected independent proof, **52054674598**: `cargo test --locked --release -j3 -p squeal-engine --test assembly an_edit_that_reaches_every_file_opens_several_runs -- --include-ignored --test-threads=1`, with real pytest 9.2.0. The head's two new tests, overlaid onto otherwise unchanged base source, give **0 passed, 2 failed** on base; **2 passed, 0 failed** on head. Both base failures wait unsuccessfully for concurrent runs. Head scheduler `--test many`: **13 passed**. The container assembly tests use the repository's Docker stand-in; the experiments below use real Docker.
- Exact-head CI: Private material **52049972435** and Rust parity **52049978174** passed. Rust **52049975396** failed: Linux's held-route-lock registration test and macOS registration/rest, moving-name, comparison and analysis-status tests are red. The handover supplies prior occurrences for all named failures except `analysis_waits_for_code_and_oxlint_on_each_revision`; its log reports `bench-status --fresh --json` unavailable/stale. That failure remains unclassified. This review does not claim a green full-suite gate.
- This is a report-only change. `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/containers-four.md` exits 3 in the report checkout: revision 0, no daemon validating and no listed test files. This is unavailable affected-test evidence, not a pass. No local full suite was requested. The required load experiment is not the repository's formal benchmark; that release gate remains separate.

## B1 — a mixed-project broad edit kills its worktree owner (proven, blocking)

Location: `rust/crates/squeal-scheduler/src/plan.rs:369–371`, calling `allocate()` with an empty selection; `rust/crates/squeal-scheduler/src/width.rs:196`, reading `files[0]`.

Smallest observed setup:

1. Register two actual linked worktrees in one clone. Each has 12 native pytest files, 12 Docker pytest files and 12 Docker node:test files. Coverage is off; containers use a local image containing real Python, pytest and Node. Each test reads a project-wide imported module and initially passes with `N=1`.
2. In the first worktree only, replace the three imported modules with `N=0`; rewrite their comment-only conftest/setup files. These are normal broad edits. No daemon is killed, pool is falsified or source instrumented.
3. Wait for current results and compare every file with the real plain runner.

The base settles **36/36 current correct failures**. The head loses the first worktree's owner; an observed status has **20/36 stale files**, no queued/running work and daemon-down validation for that tree. Passive daemon stats report one owner failure. The clone daemon and the second worktree remain alive: the failure is specifically the first worktree's validation owner.

The failure reproduced on the unchanged exact release three times: **52055086195**, **52055652456**, **52055807356**. The last run externally traced writes without changing the binary and captured:

```text
thread 'engine-…' panicked at crates/squeal-scheduler/src/width.rs:196:23:
index out of bounds: the len is 0 but the index is 0
```

The scheduling loop can keep `Kind::Edit` after a lane waits for a permit, advance to a lane containing only background work, and obtain an empty `pick()`. The new slot scheduling makes the ordinary mixed-project edit above reach this path. The coordinator identified a rarer pre-existing form involving a broad Vitest edit beside a background-only slot lane; the observed regression is the newly reachable native/container edit path, not a claim that the indexing precondition was safe everywhere on base.

This breaks continued validation after a normal edit. Bounded repair: reject or skip an empty selection before allocation, including when advancing between lanes after a refused/pending permit. Preserve cancellation, result keys and permit accounting. Add a scheduler regression with an edit lane waiting beside a background-only slot lane, then repeat this real mixed-project setup on base and repaired head. Whether a subsequent hook or command revives the failed owner and delivers its pending failures is reserved for the repair review; it was not established by this trace.

The first mixed-project smoke also contained an overly strict later overlap barrier requiring all three projects to start while slow runs occupied the pool. Its base timeout is a probe limitation, excluded from B1. The first edit and the panic precede that barrier.

## Required run 1 — broad edits and delivery

Run **52055707933**, base and head separately for native pytest, Docker pytest and Docker node:test: **all six histories completed**. Each uses two real linked worktrees and 12 files per project. There are **40 broad-edit rounds per runner**, 20 editing both trees and 20 making a second edit after actual test-start markers show that runs of the preceding edit entered the test body. The latter runs have a 30-second delay, cut by the following edit. Changes cover imported modules, conftest/setup and runner configuration, including pytest import modes.

Each side/runner has 60 tree-edit observations. All **4,752 file judgments**, including initial/restoration/xdist checks, agree with a separately invoked real runner and are current. No superseded result settled a newer edit in these histories. Every test body and plain invocation is real; pytest is 9.2.0, Python 3.13, Node 26.13.0.

The offline notification audit checks **360 edit boundaries** and **2,880 check transitions**. Each failure boundary names all 12 affected files once; each recovery reports exactly 12 recovered checks. Boundaries without a verdict change have no transition. Draining the boundary and calling it again produces no duplicate output. Recovery text is aggregated, so this is not a claim that recovery output lists every filename.

Import-mode changes and `pytest-xdist -n 2` pass against the same plain options. Shared session and first-full controls are recorded separately below rather than included in the uniform-result history oracle.

## Required run 2 — paired four-processor load

Run **52057410594**, one four-processor runner, base then head for each runner: 100 files per project, two linked worktrees, two pure imported-module slow/edit/cut rounds with a six-second hold after both trees enter test bodies, followed by a two-second blocked-store interval. All **4,800 file judgments** are current and match the plain runner after the final edits and store release.

The approximately 100 ms sampler counts the daemon and descendants plus every process returned by docker top, deduplicating host PIDs. Test invocations exclude discovery probes and shell clients; node:test's parent and test child are counted as one invocation, with its child process counted separately below. CPU is the sum of sampled per-process lifetime maxima and can miss short-lived processes. RSS sums resident bytes without deduplicating shared pages. Managed-container plain-oracle processes can be sampled too; native plain oracles are outside the daemon descendants. Compare base/head within a runner, not between different runners.

| Runner | Peak summed RSS MiB, base / head | Head / base | Peak all sampled processes, base / head | Peak test invocations, base / head | Sampled CPU seconds, base / head |
|---|---:|---:|---:|---:|---:|
| Native pytest | 150.38 / 199.98 | 1.330 | 4 / 5 | 3 / 4 | 149.01 / 150.34 |
| Docker pytest | 323.74 / 336.24 | 1.039 | 21 / 27 | 2 / 3 | 77.22 / 76.69 |
| Docker node:test | 1263.27 / 1265.08 | 1.001 | 29 / 29 | 8 / 8 | 78.40 / 75.76 |

No measured memory ratio exceeds 1.5. Process, memory and capacity peaks need not occur in the same sample.

| Runner | Peak leased flights, base / head | Actual test invocations in samples containing only unleased work, base / head | Peak kept containers, base / head |
|---|---:|---:|---:|
| Native pytest | 3 / 3 | 2 / 2 | 0 / 0 |
| Docker pytest | 2 / 3 | 2 / 2 | 2 / 2 |
| Docker node:test | 2 / 3 | 8 / 8 | 2 / 2 |

The leased pool never exceeds three on four processors. Unleased capacity peaks at eight **file charges**, not eight scheduler flights. Pytest's two edit flights each run one four-file pytest invocation. Node's two edit flights each launch four file invocations, totaling eight invocations and sixteen Node processes including their test children. Thus unleased node:test already exceeds the processor count on base as well as head. There is no observed head-only crossing of that limit. The two kept containers are one per project/worktree and are separate from flight counts.

The blocked-store interval ends with correct results; the scheduler's running and unsaved slot guards were also read. These load cells use one project per daemon/worktree configuration to avoid B1. Sharing permits with additional clone daemons was inspected through the unchanged host-pool boundary; it was not independently saturated here. Mixed-project scheduling remains subject to B1.

The earlier **52055707921** also gives 7,200 correct file judgments, but its sampler missed Docker-exec test PIDs and its 0.25-second hold cut before additional slots could open. Its resource figures are excluded. The corrected run has no sampler errors.

## Required run 3 — stop, branch switch, raw kill and restart

The six cleanup jobs in **52055707933** all completed. Each action happens after test-start markers prove slow runs are inside test bodies. Each restart and branch recovery is judged against the real runner: **1,008 file judgments**, zero wrong/stale answers.

`stop` addresses tree 0. The surviving native test process and the one kept container belong to the still-registered tree 1; they are not a leak from the stopped tree. Switching both trees back to their good revision gives correct results and ends their old test runs. A kept container for the other registered tree is expected.

A raw `SIGKILL` of the clone daemon leaves, after the 15-second observation window, **two native pytest processes**, or **two Docker-pytest shell clients and two kept containers**, or **two Docker-node kept containers and no surviving sampled client**. The counts are the same on base and head. Restart still gives correct results. Thus the literal requirement of no leftovers after raw kill is not met by either version; it is a baseline limitation, not a new blocker in this range. The harness stops both registered trees at the end.

## Session-sharing controls and remaining limits

The settled-session repeat **52056748808** waits for all selected results to be current and runners to be idle before invoking plain pytest. On base, the first full Docker pytest pass has two failures in each tree with an exclusive-file fixture; a port fixture has two failures in one tree. Plain pytest passes after settlement. Head also has first-full file/port collisions. Every settled broad-edit file/port observation passes in both versions in this repeat. These are pre-existing shared-session hazards, not a second proven blocker. The longer two-second-fixture repeat **52057410577** confirms first-full collisions on native pytest as well as Docker pytest on both base and head. All 32 settled broad-edit file/port observations across the two repeats pass.

The order control already differs from plain pytest on base: the first full pass yields 5 passing and 7 failing files; after a broad edit, 1 passes and 11 fail. Plain whole-session pytest passes. Head gives the same order outcomes. Existing splitting across independent pytest invocations cannot preserve this session-wide counter.

### Published-package comparison

Public release assets were downloaded and verified against their published descriptors, including each beta binary digest. Five fresh clones with two registered linked worktrees give ten first passes per version/runner, each with a two-second exclusive-port session fixture and 12 files. Plain pytest is invoked only after selected results are current and test processes have stopped.

| Public package | Native first passes with failures / 10 | Docker first passes with failures / 10 |
|---|---:|---:|
| 0.1.812 | 9 | 6 |
| 0.2.0-beta.233 | 9 | 0 |
| 0.2.0-beta.234 | 8 | 10 |

Runs **52058204489** and **52058651160**; all 60 plain-runner answers pass. The first stable Docker oracle assumed the newer mount destination and failed before judging; the corrected run uses the actual bind-mount destination and supplies its ten observations. Stable's CLI has no hook subcommand; its explicit start supplies the first-pass registration. Its unsupported initial hook calls are not test failures.

Without a project slot limit, stable already runs pytest sessions beside each other and has this failure class. The explicit pytest[].slots.max: 1 comparison, **52058823258**, gives **0/10 first passes with failures on stable and 0/10 on beta.234**; all 20 plain invocations pass. Beta.234 honors the project's serial limit in a container.

The beta.234 follow-up **52058758940** registers only one active worktree, containing one pytest project in one container. Three fresh trials have 7, 7 and 10 failed files after all processes stop. The same failed files remain current after ten more seconds of quiet and status polls; no automatic recovery is observed. Each first Stop hook delivers those failures to the registered session, with [setup] [Errno 98] Address already in use at docker/conftest.py:4. The next Stop hook is empty. Concurrent file sessions within a single project/container suffice; neither another active project nor another active worktree is required. This is the existing default session-sharing limitation, with a working project slot limit, not a second part-four blocker.

The reviewed current-key acceptance, cut ownership and unsaved-run guards remain in place. The per-runner histories pass; the mixed-project owner panic prevents treating them as proof that the combined configuration is sound. Combined multi-project scheduling must be repeated after B1's repair. No nits or unrelated cleanup are requested.
