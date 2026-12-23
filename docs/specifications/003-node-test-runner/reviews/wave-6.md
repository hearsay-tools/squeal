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

## Round 2: 003-52

**PASS** `11e7f2340b6a28533c1ba61d49e0f854d4951a80`. Zero blockers,
zero new should-fix findings, zero nits. B1 and S1 are closed on this candidate.
The earlier FAIL above remains the verdict on the earlier candidate.
003-51's earlier PASS is unchanged; this round reviews 003-52 only.

Range: `6f72e61202f872b13c7287f90e9a9db674a1e61d..11e7f2340b6a28533c1ba61d49e0f854d4951a80`.
The base's beta.7, 032-526 and 011-500 changes are outside scope. Only their
integration with this row was inspected. The withdrawn beta's saved-pass defect
in 032-523 is outside scope too. Contract and beta severity are unchanged.
The candidate did not contain the first-round report, so this commit preserves
its original text from `aa899e946c` before appending this section.

### Verification

`GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` returned the candidate. The
worktree was clean during source inspection, the build and all probes.
The reviewer built `rust/target/debug/squeal` in this checkout, from `rust/`:

```text
nice -n 10 ~/.cargo/bin/cargo build --locked -j6 -p squeal-cli
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 12s
exit 0
sha256: 61d9be3b655b7f4bbe4fbd81336a5d4a51778e0e80758712d56faa0dbad815da
```

Rust was the repository-pinned 1.100.1. An initial build from the repository
root selected host Rust 1.99.1 and exited 101 without compiling; that is not
product evidence. All live probes below used the successful local build,
`nice -n 10`, isolated HOME and fresh Git fixtures. The environment contained
only HOME, TMPDIR and PATH (Node 26.13.0 and system tools). CLAUDE, CODEX,
XDG and SQUEAL variables were not inherited. Fixtures stopped their daemons
in cleanup paths.

[Preserved commands, outputs and probe sources](/p/squeal/tasks/62233605-25aa-4544-8a7e-3dfda4a38352/files?artifact=9599be9a-7e3c-4c76-b211-770965ad50f9).

Targeted Rust commands ran through `squeal hold -- nice -n 10`, from `rust/`.
Each Cargo command used `--locked -j6`; each test invocation used
`--test-threads=1 --nocapture`. Node 26.13.0 was on PATH and SQUEAL_NODE;
SQUEAL_PEER_NODE named Node 22.19.0. No repository Vitest installation existed.

| Command suffix | Actual result |
| --- | --- |
| `cargo test -p squeal-cli --test cli run::failed_runner::` | `9 passed; 0 failed; 409 filtered out`, 44.48 s |
| `cargo test -p squeal-engine --test assembly settings_without_a_runner_are_a_failure_with_and_without_an_engine -- --ignored` | `1 passed; 0 failed; 295 filtered out`, 1.56 s |
| `cargo test -p squeal-daemon --features dev-harness --lib a_joined_routed_listing_that_fails_releases_its_readers -- --ignored` | `1 passed; 0 failed; 595 filtered out`, 5.61 s |
| `cargo test -p squeal-daemon --features dev-harness --lib sixth_required_lint_finding_and_delta_count_together_once -- --ignored` | `1 passed; 0 failed; 595 filtered out`, 1.04 s |

An initial engine invocation used `--lib` and selected zero tests. It is not
a pass for the scenario; the integration-target result above is the evidence.
The CLI nine include the open-checkpoint restart cases, recovery during a
request, healthy known-failure exit 1, all-bad Nodes and malformed settings.
The routed and lint tests actually ran; neither was silently ignored.

No local full suite, affected-crate suite, benchmark, dependency install,
TypeScript lint, typecheck or build was repeated. This Rust-only review uses
focused Cargo tests outside Squeal's coverage. `squeal checks` reported zero
listed default tests and no installed dependencies. No background-test pass
is claimed. Two final calls to `squeal status --wait 60000` for
`assembly/gap.rs` and `registration/drive/checkpoint.rs` returned 3 after
60.1 s and 60.0 s: selection unknown, tests not listed, remote dormant.
They supply no affected-test verdict. Benchmark remains omitted before beta
under process 6d.

### B1 closed, including no-runner siblings

The independent live reproduction used one ignored custom Node symlink, just
as B1 did. A clean checkpoint was stored at revision 0. After stopping the
daemon and unlinking the executable, `run --all --wait 10000` and `warmup`
returned 3 and named the node-test project. Status kept revision 0 but reported:

```text
fullSuite: { atCurrentRevision: false, lastCompletedRevision: 0 }
testFileCounts: { current: 0, pending: 0, stale: 0, unknown: 1 }
failedRunners: node-test / project one / cannot verify its Node executable
```

The record survived another stop. Restoring the symlink and running again
returned 0, one already-current file and zero runs, with no failure record.
The checkpoint counted at revision 0 again. The repair preserves the old result
without letting it pose as current during the outage.

A second independent live matrix checked two custom Nodes, both unavailable;
three invalid settings forms (`nodeTest: 7`, truncated JSON, and a project's
non-array include); and all three runners unavailable for different reasons
(two missing Nodes plus unresolvable Vitest). Each began after a clean checkpoint.
The Node and settings cases ran both after a stop and against a live daemon,
then stopped again while failed and recovered. Results:

- Run and warmup ended with 3 and the recorded reasons, without a completed
  verdict or a deadline wait. No healthy file was falsely counted.
- Both Node projects were recorded individually. The mixed case recorded all
  three failures, including Vitest's own reason.
- Invalid settings recorded one `runner: "*"` entry and invalidated every
  previously listed file. Recovery cleared it and restored the files.
- A peer worktree completed its own two-file checkpoint with no failure row.
  The first worktree's wildcard row remained. Recovery cleared only its row.

The pre-host engine test separately exercises invalid process argv, where no
host slot exists, and checks the `NoRunner` error classification; it also checks
bad settings at startup and during an engine's lifetime, then recovery. This
private invalid-argv case was not driven through the public CLI with a stored
checkpoint. The shared daemon persistence path was inspected, rather than
claiming that exact combination was live-tested.

`record_bad_nodes` now records every reason before returning the all-failed
error. `Config::read` and scheduler errors are classified before a host exists;
`record_unstarted` preserves that classification through engine startup and
writes the wildcard before the owner reports its failure. During operation,
`failed.tick` persists the gap before publishing observations or answering the
refresh. No additional unrecorded runner-ending path was demonstrated.
Git, watcher, storage and admission errors remain engine faults; this review
does not redefine them as runner failures.

### S1 closed

All nine CLI tests passed in this checkout without `node_modules/vitest`.
Recovery cases now remove and restore ignored custom Node symlinks. The
missing-Vitest cases still exercise a real missing package. The new tests no
longer assume the development dependency that Linux CI does not provision.

### Wildcard consumers and the lint-order question

The wildcard uses the same additive v1 meta record as named failures. Its
`Withheld::all` withdraws every old key in the same transaction that records the
reason and reclassifies results. The header, status unknown-file reasons,
checkpoint guard, warmup, run verdict, hook registration and Stop consume the
shared record or its failure count. Successful inventory publication deletes
the row transactionally; a failed retry does not clear it early. The live
restart, config-fix and peer controls above verify those boundaries.

The lint fixture was opening historical hook evidence while its deliberate
runner-less settings were still being reconciled. The added wait establishes
that setup before the fixture injects lint transitions. Source inspection of
`hook_read::Step::recheck`, its writer guard and Fast settlement shows that a
moved cut is refused before its immediate effect. Preparing a delta does not
mark it told; acceptance applies the held bundle. The targeted test checks a
busy refusal, rejected receipt, accepted receipt, hold count and subsequent
quiet delivery. It passed. This is evidence for a fixture ordering assumption,
not a demonstrated wrong hook header or lost alert. This review did not
independently repeat the author's delayed-hook flake loop, and does not claim
to have exhausted every concurrent publication window.

### Integration and healthy controls

- **011-500:** `Active::check` keeps owed healthy work before abandoning for
  failed runners. It cannot reach completed through that branch. Resume still
  proves the original selection digest; the no-runner exception only lets it
  consume and abandon debt that can never receive an inventory. CLI waiting
  accepts that terminal row only to read a later verdict naming the failure.
  The CLI restart test passed for an already-failed neighbor, a neighbor that
  fails while down, and loss of the only runner. Recovery during both ordinary
  and forced requests passed too. The reviewed base's attribution machinery
  is not reaccepted by this report.
- **Joined routed listing:** the new targeted test reached the fake routed
  listing, failed its walk after a hook joined it, got `WouldBlock` for the
  hook and a failed projected refresh, verified the persisted row, recovered,
  listed both files and cleared the row. This closes the runtime gap marked
  unverified in round 1.
- **Live controls:** a Vite-only config ran exactly the healthy node:test file
  with exit 0. Naming Vitest activated the missing-package reason and exit 3.
  Healthy named status answered pass/complete true in 0.03 s; unmatched named
  status answered 3, `runner-failed`, complete false in 1.04 s. Registration
  said not every file was counted. Stop with `requireFullSuite` continued with
  the runner reason. The clean peer retained its own successful checkpoint.

### Remaining verification limits

Exact-SHA CI was read with `gh run view` and `gh run list`. At report preparation:
[CI 51187625750](https://github.com/hearsay-tools/squeal/actions/runs/51187625750),
[Rust 51187632900](https://github.com/hearsay-tools/squeal/actions/runs/51187632900)
and [parity 51187639105](https://github.com/hearsay-tools/squeal/actions/runs/51187639105)
were still running overall. Private material passed. CI's Node 24 lint/typecheck
and Node 26 jobs passed; Node 22 shards remained running. Parity's kit and both
native-hook jobs passed; its other jobs remained running.

The Rust x86 Linux job `158098207319` subsequently **failed**:

```text
run::failed_runner::a_runner_that_recovers_during_a_request_is_not_left_out_of_it
["run", "--all", "--wait", "30000"]:
No verdict: run failed ...: the inventory changed during selection
left: Some(3), right: Some(0)
test result: FAILED. 414 passed; 1 failed; 3 ignored
```

This is the follow-up request after recovery in this row's test. The same test
passed in the reviewer's serial targeted run. `run/live.rs::inventory` returns
that refusal when its paged selection moves; this guard is unchanged by the row.
No wrong completion or lost test result is demonstrated by the CI output.
Whether recovery should settle sooner, selection should retry, or the fixture
should await it is **unverified**. Do not label this an environment failure or
claim passing Linux CI from the local rerun. The coordinator must resolve it
before release. ARM Linux and macOS remained running; all three Rust jobs had
passed fmt, shipping dependency checks and clippy. The coordinator owns CI
follow-through. These observations are not full-suite passes.
The author's two once-failing load-sensitive tests were not repeated here;
no causal finding about them is made from the supplied reruns.

The additive store format and older-daemon limitation from round 1 remain.
Cross-version live rollback, a real remote host and installed-harness delivery
were not independently repeated. There is no new blocker to dispatch. Require
passing exact-release CI and the remaining release gates before landing.

Delta `4a7254d5e9e35ced2b722914bc25bd60e1e3a374`: **PASS**, narrow source check; no additional tests run.
`Live::refreshed` retries only `Interrupted`, retaining the original deadline; pause and socket calls enforce it, and other errors propagate.
Each retry refreshes and rebuilds the list under revision/withdrawal fences; unready, quiet or conflicting inventories still cannot enter selection.


### Delta: listing read after recovery, 2026-12-23

**PASS `9b37341018bb528e6918d7595e051dae67286b58`**, range
`4a7254d5e9..9b37341018`. No blocker or should-fix found in this delta.
The product source was reviewed read-only at that exact commit on a clean tree.

`listed` accepts an unready no-runner answer only from a refresh. The daemon's
`failures_due` fence makes that answer follow a whole discovery; an unready plain
look does not establish that every runner failed. A stable listing or a refresh
with no runner ends after one refresh. A look that loses readiness asks again.
These refreshes can retry failed runners, reconcile inputs, reset activity and
report analysis; they are not cheap status polls. The loop does not refresh on
each successful look. `retry_failed` advances due times only for attempts that
have not started.

Every callback keeps the caller's original deadline. Socket I/O checks that bound;
run caps each call at 30 s, warmup at the 120 s socket limit within its 600 s budget.
The helper's fixed sleep can add up to 50 ms before the next deadline check,
apart from host scheduling. Errors propagate, except the existing inventory-moved
`Interrupted` retry. Quiet and conflict cannot enter `Selection::new`; held warmup
and other terminal guards remain after the helper. Healthy partial inventories
beside a failed runner still end as incomplete, with the healthy verdict retained.

From `rust/`, each Cargo command used `squeal hold -- nice -n 10 cargo`,
`--locked -j6`, pinned Rust 1.100.1, Node 26.13 and Node 22.19 as the peer:

```text
cargo test --locked -j6 -p squeal-cli --bin squeal failed_runner::tests:: -- --test-threads=1 --nocapture
3 passed; 0 failed; 137 filtered out
cargo test --locked -j6 -p squeal-cli --test cli run::failed_runner::a_runner_that_recovers_during_a_request_is_not_left_out_of_it -- --test-threads=1 --nocapture
1 passed; 0 failed; 417 filtered out
cargo build --locked -j6 -p squeal-cli
Finished dev profile
```

A standalone extraction of the exact helper and its three tests passed all three.
Replacing only the helper body with the previous caller sequence,
`retried(refresh()?, ...)`, failed the unready-look and deadline tests; the
immediate no-runner test still passed. This is a replay of the old call sequence,
not a claim that the full earlier product was rebuilt for a red proof.

The reviewer's built binary, in an isolated HOME with no inherited CLAUDE, CODEX,
XDG or SQUEAL variables, returned warmup's hold refusal in 0.013 s, a held run's
refusal in 0.078 s, and recovered warmup in 0.028 s. Beside failing Vitest, it kept
the healthy file current and returned incomplete. A conflicted run with a 2 s
budget returned no verdict in 2.028 s. The attempted conflict-during-retry probe
did not enter that window: warmup had already ended before the conflict was
injected. Its final assertion expected success while still conflicted and failed;
that assertion supplies no product finding. Quiet and conflict during retry were
inspected in source, not established by that live probe.

Squeal lists zero local test files; affected-path status remains unknown because
the configured remote is dormant. It supplies no Rust verdict. Exact-SHA CI
51195482828, Rust 51195472718 and parity 51195477976 remained in progress at the
final check; private material passed. No full suite or benchmark was run here.
The coordinator owns exact-candidate CI follow-through. No new blocker to dispatch.


### Delta: reopening after a settings repair, 2026-12-23

**PASS `af2e8f9caca7ccaa25181e642f8c05ff49a9a10f`**, range
`9b37341018..af2e8f9cac` (`c436772725`, `af2e8f9cac`). Zero blockers;
one proven should-fix. Product source was read-only at the exact candidate on a
clean tree. This section is committed on top of `origin/main`'s report at
`508a2a0d5db20dd979bba5eee1216a5ddce95d97`.

#### S2: the failure-record read can outlast the caller's deadline

**Proven, should-fix (nonblocking under beta 6d).**
`rust/crates/squeal-cli/src/failed_runner.rs:51` calls `stored(root)` after any
failed first open, including an exhausted deadline. `stored` at line 36 uses the
default store reader's independent 5 s retry budget, before the helper establishes
its 2 s reopen deadline. The caller's budget does not constrain that read.

Live reproduction with the reviewer's exact candidate binary, isolated HOME and
no inherited CLAUDE, CODEX, XDG or SQUEAL variables:

```text
warmup -> exit 0, healthy current file
stop -> exit 0
SQLite connection to .git/squeal/store.sqlite:
  PRAGMA locking_mode=EXCLUSIVE;
  BEGIN EXCLUSIVE;
run --all --wait 10 -> 5.015 s, exit 3
No verdict: the deadline passed before the daemon answered the request; it may still take it once its current work allows
release SQLite lock
warmup -> 0.366 s, exit 0
```

The database had no failed runner at this point. Even discovering that fact waits
for the lock. The command returned a refusal, with no clean checkpoint or false
result, so this bounded latency defect is not a beta blocker. Bound the failure
lookup with the caller's remaining time and return immediately on an exhausted
open deadline. Ordinary WAL writers were not claimed to reproduce the exclusive
lock case. No base run was made to establish the author's claim about the original
registration race.

#### What fits

The open closure runs at most twice. The polling probe opens with `start: false`:
it reads the greeting and registrations without registering or waking. Its absence
condition is only `NotFound` or `ConnectionRefused`; other probe errors cannot
manufacture success, and expiration returns the original open error. The second
open uses the original caller deadline. Run's closure may register and wake/reach
a remote twice across retirement, but it contains no selection, checkpoint or test
queue operation. Those begin only after a successful open. Warmup adds only an
initial status read to its open closure. It still refreshes and validates before
claiming completion. Exhausting the 2 s window returns the original error, not an
old listing or checkpoint.

The new Busy-to-`WouldBlock` mapping is in `status_wait::Live::call`, not its
registration discovery code. Warmup's new probe accepts Busy as a live owner,
then obtains a refresh; it does not treat Busy as ready. The other call consumers
already handle generic errors or success and have no branch on this changed kind.
No new silent retry or successful result was found there.

The unit-only commit gives the deadline test an unready refresh and an unreachable
look. It therefore tests timeout even if the host pauses past the 120 ms deadline
before the first loop condition, without requiring that a retry look occur first.

#### Verification

From `rust/`, commands used `squeal hold -- nice -n 10 cargo`, `--locked -j6`,
pinned Rust 1.100.1, Node 26.13 and Node 22.19 as the peer:

```text
cargo test --locked -j6 -p squeal-cli --bin squeal failed_runner::tests:: -- --test-threads=1 --nocapture
3 passed; 0 failed; 137 filtered out
cargo test --locked -j6 -p squeal-cli --test cli run::failed_runner::repaired_settings_run_at_once -- --test-threads=1 --nocapture
1 passed; 0 failed; 418 filtered out
cargo test --locked -j6 -p squeal-cli --test cli run::failed_runner::settings_that_no_longer_load_end_an_older_clean_checkpoint -- --test-threads=1 --nocapture
1 passed; 0 failed; 418 filtered out
cargo build --locked -j6 -p squeal-cli
Finished dev profile
```

Independent live controls exercised invalid `nodeTest` and malformed JSON, each
beside an older clean result. Still-broken run returned exit 3 with the exact
settings reason in 0.059/0.061 s; warmup did so in 1.007/1.008 s. Repair followed
immediately by run returned 0 in 1.365/1.373 s, and warmup in 0.029/0.027 s.
An ignored execution marker contained one hit across both repair cycles: the
healthy current test was neither lost nor run twice. A 1 ms request directly
after another repair returned exit 3 and no verdict in 0.006 s; the subsequent
normal-budget run recovered. Each fixture daemon was stopped after the probes.

Squeal lists zero local test files and affected-path status remains unknown with
a dormant remote; it supplies no Rust verdict. Exact-SHA CI 51204228717, Rust
51204220300 and parity 51204224488 remained in progress at the final check;
private material passed. No full suite or benchmark was run here. The coordinator
owns exact-candidate CI follow-through. No product source, board or push changed.

Coordinator: S2 is repaired after this review in `80e5080020`, with a test that took 5.0 s on the old code. The repair is reviewed with the rebased commit.


### Rebased candidate: S2 and base interactions, 2026-12-23

**PASS `0ca7da9b54a7c7d41fe0a9f617a13213729d1dbe`**, range
`adf94018da438742c31797be28c61693dee082eb..0ca7da9b54`. Zero blockers;
one nonblocking note below. The earlier passes remain closed. This review covers
`af2e8f9cac..80e5080020` and the interactions with the newer base's 032-530,
changed 032-526 and 011-500. Product source remained read-only; the exact candidate
was clean during verification. This section starts from `origin/main`'s report
at `adaf7e2f37b00e42ce14155f3dd9543c1b3247a0`.

The reviewer's `git diff ... | git patch-id --stable` returned
`431efe5425482df02b483e40aedb6ce1999a265d` for both
`adf94018..0ca7da9b54` and `6f72e61202..80e5080020`.

#### S2 closed

The reopen helper returns its first error without reading the record when the
caller has no time left. Otherwise `stored_within` uses that remaining budget,
capped at 500 ms, for both SQLite retries and its busy timeout. Ordinary reason
lookups also use the 500 ms cap. The exact candidate's new regression test passed.
The reviewer independently repeated S2's exclusive-store reproduction on the
rebased binary:

```text
healthy saved checkpoint; stop
PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE;
run --all --wait 10 -> 0.014 s, exit 3
No verdict: the deadline passed before the daemon answered the request; it may still take it once its current work allows
release lock; warmup -> exit 0
```

This closes the demonstrated 5.015 s overrun. Filesystem and git lookup work
before the SQLite read was inspected, not claimed to have a separate hard bound
against a stuck filesystem or process.

#### Base interactions

- **Withheld history and 032-530.** A failed runner's file retains its history,
  but its current key and pending claim are withdrawn in the failed-record
  transaction. Keying builds only the published runners' files. On return,
  `file.partial` adds the partial-tree segment and disables its walk view, so
  the earlier whole-tree result cannot match. A retained in-memory `Known`
  still has to match that new key. Keeping history does not bypass this check.
- **Last attempts.** Withholding removes the file from the scheduler, while
  retaining its outcome history. Returning work gets a new scheduler entry;
  its refusals are counted there. `finish_after` asks `last_try` for the
  original file/run pairs before passing them to `Outcomes::last_tries`.
  A forgotten running slot is not a last try for a returning file. Refusals
  during a rekey do not write an explanation at the old key. The live returning
  partial-tree file got its terminal unknown explanation after three refusals.
- **Kept checkpoints.** `Active::check` lets the healthy work finish, then
  abandons while `failed_runners > 0`. Its keys and set checks still precede
  completion. Resume rebuilds the digest from the published set and keys,
  so a withheld file or a partial-tree key cannot satisfy the old selection.
  The focused restart regression passed all its internal cases.

An isolated-HOME live fixture used installed Vitest for a recursive `tree/` read
beside a healthy node:test project. It established a clean two-file checkpoint,
then stopped the daemon, broke Vitest's listing and added a directory symlink
inside the ignored tree. At revision 1, the file of the failed runner had a null
key, the healthy file remained current, the old checkpoint was not current and
the new checkpoint was abandoned. Repairing Vitest at revision 2 cleared its
failure record, but its partial-tree key differed from the saved one. The file
remained unknown, the healthy file remained current and the checkpoint was again
abandoned. Named status returned exit 3 and the three-refusal reason. No saved
pass or false completed checkpoint was observed.

Making the tree whole with changed contents, then explicitly refreshing with
`run --all --wait 15000`, returned exit 1 in 1.618 s with the actual assertion
failure, not the earlier pass. Warmup then returned exit 1 in 0.027 s. Restoring
the empty tree returned exit 0 in 0.277 s, with both files current and a completed
checkpoint at revision 2. Fixture daemons were stopped afterward.

#### N2: warmup waits on a terminal partial-tree unknown

**Proven observation, nonblocking note.**
`rust/crates/squeal-daemon/src/registration/analysis/checkpoint.rs:244` treats any
missing current result as pending, without distinguishing the scheduler's terminal
unknown. `rust/crates/squeal-cli/src/warmup/mod.rs:174` waits while that flag is set.
After the returning file exhausted its partial-tree attempts and named status
printed the reason, warmup was still waiting at the reviewer's 40 s cutoff.
A separate warmup after restart made three attempts, then remained open. Repairing
only the ignored tree did not settle it within a further 20 s without an explicit
refresh. An explicit run after that repair settled the actual failure promptly.

This is not a wrong result or an unbounded retry loop: the scheduler stops, warmup
claims no completion, and its source has a fixed 600 s deadline. The reviewer
terminated the probes rather than waiting that full budget. The pending logic
predates this patch; no base comparison proves a new regression. Consider ending
warmup with no verdict once its missing files are terminal unknown, naming the
reason, rather than waiting the budget. This does not block the beta candidate.

#### Verification and limits

From `rust/`, each Cargo command used `squeal hold -- nice -n 10 cargo`,
`--locked -j6`, pinned Rust 1.100.1, Node 26.13 and Node 22.19 as the peer:

```text
cargo test --locked -j6 -p squeal-cli --test cli run::failed_runner::a_locked_store_does_not_hold_an_answer_past_its_deadline -- --test-threads=1 --nocapture
1 passed; 0 failed; 419 filtered out
cargo test --locked -j6 -p squeal-cli --test cli run::failed_runner::an_open_checkpoint_is_not_completed_after_a_restart_beside_a_failed_runner -- --test-threads=1 --nocapture
1 passed; 0 failed; 419 filtered out
cargo test --locked -j6 -p squeal-engine --test assembly failed_runner::a_project_without_its_node_is_a_failed_runner -- --ignored --test-threads=1 --nocapture
1 passed; 0 failed; 300 filtered out
cargo test --locked -j6 -p squeal-engine --test keying trees::a_tree_that_cannot_be_listed_whole_is_refused_and_moves_the_key -- --test-threads=1 --nocapture
1 passed; 0 failed; 46 filtered out
cargo build --locked -j6 -p squeal-cli
Finished dev profile
```

The first exploratory node:test fixture did not exercise recursive-tree keying:
ordinary filesystem reads are not its keyed module loads. It supplies no 032-530
finding. The first Vitest fixture opened its checkpoint before learning directory
inputs and got an honest abandonment; warmup established the keys for the final
fixture. The live scripts' nonzero exits include those fixture assertions and the
N2 warmup cutoffs, not failing Rust regressions or a false-pass finding.

Squeal lists zero local test files; affected-path status remains unknown with a
dormant remote and supplies no Rust verdict. Its two new complexity reports name
`bench/beta-check/scenario.py`, in the base and outside this review's product
scope; no test failure is inferred from them. Exact-SHA CI 51215715455, Rust
51215706144 and parity 51215710724 remained in progress at the final check;
private material passed. No full suite, real routed/container run or benchmark
was run here. The coordinator owns exact-candidate CI follow-through. No product
source, board or push changed.
