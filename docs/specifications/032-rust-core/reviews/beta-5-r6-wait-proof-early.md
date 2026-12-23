# 032-411: quiet wait across retirement, early challenge

Source inspection at `74d237b429013ea06c0a40ca5b1f41771fb55f8f`,
2026-12-21. **No candidate verdict.** This compares design alternatives;
it does not approve 398 or diagnose its recorded runs.

## Verification and inputs

All shell commands used `GIT_NO_REPLACE_OBJECTS=1`. Read-only checks:

```text
git rev-parse HEAD
74d237b429013ea06c0a40ca5b1f41771fb55f8f
git status --short
(empty at entry)
git diff --stat 77c3342ab2 74d237b429 -- rust/crates/squeal-daemon/src/service rust/crates/squeal-daemon/src/receipts rust/crates/squeal-daemon/src/writer rust/crates/squeal-daemon/src/settlement rust/crates/squeal-daemon/src/consumers
(empty)
```

Read AGENTS, process, vision, styleguide, board index, 032 D3/D15 and its
status log, 011 C9, R6's 398 constraints, 408 disposition and 411,
[408](../research/beta-5-r6-poll-refusal.md), and
[395 W1–W3](beta-5-r6-handover-early.md#continuation-controls-for-392).
Read 398's code, notes and waiter tests with `git show bb3bf9c8e7:<path>`;
that worker code is not integrated into this HEAD. Stable comparisons use
`git show squeal--v0.1.812:<path>`. Paths below start under
`rust/crates/squeal-daemon/src/` unless stated otherwise.

No experiment, test, install, live access, CI lookup, benchmark, product
edit, board edit, dispatch or push. Runtime attribution, test results and
candidate performance are **unverified**. Proposed tests below were not run.

## Result of the comparison

**Inferred recommendation:** first consider (a) as a small prevention,
then (b) for scoped observations. They reduce the periods in which owner
retirement can strand a token. The released-id set is a wider authority
change and still cannot obtain an echo from the retired route. None of
the three permits continuing an ambiguously effectful sent operation.
Source alone does not establish that any option closes all three recorded
races. In particular, delivery after a stop remains required; labelling a
sent failure terminal does not satisfy that requirement by itself.

Definitions for the comparison:

- **R, 408:** retain the existing token loop, extend Cancel's exact echo
  with released-without-effect ids, add Idle in-band defer and successor
  cleanup. Entries live on the original owner through the original bound.
- **A, 411(a):** before a new live admission, one durable snapshot proves
  the same consumer generation is in-turn or has no idle scope, and the
  original timeout is not due. Delay outside all owner admissions. This is
  a decision to observe later, not proof the scope cannot change meanwhile.
- **B, 411(b):** opt-in private single observation. A delay retains no wait
  token or owner checkout. A distinct positive result says either
  **released, no effect** before an effect can start, or **confirmed quiet**
  after a completed guarded Trim. Wake and timeout retain their ordinary
  exact authority. An ordinary refusal or lost response retains its meaning.

## Facts the source establishes

### F1. Stop destroys the cancellation target before its drain

**Proven by source.** `service/registry.rs:341-358` obtains the engine,
calls `h.stop()`, installs `Retiring` under the registry lock, then calls
`handle.retire`. `Engine::stop` in `service/hooks.rs:114-117` first calls
`book.retire()`. `receipts/mod.rs:234` takes the entire slots vector. This
is not an acknowledged Cancel and does not record why a particular Poll
lost its token.

New controls use `event_encoded` (`service/hooks.rs:226-280`), whose first
lookup is `registry.active`. A Retiring slot returns Busy; an absent root
returns NotRegistered, and a replacement engine id returns Conflict.
Thus R's proof is unavailable even when a sibling keeps the same server
incarnation alive. Moving a released set into that same book does not
repair this routing boundary. Retaining retired-owner proofs in Service
would require additional routing, bounded retention and exclusion design.
It would still not survive process exit.

This also corrects the worker note's attribution: Unregister does not
acquire `lifecycle.exclusive`. There are several actual lifecycle Busy
paths, but source does not identify which produced a recorded run's Busy.

### F2. Retirement closes enqueue, not already accepted writes

**Proven by source.** `receipts/submission.rs:104-109` serializes enqueue
with book retirement. If retirement wins first, that submission fails.
If enqueue wins, the owned job is already in a writer FIFO. In
`writer/mod.rs:193-217`, dropping or timing out its Ticket does not cancel
it. `settlement/turn.rs:217-229` leaves an ambiguous result quarantined;
it does not call `submission.finish` as if nothing happened.

Concrete order permitted by these boundaries:

1. Poll consumes its wait through `win`, obtains submission authority and
   enqueues Trim or Seen.
2. The caller loses the ticket or response. Stop retires the book.
3. An accepted transaction completes. The response's final owner recheck
   can fail, so the client sees a refusal although the action committed.

For Trim, a job that has not passed `hook_read::Guard::revalidate` may be
rejected after `Handle::stop`, because the Pending guard checks `live()`
(`hook_read/guard.rs:68-93`, `registration/handle.rs:150`). That reduces
late effects; it is not cancellation of every accepted job. Stop may arrive
**after** that guard passed and before SQL COMMIT
(`writer/transaction.rs:89-129`). Timeout Seen's transaction check in
`drive/idle.rs:285` checks the deadline, not the Pending engine handle.
Even that check precedes COMMIT. Do not promise that ticket expiry is a
hard bound on when bytes can commit.

The legitimate terminal boundary is closed producers plus acknowledged
fences, not Stats, EOF, a missing token, dropped ticket or an unchanged
snapshot. `Registry::retire` waits for engine retirement and the book fence
before removal/replacement; failure retains Draining or quarantine
(`registry.rs:355-379`). `receipts/mod.rs:239-250` fences all three writers.
A successful fence proves completion order, not whether an earlier effect
committed. Reading equal values after it still is not proof of no effect.
These are source ordering facts, not a claim that the recorded stop failure
was a late Trim or Seen.

### F3. Prompt advance invalidates old waits before Cancel can echo

**Proven by source.** `settlement/turn.rs:402-408` advances the turn on
Prompt/ResetPrompt; `receipts/submission.rs:110-121` installs a new pin and
clears waits. At 398's `invocation/native/wait.rs:95-99`, `Moved` still
requires `cancel()?`. The old id is absent from the freshly resolved slot,
so `receipts/waits.rs:181-189` returns Stale, mapped to Conflict. That
source path alone can terminate the old waiter. It is not necessarily a
sent Poll failure, contrary to the worker note's race-2 explanation.

A current token's successful Cancel is useful: removal under the same gate
prevents that checked-out projection subsequently winning finish, claim or
defer. R can extend that proof to ids which were positively released
without consuming authority. It must not extend it to a consumed id merely
because no effect is visible yet. A prompt also does not grant a new
consumer generation or a fresh deadline to the remaining host waiter.

### F4. Quiet and effectful success are different outcomes

**Proven by source.** `drive/idle.rs:228-268` first checks out an Idle token,
then selects an action. A Trim calls `win` and a guarded immediate action;
a normal quiet result calls `defer`, rotating the token. Wake claims a
reservation and offers a bundle (`drive/idle/wake.rs`). Timeout consumes
the wait and writes Seen (`idle.rs:271-290`). Post-driver checks can refuse
after those operations (`service/hooks.rs:278`, `hooks/native.rs:146-158`).

Consequently, a generic conversion of Busy, Conflict or Unavailable to
quiet is unsound. A thin new wrapper around `resume_idle` also does not
implement B: it calls this same token-parking live driver. B needs a
separate one-observation exit from the shared decision logic.

## Same races, three options

These are source counterexamples or design consequences, not runtime
reproductions. R includes all three additions in 408, not just its set.

| Race / smallest schedule | R: released-id set | A: no-scope admission gate | B: one observation, no token on delay |
| --- | --- | --- | --- |
| New prompt commits while the old waiter delays in-turn; new waiter loses the lock | Can echo the released old id while its exact owner still serves it. Needs positive bookkeeping on advance. | Prevents creating that token if applied before admission on the Engine arm too. Cannot retroactively free an existing one. | No old token to Cancel after an acknowledged delay. Reobserve the same generation's new turn. |
| Stop after active Stats, before admission or Cancel; sibling keeps server alive | Retired book cannot answer. Extending an in-book set is insufficient. | Avoids the call only if durable scope is empty and timeout is not due. Owed scope still admits. | Can explicitly release a request rejected before it starts an effect. That result must be distinct from an ordinary refusal, and the request must have opted in. Lost reply remains terminal. |
| Stop during projection, before Poll wins authority | A surviving owner's exact Cancel can exclude a later win; retirement makes the echo inaccessible. | Does not cover an already admitted projection. | Can abandon projection and positively release before claim/enqueue. Exclusion must prevent the abandoned path from continuing afterward. |
| Stop after enqueue or offer, before reply | No echo for a consumed id; remain terminal. Surviving released ids cannot cover this call. | Does not cover effectful work. | No released result. Only a confirmed completed quiet Trim may return a quiet success; lost reply or ambiguous ticket remains terminal. |
| Start/rekey changes inspection before Trim's win, 408 site 9 | Owner's no-effect Drop record can allow exact echo, if still reachable. | Cannot skip while old owed scope still exists. May skip after a separately confirmed trim empties it. | Positively release a discarded pre-effect observation, then freshly observe. Never infer no effect from Unavailable. |
| Trim commits, then defer/encoding fails, 408 sites 12/15 | Do not echo the original id as no-effect. Successor cleanup is also required. | Only a later clean, independent boundary can use the gate. | Confirmed quiet can replace the token-bearing defer, after known commit and complete local release. A failed post-check is not that success. |
| Same server incarnation, root engine E replaced by E2 | Exact old registration matters; server equality alone cannot route Cancel to E2. | Fresh snapshot and selection are safe only without an outstanding old operation. | Delay carries no engine authority. Next observation pins E2 afresh; Wake/vote never transfer from E. |
| EOF after sending, then old job commits | Exact Cancel can help only if it actually wins and echoes on the original route. | No proof about that sent operation. | No proof from EOF or a new owner. Remain terminal unless an independently designed exact proof exists. |

**Not determined:** the actual sites of races 1 and 3. 408's site-9 account
of startup is plausible; it is not measured attribution. Race 2 has the
additional proven Moved/Cancel path above. Hence “R fixes races 2 and 3”
or “B fixes all three” is currently a conditional prediction. A can prevent
the unscoped versions of races 1/2, but not joined owed-scope stop controls.

## Smallest useful boundaries and their limits

### A. Move the cheap decision ahead of every new live admission

**Inferred design, narrow seam.** In 398's
`squeal-cli/src/hook/wait.rs:155-166`, the Engine arm always calls
`wait_admit`. The quiet history hint is only in the Unbound/Absent arm.
Putting A solely in that arm changes nothing about the live prompt race.
Reuse the no-scope concept in `consumers/idle.rs:85-93` and the durable
observation in `invocation/native/wait.rs`, with one snapshot for harness,
generation, turn and idle scope. In-turn, empty files and `new_files=false`
permit a delay only before the original news cutoff. A read failure is
uncertainty. A nonempty scope is not empty because its current file key is
NULL, its result is not yet visible, or engine inspection is busy.

No live receipt is needed for this observational delay. Recheck cancellation,
literal settings/policy and the consumer generation each iteration; release
SQLite before sleeping. Reobserve turn on the next iteration. If a valid
checkout already exists, settle it by its exact cancellation proof first;
a new no-scope read cannot cancel it. At timeout the gate must stop delaying
and use guarded admission for Seen. Do not silently drop the final touch.

This is enough to improve in-turn/no-debt waiting independently. It is not
a complete replacement for scoped observations or a repair for lost replies.

### B. Make the effect boundary explicit in one opt-in request

**Inferred design, requires agreed ownership.** Reuse the distinction between
an observation and a decision in `drive/idle/history.rs` and `peer_idle.rs`.
Do not call the history implementation on a live engine: it requires history
presence, and live Trim must still compare the Pending lanes and inventory.

The one-observation owner needs these mutually exclusive exits:

1. **Released, no effect.** No report, no parked successor, no writer job
   accepted, and no projection still able to claim or enqueue after release.
   Classify at the actual pre-effect boundary. A route/admission rejection
   before a Call exists may produce this explicit outcome for this request;
   a generic outer `map_err` cannot prove it after entering the driver.
2. **Confirmed quiet.** No retained token, reservation or unsettled ticket.
   Either a read-only quiet observation completed, or the exact guarded Trim
   committed and its settlement completed. Trim's guard must still reject
   movement. A confirmed rollback could support a separate positive release,
   but never an ambiguous result. Reobserve on the next request, without
   replaying the old Trim or carrying its old result projection forward.
3. **Wake or timeout.** Normal owner/registration or history epoch, consumer
   generation, exact turn and original budget. A Wake's held bundle and vote
   stay on that owner until actual output acceptance. Timeout is a terminal
   Seen operation, not a quiet delay or permission to restart the budget.
4. **Uncertain/error.** Existing terminal refusal/loss semantics. No successor
   admission solely because durable rows look unchanged. No repeated Prepare,
   Poll or vote after an ambiguous send.

Implementing this needs the Wait-only client/exchange path, opt-in tag-12
operation and response codecs, native dispatch and the idle decision/effect
boundary. `socket/native/{mod,response}.rs` currently has only Prelude/Hook
responses. Add an explicit request/result pair, rather than redefining
`Answer::Silent`, `Cancelled(id)` or ordinary refusal codes. Source does not
prove an implementation can do this solely in 398's current file ownership.
Get the exact seam assigned before editing product code.

A release acknowledgment may remain truthful even if retirement follows
immediately, because that operation can no longer act. It is not an active
engine claim. Conversely, an effectful operation which fails a final owner
check cannot be relabelled no-effect. A serialized win/release decision
must exclude cancellation, prompt movement and stop from resurrecting an
abandoned continuation. Preserve registry-before-enqueue exclusion and
never hold the registry or receipt mutex over projection or writer waits.
A tokenless delay does not remove owner-side exclusion during the observation:
respect an existing legacy Idle wait, a writing slot and a held report.
Use a transient checked ownership decision and release it before the delay;
the host lock alone does not exclude other accepted service requests.

### R. Additional costs hidden by “no wire change”

**Plausible design risks with proven seams.** Original token cancellation
already exists. Remembering releases across prompt advancement/revocation
changes the authority retained by the service. Record only positive
pre-effect releases; never every dropped Checkout or disappeared id.
Consumption, rotation, claim and failure after enqueue must be distinguished
under the gate. The current Checkout in `drive/step.rs:22-33` just calls
Cancel on Drop; it does not carry an independent proof of effect history.
The successor guard must remove an undisclosed rotated token before
re-admission, without cancelling another turn's wait.

B also gives up R's rescue of some lost pre-effect Poll replies: without a
cancellable token, a lost single-observation reply has no later exact echo.
That is a real trade-off, not proof that tokenless calls cannot be lost.

Deadline pruning bounds retention time, not entry count. If retained release
ids can accumulate across repeated prompt advances, define a count/byte cap
and a safe terminal outcome when it fills. Generation, exact route and id
must remain part of the proof. Any extension beyond book lifetime would be
a larger retirement protocol; it is not already provided by this proposal.

## Compatibility, budget and acceptance

**Proven reference behavior.** Stable `src/harness/shared/waiter.ts` owns
one lock outside its loop and one monotonic timeout, rechecks registration,
and calls `waitForDelta` in chunks of at most 1 s. The loop can read a new
live turn without granting an old engine a new receipt. Stable
`src/core/delivery/turn.ts` selects only the EndTurn scope at its saved key,
checks eligible news before trimming and retains new-file scope separately.
Parity is lifecycle and delivery behavior under 032 D15, including the
approved bounded history process under 011 C9, not equivalence of tokens.

For every option keep one original lock, literal settings/policy, consumer
generation, Prepare start, monotonic `news_by` and absolute end. Prompt
movement permits a fresh turn observation within that bound, not a new
consumer or timeout. Quiet waits must neither launch validation nor refresh
a stopped History slot every 250 ms. A quiet hint cannot offer a Wake, trim
keys, acknowledge news or touch Seen. Keep the final 2 s for timeout Seen;
no late news admission, retry backoff or slow release may spend it as more
news time. Cancellation exits without inventing a timeout touch.

**Compatibility boundary, inferred:** R can preserve existing packet shapes,
but old clients which ignore Cancel answers gain no continuation. A new
client must not assume old owners issue new release proofs. B should be
opt-in only for registered main Claude Wait, with legacy Admit/Poll/Cancel
unchanged. An old owner rejecting the new request is not permission for a
fallback replay. This changes private clone IPC, not D3's store schemas,
key inputs, stored encodings or runner-host wire. It still needs explicit
codec and compatibility checks.

**JS is separate.** `drive/idle/js.rs` proves that History Pi/OpenCode waits
make one observation with no parked wire token and no timeout Seen. They
may nevertheless Trim or offer before a later refusal. That is a useful
pattern, not proof of shipping JS continuation or an invitation to turn
refusals into null. Preserve JS generation/turn closure and acceptance;
keep B out of their operation family unless separately scoped. A lost or
rejected Wake stays owed; never transfer its report to a replacement owner
or retry its verdict. Failed output and a lost vote reply are different
from a confirmed negative vote.

## Discriminating tests for the assigned implementer

Use deterministic barriers at the named boundary, not a sleep attributed
to an error code. Record operation kind, refusal site, token consumption,
Main enqueue/commit and response separately. Compare the same schedules
for R, A and B. These are proposed tests, not verification results.

| Control | Required distinction / assertion | Ownership seam |
| --- | --- | --- |
| In-turn prompt advance | Old waiter owns lock; second waiter loses it. A/B delay has no owner token. Advance prompt, edit, EndTurn, then exactly one wake on the new turn; loser has empty stdout **and** stderr. Also run the old parked-token path to distinguish prevention from cancellation repair. | CLI waiter, native wait, receipt advance |
| Stop before Cancel | Hold between `h.stop`/Retiring and `handle.retire`. Exact old Cancel cannot succeed via active routing. Repeat with live sibling and last-root exit; process survival is not book survival. | Registry retirement, hook dispatch |
| Retirement before admission | Hold after active Stats but before send. A avoids admission only in no-scope control. B may return explicit released only at a proven pre-effect rejection; ordinary Busy remains terminal. | Client selection, native admission |
| Stop during projection | Hold before `win`, let release/cancel win, then resume projection. Assert no later claim, enqueue, Trim, Seen or offer. Pair stop after win/enqueue: never a no-effect proof. | Idle driver, receipt gate |
| Late ticket | Gate accepted Main work before guard; then gate another run after guard but before COMMIT. Drop reply ticket and retire. Pending Trim may reject in the first case; late commit is possible in the second. Pair Seen, whose guard differs. No re-admission based on unchanged rows; failed fence forbids replacement. | Writer transaction, settlement, retirement |
| Start/rekey | Force inspection movement before win, distinguish actual site from generic Unavailable. Then commit a guarded K-to-K2 Trim and confirm quiet with no successor token. K2 cannot wake old K scope; next legal prompt tells its result. Repeat K-to-NULL-to-K and K-to-K2-to-K, with one permanently unkeyed unrelated file. | Hook read, idle machine, settlement |
| Lost reply at each effect boundary | Before claim, after offer, after Trim commit, after Seen enqueue and after token rotation. No false release, no orphan successor, no repeated old action. Positive Cancel helps only when actually echoed on original route. | Native controls, driver effects, receipts |
| Same-process replacement | Retire E, keep sibling, start E2 under the same Pong incarnation. No old Cancel or vote routed to E2; no stale Wake. New observation uses fresh generation/turn comparison and the original budget. | Registry and native route codecs |
| Generation/policy/cancellation | End/reopen same id, settings change, policy change, signal and cancellation during release. Reject stale or changed authority even when no effect occurred. No Seen caused by cancellation; no new grace or lock retry. | Wait guard, policy, cancellation |
| Deadline and acceptance | Publication just before/after original news cutoff; at most one timeout Seen attempt in the original grace. Hold output, reject it, close stderr, lose verdict reply, then replace owner. Never vote before acceptance or replay; unaccepted news remains owed. | Shell handoff, exact report vote, timeout |
| Stopped lifetime and B2 | No-start waiter survives real 60 s History expiry without refreshing it or launching a root. B2 asserts first Stop's notice, second silent EndTurn, then one wake after explicit start for both stop kinds. | Shipping CLI plus 393/394 joined controls |
| Old callers and JS | Ordinary Admit/Poll/Cancel responses unchanged, malformed or unsupported opt-in refuses, old caller never receives the new outcome. JS null is neither Seen nor acceptance; held/replaced history generation cannot receive an old vote. | Tag-12 codecs, native and JS dispatch |

The implementation needs evidence for the **phase** of each of 398's three
races, plus these negative controls. A passing independent candidate review
and the parent's normal gates remain separate work.
