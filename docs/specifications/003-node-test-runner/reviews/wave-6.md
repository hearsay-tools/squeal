# Wave 6 review: rows 003-51 and 003-52

Candidate: `89ac8c113780f1f73c3fce3af8905369a8585229`, branch
`fix/381-failed-runner`. Reviewed 2026-12-22 with `GIT_NO_REPLACE_OBJECTS=1`.
`git rev-parse HEAD` returned that candidate; the worktree was clean during
inspection and the live probes. No product files changed during review.

| Row | Range | Verdict |
| --- | --- | --- |
| 003-51 | `d3cfad08e8..e9b760525048e775f2279f1e7569b75394be6568` | **PASS**, no findings |
| 003-52 | `e9b760525048e775f2279f1e7569b75394be6568..89ac8c113780f1f73c3fce3af8905369a8585229` | **FAIL**, one proven blocker, one proven should-fix |

Contract: `tasks/wave-6.md` and D7's 2026-12-22 amendment, both read from
`origin/main`. The author's `tasks/003-52-notes.md` supplied claims to check,
not verification. Beta severity follows `origin/main:docs/process.md` 6d.
TypeScript's retained defect and other coordinators' base work are out of scope.

## Verification

The coordinator supplied the built candidate binary. Before its rebuild, the
reviewer saved a copy with SHA-256
`2204f132f9575bb6097c2ea42f8180d8887452b6fcd1610a694e5dd3cf1192b4`.
All live probes used that build, `nice -n 10`, fresh Git repositories and an
isolated HOME. Their environments contained only HOME, TMPDIR and PATH
(Node 26.13.0, Git and system tools); no inherited CLAUDE, CODEX, XDG or SQUEAL
variables. Each fixture ended with `squeal stop`, also in cleanup paths.

No affected-crate suite was repeated: the assignment reserves those runs for
the coordinator. No local full suite, dependency install, TypeScript build,
lint or typecheck was run by this reviewer. Those absent checks are not passes.

| Evidence | Actual result |
| --- | --- |
| Coordinator: `cargo fmt --check` at the candidate | Reported clean |
| Coordinator: `cargo clippy --workspace --all-targets -- -D warnings` | Reported clean |
| Coordinator: squeal-daemon tests | Reported 1,183 passed |
| Coordinator: squeal-cli tests | Reported only 29 `update::` failures in the debug build; cause under investigation |
| Squeal: `checks` | Default test group, zero listed; no dependencies installed here |
| Squeal: `status --wait 60000 rust/crates/squeal-engine/src/assembly/gap.rs rust/crates/squeal-policy/src/status.rs` | Timed out after 60.1 s, remote dormant, selection unknown; no affected-check pass available |
| Live lone-node probes | B1 below: old checkpoint remains current after loss of the executable; cold warmup also failed to answer within the probe's 12 s bound |
| Live Vite-only control | `run --all --wait 15000`: exit 0, one node:test file, one run, no failed runner |
| Live mixed runner | Adding `// vitest` to the root Vite config, without installing Vitest: `run --all --wait 15000` exit 3, names Vitest, healthy node:test file remains current |
| Live named waits in that mixed fixture | Healthy `x.test.mjs`: exit 0, pass, complete true in 0.09 s; unmatched `v.spec.mjs`: exit 3, reason `runner-failed`, complete false in 1.29 s |
| Live hook registration and Stop | Registration names the missing Vitest listing and says not every file is counted; Stop with `requireFullSuite` returns `decision: continue`, naming the failed runner |
| Live peer worktree in the same clone | Peer checkpoint exits 0 and is current, with no `failedRunners`; first worktree still reports its Vitest failure and incomplete checkpoint |
| `git diff --check` before the report | Clean |

CI was read with `gh run view <id> --json status,conclusion,headSha,jobs`;
all three runs name the exact candidate. Snapshot at report preparation:

- [CI 51175062701](https://github.com/hearsay-tools/squeal/actions/runs/51175062701):
  Node 24 lint/format failed; Node 26 version-sensitive passed; six Node 22
  shards still running. The failing job's log names formatting in
  `rust/crates/squeal-engine/tests/assembly/remote/peer.cjs:215`, which is
  unchanged in this review's range. This is base work, not a row finding.
- [Rust 51175069540](https://github.com/hearsay-tools/squeal/actions/runs/51175069540):
  both Linux jobs failed, each with 376 CLI tests passed, four failed and
  three ignored. All four failures are this row's installed-Vitest cases;
  see S1. macOS still running.
- [Parity 51175076366](https://github.com/hearsay-tools/squeal/actions/runs/51175076366):
  Rust kit and both native-hook jobs passed; CLI/engine and both clone-daemon
  jobs still running.

Failed-job logs were read with
`gh api --allow-escape-sequences repos/hearsay-tools/squeal/actions/jobs/<id>/logs`:
jobs `158054603005`, `158054622609`, `158054623009`.
These observations do not constitute passing Linux CI or a full-suite pass.
Benchmark: none before this beta under 6d; the coordinator reports the nightly
beta check owns that work. Real-Cezar installed-package and rollback evidence
was not supplied to this review.

## Blocker

### B1, proven: an all-bad-node startup leaves an old clean checkpoint current

Location: `rust/crates/squeal-engine/src/assembly/gap.rs:215`, especially the
return at lines 216-217; called by `assembly/drive.rs:397` before discovery.

Contract point 3 forbids `fullSuite.atCurrentRevision: true` while even a
single configured runner has failed to list. D7 says no status calls that
worktree clean. This is a wrong result and meets the beta blocking rule.

When every configured node:test project has an unavailable executable,
`record_bad_nodes` returns the first error **before recording any gap**.
The discovery never starts. `count_listing_failure` cannot count it because
there are no gaps, and `registration/drive/failed.rs` writes no failure record.
The new header guard therefore sees an empty `FailedRunners` record and still
accepts a checkpoint stored at the same workspace revision. Stored test keys
also retain their current results.

Reproduction, on the built candidate, without a tracked edit after the clean
checkpoint:

1. Make a fresh Git repository with `.gitignore` containing `node_modules/`.
2. Set `nodeTest` to one project `app`, `node: "./node_modules/own-node"`,
   `include: ["*.test.mjs"]`; set coverage off and baseline
   `onStart: "lookup-then-run-missing"`.
3. Add `x.test.mjs` containing
   `import test from 'node:test'; test('works',()=>{});`.
4. Symlink `node_modules/own-node` to the working Node 26.13.0 executable.
   Commit the fixture. Run `squeal run --all --wait 15000`.
5. Observe exit 0, one test file, one run, checkpoint completed at revision 0.
6. Run `squeal stop`, then unlink `node_modules/own-node`.
7. Run `squeal run --all --wait 3000`, then `squeal status --json` and
   `squeal status --full`.

Actual final output:

```text
run --all --wait 3000: exit 3, no verdict (unexpected end of file)
status --json: exit 0
  revision: 0
  fullSuite: { atCurrentRevision: true, lastCompletedRevision: 0 }
  testFileCounts: { current: 1, pending: 0, stale: 0, unknown: 0 }
  failedRunners: absent
status --full: exit 0
  Known failures: 0; all 1 test file current
  Full-suite checkpoint: completed at revision 0
  Daemon: running, last heartbeat 0 s ago
```

A separate cold fixture with the lone project's `node: "/nonexistent/node"`
returned an unnamed deadline error from `run --all --wait 3000`; `warmup`
printed only its daemon-start line before the probe stopped waiting at 12 s.
This supports the missing-failure-accounting diagnosis; no claim is made that
the warmup was observed for its whole 600 s deadline.

Bounded repair: record every bad-node gap before taking the all-failed path.
Make that failed discovery answer pending refresh/checkpoint requests and
persist its failure before readers can accept earlier clean state. Add a
regression for a lone bad project with an earlier clean checkpoint and a
control with two projects whose Nodes are both missing. Verify the file
becomes unknown, the checkpoint ceases to count, warmup/run end with exit 3
and the runner reason, and recovery clears the record without a restart.

The coordinator was notified immediately and accepted B1 for repair. This
review remains pinned to the original candidate, irrespective of later fixes.

## Should-fix

### S1, proven, test-only: installed-Vitest fixtures assume unprovided dev dependencies

Location: `rust/crates/squeal-cli/tests/run/failed_runner.rs:28`.

`install()` creates a symlink to the repository's `node_modules/vitest` without
establishing that the target exists. The Linux `rust.yml` job does not install
those Node development dependencies. Both Linux jobs fail the same four new
CLI tests with `Cannot find module 'vitest/node'` after their claimed install:

```text
run::failed_runner::a_lone_failed_runner_ends_each_command_with_its_reason
run::failed_runner::a_runner_that_recovers_during_a_request_is_not_left_out_of_it
run::failed_runner::a_stored_clean_checkpoint_does_not_outlive_its_runner
run::failed_runner::the_healthy_files_are_answered_and_nothing_is_called_complete
test result: FAILED. 376 passed; 4 failed; 3 ignored
```

The helper and workflow establish a test setup defect, not broken recovery in
an installed product. Supply the intended fixture dependencies in the lane
that runs these tests, or declare and gate that dependency explicitly while
retaining recovery coverage in the dependency-provisioned lane. This is not a
second beta blocker under 6d.

## What fits, and limits

- **003-51:** detection reads root Vite config text, preserves the other
  config/manifest signals and conservatively counts an unreadable config.
  It does not resolve installed packages. The live Vite-only control lists
  and runs exactly one healthy node:test file; adding `vitest` activates the
  missing-Vitest diagnostic. No finding in this row.
- **003-52 local composite:** the live mixed fixture preserves the healthy
  verdict, returns honest incomplete run/status text, and gives independent
  named-file answers. Hook registration and full-suite Stop agree with it.
  A peer's success neither inherits the failure record nor clears it.
- **Recovery and previously listed files:** source and the candidate's tests
  cover keeping failed files without keys and clearing the failure record
  in the recovery inventory transaction. The coordinator's daemon suite
  passed. The reviewer did not independently repeat those recovery tests.
- **032-525 seam:** both `Refresh.joined` and `failures_due` are present.
  Source inspection shows a joined hook stops joining when `problem` becomes
  set, then refuses the comparison with `WouldBlock`; it does not certify
  that failure as clean. The non-comparison path checks the failure count.
  Runtime coverage of their combination is **unverified**: fake-SSH probes
  stopped in the remote dependency preflight, before the intended listing
  failure. They are neither a pass nor another product finding.
- **Compatibility:** source inspection found no schema version, column or
  key-format change. The per-worktree meta row is additive; a missing row
  reads as no known failure and old readers do not interpret it. The author's
  documented old-daemon limitation remains: an old daemon does not clear a
  newer failure row. That can leave a new reader conservative until a new
  daemon republishes. Cross-version live rollback was not verified here.
- No proven wrong-revision attribution, retry listing loop, or additional
  stuck-recovery blocker was found. Races not exercised by these checks are
  not ruled out. There are no nits.

## Inputs for repair and re-review

Re-review B1 on the repaired exact commit, including the all-bad-node branch
and a stored checkpoint at the unchanged revision. Keep a healthy-runner
control so the repair does not restore all-or-nothing discovery. Fold S1 into
the test setup and obtain exact-commit Linux CI evidence. The coordinator has
also announced a new base, beta.7 r13 (`bcbec8b419`); inspect that integration
delta and the joined-refresh seam against the repaired candidate. The original
base outside these rows was not reviewed or accepted by this report.
