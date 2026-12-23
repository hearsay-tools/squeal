# Beta.5 fixes: independent re-review R3

## Verdict

**FAIL `5b05b619bff4a090babb752dffd74149baa8de28`** against R2
`1e069df9e27d89e9545c7ad4051d8741bc57a8dc`: **1 proven blocker (B3)**.
R2 B2 is closed by source inspection. N1's fixture repair preserves its
changed-tail assertion. R1 B1 remains closed. No other should-fix or nit.

B3 is proven by the complete source call chain and the existing consumer
contract, not by a reviewer-run runtime reproduction. It was sent immediately
to `@1825`, who confirmed the contract and assigned a separate focused
red/green probe to `@1825.7`. That probe remains pending at this report.

## Verification

Set `GIT_NO_REPLACE_OBJECTS=1` before inspecting commits.
`git rev-parse HEAD` returned the pinned candidate above and
`git status --short` was empty. The named candidate branch is absent from
this worker's local refs; all comparisons use the exact supplied commit.
No product edits, dependency installation, installed-tool changes, live
daemon changes, local full suite or push were performed.

| Command or evidence | Actual result |
| --- | --- |
| `git diff --stat <R2> HEAD` | Three Rust commits: checked-open refusal, large-walk fixture settlement, and source-reader waits; parity workflow coverage added. Remaining changes are documentation and historical benchmark artifacts. |
| `git diff --check <R2> HEAD -- rust .github/workflows/rust-parity.yml` | Exit 0. The whole-range check exits 2 for an extra final blank line in each of two historical benchmark `run.log` files; no runtime consequence. |
| `git diff --name-only <R2> HEAD -- src plugins package.json pnpm-lock.yaml install.sh test/cli/install-sh-rust.test.ts` | Empty. R1/R2 installer repairs and frozen TypeScript surfaces are unchanged. |
| Session launcher `squeal checks` | Zero discovered tests in this worktree; default edit-triggered test group, no Rust, typecheck or build coverage. The session reports no dependencies installed. Installation is forbidden by this brief. |
| Session launcher `squeal status --wait 60000 rust/crates/squeal-cli/src/status_wait/mod.rs test/cli/install-sh-rust.test.ts`, twice | Both exited 3 after 60.0 s: revision 0 not listed, selection partial and empty, no verdict. This is not a Rust or installer pass. |
| Parent-supplied Boat `@1825.4`, `d0eab51c9c` | Reported Node 24: 120 targeted passes (5 status unit, 11 socket unit, 31 service socket, 19 status-wait, 2 new ignored reader waits, 52 status-at/run), fmt and workspace Clippy with warnings denied. Not independently rerun. |
| `git diff --stat d0eab51c9c HEAD -- rust src plugins .github/workflows/rust-parity.yml` | Only the N1 fixture and parity workflow differ. The product sources match that Boat tree; the complete candidate and N1 test inputs do not. |
| Parent-supplied red proof | Both new reader-wait tests fail when added alone to `82d2b842e8`. This establishes their regression value, not coverage of B3. |
| `node --experimental-strip-types --disable-warning=ExperimentalWarning scripts/check-private.ts` | Exit 0. Warned that `SQUEAL_PRIVATE_DENYLIST` is empty, so that rule was skipped. |

Read CI with `gh run list --commit <candidate> --json
databaseId,name,headSha,status,conclusion` and `gh run view <run> --json
headSha,status,conclusion,jobs`. Every observed run has the exact candidate
SHA. At the observation on 2026-12-20, approximately 23:14 Europe/Warsaw:

| Exact-candidate workflow | Observed state |
| --- | --- |
| [CI 50686788065](https://github.com/hearsay-tools/squeal/actions/runs/50686788065) | In progress. Node 24 lint/format and typecheck passed. Version-sensitive tests, builds and Node 22 full-suite shards pending. |
| [Rust 50686788036](https://github.com/hearsay-tools/squeal/actions/runs/50686788036) | In progress on Linux x64, Linux arm64 and macOS. Fmt passed on all three. Shipping checks, Clippy and tests not complete. |
| [Rust parity 50686787991](https://github.com/hearsay-tools/squeal/actions/runs/50686787991) | In progress. No completed paired-Node source-reader or large-walk result claimed. |
| [Rust release bundles 50686788001](https://github.com/hearsay-tools/squeal/actions/runs/50686788001) | In progress. |
| [Private material 50686787990](https://github.com/hearsay-tools/squeal/actions/runs/50686787990) | Success. |

The parent's R3 Squeal revision 35 evidence has all 15 installer tests current,
no known failures, Rust/workflow unmatched and 2 unknown globally. It is
separate from this worker's unavailable selection. No full-suite pass is
claimed. Earlier R1/R2 CI failures remain recorded in those reports.

## B3: source-reader promotion grants explicit execution authority

**Proven, blocking scheduling and side-effect regression.** Spec 011 C15:
"It changes only the order in which queued files are taken. It does not
change which files run" and "Promotion does not make the slow tier eligible
while a consumer is in a turn; `squeal run --slow` does." Spec 032 D15
requires preserving lifecycle, side effects and existing holds.

The existing TypeScript consumer test
`test/cli/status-wait-group-readers.test.ts:40` selects three source readers
in an `at: manual` group. It explicitly requires the wait to leave those
files for `squeal run browser`; it executes that separate command to obtain
their results. `src/core/scheduler/request-intake-requests.ts:35` implements
promotion as queue reordering, without a new file request.

R3's complete contrary path:

1. `status_wait/promote.rs:33` accepts any selected queued source reader.
   Neither its stored row nor the phase overlay filters slow/manual groups.
2. `status_wait/ask.rs:132` sends those readers through `live.promote`.
   `status_wait/live.rs:179` encodes **`Request::Run`**, not a queue-only
   promotion. The new broad-tail path at `ask.rs:143` similarly calls
   `Explicit::Backlog`.
3. `squeal-daemon/src/registration/drive.rs:350` and `:364` route these to
   `WorktreeEngine::request_backlog` and `request` respectively. Both enter
   `squeal-engine/src/assembly/groups.rs::request_local`.
4. `assembly/groups.rs:89` calls `scheduler.request` with the engine's
   current key. `squeal-scheduler/src/groups.rs:108` marks that queued row
   `requested`. Its slow planner at `:195` then bypasses the group's moment;
   `:213` bypasses its overload guard and `:240` selects unleased execution.

Concrete scenario: warm a test importing `lib.mjs` in a manual group, then
edit `lib.mjs`, leaving the group's re-keyed test queued. Merely invoking
`squeal status --wait 5000 lib.mjs` now explicitly requests that test and
makes it eligible without `squeal run <group>`. The test can have observable
side effects. The same mechanism affects slow/group readers, below the cap
through `Run` and in a broad selection's tail through `Backlog`. It requires
no race. It is not a claim that the resulting test pass is stale or fabricated.

**Concurrent-revision boundary:** the client checks queued status at the
observed key/revision, then discards both when constructing path-only
`TestFileRef`s. Neither RPC carries the selected key, revision or withdrawal
counter. At application, `request_local` uses the latest inventory, can
enqueue an absent/unknown row, and grants the request at that latest key.
Thus the pre-send `synced` proof is not an application-time fence. Changing
a selected reader into a manual group before application reaches the same
proven explicit-authority mechanism. An independently timed CLI race or a
lookup-only re-enqueue has not been run here; those are not additional
blockers or claims of a reproduced race.

**One-worker fix:** give source waits queue-only promotion/release at the
daemon owner. Preserve group eligibility and request flags, validate the
selected queued key/revision when applying the operation, and refuse or
re-read a moved cut. Do not use a broad run request to implement catch-up
release or ask an unknown reader for a run. Keep legitimate explicit
own-file retries separate. Cover manual/slow readers and an intervening
re-key, while retaining both passing source-reader regressions and caps.

## B2 and N1

**B2 closed by source; exact-candidate runtime pending.**
`squeal-daemon/src/service/mod.rs:176` maps only a missing engine from the
checked HookOpen's input normalization to `Conflict`. Other refusals remain
unchanged. Normalization still runs before `lifecycle_with`, which receives
the original checked target/prior pin and performs admission. No successful
open is manufactured and no owner check is bypassed. Native and unchecked
operations are unchanged. The research file records three checked-open
passes and a 154-pass service target on the repaired inputs; those are
earlier isolated evidence, not this reviewer's exact-R3 execution.

**N1 fixture repair fits; original race cause remains unverified.**
`tests/hook_read/mod.rs:147` disables unrelated analysis writers and waits
for the baseline file's `Settled` phase. It installs the synthetic walk
before taking `owner.fresh`, so the cut actually consumes that walk. The
test still requires optional closure suppression, successful initial guard
revalidation, and failed revalidation after replacing the walk's tail.
The assertion is not loosened. `research/beta-5-validation.md` records ten
passes per Node pairing, using 22.19.0 and 26.13.0; it explicitly does not
claim reproduction of the original `WouldBlock` race. The ignored case
remains included in both clone-daemon parity jobs via `store_and_engine`.

## What fits and inputs for re-review

- Live phases can only turn a non-current selection into pending, never
  into current. Keys and row revisions must match. Pagination rejects a
  changed revision, count or inter-page withdrawal counter; the 2,906-row
  unit case crosses offset 2,048. A refused page prevents synchronized
  settlement. Current-result certification retains the store marker and
  bracketing checkpoints. No new false-pass path was established.
- Selection accumulates source/folder overlap and computes explicit own
  names independently. A folder excludes its files from source promotion;
  an explicit own path retains its separate treatment. The source cap counts
  current files, promotes at most 50 queued direct importers in turn above
  it, and sends the remainder to backlog. Socket chunks bound count and name
  bytes. These client-side bounds do not close B3's owner-side authority gap.
- RPCs use the wait's remaining deadline and the owner registration fence.
  Source waits retain the prior remote-wake path. Acknowledgement alone
  cannot certify a result; the next read must synchronize again.
- The new ignored reader regressions are explicitly selected in Rust parity
  CI on both the floor and development Node executables. They prove ordinary
  and broad edit-tier progress; neither includes manual groups or a
  revision change at application.

The paired correctness/performance run remains **pending**, owned by
`@1825.5` on Boat: `@hooks`, default 24 steps, 3 repeats, TypeScript
`5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` versus this pinned Rust R3
candidate. Historical failed pairs in this diff use Rust `121af592d029` or
`5ccbbc7cc169`; they are not R3 evidence. Do not claim the multi-file
benchmark correctness gate passed, or infer speed from an incomplete pair.

Re-review the exact repaired SHA against B3 and its delta. Preserve B1/B2's
closed conclusions, N1's changed-tail guard, phase provenance, caps and
deadline handling. Require successful exact-candidate CI before main and
retain the benchmark owner's pending correctness obligation. This FAIL
candidate must not land.
