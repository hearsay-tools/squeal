# Beta.5 fixes: independent re-review R4

## Verdict

**PASS `6f326fb8652b40d28c030305910078032ebabfff`** against R3
`5b05b619bff4a090babb752dffd74149baa8de28`: **0 blockers, 0 should-fix,
0 nits**. R3 B3 is closed. Earlier B1/B2 and N1 conclusions remain closed
within this delta. Exact-candidate CI and the paired benchmark are pending;
this source review does not certify their success or authorize release.

## Verification

Used `GIT_NO_REPLACE_OBJECTS=1` for commit inspection. At entry,
`git rev-parse HEAD` returned the pinned R4 SHA and `git status --short`
was empty. Reviewed `tasks/beta-5-r4.md`, the R3 findings and
`research/beta-5-validation.md` against 032 D15, 011 C15 and 019 D6.
The only Rust implementation commit after R3 is `04bcab9734`.

| Command or evidence | Actual result |
| --- | --- |
| `git diff --stat <R3> HEAD` | Queue-only source-reader repair and its tests; remaining changes are documentation and superseded R3 benchmark artifacts. |
| `git diff --check <R3> HEAD` | Exit 0, including the Rust-only comparison. |
| `git diff --name-only <R3> HEAD -- src test plugins package.json pnpm-lock.yaml install.sh .github/workflows` | Empty. Frozen TypeScript surfaces, installer repairs and parity workflow are unchanged. |
| `git diff --stat 04bcab9734 HEAD -- rust src test .github/workflows` | Empty. The repair's checked product/test inputs match R4; the complete commit trees differ. |
| Session launcher `squeal checks` | Default edit-triggered test group, zero listed test files. No Rust, typecheck or build coverage. The session reports no installed dependencies. |
| Session launcher `squeal status --wait 60000 rust/crates/squeal-cli/src/status_wait/ask.rs rust/crates/squeal-engine/src/assembly/groups.rs rust/crates/squeal-scheduler/src/queue.rs` | Exit 3 after 60.0 s: revision 0, selection unknown, tests not listed, remote dormant. No test verdict. |
| `node --experimental-strip-types --disable-warning=ExperimentalWarning scripts/check-private.ts` | Exit 0. Warned that `SQUEAL_PRIVATE_DENYLIST` is empty, so that rule was skipped. |
| Supplied isolated Boat evidence in `research/beta-5-validation.md` | Reports all three reader regressions and 18 engine group tests passing on Node 22.19 and 26.13; scheduler, engine and daemon suites, CLI unit/status-wait tests, Rustfmt and Clippy passing. Not independently rerun here and not a green exact-R4 CI claim. |

No installation, local compile, lint/typecheck/build, local heavy test run,
product or live-tool change, push or other worker was performed. The brief
forbids these actions; unavailable local verification is **unverified**, not
a finding against the repair. Only this review file is committed.

Read CI using `gh run list --commit <R4> --json
databaseId,name,headSha,status,conclusion` and `gh run view <run> --json
headSha,status,conclusion,jobs`. All five runs name the exact R4 SHA.
Observed on 2026-12-20, approximately 23:50 Europe/Warsaw:

| Exact-candidate workflow | Observed state |
| --- | --- |
| [CI 50690513845](https://github.com/hearsay-tools/squeal/actions/runs/50690513845) | In progress. Node 24 lint/format and typecheck passed. Node 22's six shards and Node 24/26 version-sensitive checks were not complete; no full-suite or build-drift pass claimed. |
| [Rust 50690513626](https://github.com/hearsay-tools/squeal/actions/runs/50690513626) | In progress. Fmt passed on all three platforms. Linux arm64 shipping checks and Clippy passed; its tests were running. Other shipping/Clippy/test work was not complete. |
| [Rust parity 50690513434](https://github.com/hearsay-tools/squeal/actions/runs/50690513434) | In progress. Both clone-daemon pairings, both native-hook pairings and the kit were running. No completed exact-R4 reader or envelope result claimed. |
| [Rust release bundles 50690513555](https://github.com/hearsay-tools/squeal/actions/runs/50690513555) | In progress. Both Linux bundles passed; both Darwin bundles were not complete. |
| [Private material 50690513657](https://github.com/hearsay-tools/squeal/actions/runs/50690513657) | Success. |

## B3 closed: source waits reorder without requesting execution

**Proven by source inspection; isolated runtime corroboration supplied.**
011 C15 says promotion changes queue order, not which files run, and does
not make the slow tier eligible during a turn. 019 D6 leaves source readers
for their group's moment or explicit group run. 032 D15 preserves these
side effects, holds and uncertainty.

The complete repaired path is:

1. `squeal-cli/src/status_wait/promote.rs:43` takes non-current, keyed
   source readers already queued at their live or stored phase. Explicit
   own paths and folder-selected files are excluded. It carries each
   selected key and the observed revision instead of path-only run requests.
2. `status_wait/ask.rs:133` sends one `Explicit::MoveUp`, including the
   broad-selection release. Both R3 reader paths through `Run` and
   `Backlog` are gone. Own-file promotion and one-shot retries remain
   separate; overlap with a source path does not turn another reader into
   an explicit own request.
3. `squeal-daemon/src/registration/drive.rs:350` calls only
   `WorktreeEngine::move_up`. At `squeal-engine/src/assembly/groups.rs:41`
   an unready/quiet engine refuses; a moved revision returns before either
   reorder or release. Inventory lookup drops unseen files and changed
   keys at application time.
4. `squeal-scheduler/src/queue.rs:106` checks the scheduler's own row too:
   queued phase, exact key, no group. Its sole entry mutation assigns a
   batch rank. It cannot enqueue an absent/unknown row, set `requested` or
   `commit_asked`, force a result, or open a group's moment. Running and
   settled rows are untouched. Existing planner admission remains in use.

For broad selections, `release_catch_up(None)` clears current catch-up
quiet deadlines without installing a revision watermark. It neither
requests a run nor removes backlog, group, hold or keyed admission gates.
The engine applies it only at the selected revision. A stale operation may
be acknowledged as a no-op; acknowledgement is not proof of completion.

The new scheduler tests cover stale keys, unseen rows and all four
non-edit moments. The engine regression also covers a moved revision,
mixed fast/manual work and absence of an unseen file after application.
`squeal-cli/tests/status_wait/readers.rs:94` checks the real mixed
Vitest/node:test source wait: all nine fast readers become current/pass,
the manual reader leaves no execution marker, remains non-current and
does not hold the wait. The selection settles without a pass. The supplied
Boat evidence reports this regression passing on both Node versions.

## What fits and retained limits

- **Honest phases.** `squeal-scheduler/src/groups.rs:137` identifies queued
  non-edit group work without a request or commit ask. The optional
  `awaitsMoment` projection reaches `phases::Phase::Awaits`; selection
  overlay does not turn it into pending or current. Explicitly requested
  group work and running work retain their pending treatment. No live
  phase can certify a stored result.
- **Freshness and pagination.** Phase lookup still matches both key and
  revision. Paging rejects revision, count or inter-page withdrawal
  changes; its 2,906-row test crosses offset 2,048. A refused page prevents
  synchronized settlement. Result certification still brackets the store
  marker and checkpoints. No new false-pass path was established.
- **Caps and budgets.** Selection size still includes current files. Above
  50, direct importers are chosen in turn, at most 50, and the rest receive
  only catch-up release. The socket admits at most 64 keyed move-up rows,
  256 KiB of names and 4,096 bytes per key, with encoder/decoder validation.
  Owner/registration fencing and the remaining RPC deadline still apply.
  Polling scales with phase pages. Broad graph reads are unchanged; this
  is not a measured latency claim.
- **Moved edits.** A revision change between selection and application
  cancels this one reorder/release. The next read must synchronize again;
  the wait may time out. No timed CLI race was independently reproduced.
- **Retained repairs.** Installer B1 and checked-open B2 code are unchanged.
  N1 still installs the synthetic walk after settlement, takes its cut
  afterwards, and rejects the changed tail. Those settled conclusions are
  not reopened by this diff.

The group-specific human remedy rendering remains the pre-existing limit
documented in `status_wait/NOTES.md`; this repair adds no blanket parity
exception or comparator relaxation.

## Delivery fixtures and remaining evidence

**Proven unchanged by diff and source inspection.**
`squeal-daemon/tests/service/fast/envelope.rs` still exercises combined
overflow, an unaccepted vote and an accepted vote. It requires the exact
10,000 UTF-16-unit delta for the ordinary case, the bounded 8,000-unit
Codex overflow case, unchanged unpaid news/hold counts until acceptance,
identical rejected/accepted text and silence after payment. The existing
clone-daemon parity command still selects `daemon_service` with ignored
tests on both Node pairings. N1's large-walk guard remains selected through
`store_and_engine`. No fixture, readiness rule or assertion changed in R4.

The R3 envelope mismatch remains **unverified as to cause**. The supplied
research records 60 isolated, 72 floor-first single-CPU, 71 dev-first
single-CPU and three floor-first ignored-library passes without reproducing
the 42,476-unit CI text. That does not turn R3's failed parity run into a
pass or replace R4's pending exact-CI result.

The coordinator owns the pending Boat pair: TypeScript
`5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` versus Rust
`6f326fb8652b40d28c030305910078032ebabfff`, default `@hooks` (`ref`, `wt-3`,
`stress`), 24 steps, three repetitions, per `tasks/beta-5-r4-benchmark.md`.
The superseded first R3 pair is not R4 evidence and supports no speed
conclusion. Managed-remote correctness is not proved by the supplied local
reader fixtures. Follow the active pair to its actual verdicts, including
the 500-reader broad edit, and report a correctness failure immediately.

No fix wave is dispatched by this review. Before landing, the coordinator
must obtain passing exact-candidate CI, retain the benchmark follow-through
and apply the existing release gates. Pending checks are not passing checks.
