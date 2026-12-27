PASS 2ba5c2a975abffecafd1d5e010450f649d4e72bc

Second look, limited to `6c09adf5c1..2ba5c2a975abffecafd1d5e010450f649d4e72bc`. The earlier review is retained below. **No blocking findings remain in this repair review.** Only `plan.rs` changes product behavior: after an edit lane cannot obtain its next permit, `try_kind` keeps only other lanes' actual edit entries in that edit attempt. Background-only files stay queued for a background turn. Actual edits, including older ones, remain eligible. The rest of the delta adds regression tests. The separately reviewed repair on the pre-part-four base is not re-reviewed here.

## Second-look verification

Release binaries: original base `3e5671ebb361014f304d5becd5d70089cdc2e5dd`, failing control `6c09adf5c10f4f8c9f8d756d52a46ff120a98a7e`, repaired head `2ba5c2a975abffecafd1d5e010450f649d4e72bc`. GitHub free four-processor Linux runners only; no heavy work on the review host. Old releases are the unchanged saved artifacts from **52054066892**; repaired release **52064553984** records its exact source SHA. Frozen pnpm install, build, no plugin drift, lint, typecheck, Rust fmt and the release CLI build pass on the repaired source.

Focused release scheduler tests, **52065704720**, `cargo test --locked --release -j3 -p squeal-scheduler --test many -- --test-threads=1`: **16 passed**. This includes the waiting/refused permit cases beside background-only slot lanes and an older edit beside another runner. The new engine test is discussed separately below; its first failure is not counted as a pass. The mixed engine regression is 19/20 on head and 18/20 overlaid onto the original base; its identical Docker stand-in failure is classified below, not counted as green. Exact-head Rust CI **52061410382** currently has Linux x64 and ARM Cargo and macOS Cargo green, but macOS engine-rest fails `moving_folder::a_folder_that_moves_all_the_time_costs_no_run_and_no_runner` (`watch: Dropped`, then cleanup DirectoryNotEmpty), and daemon-registration has eleven failures including rest fixture barriers, quiet catch-up and publication comparison. The macOS plain-rest job is still pending. These red jobs are recorded, not claimed green or classified as new failures of this delta. Private-material check **52058142234** passes. A fully green release-CI gate remains unavailable. Affected report-path `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/containers-four.md` reports revision 0, no daemon running and no listed test files: unavailable evidence, not a pass. No local full suite was requested. The required load experiment is separate from the formal release benchmark.

## B1 — closed by the repair

Real-runner experiments **52065660315**, with two actual linked worktrees and three projects of twelve files each: native pytest, Docker pytest and Docker node:test. Only tree 0 is edited. Ten break/repair cycles on repaired head give **20 edits**, **36/36 correct current results per edit**, and the untouched tree remains **36/36 current passes**. Including initial passes, **1,512 file judgments** agree with the real plain runner. All **720 verdict transitions** are delivered once across forty tree/boundary checks; no duplicate, missing or wrong filename. Every following drain is empty. Twenty quiet observations have local, reserved and unleased charges zero and owner failure count zero.

The original failing head is run in three fresh clone/worktree setups. **3/3 controls** reproduce the same owner failure: sixteen current failures and twenty stale passes after the first ordinary break. The next status/Stop sequence reopens the failed root, and Stop delivers the first sixteen failures; after an explicit start/status read all thirty-six failures are current. Control delivery timing is retained raw, rather than claimed as the repaired head's once-only proof.

The former slow-run barrier waits for all three projects to enter test bodies within 35 seconds while their earlier bodies each sleep 30 seconds. That assumes a cross-project start order the permit limits do not provide. With finite two-second bodies on unchanged releases, repaired head has two actual native pytest invocations overlapping (base one); node:test has four and Docker pytest one in both. First Docker-body entry is **9.424 s on head versus 18.477 s on base**; all bodies end by **37.507 versus 52.349 s**. The repair preserves real concurrency. This barrier failure is not evidence that the projects' files became serial.

## Permit progress and priority

The paired mixed-project burst run in **52065660315** makes three blocks of eight rapid broad edits in both linked worktrees. After each block every final-sequence file actually enters its test body, is current and agrees with plain execution: **648 correct file judgments**, no owner failure or retained quiet charge. Mixed configuration keeps four containers, one per container project/worktree; its leased peak is two on head, and the B1 cycles reach three. These counts are separate from unleased foreground work, which reaches ten actual file invocations on both base and head.

**Ordering note:** the literal per-file wait bound in the brief is not met. After the last burst, tree 0 `docker/test_002.py` starts at **16.157 s on head against 1.109 s on base**, a **15.048 s** increase; the longest observed four-file invocation body in those bursts is **2.010 s**. Some native pytest files run sooner instead. The worst pending-file tail across the whole mixed queue is **17.235 s on head against 17.118 s on base**. The coordinator explicitly rules this nonblocking under process 6d: all results are correct, the whole edit completes at almost the same time and ordering among files of one broad edit is not promised. With several runners in one project configuration, a broad edit can bring one runner's results later and another's sooner.

The explicit priority comparison, **52067694789**, uses the same mixed configuration with finite one-second broad-edit bodies. Three named `squeal status --wait 60000 <docker-file>` calls per side return that file current and passing. Base response times are **8.717 / 8.809 / 8.808 s**; head **5.804 / 5.789 / 5.794 s**. The requested file is the first subsequent Docker file to enter its body in every trial. Three narrow Docker-test edits per side are made while the broad edit is already executing; their first-body times are **4.584 / 4.560 / 4.571 s** on base and **4.599 / 4.596 / 4.579 s** on head. Each edited file enters before any other subsequent Docker file, rather than waiting behind the broad edit’s Docker files. Other projects can continue their already launched work meanwhile. All **1,008 plain-runner file judgments** are correct, the six selected-file status answers are correct, and twelve quiet checkpoints have zero charges and zero owner failures. Named waits and narrow edits retain their priority; neither is slower on head in a material way. The continuous-edit comparison, **52067845633**, makes twenty broad edits two seconds apart for forty seconds in the same three-project setup. During the stream, native pytest / Docker pytest / node:test enter test bodies **68 / 14 / 240** times on base and **68 / 12 / 240** on head. Every runner progresses. Docker first enters at **6.567 s on base and 2.573 s on head**; the largest Docker entry gap during this window is **24.831 / 32.839 s**. Head native pytest reaches only four distinct files while edits continue (base twelve); the other eight run after the last edit. Both sides then settle all thirty-six latest files correctly, with the untouched tree correct and no permit retained: **288 file judgments**, zero wrong. This finite experiment demonstrates continued runner progress and complete recovery after the stream; it does not promise a result for each superseded input.

## Saturated comparison after repair

One paired repetition of the corrected measurement, **52065660315**, 100 files per runner, two linked worktrees, six-second saturated holds, cuts to the final edit and a blocked-store interval. Both sides' **4,800 file judgments** are correct and current. Native pytest, Docker pytest and Docker node:test run in separate load cells, as in the first look, with base then head on the same four-processor machine. The monitor includes every Docker exec PID via docker top. The first look's sampling limits apply: RSS sums resident pages, CPU sums sampled per-process lifetime maxima and oracle work can be included in managed containers.

| Runner | RSS MiB base / head | Head / base | Sampled CPU seconds base / head | Whole probe seconds base / head | Actual invocation peak base / head |
| --- | ---: | ---: | ---: | ---: | ---: |
| Native pytest | 160.64 / 200.99 | 1.251 | 107.57 / 112.60 | 108.931 / 113.087 | 3 / 4 |
| Docker pytest | 363.65 / 309.61 | 0.851 | 63.65 / 58.60 | 85.102 / 77.237 | 3 / 3 |
| Docker node:test | 1268.33 / 1266.42 | 0.998 | 62.91 / 65.24 | 74.459 / 75.777 | 8 / 8 |

No memory ratio reaches 1.5. Leased use never exceeds three on four processors. Unleased-only samples have two pytest invocations in each Python cell and eight node:test invocations, identically on base and head. Kept containers are zero for native pytest and two for each single-project Docker cell. There are no monitor errors. Neither speed nor memory shows a material new regression in this repeat.

## New mixed engine regression: first failure and paired repeats

`container::broad::an_edit_of_three_runners_at_once_tells_every_failure`, release mode with real Python/pytest and the repository's Docker stand-in, failed in **52064553984** after 21.77 s. The failure is at `container/broad.rs:209`, propagating `DockerUnreachable`: fake `docker rm` invokes cut on its missing **`broad-mix/live`** file. That file is the stand-in's live-container record, not a test-result file. No scheduler indexing panic is present. The same unchanged source then passes **3/3** repeats in **52065704720**. The required paired **twenty repeats per side**, **52067364376**, give **18 passed / 2 failed on base 3e5671ebb3**, and **19 passed / 1 failed on repaired head 2ba5c2a975**. Base uses only an overlay of the head’s broad regression test file and its module inclusion; product sources remain at the base. Both base failures (trials 5 and 10) and the head failure (trial 16) are the same missing `broad-mix/live` record during fake `docker rm`, at the same `broad.rs:209` unwrap. No missing test-result file is named. This reproduces the failure on the pre-part-four base and therefore does not establish a new part-four regression; the real-Docker result and delivery checks above are independent of this stand-in. The test is not a clean green check: every failed exit and full error remains in the evidence. The complete failure and repeat logs are retained; the initial failure is not silently discarded.

---

## First look — retained verbatim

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
