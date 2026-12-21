# Beta.5 R6 early challenge, 2026-12-21

Analysis only for rows 032-348 through 032-350 in
`tasks/beta-5-r6.md`. No candidate verdict, experiments or product edits.
The independent final review remains required.

## Evidence and limits

Inspected HEAD `a9bfb41f2f0af894260876959b52cd235adf6342` with
`GIT_NO_REPLACE_OBJECTS=1` for commit inspection. Initial
`git status --short` returned no entries. This is the dispatch tree, not
an implemented R6 candidate.

```text
git rev-parse HEAD
a9bfb41f2f0af894260876959b52cd235adf6342

git diff --stat ac1358675531409db6b34b2889a8a7c0e4ba419e HEAD -- \
  rust/crates/squeal-cli/src/status_wait \
  rust/crates/squeal-cli/src/hook \
  rust/crates/squeal-cli/src/status_at \
  rust/crates/squeal-cli/tests/status_at \
  rust/crates/squeal-daemon/tests/hook_process
(no output)
```

Read 032 D15, 011 C6/C15, the amendment log, the R6 brief,
`research/beta-5-validation.md` and `research/beta-5-r5-confirmation.md`.
Read the native paths below and the original TypeScript files through
`git show squeal--v0.1.812:<path>`. The CI timings and F4 measurements below
are attributed to those existing reports; they were not re-measured here.
No CI logs were newly retrieved.

No install, build, lint, typecheck, test, remote check or benchmark was run.
The brief expressly prohibits experiments. Squeal reported revision 0 with
no installed dependencies and no test results inherited in this worktree.
No check is claimed to pass. The cases below are proposed distinguishing
tests, not results. All changes in this task are this report.

032 D15 requires preservation of machine output, exit status, lifecycle,
side effects, correctness, provenance and uncertainty. None of the three
areas can be cleared by changing wording, accepting an earlier cut or
relaxing an assertion.

## 032-348: price the replacement read and distinguish the deadline facts

**Proven source facts; previously demonstrated defect.**
`status_wait/mod.rs:138-144` excludes the first refresh's elapsed time from
the measured repeatable work. At line 296 that work prices the next pass.
The replacement pass makes a plain `Status` RPC, reads selection and status,
and obtains checkpoint evidence. `pace.rs:45-56` reserves the measured work
plus 30 ms, capped at the ordinary period. The cost of the replacement RPC
is not established by subtracting a different, blocking call.

F4 in `research/beta-5-r5-confirmation.md` already demonstrates the missed
confirmation: 70 ms added only to plain `Status` produced four R5 timeouts
in four attempts, while R4 settled four of four. The reported publication
was about 420 ms before the deadline. The macOS failure has the same output
signature, but its log does not establish that cause. A delay on every RPC
did not reproduce F4 and changes the race.

**TypeScript contract read.** `src/cli/wait/wait.ts` `pollStatus` owns the
read, immediate action reread and pause in one loop. Its pause ends at the
deadline or sync answer. `wait/presence.ts` `readBound` marks the read final
when it begins at or after the deadline, and gives that read the full status
busy timeout. `wait/named.ts` reads the current result; it uses
`deadline - 1` for promotion/standing wording. That is not a recorded-result
timestamp filter. Reuse the single pacing owner and deadline accounting.
Do not infer a new historical-result cutoff from the word "deadline".

**Plausible repair failures and the smallest distinguishing cases:**

| Case | Controlled distinction | Required evidence |
| --- | --- | --- |
| Replacement cost | Keep the F4 fixture; charge only plain `Status` 70 ms. Publish with enough time left for a complete fresh pass. | Stable current result settles within the original budget; record the complete replacement pass, not just cost after refresh. |
| Moving cut | Publish between the before/proof checkpoints, then hold the new cut stable. Repeat with movement during the last read. | Reject the mixed cut; use another bounded fresh attempt only while the original budget permits. Never combine new rows with saved proof. |
| Expensive first refresh | Let the first refresh consume most of a short wait; make the next plain call materially cheaper, then test the reverse cost relationship. | Neither reserve the entire blocking refresh again nor assume its replacement is free. Preserve startup probe and promotion reread behavior. |
| Late publication versus late observation | Control durable result publication on each side of the actual CLI deadline, separately from runner release and CLI return. Also place publication during an already-started final read. | Record publication, read/proof start and completion, and the original deadline. Compare the boundary with TypeScript before introducing a timestamp cutoff or extra grace. |
| Work bound | Hold a selection pending; separately move its cut repeatedly. | Ordinary waits remain about one pass per second, with an explicit finite extra-read bound. Keep 9/62-reader and mixed-manual-work checks; count refused passes too. |

The existing after-deadline fixture releases its runner at 1800 ms for a
1500 ms wait. That does not exercise publication during an in-flight final
read. A runner release timestamp is also not a durable publication timestamp.
A late return can reflect delayed observation of an on-time result.

**Bounded owner action.** Keep pacing decisions in one owner under
`status_wait/`. Give it the whole replacement-read cost and an explicit
bound for rechecks after movement. Test the planner's clock arithmetic and
retain one F4-style integration discriminator. Do not scatter immediate
retry exceptions through the loop. A failed proof remains unsynced.
Test-only control outside the assigned files needs ownership from the parent;
no production environment switch is justified.

For macOS failures, assertion diagnostics should retain elapsed times of
refresh/plain status, selection, before/proof, the compared cut markers,
remaining budget and the refused condition. A final JSON payload alone
cannot date its rows or identify which freshness condition failed.

## 032-349: the watchdog and cold registration are separate causes

### H1. Bound the complete applicable hook family

**Proven source facts; plausible incomplete repair.**
`hook/mod.rs:45-57` gives ordinary events two seconds and reserves 200 ms
only for Stop and PostToolBatch. `Entry.deadline` is `io.origin + budget`
at line 75. A new per-operation timer that starts after discovery or stdin
would lose time already spent. The recorded R5 benchmark PreToolUse took
2010 ms from the outer measurement, although its exit code was zero.

**Smallest distinguishing test.** Drive the shipping launcher against a
blocked real endpoint and a healthy endpoint, measuring launcher-to-exit.
Enumerate the events that actually use the two-second branch, including
aliases. Preserve the existing Stop/PostToolBatch reserve. Controls must
leave Antigravity PreToolUse's five-second outer budget and 1500 ms decision
bound, Codex interrupt/session-end's three seconds, and waiter/StopSlow
unchanged. A renamed PostToolUse that routes to PostToolBatch must receive
the same applicable budget.

A short silent return is insufficient. Pair it with a healthy registration,
owed failure and owed recovery, then call again after endpoint recovery.
Assert the original consumer generation, registration, cancellation and
turn/hold state, as applicable. News not handed off must still be owed;
successful delivery must not repeat.

**TypeScript invariant to reuse.** In `src/harness/shared/hand-off.ts`,
`writeThenCommit` settles reports only after output succeeds; a failed/late
write abandons them, then the wrapper waits for sent writes. The native
equivalents are `invocation/mod.rs:254-279`, `exchange.rs` `Report::vote`
and `native/controls.rs:74-95`. A received report, rendered text, empty
stdout or successful socket send is not a confirmed accepted vote.

**Plausible repair failure.** Moving the kill earlier can interrupt a
prepared report or its final vote. Test blocked/broken output and expiry
around the vote in addition to a blocked initial socket. Keep the existing
rule that a rejected Slow delivery can consume its hold while leaving news
owed (`hook_process/endings/slow.rs` `rejected`). Do not reset the hold just
to obtain another output opportunity. A cancellation must retain the exact
pending ID; replaying registration or an ambiguous vote is not a retry.

**Bounded owner action.** One absolute budget should cover the applicable
shipping event, including its launch/exit reserve and downstream calls.
Change no unrelated event budget or delivery protocol. Use the existing
dedicated hook tests; `tests/daemon/deadline.rs` belongs to 032-348, so any
shared-test edit must be coordinated first.

### H2. Establish where cold startup stopped

**Proven source facts; unverified cause.** The existing report for parity
run `50722575094` gives a hook fault at 2.000 s, daemon Starting at 2.009 s,
Ready at 2.094 s and no registered roots. This cannot prove a registration
transaction began. Shortening the watchdog alone makes that failure earlier.

The failing `endings/slow.rs` test first calls `register(pair, Codex)`.
`hook_process/fixture.rs:121-157` launches the DEV driver with
`--scratch-probe` for SessionStart. The shipping CLI's
`hook/provider.rs` is a distinct entry path. In the shipping path,
`Session::connect_at` ensures a live daemon and reads its registrations;
preflight and eligibility precede `Session::register`. Fixing that provider
does not by itself establish a fix for the DEV-first setup failure.

**Smallest distinguishing trace/test.** For one cold hook, record spawn,
Starting, Ready, register request/answer, consumer open, output and vote,
all against the same entry deadline. Pair a warm-daemon control. Repeat
parallel roots/sessions and record daemon/registration IDs, so "one daemon"
does not accidentally mean "only one root registered". Require a later
healthy hook to complete any owed registration and news once. Distinguish
timeout before Ready from timeout after Ready but before registration.

TypeScript `src/harness/shared/ensure.ts` distinguishes `spawned` from
`alive` and joins an already-current start. It does not treat spawn as proof
that registration completed. Preserve that distinction and avoid duplicate
startup under parallel calls. The actual native cold-start bottleneck is
unverified here. Daemon-side implementation requires the specific ownership
request in the brief, rather than a larger CLI timeout or weaker setup test.

## 032-350: a joined receipt is not a completed comparison

**Proven source facts; unverified production cause.**
`tests/status_at/mod.rs` `Repo::pair` seeds both `a.test.mjs` and
`b.test.mjs` as passing at `HEAD~1`. The regression changes a to fail in
HEAD and b to fail in the working tree. Thus two `pass -> fail` entries
are meaningful; b is not absent at the comparison commit.

Keep these boundaries distinct:

1. `checkout/places.rs` holds the clone lock through
   `mailbox::admit`. `mailbox.rs:28-48` publishes each ask and advances
   `accepted`; a join pins that number without appending an ask.
2. The single owner drains requests in order. `reply-N` records selection
   and enqueue facts, not completed tests. `active.rs:34-74` waits for the
   pinned last receipt and folds earlier ones into the join.
3. Inventory, key and result visibility can change after those receipts.
   `active.rs:182-190` explicitly rereads the current side after the barrier.
4. `state.rs` resolves exact project/path/key records and checks their
   producer. `checkout/proven.rs:184-190` can retain a pending phase until
   the producer seals a completed run. `complete` publishes proof before
   advancing its checked watermark. A raw result without proof is not a
   usable commit verdict.

`Queue::running` at `queue.rs:319-324` watches tracked files that still have
a pending phase. Therefore "the join returned unknown" alone cannot tell
whether admission was lost, a file was not selected, its phase disappeared,
or the result was correctly refused for lack of valid proof.

**Smallest deterministic interleaving to request from the worker:**

1. Submit A and B through independent `--run --wait=0` callers for the
   fixture's distinct files. Record both accepted sequence numbers and the
   shared owner identity. Let both CLI processes return; that need not mean
   either background run finished.
2. Gate the owner before B's receipt, without holding the admission lock.
   Let A's runner finish. Start the join after both callers exited. Its
   barrier must cover both admitted requests and it must not return a
   supposedly complete comparison of A alone.
3. Release B. Independently gate result publication and producer proof so
   receipt, completed runner, durable result and usable verdict cannot be
   mistaken for one another. The join waits for the work it covers, within
   its existing bound, and then reports both sides from current keys.
4. Reverse A/B and repeat on a reused checkout. Include a shared-key control:
   two admissions must remain independent while execution is deduplicated.
   A join must append no ask, force no rerun and create no checkout. Keep
   the existing stop/owner-change and checkout-mutation protections.

For an unknown, retain file, side, key, revision, pending phase, selected
membership, receipt files/asked fields, accepted/barrier numbers, producer
run, checked watermark and matching proof. These data discriminate the
failure; an added sleep or a longer CLI wait does not. A gate outside the
assigned seam requires an ownership request first.

**When unknown is legitimate.** A completed run can lack a usable result,
the producer can have unverified inputs, or the join can reach its deadline
before result/proof publication. Such cases keep uncertainty and exit 3.
They must not be changed to pass or fail merely because the owner wrote a
receipt. Conversely, silently dropping still-admitted work or returning
before its usable result becomes observable is a candidate defect to prove.
No branch is identified as the macOS cause by this source inspection.

**TypeScript behavior to preserve.** `src/cli/status-at-call.ts` rereads both
sides after waiting; `commit-daemon/ask.ts` joins retained asks without
submitting new work. `status-at-join.ts` also joins recorded requests not yet
visible as pending file rows. Preserve both the request barrier and the final
live-key read. The native mailbox is an internal mechanism, not permission
to collapse independent caller scopes or skip producer provenance.

## Handoff

Actionable cases sent to parent `@1825` through `hsq message progress`:

- 348 replacement-call accounting and moving-cut controls:
  `0befaf91-db67-40f3-801d-718595ceb5ab`.
- 349 complete budgets, votes and separate DEV-first cause:
  `8b5728e7-c217-4584-8639-ca98d9b3910c`.
- 350 independent admissions, both sides and producer proof:
  `b18debc0-d115-4336-b4a8-a07adb09b45f`.
- 348 TypeScript final-read boundary qualification:
  `ccab07ca-a58e-4f17-a3fa-b12949231df9`.

No new proven blocker or candidate clearance is asserted. Parent retains
the final candidate review, exact-commit CI, remote checks and paired
benchmarks named in the R6 brief. Row 032-351 and engine changes were outside
this challenge.
