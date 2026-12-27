PASS f701cababdbee3788db317af7a03610e6e19b6ed

Independent integrated beta review of `6286548b2da92f412b9b34d479044480b18fab19..f701cababdbee3788db317af7a03610e6e19b6ed` under process 6d and spec 032 D15. The replacement keeps the container, Jest observation and empty-selection repairs, removes the two selective-save commits from the earlier integrated candidate, and adds the broad container edit admission repair. The unbuilt alternative `cb9ec8d9bbe3318d594904284055c969de6d6f20` is not this review's target.

## Verification and provenance

Own invariants preceded the individual review reports: a consumer must retain its owed transition while input keys are rebuilt; current status does not establish that a later hook can still compare those inputs; broad admission cannot give background work an edit's permit exemption or lose queued files; container results must belong to the selected container and program; handover must reject old passes on changed code.

[Exact replacement build](https://github.com/hearsay-tools/squeal/actions/runs/52070480799): source SHA is the full target above. `pnpm install --frozen-lockfile`, `pnpm run build`, `pnpm run lint`, `pnpm run typecheck`, and `cargo build --locked --release -j2 -p squeal-cli` exit 0. The host is generated from this source, including its Jest observer. Changed Rust crates are cleaned before compilation, and the logs show hosts, daemon, scheduler, engine and CLI recompiled. Binary SHA-256: `53f70ec495447496808806909f655ffdd1e388581477a018f76c7dcf6e94df9c`.

The exact base binary and its own generated host come from the [independent paired build](https://github.com/hearsay-tools/squeal/actions/runs/52066700474), with base JavaScript and release compilation both exit 0. Base binary SHA-256: `af6e1aea636f4522e6f60b030c1e0b47e5e80482cf33f64487e3622af3fbc27b`.

Experiments use GitHub Ubuntu 24.04, Node 26.13.0, Vitest 5.0.3, pytest 8.4.2, container Python 3.12 and Jest 30.2.0. Probe scripts use `set +e`. Findings below count actual executed cells and plain-runner results; no workflow conclusion substitutes for them. No product code changed. Local Squeal lists no tests because this review worktree has no installed dependencies; no local affected-test pass is claimed.

## 1. Mixed runners and recovery classification

[Deciding three-tree comparison](https://github.com/hearsay-tools/squeal/actions/runs/52072612689): ten shards each run base, the earlier integrated head and this replacement in rotated order on the same GitHub runner. Each tree has two concurrent worktrees, 12 Vitest plus 12 node:test files, and 30 broad source edits per worktree per shard. Thus each tree executes 600 edits, including 300 repair events, and has 14,400 plain file judgments. Every step first reads a new runtime file. Breaks and repairs alternate while the peer also runs.

Four ordinary hooks establish the initial delivery count. If recovery is incomplete, hooks continue every half second for up to ten seconds; Stop, status and two further hooks follow before the next edit. Raw hooks, daemon logs, consumer rows and database snapshots before/after a gap are preserved. Aggregate recovery lines are counted once, excluding them from individual-pass counts.

| Exact tree | Repairs | Recovery checks owed | Initial four hooks | Later hooks | Never delivered | Late events | Extra-hook delay, median / maximum |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Base `6286548b2da92f412b9b34d479044480b18fab19` | 300 | 7,200 | 6,936 | 264 | 0 | 11 | 1.007 / 1.309 s |
| Earlier head `fe5eac1b8a0c55fdda5f2c07618fa592c930a293` | 300 | 7,200 | 6,908 | 292 | 0 | 13 | 1.076 / 1.443 s |
| Replacement `f701cababdbee3788db317af7a03610e6e19b6ed` | 300 | 7,200 | 6,720 | 480 | 0 | 20 | 1.058 / 3.773 s |

Every delayed check arrives during the half-second hooks, before Stop/status; none requires a later edit. Every tree delivers all 7,200 failure notices exactly once and all 7,200 recovery checks exactly once. There is no wrong current answer, daemon PID change or duplicate final news. All 60 terminal quiet status reads contain 24 current passes.

The replacement reaches all 600 initial per-edit current snapshots, matching every plain verdict. After an earlier current answer, a second snapshot becomes incomplete during peer read-set growth in two base cells, four earlier-head cells and one replacement cell. Base also has six initial 75-second polling-window misses, which settle afterward. These are explicit incomplete states, not wrong current passes. All terminal quiet reads are complete.

The replacement has more delayed events in this sample (20/300 versus 11/300 and 13/300) and a longer observed tail (3.773 seconds). Its median extra delay remains about one second, like the other trees. This is a timing note, not permanent loss; these fixture observations do not establish a durable performance regression or identify one commit as its cause. The third tree also includes the container admission change, so it is not a pure selective-save ablation.

[Paired Vitest and pytest repeat](https://github.com/hearsay-tools/squeal/actions/runs/52070841753): two worktrees, 12 Vitest and 12 pytest files each, 30 broad source edits per worktree per version. Every step first reads a new runtime input. Breaks and repairs alternate while both worktrees run concurrently. All 60 edits per version reach 24 current results, matching 1,440 plain file judgments per version. All 720 failure notices and 720 recovery checks per version arrive exactly once within the initial four hooks. The daemon PID stays unchanged on both sides. Final ordinary hooks, Stop and status yield no delayed duplicate news.

## 2. Docker pytest lifecycle and cleanup

[Independent paired repeat](https://github.com/hearsay-tools/squeal/actions/runs/52070841753) exercises the actual replacement binary and generated host against the base. In this repeat's Docker and store artifacts the tag `head` denotes the replacement, not the earlier candidate; the preparation copies the exact replacement binary and host into that tag.

Each version executes nine cells: initial 12-file pass; source break and repair; conftest failure and repair; explicit Docker stop/start followed by source break and repair; SIGKILL of the fixture's native daemon while held pytest is demonstrably running, ordinary-hook restart and failure, then repair. All ordinary 12-file results agree with plain pytest in the selected container. Broken conftest yields 12 unknowns and plain exit 4, never an old pass. The repaired conftest yields 12 passes. Both Docker restart commands exit 0. The pre-kill process list contains the live pytest command; only the recorded fixture daemon is killed.

After `squeal stop`, both versions have zero fixture host processes, zero native daemon PIDs, zero managed containers and zero Docker scratch directories. This independently repeats the clean earlier candidate's container lifecycle rather than relying only on its individual review.

## 3. One used store, base to replacement to base

[Independent used-store repeat](https://github.com/hearsay-tools/squeal/actions/runs/52070841753): two worktrees with 12 Jest files each use one store throughout. Eight source break/repair cells seed it. In each worktree after each handover, changing source while stopped produces 12 current failures; source repair produces 12 passes; a setup-only throw from that proved pass produces 12 failures; repairing only setup restores 12 passes. This is 24 executed edit cells and 288 plain-Jest file judgments, plus four saved-result reads showing all 12 prior passes current before the next change. All judgments agree. The return to base reads and writes the same store without a reset or schema repair. No changed-code cell receives an old current pass.

## Findings and scope

**Zero proven blockers. PASS on the exact replacement above.** The deciding control does not sustain the earlier permanent-loss report against `fe5eac1b8a`. The four-hook gap also occurs on base and the recovery then arrives while repaired source is kept unchanged. A preserved earlier-head consumer view retains `fail` through its four withheld hooks and changes to `pass` after the extra-hook drain. The original observation ended before that drain and cannot identify the selective-save change as a cause of permanent loss. Its withdrawal is recorded in [the corrected beta.235 review](https://github.com/hearsay-tools/squeal/blob/cez/60735288-rev-235/docs/specifications/032-rust-core/reviews/landing-beta-235.md).

No integrated part is shown to introduce a permanently lost recovery. This review does not claim that removing the selective-save optimization improves recovery delivery. The finite comparison establishes the observed immediate, late and never-delivered counts, not an exhaustive liveness proof.

Container broad-edit admission now classifies native Python importers alongside broad runner work instead of treating every importer as an exempt direct edit. The scheduler slot path admits one leased host when available and retains queued work when a beside run prevents an unleased fallback. This review's mixed pytest edits and interrupted Docker lifecycle exercise these changes with real release binaries. The selective-save optimization is absent from the replacement; no performance gain from it is claimed. Jest observation closure and the empty-selection filter remain integrated and are exercised across the same stored results and broad edits.

## Not tested

- Published beta.236 packages, committed-bundle cleanliness, exact-release full CI, Node 22, macOS or Windows. This review tests source-built per-version hosts and native binaries.
- Stable 0.1.812 rollback or a copied multi-gigabyte stable store. The exercised handover is the required beta.234 source to replacement and back.
- Standard benchmarks, remote runners, additional container images or runner versions, exhaustive timing schedules, or a full Cargo/TypeScript suite repeated by this reviewer. Individual reviews supply focused tests; the three requested integrated experiments are reported here.

Temporary probe files and workflows are removed after the evidence is preserved. The four-worktree pilot is reported separately from the deciding two-worktree comparison and is not included in its denominators.
