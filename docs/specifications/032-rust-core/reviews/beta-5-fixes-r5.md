# Beta.5 fixes: independent candidate review R5

## Verdict

**PASS `ac1358675531409db6b34b2889a8a7c0e4ba419e`** against R4
`6f326fb8652b40d28c030305910078032ebabfff`: **0 proven blockers,
1 should-fix, 0 nits**. Exact-SHA Rust and parity CI failed; this review
does not waive either gate. The new deadline test failed on macOS, with
cause unconfirmed. See S1.
The verdict covers this code and tests delta. It does not certify resolution
of R4's stress failures, delayed post-edit delivery or missing SessionStart.

## Verification

Set `GIT_NO_REPLACE_OBJECTS=1` for commit inspection and remote checks.
At entry `git rev-parse HEAD` returned the pinned R5 SHA and
`git status --short` was empty. Read the R5 verification/repair briefs,
032 D15, 011 C6/C15, 019 D6, the R4 review, early challenge and validation
research. No product edits or pushes.

| Command or evidence | Actual result |
| --- | --- |
| `git diff --check 6f326fb8652b HEAD -- rust` | Exit 0, no output. |
| `git diff --name-only 6f326fb8652b HEAD -- src test plugins package.json pnpm-lock.yaml install.sh .github/workflows` | Empty. TypeScript, bundles, frozen surfaces and CI definitions are unchanged. |
| Session launcher `squeal checks` | Default edit group, zero listed test files. No Rust coverage. |
| Session launcher `squeal status --wait 60000 rust/crates/squeal-cli/src/status_wait/mod.rs rust/crates/squeal-cli/src/hook/mod.rs` | Exit 3 after 60.1 s. Revision 0, selection unknown, tests not listed, remote dormant. No test verdict. |
| Boat `cargo fmt --all -- --check` | Exit 0. |
| Boat `cargo test --locked -j 2 -p squeal-cli --bin squeal status_wait:: -- --test-threads=2` | Exit 0: 14 passed, 0 failed. Includes nine pacing units, moving/multi-page phases and source-reader promotion. |
| Boat `cargo test --locked -j 2 -p squeal-cli --test cli status_wait:: -- --test-threads=2` | Exit 0: 24 passed, 0 failed, 3 reader tests ignored, 38.44 s. All five new pacing integrations passed, including rekey, moving cuts and deadline edges. |
| Boat `cargo test --locked -j 2 -p squeal-cli --test cli status_wait::readers:: -- --ignored --test-threads=1` | Exit 0: 3 passed, 0 failed, 10.17 s. The 9-reader, 62-reader and mixed-manual cases actually ran. |
| Boat `cargo test --locked -j 2 -p squeal-cli --test cli daemon::deadline:: -- --test-threads=1` | Exit 0: 1 passed, 0 failed, 2.80 s for setup, blocked hook and subsequent delivery. The passing assertions bound the blocked hook itself between 1.5 and 2 s. |
| Boat `cargo test --locked -j 2 -p squeal-daemon --features dev-harness --lib post_edit:: -- --ignored --test-threads=1` | Exit 0: 2 passed, 0 failed, 12.10 s. Two initial invocations incorrectly selected the integration target and matched zero tests; neither supplies a boundary-test pass. |
| Boat `cargo clippy --locked -j 2 -p squeal-cli -p squeal-daemon --all-targets -- -D warnings` | Exit 0. Cargo separately warned about the existing unused `squeal-status` manifest dependency. |

The Boat input is `git archive` of the exact R5 Rust, contract/test,
TypeScript runner bundle and package inputs, plus the same commit's
`pnpm-workspace.yaml`. The first install omitted that workspace file and
failed `ERR_PNPM_IGNORED_BUILDS`; adding the exact file and repeating
`pnpm install --frozen-lockfile` passed with pnpm 12.15.0. That setup
failure is not a candidate defect. The sandbox is Linux x64, 4 vCPU, with
Rust 1.100.1, CLI test Node 26.13.0 and boundary peer Node 22.19.0. Nothing
was installed or compiled locally. All 44 targeted tests passed. The owned
sandbox was deleted after collection; `boat info` then returned not found.
No local full suite was run or requested. TypeScript lint/typecheck/build
evidence comes from candidate CI, not an independent rerun here.

Read CI with `gh run list --commit <R5> --json
databaseId,name,headSha,status,conclusion` and `gh run view <run> --json
headSha,status,conclusion,jobs`. All five runs name the exact R5 SHA.
Observed on 2026-12-21 at approximately 04:52 Europe/Warsaw:

| Exact-candidate workflow | Actual result |
| --- | --- |
| [CI 50722575083](https://github.com/hearsay-tools/squeal/actions/runs/50722575083) | In progress. Node 24 lint/format, typecheck, version-sensitive tests, build and both bundle-drift checks passed. Node 26 version-sensitive job passed. All six Node 22 shards pending; no full-suite pass claimed. |
| [Rust 50722575118](https://github.com/hearsay-tools/squeal/actions/runs/50722575118) | Failure on macOS. The new `status_wait::pace::a_result_in_the_last_second_settles_the_wait` failed with timeout/unsynced at 2,503 ms (S1). The unchanged `status_at::live::regressions::simultaneous_zero_wait_runs_serialize_admission` also returned exit 3 instead of 0; cause not established here. Both Linux jobs passed. |
| [Rust parity 50722575094](https://github.com/hearsay-tools/squeal/actions/runs/50722575094) | Failure in native hook processes dev-first during fixture startup, before the actual slow-poll test. `endings::slow::first_poll_rotates_once_then_holds_on_the_new_nonce`: native fault at 2.000 s, Starting after 2.009 s, Ready at 2.094 s with no registered roots. Other five jobs passed. The log does not identify the R4 missing-SessionStart cause. |
| [Rust release bundles 50722575084](https://github.com/hearsay-tools/squeal/actions/runs/50722575084) | Success, all four targets. |
| [Private material 50722575153](https://github.com/hearsay-tools/squeal/actions/runs/50722575153) | Success. |

The coordinator owns the paired benchmark: TS `5ccbbc7cc169` against
R5 `ac1358675531409db6b34b2889a8a7c0e4ba419e`, `@hooks`, default Boat,
24 steps, three repetitions, worker `@1825.19`. It is pending. No new
benchmark or provider pass is inferred here.

Supplied pacing evidence in `research/beta-5-validation.md` and the wait
notes is narrower: three alternating 20 s pending-directory pairs on one
quiet Boat sandbox, Node 24.22, 287–289 store reads before versus 21 after,
all timing out rather than settling early. The measured `e4d2feb992` wait
implementation matches R5: `git diff --stat e4d2feb992 <R5> --
rust/crates/squeal-cli/src/status_wait` lists only `NOTES.md`. This is supplied
measurement evidence, not an independently repeated number or stress pass.

## Blockers

None established in the R4-to-R5 code/tests delta.

## Should-fix

### S1. Make the timing fixtures discriminate under load

**Proven CI test failure; cause unverified; non-blocking to this scoped
spec/code verdict.** The exact-SHA macOS job
[156517989007](https://github.com/hearsay-tools/squeal/actions/runs/50722575118/job/156517989007)
failed the new `a_result_in_the_last_second_settles_the_wait` at
`rust/crates/squeal-cli/tests/status_wait/pace.rs:102`. The assertion
expected exit 0 but got 3. Its output had one current passing file,
`waitedMs: 2503`, `outcome: timeout`, `result: none`, `reason: unsynced`.
This is a failed acceptance assertion, not a passing candidate-CI result.

That text does not establish when the pass was published or which part of
the synchronization proof failed. A shortened final confirmation budget,
publication during the final cut and scheduler delay remain **plausible**.
The final pass reserves the previous pass's cost plus 30 ms; its actual
RPC/store/confirmation work may cost more. The refused proof cannot safely
be converted to a pass merely because its snapshot shows current rows.
No product correctness break is established by this log alone. The same
case passed in the isolated two-thread Boat run; that does not erase the
macOS failure or prove a load cause.

There is a separate **plausible test fragility** in the paired deadline
fixture:
`rust/crates/squeal-cli/tests/status_wait/pace.rs:115` releases the runner
1,800 ms after the parent spawned a 1,500 ms wait. The child's actual
deadline starts in `execute`, after scheduling and CLI setup. If that entry
is delayed by more than the 300 ms separation, this nominally after-deadline
result can arrive before the real deadline. A legitimate settled pass would
then fail the timeout assertion. The last-second and 900 ms cases also
depend on runner publication and CLI scheduling fitting a small window.

`rust/crates/squeal-daemon/tests/service/boundary/post_edit.rs:121`
observes an executing three-second flight, then assumes it remains active
through the edit and hook. A descheduled test thread can lose that condition.
The additional `<500 ms` assertion measures scheduler delay too.

A bounded test-only follow-up should first record the child's deadline,
publication time and each failed proof conjunct. Gate flight completion
explicitly and acknowledge the wait's first pass before positioning a
publication relative to its deadline. Keep the real process/outer-budget test and the product
deadlines intact. Do not solve this by extending the hook contract or
treating late results as current. A product change to the named-wait
mechanism would be repair four counting the previous queue repairs and
needs the human decision required by `process.md`; this review authorizes
no such repair.

## Nits

None.

## What fits

### Whole-pass pacing and the final read

**Proven by source inspection and targeted runtime checks.**
`squeal-cli/src/status_wait/mod.rs:292` sends every continuing ordinary
pass through `Pace`, including refused or moving cuts. The live status,
reader selection, phase pages, both checkpoints and full status snapshot
all precede that one pacing point. Startup's schema retry is still bounded
by 750 ms; the dormant wake and `asks.decide` reread remain one-shot.
There is no new repeated promotion or explicit-run loop.

An agent-requested wait uses at least one second between ordinary passes,
or the existing longer page-proportional interval. No result or selected-key
cache survives between passes. This reduces repeated work; it does not
make an individual full snapshot cheaper or fix a blocked initial refresh.

`status_wait/pace.rs:45` plans a final pass with the previous repeatable
work plus a fixed 30 ms cushion, capped at one period. A blocking initial
refresh is subtracted from the estimate. An overestimate does not force an
early timeout: another paced pass can follow. Tail gaps are at least 30 ms;
planned ending cuts leave less than 60 ms, independent of phase-page count.
After waking, the CLI checks for at least 10 ms left. A later wake retains
the last cut rather than launching a zero-budget RPC. Scheduling slip can
still miss the final read; this is not a hard real-time guarantee.

The synchronization proof is unchanged: current registration, ready and
non-conflicting observation, matching checkpoint cuts, marker, revision,
inventory count and stored file keys/revisions, with a successful phase
walk where needed. A refused cut cannot settle a pass. Manual `Awaits`
work still neither holds a source wait nor counts as current. R4's
queue-only `MoveUp` and one-time keyed retry decisions remain in place.

### PostToolBatch watchdog and receipt ownership

**Proven by source inspection and the real CLI regression.**
`squeal-cli/src/hook/mod.rs:53` changes only normalized `post-tool-batch`
to the existing Stop budget of 1,800 ms. Claude Code's `post-tool-use`
alias normalizes to that name. Other hook budgets are unchanged. The
deadline still starts at `io.origin` and propagates through the existing
stdio watchdog, transport, write and vote path; no inner fresh budget was
introduced.

The watchdog exits without synthesizing delivery or an accepted vote.
The new CLI test stops the fixture's real daemon and requires silent exit
after at least 1,500 ms and before two seconds; after resuming it, the next
hook must deliver the still-owed failure. This distinguishes an actual
timeout from an early unavailable endpoint.

No reservation, projection, receipt or settlement code changed. In
`squeal-daemon/src/invocation/mod.rs:254`, output stays bounded by the
original entry deadline. The existing receipt book pays the exact offered
bundle, not the current result at vote time. A delayed acceptance therefore
does not pay a subsequent recovery, and a refused or lost preparation pays
nothing. R5 adds no readiness retry that could duplicate an offer or vote.

### Busy-adapter post-edit delivery remains delayed

The two new live boundary tests characterize the existing difference:
an idle edit can disclose owed recovery; an edit beside a shared-adapter
flight refuses Busy, preserves debt and discloses recovery once a later
fresh cut is available. The tests do not implement a repair. In particular,
successful later delivery does not prove prompt delivery under R4 stress.
They use node:test, not the benchmark's Vitest workload, and do not identify
which refusal each silent benchmark hook encountered.

## Limits and inputs for the next decision

- The R4 default and large stress correctness failures remain evidence
  against R4. R5's isolated polling and watchdog improvements cannot certify
  their resolution. Exact-R5 paired measurements belong to the coordinator.
- The busy-adapter delay and missing SessionStart under load remain open.
  Serving history after a Fresh refusal or changing engine scheduling would
  require the separate decision described by the repair brief and D15.
- Each repeated pass still reads the full status snapshot. The existing
  mismatch with C6's cheaper-per-poll goal predates this delta; the repair
  bounds repetition without claiming to close that larger issue.
- The moving-cut integration case creates result movement but does not
  assert that a particular proof was refused. Source control flow and unit
  tests support the refusal pacing argument; this is not deterministic
  injected-race coverage or a six-worktree load proof.
- This candidate PASS is scoped to the new delta. Pending or failed
  exact-SHA CI, measurements and unresolved correctness evidence still
  require their own disposition before landing or release.
