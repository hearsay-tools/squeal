# R6 early challenge: interrupted validation and idle delivery (032-395)

Source inspection at `ebc7d96aeb1d3946b5148aab48fde53f86e3be63`,
2026-12-21. **No candidate verdict.** Scope: 394 and its boundary with
392. No implementation, experiment, test, install, benchmark, live state
change or push. A fresh reviewer must review the joined candidate.

Verification performed:

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD
ebc7d96aeb1d3946b5148aab48fde53f86e3be63
git status --short
(empty before writing this report)
```

Read the R6 common rules, 394/395, 011 C4/C9, 032 D3/D15 and its amendment
log, [390](../research/beta-5-r6-idle-wake.md), and the source paths below.
Stable comparisons use `git show squeal--v0.1.812:<path>`. The reported
392 reproduction is an input, not a reproduction performed here. Runtime
results, candidate CI and performance are **unverified** in this task.

## The two obligations must remain independent

**Proven by source.** Stable `src/core/store/repos/test-files.ts:127`
changes `running` to `queued`. `scheduler/handover.ts:72` takes predecessor
pending work by file membership, not old-key equality.
`scheduler/bootstrap.ts:293` queues its misses under lookup-only after
computing this start's keys. A valid hit avoids the run. This is existing
011 C4/C9 parity, not the decision 16784 exception.

Stable `delivery/turn.ts:180,262,281` instead saves idle debt at EndTurn's
key, checks that key before a wake, and trims moved or no-longer-pending
files. `harness/shared/waiter.ts` holds consumer exclusion and its original
timeout outside the daemon, reading the live turn repeatedly. A daemon's
identity is not the consumer's identity. 390's A1/A2/B2 demonstrate the
shipping wake; its D separates re-keyed work from the saved idle scope.

| Obligation | Survives an engine replacement | Offline K to K2 | Authority it does not confer |
| --- | --- | --- | --- |
| Unfinished validation, 394 | The file's genuine queued work | Look up K2; queue eligible miss at K2 | An old running claim, stale result or expired promotion |
| Idle news, 392 | Same consumer's owed turn scope | Do not wake K's obligation for K2 | Validation launch, new consumer or accepted delivery |
| Prepared Wake | No transferable owner receipt | No reselection of that offer | Positive vote before actual host acceptance |

Decision 16784 also permits affected misses proven by a saved snapshot to
run after restart. It neither makes every baseline miss work nor changes
the idle key filter. Decision 20370 permits bounded history service; it
does not permit a waiter to retain a stopped validator or renew its clone
forever. These distinctions are D15 lifecycle, data and side-effect
contracts. D3's store, encodings, key inputs and runner wire remain frozen.

## Recovery controls for 394

### R1. Preserve and consume demand; changing clear alone is insufficient

**Proven source path.** `squeal-daemon/src/registration/mod.rs:202-215`
retires the journal before live `claims::clear`.
`registration/drive/claims.rs:62-74` then changes this root's `running`
rows to NULL and reclassifies. `journal/mod.rs:93-104` seeds ledger,
results and shared observations, without pending demand. `Seed` in
`squeal-engine/src/assembly/mod.rs:112` has no such field.
`assembly/plan.rs:263` skips an unchanged baseline miss under lookup-only.
Saving `queued` without a startup consumer would still lose the run.

Smallest control: with no waiter or named wait, gate a test after its
same-key running claim commits. Stop, explicitly start, and require the
unfinished work to complete without another edit or hook. Pair ordinary
and held stop with an unrelated unchanged uncached test that stays idle.
Read durable rows and execution markers; a successful CLI exit is not
proof. Use a passing gated file for an exact execution count. In the
failing companion preserve the normal failure-confirmation policy.

Owner: **394**, daemon claims, startup recovery and engine selection.
Parity: **exact C4/C9**, independent of 392 and decision 16784.

### R2. Queued work and repeated interrupted starts

**Proven source seam; proposed repair's outcome unverified.**
`inventory/capture.rs:103-117` initializes every row's pending field to
None, restoring only a live exact-key running claim. The queue is in
memory (`squeal-cli/src/status_wait/ask.rs:83`). Thus a running-only repair
does not cover demand waiting for capacity, and an inventory replacement
can overwrite predecessor debt before selection consumes it.

Controls: stop before dispatch; separately crash after dispatch claim
commit but before send. Restart and gate after initial Inventory COMMIT,
before acknowledgement/dispatch, then crash and restart unchanged again.
Require the original debt to survive both starts. Include a dormant remote
start that keys nothing, then a later wake. C4's 011-491 amendment explicitly
requires preservation through any number of dormant starts.

Capture recovery evidence with ledger/results in the same startup snapshot.
Retain it until the new inventory and lookup can settle or hand it over.
Do not consume it merely because startup or an inventory write succeeded.
If the fix needs inventory publication outside 394's ownership, request that
specific boundary from the parent before editing it.

Owner: **394**, with parent-assigned inventory ownership if needed.
Parity: **exact C4**, including queued and dormant predecessors.

### R3. Fence, late publication and per-file settlement

**Proven guards; duplicate/loss interleavings plausible until controlled.**
`journal/mod.rs:289-294` drops its retained ticket, shuts down the engine
and fences Main. An accepted writer job can still commit before that fence;
`tests/journal/recovery.rs::fail_lost_ack_repeat_recover` already describes
that cut. `journal/batch.rs:154-177` clears selected running claims and
applies results in the same transaction, including cancelled selections
with no replacement states. Repair both retirement and normal cancelled
result publication; neither is evidence that every selected file completed.

Gate a result job before COMMIT, after COMMIT but before ack, and before
retirement's fence completes. A completed accepted file must remain a hit
with its original run/provenance; an unfinished companion must remain work.
Repeat with rollback and process death before cleanup. A failed fence must
not release a replacement owner or capacity, nor authorize clearing a
successor's claim. Late K publication after re-key to K2 must not clear K2's
demand or promote K as current. Keep the existing root/key conditions and
incarnation/token checks; do not broaden cleanup to all clone rows.

Owner: **394**; existing registration/fence owner retains lifecycle wiring.
Parity: **exact C4/C9**, no new retry or replay authority.

### R4. Rekey, ineligibility and other claimants

**Proven stable distinction; prospective controls.** Stable handover keeps
file demand even when the new key differs. Do not require old-key equality
for all recovered validation. Independently prove the new usable key,
membership, lookup, block and scheduling policy. Removed files must not be
revived; NULL/unmade keys and blocked projects must not acquire reusable
running claims. A valid completed result should win over stale pending.

Control K to K2 while stopped, both with a K2 hit and without one. Require
no old-result promotion, correct new-key work and no idle wake for K. Pair
deleted, blocked and unkeyed files with a live sibling worktree. Repeat
across a stopped TS predecessor, where no Rust-private ledger need exist;
`results/legacy.rs:191` adopts completed evidence and does not import pending
demand. Do not infer this demand from all missing results.

Native dispatch and one-shot eligibility use the same Main writer lock
(`claims.rs:1`, `status_wait/ask.rs:169,243-259`). Gate recovery against a
one-shot claim and a sibling's live claim. Require no duplicate execution,
no stolen foreign claim, and recovery after a stale claimant is actually
ineligible. Preserve retries/asked facts; recovery is not a second retry.
Mixed-store corruption or unsupported evidence is not permission to invent
a queue or silently drop a real read error.

Owner: **394**; parent assigns any one-shot/TS consumer changes separately.
Parity: **exact pending handover**, with decision 16784 tested separately
for additional snapshot-proven changes, never general baseline warming.

## Continuation controls for 392

### W1. Engine-bound Poll cannot become portable by retrying it

**Proven source path.** Shipping `squeal-cli/src/hook/provider.rs:264-293`
keeps the waiter lock, then admits on one Ready server and engine.
`invocation/native/controls.rs:30-63,131-157` polls that route and server;
error or Miss is terminal. It cannot reach a later engine by itself.
Existing development history tests do not establish this shipping path.

Reuse quiet observation concepts from `consumers/idle.rs` and
`service/hooks/peer_idle.rs`, which distinguish a delay from a receipt.
Do not wrap failed Poll, Prepare, Wake or Verdict in a reconnect loop. A
lost reply may have changed a turn or offered news. Reselection must occur
at a proven quiet boundary with no outstanding owner operation. Keep the
lock, original literal settings/policy and original monotonic deadline
outside owner lifetime. Re-resolve the owner without creating validation.

Smallest control: arm the shipping Claude waiter before either stop, allow
the actual stopped history-only process to exit, explicitly start, and
require same-key owed failure delivery without another prompt. Pair no
start, stop before EndTurn, a second waiter losing the lock, and a live
sibling. 390 B needs a second silent Stop because the first stop notice
keeps the turn open; otherwise that control never established idle debt.

Owner: **392** for shell wait continuation; parent coordinates **384/385**
for Pi/OpenCode. Parity: **exact idle delivery**; delayed next-prompt news
does not close this case.

### W2. Quiet waiting must not buy another stopped-clone lifetime

**Proven renewal mechanism; repair risk plausible.**
`service/registry/history.rs:60-65` refreshes last-use on each history
admission. Routing every 250 ms quiet poll there would keep that clone
alive. `take_idle` and `close_history` deliberately implement the single
60 s history period. A quiet waiter needs observations outside retained
history ownership, not a continuously renewed binding or new clone.

Control actual process exit with no start and no new host boundary while
the waiter remains armed. Verify no engine, watcher, runner or remote
allocation. Repeat with a sibling, pending start and in-flight accepted
write; only their real ownership may defer exit. Never disable history
fences to force the timing result.

Owner: **392**, retaining **383**'s lifetime accounting. Parity: approved
**20370 history-only exception**, with exact no-validation and delivery
requirements.

### W3. Keep consumer generation; reobserve turns; never transfer a vote

**Proven distinct authorities; prospective controls.** Waiter exclusion
has no consumer generation in its filename (`waiter_lock/mod.rs:100`),
whereas `consumers/epoch.rs` and `comparison.rs` fence generation and turn.
An engine registration, history epoch, consumer generation, durable turn,
file key and report token are not interchangeable. Stable reads a live turn
between quiet polls. An offer and its verdict must still bind the exact
turn and owner that selected it.

Control a new prompt/EndTurn while the old waiter holds exclusion and the
new waiter loses it. Require a remaining waiter or explicit safe handoff;
never delivery from an old turn. Also end/reopen the same session id with
a different generation, change settings/policy, and replace the server
while generation stays unchanged. No stale admission, fresh grace period
or reset timeout is justified by any replacement. Test publication just
before and after the original news cutoff; Claude's final 2 s is for Seen,
not extra news. Timeout touches once; cancellation is not a timeout touch.

Hold Wake output, reject it or break stderr, and lose the verdict reply.
No positive vote before acceptance, no replayed vote on the new owner,
and the unaccepted news remains owed for a later legal boundary. Keep the
lock through output/vote and leave its file free on uncertainty; remove
only on proven departure. Mirror acceptance controls for Pi/OpenCode.

Owner: **392**, with **384/385** for installed JS hosts. Parity: **exact
lifecycle/acceptance**, no D15 waiver for process replacement.

## Joined control that neither repair proves alone

**Plausible composition loss grounded in both source paths.** Gate startup
after a same-key Inventory COMMIT and before claim/dispatch. Let the armed
waiter observe then. If durable pending became NULL with no result,
`squeal-hooks/src/stop/idle.rs:85-95` trims the debt;
`consumers/idle.rs:141` supplies those pending facts during offline hints.
Even eventual successful recovery would then have nothing left to wake.
Check matching news before trim as the current idle machine does.

Require continuous truthful pending evidence for the unchanged owed file
through the handover, then exactly one accepted wake for its result. Pair
a real witnessed K to K2 trim; returning to K afterwards must not resurrect
that discarded idle debt. The waiter must not request the missing run.

Owners: **394** maintains durable validation demand; **392** retains and
guards delivery scope. Parent owns the joined shipping controls on both
Nodes and paired `@hooks`/`@scheduler`; they were not run here. Final review
must use the resulting exact candidate and keep runtime claims unverified
until those controls complete.
