PASS fe5eac1b8a0c55fdda5f2c07618fa592c930a293

Joint review of `6286548b2da92f412b9b34d479044480b18fab19..fe5eac1b8a0c55fdda5f2c07618fa592c930a293`, beta.235's four integrated parts: container pytest open shells and concurrent verification, selective result-save classification, Jest failed-setup observation closure, and the empty-selection scheduler repair. This is the beta correctness review under process 6d and spec 032 D15.

## Verification and provenance

Own invariants were written from the base before the prior findings were read: current results must name the actual inputs; a save must invalidate every affected peer; a failed setup must end only its observation while retaining its prior reads; an open shell must prove payload completion; cancellation and stop must end owned work; dropping a lane from one admission pass must not lose queued work; version handover must preserve stored truth and reject old passes after edits. The four individual PASS reports were read after the joint source audit. No product code was changed.

[Independent paired builds](https://github.com/hearsay-tools/squeal/actions/runs/52066700474) check out both full SHAs. `pnpm install --frozen-lockfile`, `pnpm run build`, and `cargo build --locked --release -j2 -p squeal-cli` exit 0 on both. `pnpm run lint` and `pnpm run typecheck` exit 0 on head. Each version has its own JavaScript host generated from its source, including its own Jest observer. Before each native build, `cargo clean --release` removes the changed hosts, engine, daemon, scheduler and CLI crates; the logs prove those crates are recompiled from the corresponding checkout.

| Binary | SHA-256 |
| --- | --- |
| Base | `af6e1aea636f4522e6f60b030c1e0b47e5e80482cf33f64487e3622af3fbc27b` |
| Head | `362badf086477f5fee87623d34fb9a42a53ac1a67d05db2304a77d4f0827538d` |

All experiments ran on GitHub Ubuntu 24.04 with Node 26.13.0; pytest is 8.4.2, container Python 3.12 and Jest 30.2.0. No boat.dev machine or heavy review-host work. The probe scripts use `set +e`; the results below come from executed cells and actual runner outputs, not the workflow conclusion. Local Squeal has no installed dependencies or listed test verdict for this worktree; no local affected-test pass is claimed.

## 1. Mixed runners in two worktrees

[Full mixed-runner experiment](https://github.com/hearsay-tools/squeal/actions/runs/52068130763) executes 30 edits per worktree, twice: Vitest plus node:test, then Vitest plus pytest. This is 120 edits and 2,880 plain file judgments per version.

| Version and other runner | Edits | Initially all current | Failure notices | Recovery checks in four hooks | PID changes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Base, node:test | 60 | 56 | 720 | 720 | 0 |
| Head, node:test | 60 | 60 | 720 | 696 | 0 |
| Base, pytest | 60 | 59 | 720 | 720 | 0 |
| Head, pytest | 60 | 60 | 720 | 720 | 0 |

All 120 head cells are current and all 2,880 file verdicts match the plain runners. Five base cells exceeded the shorter 16-second polling window; head had 45 seconds. Those five snapshots are not counted as fully current. No current answer disagrees with a plain verdict, and all base failure/recovery notices subsequently arrive. Timings under these unequal windows are not a performance comparison.

Head's node:test worktree at step 1 has 24 current/plain passes but four empty hooks, after step 0 delivered 24 stale failure notices. The daemon PID remains unchanged. The log says the hooks withheld these files because their inputs could not be compared and then had no key. The first probe changed source again before testing a longer drain. Its report of permanent loss was therefore premature; it establishes the four-hook gap, not permanent loss or attribution to the selective-save change.

The [deciding recovery control](https://github.com/hearsay-tools/squeal/actions/runs/52072612689) repeats the original Vitest plus node:test cell on ten runners. Each runner takes turns on the exact base, head and replacement trees in rotated order. Each tree gets two concurrent worktrees, 30 broad edits per worktree per runner: 600 edits and 300 repair events per tree. Every edit first reads a new runtime file, unlike the first probe's three-file rotation. When four hooks do not report the complete recovery, ordinary hooks run every half second for up to ten seconds before Stop, status and two further hooks, all before the next source edit. Consumer rows and database snapshots are preserved before and after the gap.

| Tree | Repair events | Recovery checks owed | In first four hooks | In later hooks | Never delivered | Late events | Extra-hook delay, median / maximum |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Base `6286548b2d` | 300 | 7,200 | 6,936 | 264 | 0 | 11 | 1.007 / 1.309 s |
| Head `fe5eac1b8a` | 300 | 7,200 | 6,908 | 292 | 0 | 13 | 1.076 / 1.443 s |

Every delayed recovery arrives during the half-second hooks, before Stop/status. Both trees deliver all 7,200 failure notices exactly once and all 7,200 recovery checks exactly once. There is no wrong current file verdict, daemon PID change or duplicate final news. All terminal quiet status reads contain 24 current passes. A second snapshot can become incomplete after an earlier current one when the peer grows the shared read set: this happens in two base and four head cells. That uncertainty is reported, not an old pass asserted as current.

The replacement's complete counts and its three integrated runs are in [landing-beta-236.md](https://github.com/hearsay-tools/squeal/blob/cez/60735288-rev-236/docs/specifications/032-rust-core/reviews/landing-beta-236.md). The four-worktree pilot is excluded from these denominators; it also delivered every recovery, with one base check arriving 1.282 seconds late.

Each project has 12 Vitest files and 12 files of the other runner. The worktrees share a clone/store but have separate registered sessions and edited files. Each edit changes both broad imported modules; each alternates a break and repair with unique source content. Runtime reads rotate through three extra inputs, growing shared read sets while the peer also runs. Both worktrees are exercised concurrently. Read-only snapshots establish current results before delivery; no manual run or named promotion makes a measured edit finish. Plain Vitest JSON, Node TAP and pytest JUnit results provide independent per-file verdicts.

## 2. Real Docker pytest lifecycle

[Paired lifecycle run](https://github.com/hearsay-tools/squeal/actions/runs/52068130763) and [host-cleanup control](https://github.com/hearsay-tools/squeal/actions/runs/52068430569) each execute nine cells per version:

| Cell | Base | Head |
| --- | --- | --- |
| First pass, 12 pytest files | Matches plain pytest | Matches plain pytest |
| Broad source break and repair | 12 current failures, then 12 current passes | Same |
| Broken conftest | Unknown, no old current pass; plain pytest exits 4 | Same |
| Repaired conftest | 12 current passes, plain pytest exits 0 | Same |
| Explicit Docker stop/start, then source break and repair | Both Docker commands exit 0; all 12 results agree | Same |
| Kill Squeal with active held pytest; release, ordinary-hook recovery, then repair | 12 current failures, then 12 passes; plain runner agrees | Same |

The first cell plus the eight following observations account for nine actual cells. Every ordinary result cell has 12 judged files; the intentional conftest collection failure is counted separately as no test verdict, never as a pass. Plain pytest runs in the selected container. The pre-kill process list proves pytest is active, and only the fixture's recorded native daemon PID is killed.

After `squeal stop`, both versions have zero managed containers, zero fixture daemon PIDs and zero Docker scratch directories. The cleanup control additionally lists all host commands naming the fixture: none remain, including Docker clients. This tests cleanup after both interrupted and ordinary runs.

## 3. One used store, base to head to base

[Used-store and strong setup control](https://github.com/hearsay-tools/squeal/actions/runs/52068282875): two worktrees, 12 Jest files each, one store used throughout `base -> head -> base`. Eight source break/repair cells seed its history. Each handover then checks, in both worktrees: code changed while stopped; its source repair; a setup-only throw starting from that proved pass; and setup-only repair. This is 24 executed cells with 12-file plain-Jest judgments, plus four saved-result reads.

Both versions read all 12 prior saved passes as current before the next edit. All four stopped-code edits yield 12 current failures, not an old pass. Every source repair yields 12 passes; every setup throw changes the proved pass into 12 failures; repairing only setup restores all 12 passes. All file verdicts agree with plain Jest. The final store has two worktrees, 89 runs, 412 result rows and 24 revisions. The same store remains usable after return to the base, without a schema repair or reset.

The summary's literal `expected: 28` is a harness denominator typo: the recorded sequence is eight seed cells plus two handovers × two worktrees × four cells = 24. All 24 rows and all plain results were inspected. The earlier store probe began its setup throw from already failing source; it is superseded by this stronger control for that assertion.

## Joint boundary findings

**Zero proven blockers. The original permanent-loss finding is withdrawn.** It was based on four empty hooks followed by another source edit. The deciding control reproduces that finite gap on the base as well, then observes the recovery arrive before another edit. On a head gap the consumer view remains `fail` through the four hooks and changes to `pass` after the drain: it has retained the delivery obligation. The evidence supports delayed comparison during shared-key rebuilding, not a head-only discarded recovery.

The sample shows 13 delayed head events against 11 on base, with similar medians and a 134 ms difference in the observed maximum. It does not establish a material head-specific delay increase. This is a timing note, not a proven blocker. The 300-event bound is an experiment, not an exhaustive liveness proof.

- Selective saves preserve the transaction's exact own dirty files and carry explicit peer withdrawals in `Effect::Shared`. `spares` revokes affected context proof; `Images::taken` refreshes the same withdrawn scope. An old inventory still withdraws unknown-growth keys before its cursor advances. The two-worktree source/read-growth experiment exercises these together with actual delivery.
- Jest's setup-failure closure changes observation lifetime, not the stored key format or result schema. Its per-version generated host is exercised across actual old-store handovers; no old pass survives a source or setup failure.
- Container graph/reuse checks bind answers to the selected container, launch stamp, image and program. Open-shell reuse is conditioned on an idle answering client; interrupted or changed containers do not establish a result. The real stop/start and daemon-kill cells cover these paths with the selective writer enabled.
- The scheduler filter changes a temporary eligibility vector and preserves persisted entries and their wake. Named batches and older edits still satisfy `first()`; background and second-look turns remain in the existing fairness accounting. The mixed broad edits combine this planner with the new save path. The earlier standalone row-1038 model is supporting evidence, not a substitute for these joint runs.

## Not tested

- The published beta.235 package, committed-bundle cleanliness, exact-release full CI, Node 22, macOS or Windows. The source-built per-version hosts are what these experiments exercised. At review time the exact integrated head exposes only the passing private-material check; no full Linux CI pass is claimed.
- Rollback to stable 0.1.812, a copied multi-gigabyte long-used stable store, or store migration across a different schema. The required base.234/head/base.234 handover is the rollback exercised here.
- Standard benchmarks, sustained load, remote runners, additional Docker images, pytest/Jest versions, or exhaustive cancellation schedules. Timings are fixture observations, not performance certification.
- Full Cargo or TypeScript suites repeated by this joint reviewer. Individual-part reviews supply their focused tests; this review supplies the three requested integrated experiments.

Harness exclusions: the first build attempt failed during abbreviated-SHA checkout before compilation. The first Docker pilot supplied an unsupported `setup --json` combination, executed zero cells and is excluded. Its empty cell count was not treated as a pass. A two-edit mixed pilot validated the fixture and is not included in the required full-run totals. All temporary workflows and probes are removed from the review branch after preserving their evidence.
